import React, { createContext, useContext } from "react";
import { Tooltip } from "recharts";
import { cn } from "../../lib/utils";

export interface ChartSeriesConfig {
  label: string;
  color: string;
}

export type ChartConfig = Record<string, ChartSeriesConfig>;

const ChartContext = createContext<ChartConfig>({});

export const useChartConfig = () => useContext(ChartContext);

interface ChartContainerProps extends React.HTMLAttributes<HTMLDivElement> {
  config: ChartConfig;
  children: React.ReactNode;
}

export const ChartContainer: React.FC<ChartContainerProps> = ({
  config,
  className,
  style,
  children,
  ...props
}) => {
  const cssVars: Record<string, string> = {};
  for (const [key, item] of Object.entries(config)) {
    cssVars[`--color-${key}`] = item.color;
  }

  return (
    <ChartContext.Provider value={config}>
      <div
        className={cn("w-full min-w-0", className)}
        style={{ ...cssVars, ...style } as React.CSSProperties}
        {...props}
      >
        {children}
      </div>
    </ChartContext.Provider>
  );
};

export const ChartTooltip = Tooltip;

interface TooltipPayloadItem {
  name?: string;
  dataKey?: string | number;
  value?: number | string | null;
  color?: string;
}

interface ChartTooltipContentProps {
  active?: boolean;
  payload?: TooltipPayloadItem[];
  label?: string | number;
  valueFormatter?: (value: number | string, key: string) => string;
  labelFormatter?: (label: string | number) => string;
}

export const ChartTooltipContent: React.FC<ChartTooltipContentProps> = ({
  active,
  payload,
  label,
  valueFormatter,
  labelFormatter,
}) => {
  const config = useChartConfig();

  if (!active || !payload || payload.length === 0) {
    return null;
  }

  return (
    <div className="rounded-lg border border-emerald-500/30 bg-[#070d16]/95 px-3 py-2 shadow-glow backdrop-blur-xl text-xs">
      {label !== undefined && label !== "" && (
        <div className="mb-1.5 border-b border-emerald-500/15 pb-1 text-[11px] font-medium text-luminex-textMuted numeric">
          {labelFormatter ? labelFormatter(label) : String(label)}
        </div>
      )}
      <div className="space-y-1">
        {payload.map((entry, idx) => {
          const key = String(entry.dataKey ?? entry.name ?? idx);
          const meta = config[key];
          const displayLabel = meta?.label ?? String(entry.name ?? key);
          const color = meta?.color ?? entry.color ?? "#00ff88";
          const rawVal = entry.value;
          const formatted =
            rawVal === null || rawVal === undefined
              ? "N/A"
              : valueFormatter
                ? valueFormatter(rawVal, key)
                : String(rawVal);

          return (
            <div key={`${key}-${idx}`} className="flex items-center justify-between gap-4">
              <span className="flex items-center gap-1.5 text-luminex-textMuted">
                <span
                  className="inline-block h-2 w-2 rounded-full"
                  style={{ backgroundColor: color, boxShadow: `0 0 8px ${color}` }}
                />
                {displayLabel}
              </span>
              <span className="font-semibold text-luminex-text numeric">{formatted}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
};
