mod analytics;
pub mod endpoints;
mod query;

pub use analytics::current as analytics_directory;
use duckdb::{Connection, Result as DuckResult, params_from_iter, types::Value};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Read Parquet footer metadata and return its declared row count.
pub fn validate_parquet_file(path: &Path) -> Result<u64, Box<dyn std::error::Error>> {
    if !path.is_file() {
        return Err(format!("Parquet file does not exist: {}", path.display()).into());
    }
    let connection = query::acquire()?;
    let rows = connection.query_row(
        "SELECT coalesce(sum(row_group_num_rows), 0)::UBIGINT FROM (SELECT DISTINCT row_group_id,row_group_num_rows FROM parquet_metadata(?))",
        duckdb::params![path.to_string_lossy().as_ref()],
        |row| row.get(0),
    )?;
    Ok(rows)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ExecutionRow {
    pub execution_id: String,
    pub address: String,
    pub market: String,
    pub venue: String,
    pub side: String,
    pub start: String,
    pub end: String,
    pub fill_count: u64,
    pub executed_size: String,
    pub execution_vwap: String,
    pub market_vwap: Option<String>,
    pub market_trade_volume: Option<String>,
    pub gross_cost_quote: Option<String>,
    pub gross_cost_bps: Option<String>,
    pub fees_quote: Option<String>,
    pub all_in_cost_quote: Option<String>,
    pub participation_pct: Option<String>,
    pub quote_symbol: String,
    pub market_vwap_ex_twap: Option<String>,
    pub market_trade_volume_ex_twap: Option<String>,
    pub gross_cost_quote_ex_twap: Option<String>,
    pub gross_cost_bps_ex_twap: Option<String>,
    pub all_in_cost_quote_ex_twap: Option<String>,
    pub trade_id_match_coverage_pct: Option<String>,
    pub benchmark_coverage_status: String,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChildFill {
    pub timestamp: String,
    pub child_order_id: Option<String>,
    pub trade_id: Option<String>,
    pub transaction_hash: Option<String>,
    pub side: String,
    pub price: String,
    pub quantity: String,
    pub notional: String,
    pub fee: Option<String>,
    pub fee_currency: Option<String>,
    pub maker_taker: Option<String>,
    pub cumulative_size: String,
    pub cumulative_vwap: String,
    pub cumulative_pct: String,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ExecutionDetail {
    pub execution: ExecutionRow,
    pub fills: Vec<ChildFill>,
    pub fill_count: u64,
    pub offset: u64,
    pub limit: u64,
    pub fee_breakdown: Vec<FeeBreakdown>,
    pub maker_taker_breakdown: Vec<MakerTakerBreakdown>,
    pub market_series: Vec<MarketSeriesPoint>,
    pub market_series_truncated: bool,
    pub markouts: Vec<ExecutionMarkout>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct FeeBreakdown {
    pub currency: String,
    pub amount: String,
    pub fill_count: u64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct MakerTakerBreakdown {
    pub classification: String,
    pub fill_count: u64,
    pub executed_size: String,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MarketSeriesPoint {
    pub timestamp: String,
    pub market_vwap: Option<String>,
    pub market_volume: Option<String>,
    pub market_quote_volume: Option<String>,
    pub cumulative_market_volume: Option<String>,
    pub cumulative_execution_size: Option<String>,
    pub cumulative_participation_pct: Option<String>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ExecutionMarkout {
    pub horizon_minutes: u32,
    pub observation_time: Option<String>,
    pub reference: String,
    pub price: Option<String>,
    pub favorable_move_quote: Option<String>,
    pub favorable_move_bps: Option<String>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ExecutionPage {
    pub items: Vec<ExecutionRow>,
    pub total: u64,
    pub offset: u64,
    pub limit: u64,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Coverage {
    pub dataset: String,
    pub source_revision: String,
    pub first_timestamp: Option<String>,
    pub last_timestamp: Option<String>,
    pub row_count: u64,
    pub file_count: u64,
    pub bytes: u64,
    pub last_ingested_at: Option<String>,
    pub files: Vec<SourceFile>,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SourceFile {
    pub path: String,
    pub revision: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub retrieved_at: Option<String>,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VenueCount {
    pub venue: String,
    pub order_count: u64,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OverviewStats {
    pub total_orders: u64,
    pub benchmarked_orders: u64,
    pub median_cost_bps: Option<String>,
    pub complete_benchmark_orders: u64,
    pub partial_benchmark_orders: u64,
    pub unavailable_benchmark_orders: u64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Overview {
    pub coverage: Vec<Coverage>,
    pub executions: Vec<ExecutionRow>,
    pub markets: Vec<String>,
    pub venue_counts: Vec<VenueCount>,
    pub stats: OverviewStats,
    pub cost_series: Vec<CostPoint>,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CostPoint {
    pub date: String,
    pub median_bps: String,
    pub p75_bps: String,
    pub sample_size: u64,
}
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MarketPerformance {
    pub market: String,
    pub venue: String,
    pub quote_symbol: String,
    pub execution_count: u64,
    pub benchmarked_execution_count: u64,
    pub executed_notional: String,
    pub median_cost_bps: Option<String>,
    pub notional_weighted_cost_bps: Option<String>,
    pub favorable_execution_rate_pct: Option<String>,
    pub median_observed_duration_ms: Option<String>,
}
#[derive(Default)]
pub struct OverviewFilters {
    pub market: Option<String>,
    pub venue: Option<String>,
    pub side: Option<String>,
    pub period: Option<String>,
    pub query: Option<String>,
    pub min_notional: Option<f64>,
    pub max_notional: Option<f64>,
    pub min_duration_ms: Option<f64>,
    pub max_duration_ms: Option<f64>,
    pub min_participation_pct: Option<f64>,
    pub max_participation_pct: Option<f64>,
    pub min_cost_bps: Option<f64>,
    pub max_cost_bps: Option<f64>,
    pub benchmark_type: Option<String>,
    pub coverage: Option<String>,
}
#[derive(Default)]
pub struct ExecutionFilters {
    pub market: Option<String>,
    pub venue: Option<String>,
    pub side: Option<String>,
    pub period: Option<String>,
    pub query: Option<String>,
    pub min_notional: Option<f64>,
    pub max_notional: Option<f64>,
    pub min_duration_ms: Option<f64>,
    pub max_duration_ms: Option<f64>,
    pub min_participation_pct: Option<f64>,
    pub max_participation_pct: Option<f64>,
    pub min_cost_bps: Option<f64>,
    pub max_cost_bps: Option<f64>,
    pub benchmark_type: Option<String>,
    pub coverage: Option<String>,
}

/// Add partition-wide duplicate and identifier-conflict flags, then write a separate rejection sink.
pub fn finalize_normalized_file(
    input: &Path,
    normalized: &Path,
    rejected: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let normalized_temp = normalized.with_extension("parquet.part");
    let rejected_temp = rejected.with_extension("parquet.part");
    if let Some(parent) = normalized.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = rejected.parent() {
        fs::create_dir_all(parent)?;
    }
    for path in [&normalized_temp, &rejected_temp] {
        if path.exists() {
            fs::remove_file(path)?;
        }
    }
    let input = sql_path(input);
    let normalized_temp_sql = sql_path(&normalized_temp);
    let rejected_temp_sql = sql_path(&rejected_temp);
    let conn = Connection::open_in_memory()?;
    conn.execute_batch(&format!(
        r#"
        CREATE TEMP TABLE tagged AS
          WITH identified AS (
            SELECT *,
              count(*) OVER (PARTITION BY fill_id) AS identifier_count,
              count(DISTINCT (coin, dex, asset_class, quote_symbol, timestamp, address, price, size, side, fee, fee_token, twap_id, order_id, trade_id, tx_hash, is_liquidation, crossed))
                OVER (PARTITION BY fill_id) AS payload_count,
              row_number() OVER (
                PARTITION BY fill_id
                ORDER BY (coin, dex, asset_class, quote_symbol, timestamp, address, price, size, side, fee, fee_token, twap_id, order_id, trade_id, tx_hash, is_liquidation, crossed)
              ) AS fill_occurrence
            FROM read_parquet('{input}')
          ), flagged AS (
            SELECT *,
              fill_id IS NOT NULL AND identifier_count > 1 AS is_duplicate_record,
              fill_id IS NOT NULL AND payload_count > 1 AS has_identifier_conflict,
              fill_id IS NOT NULL AND identifier_count > 1 AND payload_count = 1 AND fill_occurrence > 1 AS is_duplicate_copy
            FROM identified
          ), rejected AS (
            SELECT *,
              (NOT coalesce(is_valid_trade, false) OR has_identifier_conflict OR is_duplicate_copy) AS is_rejected,
              concat_ws(';',
                CASE WHEN NOT coalesce(is_valid_trade, false) THEN 'invalid_trade' END,
                CASE WHEN has_identifier_conflict THEN 'identifier_conflict' END,
                CASE WHEN is_duplicate_copy THEN 'duplicate_record' END
              ) AS rejection_reason
            FROM flagged
          )
          SELECT * EXCLUDE (identifier_count, payload_count, fill_occurrence) FROM rejected
        "#
    ))?;
    conn.execute_batch(&format!("COPY (SELECT * EXCLUDE (is_rejected, rejection_reason) FROM tagged WHERE NOT is_rejected) TO '{normalized_temp_sql}' (FORMAT PARQUET, COMPRESSION ZSTD); COPY (SELECT * FROM tagged WHERE is_rejected) TO '{rejected_temp_sql}' (FORMAT PARQUET, COMPRESSION ZSTD)"))?;
    fs::rename(&normalized_temp, normalized)?;
    if rejected_temp.exists() {
        fs::rename(&rejected_temp, rejected)?;
    }
    Ok(())
}

struct FilterCriteria<'a> {
    market: Option<&'a str>,
    venue: Option<&'a str>,
    side: Option<&'a str>,
    period: Option<&'a str>,
    query: Option<&'a str>,
    min_notional: Option<f64>,
    max_notional: Option<f64>,
    min_duration_ms: Option<f64>,
    max_duration_ms: Option<f64>,
    min_participation_pct: Option<f64>,
    max_participation_pct: Option<f64>,
    min_cost_bps: Option<f64>,
    max_cost_bps: Option<f64>,
    benchmark_type: Option<&'a str>,
    coverage: Option<&'a str>,
}

impl<'a> From<&'a OverviewFilters> for FilterCriteria<'a> {
    fn from(filters: &'a OverviewFilters) -> Self {
        Self {
            market: filters.market.as_deref(),
            venue: filters.venue.as_deref(),
            side: filters.side.as_deref(),
            period: filters.period.as_deref(),
            query: filters.query.as_deref(),
            min_notional: filters.min_notional,
            max_notional: filters.max_notional,
            min_duration_ms: filters.min_duration_ms,
            max_duration_ms: filters.max_duration_ms,
            min_participation_pct: filters.min_participation_pct,
            max_participation_pct: filters.max_participation_pct,
            min_cost_bps: filters.min_cost_bps,
            max_cost_bps: filters.max_cost_bps,
            benchmark_type: filters.benchmark_type.as_deref(),
            coverage: filters.coverage.as_deref(),
        }
    }
}

impl<'a> From<&'a ExecutionFilters> for FilterCriteria<'a> {
    fn from(filters: &'a ExecutionFilters) -> Self {
        Self {
            market: filters.market.as_deref(),
            venue: filters.venue.as_deref(),
            side: filters.side.as_deref(),
            period: filters.period.as_deref(),
            query: filters.query.as_deref(),
            min_notional: filters.min_notional,
            max_notional: filters.max_notional,
            min_duration_ms: filters.min_duration_ms,
            max_duration_ms: filters.max_duration_ms,
            min_participation_pct: filters.min_participation_pct,
            max_participation_pct: filters.max_participation_pct,
            min_cost_bps: filters.min_cost_bps,
            max_cost_bps: filters.max_cost_bps,
            benchmark_type: filters.benchmark_type.as_deref(),
            coverage: filters.coverage.as_deref(),
        }
    }
}

struct BoundFilter {
    sql: String,
    values: Vec<Value>,
}

impl BoundFilter {
    fn bind(&mut self, value: impl Into<Value>) -> String {
        self.values.push(value.into());
        format!("${}", self.values.len())
    }
}

fn execution_filter_clause(path: &str, filters: &FilterCriteria<'_>) -> BoundFilter {
    let mut bound = BoundFilter {
        sql: String::new(),
        values: vec![Value::Text(path.to_owned())],
    };
    let mut clauses = Vec::new();
    for (column, value) in [
        ("market", filters.market),
        ("venue", filters.venue),
        ("side", filters.side),
    ] {
        if let Some(value) = value.filter(|value| !value.is_empty() && *value != "all") {
            let parameter = bound.bind(Value::Text(value.to_owned()));
            clauses.push(format!("{column}={parameter}"));
        }
    }
    if let Some(days) = filters.period.and_then(|value| match value {
        "7d" => Some(7),
        "30d" => Some(30),
        "90d" => Some(90),
        _ => None,
    }) {
        clauses.push(format!("CAST(end_at AS TIMESTAMP)>=(SELECT CAST(max(end_at) AS TIMESTAMP)-INTERVAL '{days} days' FROM read_parquet($1))"));
    }
    if let Some(value) = filters.query.filter(|value| !value.is_empty()) {
        let parameter = bound.bind(Value::Text(value.to_lowercase()));
        clauses.push(format!("(contains(lower(market),{parameter}) OR contains(lower(venue),{parameter}) OR contains(lower(address),{parameter}) OR contains(lower(execution_id),{parameter}))"));
    }
    let benchmark_cost = if filters.benchmark_type == Some("inclusive") {
        "gross_cost_bps"
    } else {
        "gross_cost_bps_ex_twap"
    };
    if filters.benchmark_type.is_some_and(|value| value != "any") {
        clauses.push(format!("{benchmark_cost} IS NOT NULL"));
    }
    if let Some(value) = filters
        .coverage
        .filter(|value| !value.is_empty() && *value != "any")
    {
        let parameter = bound.bind(Value::Text(value.to_owned()));
        clauses.push(format!("benchmark_coverage_status={parameter}"));
    }
    for (expression, lower, upper) in [
        (
            "executed_size * execution_vwap",
            filters.min_notional,
            filters.max_notional,
        ),
        (
            "epoch_ms(end_at)-epoch_ms(start)",
            filters.min_duration_ms,
            filters.max_duration_ms,
        ),
        (
            "participation_pct",
            filters.min_participation_pct,
            filters.max_participation_pct,
        ),
        (benchmark_cost, filters.min_cost_bps, filters.max_cost_bps),
    ] {
        if let Some(value) = lower.filter(|value| value.is_finite()) {
            let parameter = bound.bind(Value::Double(value));
            clauses.push(format!("{expression}>={parameter}"));
        }
        if let Some(value) = upper.filter(|value| value.is_finite()) {
            let parameter = bound.bind(Value::Double(value));
            clauses.push(format!("{expression}<={parameter}"));
        }
    }
    bound.sql = if clauses.is_empty() {
        "true".into()
    } else {
        clauses.join(" AND ")
    };
    bound
}

impl OverviewFilters {
    fn clause(&self, path: &str) -> BoundFilter {
        execution_filter_clause(path, &FilterCriteria::from(self))
    }
}

impl ExecutionFilters {
    fn clause(&self, path: &str) -> BoundFilter {
        execution_filter_clause(path, &FilterCriteria::from(self))
    }
}

pub fn execution_snapshot(data_root: &Path) -> PathBuf {
    analytics_directory(data_root)
        .map(|generation| generation.join("executions.parquet"))
        .unwrap_or_else(|| data_root.join("processed/executions.parquet"))
}

/// List reconstructed executions using bounded, server-side filters and stable ordering.
pub fn list_executions(
    data_root: &Path,
    filters: &ExecutionFilters,
    offset: u64,
    limit: u64,
) -> DuckResult<ExecutionPage> {
    selected_executions(data_root, filters, offset, limit, &[])
}

pub fn selected_executions(
    data_root: &Path,
    filters: &ExecutionFilters,
    offset: u64,
    limit: u64,
    ids: &[String],
) -> DuckResult<ExecutionPage> {
    query_executions(&execution_snapshot(data_root), filters, offset, limit, ids)
}

pub fn snapshot_executions(
    path: &Path,
    filters: &ExecutionFilters,
    offset: u64,
    limit: u64,
) -> DuckResult<ExecutionPage> {
    query_executions(path, filters, offset, limit, &[])
}

pub fn execution_summary(data_root: &Path, id: &str) -> DuckResult<Option<ExecutionRow>> {
    let page = selected_executions(data_root, &ExecutionFilters::default(), 0, 1, &[id.into()])?;
    Ok(page.items.into_iter().next())
}

pub fn summary_markouts(
    data_root: &Path,
    execution: &ExecutionRow,
) -> DuckResult<Vec<ExecutionMarkout>> {
    let conn = query::acquire()?;
    let generation = analytics_directory(data_root);
    execution_markouts(&conn, data_root, execution, generation.as_deref())
}

fn query_executions(
    rows_path: &Path,
    filters: &ExecutionFilters,
    offset: u64,
    limit: u64,
    ids: &[String],
) -> DuckResult<ExecutionPage> {
    let limit = limit.clamp(1, 250);
    if !rows_path.exists() {
        return Ok(ExecutionPage {
            items: vec![],
            total: 0,
            offset,
            limit,
        });
    }
    let conn = query::acquire()?;
    let path = rows_path.to_string_lossy();
    let mut bound = filters.clause(&path);
    if !ids.is_empty() {
        let parameters = ids
            .iter()
            .map(|id| bound.bind(Value::Text(id.clone())))
            .collect::<Vec<_>>();
        bound
            .sql
            .push_str(&format!(" AND execution_id IN ({})", parameters.join(",")));
    }
    let clause = &bound.sql;
    let total = conn.query_row(
        &format!("SELECT count(*)::UBIGINT FROM read_parquet($1) WHERE {clause}"),
        params_from_iter(&bound.values),
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare(&format!("SELECT execution_id,address,market,venue,side,start::VARCHAR,end_at::VARCHAR,fill_count::UBIGINT,executed_size::VARCHAR,execution_vwap::VARCHAR,market_vwap::VARCHAR,market_trade_volume::VARCHAR,gross_cost_quote::VARCHAR,gross_cost_bps::VARCHAR,fees_quote::VARCHAR,all_in_cost_quote::VARCHAR,participation_pct::VARCHAR,quote_symbol,market_vwap_ex_twap::VARCHAR,market_trade_volume_ex_twap::VARCHAR,gross_cost_quote_ex_twap::VARCHAR,gross_cost_bps_ex_twap::VARCHAR,all_in_cost_quote_ex_twap::VARCHAR,trade_id_match_coverage_pct::VARCHAR,benchmark_coverage_status FROM read_parquet($1) WHERE {clause} ORDER BY end_at DESC, execution_id ASC LIMIT {limit} OFFSET {offset}"))?;
    let items = stmt
        .query_map(params_from_iter(&bound.values), |row| {
            Ok(ExecutionRow {
                execution_id: row.get(0)?,
                address: row.get(1)?,
                market: row.get(2)?,
                venue: row.get(3)?,
                side: row.get(4)?,
                start: row.get(5)?,
                end: row.get(6)?,
                fill_count: row.get(7)?,
                executed_size: row.get(8)?,
                execution_vwap: row.get(9)?,
                market_vwap: row.get(10)?,
                market_trade_volume: row.get(11)?,
                gross_cost_quote: row.get(12)?,
                gross_cost_bps: row.get(13)?,
                fees_quote: row.get(14)?,
                all_in_cost_quote: row.get(15)?,
                participation_pct: row.get(16)?,
                quote_symbol: row.get(17)?,
                market_vwap_ex_twap: row.get(18)?,
                market_trade_volume_ex_twap: row.get(19)?,
                gross_cost_quote_ex_twap: row.get(20)?,
                gross_cost_bps_ex_twap: row.get(21)?,
                all_in_cost_quote_ex_twap: row.get(22)?,
                trade_id_match_coverage_pct: row.get(23)?,
                benchmark_coverage_status: row.get(24)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ExecutionPage {
        items,
        total,
        offset,
        limit,
    })
}

/// Return a reconstructed execution and a bounded page of its original child fills.
pub fn execution_detail(
    data_root: &Path,
    execution_id: &str,
    offset: u64,
    limit: u64,
    include_analysis: bool,
) -> DuckResult<Option<ExecutionDetail>> {
    let generation = analytics_directory(data_root);
    let rows_path = generation
        .as_ref()
        .map(|path| path.join("executions.parquet"))
        .unwrap_or_else(|| data_root.join("processed/executions.parquet"));
    if !rows_path.exists() {
        return Ok(None);
    }
    let Some((venue, address, market, twap_id)) = parse_execution_id(execution_id) else {
        return Ok(None);
    };
    let conn = query::acquire()?;
    let path = rows_path.to_string_lossy();
    let mut stmt = conn.prepare("SELECT execution_id,address,market,venue,side,start::VARCHAR,end_at::VARCHAR,fill_count::UBIGINT,executed_size::VARCHAR,execution_vwap::VARCHAR,market_vwap::VARCHAR,market_trade_volume::VARCHAR,gross_cost_quote::VARCHAR,gross_cost_bps::VARCHAR,fees_quote::VARCHAR,all_in_cost_quote::VARCHAR,participation_pct::VARCHAR,quote_symbol,market_vwap_ex_twap::VARCHAR,market_trade_volume_ex_twap::VARCHAR,gross_cost_quote_ex_twap::VARCHAR,gross_cost_bps_ex_twap::VARCHAR,all_in_cost_quote_ex_twap::VARCHAR,trade_id_match_coverage_pct::VARCHAR,benchmark_coverage_status FROM read_parquet($1) WHERE execution_id=$2 LIMIT 1")?;
    let mut rows = stmt.query(duckdb::params![path.as_ref(), execution_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let execution = ExecutionRow {
        execution_id: row.get(0)?,
        address: row.get(1)?,
        market: row.get(2)?,
        venue: row.get(3)?,
        side: row.get(4)?,
        start: row.get(5)?,
        end: row.get(6)?,
        fill_count: row.get(7)?,
        executed_size: row.get(8)?,
        execution_vwap: row.get(9)?,
        market_vwap: row.get(10)?,
        market_trade_volume: row.get(11)?,
        gross_cost_quote: row.get(12)?,
        gross_cost_bps: row.get(13)?,
        fees_quote: row.get(14)?,
        all_in_cost_quote: row.get(15)?,
        participation_pct: row.get(16)?,
        quote_symbol: row.get(17)?,
        market_vwap_ex_twap: row.get(18)?,
        market_trade_volume_ex_twap: row.get(19)?,
        gross_cost_quote_ex_twap: row.get(20)?,
        gross_cost_bps_ex_twap: row.get(21)?,
        all_in_cost_quote_ex_twap: row.get(22)?,
        trade_id_match_coverage_pct: row.get(23)?,
        benchmark_coverage_status: row.get(24)?,
    };
    let raw = data_root.join("raw/twap_fills");
    let normalized = data_root.join("normalized/twap_fills");
    let source = if has_complete_mirror(&raw, &normalized) {
        normalized
    } else {
        raw
    };
    let source_path = source.join("**/*.parquet").to_string_lossy().into_owned();
    let count = conn.query_row("SELECT count(*)::UBIGINT FROM read_parquet($1, union_by_name=true) WHERE lower(dex)=$2 AND lower(address)=$3 AND coin=$4 AND CAST(twap_id AS VARCHAR)=$5 AND coalesce(is_liquidation,false)=false AND asset_class='perp' AND lower(side) IN ('buy','sell') AND price>0 AND size>0", duckdb::params![source_path, venue, address, market, twap_id], |r|r.get(0))?;
    let limit = limit.clamp(1, 1000);
    let mut schema = conn.prepare("DESCRIBE SELECT * FROM read_parquet($1, union_by_name=true)")?;
    let columns = schema
        .query_map(duckdb::params![source_path], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let maker_expr = if columns.iter().any(|name| name == "maker_taker") {
        "lower(maker_taker::VARCHAR)"
    } else if columns.iter().any(|name| name == "is_maker") {
        "CASE WHEN is_maker THEN 'maker' WHEN is_maker IS FALSE THEN 'taker' END"
    } else {
        "NULL::VARCHAR"
    };
    let mut stmt = conn.prepare(&format!("SELECT timestamp::VARCHAR,order_id::VARCHAR,trade_id::VARCHAR,tx_hash::VARCHAR,lower(side),price::VARCHAR,size::VARCHAR,(price*size)::VARCHAR,fee::VARCHAR,fee_token::VARCHAR,{maker_expr},(sum(size) OVER fill_order)::VARCHAR,(sum(price*size) OVER fill_order / nullif(sum(size) OVER fill_order,0))::VARCHAR,(sum(size) OVER fill_order / nullif(sum(size) OVER (),0)*100)::VARCHAR FROM read_parquet($1, union_by_name=true) WHERE lower(dex)=$2 AND lower(address)=$3 AND coin=$4 AND CAST(twap_id AS VARCHAR)=$5 AND coalesce(is_liquidation,false)=false AND asset_class='perp' AND lower(side) IN ('buy','sell') AND price>0 AND size>0 WINDOW fill_order AS (ORDER BY timestamp,trade_id ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) ORDER BY timestamp,trade_id LIMIT $6 OFFSET $7"))?;
    let fills = stmt
        .query_map(
            duckdb::params![source_path, venue, address, market, twap_id, limit, offset],
            |r| {
                Ok(ChildFill {
                    timestamp: r.get(0)?,
                    child_order_id: r.get(1)?,
                    trade_id: r.get(2)?,
                    transaction_hash: r.get(3)?,
                    side: r.get(4)?,
                    price: r.get(5)?,
                    quantity: r.get(6)?,
                    notional: r.get(7)?,
                    fee: r.get(8)?,
                    fee_currency: r.get(9)?,
                    maker_taker: r.get(10)?,
                    cumulative_size: r.get(11)?,
                    cumulative_vwap: r.get(12)?,
                    cumulative_pct: r.get(13)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let fee_breakdown = if include_analysis {
        execution_fee_breakdown(&conn, &source_path, &venue, &address, &market, &twap_id)?
    } else {
        vec![]
    };
    let maker_taker_breakdown = if include_analysis {
        execution_maker_taker_breakdown(
            &conn,
            &source_path,
            &venue,
            &address,
            &market,
            &twap_id,
            maker_expr,
        )?
    } else {
        vec![]
    };
    let market_series = if include_analysis {
        execution_market_series(&conn, data_root, &execution, generation.as_deref())?
    } else {
        vec![]
    };
    let markouts = if include_analysis {
        execution_markouts(&conn, data_root, &execution, generation.as_deref())?
    } else {
        vec![]
    };
    let market_series_truncated = market_series.len() >= 5000;
    Ok(Some(ExecutionDetail {
        execution,
        fills,
        fill_count: count,
        offset,
        limit,
        fee_breakdown,
        maker_taker_breakdown,
        market_series,
        market_series_truncated,
        markouts,
    }))
}

fn execution_fee_breakdown(
    conn: &Connection,
    source_path: &str,
    venue: &str,
    address: &str,
    market: &str,
    twap_id: &str,
) -> DuckResult<Vec<FeeBreakdown>> {
    let mut stmt = conn.prepare("SELECT coalesce(fee_token::VARCHAR,'unknown'),sum(fee)::VARCHAR,count(*)::UBIGINT FROM read_parquet($1,union_by_name=true) WHERE lower(dex)=$2 AND lower(address)=$3 AND coin=$4 AND CAST(twap_id AS VARCHAR)=$5 AND coalesce(is_liquidation,false)=false AND asset_class='perp' AND lower(side) IN ('buy','sell') AND price>0 AND size>0 AND fee IS NOT NULL GROUP BY fee_token ORDER BY fee_token")?;
    stmt.query_map(
        duckdb::params![source_path, venue, address, market, twap_id],
        |row| {
            Ok(FeeBreakdown {
                currency: row.get(0)?,
                amount: row.get(1)?,
                fill_count: row.get(2)?,
            })
        },
    )?
    .collect()
}

fn execution_maker_taker_breakdown(
    conn: &Connection,
    source_path: &str,
    venue: &str,
    address: &str,
    market: &str,
    twap_id: &str,
    maker_expr: &str,
) -> DuckResult<Vec<MakerTakerBreakdown>> {
    let mut stmt = conn.prepare(&format!("SELECT coalesce({maker_expr},'unknown'),count(*)::UBIGINT,sum(size)::VARCHAR FROM read_parquet($1,union_by_name=true) WHERE lower(dex)=$2 AND lower(address)=$3 AND coin=$4 AND CAST(twap_id AS VARCHAR)=$5 AND coalesce(is_liquidation,false)=false AND asset_class='perp' AND lower(side) IN ('buy','sell') AND price>0 AND size>0 GROUP BY 1 ORDER BY 1"))?;
    stmt.query_map(
        duckdb::params![source_path, venue, address, market, twap_id],
        |row| {
            Ok(MakerTakerBreakdown {
                classification: row.get(0)?,
                fill_count: row.get(1)?,
                executed_size: row.get(2)?,
            })
        },
    )?
    .collect()
}

fn execution_market_series(
    conn: &Connection,
    data_root: &Path,
    execution: &ExecutionRow,
    generation: Option<&Path>,
) -> DuckResult<Vec<MarketSeriesPoint>> {
    let (market_sql, market_path) = if let Some(generation) = generation {
        (
            "SELECT m.minute,m.vwap AS market_vwap,m.base_volume AS market_volume,m.quote_volume AS market_quote_volume FROM read_parquet(?) m WHERE lower(m.venue)=lower(?) AND m.market=? AND m.minute BETWEEN date_trunc('minute',CAST(? AS TIMESTAMP)) AND CAST(? AS TIMESTAMP)+INTERVAL '1 HOUR'".to_owned(),
            generation.join("market_aggregates.parquet"),
        )
    } else {
        let raw = data_root.join("raw/fills_perp");
        let normalized = data_root.join("normalized/fills_perp");
        let (source, canonical) = if has_complete_mirror(&raw, &normalized) {
            (
                normalized,
                "m.is_canonical_trade=true AND coalesce(m.is_valid_trade,true)",
            )
        } else {
            (raw, "m.crossed=true AND lower(m.side) IN ('buy','sell')")
        };
        if !has_any_parquet(&source) {
            return Ok(vec![]);
        }
        (
            format!(
                "SELECT date_trunc('minute',m.timestamp) AS minute,sum(m.price*m.size)/nullif(sum(m.size),0) AS market_vwap,sum(m.size) AS market_volume,sum(m.price*m.size) AS market_quote_volume FROM read_parquet(?,union_by_name=true) m WHERE lower(m.dex)=lower(?) AND m.coin=? AND {canonical} AND m.price>0 AND m.size>0 AND m.timestamp BETWEEN CAST(? AS TIMESTAMP) AND CAST(? AS TIMESTAMP)+INTERVAL '1 HOUR' GROUP BY 1"
            ),
            source.join("**/*.parquet"),
        )
    };
    let raw_twap = data_root.join("raw/twap_fills");
    let normalized_twap = data_root.join("normalized/twap_fills");
    let (twap_root, twap_filter) = if has_complete_mirror(&raw_twap, &normalized_twap) {
        (normalized_twap, "AND coalesce(is_valid_trade,true)")
    } else {
        (raw_twap, "")
    };
    let Some((venue, address, market, twap_id)) = parse_execution_id(&execution.execution_id)
    else {
        return Ok(vec![]);
    };
    let sql = format!(
        r#"
        WITH market_minutes AS (
          {market_sql}
        ), execution_minutes AS (
          SELECT date_trunc('minute',timestamp) AS minute,sum(size) AS executed_size
          FROM read_parquet(?,union_by_name=true)
          WHERE lower(dex)=lower(?) AND lower(address)=lower(?) AND coin=? AND CAST(twap_id AS VARCHAR)=?
            AND coalesce(is_liquidation,false)=false AND asset_class='perp' AND lower(side) IN ('buy','sell')
            AND price>0 AND size>0 {} AND timestamp BETWEEN CAST(? AS TIMESTAMP) AND CAST(? AS TIMESTAMP)
          GROUP BY 1
        ), timeline AS (
          SELECT coalesce(m.minute,e.minute) AS minute,m.market_vwap,m.market_volume,m.market_quote_volume,e.executed_size
          FROM market_minutes m FULL OUTER JOIN execution_minutes e USING(minute)
        ), running AS (
          SELECT *,sum(coalesce(market_volume,0)) OVER (ORDER BY minute ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS cumulative_market_volume,
            sum(coalesce(executed_size,0)) OVER (ORDER BY minute ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS cumulative_execution_size
          FROM timeline
        )
        SELECT minute::VARCHAR,market_vwap::VARCHAR,market_volume::VARCHAR,market_quote_volume::VARCHAR,
          nullif(cumulative_market_volume,0)::VARCHAR,nullif(cumulative_execution_size,0)::VARCHAR,
          (cumulative_execution_size/nullif(cumulative_market_volume,0)*100)::VARCHAR
        FROM running ORDER BY minute LIMIT 5000
        "#,
        twap_filter
    );
    let mut stmt = conn.prepare(&sql)?;
    stmt.query_map(
        duckdb::params![
            market_path.to_string_lossy().as_ref(),
            venue,
            execution.market,
            execution.start,
            execution.end,
            twap_root.join("**/*.parquet").to_string_lossy().as_ref(),
            venue,
            address,
            market,
            twap_id,
            execution.start,
            execution.end
        ],
        |row| {
            Ok(MarketSeriesPoint {
                timestamp: row.get(0)?,
                market_vwap: row.get(1)?,
                market_volume: row.get(2)?,
                market_quote_volume: row.get(3)?,
                cumulative_market_volume: row.get(4)?,
                cumulative_execution_size: row.get(5)?,
                cumulative_participation_pct: row.get(6)?,
            })
        },
    )?
    .collect()
}

fn execution_markouts(
    conn: &Connection,
    data_root: &Path,
    execution: &ExecutionRow,
    generation: Option<&Path>,
) -> DuckResult<Vec<ExecutionMarkout>> {
    if let Some(generation) = generation {
        let mut stmt = conn.prepare(
            "SELECT horizon_minutes::UINTEGER,observation_time::VARCHAR,observation_price::VARCHAR,(favorable_move_bps*reference_price*CAST($3 AS DOUBLE)/10000)::VARCHAR,favorable_move_bps::VARCHAR FROM read_parquet($1) WHERE execution_id=$2 ORDER BY horizon_minutes"
        )?;
        return stmt
            .query_map(
                duckdb::params![
                    generation
                        .join("execution_markouts.parquet")
                        .to_string_lossy()
                        .as_ref(),
                    execution.execution_id,
                    execution.executed_size,
                ],
                |row| {
                    Ok(ExecutionMarkout {
                        horizon_minutes: row.get(0)?,
                        observation_time: row.get(1)?,
                        price: row.get(2)?,
                        favorable_move_quote: row.get(3)?,
                        favorable_move_bps: row.get(4)?,
                        reference:
                            "parent execution VWAP; first canonical minute VWAP at or after horizon"
                                .into(),
                    })
                },
            )?
            .collect();
    }
    let raw_market = data_root.join("raw/fills_perp");
    let normalized_market = data_root.join("normalized/fills_perp");
    let (market_root, market_filter) = if has_complete_mirror(&raw_market, &normalized_market) {
        (
            normalized_market,
            "m.is_canonical_trade=true AND coalesce(m.is_valid_trade,true)",
        )
    } else {
        (
            raw_market,
            "m.crossed=true AND lower(m.side) IN ('buy','sell')",
        )
    };
    if !has_any_parquet(&market_root) {
        return Ok([1, 5, 15, 30, 60]
            .into_iter()
            .map(|horizon_minutes| ExecutionMarkout {
                horizon_minutes,
                observation_time: None,
                reference: "parent execution VWAP; first canonical minute VWAP at or after horizon"
                    .into(),
                price: None,
                favorable_move_quote: None,
                favorable_move_bps: None,
            })
            .collect());
    }
    let sql = format!(
        r#"
        WITH market_minutes AS (
          SELECT date_trunc('minute',m.timestamp) AS minute,sum(m.price*m.size)/nullif(sum(m.size),0) AS price
          FROM read_parquet(?,union_by_name=true) m
          WHERE lower(m.dex)=lower(?) AND m.coin=? AND {} AND m.price>0 AND m.size>0
            AND m.timestamp BETWEEN CAST(? AS TIMESTAMP) AND CAST(? AS TIMESTAMP)+INTERVAL '61 MINUTES'
          GROUP BY 1
        ), horizons(horizon) AS (VALUES (1),(5),(15),(30),(60))
        SELECT horizon,observation.minute::VARCHAR,observation.price::VARCHAR,
          ((observation.price-CAST(? AS DECIMAL(38,10)))*CAST(? AS DECIMAL(38,10))*CAST(? AS DECIMAL(2,0)))::VARCHAR,
          (((observation.price-CAST(? AS DECIMAL(38,10)))/nullif(CAST(? AS DECIMAL(38,10)),0))*CAST(? AS DECIMAL(2,0))*10000)::VARCHAR
        FROM horizons
        LEFT JOIN LATERAL (
          SELECT minute,price FROM market_minutes
          WHERE minute>=CAST(? AS TIMESTAMP)+horizon*INTERVAL '1 MINUTE'
          ORDER BY minute LIMIT 1
        ) observation ON true
        ORDER BY horizon
        "#,
        market_filter
    );
    let mut stmt = conn.prepare(&sql)?;
    let side_direction = match execution.side.as_str() {
        "buy" => Some(1i32),
        "sell" => Some(-1i32),
        _ => None,
    };
    stmt.query_map(
        duckdb::params![
            market_root.join("**/*.parquet").to_string_lossy().as_ref(),
            execution.venue,
            execution.market,
            execution.end,
            execution.end,
            execution.execution_vwap,
            execution.executed_size,
            side_direction,
            execution.execution_vwap,
            execution.execution_vwap,
            side_direction,
            execution.end
        ],
        |row| {
            Ok(ExecutionMarkout {
                horizon_minutes: row.get(0)?,
                observation_time: row.get(1)?,
                price: row.get(2)?,
                favorable_move_quote: row.get(3)?,
                favorable_move_bps: row.get(4)?,
                reference: "parent execution VWAP; first canonical minute VWAP at or after horizon"
                    .into(),
            })
        },
    )?
    .collect()
}

/// Aggregate execution outcomes without combining venues or quote currencies.
pub fn market_performance(
    data_root: &Path,
    filters: &ExecutionFilters,
) -> DuckResult<Vec<MarketPerformance>> {
    let rows_path = execution_snapshot(data_root);
    if !rows_path.exists() {
        return Ok(vec![]);
    }
    let path = rows_path.to_string_lossy();
    let bound = filters.clause(&path);
    let clause = &bound.sql;
    let conn = query::acquire()?;
    let (cost_bps, cost_quote, benchmark_vwap) =
        if filters.benchmark_type.as_deref() == Some("inclusive") {
            ("gross_cost_bps", "gross_cost_quote", "market_vwap")
        } else {
            (
                "gross_cost_bps_ex_twap",
                "gross_cost_quote_ex_twap",
                "market_vwap_ex_twap",
            )
        };
    let mut stmt = conn.prepare(&format!("SELECT market,venue,quote_symbol,count(*)::UBIGINT,count({cost_bps})::UBIGINT,coalesce(sum(executed_size*execution_vwap),0)::VARCHAR,median({cost_bps})::VARCHAR,(sum({cost_quote})/nullif(sum({benchmark_vwap}*executed_size) FILTER (WHERE {cost_bps} IS NOT NULL),0)*10000)::VARCHAR,(count(*) FILTER (WHERE {cost_bps}<0)*100.0/nullif(count({cost_bps}),0))::VARCHAR,median(epoch_ms(end_at)-epoch_ms(start))::VARCHAR FROM read_parquet($1) WHERE {clause} GROUP BY market,venue,quote_symbol ORDER BY sum(executed_size*execution_vwap) DESC,market,venue,quote_symbol LIMIT 250"))?;
    stmt.query_map(params_from_iter(&bound.values), |row| {
        Ok(MarketPerformance {
            market: row.get(0)?,
            venue: row.get(1)?,
            quote_symbol: row.get(2)?,
            execution_count: row.get(3)?,
            benchmarked_execution_count: row.get(4)?,
            executed_notional: row.get(5)?,
            median_cost_bps: row.get(6)?,
            notional_weighted_cost_bps: row.get(7)?,
            favorable_execution_rate_pct: row.get(8)?,
            median_observed_duration_ms: row.get(9)?,
        })
    })?
    .collect()
}

fn parse_execution_id(id: &str) -> Option<(String, String, String, String)> {
    let (venue, rest) = id.split_once(':')?;
    let (prefix, twap_id) = rest.rsplit_once(':')?;
    let (address, market) = prefix.split_once(':')?;
    if venue.is_empty() || address.is_empty() || market.is_empty() || twap_id.is_empty() {
        return None;
    }
    Some((
        venue.to_string(),
        address.to_string(),
        market.to_string(),
        twap_id.to_string(),
    ))
}

/// Reconstruct parents from normalized source fills. TWAP IDs are nullable and are required.
/// Fees are reported only when all row fees are in the execution quote currency.
pub fn reconstruct(data_root: &Path) -> Result<u64, Box<dyn std::error::Error>> {
    let normalized_twap = data_root.join("normalized/twap_fills");
    let raw_twap = data_root.join("raw/twap_fills");
    let use_normalized_twap = has_complete_mirror(&raw_twap, &normalized_twap);
    let (twap_root, twap_filter) = if use_normalized_twap {
        (normalized_twap, "AND coalesce(is_valid_trade,true)")
    } else {
        (raw_twap, "")
    };
    let source = twap_root.join("**/*.parquet");
    let output = data_root.join("processed/executions.parquet");
    fs::create_dir_all(output.parent().unwrap())?;
    let temp_output = output.with_extension("parquet.part");
    if temp_output.exists() {
        fs::remove_file(&temp_output)?;
    }
    let conn = Connection::open_in_memory()?;
    conn.execute_batch("SET preserve_insertion_order=false;")?;
    let base = format!(
        r#"
        CREATE OR REPLACE TEMP TABLE parent AS
          SELECT concat(dex, ':', lower(address), ':', coin, ':', CAST(twap_id AS VARCHAR)) AS execution_id,
            lower(address) AS address, coin AS market, dex AS venue,
            CASE WHEN count(DISTINCT lower(side))=1 THEN min(lower(side)) ELSE 'mixed' END AS side,
            min(timestamp) AS start, max(timestamp) AS end_at, count(*)::UBIGINT AS fill_count,
            sum(size) AS executed_size, sum(price * size) / nullif(sum(size), 0) AS execution_vwap,
            CASE WHEN count(*) = count(*) FILTER (WHERE fee IS NOT NULL AND fee_token = quote_symbol)
                 THEN sum(fee) FILTER (WHERE fee_token = quote_symbol) END AS fees_quote,
            quote_symbol
          FROM read_parquet(?, union_by_name=true)
          WHERE twap_id IS NOT NULL AND coalesce(is_liquidation, false) = false
            AND asset_class = 'perp' AND lower(side) IN ('buy','sell') {}
            AND price > 0 AND size > 0
          GROUP BY dex, lower(address), coin, twap_id, quote_symbol;
    "#,
        twap_filter
    );
    conn.execute(&base, duckdb::params![source.to_string_lossy().as_ref()])?;
    let trade_ids = format!(
        "CREATE OR REPLACE TEMP TABLE execution_trade_ids AS SELECT DISTINCT concat(dex, ':', lower(address), ':', coin, ':', CAST(twap_id AS VARCHAR)) AS execution_id, CAST(trade_id AS VARCHAR) AS trade_id FROM read_parquet(?, union_by_name=true) WHERE twap_id IS NOT NULL AND trade_id IS NOT NULL AND coalesce(is_liquidation, false)=false AND asset_class='perp' AND lower(side) IN ('buy','sell') {} AND price>0 AND size>0",
        twap_filter
    );
    conn.execute(
        &trade_ids,
        duckdb::params![source.to_string_lossy().as_ref()],
    )?;
    let normalized_market = data_root.join("normalized/fills_perp");
    let raw_market = data_root.join("raw/fills_perp");
    let use_normalized_market = has_complete_mirror(&raw_market, &normalized_market);
    let (market_dir, market_filter) = if use_normalized_market {
        (
            normalized_market,
            "m.is_canonical_trade=true AND coalesce(m.is_valid_trade,true)",
        )
    } else {
        (
            raw_market,
            "m.crossed=true AND lower(m.side) IN ('buy','sell')",
        )
    };
    let available_dates = market_partition_dates(&market_dir);
    conn.execute_batch(
        "CREATE TEMP TABLE available_market_dates(venue VARCHAR, trade_date DATE);",
    )?;
    {
        let mut insert =
            conn.prepare("INSERT INTO available_market_dates VALUES (?, CAST(? AS DATE))")?;
        for (venue, date) in available_dates {
            insert.execute(duckdb::params![venue, date])?;
        }
    }
    let materialize = if has_any_parquet(&market_dir) {
        format!(
            r#"
      COPY (
        WITH coverage AS (
          SELECT e.execution_id,
            count(DISTINCT d.trade_date)=date_diff('day',CAST(e.start AS TIMESTAMP)::DATE,CAST(e.end_at AS TIMESTAMP)::DATE)+1 AS is_complete
          FROM parent e
          CROSS JOIN generate_series(CAST(e.start AS TIMESTAMP)::DATE,CAST(e.end_at AS TIMESTAMP)::DATE,INTERVAL 1 DAY) AS span(day)
          LEFT JOIN available_market_dates d ON d.venue=e.venue AND d.trade_date=CAST(span.day AS DATE)
          GROUP BY e.execution_id,e.start,e.end_at,e.venue
        ), benchmark AS (
          SELECT e.execution_id,c.is_complete,
            CASE WHEN c.is_complete THEN sum(m.price*m.size)/nullif(sum(m.size),0) END AS market_vwap,
            CASE WHEN c.is_complete THEN sum(m.size) END AS market_trade_volume,
            CASE WHEN c.is_complete THEN sum(m.price*m.size) FILTER (WHERE matched.trade_id IS NULL) / nullif(sum(m.size) FILTER (WHERE matched.trade_id IS NULL),0) END AS market_vwap_ex_twap,
            CASE WHEN c.is_complete THEN sum(m.size) FILTER (WHERE matched.trade_id IS NULL) END AS market_trade_volume_ex_twap,
            count(*) FILTER (WHERE matched.trade_id IS NOT NULL)*100.0/nullif(count(*),0) AS trade_id_match_coverage_pct
          FROM parent e JOIN read_parquet('{}', union_by_name=true) m
            ON m.dex=e.venue AND m.coin=e.market AND m.timestamp BETWEEN e.start AND e.end_at
          LEFT JOIN execution_trade_ids matched ON matched.execution_id=e.execution_id AND matched.trade_id=CAST(m.trade_id AS VARCHAR)
          LEFT JOIN coverage c ON c.execution_id=e.execution_id
          WHERE {} AND m.price>0 AND m.size>0
          GROUP BY e.execution_id,c.is_complete
        ), joined AS (
          SELECT e.*, b.market_vwap, b.market_trade_volume, b.market_vwap_ex_twap, b.market_trade_volume_ex_twap, b.trade_id_match_coverage_pct,
            CASE WHEN b.is_complete THEN 'complete' WHEN b.is_complete IS FALSE THEN 'partial' ELSE 'unavailable' END AS benchmark_coverage_status,
            CASE WHEN b.market_vwap IS NOT NULL AND e.side IN ('buy','sell') THEN
              (e.execution_vwap-b.market_vwap)*e.executed_size*CASE WHEN e.side='buy' THEN 1 ELSE -1 END END AS gross_cost_quote,
            CASE WHEN b.market_vwap_ex_twap IS NOT NULL AND e.side IN ('buy','sell') THEN
              (e.execution_vwap-b.market_vwap_ex_twap)*e.executed_size*CASE WHEN e.side='buy' THEN 1 ELSE -1 END END AS gross_cost_quote_ex_twap
          FROM parent e LEFT JOIN benchmark b USING(execution_id)
        )
      SELECT *, gross_cost_quote/nullif(market_vwap*executed_size,0)*10000 AS gross_cost_bps,
          CASE WHEN gross_cost_quote IS NOT NULL AND fees_quote IS NOT NULL THEN gross_cost_quote+fees_quote END AS all_in_cost_quote,
          executed_size/nullif(market_trade_volume,0)*100 AS participation_pct,
          gross_cost_quote_ex_twap/nullif(market_vwap_ex_twap*executed_size,0)*10000 AS gross_cost_bps_ex_twap,
          CASE WHEN gross_cost_quote_ex_twap IS NOT NULL AND fees_quote IS NOT NULL THEN gross_cost_quote_ex_twap+fees_quote END AS all_in_cost_quote_ex_twap
        FROM joined
      ) TO '{}' (FORMAT PARQUET, COMPRESSION ZSTD)
    "#,
            sql_path(&market_dir.join("**/*.parquet")),
            market_filter,
            sql_path(&temp_output)
        )
    } else {
        format!(
            r#"
      COPY (SELECT *, NULL::DECIMAL(38,10) AS market_vwap, NULL::DECIMAL(38,10) AS market_trade_volume,
        NULL::DECIMAL(38,10) AS market_vwap_ex_twap, NULL::DECIMAL(38,10) AS market_trade_volume_ex_twap,
        NULL::DECIMAL(38,10) AS trade_id_match_coverage_pct, NULL::DECIMAL(38,10) AS gross_cost_quote_ex_twap,
        NULL::DECIMAL(38,10) AS gross_cost_quote, NULL::DECIMAL(38,10) AS gross_cost_bps,
        NULL::DECIMAL(38,10) AS gross_cost_bps_ex_twap, NULL::DECIMAL(38,10) AS all_in_cost_quote_ex_twap,
        NULL::DECIMAL(38,10) AS all_in_cost_quote, NULL::DECIMAL(38,10) AS participation_pct,
        'unavailable'::VARCHAR AS benchmark_coverage_status
        FROM parent) TO '{}' (FORMAT PARQUET, COMPRESSION ZSTD)
    "#,
            sql_path(&temp_output)
        )
    };
    conn.execute_batch(&materialize)?;
    let mut stmt = conn.prepare(&format!(
        "SELECT count(*) FROM read_parquet('{}')",
        sql_path(&temp_output)
    ))?;
    let count = stmt.query_row([], |r| r.get(0))?;
    let generation = analytics::build(data_root, &temp_output)?;
    fs::rename(&temp_output, &output)?;
    analytics::publish(data_root, &generation)?;
    Ok(count)
}

pub fn overview(data_root: &Path, filters: &OverviewFilters) -> DuckResult<Overview> {
    let rows_path = execution_snapshot(data_root);
    let mut executions = Vec::new();
    let mut markets = Vec::new();
    let mut venue_counts = Vec::new();
    let mut cost_series = Vec::new();
    let mut stats = OverviewStats {
        total_orders: 0,
        benchmarked_orders: 0,
        median_cost_bps: None,
        complete_benchmark_orders: 0,
        partial_benchmark_orders: 0,
        unavailable_benchmark_orders: 0,
    };
    let mut coverage = read_manifests(&data_root.join("manifests"), data_root);
    if rows_path.exists() {
        let conn = query::acquire()?;
        let path = rows_path.to_string_lossy();
        let bound = filters.clause(&path);
        let clause = &bound.sql;
        let mut stmt=conn.prepare(&format!("SELECT execution_id,address,market,venue,side,start::VARCHAR,end_at::VARCHAR,fill_count::UBIGINT,executed_size::VARCHAR,execution_vwap::VARCHAR,market_vwap::VARCHAR,market_trade_volume::VARCHAR,gross_cost_quote::VARCHAR,gross_cost_bps::VARCHAR,fees_quote::VARCHAR,all_in_cost_quote::VARCHAR,participation_pct::VARCHAR,quote_symbol,market_vwap_ex_twap::VARCHAR,market_trade_volume_ex_twap::VARCHAR,gross_cost_quote_ex_twap::VARCHAR,gross_cost_bps_ex_twap::VARCHAR,all_in_cost_quote_ex_twap::VARCHAR,trade_id_match_coverage_pct::VARCHAR,benchmark_coverage_status FROM read_parquet($1) WHERE {clause} ORDER BY end_at DESC LIMIT 5000"))?;
        let iter = stmt.query_map(params_from_iter(&bound.values), |row| {
            Ok(ExecutionRow {
                execution_id: row.get(0)?,
                address: row.get(1)?,
                market: row.get(2)?,
                venue: row.get(3)?,
                side: row.get(4)?,
                start: row.get(5)?,
                end: row.get(6)?,
                fill_count: row.get(7)?,
                executed_size: row.get(8)?,
                execution_vwap: row.get(9)?,
                market_vwap: row.get(10)?,
                market_trade_volume: row.get(11)?,
                gross_cost_quote: row.get(12)?,
                gross_cost_bps: row.get(13)?,
                fees_quote: row.get(14)?,
                all_in_cost_quote: row.get(15)?,
                participation_pct: row.get(16)?,
                quote_symbol: row.get(17)?,
                market_vwap_ex_twap: row.get(18)?,
                market_trade_volume_ex_twap: row.get(19)?,
                gross_cost_quote_ex_twap: row.get(20)?,
                gross_cost_bps_ex_twap: row.get(21)?,
                all_in_cost_quote_ex_twap: row.get(22)?,
                trade_id_match_coverage_pct: row.get(23)?,
                benchmark_coverage_status: row.get(24)?,
            })
        })?;
        for row in iter {
            executions.push(row?);
        }
        let mut stmt = conn
            .prepare("SELECT DISTINCT market FROM read_parquet($1) ORDER BY market LIMIT 10000")?;
        markets = stmt
            .query_map(params_from_iter([path.as_ref()]), |r| r.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        let mut stmt=conn.prepare(&format!("SELECT venue,count(*)::UBIGINT FROM read_parquet($1) WHERE {clause} GROUP BY venue ORDER BY count(*) DESC"))?;
        venue_counts = stmt
            .query_map(params_from_iter(&bound.values), |r| {
                Ok(VenueCount {
                    venue: r.get(0)?,
                    order_count: r.get(1)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let benchmark_cost = if filters.benchmark_type.as_deref() == Some("inclusive") {
            "gross_cost_bps"
        } else {
            "gross_cost_bps_ex_twap"
        };
        stats=conn.query_row(&format!("SELECT count(*)::UBIGINT,count({benchmark_cost})::UBIGINT,median({benchmark_cost})::VARCHAR,count(*) FILTER (WHERE benchmark_coverage_status='complete')::UBIGINT,count(*) FILTER (WHERE benchmark_coverage_status='partial')::UBIGINT,count(*) FILTER (WHERE benchmark_coverage_status='unavailable')::UBIGINT FROM read_parquet($1) WHERE {clause}"),params_from_iter(&bound.values),|r|Ok(OverviewStats{total_orders:r.get(0)?,benchmarked_orders:r.get(1)?,median_cost_bps:r.get(2)?,complete_benchmark_orders:r.get(3)?,partial_benchmark_orders:r.get(4)?,unavailable_benchmark_orders:r.get(5)?}))?;
        let mut stmt=conn.prepare(&format!("SELECT CAST(CAST(end_at AS TIMESTAMP) AS DATE)::VARCHAR,median({benchmark_cost})::VARCHAR,quantile_cont({benchmark_cost},0.75)::VARCHAR,count(*)::UBIGINT FROM read_parquet($1) WHERE {benchmark_cost} IS NOT NULL AND {clause} GROUP BY CAST(CAST(end_at AS TIMESTAMP) AS DATE) ORDER BY CAST(CAST(end_at AS TIMESTAMP) AS DATE) LIMIT 5000"))?;
        cost_series = stmt
            .query_map(params_from_iter(&bound.values), |r| {
                Ok(CostPoint {
                    date: r.get(0)?,
                    median_bps: r.get(1)?,
                    p75_bps: r.get(2)?,
                    sample_size: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let stats = conn.query_row(
            "SELECT min(start)::VARCHAR,max(end_at)::VARCHAR FROM read_parquet($1)",
            params_from_iter([path.as_ref()]),
            |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?,
                    r.get::<_, Option<String>>(1)?,
                ))
            },
        )?;
        if let Some(twap) = coverage.iter_mut().find(|c| c.dataset == "twap_fills") {
            twap.first_timestamp = stats.0;
            twap.last_timestamp = stats.1;
        }
    }
    Ok(Overview {
        coverage,
        executions,
        markets,
        venue_counts,
        stats,
        cost_series,
    })
}

fn read_manifests(dir: &Path, data_root: &Path) -> Vec<Coverage> {
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .flatten()
        .filter_map(|e| fs::read(e.path()).ok())
        .filter_map(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok())
        .fold(Vec::<Coverage>::new(), |mut out, v| {
            let path = v["path"].as_str().unwrap_or("");
            let dataset = if path.starts_with("twap_fills/") {
                "twap_fills"
            } else if path.starts_with("fills_perp/") {
                "fills_perp"
            } else {
                return out;
            };
            let revision = v["revision"].as_str().unwrap_or("unknown").to_string();
            let retrieved = v["retrieved_at"].as_str().map(str::to_string);
            let source_path = data_root.join("raw").join(path);
            let row_count = v["rows"]
                .as_u64()
                .unwrap_or_else(|| parquet_row_count(&source_path).unwrap_or(0));
            let source_file = SourceFile {
                path: path.into(),
                revision: revision.clone(),
                size_bytes: v["size"].as_u64().unwrap_or(0),
                sha256: v["sha256"].as_str().unwrap_or("").into(),
                retrieved_at: retrieved.clone(),
            };
            if let Some(c) = out.iter_mut().find(|c| c.dataset == dataset) {
                c.row_count += row_count;
                c.file_count += 1;
                c.bytes += source_file.size_bytes;
                c.files.push(source_file);
                if retrieved > c.last_ingested_at {
                    c.last_ingested_at = retrieved;
                }
            } else {
                out.push(Coverage {
                    dataset: dataset.into(),
                    source_revision: revision,
                    first_timestamp: None,
                    last_timestamp: None,
                    row_count,
                    file_count: 1,
                    bytes: source_file.size_bytes,
                    last_ingested_at: retrieved,
                    files: vec![source_file],
                });
            }
            out
        })
}
fn parquet_row_count(path: &Path) -> Option<u64> {
    if !path.is_file() {
        return None;
    }
    let conn = query::acquire().ok()?;
    let path = sql_path(path);
    conn.query_row(
        &format!(
            "SELECT sum(row_group_num_rows)::UBIGINT FROM (SELECT DISTINCT row_group_id,row_group_num_rows FROM parquet_metadata('{}'))",
            path
        ),
        [],
        |r| r.get(0),
    )
    .ok()
    .flatten()
}
fn sql_path(p: &Path) -> String {
    p.to_string_lossy().replace('\'', "''")
}
fn has_complete_mirror(raw: &Path, normalized: &Path) -> bool {
    fn files(root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(root) else {
            return out;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.extend(files(&path))
            } else if path.extension().is_some_and(|x| x == "parquet") {
                out.push(path)
            }
        }
        out
    }
    let source = files(raw);
    if source.is_empty() {
        return false;
    }
    let target = files(normalized);
    source.len() == target.len()
        && source.iter().all(|path| {
            path.strip_prefix(raw)
                .ok()
                .is_some_and(|rel| normalized.join(rel).exists())
        })
}
fn has_any_parquet(root: &Path) -> bool {
    let mut found = false;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path)
            } else if path.extension().is_some_and(|e| e == "parquet") {
                found = true;
                break;
            }
        }
        if found {
            break;
        }
    }
    found
}

fn market_partition_dates(root: &Path) -> Vec<(String, String)> {
    fn walk(root: &Path, files: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(root) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, files);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "parquet")
            {
                files.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(root, &mut files);
    let mut dates = files
        .into_iter()
        .filter_map(|path| {
            let venue = path
                .parent()?
                .file_name()?
                .to_string_lossy()
                .to_ascii_lowercase();
            let stem = path.file_stem()?.to_string_lossy();
            let date = stem.rsplit('_').next()?;
            let bytes = date.as_bytes();
            if bytes.len() != 10
                || bytes[4] != b'-'
                || bytes[7] != b'-'
                || !bytes
                    .iter()
                    .enumerate()
                    .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
            {
                return None;
            }
            Some((venue, date.to_string()))
        })
        .collect::<Vec<_>>();
    dates.sort();
    dates.dedup();
    dates
}

#[cfg(test)]
mod tests {
    use super::*;
    use duckdb::Connection;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn temp_root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "execution-storage-{}-{}",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn write_fixture(root: &Path, with_market: bool) -> DuckResult<()> {
        let twap = root.join("raw/twap_fills");
        fs::create_dir_all(&twap).unwrap();
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(&format!(r#"
          COPY (
            SELECT 'BTC'::VARCHAR coin,'hyperliquid'::VARCHAR dex,'perp'::VARCHAR asset_class,'USDC'::VARCHAR quote_symbol,
              100::DECIMAL(20,10) price,2::DECIMAL(20,10) size,'buy'::VARCHAR side,TIMESTAMPTZ '2025-11-18 00:00:00+00' timestamp,
              '0xabc'::VARCHAR address,1::UBIGINT order_id,1001::UBIGINT trade_id,'tx1'::VARCHAR tx_hash,0.2::DECIMAL(20,10) fee,'USDC'::VARCHAR fee_token,
              7::UBIGINT twap_id,false::BOOLEAN is_liquidation,true::BOOLEAN crossed
            UNION ALL
            SELECT 'BTC','hyperliquid','perp','USDC',110::DECIMAL(20,10),3::DECIMAL(20,10),'buy',TIMESTAMPTZ '2025-11-18 00:00:01+00',
              '0xabc',2::UBIGINT,1002::UBIGINT,'tx2',0.3::DECIMAL(20,10),'USDC',7::UBIGINT,false,true
          ) TO '{}' (FORMAT PARQUET)
        "#,sql_path(&twap.join("twap_fills_2025-11.parquet"))))?;
        if with_market {
            let market = root.join("raw/fills_perp/hyperliquid");
            fs::create_dir_all(&market).unwrap();
            conn.execute_batch(&format!(r#"
              COPY (
                SELECT 'BTC'::VARCHAR coin,'hyperliquid'::VARCHAR dex,'perp'::VARCHAR asset_class,100::DECIMAL(20,10) price,2::DECIMAL(20,10) size,'buy'::VARCHAR side,TIMESTAMPTZ '2025-11-18 00:00:00+00' timestamp,1001::UBIGINT trade_id,true::BOOLEAN crossed
                UNION ALL SELECT 'BTC','hyperliquid','perp',106.25::DECIMAL(20,10),4::DECIMAL(20,10),'sell',TIMESTAMPTZ '2025-11-18 00:00:01+00',2002::UBIGINT,true
                UNION ALL SELECT 'BTC','hyperliquid','perp',120::DECIMAL(20,10),1::DECIMAL(20,10),'sell',TIMESTAMPTZ '2025-11-18 00:00:01+00',2003::UBIGINT,true
                UNION ALL SELECT 'BTC','hyperliquid','perp',900::DECIMAL(20,10),10::DECIMAL(20,10),'buy',TIMESTAMPTZ '2025-11-18 00:00:01+00',3000::UBIGINT,false
              ) TO '{}' (FORMAT PARQUET)
            "#,sql_path(&market.join("fills_perp_hyperliquid_2025-11-18.parquet"))))?;
        }
        Ok(())
    }

    #[test]
    fn reconstructs_exact_parent_vwap_cost_fees_and_participation() {
        let root = temp_root();
        write_fixture(&root, true).unwrap();
        let manifests = root.join("manifests");
        fs::create_dir_all(&manifests).unwrap();
        fs::write(
            manifests.join("twap.json"),
            r#"{"path":"twap_fills/twap_fills_2025-11.parquet","revision":"test","size":1,"sha256":"fixture","retrieved_at":"2025-11-18T00:00:00Z"}"#,
        ).unwrap();
        assert_eq!(reconstruct(&root).unwrap(), 1);
        let conn = Connection::open_in_memory().unwrap();
        let path = sql_path(&root.join("processed/executions.parquet"));
        let result=conn.query_row(&format!("SELECT execution_vwap::DOUBLE,market_vwap::DOUBLE,gross_cost_quote::DOUBLE,fees_quote::DOUBLE,all_in_cost_quote::DOUBLE,participation_pct::DOUBLE FROM read_parquet('{}')",path),[],|r|Ok((r.get::<_,f64>(0)?,r.get::<_,f64>(1)?,r.get::<_,f64>(2)?,r.get::<_,f64>(3)?,r.get::<_,f64>(4)?,r.get::<_,f64>(5)?))).unwrap();
        assert!((result.0 - 106.0).abs() < 1e-10);
        assert!((result.1 - (745.0 / 7.0)).abs() < 1e-10);
        assert!((result.2 - (-15.0 / 7.0)).abs() < 1e-10);
        assert!((result.3 - 0.5).abs() < 1e-10);
        assert!((result.4 - (-1.64285714285715)).abs() < 1e-10);
        assert!((result.5 - (500.0 / 7.0)).abs() < 1e-10);
        let response = super::overview(
            &root,
            &OverviewFilters {
                market: None,
                period: Some("all".into()),
                query: None,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(response.stats.total_orders, 1);
        assert_eq!(response.stats.benchmarked_orders, 1);
        assert_eq!(response.stats.complete_benchmark_orders, 1);
        assert_eq!(response.stats.partial_benchmark_orders, 0);
        assert_eq!(response.stats.unavailable_benchmark_orders, 0);
        assert_eq!(response.executions[0].benchmark_coverage_status, "complete");
        assert_eq!(response.markets, vec!["BTC"]);
        assert_eq!(response.executions[0].start, "2025-11-18 00:00:00+00");
        assert_eq!(response.executions[0].end, "2025-11-18 00:00:01+00");
        assert!(
            (response.executions[0]
                .market_vwap
                .as_deref()
                .unwrap()
                .parse::<f64>()
                .unwrap()
                - (745.0 / 7.0))
                .abs()
                < 1e-8
        );
        assert_eq!(
            response.executions[0].market_vwap_ex_twap.as_deref(),
            Some("109.0")
        );
        assert!(
            (response.executions[0]
                .trade_id_match_coverage_pct
                .as_deref()
                .unwrap()
                .parse::<f64>()
                .unwrap()
                - 100.0 / 3.0)
                .abs()
                < 1e-8
        );
        assert!(
            (response.executions[0]
                .gross_cost_bps_ex_twap
                .as_deref()
                .unwrap()
                .parse::<f64>()
                .unwrap()
                - (-275.2293577982))
                .abs()
                < 1e-8
        );
        assert_eq!(response.cost_series.len(), 1);
        assert_eq!(response.coverage[0].row_count, 2);
        let recent = super::overview(
            &root,
            &OverviewFilters {
                market: None,
                period: Some("30d".into()),
                query: None,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(recent.stats.total_orders, 1);
        let detail = super::execution_detail(&root, "hyperliquid:0xabc:BTC:7", 0, 1, true)
            .unwrap()
            .unwrap();
        assert_eq!(detail.fill_count, 2);
        assert_eq!(detail.fills.len(), 1);
        assert_eq!(detail.fills[0].child_order_id.as_deref(), Some("1"));
        assert_eq!(detail.fills[0].transaction_hash.as_deref(), Some("tx1"));
        let page = super::list_executions(
            &root,
            &ExecutionFilters {
                market: Some("BTC".into()),
                ..Default::default()
            },
            0,
            1,
        )
        .unwrap();
        assert_eq!(page.total, 1);
        assert_eq!(page.items[0].execution_id, "hyperliquid:0xabc:BTC:7");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_market_tape_keeps_benchmark_null() {
        let root = temp_root();
        write_fixture(&root, false).unwrap();
        assert_eq!(reconstruct(&root).unwrap(), 1);
        let conn = Connection::open_in_memory().unwrap();
        let path = sql_path(&root.join("processed/executions.parquet"));
        let market: Option<String> = conn
            .query_row(
                &format!("SELECT market_vwap::VARCHAR FROM read_parquet('{}')", path),
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(market, None);
        let overview = super::overview(
            &root,
            &OverviewFilters {
                period: Some("all".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            overview.executions[0].benchmark_coverage_status,
            "unavailable"
        );
        assert_eq!(overview.stats.unavailable_benchmark_orders, 1);
        fs::remove_dir_all(root).unwrap();
    }
}
