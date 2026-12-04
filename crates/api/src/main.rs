use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
};
use serde::Deserialize;
use std::{net::SocketAddr, path::PathBuf};
use tokio::net::TcpListener;

#[derive(Clone)]
struct AppState {
    data_root: PathBuf,
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let state = AppState {
        data_root: std::env::var_os("EXECUTION_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("data")),
    };
    let app = Router::new()
        .route("/healthz", get(health))
        .route("/api/v1/health", get(health))
        .route("/api/v1/ready", get(ready))
        .route("/api/v1/overview", get(overview))
        .route("/api/v1/executions", get(executions))
        .route("/api/v1/executions/{id}", get(execution_detail))
        .route("/api/v1/markets", get(markets))
        .with_state(state);
    let addr = std::env::var("EXECUTION_API_BIND")
        .unwrap_or_else(|_| "127.0.0.1:8080".into())
        .parse::<SocketAddr>()?;
    let listener = TcpListener::bind(addr).await?;
    tracing::info!(%addr,"execution API listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let terminate = async {
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("install SIGTERM handler")
                .recv()
                .await;
        };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {},
            _ = terminate => {},
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({"status":"ok","service":"execution-api"}))
}
async fn ready(State(state): State<AppState>) -> Result<Json<serde_json::Value>, StatusCode> {
    if state
        .data_root
        .join("processed/executions.parquet")
        .is_file()
    {
        Ok(Json(
            serde_json::json!({"status":"ready","materialized_table":"executions"}),
        ))
    } else {
        Err(StatusCode::SERVICE_UNAVAILABLE)
    }
}
#[derive(Deserialize, Default)]
struct Filters {
    market: Option<String>,
    period: Option<String>,
    q: Option<String>,
}
#[derive(Deserialize, Default)]
struct DetailFilters {
    offset: Option<u64>,
    limit: Option<u64>,
}
#[derive(Deserialize, Default)]
struct ExecutionFilters {
    market: Option<String>,
    venue: Option<String>,
    side: Option<String>,
    period: Option<String>,
    q: Option<String>,
    offset: Option<u64>,
    limit: Option<u64>,
}
async fn overview(
    State(state): State<AppState>,
    Query(filters): Query<Filters>,
) -> Result<Json<execution_storage::Overview>, (StatusCode, Json<serde_json::Value>)> {
    let root = state.data_root;
    let filters = execution_storage::OverviewFilters {
        market: filters.market,
        period: filters.period,
        query: filters.q,
    };
    let result =
        tokio::task::spawn_blocking(move || execution_storage::overview(&root, &filters)).await;
    match result {
        Ok(Ok(value)) => Ok(Json(value)),
        Ok(Err(e)) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error":"analytical query failed","detail":e.to_string()})),
        )),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error":"analytical task failed","detail":e.to_string()})),
        )),
    }
}

async fn executions(
    State(state): State<AppState>,
    Query(filters): Query<ExecutionFilters>,
) -> Result<Json<execution_storage::ExecutionPage>, (StatusCode, Json<serde_json::Value>)> {
    let root = state.data_root;
    let filter = execution_storage::ExecutionFilters {
        market: filters.market,
        venue: filters.venue,
        side: filters.side,
        period: filters.period,
        query: filters.q,
    };
    let result = tokio::task::spawn_blocking(move || {
        execution_storage::list_executions(
            &root,
            &filter,
            filters.offset.unwrap_or(0),
            filters.limit.unwrap_or(50),
        )
    })
    .await;
    match result {
        Ok(Ok(value)) => Ok(Json(value)),
        Ok(Err(e)) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error":"execution query failed","detail":e.to_string()})),
        )),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error":"analytical task failed","detail":e.to_string()})),
        )),
    }
}

async fn execution_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(filters): Query<DetailFilters>,
) -> Result<Json<execution_storage::ExecutionDetail>, (StatusCode, Json<serde_json::Value>)> {
    let root = state.data_root;
    let result = tokio::task::spawn_blocking(move || {
        execution_storage::execution_detail(
            &root,
            &id,
            filters.offset.unwrap_or(0),
            filters.limit.unwrap_or(250),
        )
    })
    .await;
    match result {
        Ok(Ok(Some(value))) => Ok(Json(value)),
        Ok(Ok(None)) => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error":"execution not found"})),
        )),
        Ok(Err(e)) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error":"execution query failed","detail":e.to_string()})),
        )),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error":"analytical task failed","detail":e.to_string()})),
        )),
    }
}

async fn markets(
    State(state): State<AppState>,
    Query(filters): Query<ExecutionFilters>,
) -> Result<Json<Vec<execution_storage::MarketPerformance>>, (StatusCode, Json<serde_json::Value>)>
{
    let root = state.data_root;
    let filter = execution_storage::ExecutionFilters {
        market: filters.market,
        venue: filters.venue,
        side: filters.side,
        period: filters.period,
        query: filters.q,
    };
    let result =
        tokio::task::spawn_blocking(move || execution_storage::market_performance(&root, &filter))
            .await;
    match result {
        Ok(Ok(value)) => Ok(Json(value)),
        Ok(Err(e)) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(
                serde_json::json!({"error":"market analytics query failed","detail":e.to_string()}),
            ),
        )),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error":"analytical task failed","detail":e.to_string()})),
        )),
    }
}
