import { beforeEach, describe, it, expect } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import App from "./App";
import { useThemeStore } from "./store/themeStore";

beforeEach(() => {
  useThemeStore.getState().syncSystemTheme();
});

describe("Luminex App Shell & Cyber-Emerald HUD (S00 + S10)", () => {
  it("renders the header, navigation tabs, and enforces locked dark mode", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: /Luminex Optimizer/i })).toBeInTheDocument();
    expect(screen.getByText(/Overview/i)).toBeInTheDocument();
    expect(screen.getByText(/Claude Keys/i)).toBeInTheDocument();
    expect(screen.getByText(/Settings/i)).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(useThemeStore.getState().resolvedTheme).toBe("dark");
  });

  it("removes internal debug scaffolding from Overview and relocates it to Settings Advanced", () => {
    render(<App />);
    expect(screen.queryByText(/Test fault handling/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/Memory baseline/i)).not.toBeInTheDocument();

    const settingsTab = screen.getByRole("button", { name: /Settings/i });
    fireEvent.click(settingsTab);
    expect(screen.getByText(/SYSTEM CONFIGURATION/i)).toBeInTheDocument();
    expect(screen.getByText(/LOCKED DARK MODE/i)).toBeInTheDocument();

    const showAdvBtn = screen.getByRole("button", { name: /Show Advanced/i });
    fireEvent.click(showAdvBtn);
    expect(screen.getByText(/Test fault handling/i)).toBeInTheDocument();
    expect(screen.getByText(/Memory Baseline/i)).toBeInTheDocument();
  });
});

describe("Hardware Telemetry HUD (S01 + S10)", () => {
  it("renders live CPU, RAM, GPU radial gauges and thermal monitors", async () => {
    render(<App />);
    expect(await screen.findByText(/CPU utilization/i)).toBeInTheDocument();
    expect(screen.getByText(/System memory/i)).toBeInTheDocument();
    expect(screen.getByText(/GPU usage/i)).toBeInTheDocument();
    expect(screen.getByText(/Hardware temperatures/i)).toBeInTheDocument();
  });
});

describe("Claude Code 5x API Key Switcher (S12)", () => {
  it("navigates to Claude Keys tab and opens Add API Key modal", async () => {
    render(<App />);
    const aiHubTab = screen.getByRole("button", { name: /Claude Keys/i });
    fireEvent.click(aiHubTab);

    expect(
      await screen.findByText(/Claude Code 5x API Key Switcher & Token Meter/i)
    ).toBeInTheDocument();

    const addBtn = screen.getByRole("button", { name: /Add API Key/i });
    fireEvent.click(addBtn);
    expect(screen.getByRole("dialog", { name: /Add Claude API Key/i })).toBeInTheDocument();
  });
});

describe("Network Radar (S02 + S10)", () => {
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

    expect(await screen.findByRole("heading", { name: /^Port Hunter$/i })).toBeInTheDocument();
    expect(screen.getByText(/:3000/i)).toBeInTheDocument();
    expect(screen.getByText(/node.exe/i)).toBeInTheDocument();

    const killButtons = screen.getAllByRole("button", { name: /stop process/i });
    expect(killButtons.length).toBeGreaterThan(0);
    fireEvent.click(killButtons[0]);

    expect(await screen.findByText(/Stop this process\?/i)).toBeInTheDocument();
    expect(screen.getByText(/Command line \(secrets redacted\)/i)).toBeInTheDocument();

    const cancelBtn = screen.getByRole("button", { name: /cancel/i });
    fireEvent.click(cancelBtn);
    expect(screen.queryByText(/Stop this process\?/i)).not.toBeInTheDocument();
  });
});

describe("System Cleaner & Developer Shield (S04)", () => {
  it("navigates to Cleaner, scans categories, and executes dry-run simulation", async () => {
    render(<App />);
    const cleanerTab = screen.getByRole("button", { name: /cleaner/i });
    fireEvent.click(cleanerTab);

    expect(await screen.findByText(/Developer Shield Active/i)).toBeInTheDocument();
    expect(screen.getByText(/System Junk/i)).toBeInTheDocument();
    expect(screen.getByText(/Developer Caches/i)).toBeInTheDocument();

    const scanBtn = screen.getByRole("button", { name: /scan selected roots/i });
    fireEvent.click(scanBtn);

    expect(await screen.findByText(/Scan Results Preview/i)).toBeInTheDocument();
    const simulateBtn = screen.getByRole("button", { name: /simulate clean/i });
    fireEvent.click(simulateBtn);

    expect(await screen.findByText(/Dry-Run Simulation Complete/i)).toBeInTheDocument();
  });
});

describe("Developer Toolkit Studio (S05)", () => {
  it("navigates to Dev Tools and switches sub-tabs", async () => {
    render(<App />);
    const devToolsTab = screen.getByRole("button", { name: /dev tools/i });
    fireEvent.click(devToolsTab);

    expect(await screen.findByText(/Developer Toolkit Studio/i)).toBeInTheDocument();
    // Browser preview has no filesystem: the sweeper shows its honest empty state (no sample data).
    expect(await screen.findByText(/No stale projects found/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /path doctor/i }));
    expect(await screen.findByText(/User Environment PATH Diagnosis/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /hosts switcher/i }));
    expect(await screen.findByText(/Atomic Managed Hosts Profiles/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /build throttle/i }));
    expect(await screen.findByText(/Compiler & Build Throttle Monitor/i)).toBeInTheDocument();
  });
});

describe("Analytics & Intelligence Studio (S06)", () => {
  it("navigates to Analytics and displays metric cards and charts", async () => {
    render(<App />);
    const analyticsTab = screen.getByRole("button", { name: /analytics/i });
    fireEvent.click(analyticsTab);

    expect(await screen.findByText(/Analytics & Intelligence Studio/i)).toBeInTheDocument();
    expect(screen.getByText(/SQLITE RETENTION SAFE/i)).toBeInTheDocument();
    expect(screen.getByText(/Storage Reclaimed/i)).toBeInTheDocument();
    expect(screen.getByText(/Bandwidth Historical Trajectory/i)).toBeInTheDocument();
  });
});

describe("Partition Engine Tier 0 Diagnostic (S08)", () => {
  it("navigates to Partition tab and runs dry-run simulation", async () => {
    render(<App />);
    const partitionTab = screen.getByRole("button", { name: /partition/i });
    fireEvent.click(partitionTab);

    expect(await screen.findByText(/TIER 0 READ-ONLY PARTITION DIAGNOSTIC/i)).toBeInTheDocument();
    expect(screen.getByText(/Samsung 980 PRO/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /evaluate transfer feasibility/i }));
    expect(await screen.findByText(/NON-CONTIGUOUS BLOCKS/i)).toBeInTheDocument();
  });
});
