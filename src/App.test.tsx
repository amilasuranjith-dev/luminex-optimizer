import { beforeEach, describe, it, expect, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import App from "./App";
import { useThemeStore } from "./store/themeStore";

let prefersDark = false;
const mediaListeners = new Set<(event: MediaQueryListEvent) => void>();

const installMatchMedia = () => {
  Object.defineProperty(window, "matchMedia", {
    writable: true,
    value: vi.fn().mockImplementation((query: string) => ({
      matches: query.includes("prefers-color-scheme") ? prefersDark : false,
      media: query,
      onchange: null,
      addEventListener: (_event: "change", listener: (event: MediaQueryListEvent) => void) => {
        mediaListeners.add(listener);
      },
      removeEventListener: (_event: "change", listener: (event: MediaQueryListEvent) => void) => {
        mediaListeners.delete(listener);
      },
      addListener: vi.fn(),
      removeListener: vi.fn(),
      dispatchEvent: vi.fn(),
    })),
  });
};

const emitSystemThemeChange = (matches: boolean) => {
  prefersDark = matches;
  mediaListeners.forEach((listener) =>
    listener({ matches, media: "(prefers-color-scheme: dark)" } as MediaQueryListEvent)
  );
};

beforeEach(() => {
  prefersDark = false;
  mediaListeners.clear();
  installMatchMedia();
  useThemeStore.getState().setTheme("system");
});

describe("Luminex App Shell (S00)", () => {
  it("renders the header and navigation tabs", () => {
    render(<App />);
    expect(screen.getByRole("heading", { name: /Luminex Optimizer/i })).toBeInTheDocument();
    expect(screen.getByText(/Overview/i)).toBeInTheDocument();
    expect(screen.getByText(/Settings/i)).toBeInTheDocument();
  });

  it("cycles between system, light, and dark themes from the title bar", () => {
    render(<App />);
    const themeBtn = screen.getByRole("button", { name: /toggle theme/i });
    expect(themeBtn).toBeInTheDocument();

    expect(useThemeStore.getState().theme).toBe("system");
    fireEvent.click(themeBtn);
    expect(useThemeStore.getState().theme).toBe("light");
    expect(document.documentElement.dataset.theme).toBe("light");
    fireEvent.click(themeBtn);
    expect(useThemeStore.getState().theme).toBe("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("follows system color scheme changes when theme mode is System", () => {
    render(<App />);
    expect(useThemeStore.getState().resolvedTheme).toBe("light");
    emitSystemThemeChange(true);
    expect(useThemeStore.getState().resolvedTheme).toBe("dark");
    expect(document.documentElement.dataset.theme).toBe("dark");
  });

  it("ignores system color scheme changes when a manual theme is selected", () => {
    render(<App />);
    useThemeStore.getState().setTheme("light");
    emitSystemThemeChange(true);
    expect(useThemeStore.getState().theme).toBe("light");
    expect(useThemeStore.getState().resolvedTheme).toBe("light");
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
    expect(await screen.findByText(/CPU utilization/i)).toBeInTheDocument();
    expect(screen.getByText(/System memory/i)).toBeInTheDocument();
    expect(screen.getByText(/GPU usage/i)).toBeInTheDocument();
    expect(screen.getByText(/Hardware temperatures/i)).toBeInTheDocument();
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
    expect(await screen.findByRole("heading", { name: /^Port Hunter$/i })).toBeInTheDocument();
    expect(screen.getByText(/:3000/i)).toBeInTheDocument();
    expect(screen.getByText(/node.exe/i)).toBeInTheDocument();

    // Open the safe process termination preview for node.exe
    const killButtons = screen.getAllByRole("button", { name: /stop process/i });
    expect(killButtons.length).toBeGreaterThan(0);
    fireEvent.click(killButtons[0]);

    // Verify termination preview
    expect(await screen.findByText(/Stop this process\?/i)).toBeInTheDocument();
    expect(screen.getByText(/Command line \(secrets redacted\)/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Stop process/i })).toBeInTheDocument();

    // Cancel modal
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

describe("Developer Toolkit Studio (S05)", () => {
  it("navigates to Dev Tools, switches sub-tabs, and interacts with PATH Doctor and Hosts Switcher", async () => {
    render(<App />);
    const devToolsTab = screen.getByRole("button", { name: /dev tools/i });
    fireEvent.click(devToolsTab);

    // Verify studio header and node_modules sub-view
    expect(await screen.findByText(/Developer Toolkit Studio/i)).toBeInTheDocument();
    expect(screen.getByText(/AwesomeWebApp/i)).toBeInTheDocument();

    // Switch to PATH Doctor sub-tab
    const pathTab = screen.getByRole("button", { name: /path doctor/i });
    fireEvent.click(pathTab);
    expect(await screen.findByText(/User Environment PATH Diagnosis/i)).toBeInTheDocument();
    expect(screen.getByText(/Total Entries/i)).toBeInTheDocument();
    expect(screen.getByText(/REG_EXPAND_SZ/i)).toBeInTheDocument();

    // Switch to Hosts Switcher sub-tab
    const hostsTab = screen.getByRole("button", { name: /hosts switcher/i });
    fireEvent.click(hostsTab);
    expect(await screen.findByText(/Atomic Managed Hosts Profiles/i)).toBeInTheDocument();
    expect(screen.getByText(/Local Dev/i)).toBeInTheDocument();

    // Switch to Build Throttle Guard sub-tab
    const throttleTab = screen.getByRole("button", { name: /build throttle/i });
    fireEvent.click(throttleTab);
    expect(await screen.findByText(/Compiler & Build Throttle Monitor/i)).toBeInTheDocument();
  });
});

describe("Analytics & Intelligence Studio (S06)", () => {
  it("navigates to Analytics and displays metric cards, charts, and prune options", async () => {
    render(<App />);
    const analyticsTab = screen.getByRole("button", { name: /analytics/i });
    fireEvent.click(analyticsTab);

    expect(await screen.findByText(/Analytics & Intelligence Studio/i)).toBeInTheDocument();
    expect(screen.getByText(/SQLITE RETENTION SAFE/i)).toBeInTheDocument();
    expect(screen.getByText(/Storage Reclaimed/i)).toBeInTheDocument();
    expect(screen.getByText(/Physical Wire Traffic/i)).toBeInTheDocument();
    expect(screen.getAllByText(/Tunnel Overhead/i).length).toBeGreaterThan(0);
    expect(screen.getByText(/Bandwidth Historical Trajectory/i)).toBeInTheDocument();
  });
});

describe("Partition Engine Tier 0 Diagnostic (S08)", () => {
  it("navigates to Partition tab, displays preflight checklist, disk bar, and runs dry-run simulation", async () => {
    render(<App />);
    const partitionTab = screen.getByRole("button", { name: /partition/i });
    fireEvent.click(partitionTab);

    expect(await screen.findByText(/TIER 0 READ-ONLY PARTITION DIAGNOSTIC/i)).toBeInTheDocument();
    expect(screen.getByText(/SYSTEM PREFLIGHT DIAGNOSTICS/i)).toBeInTheDocument();
    expect(screen.getByText(/POWER SOURCE/i)).toBeInTheDocument();
    expect(screen.getByText(/NTFS VOLUME HEALTH/i)).toBeInTheDocument();
    expect(screen.getByText(/Samsung 980 PRO/i)).toBeInTheDocument();

    // Trigger simulation
    const simBtn = screen.getByRole("button", { name: /evaluate transfer feasibility/i });
    fireEvent.click(simBtn);

    expect(await screen.findByText(/NON-CONTIGUOUS BLOCKS/i)).toBeInTheDocument();
    expect(screen.getByText(/CRITICAL RISK/i)).toBeInTheDocument();
    expect(screen.getByText(/Intervening Partitions Blocking Contiguous Extension/i)).toBeInTheDocument();
  });
});
