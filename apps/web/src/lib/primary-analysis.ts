import type { ExecutionSummary, MarketSeriesPoint, ReplayResult, ExecutionMarkout, ReplayEvent } from "@execution-intelligence/api-client";

export function timeValue(value: string): number {
  const normalized = value.replace(" ", "T").replace(/([+-]\d\d)$/, "$1:00");
  const result = Date.parse(/[zZ]|[+-]\d\d:\d\d$/.test(normalized) ? normalized : normalized + "Z");
  return Number.isFinite(result) ? result : 0;
}

export function numeric(value: string | number | null | undefined): number | null {
  if (value == null || value === "") return null;
  const result = Number(value);
  return Number.isFinite(result) ? result : null;
}

export function display(value: number | null, digits = 2) {
  return value == null ? "Unavailable" : value.toLocaleString(undefined, { maximumFractionDigits: digits });
}

export async function workspaceRequest<T>(path: string, body?: unknown): Promise<T> {
  let response: Response;
  for (let attempt = 0; ; attempt++) {
    response = await fetch(`/api/workspace/${path}`, {
      cache: "no-store",
      ...(body === undefined ? {} : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }),
    });
    if (response.status !== 503 || attempt >= 4) break;
    await new Promise(resolve => setTimeout(resolve, 200 * 2 ** attempt));
  }
  if (!response.ok) throw new Error(`Request failed (${response.status})`);
  return response.json() as Promise<T>;
}

export async function executionSample(params: { offset?: number; limit?: number; q?: string; market?: string; venue?: string; side?: string } = {}): Promise<{ items: ExecutionSummary[]; total: number }> {
  const query = new URLSearchParams({ period: "all", limit: String(params.limit ?? 250), offset: String(params.offset ?? 0) });
  if (params.q) query.set("q", params.q);
  if (params.market) query.set("market", params.market);
  if (params.venue) query.set("venue", params.venue);
  if (params.side) query.set("side", params.side);
  const response = await fetch(`/api/v1/executions?${query}`, { cache: "no-store" });
  if (!response.ok) throw new Error("Execution history unavailable");
  return response.json() as Promise<{ items: ExecutionSummary[]; total: number }>;
}

export async function replayData(row: ExecutionSummary): Promise<ReplayResult> {
  const id = encodeURIComponent(row.execution_id);
  const events: ReplayResult["events"] = [];
  const series = new Map<string, MarketSeriesPoint>();
  let offset: number | null = 0;
  let last: ReplayResult | undefined;
  while (offset !== null) {
    const query = new URLSearchParams({ offset: String(offset), limit: "1000", to: row.end });
    const page: ReplayResult = await workspaceRequest(`executions/${id}/replay?${query}`);
    events.push(...page.events);
    for (const point of page.market_series) series.set(point.timestamp, point);
    last = page;
    if (page.next_offset !== null && page.next_offset <= offset) throw new Error("Invalid replay pagination");
    offset = page.next_offset;
  }
  if (!last) throw new Error("Replay unavailable");
  return { ...last, events, market_series: [...series.values()].sort((a, b) => timeValue(a.timestamp) - timeValue(b.timestamp)) };
}

export function observedSeries(series: MarketSeriesPoint[], cursor: number) {
  // Minute VWAP is known only after the complete minute has elapsed.
  return series.filter(point => timeValue(point.timestamp) + 60_000 <= cursor);
}

export function realizedVolatility(series: MarketSeriesPoint[]): number | null {
  const prices = series.map(p => numeric(p.market_vwap)).filter((n): n is number => n != null && n > 0);
  if (prices.length < 3) return null;
  const returns = prices.slice(1).map((p, i) => Math.log(p / prices[i]));
  return Math.sqrt(returns.reduce((sum, x) => sum + x * x, 0) / returns.length) * 10_000;
}

export async function mapLimited<T, R>(items: T[], fn: (item: T) => Promise<R>, concurrency = 2): Promise<R[]> {
  const result: R[] = new Array(items.length);
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(concurrency, items.length) }, async () => {
    for (;;) {
      const index = next++;
      if (index >= items.length) return;
      result[index] = await fn(items[index]);
    }
  }));
  return result;
}

export type MarkoutObservation = { row: ExecutionSummary; marks: ExecutionMarkout[]; fills: ReplayEvent["fill"][]; volatility: number | null };

export async function markoutObservation(row: ExecutionSummary): Promise<MarkoutObservation> {
  const id = encodeURIComponent(row.execution_id);
  const [marks, replay] = await Promise.all([
    workspaceRequest<{ markouts: ExecutionMarkout[] }>(`executions/${id}/markouts`),
    replayData(row),
  ]);
  return { row, marks: marks.markouts, fills: replay.events.map(event => event.fill), volatility: realizedVolatility(replay.market_series) };
}

export function directionalMark(price: number, reference: number, side: string): number | null {
  if (!(price > 0 && reference > 0) || !["buy", "sell"].includes(side)) return null;
  return (side === "buy" ? price - reference : reference - price) / reference * 10_000;
}
