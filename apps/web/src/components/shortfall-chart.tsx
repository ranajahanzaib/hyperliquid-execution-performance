"use client";

import * as echarts from "echarts";
import ReactECharts from "echarts-for-react";
import { AriaComponent } from "echarts/components";

echarts.use([AriaComponent]);

export type CostPoint = {
  date: string;
  median_bps: string;
  p75_bps: string;
  sample_size: number;
};

export function ShortfallChart({ points }: { points: CostPoint[] }) {
  const singlePoint = points.length <= 1;
  const option = {
    animation: false,
    aria: {
      show: true,
      description:
        "Daily median and seventy fifth percentile side-adjusted execution shortfall in basis points. Positive values indicate higher cost.",
    },
    grid: { top: 20, right: 24, bottom: 28, left: 50 },
    tooltip: {
      trigger: "axis",
      backgroundColor: "#101720",
      borderColor: "#293542",
      textStyle: { color: "#dce5ec", fontSize: 11 },
      valueFormatter: (value: number) => `${value.toFixed(2)} bps`,
    },
    xAxis: {
      type: "category",
      data: points.map((p) => p.date),
      boundaryGap: singlePoint,
      axisLine: { lineStyle: { color: "#293440" } },
      axisTick: { show: false },
      axisLabel: { color: "#788797", fontSize: 9, hideOverlap: true },
    },
    yAxis: {
      type: "value",
      name: "bps",
      nameTextStyle: { color: "#758393", fontSize: 9 },
      splitLine: { lineStyle: { color: "#202a34", type: "dashed" } },
      axisLabel: { color: "#788797", fontSize: 9 },
    },
    series: [
      {
        name: "Daily median",
        type: "line",
        data: points.map((p) => Number(p.median_bps)),
        showSymbol: singlePoint,
        symbolSize: 8,
        smooth: false,
        itemStyle: { color: "#5dd1c0" },
        lineStyle: { width: 2, color: "#5dd1c0" },
        emphasis: { focus: "series" },
      },
      {
        name: "75th percentile",
        type: "line",
        data: points.map((p) => Number(p.p75_bps)),
        showSymbol: singlePoint,
        symbol: "diamond",
        symbolSize: 8,
        smooth: false,
        itemStyle: { color: "#8397ae" },
        lineStyle: { width: 1, color: "#8397ae", type: "dashed" },
        emphasis: { focus: "series" },
      },
    ],
  };
  return (
    <ReactECharts
      option={option}
      style={{ height: "100%", width: "100%" }}
      opts={{ renderer: "canvas" }}
    />
  );
}
