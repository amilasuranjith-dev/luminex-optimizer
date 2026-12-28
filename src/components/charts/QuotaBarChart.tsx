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
  remainingPct: number | null;
  status?: string;
}

interface QuotaBarChartProps {
  data: QuotaBarItem[];
  height?: number;
  emptyMessage?: string;
}

interface ChartRow {
  name: string;
  displayPct: number;
  remainingPct: number | null;
  status?: string;
  unchecked: boolean;
}

const getQuotaBarColor = (pct: number | null, status?: string): string => {
  if (pct === null || status === "Unknown") return "#475569";
  if (status === "Exhausted" || status === "Invalid" || pct <= 10) return "#ef4444";
  if (status === "Warning" || pct <= 25) return "#f59e0b";
  return "#00ff88";
};

export const QuotaBarChart: React.FC<QuotaBarChartProps> = ({
  data,
  height = 200,
  emptyMessage = "No account keys have been saved yet.",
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

  const rows: ChartRow[] = data.map((item) => {
    const unchecked = item.remainingPct === null || item.status === "Unknown";
    return {
      name: item.name,
      // Give unchecked keys a small neutral slate marker bar instead of a misleading 0% danger bar (A-27).
      displayPct: unchecked ? 8 : item.remainingPct ?? 0,
      remainingPct: item.remainingPct,
      status: item.status,
      unchecked,
    };
  });

  const byName = new Map(rows.map((r) => [r.name, r]));

  return (
    <ChartContainer
      config={{ displayPct: { label: "Use left", color: "#00ff88" } }}
      style={{ height }}
    >
      <ResponsiveContainer width="100%" height="100%" minWidth={160} minHeight={100}>
        <BarChart data={rows} margin={{ top: 10, right: 12, left: -16, bottom: 0 }}>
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
            content={(tooltipProps) => {
              const label = typeof tooltipProps.label === "string" ? tooltipProps.label : "";
              const row = byName.get(label);
              return (
                <ChartTooltipContent
                  active={tooltipProps.active}
                  label={tooltipProps.label}
                  payload={tooltipProps.payload?.map((p) => ({
                    name: typeof p.name === "string" ? p.name : undefined,
                    dataKey: typeof p.dataKey === "string" || typeof p.dataKey === "number" ? p.dataKey : undefined,
                    value:
                      typeof p.value === "number" || typeof p.value === "string"
                        ? p.value
                        : null,
                    color: row ? getQuotaBarColor(row.remainingPct, row.status) : p.color,
                  }))}
                  valueFormatter={(val) =>
                    row?.unchecked ? "Not checked" : `${Number(val).toFixed(1)}%`
                  }
                />
              );
            }}
          />
          <Bar dataKey="displayPct" radius={[6, 6, 0, 0]} maxBarSize={44} isAnimationActive={false}>
            {rows.map((entry, idx) => (
              <Cell
                key={`${entry.name}-${idx}`}
                fill={getQuotaBarColor(entry.remainingPct, entry.status)}
                fillOpacity={entry.unchecked ? 0.55 : 1}
              />
            ))}
          </Bar>
        </BarChart>
      </ResponsiveContainer>
    </ChartContainer>
  );
};
