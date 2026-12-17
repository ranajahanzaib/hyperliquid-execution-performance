use duckdb::{Connection, Error, Result};
use std::{
    io,
    ops::Deref,
    sync::{Condvar, Mutex, OnceLock, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};

const CONNECTIONS: usize = 4;
const QUERY_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Default)]
struct PoolState {
    idle: Vec<Connection>,
    count: usize,
}

#[derive(Default)]
struct Pool {
    state: Mutex<PoolState>,
    available: Condvar,
}

fn pool() -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(Pool::default)
}

/// A connection is returned only after its deadline watcher has stopped.
pub(crate) struct QueryLease {
    connection: Option<Connection>,
    stop: Option<mpsc::Sender<()>>,
    watcher: Option<JoinHandle<()>>,
}

impl Deref for QueryLease {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.connection.as_ref().expect("active query lease")
    }
}

impl Drop for QueryLease {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(watcher) = self.watcher.take() {
            let _ = watcher.join();
        }
        if let Some(connection) = self.connection.take() {
            let mut state = pool().state.lock().unwrap_or_else(|e| e.into_inner());
            state.idle.push(connection);
            pool().available.notify_one();
        }
    }
}

pub(crate) fn acquire() -> Result<QueryLease> {
    let pool = pool();
    let state = pool.state.lock().unwrap_or_else(|e| e.into_inner());
    let (mut state, wait) = pool
        .available
        .wait_timeout_while(state, QUERY_TIMEOUT, |state| {
            state.idle.is_empty() && state.count >= CONNECTIONS
        })
        .unwrap_or_else(|e| e.into_inner());
    let connection = if let Some(connection) = state.idle.pop() {
        connection
    } else if state.count < CONNECTIONS {
        state.count += 1;
        drop(state);
        let result = Connection::open_in_memory().and_then(|connection| {
            connection.execute_batch("SET memory_limit='256MB'; SET threads=2;")?;
            Ok(connection)
        });
        match result {
            Ok(connection) => connection,
            Err(error) => {
                let mut state = pool.state.lock().unwrap_or_else(|e| e.into_inner());
                state.count -= 1;
                pool.available.notify_one();
                return Err(error);
            }
        }
    } else {
        debug_assert!(wait.timed_out());
        return Err(Error::ToSqlConversionFailure(Box::new(io::Error::new(
            io::ErrorKind::TimedOut,
            "DuckDB query pool is busy",
        ))));
    };
    let interrupt = connection.interrupt_handle();
    let (stop, stopped) = mpsc::channel();
    let watcher = thread::spawn(move || {
        if matches!(
            stopped.recv_timeout(QUERY_TIMEOUT),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            // Repeat until the lease ends, including between statements.
            loop {
                interrupt.interrupt();
                if !matches!(
                    stopped.recv_timeout(Duration::from_millis(50)),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        }
    });
    Ok(QueryLease {
        connection: Some(connection),
        stop: Some(stop),
        watcher: Some(watcher),
    })
}
