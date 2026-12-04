import { describe, it, expect } from "vitest";
import { render, screen } from "@testing-library/react";
import {
  NeonAreaChart,
  QuotaBarChart,
  RadialGaugeMeter,
  StorageDonutChart,
} from "./index";

describe("Cyber-Emerald shadcn/Recharts Components (S10)", () => {
  it("renders RadialGaugeMeter with value and handles null gracefully as N/A", () => {
    const { rerender } = render(
      <RadialGaugeMeter value={64} label="CPU Load" sublabel="Core" />
    );
    expect(screen.getByText("64%")).toBeInTheDocument();
    expect(screen.getByText("CPU Load")).toBeInTheDocument();

    rerender(<RadialGaugeMeter value={null} label="CPU Temp" unit="°C" />);
    expect(screen.getByText("N/A")).toBeInTheDocument();
    expect(screen.getByText("CPU Temp")).toBeInTheDocument();
  });

  it("renders empty states for NeonAreaChart, QuotaBarChart, and StorageDonutChart", () => {
    render(
      <div>
        <NeonAreaChart
          data={[]}
          xKey="tick"
          series={[{ key: "cpu", label: "CPU", color: "#00ff88" }]}
          emptyMessage="No stream data"
        />
        <QuotaBarChart data={[]} emptyMessage="No keys configured" />
        <StorageDonutChart data={[]} centerValue="0 GB" centerLabel="Reclaimable" />
      </div>
    );

    expect(screen.getByText("No stream data")).toBeInTheDocument();
    expect(screen.getByText("No keys configured")).toBeInTheDocument();
    expect(screen.getByText("No reclaimable storage breakdown yet.")).toBeInTheDocument();
  });
});
