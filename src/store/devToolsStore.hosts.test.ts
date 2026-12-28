import { describe, it, expect, vi, beforeEach } from "vitest";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

import { useDevToolsStore } from "./devToolsStore";
import type { HostsProfile } from "../bindings/HostsProfile";

const initialProfiles: HostsProfile[] = [
  {
    name: "Local Dev",
    enabled: true,
    rules: [
      { ip: "127.0.0.1", hostname: "api.local", enabled: true },
      { ip: "127.0.0.1", hostname: "app.local", enabled: true },
    ],
  },
  {
    name: "Staging Override",
    enabled: false,
    rules: [{ ip: "192.168.1.100", hostname: "staging.internal", enabled: true }],
  },
];

describe("devToolsStore hosts rollback on save failure", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    Object.defineProperty(window, "__TAURI_INTERNALS__", { value: {}, configurable: true });
    useDevToolsStore.setState({
      hostsProfiles: structuredClone(initialProfiles),
      hostsError: null,
    });
  });

  const rejectSave = () => {
    invokeMock.mockRejectedValue({ code: "IO", message: "save failed" });
  };

  it("reverts toggleProfileActive when save_hosts_profiles rejects", async () => {
    rejectSave();
    await useDevToolsStore.getState().toggleProfileActive("Local Dev");
    expect(useDevToolsStore.getState().hostsProfiles).toEqual(initialProfiles);
    expect(useDevToolsStore.getState().hostsError).toBe("save failed");
    expect(invokeMock).toHaveBeenCalledWith("save_hosts_profiles", expect.anything());
  });

  it("reverts addHostsRule when save_hosts_profiles rejects", async () => {
    rejectSave();
    await useDevToolsStore.getState().addHostsRule("Local Dev", "127.0.0.1", "new.local");
    expect(useDevToolsStore.getState().hostsProfiles).toEqual(initialProfiles);
    expect(useDevToolsStore.getState().hostsError).toBe("save failed");
  });

  it("reverts removeHostsRule when save_hosts_profiles rejects", async () => {
    rejectSave();
    await useDevToolsStore.getState().removeHostsRule("Local Dev", "api.local");
    expect(useDevToolsStore.getState().hostsProfiles).toEqual(initialProfiles);
    expect(useDevToolsStore.getState().hostsError).toBe("save failed");
  });

  it("reverts addNewProfile when save_hosts_profiles rejects", async () => {
    rejectSave();
    await useDevToolsStore.getState().addNewProfile("Fresh Profile");
    expect(useDevToolsStore.getState().hostsProfiles).toEqual(initialProfiles);
    expect(useDevToolsStore.getState().hostsError).toBe("save failed");
  });
});
