import { beforeEach, describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import App from "./App";
import { useThemeStore } from "./store/themeStore";
import { useSettingsStore } from "./store/settingsStore";

beforeEach(() => {
  useThemeStore.getState().syncSystemTheme();
});

describe("Luminex App Shell & Cyber-Emerald HUD (S00 + S10)", () => {
  it("loads saved settings on startup so kill-switches are applied before views render", () => {
    const original = useSettingsStore.getState().loadSettings;
    const loadSettings = vi.fn(async () => {});
    useSettingsStore.setState({ loadSettings });
    try {
      render(<App />);
      expect(loadSettings).toHaveBeenCalledTimes(1);
    } finally {
      useSettingsStore.setState({ loadSettings: original });
    }
  });

  it("renders the header, navigation tabs, and enforces locked dark mode", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: /Luminex Optimizer/i })).toBeInTheDocument();
    expect(screen.getByText(/Overview/i)).toBeInTheDocument();
    expect(screen.getByText(/AI Keys/i)).toBeInTheDocument();
    expect(screen.getByText(/Settings/i)).toBeInTheDocument();
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(useThemeStore.getState().resolvedTheme).toBe("dark");
  });

  it("removes internal debug scaffolding from Overview and relocates it to Settings Advanced", () => {
    render(<App />);
    expect(screen.queryByText(/Test error recovery/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/Memory baseline/i)).not.toBeInTheDocument();

    const settingsTab = screen.getByRole("button", { name: /Settings/i });
    fireEvent.click(settingsTab);
    expect(screen.getByText("SETTINGS")).toBeInTheDocument();
    expect(screen.getAllByText("DARK THEME").length).toBeGreaterThan(0);

    const showAdvBtn = screen.getByRole("button", { name: /Show Advanced/i });
    fireEvent.click(showAdvBtn);
    expect(screen.getByText(/Test error recovery/i)).toBeInTheDocument();
    expect(screen.getByText(/App memory use/i)).toBeInTheDocument();
  });
});

describe("Hardware Telemetry HUD (S01 + S10)", () => {
  it("renders live CPU, RAM, GPU radial gauges and thermal monitors", async () => {
    render(<App />);
    expect((await screen.findAllByText(/Processor use/i)).length).toBeGreaterThan(0);
    expect(screen.getByText(/Memory in use/i)).toBeInTheDocument();
    expect(screen.getAllByText("Graphics card use").length).toBeGreaterThan(0);
    expect(screen.getByText(/PC temperature/i)).toBeInTheDocument();
  });
});

describe("Claude Code 5x API Key Switcher (S12)", () => {
  it("navigates to Claude Keys tab and opens Add API Key modal", async () => {
    render(<App />);
    const aiHubTab = screen.getByRole("button", { name: /AI Keys/i });
    fireEvent.click(aiHubTab);

    expect(
      await screen.findByText(/Claude account keys and usage/i)
    ).toBeInTheDocument();

    const addBtn = screen.getByRole("button", { name: /Add access key/i });
    fireEvent.click(addBtn);
    expect(screen.getByRole("dialog", { name: /Add Claude account key/i })).toBeInTheDocument();
  });
});

describe("Network Radar (S02 + S10)", () => {
  it("navigates to Network Radar and renders dual-stream and de-duplication badge", async () => {
    render(<App />);
    const networkTab = screen.getByRole("button", { name: /Internet Use/i });
    fireEvent.click(networkTab);
    expect((await screen.findAllByText(/REGULAR CONNECTION/i)).length).toBeGreaterThan(0);
    expect(screen.getAllByText("VPN CONNECTION").length).toBeGreaterThan(0);
    expect(screen.getByText(/DOUBLE COUNTING PREVENTED/i)).toBeInTheDocument();
  });
});

describe("Zombie Port & Process Hunter (S03)", () => {
  it("navigates to Port Hunter, lists sockets, and opens kill preview modal", async () => {
    render(<App />);
    const portsTab = screen.getByRole("button", { name: /connections/i });
    fireEvent.click(portsTab);

    expect(await screen.findByRole("heading", { name: /^Network Connections$/i })).toBeInTheDocument();
    expect(screen.getByText(/:3000/i)).toBeInTheDocument();
    expect(screen.getByText(/node.exe/i)).toBeInTheDocument();

    const killButtons = screen.getAllByRole("button", { name: /stop program/i });
    expect(killButtons.length).toBeGreaterThan(0);
    fireEvent.click(killButtons[0]);

    expect(await screen.findByText(/Stop this program\?/i)).toBeInTheDocument();
    expect(screen.getByText(/Program details \(private text hidden\)/i)).toBeInTheDocument();

    const cancelBtn = screen.getByRole("button", { name: /cancel/i });
    fireEvent.click(cancelBtn);
    expect(screen.queryByText(/Stop this program\?/i)).not.toBeInTheDocument();
  });
});

describe("System Cleaner & Developer Shield (S04)", () => {
  it("navigates to Cleaner, scans categories, and executes dry-run simulation", async () => {
    render(<App />);
    const cleanerTab = screen.getByRole("button", { name: /clean up/i });
    fireEvent.click(cleanerTab);

    expect(await screen.findByText(/Important files are protected/i)).toBeInTheDocument();
    expect(screen.getByText(/Temporary Windows files/i)).toBeInTheDocument();
    expect(screen.getByText(/Project build leftovers/i)).toBeInTheDocument();

    const scanBtn = screen.getByRole("button", { name: /find files to review/i });
    fireEvent.click(scanBtn);

    expect(await screen.findByText(/Files found/i)).toBeInTheDocument();
    const simulateBtn = screen.getByRole("button", { name: /preview cleanup/i });
    fireEvent.click(simulateBtn);

    expect(await screen.findByText(/Preview complete/i)).toBeInTheDocument();
  });
});

describe("Developer Toolkit Studio (S05)", () => {
  it("navigates to Dev Tools and switches sub-tabs", async () => {
    render(<App />);
    const devToolsTab = screen.getByRole("button", { name: /project tools/i });
    fireEvent.click(devToolsTab);

    expect(await screen.findByRole("heading", { name: /Project tools/i })).toBeInTheDocument();
    // Browser preview has no filesystem: the sweeper shows its honest empty state (no sample data).
    expect(await screen.findByText(/No unused project files found/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /app paths/i }));
    expect(await screen.findByText(/App path check/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /website groups/i }));
    expect(await screen.findByRole("heading", { name: /^Website address groups$/i })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /build speed/i }));
    expect(await screen.findByRole("heading", { name: /Build speed/i })).toBeInTheDocument();
  });
});

describe("Analytics & Intelligence Studio (S06)", () => {
  it("navigates to Analytics and displays metric cards and charts", async () => {
    render(<App />);
    const analyticsTab = screen.getByRole("button", { name: /history/i });
    fireEvent.click(analyticsTab);

    expect(await screen.findByText(/Usage history/i)).toBeInTheDocument();
    expect(screen.getByText(/SAVED ON THIS PC/i)).toBeInTheDocument();
    expect(screen.getAllByText(/Space saved/i).length).toBeGreaterThan(0);
    expect(screen.getByText(/Internet and VPN use/i)).toBeInTheDocument();
  });
});

describe("Partition Engine Tier 0 Diagnostic (S08)", () => {
  it("navigates to Partition tab and runs dry-run simulation", async () => {
    render(<App />);
    const partitionTab = screen.getByRole("button", { name: /drive info/i });
    fireEvent.click(partitionTab);

    expect(await screen.findByText(/DRIVE CHECK — VIEW ONLY/i)).toBeInTheDocument();
    expect(screen.getByText(/Samsung 980 PRO/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /check if space can be moved/i }));
    expect(await screen.findByText(/OTHER SECTIONS IN THE WAY/i)).toBeInTheDocument();
  });
});
