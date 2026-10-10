import { describe, it, expect } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import App from "./App";
import { useThemeStore } from "./store/themeStore";

describe("Luminex App Shell (S00)", () => {
  it("renders the header and navigation tabs", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: /LUMINEX/i })).toBeInTheDocument();
    expect(screen.getByText(/Overview/i)).toBeInTheDocument();
    expect(screen.getByText(/Settings/i)).toBeInTheDocument();
  });

  it("toggles between Luminex Emerald and Orange themes", () => {
    render(<App />);
    const themeBtn = screen.getByRole("button", { name: /toggle theme/i });
    expect(themeBtn).toBeInTheDocument();

    const initialTheme = useThemeStore.getState().theme;
    fireEvent.click(themeBtn);
    const newTheme = useThemeStore.getState().theme;
    expect(newTheme).not.toBe(initialTheme);
  });

  it("navigates to settings view when clicking settings tab", () => {
    render(<App />);
    const settingsTab = screen.getByText(/Settings/i);
    fireEvent.click(settingsTab);
    expect(screen.getByText(/SYSTEM CONFIGURATION/i)).toBeInTheDocument();
  });
});

describe("Hardware Telemetry (S01)", () => {
  it("renders live CPU, RAM, and GPU telemetry gauges", async () => {
    render(<App />);
    expect(await screen.findByText(/CPU UTILIZATION/i)).toBeInTheDocument();
    expect(screen.getByText(/SYSTEM RAM USAGE/i)).toBeInTheDocument();
    expect(screen.getByText(/GPU 3D ENGINE/i)).toBeInTheDocument();
    expect(screen.getByText(/HARDWARE THERMAL SENSORS/i)).toBeInTheDocument();
  });
});

describe("Network Radar (S02)", () => {
  it("navigates to Network Radar and renders dual-stream and de-duplication badge", async () => {
    render(<App />);
    const networkTab = screen.getByRole("button", { name: /network radar/i });
    fireEvent.click(networkTab);
    expect(await screen.findByText(/TRUE PHYSICAL BANDWIDTH/i)).toBeInTheDocument();
    expect(screen.getByText(/TUNNEL \/ VPN STREAM/i)).toBeInTheDocument();
    expect(screen.getByText(/DE-DUPLICATION ACTIVE/i)).toBeInTheDocument();
  });
});
