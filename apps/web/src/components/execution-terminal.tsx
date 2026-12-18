"use client";

import { formatDecimal, isPositiveDecimal } from "@/lib/format";
import type {
  ChildFill,
  Coverage,
  ExecutionDetail,
  ExecutionPage,
  ExecutionSummary,
  MarketPerformance,
} from "@execution-intelligence/api-client";
import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  ArrowDownRight,
  ArrowUpRight,
  BarChart3,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  CircleHelp,
  Database,
  FileSearch2,
  Gauge,
  Layers3,
  Menu,
  Search,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  Command,
  GitCompareArrows,
  LineChart,
  Play,
  BookOpen,
  Moon,
  Printer,
  Sun,
  X,
} from "lucide-react";
import dynamic from "next/dynamic";
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useMemo, useRef, useState } from "react";
import type { CostPoint } from "./shortfall-chart";
import { ExecutionExplorer } from "./execution-explorer";
import { CostAnalysisWorkspace, ResearchWorkspace } from "./analytical-workspaces";
import { ReplayWorkspace, ComparisonWorkspace, MarkoutWorkspace, MarketDetailWorkspace, MethodologyWorkspace, SettingsWorkspace } from "./primary-workspaces";

const ShortfallChart = dynamic(
  () => import("./shortfall-chart").then((m) => m.ShortfallChart),
  { ssr: false },
);
const OverviewChartSuite = dynamic(
  () => import("./analytics-charts").then((m) => m.OverviewChartSuite),
  { ssr: false },
);
const MarketChartSuite = dynamic(
  () => import("./analytics-charts").then((m) => m.MarketChartSuite),
  { ssr: false },
);
const ExecutionReportCharts = dynamic(
  () => import("./execution-report-charts").then((m) => m.ExecutionReportCharts),
  { ssr: false },
);
type Overview = {
  coverage: Coverage[];
  executions: ExecutionSummary[];
  markets: string[];
  venue_counts: { venue: string; order_count: number }[];
  cost_series: CostPoint[];
  stats: {
    total_orders: number;
    benchmarked_orders: number;
    median_cost_bps: string | null;
    complete_benchmark_orders: number;
    partial_benchmark_orders: number;
    unavailable_benchmark_orders: number;
  };
};
const nav = [
  { label: "Overview", href: "/", icon: Gauge },
  { label: "Executions", href: "/executions", icon: Layers3 },
  { label: "Market intelligence", href: "/markets", icon: BarChart3 },
  { label: "Cost analysis", href: "/cost-analysis", icon: Activity },
  { label: "Execution replay", href: "/replay", icon: Play },
  { label: "Comparison Lab", href: "/compare", icon: GitCompareArrows },
  { label: "Markout analysis", href: "/markouts", icon: LineChart },
  { label: "Research", href: "/research", icon: FileSearch2 },
  { label: "Data observatory", href: "/data", icon: Database },
  { label: "Methodology", href: "/methodology", icon: BookOpen },
  { label: "Settings", href: "/settings", icon: Settings2 },
];
const copy: Record<string, { title: string; subtitle: string }> = {
  "/": {
    title: "Execution overview",
    subtitle: "Historical TWAP performance across markets and venues.",
  },
  "/executions": {
    title: "Execution explorer",
    subtitle: "Search and inspect reconstructed TWAP parent orders.",
  },
  "/markets": {
    title: "Market intelligence",
    subtitle: "Execution outcomes alongside market activity and conditions.",
  },
  "/costs": {
    title: "Cost analysis",
    subtitle: "Side-adjusted implementation shortfall and recorded fees.",
  },
  "/cost-analysis": {
    title: "Cost analysis",
    subtitle: "Compare benchmark cost, fees, and execution cohorts.",
  },
  "/research": {
    title: "Research Lab",
    subtitle: "Configure reproducible studies of observed execution outcomes.",
  },
  "/replay": { title: "Execution replay", subtitle: "Review observed fills and market activity in event time." },
  "/compare": { title: "Comparison Lab", subtitle: "Compare executions and historical cohorts side by side." },
  "/markouts": { title: "Markout analysis", subtitle: "Explore directional post-trade price movement and coverage." },
  "/methodology": { title: "Methodology", subtitle: "Definitions, reference prices and limits of the analytical data." },
  "/settings": { title: "Workspace settings", subtitle: "Manage preferences for this browser." },
  "/data": {
    title: "Data observatory",
    subtitle: "Source coverage, ingestion state, and data quality.",
  },
};
const fmt = formatDecimal;
type GlobalFilters = {
  market: string; venue: string; side: string; period: string; q: string;
  min_notional: string; max_notional: string;
  min_duration: string; max_duration: string;
  min_participation_pct: string; max_participation_pct: string;
  min_cost_bps: string; max_cost_bps: string;
  benchmark_type: string; coverage: string;
};
const DEFAULT_FILTERS: GlobalFilters = {
  market: "all", venue: "", side: "all", period: "30d", q: "",
  min_notional: "", max_notional: "", min_duration: "", max_duration: "",
  min_participation_pct: "", max_participation_pct: "",
  min_cost_bps: "", max_cost_bps: "", benchmark_type: "any", coverage: "any",
};
const FILTER_KEYS = Object.keys(DEFAULT_FILTERS) as (keyof GlobalFilters)[];
const FILTER_PRESETS_KEY = "execution-intelligence-filter-presets";
function filtersFromSearch(search: string): GlobalFilters {
  const params = new URLSearchParams(search);
  return Object.fromEntries(FILTER_KEYS.map((key) => {
    if (key === "min_duration" || key === "max_duration") {
      const milliseconds = params.get(`${key}_ms`);
      return [key, milliseconds === null ? (params.get(key) ?? DEFAULT_FILTERS[key]) : String(Number(milliseconds) / 60_000)];
    }
    return [key, params.get(key) ?? DEFAULT_FILTERS[key]];
  })) as GlobalFilters;
}
function apiFilterParams(filters: GlobalFilters): URLSearchParams {
  const params = new URLSearchParams();
  for (const key of FILTER_KEYS) {
    const value = filters[key];
    if (!value || value === DEFAULT_FILTERS[key]) continue;
    if (key === "min_duration" || key === "max_duration") {
      const ms = Number(value) * 60_000;
      if (Number.isFinite(ms)) params.set(`${key}_ms`, String(ms));
    } else params.set(key === "q" ? "q" : key, value);
  }
  params.set("market", filters.market);
  params.set("period", filters.period);
  params.set("side", filters.side);
  params.set("benchmark_type", filters.benchmark_type);
  params.set("coverage", filters.coverage);
  return params;
}

export function ExecutionTerminal() {
  const pathname = usePathname();
  const [filters, setFilters] = useState<GlobalFilters>(DEFAULT_FILTERS);
  const [filtersReady, setFiltersReady] = useState(false);
  const skipUrlWrite = useRef(false);
  const [showAdvancedFilters, setShowAdvancedFilters] = useState(false);
  const [presets, setPresets] = useState<{ name: string; filters: GlobalFilters }[]>([]);
  const [presetName, setPresetName] = useState("");
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [paletteQuery, setPaletteQuery] = useState("");
  const [mobileOpen, setMobileOpen] = useState(false);
  const [listOffset, setListOffset] = useState(0);
  const [listPageSize, setListPageSize] = useState(50);
  const setFilter = (key: keyof GlobalFilters, value: string) => {
    setFilters((current) => ({ ...current, [key]: value }));
    setListOffset(0);
  };
  useEffect(() => {
    skipUrlWrite.current = true;
    const frame = window.requestAnimationFrame(() => {
      setFilters(filtersFromSearch(window.location.search));
      setFiltersReady(true);
    });
    return () => window.cancelAnimationFrame(frame);
  }, [pathname]);
  useEffect(() => {
    if (!filtersReady) return;
    if (skipUrlWrite.current) {
      skipUrlWrite.current = false;
      return;
    }
    const params = new URLSearchParams();
    for (const key of FILTER_KEYS) {
      const value = filters[key];
      if (!value || value === DEFAULT_FILTERS[key]) continue;
      if (key === "min_duration" || key === "max_duration") {
        const milliseconds = Number(value) * 60_000;
        if (Number.isFinite(milliseconds)) params.set(`${key}_ms`, String(milliseconds));
      } else params.set(key, value);
    }
    const queryString = params.toString();
    window.history.replaceState(window.history.state, "", queryString ? `${pathname}?${queryString}` : pathname);
  }, [filters, filtersReady, pathname]);
  useEffect(() => {
    let savedPresets: { name: string; filters: GlobalFilters }[] = [];
    let savedTheme: string | null = null;
    try {
      const saved = JSON.parse(localStorage.getItem(FILTER_PRESETS_KEY) ?? "[]");
      if (Array.isArray(saved)) savedPresets = saved;
      savedTheme = localStorage.getItem("execution-intelligence-theme");
    } catch { /* Ignore malformed local preferences. */ }
    const frame = window.requestAnimationFrame(() => {
      setPresets(savedPresets);
      if (savedTheme === "dark" || savedTheme === "light") setTheme(savedTheme);
    });
    return () => window.cancelAnimationFrame(frame);
  }, []);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    localStorage.setItem("execution-intelligence-theme", theme);
  }, [theme]);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault(); setPaletteOpen((open) => !open);
      } else if (event.key === "Escape") setPaletteOpen(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
  const page = pathname.startsWith("/executions/")
    ? {
        title: "Execution report",
        subtitle:
          "Fill level, benchmark, and cost details for a reconstructed parent order.",
      }
    : pathname.startsWith("/markets/")
      ? { title: "Market details", subtitle: "Execution performance by venue and quote currency." }
      : (copy[pathname] ?? copy["/"]);
  const isDetail =
    pathname.startsWith("/executions/") && pathname !== "/executions/";
  const isExplorer = pathname === "/executions";
  const isMarkets = pathname === "/markets";
  const isDataPage = pathname === "/data";
  const isCostAnalysis = pathname === "/costs" || pathname === "/cost-analysis";
  const isResearchPage = pathname === "/research";
  const paramsForFilters = apiFilterParams(filters);
  const overview = useQuery({
    queryKey: ["overview", filters],
    queryFn: async ({ signal }) => {
      const response = await fetch(`/api/v1/overview?${paramsForFilters}`, {
        signal,
        cache: "no-store",
      });
      if (!response.ok) throw new Error("Analytical API unavailable");
      return (await response.json()) as Overview;
    },
    refetchInterval: 30_000,
  });
  const data = overview.data;
  const error = overview.isError;
  const executionPage = useQuery({
    queryKey: ["execution-list", filters, listOffset, listPageSize],
    enabled: isExplorer,
    queryFn: async ({ signal }) => {
      const params = apiFilterParams(filters);
      params.set("offset", String(listOffset));
      params.set("limit", String(listPageSize));
      const response = await fetch(`/api/v1/executions?${params}`, {
        signal,
        cache: "no-store",
      });
      if (!response.ok) throw new Error("Execution explorer unavailable");
      return (await response.json()) as ExecutionPage;
    },
  });
  const marketPage = useQuery({
    queryKey: ["market-performance", filters],
    enabled: isMarkets || pathname === "/",
    queryFn: async ({ signal }) => {
      const response = await fetch(`/api/v1/markets?${paramsForFilters}`, {
        signal,
        cache: "no-store",
      });
      if (!response.ok) throw new Error("Market analytics unavailable");
      return (await response.json()) as MarketPerformance[];
    },
  });
  const rows = useMemo(
    () =>
      isExplorer ? (executionPage.data?.items ?? []) : (data?.executions ?? []),
    [data, executionPage.data, isExplorer],
  );
  const executionId = isDetail
    ? decodeURIComponent(pathname.split("/").at(-1) ?? "")
    : "";
  const detail = useQuery({
    queryKey: ["execution", executionId],
    enabled: isDetail && Boolean(executionId),
    queryFn: async ({ signal }) => {
      const response = await fetch(
        `/api/v1/executions/${encodeURIComponent(executionId)}?limit=1000`,
        { signal, cache: "no-store" },
      );
      if (!response.ok)
        throw new Error(
          response.status === 404
            ? "Execution not found"
            : "Execution API unavailable",
        );
      return (await response.json()) as ExecutionDetail;
    },
  });
  const selectedExecution = detail.data?.execution ?? null;
  const covered = (data?.coverage ?? [])
    .filter((c) => c.dataset === "twap_fills")
    .reduce((n, c) => n + c.row_count, 0);
  const hasData = (data?.stats.total_orders ?? 0) > 0;
  const hasSources = (data?.coverage ?? []).some((c) => c.file_count > 0);
  const venueGroups = useMemo(() => {
    const groups = new Map<string, number>();
    for (const item of data?.venue_counts ?? []) {
      const key =
        item.venue === "hyperliquid" ? "Native perps" : "HIP-3 venues";
      groups.set(key, (groups.get(key) ?? 0) + item.order_count);
    }
    const native = groups.get("Native perps") ?? 0;
    const hip3 = groups.get("HIP-3 venues") ?? 0;
    const total = native + hip3;
    return {
      total,
      entries: [
        { label: "Native perps", count: native, color: "#4dbdaf" },
        { label: "HIP-3 venues", count: hip3, color: "#637b93" },
      ].filter((e) => e.count > 0),
    };
  }, [data]);
  const venueGradient = venueGroups.total
    ? `conic-gradient(${venueGroups.entries
        .map((entry, i, all) => {
          const start =
            (all.slice(0, i).reduce((n, e) => n + e.count, 0) /
              venueGroups.total) *
            100;
          const end = start + (entry.count / venueGroups.total) * 100;
          return `${entry.color} ${start}% ${end}%`;
        })
        .join(",")})`
    : undefined;

  return (
    <div className="terminal">
      <aside className={`sidebar ${mobileOpen ? "sidebar-open" : ""}`}>
        <div className="brand">
          <div className="brand-mark">
            <Activity size={18} strokeWidth={2.3} />
          </div>
          <div>
            <strong>EXECUTION</strong>
            <span>INTELLIGENCE</span>
          </div>
          <button
            className="icon-button sidebar-close"
            aria-label="Close navigation"
            onClick={() => setMobileOpen(false)}
          >
            <X size={18} />
          </button>
        </div>
        <div className="workspace-label">WORKSPACE</div>
        <nav className="nav-list" aria-label="Primary navigation">
          {nav.map(({ label, href, icon: Icon }) => (
            <Link
              key={href}
              href={href}
              onClick={() => setMobileOpen(false)}
              className={`nav-item ${pathname === href ? "nav-active" : ""}`}
              aria-current={pathname === href ? "page" : undefined}
            >
              <Icon size={17} />
              <span>{label}</span>
              {href === "/executions" && hasData && (
                <span className="nav-count">{rows.length}</span>
              )}
            </Link>
          ))}
        </nav>
        <div className="sidebar-bottom">
          <div className="source-card">
            <div className="source-card-top">
              <span
                className={`status-dot ${hasSources ? "status-live" : ""}`}
              />
              <span>
                {hasData
                  ? "Analytical tables connected"
                  : hasSources
                    ? "Source files imported"
                    : "Data source not connected"}
              </span>
            </div>
            <div className="source-card-sub">
              {hasData
                ? `${fmt(data?.stats.total_orders, 0)} reconstructed orders`
                : hasSources
                  ? `${fmt(
                      (data?.coverage ?? []).reduce(
                        (n, c) => n + c.file_count,
                        0,
                      ),
                      0,
                    )} source partitions`
                  : "Import a source snapshot to begin"}
            </div>
            <Link href="/data" className="source-link">
              View data status <ArrowUpRight size={13} />
            </Link>
          </div>
          <Link href="/settings" className="nav-item">
            <Settings2 size={17} />
            <span>Settings & sources</span>
          </Link>
          <div className="profile">
            <div className="profile-avatar">EI</div>
            <div>
              <strong>Research terminal</strong>
              <span>Local workspace</span>
            </div>
            <ChevronDown size={15} />
          </div>
        </div>
      </aside>
      {mobileOpen && (
        <button
          className="mobile-scrim"
          aria-label="Close navigation"
          onClick={() => setMobileOpen(false)}
        />
      )}
      <main className="main-area">
        <header className="topbar">
          <button
            className="icon-button mobile-menu"
            aria-label="Open navigation"
            onClick={() => setMobileOpen(true)}
          >
            <Menu size={19} />
          </button>
          <div className="breadcrumbs">
            <span>Execution Intelligence</span>
            <span className="crumb-slash">/</span>
            <strong>{page.title}</strong>
          </div>
          <div className="topbar-actions">
            <div className="system-status">
              <span
                className={`status-dot ${hasSources ? "status-live" : ""}`}
              />
              {hasData
                ? "SYSTEM READY"
                : hasSources
                  ? "DATA INGESTED"
                  : "AWAITING DATA"}
            </div>
            <button className="outline-button palette-trigger" type="button" onClick={() => setPaletteOpen(true)}>
              <Command size={14} /><span>Command palette</span><kbd aria-hidden="true">⌘K</kbd>
            </button>
            <button className="icon-button" type="button" onClick={() => setTheme(theme === "dark" ? "light" : "dark")} aria-label={`Switch to ${theme === "dark" ? "light" : "dark"} theme`} title="Toggle theme">
              {theme === "dark" ? <Sun size={16} /> : <Moon size={16} />}
            </button>
            <Link
              href="/methodology"
              className="icon-button help-button"
              aria-label="Help and methodology"
            >
              <CircleHelp size={17} />
            </Link>
            <span className="topbar-divider" />
            <div className="profile-avatar top-avatar">EI</div>
          </div>
        </header>
        <div className="content">
          <div className="page-heading">
            <div>
              <div className="eyebrow">
                <span>HYPERLIQUID PERPETUALS</span>
                <span className="eyebrow-dot">·</span>
                <span>TRANSACTION COST ANALYSIS</span>
              </div>
              <h1>{page.title}</h1>
              <p>{page.subtitle}</p>
            </div>
            <div className="heading-meta">
              <span className="asof-label">DATA AS OF</span>
              <strong>
                {data?.coverage?.[0]?.last_ingested_at
                  ? new Date(data.coverage[0].last_ingested_at).toLocaleString()
                  : "—"}
              </strong>
            </div>
          </div>
          {isDetail ? (
            <ExecutionReport
              key={executionId}
              execution={selectedExecution}
              detail={detail.data ?? null}
              executionId={executionId}
              loading={detail.isPending}
            />
          ) : isDataPage ? (
            <DataObservatory
              data={data}
              loading={overview.isPending}
              error={error}
            />
          ) : isCostAnalysis ? (
            <CostAnalysisWorkspace />
          ) : isResearchPage ? (
            <ResearchWorkspace />
          ) : pathname === "/replay" ? (
            <ReplayWorkspace />
          ) : pathname === "/compare" ? (
            <ComparisonWorkspace />
          ) : pathname === "/markouts" ? (
            <MarkoutWorkspace />
          ) : pathname.startsWith("/markets/") ? (
            <MarketDetailWorkspace id={decodeURIComponent(pathname.slice("/markets/".length))} />
          ) : pathname === "/methodology" ? (
            <MethodologyWorkspace />
          ) : pathname === "/settings" ? (
            <SettingsWorkspace theme={theme} onThemeChange={setTheme} />
          ) : (
            <>
              <section className="filters" aria-label="Dashboard filters">
                <div className="filter-group">
                  <label htmlFor="market">MARKET</label>
                  <div className="select-wrap">
                    <select
                      id="market"
                      value={filters.market}
                      onChange={(e) => setFilter("market", e.target.value)}
                    >
                      <option value="all">All markets</option>
                      {filters.market !== "all" && !(data?.markets ?? []).includes(filters.market) && <option value={filters.market}>{filters.market}</option>}
                      {(data?.markets ?? []).map((m) => (
                        <option value={m} key={m}>
                          {m}
                        </option>
                      ))}
                    </select>
                    <ChevronDown size={14} />
                  </div>
                </div>
                <div className="filter-separator" />
                <div className="filter-group">
                  <label htmlFor="period">PERIOD</label>
                  <div className="select-wrap">
                    <select
                      id="period"
                      value={filters.period}
                      onChange={(e) => setFilter("period", e.target.value)}
                    >
                      <option value="7d">Last 7 days</option>
                      <option value="30d">Last 30 days</option>
                      <option value="90d">Last 90 days</option>
                      <option value="all">All available</option>
                    </select>
                    <ChevronDown size={14} />
                  </div>
                </div>
                <div className="filter-spacer" />
                <div className="filter-search">
                  <Search size={15} />
                  <input
                    value={filters.q}
                    onChange={(e) => setFilter("q", e.target.value)}
                    placeholder="Search executions"
                    aria-label="Search executions"
                  />
                </div>
                <button
                  className="filter-button"
                  type="button"
                  onClick={() => { setFilters(DEFAULT_FILTERS); setListOffset(0); }}
                >
                  <SlidersHorizontal size={15} />
                  <span>Reset</span>
                </button>
              </section>
              <section className="filter-advanced" aria-label="Advanced filters">
                <button className="filter-button" type="button" onClick={() => setShowAdvancedFilters((open) => !open)} aria-expanded={showAdvancedFilters}>
                  <SlidersHorizontal size={14} /> {showAdvancedFilters ? "Hide filters" : "More filters"}
                </button>
                {presets.length > 0 && <select aria-label="Load saved filter preset" value="" onChange={(event) => { const preset = presets.find((item) => item.name === event.target.value); if (preset) setFilters(preset.filters); }}><option value="">Saved presets</option>{presets.map((preset) => <option key={preset.name} value={preset.name}>{preset.name}</option>)}</select>}
                {showAdvancedFilters && <div className="advanced-filter-grid">
                  <label>Venue<input value={filters.venue} onChange={(event) => setFilter("venue", event.target.value)} placeholder="Any venue" /></label>
                  <label>Side<select value={filters.side} onChange={(event) => setFilter("side", event.target.value)}><option value="all">Any side</option><option value="buy">Buy</option><option value="sell">Sell</option><option value="mixed">Mixed</option></select></label>
                  <label>Min notional<input type="number" min="0" value={filters.min_notional} onChange={(event) => setFilter("min_notional", event.target.value)} /></label>
                  <label>Max notional<input type="number" min="0" value={filters.max_notional} onChange={(event) => setFilter("max_notional", event.target.value)} /></label>
                  <label>Min duration (min)<input type="number" min="0" value={filters.min_duration} onChange={(event) => setFilter("min_duration", event.target.value)} /></label>
                  <label>Max duration (min)<input type="number" min="0" value={filters.max_duration} onChange={(event) => setFilter("max_duration", event.target.value)} /></label>
                  <label>Min participation (%)<input type="number" min="0" value={filters.min_participation_pct} onChange={(event) => setFilter("min_participation_pct", event.target.value)} /></label>
                  <label>Max participation (%)<input type="number" min="0" value={filters.max_participation_pct} onChange={(event) => setFilter("max_participation_pct", event.target.value)} /></label>
                  <label>Min cost (bps)<input type="number" value={filters.min_cost_bps} onChange={(event) => setFilter("min_cost_bps", event.target.value)} /></label>
                  <label>Max cost (bps)<input type="number" value={filters.max_cost_bps} onChange={(event) => setFilter("max_cost_bps", event.target.value)} /></label>
                  <label>Benchmark<select value={filters.benchmark_type} onChange={(event) => setFilter("benchmark_type", event.target.value)}><option value="any">Any benchmark</option><option value="inclusive">Inclusive</option><option value="ex_twap">Ex-TWAP</option></select></label>
                  <label>Coverage<select value={filters.coverage} onChange={(event) => setFilter("coverage", event.target.value)}><option value="any">Any coverage</option><option value="complete">Complete</option><option value="partial">Partial</option><option value="unavailable">Unavailable</option></select></label>
                  <div className="preset-save"><input aria-label="Filter preset name" maxLength={40} placeholder="Preset name" value={presetName} onChange={(event) => setPresetName(event.target.value)} /><button type="button" className="outline-button" disabled={!presetName.trim()} onClick={() => { const name = presetName.trim(); const next = [...presets.filter((item) => item.name !== name), { name, filters }].slice(-12); setPresets(next); localStorage.setItem(FILTER_PRESETS_KEY, JSON.stringify(next)); setPresetName(""); }}>Save preset</button></div>
                </div>}
              </section>
              {error && (
                <div className="inline-alert" role="status">
                  <span className="alert-icon">
                    <Database size={15} />
                  </span>
                  <span>
                    <strong>Analytical API unavailable</strong> Start the local
                    API to load ingested coverage and execution summaries.
                  </span>
                  <code>cargo run -p execution-api</code>
                </div>
              )}
              {isMarkets ? (
                <MarketIntelligencePanel
                  rows={marketPage.data ?? []}
                  executions={data?.executions ?? []}
                  loading={marketPage.isPending}
                  error={marketPage.isError}
                  benchmarkType={filters.benchmark_type}
                />
              ) : (
                <>
                  <section
                    className="kpi-grid"
                    aria-label="Execution performance indicators"
                  >
                    <Kpi
                      title="RECONSTRUCTED ORDERS"
                      value={hasData ? fmt(data?.stats.total_orders, 0) : "—"}
                      note={
                        hasData
                          ? "complete local parent-order table"
                          : "requires ingested TWAP fills"
                      }
                      icon={<Layers3 size={16} />}
                    />
                    <Kpi
                      title={filters.benchmark_type === "inclusive" ? "MEDIAN INCLUSIVE COST" : "MEDIAN EX-TWAP COST"}
                      value={
                        data?.stats.median_cost_bps == null
                          ? "—"
                          : `${fmt(data.stats.median_cost_bps, 4)} bps`
                      }
                      note={
                        data?.stats.benchmarked_orders
                          ? `${fmt(data.stats.benchmarked_orders, 0)} valid ${filters.benchmark_type === "inclusive" ? "inclusive" : "ex-TWAP"} benchmarks; ${fmt(data.stats.partial_benchmark_orders, 0)} partial windows excluded`
                          : "requires matching perpetual fills"
                      }
                      icon={<Activity size={16} />}
                    />
                    <Kpi
                      title="BENCHMARK COVERAGE"
                      value={
                        data?.stats.total_orders
                          ? `${fmt((data.stats.benchmarked_orders / data.stats.total_orders) * 100, 1)}%`
                          : "—"
                      }
                      note={
                        data?.stats.total_orders
                          ? `${fmt(data.stats.benchmarked_orders, 0)} of ${fmt(data.stats.total_orders, 0)} valid · ${fmt(data.stats.partial_benchmark_orders, 0)} partial excluded`
                          : "no local execution records"
                      }
                      icon={<BarChart3 size={16} />}
                    />
                    <Kpi
                      title="SOURCE TWAP FILL ROWS"
                      value={hasData ? fmt(covered, 0) : "—"}
                      note={
                        hasData
                          ? "verified local Parquet row count"
                          : "no local partitions found"
                      }
                      icon={<ShieldCheck size={16} />}
                    />
                  </section>
                  <section className="analysis-grid">
                    <div className="panel performance-panel">
                      <div className="panel-heading">
                        <div>
                          <div className="panel-title">
                            Execution cost over time
                          </div>
                          <div className="panel-subtitle">
                            {filters.benchmark_type === "inclusive" ? "Side-adjusted cost vs. inclusive market VWAP" : "Side-adjusted cost vs. matched-fill-excluded market VWAP"} · bps
                          </div>
                        </div>
                        <span className="chart-status">
                          {data?.cost_series.length
                            ? "DAILY EXECUTION RESULTS"
                            : "BENCHMARK SERIES REQUIRED"}
                        </span>
                      </div>
                      {data?.cost_series.length ? (
                        <div className="chart-plot">
                          <ShortfallChart points={data.cost_series} />
                        </div>
                      ) : (
                        <div className="chart-empty">
                          <div
                            className="chart-illustration"
                            aria-hidden="true"
                          >
                            <div className="chart-gridlines">
                              <i />
                              <i />
                              <i />
                              <i />
                            </div>
                          </div>
                          <div className="empty-title">
                            {hasData
                              ? "No benchmark series available"
                              : "Waiting for benchmark data"}
                          </div>
                          <p>
                            {hasData
                              ? "Import matching perpetual fills to calculate market VWAP and execution cost."
                              : "Ingest TWAP fills and a matching market trade tape. No example values are shown."}
                          </p>
                          <Link className="text-action" href="/data">
                            Check data requirements <ArrowUpRight size={14} />
                          </Link>
                        </div>
                      )}
                      <div className="chart-legend">
                        {data?.cost_series.length ? (
                          <>
                            <span>
                              <i className="legend-dot cyan" />
                              Daily median
                            </span>
                            <span>
                              <i className="legend-dot muted-dot" />
                              75th percentile
                            </span>
                          </>
                        ) : (
                          <span>No historical benchmark results loaded</span>
                        )}
                        <span className="chart-unit">BASIS POINTS</span>
                      </div>
                    </div>
                    <div className="panel market-panel">
                      <div className="panel-heading">
                        <div>
                          <div className="panel-title">Order mix by venue</div>
                          <div className="panel-subtitle">
                            Share of reconstructed parent orders
                          </div>
                        </div>
                      </div>
                      <div className="distribution-empty">
                        <div
                          aria-hidden="true"
                          className="ring-placeholder"
                          style={
                            venueGradient
                              ? {
                                  background: venueGradient,
                                  border: 0,
                                  boxShadow: "none",
                                }
                              : undefined
                          }
                        >
                          <div className="ring-center">
                            <span>
                              {venueGroups.total
                                ? fmt(venueGroups.total, 0)
                                : "—"}
                            </span>
                            <small>ORDERS</small>
                          </div>
                        </div>
                        <div className="distribution-copy">
                          <strong>
                            {venueGroups.total
                              ? "Reconstructed order coverage"
                              : "No venue breakdown yet"}
                          </strong>
                          <p>
                            {venueGroups.total
                              ? "Counts reflect the selected market, date range, and search filters."
                              : "Venue counts appear from the materialized parent-order table."}
                          </p>
                        </div>
                      </div>
                      <div className="venue-rows">
                        {venueGroups.entries.length ? (
                          venueGroups.entries.map((venue, i) => (
                            <div key={venue.label}>
                              <span>
                                <i
                                  className={`venue-dot ${i ? "venue-alt" : ""}`}
                                />
                                {venue.label}
                              </span>
                              <span className="dim">
                                {fmt(venue.count, 0)}{" "}
                                <small>
                                  (
                                  {fmt(
                                    (venue.count / venueGroups.total) * 100,
                                    1,
                                  )}
                                  %)
                                </small>
                              </span>
                            </div>
                          ))
                        ) : (
                          <div>
                            <span>
                              <i className="venue-dot" />
                              No matching orders
                            </span>
                            <span className="dim">—</span>
                          </div>
                        )}
                      </div>
                    </div>
                  </section>
                  {pathname === "/" && (
                    <OverviewChartSuite
                      executions={data?.executions ?? []}
                      markets={marketPage.data ?? []}
                    />
                  )}
                  {isExplorer ? (
                    <ExecutionExplorer
                      rows={rows}
                      total={executionPage.data?.total ?? 0}
                      offset={listOffset}
                      pageSize={listPageSize}
                      loading={executionPage.isPending}
                      onOffsetChange={setListOffset}
                      onPageSizeChange={(size) => {
                        setListOffset(0);
                        setListPageSize(size);
                      }}
                    />
                  ) : <section className="panel executions-panel">
                    <div className="panel-heading table-heading">
                      <div>
                        <div className="panel-title">
                          {isExplorer
                            ? "Execution blotter"
                            : "Recent executions"}
                        </div>
                        <div className="panel-subtitle">
                          Reconstructed parent orders · sorted by latest fill
                        </div>
                      </div>
                      {!isExplorer && (
                        <Link href="/executions" className="outline-button">
                          Explore executions <ArrowUpRight size={14} />
                        </Link>
                      )}
                    </div>
                    <div className="table-wrap" tabIndex={0} role="region" aria-label="Scrollable data table">
                      <table>
                        <thead>
                          <tr>
                            <th scope="col">MARKET / VENUE</th>
                            <th scope="col">SIDE</th>
                            <th scope="col">EXECUTION WINDOW</th>
                            <th scope="col" className="numeric">
                              FILLS
                            </th>
                            <th scope="col" className="numeric">
                              EXECUTION VWAP
                            </th>
                            <th scope="col" className="numeric">
                              EX-TWAP COST
                            </th>
                            <th scope="col" aria-label="Open" />
                          </tr>
                        </thead>
                        <tbody>
                          {(isExplorer ? rows : rows.slice(0, 8)).map(
                            (r, i) => (
                              <tr key={r.execution_id}>
                                <td>
                                  <div className="market-cell">
                                    <span className="market-symbol">
                                      {r.market.slice(0, 3)}
                                    </span>
                                    <span>
                                      <strong>{r.market}</strong>
                                      <small>{r.venue}</small>
                                    </span>
                                  </div>
                                </td>
                                <td>
                                  <span className={`side-badge ${r.side}`}>
                                    {r.side === "buy" ? (
                                      <ArrowUpRight size={12} />
                                    ) : (
                                      <ArrowDownRight size={12} />
                                    )}{" "}
                                    {r.side}
                                  </span>
                                </td>
                                <td>
                                  <strong className="time-primary">
                                    {new Date(r.start).toLocaleString()}
                                  </strong>
                                  <small className="time-secondary">
                                    {new Date(r.end).toLocaleTimeString()}
                                  </small>
                                </td>
                                <td className="numeric">
                                  {fmt(r.fill_count, 0)}
                                </td>
                                <td className="numeric">
                                  {fmt(r.execution_vwap, 10)}
                                </td>
                                <td
                                  className={`numeric ${isPositiveDecimal(r.gross_cost_bps_ex_twap) ? "cost-negative" : "cost-positive"}`}
                                >
                                  {r.gross_cost_bps_ex_twap == null
                                    ? "—"
                                    : `${fmt(r.gross_cost_bps_ex_twap, 4)} bps`}
                                </td>
                                <td>
                                  <Link
                                    href={`/executions/${encodeURIComponent(r.execution_id)}`}
                                    className="row-open"
                                    aria-label={`Open ${r.market} execution ${i + 1}`}
                                  >
                                    <ArrowUpRight size={15} />
                                  </Link>
                                </td>
                              </tr>
                            ),
                          )}
                        </tbody>
                      </table>
                      {rows.length === 0 && (
                        <div className="table-empty">
                          <div className="table-empty-icon">
                            <Database size={18} />
                          </div>
                          <strong>
                            {hasData
                              ? "No executions match these filters"
                              : "No reconstructed executions available"}
                          </strong>
                          <p>
                            {hasData
                              ? "Change the market or search query to see matching orders."
                              : "The table fills from validated local analytical data. Ingested record counts alone are not execution analytics."}
                          </p>
                        </div>
                      )}
                    </div>
                    <div className="table-footer">
                      <span>
                        Showing{" "}
                        <strong>
                          {isExplorer ? rows.length : Math.min(rows.length, 8)}
                        </strong>{" "}
                        of{" "}
                        <strong>
                          {fmt(
                            isExplorer
                              ? executionPage.data?.total
                              : rows.length,
                            0,
                          )}
                        </strong>{" "}
                        matching orders
                      </span>
                      {isExplorer ? (
                        <div className="pagination-controls">
                          <button
                            className="filter-button"
                            disabled={
                              listOffset === 0 || executionPage.isPending
                            }
                            onClick={() =>
                              setListOffset(Math.max(0, listOffset - 25))
                            }
                            aria-label="Previous executions"
                          >
                            <ChevronLeft size={15} />
                          </button>
                          <span>
                            {executionPage.data
                              ? `${Math.floor(listOffset / 25) + 1} / ${Math.max(1, Math.ceil(executionPage.data.total / 25))}`
                              : "—"}
                          </span>
                          <button
                            className="filter-button"
                            disabled={
                              !executionPage.data ||
                              listOffset + 25 >= executionPage.data.total ||
                              executionPage.isPending
                            }
                            onClick={() => setListOffset(listOffset + 25)}
                            aria-label="Next executions"
                          >
                            <ChevronRight size={15} />
                          </button>
                        </div>
                      ) : (
                        <span>
                          Values displayed in source quote units{" "}
                          <span className="footer-sep">·</span> UTC
                        </span>
                      )}
                    </div>
                  </section>}
                  <footer className="page-footer">
                    <span>
                      <ShieldCheck size={14} /> Financial metrics use decimal
                      source precision
                    </span>
                    <span>
                      Historical analysis only{" "}
                      <span className="footer-sep">·</span> No order placement
                    </span>
                  </footer>
                </>
              )}
            </>
          )}
        </div>
      </main>
      {paletteOpen && <div className="palette-backdrop" onMouseDown={(event) => { if (event.target === event.currentTarget) setPaletteOpen(false); }}>
        <section className="command-palette" role="dialog" aria-modal="true" aria-label="Command palette">
          <div className="palette-search"><Search size={16} /><input autoFocus value={paletteQuery} onChange={(event) => setPaletteQuery(event.target.value)} placeholder="Search pages and actions…" aria-label="Search commands" /><kbd>ESC</kbd></div>
          <div className="palette-items">
            {nav.filter((item) => item.label.toLowerCase().includes(paletteQuery.toLowerCase())).map(({ label, href, icon: Icon }) => <Link key={href} href={href} onClick={() => { setPaletteOpen(false); setPaletteQuery(""); }}><Icon size={16} />{label}<span>Go to page</span></Link>)}
            {[{ label: "Reset all filters", action: () => setFilters(DEFAULT_FILTERS) }, { label: `${theme === "dark" ? "Use light" : "Use dark"} theme`, action: () => setTheme(theme === "dark" ? "light" : "dark") }, { label: "Show advanced filters", action: () => setShowAdvancedFilters(true) }].filter((item) => item.label.toLowerCase().includes(paletteQuery.toLowerCase())).map((item) => <button key={item.label} type="button" onClick={() => { item.action(); setPaletteOpen(false); setPaletteQuery(""); }}><Command size={16} />{item.label}<span>Action</span></button>)}
          </div>
        </section>
      </div>}
    </div>
  );
}

function MarketIntelligencePanel({
  rows,
  executions,
  loading,
  error,
  benchmarkType,
}: {
  rows: MarketPerformance[];
  executions: ExecutionSummary[];
  loading: boolean;
  error: boolean;
  benchmarkType: string;
}) {
  const duration = (value: string | null) => {
    if (value == null) return "—";
    const minutes = Number(value) / 60_000;
    if (!Number.isFinite(minutes)) return "—";
    return minutes < 60
      ? `${minutes.toFixed(1)} min`
      : `${(minutes / 60).toFixed(1)} hr`;
  };
  return (
    <>
      <MarketChartSuite executions={executions} markets={rows} />
      {error && (
        <div className="inline-alert" role="alert">
          <span className="alert-icon">
            <Database size={15} />
          </span>
          <span>
            <strong>Market analytics unavailable</strong> The local execution
            table could not be queried.
          </span>
        </div>
      )}
      <section className="panel executions-panel market-leaderboard">
        <div className="panel-heading table-heading">
          <div>
            <div className="panel-title">Market execution leaderboard</div>
            <div className="panel-subtitle">
              Market, venue, and quote currency remain separate · sorted by
              executed notional
            </div>
          </div>
          <span className="chart-status">
            {rows.length
              ? `${rows.length} MARKET COHORTS`
              : "NO MARKET RESULTS"}
          </span>
        </div>
        <div className="table-wrap" tabIndex={0} role="region" aria-label="Scrollable data table">
          <table>
            <thead>
              <tr>
                <th scope="col">MARKET / VENUE</th>
                <th scope="col">QUOTE</th>
                <th scope="col" className="numeric">
                  EXECUTIONS
                </th>
                <th scope="col" className="numeric">
                  BENCHMARKED
                </th>
                <th scope="col" className="numeric">
                  EXECUTED NOTIONAL
                </th>
                <th scope="col" className="numeric">
                  {benchmarkType === "inclusive" ? "MEDIAN INCLUSIVE COST" : "MEDIAN EX-TWAP COST"}
                </th>
                <th scope="col" className="numeric">
                  WEIGHTED COST
                </th>
                <th scope="col" className="numeric">
                  FAVORABLE RATE
                </th>
                <th scope="col" className="numeric">
                  MEDIAN DURATION
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={`${row.market}:${row.venue}:${row.quote_symbol}`}>
                  <td>
                    <div className="market-cell">
                      <span className="market-symbol">
                        {row.market.slice(0, 3)}
                      </span>
                      <span>
                        <Link href={`/markets/${encodeURIComponent(row.market)}`}><strong>{row.market}</strong></Link>
                        <small>{row.venue}</small>
                      </span>
                    </div>
                  </td>
                  <td>{row.quote_symbol}</td>
                  <td className="numeric">{fmt(row.execution_count, 0)}</td>
                  <td className="numeric">
                    {fmt(row.benchmarked_execution_count, 0)}
                  </td>
                  <td className="numeric">
                    {fmt(row.executed_notional, 2)} {row.quote_symbol}
                  </td>
                  <td
                    className={`numeric ${isPositiveDecimal(row.median_cost_bps) ? "cost-negative" : "cost-positive"}`}
                  >
                    {row.median_cost_bps == null
                      ? "—"
                      : `${fmt(row.median_cost_bps, 3)} bps`}
                  </td>
                  <td
                    className={`numeric ${isPositiveDecimal(row.notional_weighted_cost_bps) ? "cost-negative" : "cost-positive"}`}
                  >
                    {row.notional_weighted_cost_bps == null
                      ? "—"
                      : `${fmt(row.notional_weighted_cost_bps, 3)} bps`}
                  </td>
                  <td className="numeric">
                    {row.favorable_execution_rate_pct == null
                      ? "—"
                      : `${fmt(row.favorable_execution_rate_pct, 1)}%`}
                  </td>
                  <td className="numeric">
                    {duration(row.median_observed_duration_ms)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {loading && (
            <div className="table-empty" role="status">
              <strong>Loading market execution aggregates…</strong>
            </div>
          )}
          {!loading && !error && rows.length === 0 && (
            <div className="table-empty">
              <div className="table-empty-icon">
                <Database size={18} />
              </div>
              <strong>No market cohorts match these filters</strong>
              <p>
                Market-level summaries appear when reconstructed executions
                match the selected filters.
              </p>
            </div>
          )}
        </div>
        <div className="table-footer">
          <span>
            Cost fields use only complete observed-window benchmarks with
            matched TWAP trade IDs excluded.
          </span>
          <span>
            {rows
              .reduce((n, row) => n + row.benchmarked_execution_count, 0)
              .toLocaleString()}{" "}
            benchmarked executions in this result
          </span>
        </div>
      </section>
    </>
  );
}

function Kpi({
  title,
  value,
  note,
  icon,
}: {
  title: string;
  value: string;
  note: string;
  icon: React.ReactNode;
}) {
  return (
    <article className="panel kpi">
      <div className="kpi-top">
        <span>{title}</span>
        <i>{icon}</i>
      </div>
      <strong className="kpi-value">{value}</strong>
      <span className="kpi-note">{note}</span>
    </article>
  );
}

function ExecutionReport({
  execution,
  detail,
  executionId,
  loading,
}: {
  execution: ExecutionSummary | null;
  detail: ExecutionDetail | null;
  executionId: string;
  loading: boolean;
}) {
  const [selectedFill, setSelectedFill] = useState<string | null>(null);
  const [fillOffset, setFillOffset] = useState(0);
  const selectFill = (id: string) => {
    setSelectedFill(id);
    const index = detail?.fills.findIndex((fill, fillIndex) => (fill.trade_id ?? fill.child_order_id ?? `${fill.timestamp}-${fillIndex}`) === id) ?? -1;
    if (index >= 0) setFillOffset(Math.floor(index / 100) * 100);
  };
  if (loading)
    return (
      <div className="panel report-empty" role="status">
        Loading the selected parent-order record…
      </div>
    );
  if (!execution)
    return (
      <div className="panel report-empty">
        <div className="table-empty-icon">
          <FileSearch2 size={18} />
        </div>
        <strong>Execution record not found</strong>
        <p>
          This ID is outside the loaded analytical result set, or local
          execution data has not been materialized.
        </p>
        <Link href="/executions" className="text-action">
          Return to execution explorer <ArrowUpRight size={14} />
        </Link>
      </div>
    );
  const duration = Math.max(
    0,
    Date.parse(execution.end) - Date.parse(execution.start),
  );
  const elapsed =
    duration < 60_000
      ? `${(duration / 1000).toFixed(1)} sec`
      : `${(duration / 60_000).toFixed(1)} min`;
  return (
    <div className="report-layout">
      <div className="report-toolbar">
        <Link href="/executions" className="text-action">
          ← Back to executions
        </Link>
        <span className="report-id">
          PARENT ID <code>{execution.execution_id}</code>
        </span>
        <button type="button" className="outline-button report-print" onClick={() => window.print()}><Printer size={14}/> Print report</button>
      </div>
      <section className="panel report-overview">
        <div className="report-title">
          <div className="market-symbol report-market">
            {execution.market.slice(0, 3)}
          </div>
          <div>
            <div className="eyebrow">
              {execution.venue.toUpperCase()}{" "}
              <span className="eyebrow-dot">·</span> PERPETUAL
            </div>
            <h2>
              {execution.market}{" "}
              <span className={`side-badge ${execution.side}`}>
                {execution.side}
              </span>
            </h2>
            <p>
              Account <code>{execution.address}</code>
            </p>
          </div>
        </div>
        <span className="report-observed">OBSERVED EXECUTION</span>
      </section>
      <section
        className="report-metrics"
        aria-label="Execution summary metrics"
      >
        <Kpi
          title="EXECUTION VWAP"
          value={fmt(execution.execution_vwap, 10)}
          note={execution.quote_symbol}
          icon={<Activity size={16} />}
        />
        <Kpi
          title="EXECUTED SIZE"
          value={fmt(execution.executed_size, 10)}
          note={`${execution.market} contracts`}
          icon={<BarChart3 size={16} />}
        />
        <Kpi
          title="OBSERVED DURATION"
          value={elapsed}
          note={`${fmt(execution.fill_count, 0)} source fills`}
          icon={<Layers3 size={16} />}
        />
        <Kpi
          title="RECORDED FEES"
          value={
            execution.fees_quote == null ? "—" : fmt(execution.fees_quote, 10)
          }
          note={
            execution.fees_quote == null
              ? "fee token or fee value incomplete"
              : execution.quote_symbol
          }
          icon={<ShieldCheck size={16} />}
        />
      </section>
      <ExecutionReportCharts
        execution={execution}
        detail={detail}
        selectedFill={selectedFill}
        onSelectFill={selectFill}
      />
      <section className="report-grid">
        <div className="panel report-benchmark">
          <div className="panel-heading">
            <div>
              <div className="panel-title">Market benchmark</div>
              <div className="panel-subtitle">
                Perpetual trade tape · crossed fills only
              </div>
            </div>
          </div>
          <div className="benchmark-list">
            <div>
              <span>Execution VWAP</span>
              <strong>
                {fmt(execution.execution_vwap, 10)}{" "}
                <small>{execution.quote_symbol}</small>
              </strong>
            </div>
            <div>
              <span>Inclusive market VWAP</span>
              <strong>
                {execution.market_vwap == null
                  ? "Unavailable"
                  : `${fmt(execution.market_vwap, 10)} ${execution.quote_symbol}`}
              </strong>
            </div>
            <div>
              <span>Market VWAP excluding matched TWAP trades</span>
              <strong>
                {execution.market_vwap_ex_twap == null
                  ? "Unavailable"
                  : `${fmt(execution.market_vwap_ex_twap, 10)} ${execution.quote_symbol}`}
              </strong>
            </div>
            <div>
              <span>Inclusive side-adjusted cost</span>
              <strong>
                {execution.gross_cost_bps == null
                  ? "Unavailable"
                  : `${fmt(execution.gross_cost_bps, 6)} bps`}
              </strong>
            </div>
            <div>
              <span>Matched-trade-excluded cost</span>
              <strong>
                {execution.gross_cost_bps_ex_twap == null
                  ? "Unavailable"
                  : `${fmt(execution.gross_cost_bps_ex_twap, 6)} bps`}
              </strong>
            </div>
            <div>
              <span>Trade-ID match coverage</span>
              <strong>
                {execution.trade_id_match_coverage_pct == null
                  ? "Unavailable"
                  : `${fmt(execution.trade_id_match_coverage_pct, 2)}%`}
              </strong>
            </div>
            <div>
              <span>Market tape window coverage</span>
              <strong>{execution.benchmark_coverage_status}</strong>
            </div>
            <div>
              <span>Market participation</span>
              <strong>
                {execution.participation_pct == null
                  ? "Unavailable"
                  : `${fmt(execution.participation_pct, 4)}%`}
              </strong>
            </div>
          </div>
          <div className="benchmark-note">
            {execution.market_vwap == null
              ? "No matching canonical market trades were found in the observed execution window. No benchmark price is inferred."
              : execution.market_vwap_ex_twap == null
                ? "Every canonical market trade in the observed window matched a TWAP trade ID, so an exclusion-based reference is unavailable."
                : `The inclusive reference uses canonical crossed trades. The exclusion-based reference removes TWAP-associated trade IDs; ${fmt(execution.trade_id_match_coverage_pct, 2)}% of canonical trades matched.`}
          </div>
        </div>
        <div className="panel report-timing">
          <div className="panel-heading">
            <div>
              <div className="panel-title">Observed execution window</div>
              <div className="panel-subtitle">UTC source timestamps</div>
            </div>
          </div>
          <div className="timeline">
            <div className="timeline-event">
              <span className="timeline-dot" />
              <div>
                <small>FIRST OBSERVED FILL</small>
                <strong>
                  {new Date(execution.start).toLocaleString("en-GB", {
                    timeZone: "UTC",
                    dateStyle: "medium",
                    timeStyle: "medium",
                  })}
                </strong>
              </div>
            </div>
            <div className="timeline-line" />
            <div className="timeline-event">
              <span className="timeline-dot last" />
              <div>
                <small>LAST OBSERVED FILL</small>
                <strong>
                  {new Date(execution.end).toLocaleString("en-GB", {
                    timeZone: "UTC",
                    dateStyle: "medium",
                    timeStyle: "medium",
                  })}
                </strong>
              </div>
            </div>
          </div>
        </div>
      </section>
      <section className="panel report-fills">
        <div className="panel-heading">
          <div>
            <div className="panel-title">Child fill detail</div>
            <div className="panel-subtitle">
              Source fills for this reconstructed parent · timestamps shown in
              UTC.
            </div>
          </div>
        </div>
        <ChildFillTable executionId={executionId} execution={execution} initialDetail={detail} offset={fillOffset} onOffsetChange={setFillOffset} selectedFill={selectedFill} onSelectFill={selectFill} />
      </section>
    </div>
  );
}

function ChildFillTable({ executionId, execution, initialDetail, offset, onOffsetChange, selectedFill, onSelectFill }: { executionId: string; execution: ExecutionSummary; initialDetail: ExecutionDetail | null; offset: number; onOffsetChange: (offset: number) => void; selectedFill: string | null; onSelectFill: (id: string) => void }) {
  const pageSize = 100;
  const fills = useQuery({
    queryKey: ["execution-fills", executionId, offset],
    queryFn: async ({ signal }) => {
      const params = new URLSearchParams({
        offset: String(offset),
        limit: String(pageSize),
      });
      const response = await fetch(
        `/api/v1/executions/${encodeURIComponent(executionId)}?${params}&include_analysis=false`,
        { signal, cache: "no-store" },
      );
      if (!response.ok) throw new Error("Unable to load source fills");
      return (await response.json()) as ExecutionDetail;
    },
    initialData: offset === 0 && initialDetail ? { ...initialDetail, fills: initialDetail.fills.slice(0, pageSize), limit: pageSize } : undefined,
    staleTime: 30_000,
  });
  const detail = fills.data;
  return (
    <>
      {fills.isError && (
        <div className="table-empty" role="alert">
          <strong>Child fills unavailable</strong>
          <p>
            The parent execution is available, but its source fill partition
            could not be read.
          </p>
        </div>
      )}
      {!fills.isError && (
        <div className="table-wrap" tabIndex={0} role="region" aria-label="Scrollable data table">
          <table>
            <thead>
              <tr>
                <th scope="col">TIMESTAMP · UTC</th>
                <th scope="col">SIDE</th>
                <th scope="col" className="numeric">
                  PRICE
                </th>
                <th scope="col" className="numeric">
                  QUANTITY
                </th>
                <th scope="col" className="numeric">
                  NOTIONAL
                </th>
                <th scope="col">MAKER / TAKER</th>
                <th scope="col" className="numeric">CUMULATIVE SIZE</th>
                <th scope="col" className="numeric">CUMULATIVE VWAP</th>
                <th scope="col" className="numeric">BENCHMARK DEVIATION</th>
                <th scope="col" className="numeric">FEE</th>
                <th scope="col">CHILD ORDER / TRADE</th>
              </tr>
            </thead>
            <tbody>
              {(detail?.fills ?? []).map((fill: ChildFill, index: number) => {
                const fillKey = fill.trade_id ?? fill.child_order_id ?? `${fill.timestamp}-${index}`;
                const benchmark = Number(execution.market_vwap_ex_twap ?? execution.market_vwap);
                const price = Number(fill.price);
                const deviation = execution.side !== "mixed" && Number.isFinite(benchmark) && benchmark > 0 && Number.isFinite(price)
                  ? (price - benchmark) / benchmark * (execution.side === "sell" ? -1 : 1) * 10_000
                  : null;
                return <tr key={fillKey} className={selectedFill === fillKey ? "fill-row-selected" : "fill-row-selectable"} aria-selected={selectedFill === fillKey} tabIndex={0} onKeyDown={(event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); onSelectFill(fillKey); } }} onClick={() => onSelectFill(fillKey)}>
                  <td>
                    <time dateTime={fill.timestamp}>
                      {new Date(fill.timestamp).toLocaleString("en-GB", {
                        timeZone: "UTC",
                      })}
                    </time>
                  </td>
                  <td>
                    <span className={`side-badge ${fill.side}`}>
                      {fill.side}
                    </span>
                  </td>
                  <td className="numeric">{fmt(fill.price, 10)}</td>
                  <td className="numeric">{fmt(fill.quantity, 10)}</td>
                  <td className="numeric">{fmt(fill.notional, 10)}</td>
                  <td>{fill.maker_taker ?? "Unavailable"}</td>
                  <td className="numeric">{fmt(fill.cumulative_size, 10)} <small>({fmt(fill.cumulative_pct, 2)}%)</small></td>
                  <td className="numeric">{fmt(fill.cumulative_vwap, 10)}</td>
                  <td className="numeric">{deviation == null ? "Unavailable" : `${fmt(deviation, 4)} bps`}</td>
                  <td className="numeric">
                    {fill.fee == null
                      ? "—"
                      : `${fmt(fill.fee, 10)} ${fill.fee_currency ?? ""}`}
                  </td>
                  <td>
                    <code className="fill-identifiers">
                      {fill.child_order_id ?? "—"} / {fill.trade_id ?? "—"} / {fill.transaction_hash ?? "—"}
                    </code>
                  </td>
                </tr>;
              })}
            </tbody>
          </table>
          {detail?.fills.length === 0 && (
            <div className="table-empty">
              <strong>No source fills returned</strong>
              <p>Check the local TWAP partition for this execution.</p>
            </div>
          )}
        </div>
      )}
      <div className="table-footer">
        <span>
          {fills.isPending
            ? "Loading source fills…"
            : `Showing ${detail?.fills.length ?? 0} of ${fmt(detail?.fill_count, 0) ?? "0"} fills`}
        </span>
        <div className="pagination-controls">
          <button
            className="filter-button"
            disabled={offset === 0 || fills.isPending}
            onClick={() => onOffsetChange(Math.max(0, offset - pageSize))}
            aria-label="Previous fill page"
          >
            <ChevronLeft size={15} />
          </button>
          <span>
            {detail
              ? `${Math.floor(offset / pageSize) + 1} / ${Math.max(1, Math.ceil(detail.fill_count / pageSize))}`
              : "—"}
          </span>
          <button
            className="filter-button"
            disabled={
              !detail ||
              offset + pageSize >= detail.fill_count ||
              fills.isPending
            }
            onClick={() => onOffsetChange(offset + pageSize)}
            aria-label="Next fill page"
          >
            <ChevronRight size={15} />
          </button>
        </div>
      </div>
    </>
  );
}

function DataObservatory({
  data,
  loading,
  error,
}: {
  data: Overview | undefined;
  loading: boolean;
  error: boolean;
}) {
  const [copied, setCopied] = useState(false);
  const sources = [
    {
      key: "twap_fills",
      label: "TWAP fills",
      description: "Monthly parent-order child fills",
      command: "cargo run -p execution-cli -- ingest --profile starter",
    },
    {
      key: "fills_perp",
      label: "Perpetual fills",
      description: "Daily canonical market trade tape by venue",
      command:
        "cargo run -p execution-cli -- ingest --profile starter --dataset fills-perp --venue hyperliquid",
    },
  ];
  const coverage = data?.coverage ?? [];
  const files = coverage
    .flatMap((c) => c.files.map((f) => ({ ...f, dataset: c.dataset })))
    .sort((a, b) => a.path.localeCompare(b.path));
  const size = (n: number) => `${fmt(n / 1_048_576, 1)} MB`;
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1600);
    } catch {
      setCopied(false);
    }
  }
  return (
    <div className="data-workspace">
      {error && (
        <div className="inline-alert" role="status">
          <span className="alert-icon">
            <Database size={15} />
          </span>
          <span>
            <strong>Analytical API unavailable</strong> Start the local API to
            read data manifests.
          </span>
          <code>cargo run -p execution-api</code>
        </div>
      )}
      <section className="data-summary" aria-label="Source inventory">
        {sources.map((source) => {
          const item = coverage.find((c) => c.dataset === source.key);
          const fileCount = item?.file_count ?? 0;
          return (
            <article className="panel source-panel" key={source.key}>
              <div className="source-panel-head">
                <div>
                  <div className="panel-title">{source.label}</div>
                  <div className="panel-subtitle">{source.description}</div>
                </div>
                <span
                  className={`source-badge ${fileCount ? "source-badge-ready" : ""}`}
                >
                  {fileCount ? "LOCAL FILES" : "NOT IMPORTED"}
                </span>
              </div>
              <div className="source-stats">
                <div>
                  <small>PARTITIONS</small>
                  <strong>{fmt(fileCount, 0)}</strong>
                </div>
                <div>
                  <small>LOCAL STORAGE</small>
                  <strong>{size(item?.bytes ?? 0)}</strong>
                </div>
                <div>
                  <small>LAST INGESTED</small>
                  <strong>
                    {item?.last_ingested_at
                      ? new Date(item.last_ingested_at).toLocaleDateString()
                      : "—"}
                  </strong>
                </div>
              </div>
              <div className="source-revision">
                <span>Revision</span>
                <code>{item?.source_revision ?? "—"}</code>
              </div>
              <button
                className="copy-command"
                onClick={() => copy(source.command)}
              >
                <code>{source.command}</code>
                <span>{copied ? "Copied" : "Copy"}</span>
              </button>
            </article>
          );
        })}
      </section>
      <section className="panel data-processing">
        <div className="panel-heading">
          <div>
            <div className="panel-title">Processing state</div>
            <div className="panel-subtitle">
              A source file is not the same as a reconstructed execution or a
              benchmarked result.
            </div>
          </div>
        </div>
        <div className="processing-steps">
          <div
            className={`processing-step ${coverage.some((c) => c.dataset === "twap_fills" && c.file_count > 0) ? "step-done" : ""}`}
          >
            <span>01</span>
            <strong>Acquire source files</strong>
            <small>
              {coverage.reduce((n, c) => n + c.file_count, 0)} local
              partition(s)
            </small>
          </div>
          <div
            className={`processing-step ${data?.stats.total_orders ? "step-done" : ""}`}
          >
            <span>02</span>
            <strong>Normalize & reconstruct</strong>
            <small>
              {data?.stats.total_orders
                ? `${fmt(data.stats.total_orders, 0)} parent orders`
                : "not materialized"}
            </small>
          </div>
          <div
            className={`processing-step ${data?.stats.benchmarked_orders ? "step-done" : ""}`}
          >
            <span>03</span>
            <strong>Match market benchmarks</strong>
            <small>
              {data?.stats.benchmarked_orders
                ? `${fmt(data.stats.benchmarked_orders, 0)} benchmarked orders`
                : "requires matching tape"}
            </small>
          </div>
        </div>
        <div className="process-command">
          <div>
            <small>NORMALIZE AND BUILD LOCAL PARENT SUMMARIES</small>
            <code>
              cargo run -p execution-cli -- normalize --dataset twap-fills
              &amp;&amp; cargo run -p execution-cli -- reconstruct
            </code>
          </div>
          <button
            onClick={() =>
              copy(
                "cargo run -p execution-cli -- normalize --dataset twap-fills && cargo run -p execution-cli -- reconstruct",
              )
            }
          >
            {copied ? "Copied" : "Copy command"}
          </button>
        </div>
      </section>
      <section className="panel manifest-panel">
        <div className="panel-heading manifest-heading">
          <div>
            <div className="panel-title">Imported partitions</div>
            <div className="panel-subtitle">
              File size, pinned revision, and SHA-256 are taken from local
              manifests.
            </div>
          </div>
          <span className="manifest-count">{fmt(files.length, 0)} FILES</span>
        </div>
        <div className="table-wrap" tabIndex={0} role="region" aria-label="Scrollable data table">
          <table>
            <thead>
              <tr>
                <th scope="col">DATASET / SOURCE FILE</th>
                <th scope="col">REVISION</th>
                <th scope="col" className="numeric">
                  SIZE
                </th>
                <th scope="col">SHA-256</th>
                <th scope="col">RETRIEVED</th>
              </tr>
            </thead>
            <tbody>
              {files.map((file) => (
                <tr key={file.path}>
                  <td>
                    <div className="manifest-file">
                      <strong>{file.dataset}</strong>
                      <code>{file.path}</code>
                    </div>
                  </td>
                  <td>
                    <code className="manifest-revision">{file.revision}</code>
                  </td>
                  <td className="numeric">{size(file.size_bytes)}</td>
                  <td>
                    <code className="manifest-hash">
                      {file.sha256 || "Unavailable for local source"}
                    </code>
                  </td>
                  <td>
                    {file.retrieved_at
                      ? new Date(file.retrieved_at).toLocaleString()
                      : "—"}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {files.length === 0 && (
            <div className="table-empty">
              <div className="table-empty-icon">
                <Database size={18} />
              </div>
              <strong>
                {loading
                  ? "Reading local manifests"
                  : "No source partitions imported"}
              </strong>
              <p>
                {loading
                  ? "Local manifest inventory is loading."
                  : "Use a bounded starter profile or import local Parquet files to create a manifest."}
              </p>
            </div>
          )}
        </div>
      </section>
      <p className="data-note">
        <ShieldCheck size={14} /> No local files or execution statistics are
        synthesized. Dataset schema types were inspected from the remote Hugging
        Face preview and are documented separately.
      </p>
    </div>
  );
}
