import React from "react";
import { cn } from "../../lib/utils";

export const Badge = ({
  className,
  variant = "secondary",
  ...props
}: React.HTMLAttributes<HTMLDivElement> & {
  variant?: "default" | "secondary" | "outline" | "success" | "warning" | "danger" | "cyan";
}) => {
  const variants = {
    default: "border-emerald-400/40 bg-emerald-500/15 text-[#00ff88]",
    secondary: "border-emerald-500/20 bg-luminex-panelHover text-luminex-textMuted",
    outline: "border-emerald-500/25 bg-transparent text-luminex-textMuted",
    success: "border-emerald-400/40 bg-emerald-500/15 text-[#00ff88]",
    cyan: "border-cyan-400/40 bg-cyan-500/15 text-cyan-300",
    warning: "border-amber-400/40 bg-amber-500/15 text-amber-300",
    danger: "border-red-400/40 bg-red-500/15 text-red-300",
  };
  return (
    <div
      className={cn(
        "inline-flex items-center rounded-full border px-2.5 py-0.5 text-[11px] font-medium tracking-wide",
        variants[variant],
        className
      )}
      {...props}
    />
  );
};
