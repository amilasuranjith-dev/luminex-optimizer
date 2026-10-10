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

  return (
    <div className="flex flex-col items-center justify-center p-4 rounded-lg border border-luminex-border bg-luminex-surface/60 relative overflow-hidden group">
      <div className="text-xs font-mono text-luminex-textMuted uppercase tracking-wider mb-2">
        {label}
      </div>

      <div className="relative w-28 h-28 flex items-center justify-center">
        <svg className="w-full h-full transform -rotate-90" viewBox="0 0 100 100">
          <circle
            cx="50"
            cy="50"
            r={radius}
            className="stroke-luminex-border/30"
            strokeWidth="6"
            fill="transparent"
          />
          <circle
            cx="50"
            cy="50"
            r={radius}
            className="stroke-luminex-accent transition-all duration-500 ease-out"
            strokeWidth="6"
            strokeDasharray={circumference}
            strokeDashoffset={strokeDashoffset}
            strokeLinecap="round"
            fill="transparent"
          />
        </svg>

        <div className="absolute flex flex-col items-center">
          <span className="text-xl font-bold font-mono text-luminex-text">
            {clamped}
            <span className="text-xs text-luminex-accent ml-0.5">{unit}</span>
          </span>
          {subtext && <span className="text-[10px] text-luminex-textMuted font-mono">{subtext}</span>}
        </div>
      </div>
    </div>
  );
};
