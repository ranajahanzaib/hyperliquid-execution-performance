import { createServer } from "node:http";

const port = Number(process.env.PLAYWRIGHT_API_PORT ?? 45682);
const base = Date.parse("2025-11-18T12:00:00Z");
const iso = (ms) => new Date(ms).toISOString();
const executions = [
  ["BTC", "buy", 7, 100, 102],
  ["ETH", "sell", 8, 200, 198],
  ["BTC", "sell", 9, 101, 99],
].map(([market, side, id, first, last], i) => {
  const start = base - i * 3_600_000;
  return {
    execution_id: `hyperliquid:0xabc:${market}:${id}`, address: "0xabc", market,
    venue: "hyperliquid", side, start: iso(start), end: iso(start + 120_000),
    fill_count: 2, executed_size: "5", execution_vwap: String((first * 2 + last * 3) / 5),
    market_vwap: String(first), market_trade_volume: "50", gross_cost_quote: "2",
    gross_cost_bps: "4", fees_quote: "0.5", all_in_cost_quote: "2.5",
    participation_pct: "10", quote_symbol: "USDC", market_vwap_ex_twap: String(first + 1),
    market_trade_volume_ex_twap: "45", gross_cost_quote_ex_twap: "1",
    gross_cost_bps_ex_twap: "2", all_in_cost_quote_ex_twap: "1.5",
    trade_id_match_coverage_pct: "10", benchmark_coverage_status: "complete",
    first, last,
  };
});

function fills(row) {
  return [0, 1].map((i) => ({
    timestamp: iso(Date.parse(row.start) + i * 120_000),
    child_order_id: String(i + 1), trade_id: String(1001 + i), transaction_hash: `tx${i}`,
    side: row.side, price: String(i ? row.last : row.first), quantity: i ? "3" : "2",
    notional: String((i ? row.last : row.first) * (i ? 3 : 2)),
    fee: i ? "0.3" : "0.2", fee_currency: "USDC", maker_taker: "taker",
    cumulative_size: i ? "5" : "2", cumulative_vwap: i ? row.execution_vwap : String(row.first),
    cumulative_pct: i ? "100" : "40",
  }));
}

function series(row) {
  return [0, 1, 2].map((i) => ({
    timestamp: iso(Date.parse(row.start) + i * 60_000),
    market_vwap: String(row.first + i), market_volume: "20", market_quote_volume: "2000",
    cumulative_market_volume: String((i + 1) * 20), cumulative_execution_size: i ? "2" : "2",
    cumulative_participation_pct: "10",
  }));
}

function marks(row) {
  return [1, 5, 15, 30, 60].map((horizon) => ({
    horizon_minutes: horizon, observation_time: iso(Date.parse(row.end) + horizon * 60_000),
    reference: "parent execution VWAP", price: String(row.last + 1),
    favorable_move_quote: "1", favorable_move_bps: "10",
  }));
}

function markets(rows) {
  return [...new Set(rows.map((r) => r.market))].map((market) => ({
    market, venue: "hyperliquid", quote_symbol: "USDC",
    execution_count: rows.filter((r) => r.market === market).length,
    benchmarked_execution_count: rows.filter((r) => r.market === market).length,
    executed_notional: "1000", median_cost_bps: "2", notional_weighted_cost_bps: "2",
    favorable_execution_rate_pct: "50", median_observed_duration_ms: "120000",
  }));
}

createServer(async (req, res) => {
  const url = new URL(req.url ?? "/", "http://127.0.0.1");
  const path = url.pathname.split("/").filter(Boolean).map(decodeURIComponent);
  const params = url.searchParams;
  let rows = executions.filter((r) =>
    (!params.get("market") || params.get("market") === "all" || r.market === params.get("market")) &&
    (!params.get("venue") || r.venue === params.get("venue")) &&
    (!params.get("side") || params.get("side") === "all" || r.side === params.get("side")) &&
    (!params.get("q") || JSON.stringify(r).toLowerCase().includes(params.get("q").toLowerCase())));
  let body;
  if (url.pathname === "/health") body = { status: "ready" };
  else if (path[0] === "api" && path[1] === "v1") {
    if (path[2] === "overview") body = {
      coverage: [{ dataset: "twap_fills", source_revision: "fixture", first_timestamp: executions[2].start,
        last_timestamp: executions[0].end, row_count: 6, file_count: 1, bytes: 1024,
        last_ingested_at: executions[0].end, files: [] }],
      executions: rows, markets: [...new Set(executions.map((r) => r.market))],
      venue_counts: [{ venue: "hyperliquid", order_count: rows.length }],
      stats: { total_orders: rows.length, benchmarked_orders: rows.length, median_cost_bps: "2",
        complete_benchmark_orders: rows.length, partial_benchmark_orders: 0, unavailable_benchmark_orders: 0 },
      cost_series: [{ date: "2025-11-18", median_bps: "2", p75_bps: "3", sample_size: rows.length }],
    };
    else if (path[2] === "markets") body = path[3]
      ? { market: path[3], cohorts: markets(rows.filter((r) => r.market === path[3])) } : markets(rows);
    else if (path[2] === "compare" && req.method === "POST") {
      let input = "";
      for await (const chunk of req) input += chunk;
      const selection = JSON.parse(input);
      body = { items: executions.filter((r) => selection.execution_ids.includes(r.execution_id)), benchmark_type: "ex_twap" };
    } else if (path[2] === "executions" && !path[3]) {
      const offset = Number(params.get("offset") ?? 0);
      const limit = Number(params.get("limit") ?? 50);
      body = { items: rows.slice(offset, offset + limit), total: rows.length, offset, limit };
    } else if (path[2] === "executions") {
      const row = executions.find((r) => r.execution_id === path[3]);
      if (row) {
        const offset = Number(params.get("offset") ?? 0);
        const limit = Number(params.get("limit") ?? 100);
        if (path[4] === "replay") body = {
          execution: row, events: fills(row).slice(offset, offset + limit).map((fill) => ({
            timestamp: fill.timestamp, fill, market_vwap: null,
          })), market_series: series(row), next_offset: offset + limit < 2 ? offset + limit : null,
          market_series_truncated: false,
        };
        else if (path[4] === "markouts") body = { execution_id: row.execution_id, markouts: marks(row) };
        else body = {
          execution: row, fills: fills(row).slice(offset, offset + limit), fill_count: 2, offset, limit,
          fee_breakdown: [{ currency: "USDC", amount: "0.5", fill_count: 2 }],
          maker_taker_breakdown: [{ classification: "taker", fill_count: 2, executed_size: "5" }],
          market_series: series(row), market_series_truncated: false, markouts: marks(row),
        };
      }
    }
  }
  res.writeHead(body === undefined ? 404 : 200, { "content-type": "application/json" });
  res.end(JSON.stringify(body ?? { error: "Not found" }));
}).listen(port, "127.0.0.1");
