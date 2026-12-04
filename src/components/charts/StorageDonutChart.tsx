import React from "react";
import { Cell, Pie, PieChart, ResponsiveContainer } from "recharts";
import { ChartConfig, ChartContainer, ChartTooltip, ChartTooltipContent } from "./ChartPrimitives";

export interface StorageDonutSlice {
  name: string;
  value: number;
  color: string;
}

interface StorageDonutChartProps {
  data: StorageDonutSlice[];
  centerValue: string;
  centerLabel: string;
  height?: number;
  valueFormatter?: (value: number | string) => string;
}

export const StorageDonutChart: React.FC<StorageDonutChartProps> = ({
  data,
  centerValue,
  centerLabel,
  height = 190,
  valueFormatter,
}) => {
  const nonZero = data.filter((d) => d.value > 0);
  const config: ChartConfig = {};
  for (const item of nonZero) {
    config[item.name] = { label: item.name, color: item.color };
  }

  if (nonZero.length === 0) {
    return (
      <div
        className="flex items-center justify-center rounded-xl border border-dashed border-emerald-500/20 bg-luminex-void/40 text-xs text-luminex-textMuted"
        style={{ height }}
      >
        No reclaimable storage breakdown yet.
      </div>
    );
  }

  return (
    <ChartContainer config={config} className="relative" style={{ height }}>
      <ResponsiveContainer width="100%" height="100%" minWidth={140} minHeight={120}>
        <PieChart>
          <Pie
            data={nonZero}
            dataKey="value"
            nameKey="name"
            cx="50%"
            cy="50%"
            innerRadius="62%"
            outerRadius="86%"
            paddingAngle={3}
            stroke="none"
            isAnimationActive={false}
          >
            {nonZero.map((entry, idx) => (
              <Cell key={`${entry.name}-${idx}`} fill={entry.color} />
            ))}
          </Pie>
          <ChartTooltip
            content={
              <ChartTooltipContent
                valueFormatter={(val) =>
                  valueFormatter ? valueFormatter(val) : String(val)
                }
              />
            }
          />
        </PieChart>
      </ResponsiveContainer>
      <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center">
        <span className="text-lg font-bold text-luminex-text numeric">{centerValue}</span>
        <span className="text-[10px] uppercase tracking-wider text-luminex-textMuted">
          {centerLabel}
        </span>
      </div>
    </ChartContainer>
  );
};
