#[path = "../../../tests/fixtures/mod.rs"]
mod fixtures;

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use std::{fs, process::Command};
use tower::ServiceExt;

fn cli(args: &[&str]) {
    let result = Command::new(env!("CARGO_BIN_EXE_execution-cli"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "command {args:?} failed:\n{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

fn near(value: &Value, expected: f64) {
    let actual = value.as_str().unwrap().parse::<f64>().unwrap();
    assert!((actual - expected).abs() < 1e-7, "{actual} != {expected}");
}

async fn request(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    let response = app
        .clone()
        .oneshot(
            builder
                .body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 2_000_000).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

async fn get(app: &axum::Router, uri: &str) -> Value {
    let (status, body) = request(app, "GET", uri, None).await;
    assert_eq!(status, StatusCode::OK, "{uri}: {body}");
    serde_json::from_str(&body).unwrap()
}

#[tokio::test]
async fn imported_fixtures_run_through_the_pipeline_and_api() {
    let root = fixtures::FixtureRoot::new();
    let raw = root.0.join("raw");
    let root_arg = root.0.to_str().unwrap();
    let twap = fixtures::fixture("twap_fills_2025-11.parquet");
    let market = fixtures::fixture("fills_perp_hyperliquid_2025-11-18.parquet");
    cli(&[
        "import",
        "--dataset",
        "twap-fills",
        "--input",
        twap.to_str().unwrap(),
        "--output",
        raw.to_str().unwrap(),
    ]);
    cli(&[
        "import",
        "--dataset",
        "fills-perp",
        "--input",
        market.to_str().unwrap(),
        "--venue",
        "hyperliquid",
        "--output",
        raw.to_str().unwrap(),
    ]);
    assert_eq!(
        fs::read(&twap).unwrap(),
        fs::read(raw.join("twap_fills/twap_fills_2025-11.parquet")).unwrap()
    );
    assert_eq!(
        fs::read(&market).unwrap(),
        fs::read(raw.join("fills_perp/hyperliquid/fills_perp_hyperliquid_2025-11-18.parquet"))
            .unwrap()
    );
    for dataset in ["twap-fills", "fills-perp"] {
        cli(&["normalize", "--dataset", dataset, "--data-dir", root_arg]);
    }
    assert!(
        root.0
            .join("normalized/twap_fills/twap_fills_2025-11.parquet")
            .is_file()
    );
    assert!(
        root.0
            .join("rejected/twap_fills/twap_fills_2025-11.parquet")
            .is_file()
    );
    cli(&["reconstruct", "--data-dir", root_arg]);
    let generation = execution_storage::analytics_directory(&root.0).unwrap();
    for table in [
        "markets",
        "market_aggregates",
        "execution_benchmarks",
        "execution_markouts",
        "execution_cohorts",
        "market_performance_daily",
        "execution_cost_distributions",
        "hourly_execution_statistics",
        "data_quality_issues",
    ] {
        assert!(
            generation.join(format!("{table}.parquet")).is_file(),
            "{table}"
        );
    }
    assert!(generation.join("market_trades").is_dir());
    let app = execution_api::app(root.0.clone()).unwrap();
    let page = get(&app, "/api/v1/executions?period=all&limit=1").await;
    assert_eq!(page["total"], 2);
    let page2 = get(&app, "/api/v1/executions?period=all&limit=1&offset=1").await;
    assert_ne!(
        page["items"][0]["execution_id"],
        page2["items"][0]["execution_id"]
    );
    let btc = get(&app, "/api/v1/executions?market=BTC&period=all").await;
    let execution = &btc["items"][0];
    assert_eq!(execution["execution_id"], "hyperliquid:0xabc:BTC:7");
    assert_eq!(execution["fill_count"], 2);
    near(&execution["execution_vwap"], 106.0);
    near(&execution["market_vwap"], 740.0 / 7.0);
    near(&execution["market_vwap_ex_twap"], 108.0);
    near(&execution["gross_cost_quote_ex_twap"], -10.0);
    near(&execution["fees_quote"], 0.5);
    near(&execution["participation_pct"], 500.0 / 7.0);
    let id = "hyperliquid:0xabc:BTC:7";
    let fills = get(
        &app,
        &format!("/api/v1/executions/{id}/fills?limit=1&offset=1"),
    )
    .await;
    assert_eq!(fills["total"], 2);
    assert_eq!(fills["items"][0]["trade_id"], "1002");
    let markouts = get(&app, &format!("/api/v1/executions/{id}/markouts")).await;
    near(&markouts["markouts"][0]["price"], 112.0);
    let replay = get(
        &app,
        &format!("/api/v1/executions/{id}/replay?to=2025-11-18T00:00:00Z"),
    )
    .await;
    assert_eq!(replay["events"].as_array().unwrap().len(), 1);
    assert!(replay["events"][0]["fill"].get("cumulative_pct").is_none());
    assert!(replay["market_series"].as_array().unwrap().is_empty());
    execution_storage::endpoints::quality(&root.0, None, None, 0, 250).unwrap();
    let quality = get(&app, "/api/v1/data/quality?limit=250").await;
    assert!(quality["total"].as_u64().unwrap() >= 2);
    let costs = get(&app, "/api/v1/analytics/costs?market=BTC&min_notional=1").await;
    assert_eq!(costs["rows"][0]["execution_count"], 1);
    let distributions = get(&app, "/api/v1/analytics/distributions?bucket_width=5").await;
    assert!(!distributions["rows"].as_array().unwrap().is_empty());
    let runs = get(&app, "/api/v1/data/ingestion-runs?limit=2").await;
    assert_eq!(runs["total"], 4);
    let (status, comparison) = request(
        &app,
        "POST",
        "/api/v1/compare",
        Some(json!({"execution_ids":[id,"hyperliquid:0xabc:ETH:8"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{comparison}");
    let (status, csv) = request(
        &app,
        "GET",
        "/api/v1/export/executions?market=BTC&period=all",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{csv}");
    assert_eq!(csv.lines().count(), 2);
    assert!(csv.contains(id));
    let (status, _) = request(&app, "GET", "/api/v1/executions/missing/markouts", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
