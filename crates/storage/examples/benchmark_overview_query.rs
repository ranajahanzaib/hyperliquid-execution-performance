use duckdb::Connection;
use std::{env, path::PathBuf, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_root = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data"));
    let executions = data_root.join("processed/executions.parquet");
    let path = executions.to_string_lossy().replace('\'', "''");
    let query = format!(
        "SELECT count(*)::UBIGINT, count(gross_cost_bps_ex_twap)::UBIGINT, median(gross_cost_bps_ex_twap)::VARCHAR, count(*) FILTER (WHERE benchmark_coverage_status='complete')::UBIGINT, count(*) FILTER (WHERE benchmark_coverage_status='partial')::UBIGINT, count(*) FILTER (WHERE benchmark_coverage_status='unavailable')::UBIGINT FROM read_parquet('{path}')"
    );
    let connection = Connection::open_in_memory()?;
    connection.query_row(&query, [], |_| Ok(()))?;

    let mut samples = Vec::with_capacity(21);
    for _ in 0..21 {
        let start = Instant::now();
        connection.query_row(&query, [], |_| Ok(()))?;
        samples.push(start.elapsed().as_secs_f64() * 1_000.0);
    }
    samples.sort_by(f64::total_cmp);
    println!("duckdb_overview_aggregate_median_ms={:.3}", samples[10]);
    Ok(())
}
