use duckdb::Connection;
use std::{fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/fixtures");
    fs::create_dir_all(&root)?;
    let path = root.to_string_lossy().replace('\'', "''");
    let sql =
        include_str!("../../../tests/fixtures/generate.sql").replace("__FIXTURE_DIR__", &path);
    Connection::open_in_memory()?.execute_batch(&sql)?;
    Ok(())
}
