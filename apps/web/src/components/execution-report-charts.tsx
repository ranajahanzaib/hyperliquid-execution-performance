"use client";

import * as echarts from "echarts";
import type { EChartsOption } from "echarts";
import {
  AriaComponent,
  BrushComponent,
  DataZoomComponent,
  GridComponent,
  LegendComponent,
  MarkLineComponent,
  TooltipComponent,
  ToolboxComponent,
} from "echarts/components";
import { BarChart, LineChart, ScatterChart } from "echarts/charts";
import ReactECharts from "echarts-for-react";
import { useMemo, useRef, useSyncExternalStore } from "react";
import { formatDecimal } from "@/lib/format";
import type { ExecutionDetail, ExecutionSummary, MarketSeriesPoint } from "@execution-intelligence/api-client";

echarts.use([AriaComponent, BrushComponent, DataZoomComponent, GridComponent, LegendComponent, MarkLineComponent, TooltipComponent, ToolboxComponent, BarChart, LineChart, ScatterChart]);

const textStyle = { color: "#8796a5", fontSize: 9 };
const colors = { market: "#8bb5e8", execution: "#58d1c0", vwap: "#e6ad60", volume: "#718397", adverse: "#d77c83" };
const num = (value: string | null | undefined) => value == null || !Number.isFinite(Number(value)) ? null : Number(value);
const time = (value: string) => Date.parse(value);
const fmt = formatDecimal;
const price = (value: string | null) => value == null ? "Unavailable" : fmt(value, 10);
const emptyMarketSeries: MarketSeriesPoint[] = [];
const emptyFills: ExecutionDetail["fills"] = [];

type ChartEvent = { seriesName?: string; data?: { value?: unknown[] } | unknown[] };

const compactQuery = "(max-width: 900px)";
const subscribeCompact = (notify: () => void) => {
  const query = window.matchMedia(compactQuery);
  query.addEventListener("change", notify);
  return () => query.removeEventListener("change", notify);
};
const compactSnapshot = () => window.matchMedia(compactQuery).matches;
const serverCompactSnapshot = () => false;

export function ExecutionReportCharts({ execution, detail, selectedFill, onSelectFill }: {
  execution: ExecutionSummary;
  detail: ExecutionDetail | null;
  selectedFill: string | null;
  onSelectFill: (id: string) => void;
}) {
  const marketSeries = detail?.market_series ?? emptyMarketSeries;
  const fills = detail?.fills ?? emptyFills;
  const compact = useSyncExternalStore(subscribeCompact, compactSnapshot, serverCompactSnapshot);
  const chartIds = useRef(new Set<string>());
  function connectChart(instance: echarts.ECharts) {
    instance.group = "execution-report-synchronized-charts";
    chartIds.current.add(instance.getId());
    if (chartIds.current.size === 2) echarts.connect("execution-report-synchronized-charts");
  }
  const amounts = useMemo(() => fills.map((fill) => num(fill.quantity)).filter((value): value is number => value != null && value > 0), [fills]);
  const minAmount = Math.min(1, ...amounts);
  const maxAmount = Math.max(minAmount, ...amounts);
  const fillSeries = useMemo(() => fills.flatMap((fill, index) => {
    const timestamp = time(fill.timestamp);
    const price = num(fill.price);
    const quantity = num(fill.quantity);
    if (timestamp <= 0 || price == null || quantity == null) return [];
    const key = fill.trade_id ?? fill.child_order_id ?? `${fill.timestamp}-${index}`;
    return [{ value: [timestamp, price, quantity, key] as [number, number, number, string], itemStyle: { color: key === selectedFill ? "#fff0a8" : colors.execution } }];
  }), [fills, selectedFill]);
  const trajectoryFillSeries = useMemo(() => fills.flatMap((fill, index) => {
    const timestamp = time(fill.timestamp);
    const cumulative = num(fill.cumulative_size);
    const quantity = num(fill.quantity);
    if (timestamp <= 0 || cumulative == null || quantity == null) return [];
    const key = fill.trade_id ?? fill.child_order_id ?? `${fill.timestamp}-${index}`;
    return [{ value: [timestamp, cumulative, quantity, key] as [number, number, number, string], itemStyle: { color: key === selectedFill ? "#fff0a8" : colors.execution } }];
  }), [fills, selectedFill]);
  const priceOption = useMemo<EChartsOption>(() => ({
    animation: false,
    aria: { enabled: true, description: `Execution ${execution.execution_id}: minute volume weighted market prices, individual child fill markers sized by quantity, cumulative execution VWAP, and benchmark references.` },
    grid: { top: compact ? 68 : 38, left: compact ? 42 : 58, right: 22, bottom: 68 },
    legend: { type: "scroll", top: 0, left: 0, right: compact ? 0 : 150, textStyle },
    tooltip: { trigger: "axis", axisPointer: { type: "cross", snap: true }, backgroundColor: "#101720", borderColor: "#344252", textStyle: { color: "#e5edf4", fontSize: 10 }, formatter: (items: unknown) => {
      const list = Array.isArray(items) ? items as { seriesName?: string; value?: unknown[] }[] : [];
      const first = list[0]?.value?.[0];
      const stamp = typeof first === "number" ? new Date(first).toISOString() : "";
      return [stamp, ...list.map((item) => item.seriesName === "Child fills"
        ? `Child fill ${String(item.value?.[3] ?? "")} · ${Number(item.value?.[2]).toLocaleString(undefined,{maximumFractionDigits:10})} ${execution.market} @ ${Number(item.value?.[1]).toLocaleString(undefined,{maximumFractionDigits:10})} ${execution.quote_symbol}`
        : `${item.seriesName ?? "Series"}: ${Number(item.value?.[1]).toLocaleString(undefined,{maximumFractionDigits:10})}`)].join("<br/>");
    } },
    toolbox: { right: 0, top: compact ? 28 : 0, feature: { brush: { type: ["lineX", "rect"] }, dataZoom: { yAxisIndex: "none" }, restore: {}, saveAsImage: {} } },
    brush: { xAxisIndex: "all", brushLink: "all", outOfBrush: { colorAlpha: .2 } },
    axisPointer: { link: [{ xAxisIndex: [0] }], label: { backgroundColor: "#455665" } },
    dataZoom: [{ type: "inside", xAxisIndex: 0, filterMode: "none" }, { type: "slider", xAxisIndex: 0, height: 17, bottom: 27, borderColor: "#293541", fillerColor: "#357e7755", textStyle }],
    xAxis: { type: "time", axisLabel: { ...textStyle, hideOverlap: true }, axisLine: { lineStyle: { color: "#33404c" } }, splitLine: { show: false } },
    yAxis: { type: "value", scale: true, name: `${execution.quote_symbol} / price`, nameTextStyle: textStyle, axisLabel: textStyle, splitLine: { lineStyle: { color: "#202b36", type: "dashed" } } },
    series: [
      { name: "Minute market VWAP", type: "line", showSymbol: false, connectNulls: false, data: marketSeries.filter((point) => point.market_vwap != null).map((point) => [time(point.timestamp), num(point.market_vwap)]), lineStyle: { color: colors.market, width: 1.5 }, itemStyle: { color: colors.market } },
      { name: "Cumulative execution VWAP", type: "line", showSymbol: false, connectNulls: false, data: fills.map((fill) => [time(fill.timestamp), num(fill.cumulative_vwap)]), lineStyle: { color: colors.vwap, width: 1.5, type: "dashed" }, itemStyle: { color: colors.vwap } },
      { name: "Child fills", type: "scatter", data: fillSeries, symbolSize: (raw: unknown) => { const tuple = raw as unknown[]; const quantity = Number(tuple[2]); return Math.max(6, Math.min(22, 6 + 16 * Math.sqrt(Math.max(0, quantity - minAmount) / Math.max(1e-12, maxAmount - minAmount)))); }, itemStyle: { opacity: .88, borderColor: "#0a1017", borderWidth: 1 }, z: 5 },
      { name: "Reference prices", type: "line", data: [], markLine: { symbol: "none", silent: true, label: { show: !compact, color: "#dce4eb", fontSize: 9, formatter: "{b}" }, lineStyle: { type: "dashed", width: 1 }, data: [
        { name: "Execution VWAP", yAxis: Number(execution.execution_vwap), lineStyle: { color: colors.execution } },
        ...(execution.market_vwap ? [{ name: "Inclusive market VWAP", yAxis: Number(execution.market_vwap), lineStyle: { color: colors.market } }] : []),
        ...(execution.market_vwap_ex_twap ? [{ name: "Matched trade excluded VWAP", yAxis: Number(execution.market_vwap_ex_twap), lineStyle: { color: colors.adverse } }] : []),
      ] } },
    ],
  }), [execution, fills, fillSeries, marketSeries, minAmount, maxAmount, compact]);
  const trajectoryOption = useMemo<EChartsOption>(() => ({
    animation: false,
    aria: { enabled: true, description: "Execution progress percentage and quantity, cumulative market volume, and cumulative market participation by UTC minute." },
    grid: { top: compact ? 42 : 35, left: compact ? 42 : 58, right: compact ? 38 : 62, bottom: 68 },
    legend: { type: "scroll", top: 0, textStyle },
    tooltip: { trigger: "axis", axisPointer: { type: "cross", snap: true }, backgroundColor: "#101720", borderColor: "#344252", textStyle: { color: "#e5edf4", fontSize: 10 } },
    axisPointer: { link: [{ xAxisIndex: [0] }], label: { backgroundColor: "#455665" } },
    dataZoom: [{ type: "inside", xAxisIndex: 0, filterMode: "none" }, { type: "slider", xAxisIndex: 0, height: 17, bottom: 27, borderColor: "#293541", fillerColor: "#357e7755", textStyle }],
    xAxis: { type: "time", axisLabel: { ...textStyle, hideOverlap: true }, axisLine: { lineStyle: { color: "#33404c" } } },
    yAxis: [
      { type: "value", name: `${execution.market} size`, nameTextStyle: textStyle, axisLabel: textStyle, splitLine: { lineStyle: { color: "#202b36", type: "dashed" } } },
      { type: "value", name: "Percent", nameTextStyle: textStyle, axisLabel: textStyle, splitLine: { show: false } },
    ],
    series: [
      { name: "Cumulative executed quantity", type: "line", step: "end", showSymbol: true, symbolSize: 4, data: marketSeries.filter((point) => point.cumulative_execution_size != null).map((point) => [time(point.timestamp), num(point.cumulative_execution_size)]), lineStyle: { color: colors.execution, width: 2 }, itemStyle: { color: colors.execution } },
      { name: "Cumulative market volume", type: "line", showSymbol: false, data: marketSeries.filter((point) => point.cumulative_market_volume != null).map((point) => [time(point.timestamp), num(point.cumulative_market_volume)]), lineStyle: { color: colors.volume, width: 1.5 }, itemStyle: { color: colors.volume } },
      { name: "Market volume per minute", type: "bar", data: marketSeries.filter((point) => point.market_volume != null).map((point) => [time(point.timestamp), num(point.market_volume)]), itemStyle: { color: `${colors.volume}88` }, barMaxWidth: 10 },
      { name: "Cumulative execution %", type: "line", yAxisIndex: 1, step: "end", showSymbol: true, symbolSize: 3, data: fills.map((fill) => [time(fill.timestamp), num(fill.cumulative_pct)]), lineStyle: { color: colors.execution, width: 1.25, type: "dashed" }, itemStyle: { color: colors.execution } },
      { name: "Cumulative participation", type: "line", yAxisIndex: 1, showSymbol: false, data: marketSeries.filter((point) => point.cumulative_participation_pct != null).map((point) => [time(point.timestamp), num(point.cumulative_participation_pct)]), lineStyle: { color: colors.vwap, width: 1.5 }, itemStyle: { color: colors.vwap } },
      { name: "Fill progress", type: "scatter", data: trajectoryFillSeries, symbolSize: 8, itemStyle: { opacity: .9, borderColor: "#0a1017", borderWidth: 1 }, z: 6 },
    ],
  }), [execution.market, marketSeries, fills, trajectoryFillSeries, compact]);
  const fillEvents = useMemo(() => ({ click: (event: ChartEvent) => {
    if (!(["Child fills", "Fill progress"] as string[]).includes(event.seriesName ?? "") || !event.data) return;
    const raw: unknown[] | undefined = Array.isArray(event.data) ? event.data : event.data.value;
    const key = raw?.[3];
    if (typeof key === "string") onSelectFill(key);
  } }), [onSelectFill]);
  const totalMakerTaker = detail?.maker_taker_breakdown.reduce((sum, row) => sum + row.fill_count, 0) ?? 0;
  return <div className="report-analytics">
    <section className="panel report-chart-panel">
      <div className="panel-heading"><div><div className="panel-title">Price and fill timeline</div><div className="panel-subtitle">Minute volume weighted market price · individual fills sized by quantity · UTC · brush or zoom to inspect a time window</div></div><span className="chart-status">{marketSeries.length ? `${marketSeries.length} MARKET MINUTES` : "MARKET TAPE UNAVAILABLE"}</span></div>
      {!marketSeries.length && <div className="report-data-notice" role="status">No canonical market tape is available for this market and execution window. Fill prices and execution benchmarks remain available; no market path or post execution price is inferred.</div>}
      <ReactECharts option={priceOption} opts={{ renderer: "canvas" }} style={{ width: "100%", height: 340 }} lazyUpdate onChartReady={connectChart} onEvents={fillEvents}/>
      {detail?.market_series_truncated && <p className="workspace-footnote">The market series was reduced to a bounded set of time buckets for chart performance.</p>}
      {fills.length < (detail?.fill_count ?? 0) && <p className="workspace-footnote">The chart currently shows the first {fills.length.toLocaleString()} child fills. Use the fill table pagination to inspect the rest.</p>}
    </section>
    <section className="panel report-chart-panel">
      <div className="panel-heading"><div><div className="panel-title">Execution trajectory and participation</div><div className="panel-subtitle">Cumulative source quantity, market volume, and market-volume participation · linked time zoom and crosshair</div></div></div>
      <ReactECharts option={trajectoryOption} opts={{ renderer: "canvas" }} style={{ width: "100%", height: 300 }} lazyUpdate onChartReady={connectChart} onEvents={fillEvents}/>
      <p className="workspace-footnote">Cumulative participation is cumulative TWAP quantity divided by cumulative canonical market volume since the first observed fill. This does not represent order-book liquidity or scheduled target progress.</p>
    </section>
    <div className="report-analytics-grid">
      <section className="panel report-breakdown"><div className="panel-heading"><div><div className="panel-title">Recorded fee decomposition</div><div className="panel-subtitle">Amounts remain grouped by their recorded token.</div></div></div>{detail?.fee_breakdown.length ? <div className="benchmark-list">{detail.fee_breakdown.map((fee) => <div key={fee.currency}><span>{fee.currency} · {fee.fill_count.toLocaleString()} fills</span><strong>{price(fee.amount)} <small>{fee.currency}</small></strong></div>)}</div> : <p className="report-data-notice">No fee values were recorded for the visible source fills.</p>}</section>
      <section className="panel report-breakdown"><div className="panel-heading"><div><div className="panel-title">Maker / taker split</div><div className="panel-subtitle">Source classifications where available.</div></div></div>{detail?.maker_taker_breakdown.length ? <div className="benchmark-list">{detail.maker_taker_breakdown.map((row) => <div key={row.classification}><span>{row.classification} · {row.fill_count.toLocaleString()} fills ({totalMakerTaker ? (row.fill_count / totalMakerTaker * 100).toFixed(1) : "0.0"}%)</span><strong>{price(row.executed_size)} <small>{execution.market}</small></strong></div>)}</div> : <p className="report-data-notice">Maker/taker source labels are unavailable for this dataset.</p>}</section>
      <section className="panel report-breakdown report-markouts"><div className="panel-heading"><div><div className="panel-title">Post execution markouts</div><div className="panel-subtitle">Favorable move is positive; reference: parent execution VWAP. First canonical minute VWAP at or after each horizon.</div></div></div><div className="table-wrap" tabIndex={0} role="region" aria-label="Scrollable data table"><table><thead><tr><th>HORIZON</th><th>OBSERVATION · UTC</th><th className="numeric">REFERENCE PRICE</th><th className="numeric">FAVORABLE MOVE</th><th className="numeric">MOVE · BPS</th></tr></thead><tbody>{(detail?.markouts ?? []).map((markout) => <tr key={markout.horizon_minutes}><td>{markout.horizon_minutes} min</td><td>{markout.observation_time ? new Date(markout.observation_time).toLocaleString("en-GB",{timeZone:"UTC"}) : "No observation"}</td><td className="numeric">{price(markout.price)}</td><td className="numeric">{price(markout.favorable_move_quote)} {markout.favorable_move_quote ? execution.quote_symbol : ""}</td><td className="numeric">{markout.favorable_move_bps == null ? "Unavailable" : `${price(markout.favorable_move_bps)} bps`}</td></tr>)}</tbody></table></div><p className="workspace-footnote">This post execution price movement uses the parent VWAP and differs from benchmark-relative execution cost. Missing horizons remain unavailable.</p></section>
    </div>
  </div>;
}
