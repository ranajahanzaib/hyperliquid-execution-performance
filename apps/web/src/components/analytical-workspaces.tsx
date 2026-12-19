"use client";

import { useQuery } from "@tanstack/react-query";
import { Download, FlaskConical, SlidersHorizontal } from "lucide-react";
import { useMemo, useState } from "react";
import "./analytical-workspaces.css";

type Execution = {
  execution_id: string;
  market: string;
  venue: string;
  side: string;
  start: string;
  end: string;
  fill_count: number;
  executed_size: string;
  execution_vwap: string;
  gross_cost_quote: string | null;
  gross_cost_bps: string | null;
  fees_quote: string | null;
  all_in_cost_quote: string | null;
  gross_cost_quote_ex_twap: string | null;
  gross_cost_bps_ex_twap: string | null;
  all_in_cost_quote_ex_twap: string | null;
  participation_pct: string | null;
  quote_symbol: string;
};
type Page = { items: Execution[]; total: number; offset: number; limit: number };
const PAGE_SIZE = 250;
const value = (raw: string | number | null | undefined) => {
  if (raw == null || raw === "") return null;
  const number = Number(raw);
  return Number.isFinite(number) ? number : null;
};
const quantile = (source: number[], p: number) => {
  const sorted = [...source].sort((a, b) => a - b);
  if (!sorted.length) return null;
  const index = (sorted.length - 1) * p;
  const lower = Math.floor(index);
  return sorted[lower] + (sorted[Math.ceil(index)] - sorted[lower]) * (index - lower);
};
const mean = (xs: number[]) => xs.length ? xs.reduce((sum, x) => sum + x, 0) / xs.length : null;
const fmt = (n: number | null, digits = 2) => n == null ? "—" : n.toLocaleString(undefined, { maximumFractionDigits: digits, minimumFractionDigits: digits });

async function loadExecutions(signal: AbortSignal) {
  const all: Execution[] = [];
  let total = 0;
  for (let offset = 0; offset < 1_000_000; offset += PAGE_SIZE) {
    const response = await fetch(`/api/v1/executions?offset=${offset}&limit=${PAGE_SIZE}`, { signal, cache: "no-store" });
    if (!response.ok) throw new Error("Execution data is unavailable");
    const page = await response.json() as Page;
    total = page.total;
    all.push(...page.items);
    if (!page.items.length || all.length >= total) break;
  }
  return { items: all, total };
}

const variables = {
  exTwapBps: { label: "Matched trade excluded cost · bps", unit: "bps", get: (r: Execution) => value(r.gross_cost_bps_ex_twap) },
  grossBps: { label: "Inclusive gross cost · bps", unit: "bps", get: (r: Execution) => value(r.gross_cost_bps) },
  grossQuote: { label: "Gross cost · quote units", unit: "quote units", get: (r: Execution) => value(r.gross_cost_quote_ex_twap ?? r.gross_cost_quote) },
  feesQuote: { label: "Recorded fees · quote units", unit: "quote units", get: (r: Execution) => value(r.fees_quote) },
  allInQuote: { label: "All in cost · quote units", unit: "quote units", get: (r: Execution) => value(r.all_in_cost_quote_ex_twap ?? r.all_in_cost_quote) },
  size: { label: "Executed size", unit: "base units", get: (r: Execution) => value(r.executed_size) },
  notional: { label: "Executed notional", unit: "quote units", get: (r: Execution) => { const size = value(r.executed_size); const price = value(r.execution_vwap); return size == null || price == null ? null : size * price; } },
  duration: { label: "Observed duration", unit: "minutes", get: (r: Execution) => { const start = Date.parse(r.start); const end = Date.parse(r.end); return Number.isFinite(start) && Number.isFinite(end) ? Math.max(0, (end - start) / 60_000) : null; } },
  fills: { label: "Child fills", unit: "fills", get: (r: Execution) => Number.isFinite(r.fill_count) ? r.fill_count : null },
  participation: { label: "Participation", unit: "%", get: (r: Execution) => value(r.participation_pct) },
};
type VariableKey = keyof typeof variables;

function useExecutions() {
  return useQuery({ queryKey: ["analytical-workspaces-executions"], queryFn: ({ signal }) => loadExecutions(signal), staleTime: 30_000 });
}
function useCohortFilters(rows: Execution[]) {
  const [market, setMarket] = useState("all");
  const [venue, setVenue] = useState("all");
  const [side, setSide] = useState("all");
  const [quote, setQuote] = useState("all");
  const filtered = useMemo(() => rows.filter((row) => (market === "all" || row.market === market) && (venue === "all" || row.venue === venue) && (side === "all" || row.side === side) && (quote === "all" || row.quote_symbol === quote)), [rows, market, venue, side, quote]);
  const controls = <div className="workspace-filters" aria-label="Cohort filters">
    <label>Market<select value={market} onChange={(e) => setMarket(e.target.value)}><option value="all">All markets</option>{[...new Set(rows.map((r) => r.market))].sort().map((x) => <option key={x}>{x}</option>)}</select></label>
    <label>Venue<select value={venue} onChange={(e) => setVenue(e.target.value)}><option value="all">All venues</option>{[...new Set(rows.map((r) => r.venue))].sort().map((x) => <option key={x}>{x}</option>)}</select></label>
    <label>Side<select value={side} onChange={(e) => setSide(e.target.value)}><option value="all">Buy and sell</option><option value="buy">Buy</option><option value="sell">Sell</option><option value="mixed">Mixed</option></select></label>
    <label>Quote symbol<select value={quote} onChange={(e) => setQuote(e.target.value)}><option value="all">All quote symbols</option>{[...new Set(rows.map((r) => r.quote_symbol))].sort().map((x) => <option key={x}>{x}</option>)}</select></label>
  </div>;
  return { filtered, controls, selectedQuote: quote, selection: { market, venue, side, quote } };
}
function WorkspaceStatus({ loading, error, total, shown }: { loading: boolean; error: boolean; total: number; shown: number }) {
  if (loading) return <div className="panel workspace-status" role="status">Loading execution history…</div>;
  if (error) return <div className="panel workspace-status" role="alert">Execution history could not be loaded. Check the API connection and try again.</div>;
  if (!total) return <div className="panel workspace-status">No executions are available for analysis yet. Import and materialize source data first.</div>;
  return shown < total ? <p className="workspace-sample-note" role="status">Showing {shown.toLocaleString()} of {total.toLocaleString()} executions. The API pagination limit was reached.</p> : null;
}
function Metric({ label, value: metric, unit, detail }: { label: string; value: string; unit?: string; detail?: string }) {
  return <div className="workspace-metric"><span>{label}</span><strong>{metric}{unit && <small> {unit}</small>}</strong>{detail && <em>{detail}</em>}</div>;
}
function FilterPanel({ children }: { children: React.ReactNode }) { return <section className="panel workspace-filter-panel"><div className="workspace-panel-heading"><div><h2><SlidersHorizontal size={15}/> Cohort filters</h2><p>Selections apply to every result on this page.</p></div></div>{children}</section>; }
function Select({ label, value: selected, onChange, options }: { label: string; value: string; onChange: (value: string) => void; options: [string, string][] }) { return <label>{label}<select value={selected} onChange={(event) => onChange(event.target.value)}>{options.map(([value, label]) => <option key={value} value={value}>{label}</option>)}</select></label>; }

export function CostAnalysisWorkspace() {
  const query = useExecutions();
  const rows = query.data?.items ?? [];
  const { filtered, controls, selectedQuote } = useCohortFilters(rows);
  const [metric, setMetric] = useState<"gross-bps" | "gross-quote" | "fees" | "all-in">("gross-bps");
  const [cohort, setCohort] = useState<"side" | "size" | "duration" | "venue">("side");
  const mixedQuoteSymbols = new Set(filtered.map((row) => row.quote_symbol)).size > 1;
  const quoteMeasureNeedsFilter = metric !== "gross-bps" && selectedQuote === "all" && mixedQuoteSymbols;
  const selected = useMemo(() => (quoteMeasureNeedsFilter ? [] : filtered).map((row) => ({ row, measure: value(metric === "gross-bps" ? row.gross_cost_bps_ex_twap : metric === "gross-quote" ? row.gross_cost_quote_ex_twap ?? row.gross_cost_quote : metric === "fees" ? row.fees_quote : row.all_in_cost_quote_ex_twap ?? row.all_in_cost_quote), fee: value(row.fees_quote), allIn: value(row.all_in_cost_quote_ex_twap ?? row.all_in_cost_quote) })).filter((item) => item.measure != null), [filtered, metric, quoteMeasureNeedsFilter]);
  const costs = useMemo(() => selected.map((x) => x.measure as number), [selected]);
  const median = quantile(costs, 0.5);
  const weighted = (() => { if (selectedQuote === "all" && mixedQuoteSymbols) return null; const pairs = selected.map((x) => ({ cost: x.measure as number, notional: variables.notional.get(x.row) })).filter((x): x is { cost: number; notional: number } => x.notional != null && x.notional > 0); const denominator = pairs.reduce((sum, x) => sum + x.notional, 0); return denominator ? pairs.reduce((sum, x) => sum + x.cost * x.notional, 0) / denominator : null; })();
  const metricLabel = metric === "gross-bps" ? "Matched trade excluded gross cost" : metric === "gross-quote" ? "Gross cost" : metric === "fees" ? "Recorded fees" : "All-in cost";
  const metricUnit = metric === "gross-bps" ? "bps" : "quote units";
  const cohortGroups = useMemo(() => {
    const groups = new Map<string, number[]>();
    const cohortMetricRows = cohort === "size"
      ? selected.map((x) => variables.notional.get(x.row))
      : cohort === "duration" ? selected.map((x) => variables.duration.get(x.row)) : [];
    const sortedMetrics = cohortMetricRows.filter((x): x is number => x != null).sort((a, b) => a - b);
    const sizeQuartiles = new Map<string, [number, number]>();
    if (cohort === "size") {
      for (const quoteSymbol of new Set(selected.map((x) => x.row.quote_symbol))) {
        const sizes = selected.filter((x) => x.row.quote_symbol === quoteSymbol).map((x) => variables.notional.get(x.row)).filter((x): x is number => x != null).sort((a, b) => a - b);
        sizeQuartiles.set(quoteSymbol, [quantile(sizes, .25) ?? 0, quantile(sizes, .75) ?? 0]);
      }
    }
    const p25 = quantile(sortedMetrics, 0.25);
    const p75 = quantile(sortedMetrics, 0.75);
    for (const item of selected) {
      const row = item.row;
      let key = cohort === "side" ? row.side : cohort === "venue" ? `${row.venue} · ${row.quote_symbol}` : "";
      if (cohort === "size" || cohort === "duration") {
        const raw = cohort === "size" ? variables.notional.get(row) : variables.duration.get(row);
        if (raw == null) continue;
        const quartiles = cohort === "size" ? sizeQuartiles.get(row.quote_symbol) : [p25 ?? raw, p75 ?? raw];
        const bucket = raw <= (quartiles?.[0] ?? raw) ? "Lower" : raw <= (quartiles?.[1] ?? raw) ? "Middle" : "Upper";
        key = cohort === "size" ? `${bucket} size · ${row.quote_symbol}` : `${bucket} duration`;
      }
      groups.set(key, [...(groups.get(key) ?? []), item.measure as number]);
    }
    return [...groups.entries()].map(([label, values]) => {
      const low = quantile(values, .05) ?? 0; const high = quantile(values, .95) ?? 0;
      const width = high > low ? (high - low) / 12 : 1;
      const density = Array.from({ length: 12 }, () => 0);
      for (const observation of values) density[Math.min(11, Math.max(0, Math.floor((observation - low) / width)))] += 1;
      const peak = Math.max(1, ...density);
      return { label, values, median: quantile(values, 0.5) ?? 0, density: density.map((count) => count / peak) };
    }).sort((a, b) => a.label.localeCompare(b.label));
  }, [selected, cohort]);
  const histogram = useMemo(() => {
    const low = quantile(costs, 0.01) ?? 0; const high = quantile(costs, 0.99) ?? 0;
    const width = high > low ? (high - low) / 16 : 1;
    const bins = Array.from({ length: 16 }, (_, i) => ({ from: low + i * width, to: low + (i + 1) * width, count: 0 }));
    for (const cost of costs) bins[Math.min(15, Math.max(0, Math.floor((cost - low) / width)))].count += 1;
    return bins;
  }, [costs]);
  const stats = [0.05, 0.25, 0.5, 0.75, 0.95, 0.99].map((p) => ({ label: `P${Math.round(p * 100)}`, value: quantile(costs, p) }));
  const feeCoverage = filtered.length ? filtered.filter((row) => value(row.fees_quote) != null).length / filtered.length * 100 : null;
  const waterfallSymbols = [...new Set(filtered.map((row) => row.quote_symbol))].sort();
  const waterfall = waterfallSymbols.flatMap((symbol) => {
    const cohortRows = filtered.filter((row) => row.quote_symbol === symbol);
    const gross = mean(cohortRows.map((row) => value(row.gross_cost_quote_ex_twap ?? row.gross_cost_quote)).filter((x): x is number => x != null));
    const fees = mean(cohortRows.map((row) => value(row.fees_quote)).filter((x): x is number => x != null));
    const allIn = mean(cohortRows.map((row) => value(row.all_in_cost_quote_ex_twap ?? row.all_in_cost_quote)).filter((x): x is number => x != null));
    return [
      { label: `${symbol} · gross`, amount: gross, color: "#d67e84" },
      { label: `${symbol} · fees`, amount: fees, color: "#d5aa63" },
      { label: `${symbol} · all-in`, amount: allIn, color: "#59c6b6" },
    ].filter((item): item is { label: string; amount: number; color: string } => item.amount != null);
  });
  const maxWaterfall = Math.max(1, ...waterfall.map((x) => Math.abs(x.amount)));
  function exportCsv() { download(`cost-analysis-${metric}.csv`, ["execution_id,market,venue,side,quote_symbol,measure_name,selected_measure,fees_quote,all_in_cost", ...selected.map(({ row, measure, fee, allIn }) => [row.execution_id,row.market,row.venue,row.side,row.quote_symbol,metricLabel,measure,fee,allIn].map(csv).join(","))].join("\n"), "text/csv"); }
  return <div className="workspace-page">
    <div className="workspace-intro"><div><span className="workspace-kicker">TRANSACTION COST ANALYSIS</span><h2>Cost Analysis</h2><p>Compare signed benchmark cost, recorded fees, and all-in results across execution cohorts.</p></div><button type="button" className="outline-button" onClick={exportCsv} disabled={!selected.length}><Download size={14}/> Export filtered CSV</button></div>
    <FilterPanel>{controls}</FilterPanel><WorkspaceStatus loading={query.isPending} error={query.isError} total={query.data?.total ?? 0} shown={rows.length}/>
    {query.data && <>
      {quoteMeasureNeedsFilter && <p className="workspace-sample-note" role="status">Select a quote symbol to analyze quote amounts; currencies are kept separate.</p>}
      <div className="workspace-metrics"><Metric label="Metric observations" value={selected.length.toLocaleString()} detail={`${filtered.length.toLocaleString()} executions after cohort filters`}/><Metric label={`Median ${metricLabel}`} value={fmt(median, 3)} unit={metricUnit}/><Metric label="Notional weighted mean" value={fmt(weighted, 3)} unit={metricUnit} detail={selectedQuote === "all" && mixedQuoteSymbols ? "Select a quote symbol to avoid mixing notional currencies" : "Weights use executed quote notional"}/><Metric label="Fee coverage" value={`${fmt(feeCoverage, 1)}%`} detail="Filtered executions with recorded fees"/></div>
      <div className="workspace-toolbar"><span>Cost distribution · {metricLabel}</span><Select label="Cost measure" value={metric} onChange={(v) => setMetric(v as typeof metric)} options={[["gross-bps","Gross benchmark cost · bps"],["gross-quote","Gross benchmark cost · quote units"],["fees","Recorded fees · quote units"],["all-in","All-in cost · quote units"]]}/><Select label="Cohort comparison" value={cohort} onChange={(v) => setCohort(v as typeof cohort)} options={[["side","Buy vs sell"],["size","Size quartiles"],["duration","Duration quartiles"],["venue","Venue and quote"]]}/></div>
      <div className="workspace-grid">
        <section className="panel workspace-chart"><div className="workspace-panel-heading"><div><h2>{metricLabel} histogram</h2><p>16 equal width bins across P1–P99; edge bins include outliers. {costs.length} observations.</p></div></div><div className="histogram" role="img" aria-label={`${metricLabel} histogram with ${costs.length} observations from ${fmt(quantile(costs, .01), 2)} to ${fmt(quantile(costs, .99), 2)} ${metricUnit}`}>{histogram.map((bin, i) => <div className="histogram-bin" key={i} title={`${fmt(bin.from, 2)} to ${fmt(bin.to, 2)}: ${bin.count} executions`}><div style={{ height: `${Math.max(2, bin.count / Math.max(1, ...histogram.map((x) => x.count)) * 100)}%` }}/><span>{i % 4 === 0 ? fmt(bin.from, 1) : ""}</span></div>)}</div><div className="workspace-axis-caption">{metricLabel} ({metricUnit})</div></section>
        <section className="panel workspace-chart"><div className="workspace-panel-heading"><div><h2>Percentiles and spread</h2><p>Empirical quantiles from current filtered sample</p></div></div><div className="percentile-bars">{stats.map((x) => { const span = (quantile(costs, .99) ?? 0) - (quantile(costs, .01) ?? 0) || 1; return <div key={x.label}><span>{x.label}</span><i style={{ left: `${Math.max(0, Math.min(98, (((x.value ?? 0) - (quantile(costs, .01) ?? 0)) / span) * 100))}%` }}/><strong>{fmt(x.value, 3)}</strong></div>; })}</div><div className="percentile-range"><span>P1 {fmt(quantile(costs, .01), 2)}</span><span>P99 {fmt(quantile(costs, .99), 2)}</span></div></section>
        <section className="panel workspace-chart workspace-wide"><div className="workspace-panel-heading"><div><h2>Distribution by cohort</h2><p>Violin density with median, interquartile range, 5th–95th percentile whiskers, and sample counts.</p></div></div><div className="boxplot-list">{cohortGroups.length ? cohortGroups.map((g) => { const p5 = quantile(g.values, .05) ?? 0; const p25 = quantile(g.values, .25) ?? 0; const p75 = quantile(g.values, .75) ?? 0; const p95 = quantile(g.values, .95) ?? 0; const min = quantile(costs,.01) ?? 0; const range = (quantile(costs,.99) ?? 0) - min || 1; return <div className="boxplot-row" key={g.label}><span>{g.label}</span><div className="violin" role="img" aria-label={`${g.label} density across 12 bins; ${g.values.length} observations`}><div>{g.density.map((density, index) => <i key={index} style={{width:`${Math.max(3,density*100)}%`}}/>)}</div></div><div className="boxplot" role="img" aria-label={`${g.label}: 5th to 95th percentile ${fmt(p5)} to ${fmt(p95)}, median ${fmt(g.median)}`}><i className="box-whisker" style={{left:`${(p5-min)/range*100}%`,width:`${Math.max(1,(p95-p5)/range*100)}%`}}/><i className="box-range" style={{left:`${(p25-min)/range*100}%`,width:`${Math.max(1,(p75-p25)/range*100)}%`}}/><i className="box-median" style={{left:`${(g.median-min)/range*100}%`}}/></div><strong>{fmt(g.median, 2)}</strong><small>n={g.values.length}</small></div>; }) : <p className="workspace-empty">No observations match these cohorts.</p>}</div></section>
        <section className="panel workspace-chart"><div className="workspace-panel-heading"><div><h2>Signed cost waterfall</h2><p>Mean gross cost, fees, and all-in cost shown separately by quote symbol.</p></div></div><div className="waterfall-list">{waterfall.map((item) => { const span = Math.min(.95, Math.abs(item.amount) / maxWaterfall) * 45; return <div key={item.label}><span>{item.label}</span><div><i style={{ width: `${span}%`, background: item.color, marginLeft: `${50 + (item.amount < 0 ? -span : 0)}%` }}/></div><strong>{fmt(item.amount, 4)}</strong></div>; })}</div><p className="workspace-footnote">The displayed waterfall compares reported mean components; it does not attribute cost to spread or market impact.</p></section>
        <section className="panel workspace-chart"><div className="workspace-panel-heading"><div><h2>Aggregation notes</h2><p>Read the sample before comparing cohorts.</p></div></div><ul className="workspace-notes"><li>Positive side adjusted cost is adverse; negative cost is favorable relative to the benchmark.</li><li>Median and percentiles weight each execution equally. The weighted mean uses executed quote notional.</li><li>Quote amounts from different symbols are never converted or pooled in venue cohorts.</li><li>Benchmark gaps are excluded from the matched trade excluded distribution.</li></ul></section>
      </div>
    </>}
  </div>;
}

export function ResearchWorkspace() {
  const query = useExecutions();
  const rows = query.data?.items ?? [];
  const { filtered: cohortRows, controls, selectedQuote, selection } = useCohortFilters(rows);
  const [dependent, setDependent] = useState<VariableKey>("exTwapBps");
  const [independent, setIndependent] = useState<VariableKey>("notional");
  const [minimum, setMinimum] = useState(10);
  const [excludeOutliers, setExcludeOutliers] = useState(false);
  const [regression, setRegression] = useState(false);
  const mixedQuoteSymbols = new Set(cohortRows.map((row) => row.quote_symbol)).size > 1;
  const quoteUnitVariables: VariableKey[] = ["grossQuote", "feesQuote", "allInQuote", "notional"];
  const quoteMeasureNeedsFilter = selectedQuote === "all" && mixedQuoteSymbols && (quoteUnitVariables.includes(dependent) || quoteUnitVariables.includes(independent));
  const points = (quoteMeasureNeedsFilter ? [] : cohortRows.map((row) => ({ row, x: variables[independent].get(row), y: variables[dependent].get(row) }))).filter((point): point is { row: Execution; x: number; y: number } => point.x != null && point.y != null);
  const bounds = [quantile(points.map((p) => p.y), .01), quantile(points.map((p) => p.y), .99)];
  const analyzed = excludeOutliers ? points.filter((p) => p.y >= (bounds[0] ?? -Infinity) && p.y <= (bounds[1] ?? Infinity)) : points;
  const enough = analyzed.length >= minimum;
  const pearson = enough ? correlation(analyzed.map((p) => p.x), analyzed.map((p) => p.y)) : null;
  const spearman = enough ? correlation(ranks(analyzed.map((p) => p.x)), ranks(analyzed.map((p) => p.y))) : null;
  const model = regression && enough ? linearRegression(analyzed.map((p) => p.x), analyzed.map((p) => p.y)) : null;
  const [xMin, xMax] = extent(analyzed.map((p) => p.x));
  const [yMin, yMax] = extent(analyzed.map((p) => p.y));
  const xRange = Math.max(1e-9, xMax - xMin);
  const yRange = Math.max(1e-9, yMax - yMin);
  const plotStride = Math.max(1, Math.ceil(analyzed.length / 5_000));
  const plotPoints = analyzed.filter((_, index) => index % plotStride === 0).slice(0, 5_000);
  const distribution = analyzed.map((p) => p.y);
  const stats = [0.05, .25, .5, .75, .95, .99].map((p) => [Math.round(p * 100), quantile(distribution, p)] as const);
  function exportJson() { download("research-experiment.json", JSON.stringify({ created_at: new Date().toISOString(), dependent_variable: dependent, independent_variable: independent, cohort_filters: selection, minimum_sample: minimum, outlier_exclusion: excludeOutliers ? { method: "dependent variable outside P1–P99", lower: bounds[0], upper: bounds[1] } : null, sample_size: analyzed.length, pearson_correlation: pearson, spearman_correlation: spearman, regression: model, descriptive_statistics: Object.fromEntries(stats.map(([p, v]) => [`p${p}`,v])), rows: analyzed.map((p) => ({ execution_id: p.row.execution_id, market: p.row.market, venue: p.row.venue, side: p.row.side, x: p.x, y: p.y })) }, null, 2), "application/json"); }
  function exportCsv() { download("research-experiment.csv", ["execution_id,market,venue,side,independent_variable,dependent_variable,x,y", ...analyzed.map((p) => [p.row.execution_id,p.row.market,p.row.venue,p.row.side,variables[independent].label,variables[dependent].label,p.x,p.y].map(csv).join(","))].join("\n"), "text/csv"); }
  return <div className="workspace-page">
    <div className="workspace-intro"><div><span className="workspace-kicker">EXECUTION QUALITY RESEARCH</span><h2>Research Lab</h2><p>Configure a reproducible descriptive study of observed execution outcomes.</p></div><div className="workspace-actions"><button type="button" className="outline-button" onClick={exportCsv} disabled={!analyzed.length}><Download size={14}/> CSV</button><button type="button" className="outline-button" onClick={exportJson} disabled={!analyzed.length}><Download size={14}/> JSON</button></div></div>
    <FilterPanel>{controls}</FilterPanel><WorkspaceStatus loading={query.isPending} error={query.isError} total={query.data?.total ?? 0} shown={rows.length}/>
    {query.data && <>
      {quoteMeasureNeedsFilter && <p className="workspace-sample-note" role="status">Select a quote symbol when analyzing notional or quote-denominated variables; currencies are kept separate.</p>}
      <section className="panel research-config"><div className="workspace-panel-heading"><div><h2><FlaskConical size={16}/> Experiment configuration</h2><p>Every export includes variable choices, filters, exclusions, and sample size.</p></div></div><div className="research-controls"><Select label="Dependent variable" value={dependent} onChange={(v) => setDependent(v as VariableKey)} options={Object.entries(variables).map(([key, item]) => [key, item.label] as [string, string])}/><Select label="Independent variable" value={independent} onChange={(v) => setIndependent(v as VariableKey)} options={Object.entries(variables).map(([key, item]) => [key, item.label] as [string, string])}/><label>Minimum sample<select value={minimum} onChange={(e) => setMinimum(Number(e.target.value))}>{[3,5,10,20,30,50,100].map((x) => <option key={x}>{x}</option>)}</select></label><label className="workspace-check"><input type="checkbox" checked={excludeOutliers} onChange={(e) => setExcludeOutliers(e.target.checked)}/> Exclude dependent-variable outliers outside P1–P99</label><label className="workspace-check"><input type="checkbox" checked={regression} onChange={(e) => setRegression(e.target.checked)}/> Fit ordinary least squares line</label></div></section>
      <div className="workspace-metrics"><Metric label="Eligible paired observations" value={points.length.toLocaleString()} detail={`${analyzed.length.toLocaleString()} in analysis after exclusions`}/><Metric label="Pearson correlation" value={enough ? fmt(pearson, 4) : "—"} detail={enough ? "Linear association" : `Requires ${minimum} complete observations`}/><Metric label="Spearman correlation" value={enough ? fmt(spearman, 4) : "—"} detail="Rank association"/><Metric label="OLS slope" value={model ? fmt(model.slope, 5) : "—"} detail={model ? `R² ${fmt(model.rSquared, 3)}` : regression ? "Not enough varying observations" : "Regression is off"}/></div>
      <div className="workspace-grid">
        <section className="panel workspace-chart workspace-wide"><div className="workspace-panel-heading"><div><h2>{variables[dependent].label} vs {variables[independent].label}</h2><p>{analyzed.length} paired rows; plotting {plotPoints.length} evenly spaced observations. Each point is one reconstructed execution. This is descriptive association, not causality.</p></div></div><div className="scatter-plot" role="img" aria-label={`Scatter plot of ${variables[independent].label} and ${variables[dependent].label}, ${plotPoints.length} plotted points from ${analyzed.length} paired observations`}><span className="scatter-y-label">{variables[dependent].unit}</span><svg viewBox="0 0 800 280" preserveAspectRatio="none" aria-hidden="true"><line x1="42" y1="12" x2="42" y2="242"/><line x1="42" y1="242" x2="790" y2="242"/>{plotPoints.map((p) => <circle key={p.row.execution_id} cx={42+(p.x-xMin)/xRange*738} cy={242-(p.y-yMin)/yRange*220} r="3.2"/>)}{model && <line className="regression-line" x1="42" y1={242-(model.intercept+model.slope*xMin-yMin)/yRange*220} x2="780" y2={242-(model.intercept+model.slope*xMax-yMin)/yRange*220}/>}</svg><span className="scatter-x-label">{variables[independent].unit}</span></div></section>
        <section className="panel workspace-chart"><div className="workspace-panel-heading"><div><h2>Descriptive distribution</h2><p>{variables[dependent].unit} · equal execution weight</p></div></div><div className="research-percentiles">{stats.map(([p, n]) => <div key={p}><span>P{p}</span><strong>{fmt(n, 4)}</strong></div>)}</div></section>
        <section className="panel workspace-chart"><div className="workspace-panel-heading"><div><h2>Experiment readout</h2><p>Statistical summary of the selected cohort</p></div></div><dl className="research-readout"><div><dt>Paired observations</dt><dd>{analyzed.length.toLocaleString()}</dd></div><div><dt>Pearson r</dt><dd>{enough ? fmt(pearson, 4) : "Insufficient sample"}</dd></div><div><dt>Spearman ρ</dt><dd>{enough ? fmt(spearman, 4) : "Insufficient sample"}</dd></div>{regression && <><div><dt>OLS intercept</dt><dd>{fmt(model?.intercept ?? null, 5)}</dd></div><div><dt>OLS slope</dt><dd>{fmt(model?.slope ?? null, 5)} {variables[dependent].unit} / {variables[independent].unit}</dd></div><div><dt>R²</dt><dd>{fmt(model?.rSquared ?? null, 4)}</dd></div></>}</dl><p className="workspace-footnote">Correlation and regression describe this observed sample. They do not establish causal effects or imply trading recommendations.</p></section>
      </div>
    </>}
  </div>;
}

function correlation(a: number[], b: number[]) { if (a.length < 3 || a.length !== b.length) return null; const ma = mean(a) as number; const mb = mean(b) as number; const numerator = a.reduce((s, x, i) => s + (x - ma) * (b[i] - mb), 0); const da = Math.sqrt(a.reduce((s, x) => s + (x-ma)**2, 0)); const db = Math.sqrt(b.reduce((s, x) => s + (x-mb)**2, 0)); return da && db ? numerator / (da * db) : null; }
function extent(values: number[]): [number, number] { return values.reduce<[number, number]>((range, value) => [Math.min(range[0], value), Math.max(range[1], value)], [Infinity, -Infinity]).map((value) => Number.isFinite(value) ? value : 0) as [number, number]; }
function ranks(xs: number[]) { const sorted = [...xs].sort((a,b)=>a-b); return xs.map((x) => (sorted.findIndex((y)=>y===x) + sorted.lastIndexOf(x) + 2) / 2); }
function linearRegression(x: number[], y: number[]) { const mx = mean(x); const my = mean(y); if (mx == null || my == null) return null; const denominator = x.reduce((s,v)=>s+(v-mx)**2,0); if (!denominator) return null; const slope = x.reduce((s,v,i)=>s+(v-mx)*(y[i]-my),0)/denominator; const intercept = my-slope*mx; const residual = y.reduce((s,v,i)=>s+(v-(intercept+slope*x[i]))**2,0); const total = y.reduce((s,v)=>s+(v-my)**2,0); return {slope,intercept,rSquared:total ? 1-residual/total : null}; }
function csv(value: string | number | null) { const text = value == null ? "" : String(value); return `"${text.replaceAll('"','""')}"`; }
function download(filename: string, content: string, type: string) { const url = URL.createObjectURL(new Blob([content], {type})); const anchor = document.createElement("a"); anchor.href = url; anchor.download = filename; anchor.click(); URL.revokeObjectURL(url); }
