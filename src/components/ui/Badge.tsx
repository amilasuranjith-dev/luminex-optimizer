import React from "react";
import { cn } from "../../lib/utils";

export const Badge = ({
  className,
  variant = "secondary",
  ...props
}: React.HTMLAttributes<HTMLDivElement> & { variant?: "default" | "secondary" | "outline" | "success" | "warning" | "danger" }) => {
  const variants = {
    default: "border-transparent bg-primary text-primary-foreground",
    secondary: "border-transparent bg-secondary text-secondary-foreground",
    outline: "border-border bg-transparent text-muted-foreground",
    success: "border-emerald-500/25 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
    warning: "border-orange-500/25 bg-orange-500/10 text-orange-700 dark:text-orange-300",
    danger: "border-red-500/25 bg-red-500/10 text-red-700 dark:text-red-300",
  };
  return <div className={cn("inline-flex items-center rounded-full border px-2.5 py-0.5 text-xs font-medium", variants[variant], className)} {...props} />;
};
