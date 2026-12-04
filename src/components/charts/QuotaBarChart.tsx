import React from "react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  Cell,
  ResponsiveContainer,
  XAxis,
  YAxis,
} from "recharts";
import { ChartContainer, ChartTooltip, ChartTooltipContent } from "./ChartPrimitives";

export interface QuotaBarItem {
  name: string;
  remainingPct: number;
  status?: string;
}

interface QuotaBarChartProps {
  data: QuotaBarItem[];
  height?: number;
  emptyMessage?: string;
}

const getQuotaBarColor = (pct: number, status?: string): string => {
  if (status === "Exhausted" || status === "Invalid" || pct <= 10) return "#ef4444";
  if (status === "Warning" || pct <= 25) return "#f59e0b";
  return "#00ff88";
};

export const QuotaBarChart: React.FC<QuotaBarChartProps> = ({
  data,
  height = 200,
  emptyMessage = "No API key profiles added yet.",
}) => {
  if (data.length === 0) {
    return (
      <div
        className="flex items-center justify-center rounded-xl border border-dashed border-emerald-500/20 bg-luminex-void/40 text-xs text-luminex-textMuted"
        style={{ height }}
      >
        {emptyMessage}
      </div>
    );
  }

  return (
    <ChartContainer
      config={{ remainingPct: { label: "Remaining Quota", color: "#00ff88" } }}
      style={{ height }}
    >
      <ResponsiveContainer width="100%" height="100%" minWidth={160} minHeight={100}>
        <BarChart data={data} margin={{ top: 10, right: 12, left: -16, bottom: 0 }}>
          <CartesianGrid
            strokeDasharray="3 3"
            vertical={false}
            stroke="rgba(16, 185, 129, 0.12)"
          />
          <XAxis
            dataKey="name"
            tick={{ fill: "#94a3b8", fontSize: 11 }}
            axisLine={false}
            tickLine={false}
          />
          <YAxis
            domain={[0, 100]}
            tick={{ fill: "#64748b", fontSize: 10 }}
            axisLine={false}
            tickLine={false}
            unit="%"
          />
          <ChartTooltip
            cursor={{ fill: "rgba(0, 255, 136, 0.06)" }}
            content={
              <ChartTooltipContent
                valueFormatter={(val) => `${Number(val).toFixed(1)}%`}
              />
            }
          />
          <Bar dataKey="remainingPct" radius={[6, 6, 0, 0]} maxBarSize={44} isAnimationActive={false}>
            {data.map((entry, idx) => (
              <Cell
                key={`${entry.name}-${idx}`}
                fill={getQuotaBarColor(entry.remainingPct, entry.status)}
              />
            ))}
          </Bar>
        </BarChart>
      </ResponsiveContainer>
    </ChartContainer>
  );
};
