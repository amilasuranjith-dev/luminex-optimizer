import React from "react";
import { PolarAngleAxis, RadialBar, RadialBarChart, ResponsiveContainer } from "recharts";
import { ChartContainer } from "./ChartPrimitives";

export interface RadialGaugeMeterProps {
  value: number | null;
  max?: number;
  label: string;
  unit?: string;
  sublabel?: string;
  accentColor?: string;
  invertThresholds?: boolean;
  size?: number;
}

const resolveGaugeColor = (
  pct: number | null,
  accentColor: string,
  invertThresholds: boolean
): string => {
  if (pct === null) {
    return "#334155";
  }
  if (invertThresholds) {
    // Remaining quota mode: low % is critical
    if (pct <= 10) return "#ef4444";
    if (pct <= 25) return "#f59e0b";
    return accentColor;
  }
  // Load/thermal mode: high % is critical
  if (pct >= 90) return "#ef4444";
  if (pct >= 75) return "#f59e0b";
  return accentColor;
};

export const RadialGaugeMeter: React.FC<RadialGaugeMeterProps> = ({
  value,
  max = 100,
  label,
  unit = "%",
  sublabel,
  accentColor = "#00ff88",
  invertThresholds = false,
  size = 156,
}) => {
  const safeMax = max > 0 ? max : 100;
  const isAvailable = value !== null && Number.isFinite(value);
  const clamped = isAvailable ? Math.max(0, Math.min(value, safeMax)) : 0;
  const pct = isAvailable ? (clamped / safeMax) * 100 : null;
  const activeColor = resolveGaugeColor(pct, accentColor, invertThresholds);

  const data = [{ name: label, value: clamped, fill: activeColor }];

  return (
    <ChartContainer
      config={{ gauge: { label, color: activeColor } }}
      className="flex flex-col items-center justify-center"
    >
      <div className="relative" style={{ width: size, height: size }}>
        <ResponsiveContainer width="100%" height="100%" minWidth={100} minHeight={100}>
          <RadialBarChart
            cx="50%"
            cy="52%"
            innerRadius="72%"
            outerRadius="96%"
            barSize={11}
            data={data}
            startAngle={225}
            endAngle={-45}
          >
            <PolarAngleAxis type="number" domain={[0, safeMax]} angleAxisId={0} tick={false} />
            <RadialBar
              background={{ fill: "rgba(148, 163, 184, 0.14)" }}
              dataKey="value"
              cornerRadius={8}
              isAnimationActive={false}
            />
          </RadialBarChart>
        </ResponsiveContainer>

        <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center">
          <span
            className="text-2xl font-bold tracking-tight text-luminex-text numeric"
            style={{
              textShadow: isAvailable ? `0 0 14px ${activeColor}55` : undefined,
            }}
          >
            {isAvailable ? `${clamped.toFixed(0)}${unit}` : "N/A"}
          </span>
          <span className="mt-0.5 text-[11px] font-medium uppercase tracking-wider text-luminex-textMuted">
            {label}
          </span>
          {sublabel && (
            <span className="mt-0.5 max-w-[110px] truncate text-[10px] text-luminex-textMuted/80 numeric">
              {sublabel}
            </span>
          )}
        </div>
      </div>
    </ChartContainer>
  );
};
