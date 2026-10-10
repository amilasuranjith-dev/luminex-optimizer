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

describe("Zombie Port & Process Hunter (S03)", () => {
  it("navigates to Port Hunter, lists sockets, and opens kill preview modal", async () => {
    render(<App />);
    const portsTab = screen.getByRole("button", { name: /port hunter/i });
    fireEvent.click(portsTab);

    // Verify header and socket table
    expect(await screen.findByText(/ZOMBIE PORT & PROCESS HUNTER/i)).toBeInTheDocument();
    expect(screen.getByText(/:3000/i)).toBeInTheDocument();
    expect(screen.getByText(/node.exe/i)).toBeInTheDocument();

    // Click KILL on node.exe
    const killButtons = screen.getAllByRole("button", { name: /kill/i });
    expect(killButtons.length).toBeGreaterThan(0);
    fireEvent.click(killButtons[0]);

    // Verify termination ladder modal
    expect(await screen.findByText(/PROCESS TERMINATION LADDER/i)).toBeInTheDocument();
    expect(screen.getByText(/COMMAND LINE \(SECRETS REDACTED\):/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /confirm termination/i })).toBeInTheDocument();

    // Cancel modal
    const cancelBtn = screen.getByRole("button", { name: /cancel/i });
    fireEvent.click(cancelBtn);
    expect(screen.queryByText(/PROCESS TERMINATION LADDER/i)).not.toBeInTheDocument();
  });
});

describe("System Cleaner & Developer Shield (S04)", () => {
  it("navigates to Cleaner, scans categories, and executes dry-run simulation", async () => {
    render(<App />);
    const cleanerTab = screen.getByRole("button", { name: /cleaner/i });
    fireEvent.click(cleanerTab);

    // Verify Developer Shield banner
    expect(await screen.findByText(/Developer Shield Active/i)).toBeInTheDocument();
    expect(screen.getByText(/System Junk/i)).toBeInTheDocument();
    expect(screen.getByText(/Developer Caches/i)).toBeInTheDocument();

    // Trigger scan
    const scanBtn = screen.getByRole("button", { name: /scan selected roots/i });
    fireEvent.click(scanBtn);

    // Check preview results
    expect(await screen.findByText(/Scan Results Preview/i)).toBeInTheDocument();
    expect(screen.getByText(/Dry Run Simulation/i)).toBeInTheDocument();

    // Click Simulate Clean
    const simulateBtn = screen.getByRole("button", { name: /simulate clean/i });
    fireEvent.click(simulateBtn);

    // Verify report alert
    expect(await screen.findByText(/Dry-Run Simulation Complete/i)).toBeInTheDocument();
  });
});

