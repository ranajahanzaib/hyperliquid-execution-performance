use super::{
    ApiFailure as Failure, AppState, FilterValues, execution_storage_filters, query_error,
    query_slot, validate_filter_values,
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, NaiveDateTime};
use execution_storage::endpoints::{self, Analytics};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;

type ApiResult<T> = Result<T, Failure>;

fn bad(message: &str) -> Failure {
    query_error(message)
}
fn missing() -> Failure {
    (
        StatusCode::NOT_FOUND,
        Json(json!({"error":"resource not found"})),
    )
}
fn internal(error: impl std::fmt::Display) -> Failure {
    tracing::error!(%error, "analytical request failed");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"error":"analytical request failed"})),
    )
}

async fn run<T: Send + 'static>(
    state: AppState,
    work: impl FnOnce(PathBuf) -> ApiResult<T> + Send + 'static,
) -> ApiResult<T> {
    let permit = query_slot(&state)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        work(state.data_root)
    })
    .await
    .map_err(internal)?
}

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/metadata", get(metadata))
        .route("/api/v1/coverage", get(coverage))
        .route("/api/v1/markets/{id}", get(market))
        .route("/api/v1/markets/{id}/performance", get(market_performance))
        .route("/api/v1/executions/{id}/fills", get(fills))
        .route("/api/v1/executions/{id}/trajectory", get(trajectory))
        .route("/api/v1/executions/{id}/benchmarks", get(benchmarks))
        .route("/api/v1/executions/{id}/markouts", get(markouts))
        .route("/api/v1/executions/{id}/replay", get(replay))
        .route("/api/v1/analytics/costs", get(costs))
        .route("/api/v1/analytics/distributions", get(distributions))
        .route("/api/v1/analytics/heatmap", get(heatmap))
        .route("/api/v1/analytics/participation", get(participation))
        .route("/api/v1/analytics/markouts", get(aggregate_markouts))
        .route("/api/v1/compare", post(compare))
        .route("/api/v1/research", post(research))
        .route("/api/v1/data/manifest", get(coverage))
        .route("/api/v1/data/quality", get(quality))
        .route("/api/v1/data/ingestion-runs", get(ingestion_runs))
        .route("/api/v1/export/executions", get(export))
}

async fn metadata(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    run(state, |root| {
        Ok(Json(json!({
            "api_version": "v1", "methodology_version": "1",
            "cost_unit": "basis_points", "size_unit": "base_asset",
            "cost_sign": "positive_is_adverse", "markout_sign": "positive_is_favorable",
            "coverage": endpoints::coverage(&root),
            "markout_horizons_minutes": [1,5,15,30,60]
        })))
    })
    .await
}

async fn coverage(
    State(state): State<AppState>,
) -> ApiResult<Json<Vec<execution_storage::Coverage>>> {
    run(state, |root| Ok(Json(endpoints::coverage(&root)))).await
}

async fn market(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    validate_id(&id)?;
    run(state, move |root| {
        let filters = execution_storage::ExecutionFilters {
            market: Some(id.clone()),
            ..Default::default()
        };
        let rows = execution_storage::market_performance(&root, &filters).map_err(internal)?;
        if rows.is_empty() && !endpoints::market_exists(&root, &id).map_err(internal)? {
            return Err(missing());
        }
        Ok(Json(json!({"market": id, "cohorts": rows})))
    })
    .await
}

async fn market_performance(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(filters): Query<FilterValues>,
) -> ApiResult<Json<Vec<execution_storage::MarketPerformance>>> {
    validate_id(&id)?;
    validate_filter_values(&filters)?;
    let mut filters = execution_storage_filters(filters);
    filters.market = Some(id);
    run(state, move |root| {
        Ok(Json(
            execution_storage::market_performance(&root, &filters).map_err(internal)?,
        ))
    })
    .await
}

fn validate_id(id: &str) -> ApiResult<()> {
    if id.is_empty() || id.len() > 256 {
        return Err(bad("identifier must contain 1 to 256 bytes"));
    }
    Ok(())
}

#[derive(Deserialize, Default)]
struct Page {
    offset: Option<u64>,
    limit: Option<u64>,
}

fn page(params: &Page, max: u64) -> ApiResult<(u64, u64)> {
    let offset = params.offset.unwrap_or(0);
    let limit = params.limit.unwrap_or(100);
    if offset > 1_000_000 || !(1..=max).contains(&limit) {
        return Err(bad("invalid page offset or limit"));
    }
    Ok((offset, limit))
}

async fn fills(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(params): Query<Page>,
) -> ApiResult<Json<Value>> {
    validate_id(&id)?;
    let (offset, limit) = page(&params, 1000)?;
    run(state, move |root| {
        let detail = execution_storage::execution_detail(&root,&id,offset,limit,false).map_err(internal)?.ok_or_else(missing)?;
        Ok(Json(json!({"execution_id": id, "items": detail.fills, "total": detail.fill_count, "offset": offset, "limit": limit})))
    }).await
}

async fn trajectory(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    validate_id(&id)?;
    run(state, move |root| {
        let detail = execution_storage::execution_detail(&root,&id,0,1,true).map_err(internal)?.ok_or_else(missing)?;
        Ok(Json(json!({"execution_id":id,"market_series":detail.market_series,"truncated":detail.market_series_truncated})))
    }).await
}

async fn benchmarks(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    validate_id(&id)?;
    run(state, move |root| {
        let e = execution_storage::execution_summary(&root,&id).map_err(internal)?.ok_or_else(missing)?;
        Ok(Json(json!({"execution_id":id,"market_vwap":e.market_vwap,"market_trade_volume":e.market_trade_volume,
          "market_vwap_ex_twap":e.market_vwap_ex_twap,"market_trade_volume_ex_twap":e.market_trade_volume_ex_twap,
          "gross_cost_bps":e.gross_cost_bps,"gross_cost_bps_ex_twap":e.gross_cost_bps_ex_twap,
          "coverage":e.benchmark_coverage_status,"trade_id_match_coverage_pct":e.trade_id_match_coverage_pct})))
    }).await
}

async fn markouts(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    validate_id(&id)?;
    run(state, move |root| {
        let execution = execution_storage::execution_summary(&root, &id)
            .map_err(internal)?
            .ok_or_else(missing)?;
        let markouts = execution_storage::summary_markouts(&root, &execution).map_err(internal)?;
        Ok(Json(json!({"execution_id":id,"markouts":markouts})))
    })
    .await
}

#[derive(Deserialize, Default)]
struct Replay {
    offset: Option<u64>,
    limit: Option<u64>,
    from: Option<String>,
    to: Option<String>,
    include_market: Option<bool>,
}

fn timestamp(value: &str) -> Option<i64> {
    let normalized = value.replace(' ', "T");
    let normalized = if normalized.ends_with("+00") || normalized.ends_with("-00") {
        format!("{normalized}:00")
    } else {
        normalized
    };
    DateTime::parse_from_rfc3339(&normalized)
        .ok()
        .and_then(|v| v.timestamp_nanos_opt())
        .or_else(|| {
            NaiveDateTime::parse_from_str(&normalized, "%Y-%m-%dT%H:%M:%S%.f")
                .ok()
                .and_then(|v| v.and_utc().timestamp_nanos_opt())
        })
}

async fn replay(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(params): Query<Replay>,
) -> ApiResult<Json<Value>> {
    validate_id(&id)?;
    let (offset, limit) = page(
        &Page {
            offset: params.offset,
            limit: params.limit,
        },
        1000,
    )?;
    let from = params
        .from
        .as_deref()
        .map(|s| timestamp(s).ok_or_else(|| bad("from must be an ISO timestamp")))
        .transpose()?;
    let to = params
        .to
        .as_deref()
        .map(|s| timestamp(s).ok_or_else(|| bad("to must be an ISO timestamp")))
        .transpose()?;
    if matches!((from,to),(Some(a),Some(b)) if a>b) {
        return Err(bad("from must not exceed to"));
    }
    run(state, move |root| {
        let include_market = params.include_market.unwrap_or(true);
        let detail = execution_storage::execution_detail(&root,&id,offset,limit,include_market).map_err(internal)?.ok_or_else(missing)?;
        let end = to.or_else(|| detail.fills.last().and_then(|f| timestamp(&f.timestamp)));
        let series = detail.market_series.into_iter().filter(|p| {
            timestamp(&p.timestamp).zip(end).is_some_and(|(t, end)| t.saturating_add(60_000_000_000)<=end)
        }).collect::<Vec<_>>();
        let passed_end = to.is_some_and(|end| detail.fills.last().and_then(|f| timestamp(&f.timestamp)).is_some_and(|t| t>end));
        let events = detail.fills.into_iter().filter_map(|fill| {
            let time = timestamp(&fill.timestamp)?;
            if from.is_some_and(|v| time<v) || to.is_some_and(|v| time>v) { return None; }
            let market_vwap = series.iter().rev().find(|p| timestamp(&p.timestamp).is_some_and(|t| t.saturating_add(60_000_000_000)<=time)).and_then(|p| p.market_vwap.clone());
            let mut observed_fill = serde_json::to_value(&fill).ok()?;
            observed_fill.as_object_mut()?.remove("cumulative_pct");
            Some(json!({"timestamp":fill.timestamp,"fill":observed_fill,"market_vwap":market_vwap}))
        }).collect::<Vec<_>>();
        let next = (!passed_end && offset.saturating_add(limit)<detail.fill_count).then_some(offset+limit);
        let execution = detail.execution;
        Ok(Json(json!({"execution":{"execution_id":execution.execution_id,"market":execution.market,"venue":execution.venue,"start":execution.start,"quote_symbol":execution.quote_symbol},"events":events,"market_series":series,"next_offset":next,"market_series_truncated":detail.market_series_truncated})))
    }).await
}

struct AnalyticsQuery {
    filters: FilterValues,
    group_by: Option<String>,
    bucket_width: Option<f64>,
}

fn analytics_query(
    mut values: std::collections::HashMap<String, String>,
) -> ApiResult<AnalyticsQuery> {
    let group_by = values.remove("group_by");
    let bucket_width = values
        .remove("bucket_width")
        .map(|v| v.parse::<f64>().map_err(|_| bad("invalid bucket_width")))
        .transpose()?;
    let mut filters = serde_json::Map::new();
    for (key, value) in values {
        let numeric = matches!(
            key.as_str(),
            "min_notional"
                | "max_notional"
                | "min_duration_ms"
                | "max_duration_ms"
                | "min_participation_pct"
                | "max_participation_pct"
                | "min_cost_bps"
                | "max_cost_bps"
        );
        let value = if numeric {
            let number = value
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .ok_or_else(|| bad("invalid numeric filter"))?;
            Value::Number(number)
        } else {
            Value::String(value)
        };
        filters.insert(key, value);
    }
    let filters =
        serde_json::from_value(Value::Object(filters)).map_err(|_| bad("invalid filters"))?;
    Ok(AnalyticsQuery {
        filters,
        group_by,
        bucket_width,
    })
}

async fn aggregate(
    state: AppState,
    params: AnalyticsQuery,
    kind: Analytics,
) -> ApiResult<Json<Value>> {
    validate_filter_values(&params.filters)?;
    let group = params.group_by.unwrap_or_else(|| "market".into());
    if !matches!(group.as_str(), "market" | "venue" | "side" | "day") {
        return Err(bad("invalid group_by"));
    }
    let width = params.bucket_width.unwrap_or(5.0);
    if !width.is_finite() || !(0.01..=10000.0).contains(&width) {
        return Err(bad("invalid bucket_width"));
    }
    let benchmark = if params.filters.benchmark_type.as_deref() == Some("inclusive") {
        "inclusive"
    } else {
        "ex_twap"
    };
    let filters = execution_storage_filters(params.filters);
    run(state, move |root| {
        let mut rows = endpoints::analytics(&root, kind, &filters, &group, width).map_err(internal)?;
        let truncated = rows.len() > 1000;
        rows.truncate(1000);
        Ok(Json(
            json!({"benchmark_type":benchmark,"rows":rows,"truncated":truncated,"methodology_version":"1"}),
        ))
    })
    .await
}

macro_rules! aggregate_route {
    ($name:ident, $kind:ident) => {
        async fn $name(
            State(state): State<AppState>,
            Query(params): Query<std::collections::HashMap<String, String>>,
        ) -> ApiResult<Json<Value>> {
            aggregate(state, analytics_query(params)?, Analytics::$kind).await
        }
    };
}
aggregate_route!(costs, Costs);
aggregate_route!(distributions, Distributions);
aggregate_route!(heatmap, Heatmap);
aggregate_route!(participation, Participation);
aggregate_route!(aggregate_markouts, Markouts);

#[derive(Deserialize)]
struct Comparison {
    execution_ids: Vec<String>,
    benchmark_type: Option<String>,
}

fn validate_selection(
    ids: &[String],
    min: usize,
    max: usize,
    benchmark: Option<&str>,
) -> ApiResult<()> {
    if !(min..=max).contains(&ids.len()) || ids.iter().any(|id| validate_id(id).is_err()) {
        return Err(bad("invalid execution selection"));
    }
    let unique = ids.iter().collect::<std::collections::HashSet<_>>();
    if unique.len() != ids.len() {
        return Err(bad("execution identifiers must be unique"));
    }
    if benchmark.is_some_and(|v| !matches!(v, "inclusive" | "ex_twap")) {
        return Err(bad("invalid benchmark_type"));
    }
    Ok(())
}

async fn compare(
    State(state): State<AppState>,
    Json(body): Json<Comparison>,
) -> ApiResult<Json<Value>> {
    validate_selection(&body.execution_ids, 2, 20, body.benchmark_type.as_deref())?;
    run(state, move |root| {
        let filters = execution_storage::ExecutionFilters::default();
        let page = execution_storage::selected_executions(&root,&filters,0,20,&body.execution_ids).map_err(internal)?;
        if page.total as usize != body.execution_ids.len() { return Err(missing()); }
        let items = body.execution_ids.iter().filter_map(|id| page.items.iter().find(|e| &e.execution_id==id)).collect::<Vec<_>>();
        Ok(Json(json!({"items":items,"benchmark_type":body.benchmark_type.unwrap_or_else(|| "ex_twap".into())})))
    }).await
}

#[derive(Deserialize)]
struct Research {
    query: String,
    filters: Option<FilterValues>,
    execution_ids: Option<Vec<String>>,
    benchmark_type: Option<String>,
}

async fn research(
    State(state): State<AppState>,
    Json(body): Json<Research>,
) -> ApiResult<Json<Value>> {
    if body.query.len() > 256 {
        return Err(bad("query must be at most 256 bytes"));
    }
    let ids = body.execution_ids.unwrap_or_default();
    validate_selection(&ids, 0, 100, body.benchmark_type.as_deref())?;
    let mut filters = body.filters.unwrap_or_default();
    filters.q = Some(body.query.clone());
    if body.benchmark_type.is_some() {
        filters.benchmark_type = body.benchmark_type;
    }
    validate_filter_values(&filters)?;
    let filters = execution_storage_filters(filters);
    run(state, move |root| {
        let page = execution_storage::selected_executions(&root,&filters,0,250,&ids).map_err(internal)?;
        Ok(Json(json!({"query":body.query,"items":page.items,"total":page.total,
          "methodology":"Deterministic text search over market, venue, address and execution ID with the supplied filters."})))
    }).await
}

#[derive(Deserialize, Default)]
struct Quality {
    offset: Option<u64>,
    limit: Option<u64>,
    dataset: Option<String>,
    severity: Option<String>,
}

async fn quality(
    State(state): State<AppState>,
    Query(params): Query<Quality>,
) -> ApiResult<Json<Value>> {
    let (offset, limit) = page(
        &Page {
            offset: params.offset,
            limit: params.limit,
        },
        250,
    )?;
    if params.dataset.as_ref().is_some_and(|v| v.len() > 256)
        || params
            .severity
            .as_deref()
            .is_some_and(|v| !matches!(v, "info" | "warning" | "error"))
    {
        return Err(bad("invalid quality filter"));
    }
    run(state, move |root| {
        Ok(Json(
            endpoints::quality(
                &root,
                params.dataset.as_deref(),
                params.severity.as_deref(),
                offset,
                limit,
            )
            .map_err(internal)?,
        ))
    })
    .await
}

async fn ingestion_runs(
    State(state): State<AppState>,
    Query(params): Query<Page>,
) -> ApiResult<Json<Value>> {
    let (offset, limit) = page(&params, 250)?;
    run(state, move |root| {
        Ok(Json(
            endpoints::ingestion_runs(&root, offset, limit).map_err(internal)?,
        ))
    })
    .await
}

const EXPORT_COLUMNS: &[&str] = &[
    "execution_id",
    "address",
    "market",
    "venue",
    "side",
    "start",
    "end",
    "fill_count",
    "executed_size",
    "execution_vwap",
    "market_vwap",
    "market_trade_volume",
    "gross_cost_quote",
    "gross_cost_bps",
    "fees_quote",
    "all_in_cost_quote",
    "participation_pct",
    "quote_symbol",
    "market_vwap_ex_twap",
    "market_trade_volume_ex_twap",
    "gross_cost_quote_ex_twap",
    "gross_cost_bps_ex_twap",
    "all_in_cost_quote_ex_twap",
    "trade_id_match_coverage_pct",
    "benchmark_coverage_status",
];

fn csv_cell(value: &Value) -> String {
    let text = match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    format!("\"{}\"", text.replace('"', "\"\""))
}

async fn export(
    State(state): State<AppState>,
    Query(filters): Query<FilterValues>,
) -> ApiResult<Response> {
    validate_filter_values(&filters)?;
    let filters = execution_storage_filters(filters);
    let csv = run(state, move |root| {
        let snapshot = execution_storage::execution_snapshot(&root);
        let first = execution_storage::snapshot_executions(&snapshot, &filters, 0, 250)
            .map_err(internal)?;
        if first.total > 10_000 {
            return Err(bad("export exceeds 10000 rows; narrow the filters"));
        }
        let mut csv = EXPORT_COLUMNS.join(",");
        csv.push('\n');
        let mut offset = 0;
        let mut page = first;
        loop {
            for row in &page.items {
                let value = serde_json::to_value(row).map_err(internal)?;
                csv.push_str(
                    &EXPORT_COLUMNS
                        .iter()
                        .map(|key| csv_cell(&value[*key]))
                        .collect::<Vec<_>>()
                        .join(","),
                );
                csv.push('\n');
            }
            offset += page.items.len() as u64;
            if offset >= page.total || page.items.is_empty() {
                break;
            }
            page = execution_storage::snapshot_executions(&snapshot, &filters, offset, 250)
                .map_err(internal)?;
        }
        Ok(csv)
    })
    .await?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"executions.csv\"",
            ),
        ],
        csv,
    )
        .into_response())
}
