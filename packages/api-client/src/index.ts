export type Coverage = {
  dataset: string;
  source_revision: string;
  first_timestamp: string | null;
  last_timestamp: string | null;
  row_count: number;
  file_count: number;
  bytes: number;
  last_ingested_at: string | null;
  files: {
    path: string;
    revision: string;
    size_bytes: number;
    sha256: string;
    retrieved_at: string | null;
  }[];
};

export type ExecutionSummary = {
  execution_id: string;
  address: string;
  market: string;
  venue: string;
  side: "buy" | "sell" | "mixed";
  start: string;
  end: string;
  fill_count: number;
  executed_size: string;
  execution_vwap: string;
  market_vwap: string | null;
  market_trade_volume: string | null;
  gross_cost_quote: string | null;
  gross_cost_bps: string | null;
  fees_quote: string | null;
  all_in_cost_quote: string | null;
  participation_pct: string | null;
  quote_symbol: string;
  market_vwap_ex_twap: string | null;
  market_trade_volume_ex_twap: string | null;
  gross_cost_quote_ex_twap: string | null;
  gross_cost_bps_ex_twap: string | null;
  all_in_cost_quote_ex_twap: string | null;
  trade_id_match_coverage_pct: string | null;
  benchmark_coverage_status: "complete" | "partial" | "unavailable";
};

export type ChildFill = {
  timestamp: string;
  child_order_id: string | null;
  trade_id: string | null;
  transaction_hash: string | null;
  side: "buy" | "sell";
  price: string;
  quantity: string;
  notional: string;
  fee: string | null;
  fee_currency: string | null;
  maker_taker: "maker" | "taker" | null;
  cumulative_size: string;
  cumulative_vwap: string;
  cumulative_pct: string;
};

export type FeeBreakdown = {
  currency: string;
  amount: string;
  fill_count: number;
};

export type MakerTakerBreakdown = {
  classification: string;
  fill_count: number;
  executed_size: string;
};

export type MarketSeriesPoint = {
  timestamp: string;
  market_vwap: string | null;
  market_volume: string | null;
  market_quote_volume: string | null;
  cumulative_market_volume: string | null;
  cumulative_execution_size: string | null;
  cumulative_participation_pct: string | null;
};

export type ExecutionMarkout = {
  horizon_minutes: number;
  observation_time: string | null;
  reference: string;
  price: string | null;
  favorable_move_quote: string | null;
  favorable_move_bps: string | null;
};

export type ExecutionDetail = {
  execution: ExecutionSummary;
  fills: ChildFill[];
  fill_count: number;
  offset: number;
  limit: number;
  fee_breakdown: FeeBreakdown[];
  maker_taker_breakdown: MakerTakerBreakdown[];
  market_series: MarketSeriesPoint[];
  market_series_truncated: boolean;
  markouts: ExecutionMarkout[];
};

export type ExecutionPage = {
  items: ExecutionSummary[];
  total: number;
  offset: number;
  limit: number;
};

export type MarketPerformance = {
  market: string;
  venue: string;
  quote_symbol: string;
  execution_count: number;
  benchmarked_execution_count: number;
  executed_notional: string;
  median_cost_bps: string | null;
  notional_weighted_cost_bps: string | null;
  favorable_execution_rate_pct: string | null;
  median_observed_duration_ms: string | null;
};

export type ApiError = { error: string; detail?: string };
