import React, { useId } from "react";
import {
  Area,
  AreaChart,
  CartesianGrid,
  ResponsiveContainer,
  XAxis,
  YAxis,
} from "recharts";
import { ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from "./ChartPrimitives";

export interface NeonAreaSeries {
  key: string;
  label: string;
  color: string;
}

export interface NeonAreaChartProps {
  data: Array<Record<string, string | number>>;
  xKey: string;
  series: NeonAreaSeries[];
  height?: number;
  yDomain?: [number, number | "auto"];
  valueFormatter?: (value: number | string, key: string) => string;
  labelFormatter?: (label: string | number) => string;
  emptyMessage?: string;
}

export const NeonAreaChart: React.FC<NeonAreaChartProps> = ({
  data,
  xKey,
  series,
  height = 180,
  yDomain = [0, "auto"],
  valueFormatter,
  labelFormatter,
  emptyMessage = "Awaiting telemetry stream...",
}) => {
  const idPrefix = useId().replace(/:/g, "");

  const config: ChartConfig = {};
  for (const s of series) {
    config[s.key] = { label: s.label, color: s.color };
  }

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
    <ChartContainer config={config} style={{ height }}>
      <ResponsiveContainer width="100%" height="100%" minWidth={140} minHeight={80}>
        <AreaChart data={data} margin={{ top: 8, right: 8, left: -18, bottom: 0 }}>
          <defs>
            {series.map((s) => (
              <linearGradient
                key={s.key}
                id={`${idPrefix}-grad-${s.key}`}
                x1="0"
                y1="0"
                x2="0"
                y2="1"
              >
                <stop offset="5%" stopColor={s.color} stopOpacity={0.38} />
                <stop offset="95%" stopColor={s.color} stopOpacity={0.02} />
              </linearGradient>
            ))}
          </defs>
          <CartesianGrid
            strokeDasharray="3 3"
            vertical={false}
            stroke="rgba(16, 185, 129, 0.12)"
          />
          <XAxis
            dataKey={xKey}
            tick={{ fill: "#64748b", fontSize: 10 }}
            axisLine={false}
            tickLine={false}
            minTickGap={24}
          />
          <YAxis
            domain={yDomain}
            tick={{ fill: "#64748b", fontSize: 10 }}
            axisLine={false}
            tickLine={false}
            width={44}
          />
          <ChartTooltip
            cursor={{ stroke: "rgba(0, 255, 136, 0.35)", strokeWidth: 1 }}
            content={
              <ChartTooltipContent
                valueFormatter={valueFormatter}
                labelFormatter={labelFormatter}
              />
            }
          />
          {series.map((s) => (
            <Area
              key={s.key}
              type="monotone"
              dataKey={s.key}
              name={s.label}
              stroke={s.color}
              strokeWidth={2}
              fill={`url(#${idPrefix}-grad-${s.key})`}
              isAnimationActive={false}
            />
          ))}
        </AreaChart>
      </ResponsiveContainer>
    </ChartContainer>
  );
};
