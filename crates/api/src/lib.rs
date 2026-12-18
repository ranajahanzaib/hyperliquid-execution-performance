use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Deserialize;
use std::{net::SocketAddr, path::PathBuf, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    sync::{OwnedSemaphorePermit, Semaphore},
};
use tower_http::{
    compression::CompressionLayer,
    cors::{AllowOrigin, CorsLayer},
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};

const OPENAPI: &str = include_str!("../../../docs/openapi.yaml");
const MAX_QUERY_BYTES: usize = 2048;
const MAX_QUERY_PARAMETERS: usize = 32;

#[derive(Clone)]
struct AppState {
    data_root: PathBuf,
    query_slots: Arc<Semaphore>,
}

fn query_slot(
    state: &AppState,
) -> Result<OwnedSemaphorePermit, (StatusCode, Json<serde_json::Value>)> {
    state.query_slots.clone().try_acquire_owned().map_err(|_| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({"error":"analytical query capacity reached"})),
        )
    })
}
pub fn app(data_root: PathBuf) -> Result<Router, Box<dyn std::error::Error>> {
    let state = AppState {
        data_root,
        query_slots: Arc::new(Semaphore::new(4)),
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
        .merge(analytics::router())
        .with_state(state)
        .layer(middleware::from_fn(cache_policy))
        .layer(middleware::from_fn(query_complexity_limit))
        .layer(CompressionLayer::new().gzip(true))
        .layer(PropagateRequestIdLayer::new(request_id_header.clone()))
        .layer(SetRequestIdLayer::new(request_id_header, MakeRequestUuid))
        .layer(TraceLayer::new_for_http())
        .layer(cors_layer()?);
    Ok(app)
}

pub async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let data_root = std::env::var_os("EXECUTION_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data"));
    let app = app(data_root)?;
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
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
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
        || path.contains("/export/")
        || path.ends_with("/compare")
        || path.ends_with("/research")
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
struct FilterValues {
    market: Option<String>,
    venue: Option<String>,
    side: Option<String>,
    period: Option<String>,
    q: Option<String>,
    min_notional: Option<f64>,
    max_notional: Option<f64>,
    min_duration_ms: Option<f64>,
    max_duration_ms: Option<f64>,
    min_participation_pct: Option<f64>,
    max_participation_pct: Option<f64>,
    min_cost_bps: Option<f64>,
    max_cost_bps: Option<f64>,
    benchmark_type: Option<String>,
    coverage: Option<String>,
}
#[derive(Deserialize, Default)]
struct Filters {
    #[serde(flatten)]
    values: FilterValues,
}
#[derive(Deserialize, Default)]
struct DetailFilters {
    offset: Option<u64>,
    limit: Option<u64>,
    include_analysis: Option<bool>,
}
#[derive(Deserialize, Default)]
struct ExecutionFilters {
    #[serde(flatten)]
    values: FilterValues,
    offset: Option<u64>,
    limit: Option<u64>,
}

fn validate_filter_values(
    filters: &FilterValues,
) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    if [
        filters.market.as_deref(),
        filters.venue.as_deref(),
        filters.side.as_deref(),
        filters.period.as_deref(),
        filters.q.as_deref(),
        filters.benchmark_type.as_deref(),
        filters.coverage.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| value.len() > 256)
    {
        return Err(query_error("filter values must be at most 256 bytes"));
    }
    if filters
        .period
        .as_deref()
        .is_some_and(|value| !matches!(value, "7d" | "30d" | "90d" | "all"))
        || filters
            .side
            .as_deref()
            .is_some_and(|value| !matches!(value, "all" | "buy" | "sell" | "mixed"))
        || filters
            .benchmark_type
            .as_deref()
            .is_some_and(|value| !matches!(value, "any" | "inclusive" | "ex_twap"))
        || filters
            .coverage
            .as_deref()
            .is_some_and(|value| !matches!(value, "any" | "complete" | "partial" | "unavailable"))
    {
        return Err(query_error("one or more categorical filters are invalid"));
    }
    for (name, lower, upper, nonnegative) in [
        ("notional", filters.min_notional, filters.max_notional, true),
        (
            "duration",
            filters.min_duration_ms,
            filters.max_duration_ms,
            true,
        ),
        (
            "participation",
            filters.min_participation_pct,
            filters.max_participation_pct,
            true,
        ),
        ("cost", filters.min_cost_bps, filters.max_cost_bps, false),
    ] {
        if [lower, upper]
            .into_iter()
            .flatten()
            .any(|value| !value.is_finite() || (nonnegative && value < 0.0))
            || matches!((lower, upper), (Some(min), Some(max)) if min > max)
        {
            return Err(query_error(&format!("{name} range is invalid")));
        }
    }
    Ok(())
}

fn overview_storage_filters(values: FilterValues) -> execution_storage::OverviewFilters {
    execution_storage::OverviewFilters {
        market: values.market,
        venue: values.venue,
        side: values.side,
        period: values.period,
        query: values.q,
        min_notional: values.min_notional,
        max_notional: values.max_notional,
        min_duration_ms: values.min_duration_ms,
        max_duration_ms: values.max_duration_ms,
        min_participation_pct: values.min_participation_pct,
        max_participation_pct: values.max_participation_pct,
        min_cost_bps: values.min_cost_bps,
        max_cost_bps: values.max_cost_bps,
        benchmark_type: values.benchmark_type,
        coverage: values.coverage,
    }
}

fn execution_storage_filters(values: FilterValues) -> execution_storage::ExecutionFilters {
    execution_storage::ExecutionFilters {
        market: values.market,
        venue: values.venue,
        side: values.side,
        period: values.period,
        query: values.q,
        min_notional: values.min_notional,
        max_notional: values.max_notional,
        min_duration_ms: values.min_duration_ms,
        max_duration_ms: values.max_duration_ms,
        min_participation_pct: values.min_participation_pct,
        max_participation_pct: values.max_participation_pct,
        min_cost_bps: values.min_cost_bps,
        max_cost_bps: values.max_cost_bps,
        benchmark_type: values.benchmark_type,
        coverage: values.coverage,
    }
}
async fn overview(
    State(state): State<AppState>,
    Query(filters): Query<Filters>,
) -> Result<Json<execution_storage::Overview>, (StatusCode, Json<serde_json::Value>)> {
    let permit = query_slot(&state)?;
    let root = state.data_root;
    validate_filter_values(&filters.values)?;
    let filters = overview_storage_filters(filters.values);
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        execution_storage::overview(&root, &filters)
    })
    .await;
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
    validate_filter_values(&filters.values)?;
    let permit = query_slot(&state)?;
    let root = state.data_root;
    let filter = execution_storage_filters(filters.values);
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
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
    let permit = query_slot(&state)?;
    let root = state.data_root;
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        execution_storage::execution_detail(
            &root,
            &id,
            filters.offset.unwrap_or(0),
            filters.limit.unwrap_or(250),
            filters.include_analysis.unwrap_or(true),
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
    validate_filter_values(&filters.values)?;
    let permit = query_slot(&state)?;
    let root = state.data_root;
    let filter = execution_storage_filters(filters.values);
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        execution_storage::market_performance(&root, &filter)
    })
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
mod analytics;

type ApiFailure = (StatusCode, Json<serde_json::Value>);
