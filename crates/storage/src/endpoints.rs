use super::{ExecutionFilters, analytics_directory, execution_snapshot, query};
use duckdb::{Connection, Error, Result, params_from_iter, types::Value};
use serde_json::Value as JsonValue;
use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

fn json_rows(conn: &Connection, sql: &str, values: &[Value]) -> Result<Vec<JsonValue>> {
    let mut statement = conn.prepare(&format!(
        "SELECT to_json(result)::VARCHAR FROM ({sql}) result"
    ))?;
    let rows = statement.query_map(params_from_iter(values), |row| row.get::<_, String>(0))?;
    rows.map(|row| {
        serde_json::from_str(&row?).map_err(|error| Error::ToSqlConversionFailure(Box::new(error)))
    })
    .collect()
}

#[derive(Clone, Copy)]
pub enum Analytics {
    Costs,
    Distributions,
    Heatmap,
    Participation,
    Markouts,
}

/// Aggregate only the filtered execution population. SQL fragments come from fixed choices.
pub fn analytics(
    root: &Path,
    kind: Analytics,
    filters: &ExecutionFilters,
    group_by: &str,
    bucket_width: f64,
) -> Result<Vec<JsonValue>> {
    let path = execution_snapshot(root);
    if !path.is_file() {
        return Ok(vec![]);
    }
    let mut bound = filters.clause(&path.to_string_lossy());
    let inclusive = filters.benchmark_type.as_deref() == Some("inclusive");
    let (cost, quote, vwap) = if inclusive {
        ("gross_cost_bps", "gross_cost_quote", "market_vwap")
    } else {
        (
            "gross_cost_bps_ex_twap",
            "gross_cost_quote_ex_twap",
            "market_vwap_ex_twap",
        )
    };
    let key = match group_by {
        "venue" => "venue",
        "side" => "side",
        "day" => "CAST(CAST(end_at AS TIMESTAMP) AS DATE)::VARCHAR",
        _ => "market",
    };
    let sql = match kind {
        Analytics::Costs => format!(
            "SELECT {key} AS key,quote_symbol,count(*)::UBIGINT AS execution_count,count({cost})::UBIGINT AS benchmarked_execution_count,median({cost})::VARCHAR AS median_cost_bps,quantile_cont({cost},0.75)::VARCHAR AS p75_cost_bps,(sum({quote})/nullif(sum({vwap}*executed_size) FILTER (WHERE {cost} IS NOT NULL),0)*10000)::VARCHAR AS notional_weighted_cost_bps FROM filtered GROUP BY 1,2 ORDER BY 1,2 LIMIT 1001"
        ),
        Analytics::Distributions => {
            let width = bound.bind(Value::Double(bucket_width));
            format!("SELECT market,venue,quote_symbol,(floor({cost}/{width})*{width})::VARCHAR AS lower_bps,((floor({cost}/{width})+1)*{width})::VARCHAR AS upper_bps,count(*)::UBIGINT AS sample_count FROM filtered WHERE {cost} IS NOT NULL GROUP BY 1,2,3,4,5 ORDER BY 1,2,3,4 LIMIT 1001")
        }
        Analytics::Heatmap => format!(
            "SELECT market,venue,quote_symbol,extract('dow' FROM CAST(end_at AS TIMESTAMP))::INTEGER AS weekday,extract('hour' FROM CAST(end_at AS TIMESTAMP))::INTEGER AS hour,count({cost})::UBIGINT AS sample_count,median({cost})::VARCHAR AS median_cost_bps FROM filtered GROUP BY 1,2,3,4,5 ORDER BY 1,2,3,4,5 LIMIT 1001"
        ),
        Analytics::Participation =>
            "SELECT market,venue,quote_symbol,side,count(participation_pct)::UBIGINT AS sample_count,median(participation_pct)::VARCHAR AS median_participation_pct,quantile_cont(participation_pct,0.75)::VARCHAR AS p75_participation_pct FROM filtered GROUP BY 1,2,3,4 ORDER BY 1,2,3,4 LIMIT 1001".into(),
        Analytics::Markouts => {
            let Some(generation) = analytics_directory(root) else { return Ok(vec![]); };
            let table = bound.bind(Value::Text(generation.join("execution_markouts.parquet").to_string_lossy().into_owned()));
            format!("SELECT f.market,f.venue,f.quote_symbol,f.side,m.horizon_minutes,count(m.favorable_move_bps)::UBIGINT AS sample_count,(sum(m.favorable_move_bps*f.executed_size)/nullif(sum(f.executed_size) FILTER (WHERE m.favorable_move_bps IS NOT NULL),0))::VARCHAR AS weighted_markout_bps FROM filtered f JOIN read_parquet({table}) m USING(execution_id) GROUP BY 1,2,3,4,5 ORDER BY 1,2,3,4,5 LIMIT 1001")
        }
    };
    let sql = format!(
        "WITH filtered AS (SELECT * FROM read_parquet($1) WHERE {}) {sql}",
        bound.sql
    );
    let conn = query::acquire()?;
    json_rows(&conn, &sql, &bound.values)
}

pub fn quality(
    root: &Path,
    dataset: Option<&str>,
    severity: Option<&str>,
    offset: u64,
    limit: u64,
) -> Result<JsonValue> {
    let limit = limit.clamp(1, 250);
    let Some(generation) = analytics_directory(root) else {
        return Ok(serde_json::json!({"items": [], "total": 0, "offset": offset, "limit": limit}));
    };
    let conn = query::acquire()?;
    let values = vec![
        Value::Text(
            generation
                .join("data_quality_issues.parquet")
                .to_string_lossy()
                .into_owned(),
        ),
        dataset.map_or(Value::Null, |v| Value::Text(v.into())),
        severity.map_or(Value::Null, |v| Value::Text(v.into())),
    ];
    let condition = "($2::VARCHAR IS NULL OR dataset=$2) AND ($3::VARCHAR IS NULL OR severity=$3)";
    let total: u64 = conn.query_row(
        &format!("SELECT count(*)::UBIGINT FROM read_parquet($1) WHERE {condition}"),
        params_from_iter(&values),
        |r| r.get(0),
    )?;
    let mut page_values = values;
    page_values.push(Value::UBigInt(limit));
    page_values.push(Value::UBigInt(offset));
    let items = json_rows(
        &conn,
        &format!(
            "SELECT issue_id,dataset,source_file,row_number,severity,code,message,observed_at::VARCHAR AS observed_at FROM read_parquet($1) WHERE {condition} ORDER BY observed_at DESC NULLS LAST,issue_id LIMIT $4 OFFSET $5"
        ),
        &page_values,
    )?;
    Ok(serde_json::json!({"items": items, "total": total, "offset": offset, "limit": limit}))
}

pub fn coverage(root: &Path) -> Vec<super::Coverage> {
    super::read_manifests(&root.join("manifests"), root)
}

pub fn market_exists(root: &Path, market: &str) -> Result<bool> {
    if let Some(generation) = analytics_directory(root) {
        let conn = query::acquire()?;
        return conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM read_parquet(?) WHERE market=?)",
            duckdb::params![
                generation
                    .join("markets.parquet")
                    .to_string_lossy()
                    .as_ref(),
                market
            ],
            |r| r.get(0),
        );
    }
    let filters = ExecutionFilters {
        market: Some(market.into()),
        ..Default::default()
    };
    Ok(super::list_executions(root, &filters, 0, 1)?.total > 0)
}

pub fn ingestion_runs(root: &Path, offset: u64, limit: u64) -> std::io::Result<JsonValue> {
    let limit = limit.clamp(1, 250);
    let path = root.join("manifests/ingestion_runs.jsonl");
    let mut total = 0u64;
    let mut items = Vec::new();
    if path.is_file() {
        for line in BufReader::new(File::open(&path)?).lines() {
            if serde_json::from_str::<JsonValue>(&line?).is_ok() {
                total += 1;
            }
        }
        let end = total.saturating_sub(offset);
        let start = end.saturating_sub(limit);
        let mut index = 0u64;
        for line in BufReader::new(File::open(&path)?).lines() {
            if let Ok(value) = serde_json::from_str::<JsonValue>(&line?) {
                if index >= start && index < end {
                    items.push(value);
                }
                index += 1;
                if index >= end {
                    break;
                }
            }
        }
        items.reverse();
    }
    Ok(serde_json::json!({"items": items, "total": total, "offset": offset, "limit": limit}))
}
