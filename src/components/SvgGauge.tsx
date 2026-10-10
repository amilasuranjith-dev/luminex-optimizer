import React from "react";

interface SvgGaugeProps {
  label: string;
  value: number; // 0 to 100
  unit?: string;
  subtext?: string;
}

export const SvgGauge: React.FC<SvgGaugeProps> = ({ label, value, unit = "%", subtext }) => {
  const clamped = Math.min(100, Math.max(0, value));
  const radius = 38;
  const circumference = 2 * Math.PI * radius;
  const strokeDashoffset = circumference - (clamped / 100) * circumference;
  const gradientId = `gauge-${label.replace(/\W+/g, "-").toLowerCase()}`;

  return (
    <div className="flex flex-col items-center justify-center p-4 rounded-[14px] border border-luminex-border bg-luminex-surface/80 shadow-card relative overflow-hidden group">
      <div className="text-xs font-semibold text-luminex-textMuted mb-2">
        {label}
      </div>

      <div className="relative w-28 h-28 flex items-center justify-center">
        <svg className="w-full h-full transform -rotate-90" viewBox="0 0 100 100">
          <defs>
            <linearGradient id={gradientId} x1="0" y1="0" x2="1" y2="1">
              <stop offset="0%" stopColor="var(--color-accent)" stopOpacity="0.95" />
              <stop offset="100%" stopColor="var(--color-warning)" stopOpacity="0.8" />
            </linearGradient>
          </defs>
          <circle
            cx="50"
            cy="50"
            r={radius}
            className="stroke-luminex-border/30"
            strokeWidth="4"
            fill="transparent"
          />
          <circle
            cx="50"
            cy="50"
            r={radius}
            className="transition-all duration-200 ease-out"
            stroke={`url(#${gradientId})`}
            strokeWidth="4"
            strokeDasharray={circumference}
            strokeDashoffset={strokeDashoffset}
            strokeLinecap="round"
            fill="transparent"
          />
        </svg>

        <div className="absolute flex flex-col items-center">
          <span className="text-xl font-semibold numeric text-luminex-text">
            {clamped}
            <span className="text-xs text-luminex-accent ml-0.5">{unit}</span>
          </span>
          {subtext && <span className="text-[10px] text-luminex-textMuted numeric">{subtext}</span>}
        </div>
      </div>
    </div>
  );
};
