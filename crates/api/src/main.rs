use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use std::{net::SocketAddr, path::PathBuf, time::Duration};
use tokio::net::TcpListener;
use tower_http::{
    compression::CompressionLayer,
    cors::{AllowOrigin, CorsLayer},
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};

const OPENAPI: &str = include_str!("../../../docs/openapi.yaml");
const MAX_QUERY_BYTES: usize = 2048;
const MAX_QUERY_PARAMETERS: usize = 16;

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
    let request_id_header = axum::http::HeaderName::from_static("x-request-id");
    let app = Router::new()
        .route("/openapi.yaml", get(openapi))
        .route("/healthz", get(health))
        .route("/api/v1/health", get(health))
        .route("/api/v1/ready", get(ready))
        .route("/api/v1/overview", get(overview))
        .route("/api/v1/executions", get(executions))
        .route("/api/v1/executions/{id}", get(execution_detail))
        .route("/api/v1/markets", get(markets))
        .with_state(state)
        .layer(middleware::from_fn(cache_policy))
        .layer(middleware::from_fn(query_complexity_limit))
        .layer(CompressionLayer::new().gzip(true))
        .layer(PropagateRequestIdLayer::new(request_id_header.clone()))
        .layer(SetRequestIdLayer::new(request_id_header, MakeRequestUuid))
        .layer(TraceLayer::new_for_http())
        .layer(cors_layer()?);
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

fn cors_layer() -> Result<CorsLayer, Box<dyn std::error::Error>> {
    let configured = std::env::var("EXECUTION_API_CORS_ORIGINS")
        .unwrap_or_else(|_| "http://localhost:3000,http://127.0.0.1:3000".to_owned());
    let origins = configured
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(str::parse::<HeaderValue>)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::OPTIONS])
        .allow_headers([
            header::CONTENT_TYPE,
            header::ACCEPT,
            "x-request-id".parse()?,
        ])
        .max_age(Duration::from_secs(600)))
}

async fn openapi() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "application/yaml; charset=utf-8")],
        OPENAPI,
    )
}

async fn query_complexity_limit(request: axum::extract::Request, next: Next) -> Response {
    let query = request.uri().query().unwrap_or_default();
    if query.len() > MAX_QUERY_BYTES
        || query.split('&').filter(|p| !p.is_empty()).count() > MAX_QUERY_PARAMETERS
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error":"query complexity limit exceeded","max_query_bytes":MAX_QUERY_BYTES,"max_parameters":MAX_QUERY_PARAMETERS})),
        ).into_response();
    }
    next.run(request).await
}

async fn cache_policy(request: axum::extract::Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let mut response = next.run(request).await;
    let policy = if !response.status().is_success()
        || path == "/healthz"
        || path.ends_with("/health")
        || path.ends_with("/ready")
    {
        "no-store"
    } else {
        "private, max-age=30, stale-while-revalidate=30"
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(policy));
    response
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
    if filters
        .limit
        .is_some_and(|limit| !(1..=250).contains(&limit))
        || filters.offset.is_some_and(|offset| offset > 1_000_000)
    {
        return Err(query_error(
            "limit must be between 1 and 250 and offset must not exceed 1000000",
        ));
    }
    if [
        filters.market.as_deref(),
        filters.venue.as_deref(),
        filters.side.as_deref(),
        filters.period.as_deref(),
        filters.q.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| value.len() > 256)
    {
        return Err(query_error("filter values must be at most 256 bytes"));
    }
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
    if filters
        .limit
        .is_some_and(|limit| !(1..=1000).contains(&limit))
        || filters.offset.is_some_and(|offset| offset > 1_000_000)
    {
        return Err(query_error(
            "limit must be between 1 and 1000 and offset must not exceed 1000000",
        ));
    }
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
    if [
        filters.market.as_deref(),
        filters.venue.as_deref(),
        filters.side.as_deref(),
        filters.period.as_deref(),
        filters.q.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| value.len() > 256)
    {
        return Err(query_error("filter values must be at most 256 bytes"));
    }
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

fn query_error(message: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({"error":"invalid query","detail":message})),
    )
}
