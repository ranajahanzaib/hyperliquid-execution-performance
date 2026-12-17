export type Side = "buy" | "sell" | "mixed";
export type BenchmarkType = "any" | "inclusive" | "ex_twap";
export type BenchmarkCoverage = "any" | "complete" | "partial" | "unavailable";

export type ExecutionFilters = {
  market?: string;
  venue?: string;
  side?: Side | "all";
  period?: "7d" | "30d" | "90d" | "all";
  q?: string;
  min_notional?: number;
  max_notional?: number;
  min_duration_ms?: number;
  max_duration_ms?: number;
  min_participation_pct?: number;
  max_participation_pct?: number;
  min_cost_bps?: number;
  max_cost_bps?: number;
  benchmark_type?: BenchmarkType;
  coverage?: BenchmarkCoverage;
};

export type Coverage = {
  dataset: string;
  source_revision: string;
  first_timestamp: string | null;
  last_timestamp: string | null;
  row_count: number;
  file_count: number;
  bytes: number;
  last_ingested_at: string | null;
  files: { path: string; revision: string; size_bytes: number; sha256: string; retrieved_at: string | null }[];
};

export type ExecutionSummary = {
  execution_id: string;
  address: string;
  market: string;
  venue: string;
  side: Side;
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

export type FeeBreakdown = { currency: string; amount: string; fill_count: number };
export type MakerTakerBreakdown = { classification: string; fill_count: number; executed_size: string };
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
export type ExecutionPage = { items: ExecutionSummary[]; total: number; offset: number; limit: number };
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
export type OverviewStats = {
  total_orders: number;
  benchmarked_orders: number;
  median_cost_bps: string | null;
  complete_benchmark_orders: number;
  partial_benchmark_orders: number;
  unavailable_benchmark_orders: number;
};
export type CostPoint = { date: string; median_bps: string; p75_bps: string; sample_size: number };
export type VenueCount = { venue: string; order_count: number };
export type Overview = {
  coverage: Coverage[];
  executions: ExecutionSummary[];
  markets: string[];
  venue_counts: VenueCount[];
  stats: OverviewStats;
  cost_series: CostPoint[];
};
export type ApiError = { error: string; detail?: string };

export type PageRequest = { offset?: number; limit?: number };
export type ExecutionListRequest = ExecutionFilters & PageRequest;
export type MarkoutRequest = ExecutionFilters;
export type ReplayRequest = PageRequest & { from?: string; to?: string; include_market?: boolean };
export type CompareRequest = { execution_ids: string[]; benchmark_type?: Exclude<BenchmarkType, "any"> };
export type ResearchRequest = {
  query: string;
  filters?: ExecutionFilters;
  execution_ids?: string[];
  benchmark_type?: Exclude<BenchmarkType, "any">;
};
export type CostAnalyticsRequest = ExecutionFilters & {
  group_by?: "market" | "venue" | "side" | "day";
  bucket_width?: number;
};
export type DataQualityRequest = PageRequest & { dataset?: string; severity?: "info" | "warning" | "error" };

export type MarkoutResult = { execution_id: string; markouts: ExecutionMarkout[] };
export type ReplayEvent = { timestamp: string; fill: Omit<ChildFill, "cumulative_pct">; market_vwap: string | null };
export type ReplayResult = {
  execution: Pick<ExecutionSummary, "execution_id" | "market" | "venue" | "start" | "quote_symbol">;
  events: ReplayEvent[];
  market_series: MarketSeriesPoint[];
  next_offset: number | null;
  market_series_truncated: boolean;
};
export type CostAnalyticsRow = {
  key: string;
  execution_count: number;
  benchmarked_execution_count: number;
  median_cost_bps: string | null;
  p75_cost_bps: string | null;
  notional_weighted_cost_bps: string | null;
  quote_symbol: string;
};
export type AnalyticsResult<T> = { benchmark_type: Exclude<BenchmarkType, "any">; rows: T[]; methodology_version: string; truncated: boolean };
export type CostAnalytics = AnalyticsResult<CostAnalyticsRow>;
export type DistributionRow = { market: string; venue: string; quote_symbol: string; lower_bps: string; upper_bps: string; sample_count: number };
export type HeatmapRow = { market: string; venue: string; quote_symbol: string; weekday: number; hour: number; sample_count: number; median_cost_bps: string | null };
export type ParticipationRow = { market: string; venue: string; quote_symbol: string; side: Side; sample_count: number; median_participation_pct: string | null; p75_participation_pct: string | null };
export type MarkoutRow = { market: string; venue: string; quote_symbol: string; side: Side; horizon_minutes: number; sample_count: number; weighted_markout_bps: string | null };
export type ComparisonResult = { items: ExecutionSummary[]; benchmark_type: Exclude<BenchmarkType, "any"> };
export type ResearchResult = { query: string; items: ExecutionSummary[]; total: number; methodology: string };
export type DataQualityIssue = {
  issue_id: string;
  dataset: string;
  source_file: string | null;
  row_number: number | null;
  severity: "info" | "warning" | "error";
  code: string;
  message: string;
  observed_at: string | null;
};
export type DataQualityResult = { items: DataQualityIssue[]; total: number; offset: number; limit: number };

export type ApiClientOptions = {
  baseUrl?: string;
  fetch?: typeof globalThis.fetch;
  headers?: HeadersInit;
};

export class ApiClientError extends Error {
  readonly status: number;
  readonly payload: unknown;

  constructor(status: number, payload: unknown) {
    const detail = isApiError(payload) ? payload.detail ?? payload.error : `Request failed (${status})`;
    super(detail);
    this.name = "ApiClientError";
    this.status = status;
    this.payload = payload;
  }
}

function isApiError(value: unknown): value is ApiError {
  return typeof value === "object" && value !== null && "error" in value && typeof value.error === "string";
}

function queryString(values: object): string {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(values)) {
    if (value === undefined || value === null || value === "") continue;
    if (Array.isArray(value)) {
      for (const item of value) params.append(key, String(item));
    } else {
      params.set(key, String(value));
    }
  }
  const encoded = params.toString();
  return encoded ? `?${encoded}` : "";
}

export function createApiClient(options: ApiClientOptions = {}) {
  const baseUrl = (options.baseUrl ?? "http://127.0.0.1:8080").replace(/\/$/, "");
  const request = options.fetch ?? globalThis.fetch;

  async function get<T>(path: string): Promise<T> {
    const response = await request(`${baseUrl}${path}`, { headers: options.headers });
    const payload: unknown = await response.json().catch(() => undefined);
    if (!response.ok) throw new ApiClientError(response.status, payload);
    return payload as T;
  }

  async function post<TBody, TResponse>(path: string, body: TBody): Promise<TResponse> {
    const response = await request(`${baseUrl}${path}`, {
      method: "POST",
      headers: { "content-type": "application/json", ...Object.fromEntries(new Headers(options.headers).entries()) },
      body: JSON.stringify(body),
    });
    const payload: unknown = await response.json().catch(() => undefined);
    if (!response.ok) throw new ApiClientError(response.status, payload);
    return payload as TResponse;
  }

  async function csv(path: string): Promise<string> {
    const response = await request(`${baseUrl}${path}`, { headers: options.headers });
    if (!response.ok) throw new ApiClientError(response.status, await response.json().catch(() => undefined));
    return response.text();
  }

  return {
    health: () => get<{ status: string }>("/api/v1/health"),
    ready: () => get<{ status: string }>("/api/v1/ready"),
    overview: (filters: ExecutionFilters = {}) => get<Overview>(`/api/v1/overview${queryString(filters)}`),
    executions: (params: ExecutionListRequest = {}) => get<ExecutionPage>(`/api/v1/executions${queryString(params)}`),
    execution: (id: string, params: PageRequest & { include_analysis?: boolean } = {}) =>
      get<ExecutionDetail>(`/api/v1/executions/${encodeURIComponent(id)}${queryString(params)}`),
    markets: (filters: ExecutionFilters = {}) => get<MarketPerformance[]>(`/api/v1/markets${queryString(filters)}`),
    market: (id: string) => get<{ market: string; cohorts: MarketPerformance[] }>(`/api/v1/markets/${encodeURIComponent(id)}`),
    marketPerformance: (id: string, filters: ExecutionFilters = {}) =>
      get<MarketPerformance[]>(`/api/v1/markets/${encodeURIComponent(id)}/performance${queryString(filters)}`),
    metadata: () => get<{ api_version: string; methodology_version: string; coverage: Coverage[]; markout_horizons_minutes: number[] }>("/api/v1/metadata"),
    coverage: () => get<Coverage[]>("/api/v1/coverage"),
    fills: (id: string, params: PageRequest = {}) =>
      get<{ execution_id: string; items: ChildFill[]; total: number; offset: number; limit: number }>(`/api/v1/executions/${encodeURIComponent(id)}/fills${queryString(params)}`),
    trajectory: (id: string) =>
      get<{ execution_id: string; market_series: MarketSeriesPoint[]; truncated: boolean }>(`/api/v1/executions/${encodeURIComponent(id)}/trajectory`),
    benchmarks: (id: string) => get<Pick<ExecutionSummary, "market_vwap" | "market_trade_volume" | "market_vwap_ex_twap" | "market_trade_volume_ex_twap" | "gross_cost_bps" | "gross_cost_bps_ex_twap" | "trade_id_match_coverage_pct"> & { execution_id: string; coverage: string }>(`/api/v1/executions/${encodeURIComponent(id)}/benchmarks`),
    replay: (id: string, params: ReplayRequest = {}) =>
      get<ReplayResult>(`/api/v1/executions/${encodeURIComponent(id)}/replay${queryString(params)}`),
    executionMarkouts: (id: string) =>
      get<MarkoutResult>(`/api/v1/executions/${encodeURIComponent(id)}/markouts`),
    markouts: (params: MarkoutRequest = {}) => get<AnalyticsResult<MarkoutRow>>(`/api/v1/analytics/markouts${queryString(params)}`),
    costs: (params: CostAnalyticsRequest = {}) => get<CostAnalytics>(`/api/v1/analytics/costs${queryString(params)}`),
    distributions: (params: CostAnalyticsRequest = {}) => get<AnalyticsResult<DistributionRow>>(`/api/v1/analytics/distributions${queryString(params)}`),
    heatmap: (params: ExecutionFilters = {}) => get<AnalyticsResult<HeatmapRow>>(`/api/v1/analytics/heatmap${queryString(params)}`),
    participation: (params: ExecutionFilters = {}) => get<AnalyticsResult<ParticipationRow>>(`/api/v1/analytics/participation${queryString(params)}`),
    compare: (body: CompareRequest) => post<CompareRequest, ComparisonResult>("/api/v1/compare", body),
    research: (body: ResearchRequest) => post<ResearchRequest, ResearchResult>("/api/v1/research", body),
    dataQuality: (params: DataQualityRequest = {}) => get<DataQualityResult>(`/api/v1/data/quality${queryString(params)}`),
    ingestionRuns: (params: PageRequest = {}) => get<{ items: Record<string, unknown>[]; total: number; offset: number; limit: number }>(`/api/v1/data/ingestion-runs${queryString(params)}`),
    exportExecutions: (params: ExecutionFilters = {}) => csv(`/api/v1/export/executions${queryString(params)}`),
  };
}

export type ApiClient = ReturnType<typeof createApiClient>;
