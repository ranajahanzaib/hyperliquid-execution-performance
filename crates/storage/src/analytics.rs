use super::{has_any_parquet, has_complete_mirror, sql_path};
use duckdb::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Build an immutable generation before exposing it to readers.
pub(crate) fn build(data_root: &Path, executions: &Path) -> Result<String> {
    let root = data_root.join("processed/analytics");
    fs::create_dir_all(&root)?;
    let generation = format!(
        "{}-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
        std::process::id()
    );
    let stage = root.join(format!(".stage-{generation}"));
    fs::create_dir(&stage)?;
    let snapshot = stage.join("executions.parquet");
    let result = (|| -> Result<()> {
        if fs::hard_link(executions, &snapshot).is_err() {
            fs::copy(executions, &snapshot)?;
        }
        build_tables(data_root, &snapshot, &stage)
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&stage);
        return Err(error);
    }
    fs::rename(&stage, root.join(&generation))?;
    Ok(generation)
}

fn build_tables(data_root: &Path, executions: &Path, stage: &Path) -> Result<()> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch("SET preserve_insertion_order=false;")?;
    conn.execute_batch(&format!(
        "CREATE TEMP VIEW executions AS SELECT * FROM read_parquet('{}');",
        sql_path(executions)
    ))?;

    let raw = data_root.join("raw/fills_perp");
    let normalized = data_root.join("normalized/fills_perp");
    let (source, canonical) = if has_complete_mirror(&raw, &normalized) {
        (
            normalized,
            "is_canonical_trade=true AND coalesce(is_valid_trade,true)",
        )
    } else {
        (raw, "crossed=true AND lower(side) IN ('buy','sell')")
    };
    if has_any_parquet(&source) {
        conn.execute_batch(&format!(
            "CREATE TEMP VIEW trades AS SELECT lower(dex) AS venue,coin AS market, timestamp AS observed_at, CAST(CAST(timestamp AS TIMESTAMP) AS DATE) AS trade_date, CAST(trade_id AS VARCHAR) AS trade_id,lower(side) AS side,price,size FROM read_parquet('{}',union_by_name=true) WHERE {} AND asset_class='perp' AND price>0 AND size>0;",
            sql_path(&source.join("**/*.parquet")), canonical
        ))?;
    } else {
        conn.execute_batch("CREATE TEMP VIEW trades AS SELECT NULL::VARCHAR AS venue,NULL::VARCHAR AS market,NULL::TIMESTAMPTZ AS observed_at,NULL::DATE AS trade_date,NULL::VARCHAR AS trade_id,NULL::VARCHAR AS side,NULL::DECIMAL(38,10) AS price,NULL::DECIMAL(38,10) AS size WHERE false;")?;
    }
    // Materialize the tape once; subsequent aggregates read the generation's copy.
    let tape_dir = stage.join("market_trades");
    fs::create_dir(&tape_dir)?;
    let has_trades: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM trades LIMIT 1)", [], |r| {
            r.get(0)
        })?;
    if has_trades {
        conn.execute_batch(&format!(
            "COPY (SELECT * FROM trades) TO '{}' (FORMAT PARQUET, COMPRESSION ZSTD, PARTITION_BY (venue,trade_date));",
            sql_path(&tape_dir)
        ))?;
    } else {
        conn.execute_batch(&format!(
            "COPY (SELECT * FROM trades) TO '{}' (FORMAT PARQUET, COMPRESSION ZSTD);",
            sql_path(&tape_dir.join("empty.parquet"))
        ))?;
    }
    conn.execute_batch(&format!(
        "CREATE TEMP VIEW tape AS SELECT * FROM read_parquet('{}');",
        sql_path(&tape_dir.join("**/*.parquet"))
    ))?;
    copy(
        &conn,
        stage,
        "market_aggregates",
        r#"
        SELECT venue,market,date_trunc('minute',CAST(observed_at AS TIMESTAMP)) AS minute,
          sum(size) AS base_volume,sum(price*size) AS quote_volume,
          sum(price*size)/nullif(sum(size),0) AS vwap,count(*)::UBIGINT AS trade_count
        FROM tape GROUP BY 1,2,3 ORDER BY 1,2,3
    "#,
    )?;
    conn.execute_batch(&format!(
        "CREATE TEMP VIEW minutes AS SELECT * FROM read_parquet('{}');",
        sql_path(&stage.join("market_aggregates.parquet"))
    ))?;
    copy(
        &conn,
        stage,
        "markets",
        r#"
        SELECT venue,market,quote_symbol FROM executions
        UNION SELECT venue,market,NULL::VARCHAR AS quote_symbol FROM tape
          WHERE NOT EXISTS (SELECT 1 FROM executions e WHERE e.venue=tape.venue AND e.market=tape.market)
        ORDER BY venue,market,quote_symbol
    "#,
    )?;
    copy(
        &conn,
        stage,
        "execution_benchmarks",
        r#"
        SELECT execution_id,market,venue,quote_symbol,market_vwap,market_trade_volume,
          market_vwap_ex_twap,market_trade_volume_ex_twap,trade_id_match_coverage_pct,
          benchmark_coverage_status,gross_cost_quote,gross_cost_bps,gross_cost_quote_ex_twap,
          gross_cost_bps_ex_twap,fees_quote,all_in_cost_quote,all_in_cost_quote_ex_twap,participation_pct
        FROM executions
    "#,
    )?;
    copy(
        &conn,
        stage,
        "execution_markouts",
        r#"
        WITH targets AS (
          SELECT e.*,h.horizon_minutes,CAST(e.end_at AS TIMESTAMP)+h.horizon_minutes*INTERVAL '1 minute' AS target
          FROM executions e CROSS JOIN (VALUES (1),(5),(15),(30),(60)) h(horizon_minutes)
        ), observations AS (
          SELECT t.*,CASE WHEN m.minute<t.target+INTERVAL '1 minute' THEN m.minute END AS observation_time,
            CASE WHEN m.minute<t.target+INTERVAL '1 minute' THEN m.vwap END AS observation_price
          FROM targets t ASOF LEFT JOIN minutes m
            ON t.venue=m.venue AND t.market=m.market AND t.target<=m.minute
        )
        SELECT execution_id,market,venue,quote_symbol,horizon_minutes,observation_time,observation_price,
          execution_vwap AS reference_price,
          CASE WHEN side='buy' THEN (observation_price-execution_vwap)/nullif(execution_vwap,0)*10000
               WHEN side='sell' THEN (execution_vwap-observation_price)/nullif(execution_vwap,0)*10000 END AS favorable_move_bps
        FROM observations
    "#,
    )?;
    copy(
        &conn,
        stage,
        "execution_cohorts",
        r#"
        SELECT execution_id,market,venue,quote_symbol,side,
          CASE WHEN executed_size*execution_vwap<10000 THEN 'under_10k'
               WHEN executed_size*execution_vwap<100000 THEN '10k_to_100k'
               WHEN executed_size*execution_vwap<1000000 THEN '100k_to_1m' ELSE '1m_plus' END AS size_cohort,
          CASE WHEN epoch_ms(end_at)-epoch_ms(start)<60000 THEN 'under_1m'
               WHEN epoch_ms(end_at)-epoch_ms(start)<3600000 THEN '1m_to_1h' ELSE '1h_plus' END AS duration_cohort,
          executed_size*execution_vwap AS executed_notional,gross_cost_bps_ex_twap AS cost_bps
        FROM executions
    "#,
    )?;
    copy(
        &conn,
        stage,
        "market_performance_daily",
        r#"
        SELECT CAST(CAST(end_at AS TIMESTAMP) AS DATE) AS day,market,venue,quote_symbol,count(*)::UBIGINT AS execution_count,
          count(gross_cost_bps_ex_twap)::UBIGINT AS benchmarked_count,
          sum(executed_size*execution_vwap) AS executed_notional,
          median(gross_cost_bps_ex_twap) AS median_cost_bps,
          sum(gross_cost_quote_ex_twap)/nullif(sum(market_vwap_ex_twap*executed_size)
            FILTER (WHERE gross_cost_bps_ex_twap IS NOT NULL),0)*10000 AS weighted_cost_bps
        FROM executions GROUP BY 1,2,3,4 ORDER BY 1,2,3,4
    "#,
    )?;
    copy(
        &conn,
        stage,
        "execution_cost_distributions",
        r#"
        SELECT CAST(CAST(end_at AS TIMESTAMP) AS DATE) AS day,market,venue,quote_symbol,side,b.benchmark_type,
          count(b.cost_bps)::UBIGINT AS sample_count,
          quantile_cont(b.cost_bps,0.25) AS p25_bps,median(b.cost_bps) AS p50_bps,
          quantile_cont(b.cost_bps,0.75) AS p75_bps,quantile_cont(b.cost_bps,0.95) AS p95_bps
        FROM executions CROSS JOIN LATERAL
          (VALUES ('inclusive',gross_cost_bps),('ex_twap',gross_cost_bps_ex_twap)) b(benchmark_type,cost_bps)
        GROUP BY 1,2,3,4,5,6 ORDER BY 1,2,3,4,5,6
    "#,
    )?;
    copy(
        &conn,
        stage,
        "hourly_execution_statistics",
        r#"
        SELECT date_trunc('hour',CAST(end_at AS TIMESTAMP)) AS hour,market,venue,quote_symbol,side,
          count(*)::UBIGINT AS execution_count,count(gross_cost_bps_ex_twap)::UBIGINT AS benchmarked_count,
          sum(executed_size*execution_vwap) AS executed_notional,median(gross_cost_bps_ex_twap) AS median_cost_bps
        FROM executions GROUP BY 1,2,3,4,5 ORDER BY 1,2,3,4,5
    "#,
    )?;
    let rejected = data_root.join("rejected");
    let quality = if has_any_parquet(&rejected) {
        format!(
            r#"
          UNION ALL SELECT coalesce(fill_id,source_file)||':'||rejection_reason AS issue_id,
            'normalized' AS dataset,source_file,NULL::UBIGINT AS row_number,'warning' AS severity,
            rejection_reason AS code,rejection_reason AS message,timestamp AS observed_at
          FROM read_parquet('{}',union_by_name=true)
        "#,
            sql_path(&rejected.join("**/*.parquet"))
        )
    } else {
        String::new()
    };
    copy(
        &conn,
        stage,
        "data_quality_issues",
        &format!(
            r#"
        SELECT execution_id AS issue_id,'executions' AS dataset,NULL::VARCHAR AS source_file,
          NULL::UBIGINT AS row_number,'warning' AS severity,'benchmark_coverage' AS code,
          benchmark_coverage_status AS message,end_at AS observed_at
        FROM executions WHERE benchmark_coverage_status<>'complete'
        {quality}
    "#
        ),
    )?;
    Ok(())
}

fn copy(conn: &Connection, stage: &Path, name: &str, sql: &str) -> Result<()> {
    conn.execute_batch(&format!(
        "COPY ({sql}) TO '{}' (FORMAT PARQUET, COMPRESSION ZSTD);",
        sql_path(&stage.join(format!("{name}.parquet")))
    ))?;
    Ok(())
}

/// Switch readers only after every table has been written successfully.
pub(crate) fn publish(data_root: &Path, generation: &str) -> Result<()> {
    let path = data_root.join("processed/analytics-current.json");
    let temp = path.with_extension(format!("json.{}.part", std::process::id()));
    fs::write(&temp, serde_json::to_vec(generation)?)?;
    fs::rename(temp, path)?;
    Ok(())
}

pub fn current(data_root: &Path) -> Option<PathBuf> {
    let bytes = fs::read(data_root.join("processed/analytics-current.json")).ok()?;
    let generation: String = serde_json::from_slice(&bytes).ok()?;
    if !generation.bytes().all(|b| b.is_ascii_digit() || b == b'-') || generation.is_empty() {
        return None;
    }
    let path = data_root.join("processed/analytics").join(generation);
    path.is_dir().then_some(path)
}
