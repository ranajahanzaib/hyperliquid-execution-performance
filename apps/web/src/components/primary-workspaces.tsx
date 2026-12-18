"use client";

import type { ComparisonResult, ExecutionSummary, MarketPerformance, ReplayResult } from "@execution-intelligence/api-client";
import { useQuery } from "@tanstack/react-query";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import {
  directionalMark, display, executionSample, mapLimited, markoutObservation, numeric,
  observedSeries, replayData, timeValue, workspaceRequest, type MarkoutObservation,
} from "@/lib/primary-analysis";
import "./primary-workspaces.css";

const colors = ["#55d6c2", "#91b8ef", "#e6ae69", "#cc9de7", "#f09090"];
const label = (r: ExecutionSummary) => `${r.market} · ${r.venue} · ${r.side} · ${r.execution_id}`;
const date = (n: number) => new Date(n).toLocaleString(undefined, { timeZone: "UTC", hour12: false }) + " UTC";
const number = (v: string | null | undefined) => numeric(v);
const average = (xs: number[]) => xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : null;
const median = (xs: number[]) => {
  const sorted = [...xs].sort((a, b) => a - b);
  const i = (sorted.length - 1) / 2;
  return sorted.length ? (sorted[Math.floor(i)] + sorted[Math.ceil(i)]) / 2 : null;
};

type Point = { x: number; y: number };
type Line = { name: string; points: Point[]; color?: string };

function Plot({ title, subtitle, lines, xLabel, yLabel }: { title: string; subtitle: string; lines: Line[]; xLabel: string; yLabel: string }) {
  const points = lines.flatMap(l => l.points).filter(p => Number.isFinite(p.x) && Number.isFinite(p.y));
  const minX = Math.min(...points.map(p => p.x));
  const maxX = Math.max(...points.map(p => p.x));
  const minY = Math.min(...points.map(p => p.y));
  const maxY = Math.max(...points.map(p => p.y));
  const x = (v: number) => 58 + (v - minX) / (maxX - minX || 1) * 548;
  const y = (v: number) => 208 - (v - minY) / (maxY - minY || 1) * 174;
  return <section className="panel primary-plot">
    <h2>{title}</h2><p>{subtitle}</p>
    {points.length ? <>
      <svg viewBox="0 0 630 246" role="img" aria-label={`${title}. ${subtitle}`}>
        {[0, .25, .5, .75, 1].map(f => <g key={f}>
          <line x1="58" x2="606" y1={208 - f * 174} y2={208 - f * 174} stroke="var(--line)" />
          <text x="51" y={212 - f * 174} textAnchor="end">{display(minY + f * (maxY - minY), 1)}</text>
          <text x={58 + f * 548} y="223" textAnchor="middle">{display(minX + f * (maxX - minX), 1)}</text>
        </g>)}
        {lines.map((line, i) => <g key={line.name} fill={line.color ?? colors[i % colors.length]} stroke={line.color ?? colors[i % colors.length]}>
          <polyline points={line.points.map(p => `${x(p.x)},${y(p.y)}`).join(" ")} fill="none" strokeWidth="2" />
          {line.points.map((p, j) => <circle key={j} cx={x(p.x)} cy={y(p.y)} r="3" />)}
        </g>)}
        <text x="332" y="239" textAnchor="middle">{xLabel}</text>
        <text x="58" y="18">{yLabel}</text>
      </svg>
      <div className="primary-legend">{lines.filter(l => l.points.length).map((l, i) => <span key={l.name}><i style={{ background: l.color ?? colors[i % colors.length] }} />{l.name}</span>)}</div>
    </> : <p className="primary-empty">No observations available for this chart.</p>}
  </section>;
}

function Status({ loading, error, empty }: { loading: boolean; error: boolean; empty: boolean }) {
  if (loading) return <div className="panel primary-empty" role="status">Loading historical data…</div>;
  if (error) return <div className="panel primary-empty" role="alert">Historical data could not be loaded. Check the execution API connection.</div>;
  if (empty) return <div className="panel primary-empty">No historical executions are available.</div>;
  return null;
}

function SampleNote({ total, count }: { total: number; count: number }) {
  return <p className="primary-note">Showing {count.toLocaleString()} of {total.toLocaleString()} executions, most recent first.</p>;
}

function useSample() {
  return useQuery({ queryKey: ["primary-execution-sample"], queryFn: () => executionSample() });
}

function ExecutionBrowser({ selected, onPick, multiple = false }: {
  selected: ExecutionSummary[]; onPick: (row: ExecutionSummary) => void; multiple?: boolean;
}) {
  const [search, setSearch] = useState("");
  const [offset, setOffset] = useState(0);
  const page = useQuery({
    queryKey: ["primary-execution-browser", search, offset],
    queryFn: () => executionSample({ q: search, offset, limit: 50 }),
  });
  const rows = page.data?.items ?? [];
  return <section className="panel primary-controls">
    <label>Search execution history<input type="search" value={search} onChange={e => { setSearch(e.target.value); setOffset(0); }} placeholder="Market, venue or execution ID" /></label>
    <Status loading={page.isPending} error={page.isError} empty={false} />
    {multiple ? <div className="primary-checklist">{rows.map(r => <label key={r.execution_id}>
      <input type="checkbox" checked={selected.some(s => s.execution_id === r.execution_id)}
        disabled={selected.length >= 4 && !selected.some(s => s.execution_id === r.execution_id)} onChange={() => onPick(r)} />{label(r)}
    </label>)}</div> : <label>Execution<select value={selected[0]?.execution_id ?? ""} onChange={e => {
      const row = rows.find(r => r.execution_id === e.target.value);
      if (row) onPick(row);
    }}>
      {selected[0] && !rows.some(r => r.execution_id === selected[0].execution_id) && <option value={selected[0].execution_id}>{label(selected[0])}</option>}
      {rows.map(r => <option key={r.execution_id} value={r.execution_id}>{label(r)}</option>)}
    </select></label>}
    <div className="primary-actions">
      <button disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - 50))}>Previous page</button>
      <span>{page.data ? `${page.data.total ? offset + 1 : 0}–${Math.min(offset + 50, page.data.total)} of ${page.data.total}` : "—"}</span>
      <button disabled={!page.data || offset + 50 >= page.data.total} onClick={() => setOffset(offset + 50)}>Next page</button>
    </div>
  </section>;
}

export function ReplayWorkspace() {
  const sample = useSample();
  const rows = sample.data?.items ?? [];
  const [selected, setSelected] = useState<ExecutionSummary | null>(null);
  const row = selected ?? rows[0];
  const replay = useQuery({ queryKey: ["primary-replay", row?.execution_id], queryFn: () => replayData(row!), enabled: !!row });
  return <>
    <Status loading={sample.isPending} error={sample.isError} empty={!rows.length} />
    {row && <ExecutionBrowser selected={[row]} onPick={setSelected} />}
    {row && <ReplayPlayer key={row.execution_id} row={row} data={replay.data} loading={replay.isPending} error={replay.isError} />}
  </>;
}

function ReplayPlayer({ row, data, loading, error }: { row: ExecutionSummary; data?: ReplayResult; loading: boolean; error: boolean }) {
  const start = timeValue(row.start);
  const end = Math.max(start, timeValue(row.end));
  const [cursor, setCursor] = useState(start);
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(1);
  const cursorRef = useRef(start);
  useEffect(() => {
    const frame = window.requestAnimationFrame(() => {
      const saved = Number(localStorage.getItem("execution-replay-speed"));
      if ([.5, 1, 2, 5, 10].includes(saved)) setSpeed(saved);
    });
    return () => window.cancelAnimationFrame(frame);
  }, []);
  function seek(t: number) {
    const next = Math.min(end, Math.max(start, t));
    cursorRef.current = next;
    setCursor(next);
  }
  useEffect(() => {
    if (!playing) return;
    let previous = performance.now();
    const timer = window.setInterval(() => {
      const now = performance.now();
      const next = Math.min(end, cursorRef.current + (now - previous) * speed);
      previous = now;
      cursorRef.current = next;
      setCursor(next);
      if (next >= end) setPlaying(false);
    }, 40);
    return () => window.clearInterval(timer);
  }, [playing, speed, end]);
  const events = data?.events ?? [];
  const times = [...new Set([
    ...events.map(e => timeValue(e.timestamp)),
    ...(data?.market_series ?? []).map(p => timeValue(p.timestamp) + 60_000).filter(t => t >= start && t <= end),
  ])].sort((a, b) => a - b);
  const visible = events.filter(e => timeValue(e.timestamp) <= cursor);
  const series = observedSeries(data?.market_series ?? [], cursor);
  const last = visible.at(-1)?.fill;
  const lastMarket = series.at(-1);
  const fees = visible.length && visible.every(e => e.fill.fee != null && e.fill.fee_currency === row.quote_symbol)
    ? visible.reduce((sum, e) => sum + Number(e.fill.fee), 0) : null;
  const volume = number(lastMarket?.cumulative_market_volume);
  const size = number(last?.cumulative_size);
  function step(direction: -1 | 1) {
    setPlaying(false);
    seek(direction === 1 ? times.find(t => t > cursorRef.current) ?? end : [...times].reverse().find(t => t < cursorRef.current) ?? start);
  }
  if (loading || error || !data) return <Status loading={loading} error={error || !data} empty={false} />;
  return <>
    <section className="panel primary-controls">
      <div className="primary-actions">
        <button onClick={() => { setPlaying(false); seek(start); }}>Restart</button>
        <button onClick={() => step(-1)}>Previous event</button>
        <button onClick={() => { if (cursorRef.current >= end) seek(start); setPlaying(p => !p); }} disabled={end === start}>{playing ? "Pause" : "Play"}</button>
        <button onClick={() => step(1)}>Next event</button>
        <label>Speed<select value={speed} onChange={e => setSpeed(Number(e.target.value))}>{[.5, 1, 2, 5, 10].map(s => <option key={s} value={s}>{s}×</option>)}</select></label>
      </div>
      <label>Replay timeline<input type="range" min={0} max={Math.max(1, end - start)} step={1} value={cursor - start} onChange={e => { setPlaying(false); seek(start + Number(e.target.value)); }} /></label>
      <strong>{date(cursor)}</strong>
    </section>
    <div className="primary-metrics">
      <Metric name="Executed quantity" value={display(size)} />
      <Metric name="Running VWAP" value={display(number(last?.cumulative_vwap))} />
      <Metric name="Market volume" value={display(volume)} />
      <Metric name={`Recorded fees · ${row.quote_symbol}`} value={display(fees)} />
      <Metric name="Participation" value={display(size != null && volume ? size / volume * 100 : null, 2) + (size != null && volume ? "%" : "")} />
    </div>
    <Plot title="Observed price" subtitle="Fill prices and completed market minute VWAPs through the replay clock." xLabel="Elapsed time · ms" yLabel={row.quote_symbol}
      lines={[
        { name: "Fills", points: visible.flatMap(e => { const p = number(e.fill.price); return p == null ? [] : [{ x: timeValue(e.timestamp) - start, y: p }]; }) },
        { name: "Market minute VWAP", points: series.flatMap(p => { const v = number(p.market_vwap); return v == null ? [] : [{ x: timeValue(p.timestamp) + 60_000 - start, y: v }]; }) },
      ]} />
    <section className="panel primary-table" tabIndex={0} role="region" aria-label="Scrollable data table"><h2>Observed child fills</h2>
      <table><thead><tr><th>Time</th><th>Side</th><th>Price</th><th>Quantity</th><th>Fee</th></tr></thead>
        <tbody>{visible.map((e, i) => <tr key={i}><td>{date(timeValue(e.timestamp))}</td><td>{e.fill.side}</td><td>{display(number(e.fill.price))}</td><td>{display(number(e.fill.quantity))}</td><td>{e.fill.fee ?? "Unavailable"} {e.fill.fee_currency}</td></tr>)}</tbody>
      </table>
      {!visible.length && <p>No fills observed yet.</p>}
      {data.market_series_truncated && <p>Market series was truncated by the API.</p>}
    </section>
  </>;
}

function Metric({ name, value }: { name: string; value: string }) {
  return <div className="panel primary-metric"><span>{name}</span><strong>{value}</strong></div>;
}

type Cohort = { market: string; venue: string; side: string; size: string; duration: string; volatility: string; from: string; to: string };
const emptyCohort: Cohort = { market: "all", venue: "all", side: "all", size: "all", duration: "all", volatility: "all", from: "", to: "" };
const notional = (r: ExecutionSummary) => Number(r.executed_size) * Number(r.execution_vwap);
const duration = (r: ExecutionSummary) => Math.max(0, timeValue(r.end) - timeValue(r.start));

function CohortControls({ name, value, onChange, rows }: { name: string; value: Cohort; onChange: (c: Cohort) => void; rows: ExecutionSummary[] }) {
  const [draft, setDraft] = useState(value);
  const options = (key: "market" | "venue" | "side") => [...new Set(rows.map(r => r[key]))].sort();
  const select = (key: keyof Cohort, title: string, choices: string[]) => <label>{title}
    <select value={draft[key]} onChange={e => setDraft({ ...draft, [key]: e.target.value })}>
      <option value="all">All</option>{choices.map(c => <option key={c} value={c}>{c}</option>)}
    </select></label>;
  return <fieldset className="panel primary-controls"><legend>{name}</legend>
    <div className="primary-fields">
      <label>Market<input value={draft.market === "all" ? "" : draft.market} placeholder="All markets" onChange={e => setDraft({ ...draft, market: e.target.value || "all" })} /></label>
      <label>Venue<input value={draft.venue === "all" ? "" : draft.venue} placeholder="All venues" onChange={e => setDraft({ ...draft, venue: e.target.value || "all" })} /></label>
      {select("side", "Side", options("side"))}{select("size", "Size", ["lower", "upper"])}
      {select("duration", "Duration", ["lower", "upper"])}{select("volatility", "Volatility", ["lower", "upper", "unavailable"])}
      <label>From (UTC)<input type="date" value={draft.from} onChange={e => setDraft({ ...draft, from: e.target.value })} /></label>
      <label>Through (UTC)<input type="date" value={draft.to} onChange={e => setDraft({ ...draft, to: e.target.value })} /></label>
    </div>
    <button onClick={() => onChange(draft)}>Apply filters</button>
  </fieldset>;
}

function filterCohort(observations: MarkoutObservation[], filter: Cohort) {
  const rows = observations.map(o => o.row);
  const sizes = new Map<string, number[]>();
  for (const row of rows) sizes.set(row.quote_symbol, [...(sizes.get(row.quote_symbol) ?? []), notional(row)]);
  const sizeMedians = new Map([...sizes].map(([key, values]) => [key, median(values) ?? 0]));
  const durationMedian = median(rows.map(duration)) ?? 0;
  const volatilityMedian = median(observations.flatMap(o => o.volatility == null ? [] : [o.volatility])) ?? 0;
  const bucket = (v: number, mid: number) => v <= mid ? "lower" : "upper";
  return observations.filter(({ row: r, volatility }) =>
    (filter.market === "all" || r.market === filter.market) &&
    (filter.venue === "all" || r.venue === filter.venue) &&
    (filter.side === "all" || r.side === filter.side) &&
    (filter.size === "all" || filter.size === bucket(notional(r), sizeMedians.get(r.quote_symbol) ?? 0)) &&
    (filter.duration === "all" || filter.duration === bucket(duration(r), durationMedian)) &&
    (filter.volatility === "all" || filter.volatility === (volatility == null ? "unavailable" : bucket(volatility, volatilityMedian))) &&
    (!filter.from || timeValue(r.end) >= Date.parse(filter.from + "T00:00:00Z")) &&
    (!filter.to || timeValue(r.end) < Date.parse(filter.to + "T00:00:00Z") + 86_400_000));
}

function useCohortObservations(filter: Cohort, enabled: boolean) {
  const { market, venue, side, from, to } = filter;
  return useQuery({
    queryKey: ["primary-cohort-observations", market, venue, side, from, to],
    queryFn: async () => {
      const sample: ExecutionSummary[] = [];
      for (let offset = 0; sample.length < 60; offset += 250) {
        const page = await executionSample({
          offset, limit: 250, market: market === "all" ? undefined : market,
          venue: venue === "all" ? undefined : venue, side: side === "all" ? undefined : side,
        });
        for (const row of page.items) {
          const end = timeValue(row.end);
          if ((!from || end >= Date.parse(from + "T00:00:00Z")) &&
            (!to || end < Date.parse(to + "T00:00:00Z") + 86_400_000)) sample.push(row);
          if (sample.length === 60) break;
        }
        if (!page.items.length || offset + page.items.length >= page.total ||
          (from && page.items.every(r => timeValue(r.end) < Date.parse(from + "T00:00:00Z")))) break;
      }
      return mapLimited(sample, markoutObservation);
    },
    enabled,
  });
}

function progressLine(name: string, observations: MarkoutObservation[]): Line {
  const curves = observations.flatMap(o => {
    const total = Number(o.row.executed_size);
    const start = timeValue(o.row.start);
    const elapsed = duration(o.row);
    if (!total || !o.fills.length) return [];
    const events = o.fills.map(f => ({ x: elapsed ? (timeValue(f.timestamp) - start) / elapsed * 100 : 0, y: Number(f.cumulative_size) / total * 100 }));
    return [events];
  });
  const points = Array.from({ length: 21 }, (_, i) => i * 5).flatMap(x => {
    const values = curves.map(curve => [...curve].reverse().find(p => p.x <= x)?.y ?? 0);
    const y = average(values);
    return y == null ? [] : [{ x, y }];
  });
  return { name, points };
}

function markLine(name: string, observations: MarkoutObservation[]): Line {
  const horizons = [1, 5, 15, 30, 60];
  return { name, points: horizons.flatMap(x => {
    const values = observations.flatMap(o => o.marks.filter(m => m.horizon_minutes === x).flatMap(m => {
      const v = numeric(m.favorable_move_bps); return v == null ? [] : [v];
    }));
    const y = average(values);
    return y == null ? [] : [{ x, y }];
  }) };
}

function distributionLine(name: string, observations: MarkoutObservation[]): Line {
  const bins = new Map<number, number>();
  for (const o of observations) {
    const cost = numeric(o.row.gross_cost_bps_ex_twap);
    if (cost == null) continue;
    const bin = Math.floor(cost / 5) * 5;
    bins.set(bin, (bins.get(bin) ?? 0) + 1);
  }
  return { name, points: [...bins].sort(([a], [b]) => a - b).map(([x, y]) => ({ x, y })) };
}

export function ComparisonWorkspace() {
  const sample = useSample();
  const rows = sample.data?.items ?? [];
  const [mode, setMode] = useState<"executions" | "cohorts">("executions");
  const [selected, setSelected] = useState<ExecutionSummary[] | null>(null);
  const [a, setA] = useState<Cohort>(emptyCohort);
  const [b, setB] = useState<Cohort>({ ...emptyCohort, side: "sell" });
  const chosen = selected ?? rows.slice(0, 2);
  const ids = chosen.map(r => r.execution_id);
  const comparison = useQuery({
    queryKey: ["primary-compare", ids],
    queryFn: () => workspaceRequest<ComparisonResult>("compare", { execution_ids: ids, benchmark_type: "ex_twap" }),
    enabled: mode === "executions" && ids.length >= 2,
  });
  const observationsA = useCohortObservations(a, mode === "cohorts");
  const observationsB = useCohortObservations(b, mode === "cohorts");
  const individual = useQuery({
    queryKey: ["primary-individual-observations", ids],
    queryFn: () => mapLimited(chosen, markoutObservation),
    enabled: mode === "executions" && ids.length >= 2,
  });
  const groups = mode === "cohorts"
    ? [filterCohort(observationsA.data ?? [], a), filterCohort(observationsB.data ?? [], b)]
    : ids.map(id => (individual.data ?? []).filter(o => o.row.execution_id === id));
  const names = mode === "cohorts" ? ["Cohort A", "Cohort B"] : chosen.map(label);
  const toggle = (row: ExecutionSummary) => setSelected(ids.includes(row.execution_id)
    ? chosen.filter(x => x.execution_id !== row.execution_id) : [...chosen, row].slice(0, 4));
  return <>
    <Status loading={sample.isPending} error={sample.isError} empty={!rows.length} />
    {!!rows.length && <>
      <section className="panel primary-controls">
        <label>Compare by<select value={mode} onChange={e => setMode(e.target.value as typeof mode)}><option value="executions">Individual executions</option><option value="cohorts">Historical cohorts</option></select></label>
        <SampleNote total={sample.data?.total ?? 0} count={rows.length} />
      </section>
      {mode === "executions" ? <>
        <p className="primary-note">Select two to four executions from the history.</p>
        <ExecutionBrowser selected={chosen} onPick={toggle} multiple />
        <div className="primary-actions">{chosen.map(r => <button className="outline-button" key={r.execution_id} onClick={() => toggle(r)}>Remove {r.execution_id}</button>)}</div>
      </> : <>
        <CohortControls name="Cohort A" value={a} onChange={setA} rows={rows.slice(0, 60)} />
        <CohortControls name="Cohort B" value={b} onChange={setB} rows={rows.slice(0, 60)} />
        <p className="primary-note">Each cohort starts with up to 60 recent executions matching its market, venue, side and dates. Size splits use the median within each quote currency. Duration and observed minute volatility use that cohort’s sample medians. Volatility requires three market minutes.</p>
      </>}
      <Status loading={mode === "cohorts" ? observationsA.isFetching || observationsB.isFetching : ids.length >= 2 && (individual.isFetching || comparison.isFetching)} error={mode === "cohorts" ? observationsA.isError || observationsB.isError : individual.isError || comparison.isError} empty={false} />
      {mode === "executions" && ids.length < 2 && <p className="primary-note">Select at least two executions.</p>}
      {(mode === "cohorts" ? observationsA.data && observationsB.data : individual.data) && <div className="primary-stack">
        <section className="panel primary-table" tabIndex={0} role="region" aria-label="Scrollable data table"><h2>Benchmark comparison</h2>
          <p>Ex-TWAP cost is positive when execution is worse than the reference. Quote amounts are shown only for a single currency.</p>
          <table><thead><tr><th>Measure</th>{names.map(n => <th key={n}>{n}</th>)}</tr></thead>
            <tbody>{[
              ["Executions", (g: MarkoutObservation[]) => String(g.length)],
              ["Benchmarked", (g: MarkoutObservation[]) => String(g.filter(o => numeric(o.row.gross_cost_bps_ex_twap) != null).length)],
              ["Median cost · bps", (g: MarkoutObservation[]) => display(median(g.flatMap(o => numeric(o.row.gross_cost_bps_ex_twap) == null ? [] : [Number(o.row.gross_cost_bps_ex_twap)])))],
              ["Mean participation · %", (g: MarkoutObservation[]) => display(average(g.flatMap(o => numeric(o.row.participation_pct) == null ? [] : [Number(o.row.participation_pct)])))],
              ["Recorded fees", (g: MarkoutObservation[]) => {
                const quotes = new Set(g.map(o => o.row.quote_symbol));
                if (quotes.size !== 1 || g.some(o => numeric(o.row.fees_quote) == null)) return "Unavailable";
                return `${display(g.reduce((sum, o) => sum + Number(o.row.fees_quote), 0))} ${[...quotes][0]}`;
              }],
              ["Median duration · min", (g: MarkoutObservation[]) => display(median(g.map(o => duration(o.row) / 60_000)))],
            ].map(([title, fn]) => <tr key={title as string}><th>{title as string}</th>{groups.map((g, i) => <td key={names[i]}>{(fn as (g: MarkoutObservation[]) => string)(g)}</td>)}</tr>)}</tbody>
          </table>
        </section>
        <Plot title="Normalized execution progress" subtitle="Mean cumulative quantity at each point in observed duration." xLabel="Elapsed duration · %" yLabel="Executed quantity · %"
          lines={groups.map((g, i) => progressLine(names[i], g))} />
        <Plot title="Cost distribution" subtitle="Execution counts in 5 bps ex-TWAP cost bins." xLabel="Cost · bps" yLabel="Executions"
          lines={groups.map((g, i) => distributionLine(names[i], g))} />
        <Plot title="Post-execution markouts" subtitle="Sample mean directional movement from parent VWAP at each horizon." xLabel="Minutes after execution" yLabel="Favorable movement · bps"
          lines={groups.map((g, i) => markLine(names[i], g))} />
        <p className="primary-note">These historical comparisons are observational. Differences may reflect market conditions and sample composition.</p>
      </div>}
    </>}
  </>;
}

export function MarkoutWorkspace() {
  const sample = useSample();
  const rows = sample.data?.items ?? [];
  const [filter, setFilter] = useState<Cohort>(emptyCohort);
  const observations = useCohortObservations(filter, true);
  const [reference, setReference] = useState<"parent" | "fill" | "inclusive" | "ex_twap">("parent");
  const [segment, setSegment] = useState<"side" | "market" | "volatility">("side");
  const all = observations.data ?? [];
  const filtered = filterCohort(all, filter);
  const volatilityMedian = median(all.flatMap(o => o.volatility == null ? [] : [o.volatility])) ?? 0;
  const groups = new Map<string, MarkoutObservation[]>();
  for (const o of filtered) {
    const key = segment === "side" ? o.row.side : segment === "market"
      ? `${o.row.market} · ${o.row.venue} · ${o.row.quote_symbol}`
      : o.volatility == null ? "Unavailable" : o.volatility <= volatilityMedian ? "Lower volatility" : "Upper volatility";
    groups.set(key, [...(groups.get(key) ?? []), o]);
  }
  function movement(o: MarkoutObservation, price: number): number | null {
    if (reference === "fill") {
      const moves = o.fills.flatMap(f => {
        const v = directionalMark(price, Number(f.price), f.side);
        const quantity = Number(f.quantity);
        return v == null || !(quantity > 0) ? [] : [{ v, quantity }];
      });
      const total = moves.reduce((s, m) => s + m.quantity, 0);
      return total ? moves.reduce((s, m) => s + m.v * m.quantity, 0) / total : null;
    }
    const ref = numeric(reference === "parent" ? o.row.execution_vwap : reference === "inclusive" ? o.row.market_vwap : o.row.market_vwap_ex_twap);
    return ref == null ? null : directionalMark(price, ref, o.row.side);
  }
  const summaries = [...groups].map(([name, group]) => {
    const horizons = [1, 5, 15, 30, 60].map(x => {
      const values = group.flatMap(o => {
        const mark = o.marks.find(m => m.horizon_minutes === x);
        const price = numeric(mark?.price);
        const move = price == null ? null : movement(o, price);
        return move == null ? [] : [move];
      });
      return { x, count: values.length, mean: average(values), median: median(values) };
    });
    return { name, horizons };
  });
  return <>
    <Status loading={sample.isPending || observations.isFetching} error={sample.isError || observations.isError} empty={!rows.length} />
    <section className="panel primary-controls"><div className="primary-fields">
      <label>Reference price<select value={reference} onChange={e => setReference(e.target.value as typeof reference)}>
        <option value="parent">Parent VWAP</option><option value="fill">Child fill prices</option>
        <option value="inclusive">Inclusive market VWAP</option><option value="ex_twap">Ex-TWAP market VWAP</option>
      </select></label>
      <label>Segment by<select value={segment} onChange={e => setSegment(e.target.value as typeof segment)}>
        <option value="side">Side</option><option value="market">Market and venue</option><option value="volatility">Volatility</option>
      </select></label>
    </div></section>
    <CohortControls name="Observation filters" value={filter} onChange={setFilter} rows={rows.slice(0, 60)} />
    <p className="primary-note">Up to 60 recent executions matching the market, venue, side and dates are sampled. Positive movement is favorable for the execution side. Prices use the first canonical minute at or after each horizon following the parent end. Fill references are quantity weighted within each parent. Volatility uses observed minute returns and requires three prices.</p>
    {!!summaries.length && <div className="primary-stack">
      <Plot title="Directional markout curves" subtitle="Mean movement across observed executions at each horizon. Missing prices are excluded." xLabel="Minutes after parent execution" yLabel="Favorable movement · bps"
        lines={summaries.map(s => ({ name: s.name, points: s.horizons.flatMap(h => h.mean == null ? [] : [{ x: h.x, y: h.mean }]) }))} />
      <section className="panel primary-table" tabIndex={0} role="region" aria-label="Scrollable data table"><h2>Markout coverage</h2>
        <table><thead><tr><th>Group</th><th>Horizon</th><th>Observations</th><th>Mean bps</th><th>Median bps</th></tr></thead>
          <tbody>{summaries.flatMap(s => s.horizons.map(h => <tr key={s.name + h.x}><td>{s.name}</td><td>{h.x} min</td><td>{h.count}</td><td>{display(h.mean)}</td><td>{display(h.median)}</td></tr>))}</tbody>
        </table>
      </section>
    </div>}
  </>;
}

export function MarketDetailWorkspace({ id }: { id: string }) {
  const market = useQuery({
    queryKey: ["primary-market", id],
    queryFn: () => workspaceRequest<{ market: string; cohorts: MarketPerformance[] }>(`markets/${encodeURIComponent(id)}`),
  });
  const sample = useQuery({ queryKey: ["primary-market-executions", id], queryFn: () => executionSample({ market: id }) });
  const rows = sample.data?.items ?? [];
  return <>
    <Link className="primary-back" href="/markets">← Market intelligence</Link>
    <Status loading={market.isPending} error={market.isError} empty={!market.data?.cohorts.length} />
    {market.data && <>
      <section className="panel primary-table" tabIndex={0} role="region" aria-label="Scrollable data table"><h2>{market.data.market} performance</h2>
        <p>Each venue and quote currency is reported separately. Cost uses the ex-TWAP benchmark.</p>
        <table><thead><tr><th>Venue</th><th>Quote</th><th>Executions</th><th>Benchmarked</th><th>Notional</th><th>Median cost bps</th><th>Weighted cost bps</th><th>Favorable %</th></tr></thead>
          <tbody>{market.data.cohorts.map(r => <tr key={r.venue + r.quote_symbol}>
            <td>{r.venue}</td><td>{r.quote_symbol}</td><td>{r.execution_count}</td><td>{r.benchmarked_execution_count}</td>
            <td>{display(numeric(r.executed_notional))}</td><td>{display(numeric(r.median_cost_bps))}</td>
            <td>{display(numeric(r.notional_weighted_cost_bps))}</td><td>{display(numeric(r.favorable_execution_rate_pct))}</td>
          </tr>)}</tbody>
        </table>
      </section>
      <Plot title="Execution cost over time" subtitle="Recent sampled executions, grouped by venue and quote currency." xLabel="Execution sequence" yLabel="Ex-TWAP cost · bps"
        lines={[...new Set(rows.map(r => `${r.venue} · ${r.quote_symbol}`))].map(name => ({
          name, points: rows.filter(r => `${r.venue} · ${r.quote_symbol}` === name).reverse().flatMap((r, i) => {
            const cost = numeric(r.gross_cost_bps_ex_twap); return cost == null ? [] : [{ x: i + 1, y: cost }];
          }),
        }))} />
      <section className="panel primary-table" tabIndex={0} role="region" aria-label="Scrollable data table"><h2>Recent sampled executions</h2>
        <p>Showing {rows.length} of {sample.data?.total ?? 0} executions for this market.</p>
        <table><thead><tr><th>Execution</th><th>Venue</th><th>Side</th><th>Cost bps</th></tr></thead>
          <tbody>{rows.map(r => <tr key={r.execution_id}><td><Link href={`/executions/${encodeURIComponent(r.execution_id)}`}>{r.execution_id}</Link></td><td>{r.venue}</td><td>{r.side}</td><td>{display(numeric(r.gross_cost_bps_ex_twap))}</td></tr>)}</tbody>
        </table>
        {!rows.length && <p>No executions for this market in the recent sample.</p>}
      </section>
    </>}
  </>;
}

export function MethodologyWorkspace() {
  return <div className="primary-stack">
    {[
      ["Execution reconstruction", "A parent is reconstructed from observed child fills sharing the venue, address, market and TWAP identifier. Execution VWAP is the quantity weighted mean of fill prices. The observed duration spans the first and last fills."],
      ["Market benchmarks", "Inclusive VWAP uses canonical trades between the first and last fill, including both boundaries. Ex-TWAP VWAP removes trades with exact matching trade IDs. Missing daily partitions or zero remaining volume can leave a benchmark unavailable. Matching does not establish that every related trade was identified."],
      ["Execution cost", "Buy cost is execution VWAP minus benchmark VWAP, multiplied by executed size. Sell cost reverses the price difference. Cost in basis points divides quote cost by benchmark notional and multiplies by 10,000. Positive cost is unfavorable. All-in cost adds recorded fees only when all fees are in the quote currency."],
      ["Participation", "Participation is executed base quantity divided by canonical market base volume over the observed execution interval. It is not a quote notional ratio."],
      ["Markouts", "The reference observation is the first canonical minute at or after the specified horizon following the parent end, within one minute of the target. Missing observations remain unavailable. Positive directional movement is favorable for the execution side. Fill reference results weight child fill movements by quantity."],
      ["Replay and comparisons", "Replay reveals fills at their timestamps and market minute VWAP only after the minute closes. Cohort comparisons are descriptive and may reflect differences in market conditions and sample composition. Size, duration and volatility splits use sample medians. Volatility requires at least three observed minute prices."],
    ].map(([title, body]) => <section className="panel primary-prose" key={title}><h2>{title}</h2><p>{body}</p></section>)}
    <section className="panel primary-prose"><h2>Explore the data</h2><p><Link href="/data">Data observatory</Link> · <Link href="/markouts">Markout analysis</Link> · <Link href="/compare">Comparison Lab</Link></p></section>
  </div>;
}

export function SettingsWorkspace({ theme, onThemeChange }: { theme: "dark" | "light"; onThemeChange: (theme: "dark" | "light") => void }) {
  const [speed, setSpeed] = useState(1);
  const [presetNames, setPresetNames] = useState<string[]>([]);
  const [notice, setNotice] = useState("");
  useEffect(() => {
    const frame = window.requestAnimationFrame(() => {
      const saved = Number(localStorage.getItem("execution-replay-speed"));
      if ([.5, 1, 2, 5, 10].includes(saved)) setSpeed(saved);
      try {
        const presets: { name: string }[] = JSON.parse(localStorage.getItem("execution-intelligence-filter-presets") ?? "[]");
        if (Array.isArray(presets)) setPresetNames(presets.map(p => p.name).filter(Boolean));
      } catch { /* Ignore invalid stored presets. */ }
    });
    return () => window.cancelAnimationFrame(frame);
  }, []);
  return <div className="primary-stack">
    <section className="panel primary-controls"><h2>Appearance and replay</h2>
      <div className="primary-fields">
        <label>Theme<select value={theme} onChange={e => onThemeChange(e.target.value as typeof theme)}><option value="dark">Dark</option><option value="light">Light</option></select></label>
        <label>Default playback speed<select value={speed} onChange={e => { const value = Number(e.target.value); setSpeed(value); localStorage.setItem("execution-replay-speed", String(value)); setNotice("Playback preference saved."); }}>
          {[.5, 1, 2, 5, 10].map(s => <option key={s} value={s}>{s}×</option>)}
        </select></label>
      </div>
    </section>
    <section className="panel primary-controls"><h2>Saved filter presets</h2>
      <p>{presetNames.length ? presetNames.join(" · ") : "No saved presets in this browser."}</p>
      <button disabled={!presetNames.length} onClick={() => {
        localStorage.removeItem("execution-intelligence-filter-presets"); setPresetNames([]); setNotice("Saved presets removed.");
      }}>Clear saved presets</button>
      <p role="status">{notice}</p>
    </section>
    <section className="panel primary-prose"><h2>Data sources</h2><p>Source coverage and ingestion history are available in the <Link href="/data">Data observatory</Link>.</p></section>
  </div>;
}
