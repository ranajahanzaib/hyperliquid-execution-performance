"use client";

import type { ExecutionSummary } from "@execution-intelligence/api-client";
import {
  columnResizingFeature,
  columnSizingFeature,
  columnVisibilityFeature,
  createSortedRowModel,
  rowSelectionFeature,
  rowSortingFeature,
  tableFeatures,
  useTable,
  type ColumnDef,
  type ColumnSizingState,
  type RowSelectionState,
  type SortingState,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowLeftRight, ArrowUp, ChevronLeft, ChevronRight, Columns3, Download, Eye, Save, X } from "lucide-react";
import Link from "next/link";
import { useCallback, useEffect, useRef, useState } from "react";
import { formatDecimal, isPositiveDecimal } from "@/lib/format";

const features = tableFeatures({
  columnResizingFeature,
  columnSizingFeature,
  columnVisibilityFeature,
  rowSelectionFeature,
  rowSortingFeature,
  sortedRowModel: createSortedRowModel(),
});

const columns: ColumnDef<typeof features, ExecutionSummary>[] = [
  {
    id: "select",
    header: "Compare",
    size: 82,
    minSize: 72,
    maxSize: 110,
    enableSorting: false,
    cell: ({ row }) => (
      <input
        type="checkbox"
        checked={row.getIsSelected()}
        aria-label={`Select ${row.original.market} order for comparison`}
        onChange={row.getToggleSelectedHandler()}
      />
    ),
  },
  {
    id: "market",
    accessorFn: (row) => row.market,
    header: "Market / venue",
    size: 210,
    minSize: 140,
    cell: ({ row }) => (
      <span className="explorer-market">
        <strong>{row.original.market}</strong>
        <small>{row.original.venue}</small>
      </span>
    ),
  },
  {
    id: "side",
    accessorFn: (row) => row.side,
    header: "Side",
    size: 100,
    minSize: 80,
  },
  {
    id: "start",
    accessorFn: (row) => Date.parse(row.start),
    header: "Start time (UTC)",
    size: 190,
    minSize: 150,
    cell: ({ row }) => new Date(row.original.start).toLocaleString("en-GB", { timeZone: "UTC" }),
  },
  {
    id: "fill_count",
    accessorFn: (row) => row.fill_count,
    header: "Fills",
    size: 80,
    minSize: 68,
  },
  {
    id: "executed_size",
    accessorFn: (row) => Number(row.executed_size),
    header: "Executed size",
    size: 140,
    minSize: 110,
    cell: ({ row }) => `${formatDecimal(row.original.executed_size, 6)} ${row.original.market}`,
  },
  {
    id: "execution_vwap",
    accessorFn: (row) => Number(row.execution_vwap),
    header: "Execution VWAP",
    size: 150,
    minSize: 120,
    cell: ({ row }) => formatDecimal(row.original.execution_vwap, 10),
  },
  {
    id: "gross_cost_bps_ex_twap",
    accessorFn: (row) => row.gross_cost_bps_ex_twap == null ? null : Number(row.gross_cost_bps_ex_twap),
    header: "Ex-TWAP cost",
    size: 140,
    minSize: 115,
    cell: ({ row }) => {
      const value = row.original.gross_cost_bps_ex_twap;
      return value == null ? "—" : `${formatDecimal(value, 4)} bps`;
    },
  },
  {
    id: "benchmark_coverage_status",
    accessorFn: (row) => row.benchmark_coverage_status,
    header: "Coverage",
    size: 125,
    minSize: 100,
    cell: ({ row }) => row.original.benchmark_coverage_status,
  },
];

type SavedView = {
  name: string;
  density: "comfortable" | "compact";
  columnVisibility: Record<string, boolean>;
  columnSizing: ColumnSizingState;
  sorting: SortingState;
};

type Props = {
  rows: ExecutionSummary[];
  total: number;
  offset: number;
  pageSize: number;
  loading: boolean;
  onOffsetChange: (offset: number) => void;
  onPageSizeChange: (size: number) => void;
};

const viewStorageKey = "execution-explorer-views-v1";

function csvValue(value: string | number | null) {
  let text = value == null ? "" : String(value);
  if (/^[=+\-@\t\r]/.test(text)) text = `'${text}`;
  return `"${text.replaceAll('"', '""')}"`;
}

function downloadCsv(rows: ExecutionSummary[]) {
  const fields: (keyof ExecutionSummary)[] = [
    "execution_id", "market", "venue", "side", "start", "end", "fill_count",
    "executed_size", "execution_vwap", "market_vwap_ex_twap", "gross_cost_bps_ex_twap",
    "all_in_cost_quote_ex_twap", "quote_symbol", "benchmark_coverage_status",
  ];
  const csv = [fields.join(","), ...rows.map((row) => fields.map((field) => csvValue(row[field] as string | number | null)).join(","))].join("\r\n");
  const url = URL.createObjectURL(new Blob([`\uFEFF${csv}`], { type: "text/csv;charset=utf-8" }));
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = `executions-page-${new Date().toISOString().slice(0, 10)}.csv`;
  anchor.click();
  URL.revokeObjectURL(url);
}

export function ExecutionExplorer({ rows, total, offset, pageSize, loading, onOffsetChange, onPageSizeChange }: Props) {
  const [selection, setSelection] = useState<RowSelectionState>({});
  const [selectedRecords, setSelectedRecords] = useState<Record<string, ExecutionSummary>>({});
  const [density, setDensity] = useState<"comfortable" | "compact">("comfortable");
  const [preview, setPreview] = useState<ExecutionSummary | null>(null);
  const [showColumns, setShowColumns] = useState(false);
  const [savedViews, setSavedViews] = useState<SavedView[]>([]);
  const [viewName, setViewName] = useState("");
  const scrollRef = useRef<HTMLDivElement>(null);
  const rowRefs = useRef(new Map<string, HTMLDivElement>());

  const table = useTable({
    key: "execution-explorer",
    features,
    columns,
    data: rows,
    getRowId: (row) => row.execution_id,
    enableColumnResizing: true,
    columnResizeMode: "onChange",
    state: { rowSelection: selection },
    onRowSelectionChange: (updater) => {
      const next = typeof updater === "function" ? updater(selection) : updater;
      setSelection(next);
      setSelectedRecords((records) => {
        const updated = { ...records };
        for (const row of rows) {
          if (next[row.execution_id]) updated[row.execution_id] = row;
          else delete updated[row.execution_id];
        }
        return updated;
      });
    },
  });

  const visibleRows = table.getRowModel().rows;
  const virtualizer = useVirtualizer({
    count: visibleRows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => density === "compact" ? 40 : 54,
    overscan: 8,
  });
  const selected = Object.keys(selection).filter((id) => selection[id]).map((id) => selectedRecords[id]).filter((row): row is ExecutionSummary => Boolean(row));
  const gridColumns = table.getVisibleLeafColumns().map((column) => `${column.getSize()}px`).join(" ");
  const firstPage = Math.floor(offset / pageSize) === 0;
  const lastPage = offset + pageSize >= total;

  const readSavedViews = useCallback(() => {
    try {
      const parsed = JSON.parse(localStorage.getItem(viewStorageKey) ?? "[]") as SavedView[];
      setSavedViews(Array.isArray(parsed) ? parsed : []);
    } catch {
      setSavedViews([]);
    }
  }, []);

  useEffect(() => {
    readSavedViews();
  }, [readSavedViews]);

  function saveView() {
    const name = viewName.trim();
    if (!name) return;
    const view: SavedView = {
      name,
      density,
      columnVisibility: table.state.columnVisibility ?? {},
      columnSizing: table.state.columnSizing ?? {},
      sorting: table.state.sorting ?? [],
    };
    const next = [...savedViews.filter((saved) => saved.name !== name), view].slice(-12);
    localStorage.setItem(viewStorageKey, JSON.stringify(next));
    setSavedViews(next);
    setViewName("");
  }

  function applySavedView(name: string) {
    const view = savedViews.find((saved) => saved.name === name);
    if (!view) return;
    setDensity(view.density);
    table.setColumnVisibility(view.columnVisibility ?? {});
    table.setColumnSizing(view.columnSizing ?? {});
    table.setSorting(view.sorting ?? []);
  }

  function toggleSelection(row: ExecutionSummary, checked: boolean) {
    setSelection((current) => {
      if (checked) return { ...current, [row.execution_id]: true };
      const next = { ...current };
      delete next[row.execution_id];
      return next;
    });
    setSelectedRecords((current) => {
      if (checked) return { ...current, [row.execution_id]: row };
      const next = { ...current };
      delete next[row.execution_id];
      return next;
    });
  }

  function handleRowKey(event: React.KeyboardEvent<HTMLDivElement>, rowIndex: number, row: ExecutionSummary) {
    if (event.target !== event.currentTarget) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const nextIndex = Math.max(0, Math.min(visibleRows.length - 1, rowIndex + (event.key === "ArrowDown" ? 1 : -1)));
      const nextId = visibleRows[nextIndex]?.id;
      if (nextId) rowRefs.current.get(nextId)?.focus();
    } else if (event.key === "Enter") {
      event.preventDefault();
      setPreview(row);
    } else if (event.key === " ") {
      event.preventDefault();
      toggleSelection(row, !Boolean(selection[row.execution_id]));
    }
  }

  const checkedColumns = table.getAllLeafColumns().filter((column) => column.getCanHide());

  return (
    <section className="panel explorer-panel" aria-label="Execution explorer">
      <div className="explorer-toolbar">
        <div className="explorer-toolbar-main">
          <div>
            <div className="panel-title">Execution blotter</div>
            <div className="panel-subtitle">{total.toLocaleString()} matching parent orders · select rows to compare</div>
          </div>
          <div className="explorer-toolbar-controls">
            <label className="explorer-control-label">Density
              <select value={density} onChange={(event) => setDensity(event.target.value as "comfortable" | "compact")}>
                <option value="comfortable">Comfortable</option>
                <option value="compact">Compact</option>
              </select>
            </label>
            <label className="explorer-control-label">Rows / page
              <select value={pageSize} onChange={(event) => onPageSizeChange(Number(event.target.value))}>
                {[25, 50, 100, 250].map((size) => <option value={size} key={size}>{size}</option>)}
              </select>
            </label>
            <div className="explorer-column-control">
              <button className="outline-button" type="button" onClick={() => setShowColumns((open) => !open)} aria-expanded={showColumns}>
                <Columns3 size={14} /> Columns
              </button>
              {showColumns && <div className="explorer-column-menu" aria-label="Column visibility">
                {checkedColumns.map((column) => <label key={column.id}>
                  <input type="checkbox" checked={column.getIsVisible()} onChange={column.getToggleVisibilityHandler()} />
                  {String(column.columnDef.header ?? column.id)}
                </label>)}
              </div>}
            </div>
            <button className="outline-button" type="button" onClick={() => downloadCsv(rows)} disabled={rows.length === 0}>
              <Download size={14} /> Export page
            </button>
          </div>
        </div>
        <div className="explorer-saved-views">
          <label htmlFor="saved-view">Saved views</label>
          <select id="saved-view" defaultValue="" onFocus={readSavedViews} onChange={(event) => applySavedView(event.target.value)}>
            <option value="">Choose a saved view</option>
            {savedViews.map((view) => <option key={view.name} value={view.name}>{view.name}</option>)}
          </select>
          <input aria-label="Saved view name" placeholder="Name this view" value={viewName} maxLength={40} onChange={(event) => setViewName(event.target.value)} />
          <button className="outline-button" type="button" onClick={saveView} disabled={!viewName.trim()}><Save size={14} /> Save view</button>
        </div>
        <p className="explorer-hint">Keyboard: ↑/↓ move · Enter preview · Space select for comparison · sorting applies to this page</p>
      </div>

      <div ref={scrollRef} className={`explorer-scroll density-${density}`} role="table" aria-label="Reconstructed TWAP executions" aria-rowcount={total + 1}>
        <div className="explorer-header" role="rowgroup">
          {table.getHeaderGroups().map((group) => <div className="explorer-grid-row explorer-header-row" role="row" key={group.id} style={{ gridTemplateColumns: gridColumns }}>
            {group.headers.map((header) => <div role="columnheader" className="explorer-header-cell" key={header.id} style={{ width: header.getSize() }}>
              {header.isPlaceholder ? null : <>
                <button className="explorer-sort" type="button" onClick={header.column.getToggleSortingHandler()} disabled={!header.column.getCanSort()}>
                  {String(header.column.columnDef.header ?? header.column.id)}
                  {header.column.getIsSorted() === "asc" ? <ArrowUp size={12} /> : header.column.getIsSorted() === "desc" ? <ArrowDown size={12} /> : null}
                </button>
                {header.column.getCanResize() && <button className="explorer-resize" type="button" aria-label={`Resize ${String(header.column.columnDef.header ?? header.column.id)} column`} onMouseDown={header.getResizeHandler()} onTouchStart={header.getResizeHandler()} />}
              </>}
            </div>)}
          </div>)}
        </div>
        {loading && rows.length === 0 ? <div className="explorer-empty">Loading executions…</div> : rows.length === 0 ? <div className="explorer-empty">No executions match the selected filters.</div> : <div className="explorer-virtual-body" role="rowgroup" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((item) => {
            const row = visibleRows[item.index];
            return <div
              key={row.id}
              ref={(node) => { if (node) rowRefs.current.set(row.id, node); else rowRefs.current.delete(row.id); }}
              className={`explorer-grid-row explorer-data-row ${selection[row.original.execution_id] ? "explorer-row-selected" : ""}`}
              role="row"
              aria-rowindex={offset + item.index + 2}
              aria-selected={Boolean(selection[row.original.execution_id])}
              tabIndex={0}
              onClick={() => setPreview(row.original)}
              onKeyDown={(event) => handleRowKey(event, item.index, row.original)}
              style={{ gridTemplateColumns: gridColumns, transform: `translateY(${item.start}px)` }}
            >
              {row.getVisibleCells().map((cell) => <div className="explorer-cell" role="cell" key={cell.id} style={{ width: cell.column.getSize() }} onClick={(event) => { if (cell.column.id === "select") event.stopPropagation(); }}>
                {cell.column.id === "select" ? <input type="checkbox" checked={row.getIsSelected()} aria-label={`Select ${row.original.market} order for comparison`} onChange={(event) => toggleSelection(row.original, event.target.checked)} /> : cell.column.id === "gross_cost_bps_ex_twap" ? <span className={isPositiveDecimal(row.original.gross_cost_bps_ex_twap) ? "cost-negative" : "cost-positive"}><table.FlexRender cell={cell} /></span> : <table.FlexRender cell={cell} />}
              </div>)}
            </div>;
          })}
        </div>}
      </div>

      <div className="table-footer explorer-footer">
        <span>Showing <strong>{rows.length ? offset + 1 : 0}–{offset + rows.length}</strong> of <strong>{total.toLocaleString()}</strong> matching orders</span>
        <div className="pagination-controls">
          <button className="filter-button" disabled={firstPage || loading} onClick={() => onOffsetChange(Math.max(0, offset - pageSize))} aria-label="Previous executions"><ChevronLeft size={15} /></button>
          <span>{total ? `${Math.floor(offset / pageSize) + 1} / ${Math.max(1, Math.ceil(total / pageSize))}` : "0 / 0"}</span>
          <button className="filter-button" disabled={lastPage || loading} onClick={() => onOffsetChange(offset + pageSize)} aria-label="Next executions"><ChevronRight size={15} /></button>
        </div>
      </div>

      {selected.length > 0 && <div className="explorer-compare-bar">
        <span><strong>{selected.length}</strong> order{selected.length === 1 ? "" : "s"} selected</span>
        {selected.length >= 2 && <button className="outline-button" type="button" onClick={() => setPreview(selected[0])}><ArrowLeftRight size={14} /> Compare selected</button>}
        <button className="quiet-button" type="button" onClick={() => { setSelection({}); setSelectedRecords({}); }}>Clear selection</button>
        {selected.length > 4 && <span className="explorer-hint">Comparison displays the first four selected orders.</span>}
      </div>}

      {preview && <div className="explorer-drawer-backdrop" onMouseDown={(event) => { if (event.target === event.currentTarget) setPreview(null); }}>
        <aside className="explorer-drawer" role="dialog" aria-modal="true" aria-label="Execution preview" onKeyDown={(event) => { if (event.key === "Escape") setPreview(null); }}>
          <div className="explorer-drawer-heading"><div><span className="eyebrow">ORDER PREVIEW</span><h2>{preview.market} · {preview.side}</h2></div><button className="icon-button" aria-label="Close preview" onClick={() => setPreview(null)}><X size={16} /></button></div>
          {selected.length >= 2 && <div className="compare-cards" aria-label="Selected order comparison">
            {selected.slice(0, 4).map((order) => <article className="compare-card" key={order.execution_id}>
              <strong>{order.market} <span className={`side-badge ${order.side}`}>{order.side}</span></strong>
              <span>{new Date(order.start).toLocaleString()}</span>
              <dl><div><dt>Execution VWAP</dt><dd>{formatDecimal(order.execution_vwap, 8)}</dd></div><div><dt>Ex-TWAP cost</dt><dd>{order.gross_cost_bps_ex_twap == null ? "—" : `${formatDecimal(order.gross_cost_bps_ex_twap, 4)} bps`}</dd></div><div><dt>Fills</dt><dd>{order.fill_count.toLocaleString()}</dd></div><div><dt>Benchmark</dt><dd>{order.benchmark_coverage_status}</dd></div></dl>
            </article>)}
          </div>}
          <dl className="explorer-preview-metrics"><div><dt>Venue</dt><dd>{preview.venue}</dd></div><div><dt>Execution window</dt><dd>{new Date(preview.start).toLocaleString()} – {new Date(preview.end).toLocaleTimeString()}</dd></div><div><dt>Executed size</dt><dd>{formatDecimal(preview.executed_size, 6)} {preview.market}</dd></div><div><dt>Execution VWAP</dt><dd>{formatDecimal(preview.execution_vwap, 10)} {preview.quote_symbol}</dd></div><div><dt>Ex-TWAP cost</dt><dd>{preview.gross_cost_bps_ex_twap == null ? "—" : `${formatDecimal(preview.gross_cost_bps_ex_twap, 4)} bps`}</dd></div><div><dt>Benchmark coverage</dt><dd>{preview.benchmark_coverage_status}</dd></div></dl>
          <div className="explorer-drawer-actions">
            <button className="outline-button" type="button" onClick={() => toggleSelection(preview, !Boolean(selection[preview.execution_id]))}>{selection[preview.execution_id] ? "Remove from comparison" : "Add to comparison"}</button>
            <Link className="outline-button" href={`/executions/${encodeURIComponent(preview.execution_id)}`}><Eye size={14} /> Full report</Link>
          </div>
        </aside>
      </div>}
    </section>
  );
}
