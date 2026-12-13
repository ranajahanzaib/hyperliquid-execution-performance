"use client";

import * as echarts from "echarts";
import type { EChartsOption } from "echarts";
import { AriaComponent } from "echarts/components";
import ReactECharts from "echarts-for-react";
import { Download, Maximize2 } from "lucide-react";
import { useRef } from "react";
import type { ExecutionSummary, MarketPerformance } from "@execution-intelligence/api-client";

echarts.use([AriaComponent]);

const colors = ["#57d3c1", "#8f9caf", "#8bb5e8", "#e5ae61", "#d88989", "#9bc79a", "#bf9be3", "#d2c879"];
const baseText = { color: "#8c9bab", fontSize: 9 };
const axisLine = { lineStyle: { color: "#293541" } };
const splitLine = { lineStyle: { color: "#202b36", type: "dashed" as const } };
const tooltip = { backgroundColor: "#101720", borderColor: "#293542", textStyle: { color: "#dce5ec", fontSize: 10 } };
const num = (value: string | null | undefined) => value == null || !Number.isFinite(Number(value)) ? null : Number(value);
const notional = (row: ExecutionSummary) => Number(row.executed_size) * Number(row.execution_vwap);
const cohortKey = (row: { market: string; venue: string; quote_symbol: string }) => `${row.market} · ${row.venue} · ${row.quote_symbol}`;

function quantile(values: number[], p: number) {
  const sorted = [...values].sort((a, b) => a - b);
  if (!sorted.length) return 0;
  const position = (sorted.length - 1) * p;
  const lower = Math.floor(position);
  const upper = Math.ceil(position);
  return sorted[lower] + (sorted[upper] - sorted[lower]) * (position - lower);
}

function pearson(a: number[], b: number[]) {
  if (a.length < 3 || a.length !== b.length) return null;
  const meanA = a.reduce((sum, value) => sum + value, 0) / a.length;
  const meanB = b.reduce((sum, value) => sum + value, 0) / b.length;
  const numerator = a.reduce((sum, value, i) => sum + (value - meanA) * (b[i] - meanB), 0);
  const denomA = Math.sqrt(a.reduce((sum, value) => sum + (value - meanA) ** 2, 0));
  const denomB = Math.sqrt(b.reduce((sum, value) => sum + (value - meanB) ** 2, 0));
  return denomA && denomB ? numerator / (denomA * denomB) : null;
}

function AnalyticsChart({ title, subtitle, summary, option, empty = false }: { title: string; subtitle: string; summary: string; option: EChartsOption; empty?: boolean }) {
  const panelRef = useRef<HTMLElement | null>(null);
  const chartRef = useRef<ReactECharts | null>(null);
  function exportPng() {
    const url = chartRef.current?.getEchartsInstance().getDataURL({ type: "png", pixelRatio: 2, backgroundColor: "#0d1219" });
    if (!url) return;
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `${title.toLowerCase().replace(/[^a-z0-9]+/g, "-")}.png`;
    anchor.click();
  }
  function expand() {
    void panelRef.current?.requestFullscreen?.();
  }
  return (
    <section className="panel analytics-chart-card" ref={panelRef}>
      <div className="analytics-chart-heading">
        <div><div className="panel-title">{title}</div><div className="panel-subtitle">{subtitle}</div></div>
        <div className="analytics-chart-actions">
          <button type="button" className="icon-button" onClick={expand} aria-label={`Expand ${title} fullscreen`} title="Fullscreen"><Maximize2 size={14} /></button>
          <button type="button" className="icon-button" onClick={exportPng} aria-label={`Export ${title} as PNG`} title="Export chart"><Download size={14} /></button>
        </div>
      </div>
      <div className="analytics-chart-stage" role="img" aria-label={`${title}. ${summary}`}>
        <ReactECharts ref={chartRef} option={option} opts={{ renderer: "canvas" }} style={{ width: "100%", height: "100%" }} notMerge lazyUpdate />
        {empty && <div className="analytics-no-data">No matching benchmarked observations for these filters.</div>}
      </div>
      <details className="analytics-chart-summary"><summary>Text summary</summary><p>{summary}</p></details>
    </section>
  );
}

function dailyOverlayOption(rows: ExecutionSummary[]): EChartsOption {
  const daily = new Map<string, { notionals: Map<string, number>; costs: number[]; count: number }>();
  const quoteSymbols = new Set<string>();
  for (const row of rows) {
    const day = row.end.slice(0, 10);
    if (!day) continue;
    const entry = daily.get(day) ?? { notionals: new Map<string, number>(), costs: [], count: 0 };
    const n = notional(row);
    if (Number.isFinite(n)) {
      quoteSymbols.add(row.quote_symbol);
      entry.notionals.set(row.quote_symbol, (entry.notionals.get(row.quote_symbol) ?? 0) + n);
    }
    const cost = num(row.gross_cost_bps_ex_twap);
    if (cost != null) entry.costs.push(cost);
    entry.count += 1;
    daily.set(day, entry);
  }
  const days = [...daily.keys()].sort();
  return {
    animation: false,
    aria: { enabled: true, description: "Daily executed notional as bars overlaid with daily median matched-trade-excluded execution cost in basis points." },
    grid: { top: 22, right: 48, bottom: 34, left: 54 },
    tooltip: { ...tooltip, trigger: "axis" },
    legend: { top: 0, textStyle: baseText },
    xAxis: { type: "category", data: days, axisLabel: { ...baseText, hideOverlap: true }, axisLine, axisTick: { show: false } },
    yAxis: [
      { type: "value", name: "Notional", nameTextStyle: baseText, splitLine, axisLabel: { ...baseText, formatter: (value: number) => value.toLocaleString() } },
      { type: "value", name: "Cost · bps", nameTextStyle: baseText, splitLine: { show: false }, axisLabel: baseText },
    ],
    series: [
      ...[...quoteSymbols].sort().map((symbol, index) => ({ name: `Notional · ${symbol}`, type: "bar" as const, data: days.map((day) => daily.get(day)?.notionals.get(symbol) ?? 0), itemStyle: { color: colors[(index + 1) % colors.length], opacity: 0.72 }, barMaxWidth: 17 })),
      { name: "Median cost · bps", type: "line", yAxisIndex: 1, data: days.map((day) => { const values = daily.get(day)?.costs ?? []; return values.length ? quantile(values, 0.5) : null; }), itemStyle: { color: colors[0] }, lineStyle: { color: colors[0], width: 2 }, showSymbol: days.length < 20 },
    ],
  };
}

function rankingOption(rows: MarketPerformance[]): EChartsOption {
  const ranked = rows.filter((row) => num(row.median_cost_bps) != null).sort((a, b) => Number(b.median_cost_bps) - Number(a.median_cost_bps)).slice(0, 12).reverse();
  return {
    animation: false,
    aria: { enabled: true, description: "Market cohorts ranked by median matched-trade-excluded side-adjusted cost. Positive values are adverse and negative values indicate improvement." },
    grid: { top: 12, right: 25, bottom: 30, left: 140 },
    tooltip: { ...tooltip, trigger: "axis", axisPointer: { type: "shadow" } },
    xAxis: { type: "value", name: "bps", axisLabel: baseText, axisLine, splitLine },
    yAxis: { type: "category", data: ranked.map(cohortKey), axisLabel: { ...baseText, width: 122, overflow: "truncate" }, axisLine: { show: false }, axisTick: { show: false } },
    series: [{ name: "Median cost · bps", type: "bar", data: ranked.map((row) => ({ value: Number(row.median_cost_bps), itemStyle: { color: Number(row.median_cost_bps) > 0 ? "#c97c7c" : "#56bfae" } })), barMaxWidth: 17, markLine: { silent: true, symbol: "none", lineStyle: { color: "#8191a3", type: "dashed" }, data: [{ xAxis: 0 }] } }],
  };
}

function histogramOption(rows: ExecutionSummary[]): { option: EChartsOption; summary: string } {
  const values = rows.map((row) => num(row.gross_cost_bps_ex_twap)).filter((value): value is number => value != null);
  if (!values.length) return { option: { title: { text: "No complete benchmark sample", left: "center", top: "middle", textStyle: baseText } }, summary: "No executions have a complete matched-trade-excluded benchmark in the current result set." };
  const low = quantile(values, 0.01);
  const high = quantile(values, 0.99);
  const width = high > low ? (high - low) / 20 : 1;
  const bins = Array.from({ length: 20 }, (_, i) => ({ label: `${(low + i * width).toFixed(1)}–${(low + (i + 1) * width).toFixed(1)}`, count: 0 }));
  let clipped = 0;
  for (const value of values) {
    if (value < low || value > high) clipped += 1;
    const index = Math.max(0, Math.min(19, Math.floor((value - low) / width)));
    bins[index].count += 1;
  }
  return {
    option: { animation: false, aria: { enabled: true, description: `Histogram of ${values.length} complete execution costs in basis points, with bin edges at the first and ninety-ninth percentiles.` }, grid: { top: 12, right: 16, bottom: 45, left: 48 }, tooltip: { ...tooltip, trigger: "axis" }, xAxis: { type: "category", data: bins.map((bin) => bin.label), axisLabel: { ...baseText, rotate: 40, interval: 2 }, axisLine }, yAxis: { type: "value", name: "Orders", nameTextStyle: baseText, axisLabel: baseText, splitLine }, series: [{ type: "bar", name: "Executions", data: bins.map((bin) => bin.count), itemStyle: { color: colors[0], opacity: 0.8 }, barMaxWidth: 20 }] },
    summary: `${values.length} of ${rows.length} rows have a complete benchmark. The histogram spans P1–P99 (${low.toFixed(2)} to ${high.toFixed(2)} bps); ${clipped} observations outside that range are counted in the edge bins.`,
  };
}

function scatterOption(rows: ExecutionSummary[]): { option: EChartsOption; summary: string } {
  const points = rows.map((row) => [notional(row), num(row.gross_cost_bps_ex_twap), row.market, row.venue, row.quote_symbol] as [number, number | null, string, string, string]).filter((point) => Number.isFinite(point[0]) && point[0] > 0 && point[1] != null);
  const symbols = [...new Set(points.map((point) => point[4]))].sort();
  return { option: { animation: false, aria: { enabled: true, description: "Scatter plot of executed notional by quote currency against matched-trade-excluded execution cost in basis points. Currency amounts are not converted." }, grid: { top: 18, right: 18, bottom: 44, left: 56 }, legend: { top: 0, textStyle: baseText }, tooltip: { ...tooltip, formatter: (params: unknown) => { const item = params as { data: [number, number, string, string, string] }; return `${item.data[2]} · ${item.data[3]} · ${item.data[4]}<br/>Notional: ${item.data[0].toLocaleString()} ${item.data[4]}<br/>Cost: ${item.data[1].toFixed(3)} bps`; } }, xAxis: { type: "value", name: "Executed notional · quote units", nameLocation: "middle", nameGap: 30, axisLabel: baseText, axisLine, splitLine }, yAxis: { type: "value", name: "Cost · bps", axisLabel: baseText, axisLine, splitLine }, series: symbols.map((symbol, index) => ({ type: "scatter" as const, name: symbol, data: points.filter((point) => point[4] === symbol), symbolSize: 7, itemStyle: { color: colors[index % colors.length], opacity: 0.58 }, emphasis: { focus: "series" as const, itemStyle: { opacity: 0.95, borderColor: "#fff", borderWidth: 1 } } })) }, summary: `${points.length} complete executions show notional and cost in basis points. Notional series remain separated by quote symbol without currency conversion.` };
}

function heatmapOption(rows: ExecutionSummary[]): { option: EChartsOption; summary: string } {
  const dayNames = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
  const cells = new Map<string, number[]>();
  for (const row of rows) {
    const cost = num(row.gross_cost_bps_ex_twap);
    const date = new Date(row.start);
    if (cost == null || !Number.isFinite(date.getTime())) continue;
    const day = (date.getUTCDay() + 6) % 7;
    const hour = date.getUTCHours();
    const key = `${day}:${hour}`;
    cells.set(key, [...(cells.get(key) ?? []), cost]);
  }
  const values = [...cells.entries()].map(([key, costs]) => { const [day, hour] = key.split(":").map(Number); return [hour, day, quantile(costs, 0.5), costs.length]; });
  return { option: { animation: false, aria: { enabled: true, description: "Heatmap of median complete execution cost by UTC weekday and first-fill hour. Cell intensity indicates the signed cost magnitude." }, grid: { top: 18, right: 54, bottom: 28, left: 48 }, tooltip: { ...tooltip, formatter: (params: unknown) => { const p = params as { data: number[] }; return `${dayNames[p.data[1]]} ${String(p.data[0]).padStart(2, "0")}:00 UTC<br/>Median: ${p.data[2].toFixed(3)} bps<br/>Orders: ${p.data[3]}`; } }, xAxis: { type: "category", data: Array.from({ length: 24 }, (_, i) => String(i).padStart(2, "0")), name: "UTC hour", axisLabel: baseText, axisLine }, yAxis: { type: "category", data: dayNames, axisLabel: baseText, axisLine }, visualMap: { min: Math.min(-25, ...values.map((v) => v[2])), max: Math.max(25, ...values.map((v) => v[2])), calculable: true, orient: "vertical", right: 0, top: "center", textStyle: baseText, inRange: { color: ["#418b82", "#182a31", "#ba6e72"] } }, series: [{ type: "heatmap", data: values, emphasis: { itemStyle: { borderColor: "#fff", borderWidth: 1 } } }] }, summary: `${values.reduce((sum, value) => sum + value[3], 0)} complete executions populate ${values.length} UTC weekday/hour cells. Each cell shows the median signed cost and its sample count.` };
}

export function OverviewChartSuite({ executions, markets }: { executions: ExecutionSummary[]; markets: MarketPerformance[] }) {
  const histogram = histogramOption(executions);
  const scatter = scatterOption(executions);
  const heatmap = heatmapOption(executions);
  return <section className="analytics-chart-grid" aria-label="Overview analytics charts">
    <AnalyticsChart title="Execution notional and cost" subtitle="Daily quote notional with the matched-trade-excluded median cost overlay" summary={`Daily bars and line use ${executions.length} latest matching executions. Notional is price × executed size; quote symbols remain separate. The line uses complete-benchmark median cost.`} option={dailyOverlayOption(executions)} empty={executions.length === 0} />
    <AnalyticsChart title="Market performance rankings" subtitle="Median side-adjusted cost · complete market coverage only" summary={`${markets.filter((row) => row.median_cost_bps != null).length} market, venue, and quote cohorts have valid benchmark medians. Positive cost is adverse; negative cost is improvement.`} option={rankingOption(markets)} empty={!markets.some((row) => row.median_cost_bps != null)} />
    <AnalyticsChart title="Execution cost distribution" subtitle="Matched-trade-excluded cost · bps · edge bins include outliers" summary={histogram.summary} option={histogram.option} empty={!executions.some((row) => row.gross_cost_bps_ex_twap != null)} />
    <AnalyticsChart title="Size versus execution cost" subtitle="Each point is one complete-benchmark execution; quote series are not converted" summary={scatter.summary} option={scatter.option} empty={!executions.some((row) => row.gross_cost_bps_ex_twap != null && Number(row.executed_size) * Number(row.execution_vwap) > 0)} />
    <AnalyticsChart title="Cost by UTC hour and weekday" subtitle="Median matched-trade-excluded cost at first fill" summary={heatmap.summary} option={heatmap.option} empty={!executions.some((row) => row.gross_cost_bps_ex_twap != null)} />
  </section>;
}

function treemapOption(rows: MarketPerformance[]): EChartsOption {
  const quoteGroups = new Map<string, Map<string, MarketPerformance[]>>();
  for (const row of rows) {
    const quote = quoteGroups.get(row.quote_symbol) ?? new Map<string, MarketPerformance[]>();
    const venue = quote.get(row.venue) ?? [];
    venue.push(row);
    quote.set(row.venue, venue);
    quoteGroups.set(row.quote_symbol, quote);
  }
  const data = [...quoteGroups.entries()].map(([quote, venues]) => ({ name: quote, children: [...venues.entries()].map(([venue, markets]) => ({ name: venue, children: markets.map((row) => ({ name: row.market, value: Number(row.executed_notional), executionCount: row.execution_count, cost: row.median_cost_bps })) })) }));
  return { animation: false, aria: { enabled: true, description: "Treemap of executed quote notional grouped by quote currency, then venue, then market." }, tooltip: { ...tooltip, formatter: (params: unknown) => { const p = params as { name: string; value: number; data: { executionCount?: number; cost?: string | null } }; return `${p.name}<br/>Notional: ${p.value.toLocaleString()}<br/>Executions: ${p.data.executionCount?.toLocaleString() ?? "—"}<br/>Median cost: ${p.data.cost == null ? "—" : `${Number(p.data.cost).toFixed(3)} bps`}`; } }, series: [{ type: "treemap", data, roam: true, nodeClick: "zoomToNode", breadcrumb: { show: true, itemStyle: { color: "#17232d" } }, label: { show: true, color: "#e2e8ee", fontSize: 10, formatter: "{b}" }, upperLabel: { show: true, height: 22, color: "#b7c4ce" }, itemStyle: { borderColor: "#0b1016", borderWidth: 2, gapWidth: 2 }, levels: [{ itemStyle: { borderWidth: 0, gapWidth: 3 }, upperLabel: { show: false } }, { itemStyle: { borderColor: "#1b2833", borderWidth: 2, gapWidth: 2 } }, { colorSaturation: [0.25, 0.62], itemStyle: { borderColor: "#0b1016", borderWidth: 2, gapWidth: 2 } }] }] };
}

function sizePerformanceOption(rows: MarketPerformance[]): EChartsOption {
  const points = rows.filter((row) => row.notional_weighted_cost_bps != null).map((row) => [Number(row.executed_notional), Number(row.notional_weighted_cost_bps), row.market, row.venue, row.quote_symbol, row.execution_count] as [number, number, string, string, string, number]);
  const quotes = [...new Set(points.map((point) => point[4]))].sort();
  return { animation: false, aria: { enabled: true, description: "Market cohorts plotted by executed quote notional and notional-weighted matched-trade-excluded cost. Quote amounts are shown in their original units without currency conversion." }, grid: { top: 22, right: 18, bottom: 44, left: 58 }, legend: { top: 0, textStyle: baseText }, tooltip: { ...tooltip, formatter: (params: unknown) => { const p = params as { data: [number, number, string, string, string, number] }; return `${p.data[2]} · ${p.data[3]} · ${p.data[4]}<br/>Notional: ${p.data[0].toLocaleString()} ${p.data[4]}<br/>Weighted cost: ${p.data[1].toFixed(3)} bps<br/>Executions: ${p.data[5]}`; } }, xAxis: { type: "log", name: "Executed notional · log scale", axisLabel: baseText, axisLine, splitLine }, yAxis: { type: "value", name: "Weighted cost · bps", axisLabel: baseText, axisLine, splitLine }, series: quotes.map((quote, index) => ({ type: "scatter" as const, name: quote, data: points.filter((point) => point[4] === quote), symbolSize: (value: number[]) => Math.max(8, Math.min(34, 8 + Math.sqrt(Number(value[5])))), itemStyle: { color: colors[index % colors.length], opacity: 0.72 }, emphasis: { focus: "series" as const, itemStyle: { borderColor: "#fff", borderWidth: 1 } } })) };
}

function distributionOption(executions: ExecutionSummary[], markets: MarketPerformance[]): { option: EChartsOption; summary: string } {
  const names = markets.filter((row) => row.benchmarked_execution_count > 0).sort((a, b) => b.benchmarked_execution_count - a.benchmarked_execution_count).slice(0, 8).map(cohortKey);
  const distributions = names.map((name) => executions.filter((row) => cohortKey(row) === name).map((row) => num(row.gross_cost_bps_ex_twap)).filter((value): value is number => value != null));
  const data = distributions.map((values) => values.length ? [quantile(values, 0), quantile(values, 0.25), quantile(values, 0.5), quantile(values, 0.75), quantile(values, 1)] : null);
  const usable = data.map((entry, index) => entry ? { name: names[index], values: distributions[index] } : null).filter((entry): entry is { name: string; values: number[] } => Boolean(entry));
  return { option: { animation: false, aria: { enabled: true, description: "Box plot compares the minimum, first quartile, median, third quartile, and maximum complete execution costs for the largest market cohorts present in the execution sample." }, grid: { top: 18, right: 16, bottom: 58, left: 54 }, tooltip: { ...tooltip, trigger: "item" }, xAxis: { type: "category", data: usable.map((group) => group.name), axisLabel: { ...baseText, rotate: 24, width: 110, overflow: "truncate" }, axisLine }, yAxis: { type: "value", name: "Cost · bps", axisLabel: baseText, axisLine, splitLine }, series: [{ type: "boxplot", data: usable.map((group) => [quantile(group.values, 0), quantile(group.values, 0.25), quantile(group.values, 0.5), quantile(group.values, 0.75), quantile(group.values, 1)]), itemStyle: { color: "#183634", borderColor: colors[0] }, emphasis: { itemStyle: { borderColor: "#fff" } } }] }, summary: `${usable.map((group) => `${group.name}: n=${group.values.length}`).join("; ") || "No matched benchmark distributions are available in the loaded execution sample."} Quartiles use only rows returned by the current filter and sample window.` };
}

function correlationOption(rows: ExecutionSummary[]): { option: EChartsOption; summary: string } {
  const labels = ["Cost · bps", "Fill count", "Duration · min", "Participation · %"];
  const groups = new Map<string, ExecutionSummary[]>();
  for (const row of rows) { const key = cohortKey(row); groups.set(key, [...(groups.get(key) ?? []), row]); }
  const getMetric = (row: ExecutionSummary, index: number): number | null => {
    if (index === 0) return num(row.gross_cost_bps_ex_twap);
    if (index === 1) return row.fill_count;
    if (index === 2) return (Date.parse(row.end) - Date.parse(row.start)) / 60_000;
    return num(row.participation_pct);
  };
  const coefficients = labels.map((_, i) => labels.map((_, j) => {
    let weighted = 0;
    let pairs = 0;
    for (const group of groups.values()) {
      const values = group.map((row) => [getMetric(row, i), getMetric(row, j)]).filter((pair): pair is [number, number] => pair[0] != null && pair[1] != null && Number.isFinite(pair[0]) && Number.isFinite(pair[1]));
      const corr = pearson(values.map((pair) => pair[0]), values.map((pair) => pair[1]));
      if (corr != null) { weighted += corr * values.length; pairs += values.length; }
    }
    return pairs ? weighted / pairs : null;
  }));
  const points = coefficients.flatMap((line, y) => line.flatMap((value, x) => value == null ? [] : [[x, y, value]]));
  const cohortCount = [...groups.values()].filter((group) => group.length >= 3).length;
  return { option: { animation: false, aria: { enabled: true, description: "Pairwise Pearson correlations averaged across market, venue, and quote cohorts with at least three complete pair observations." }, grid: { top: 20, right: 12, bottom: 40, left: 102 }, tooltip: { ...tooltip, formatter: (params: unknown) => { const p = params as { data: number[] }; return `${labels[p.data[1]]} / ${labels[p.data[0]]}: ${p.data[2].toFixed(3)}`; } }, xAxis: { type: "category", data: labels, axisLabel: { ...baseText, interval: 0, rotate: 16 }, axisLine }, yAxis: { type: "category", data: labels, inverse: true, axisLabel: baseText, axisLine }, visualMap: { min: -1, max: 1, calculable: false, orient: "horizontal", left: "center", bottom: 0, textStyle: baseText, inRange: { color: ["#418b82", "#142129", "#ba6e72"] } }, series: [{ type: "heatmap", data: points, label: { show: true, color: "#e3e8ed", fontSize: 9, formatter: (params: unknown) => { const p = params as { data: number[] }; return p.data[2].toFixed(2); } }, emphasis: { itemStyle: { borderColor: "#fff", borderWidth: 1 } } }] }, summary: `Pairwise Pearson coefficients average within-cohort correlations across ${cohortCount} market/venue/quote groups, with at least three complete pair observations per group. ${labels.join(", ")}. Correlation does not imply causation.` };
}

export function MarketChartSuite({ executions, markets }: { executions: ExecutionSummary[]; markets: MarketPerformance[] }) {
  const distribution = distributionOption(executions, markets);
  const correlation = correlationOption(executions);
  return <section className="analytics-chart-grid market-chart-grid" aria-label="Market intelligence charts">
    <AnalyticsChart title="Executed notional by market" subtitle="Treemap grouped by quote currency and venue" summary={`${markets.length} distinct market cohorts are sized by their executed notional. Parent areas keep quote currencies separate; zoom into a parent by selecting it.`} option={treemapOption(markets)} empty={markets.length === 0} />
    <AnalyticsChart title="Market size versus performance" subtitle="Quote symbols are separated; notional is not currency-converted" summary={`${markets.filter((row) => row.notional_weighted_cost_bps != null).length} cohorts with complete benchmarks are plotted. X uses a log notional scale in each quote symbol's original unit; Y is notional-weighted cost in basis points.`} option={sizePerformanceOption(markets)} empty={!markets.some((row) => row.notional_weighted_cost_bps != null)} />
    <AnalyticsChart title="Execution cost distributions" subtitle="Box plot · P0, P25, median, P75, and P100 by cohort" summary={distribution.summary} option={distribution.option} empty={!distribution.summary.includes(": n=")} />
    <AnalyticsChart title="Within-cohort correlation matrix" subtitle="Pearson coefficients · correlations are not causal estimates" summary={correlation.summary} option={correlation.option} empty={correlation.summary.startsWith("Pairwise Pearson coefficients average within-cohort correlations across 0 ")} />
  </section>;
}
