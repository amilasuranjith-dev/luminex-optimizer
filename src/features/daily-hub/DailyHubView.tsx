import React, { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import {
  AlertTriangle,
  CheckCircle2,
  Cloud,
  FileText,
  Power,
  RefreshCw,
  Save,
  Target,
  X,
} from "lucide-react";
import { RadialGaugeMeter } from "../../components/charts/RadialGaugeMeter";
import { Badge } from "../../components/ui/Badge";
import type { VpnServerInput } from "../../bindings/VpnServerInput";
import { useDailyHubStore } from "../../store/dailyHubStore";
import { useSettingsStore } from "../../store/settingsStore";

const DisabledCard: React.FC<{ onEnable: () => void }> = ({ onEnable }) => (
  <div className="hud-card p-10 flex flex-col items-center justify-center text-center space-y-4">
    <Power className="w-10 h-10 text-luminex-textMuted" aria-hidden="true" />
    <h3 className="text-sm font-bold text-luminex-text">Daily planning is turned off</h3>
    <p className="text-xs text-luminex-textMuted max-w-md">
      Turn it on to edit today's plan and check your saved VPN data use.
    </p>
    <button
      type="button"
      onClick={onEnable}
      className="px-4 py-2 rounded-lg bg-[#00ff88] text-[#04110b] font-bold text-xs hover:opacity-90"
    >
      Turn on daily planning
    </button>
  </div>
);

export const DailyHubView: React.FC = () => {
  const { settings, loadSettings, updateSetting } = useSettingsStore(
    useShallow((state) => ({
      settings: state.settings,
      loadSettings: state.loadSettings,
      updateSetting: state.updateSetting,
    }))
  );
  const {
    status,
    focus,
    goals,
    servers,
    loading,
    saving,
    probingServerId,
    focusLoaded,
    focusError,
    error,
    clearError,
    load,
    saveToday,
    toggleGoal,
    saveVpnServer,
    probeVpnServer,
  } = useDailyHubStore(
    useShallow((state) => ({
      status: state.status,
      focus: state.focus,
      goals: state.goals,
      servers: state.servers,
      loading: state.loading,
      saving: state.saving,
      probingServerId: state.probingServerId,
      focusLoaded: state.focusLoaded,
      focusError: state.focusError,
      error: state.error,
      clearError: state.clearError,
      load: state.load,
      saveToday: state.saveToday,
      toggleGoal: state.toggleGoal,
      saveVpnServer: state.saveVpnServer,
      probeVpnServer: state.probeVpnServer,
    }))
  );
  const [todayDraft, setTodayDraft] = useState("");
  const [serverEditors, setServerEditors] = useState<Record<string, VpnServerInput>>({});

  useEffect(() => {
    void loadSettings();
  }, [loadSettings]);

  useEffect(() => {
    if (settings.enable_daily_hub) void load();
  }, [settings.enable_daily_hub, load]);

  useEffect(() => {
    setTodayDraft(focus?.text ?? "");
  }, [focus?.text]);

  if (!settings.enable_daily_hub) {
    return <DisabledCard onEnable={() => void updateSetting("enable_daily_hub", "true")} />;
  }

  const editorFor = (server: (typeof servers)[number]): VpnServerInput =>
    serverEditors[server.id] ?? {
      id: server.id,
      label: server.label,
      host: server.host,
      port: server.port,
      ssh_user: server.ssh_user,
      monthly_cap_gb: server.monthly_cap_gb,
    };

  const updateEditor = (input: VpnServerInput): void => {
    setServerEditors((current) => ({ ...current, [input.id]: input }));
  };

  const saveAndProbe = async (input: VpnServerInput): Promise<void> => {
    const saved = await saveVpnServer(input);
    if (saved) await probeVpnServer(input.id);
  };

  return (
    <div className="space-y-6">
      <div className="hud-card p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <Target className="w-5 h-5 text-[#00ff88]" aria-hidden="true" />
          <div>
            <h2 className="text-base font-bold text-luminex-text tracking-tight">Your day</h2>
            <p className="text-xs text-luminex-textMuted">Today's plan, goals, and VPN data use.</p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {status && <Badge variant={status.enabled ? "success" : "secondary"}>{status.enabled ? "READY" : "OFF"}</Badge>}
          <button
            type="button"
            onClick={() => void load()}
            disabled={loading}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg border border-emerald-500/30 bg-luminex-panelHover text-luminex-text text-xs font-semibold hover:border-[#00ff88] disabled:opacity-40"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} aria-hidden="true" />
            Refresh
          </button>
        </div>
      </div>

      <div className="hud-card px-4 py-3 flex flex-wrap items-center gap-2 text-[11px] text-luminex-textMuted">
        <FileText className="w-4 h-4 text-cyan-300" aria-hidden="true" />
        <span>Daily notes folder</span>
        <code className="font-mono text-luminex-text">{status?.career_hub_root ?? "Resolving configured root…"}</code>
        <span className="ml-auto">Choose this folder in Writing Studio settings.</span>
      </div>

      {error && (
        <div role="alert" className="hud-card p-4 flex items-start justify-between gap-3 border-red-400/40">
          <div className="flex items-start gap-2 text-sm text-red-300">
            <AlertTriangle className="w-4 h-4 mt-0.5 shrink-0" aria-hidden="true" />
            <span>{error}</span>
          </div>
          <button type="button" onClick={clearError} aria-label="Dismiss error" className="text-luminex-textMuted hover:text-luminex-text">
            <X className="w-4 h-4" aria-hidden="true" />
          </button>
        </div>
      )}

      {loading && !focus && (
        <div className="hud-card p-10 text-center text-sm text-luminex-textMuted">Loading your day…</div>
      )}

      {!loading && error && !focus && (
        <div className="hud-card p-8 text-center text-sm text-luminex-textMuted">
          Could not open your daily notes. Check the folder above or try again.
        </div>
      )}

      <div className="grid grid-cols-1 xl:grid-cols-2 gap-6">
        <section className="hud-card p-5 space-y-4" aria-labelledby="today-title">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-luminex-text">
              <FileText className="w-4 h-4 text-[#00ff88]" aria-hidden="true" />
              <h3 id="today-title">Today's two priorities</h3>
            </div>
            {focus?.missing && <Badge variant="warning">NOT CREATED YET</Badge>}
          </div>
          {focus?.rule_of_two_warning && (
            <p className="text-[11px] text-amber-300">{focus.rule_of_two_warning}</p>
          )}
          {focus?.truncated && (
            <p role="status" className="text-[11px] text-amber-300">
              This file is too large to safely edit. Saving is turned off so no text is lost.
            </p>
          )}
          <textarea
            aria-label="Today's plan"
            rows={14}
            maxLength={65536}
            value={todayDraft}
            onChange={(event) => setTodayDraft(event.currentTarget.value)}
            className="w-full rounded-md bg-black/35 border border-emerald-500/20 p-3 text-xs leading-relaxed text-luminex-text font-mono focus:border-emerald-400/60 focus:outline-none"
            placeholder={"# Today\n- [ ] Main work task: ...\n- [ ] Freelance or creative task: ..."}
          />
          {focus?.missing && (
            <p className="text-[11px] text-luminex-textMuted">Your daily plan has not been created yet. Saving will create it.</p>
          )}
          {!focus?.missing && !focus?.text && (
            <p className="text-[11px] text-luminex-textMuted">Your plan is empty. Add your two priorities above.</p>
          )}
          {(focusError || (!focusLoaded && !loading)) && (
            <p role="status" className="text-[11px] text-amber-300">
              {focusError ?? "Today's plan has not loaded yet."} Saving is disabled until TODAY.md loads so existing notes cannot be overwritten.
            </p>
          )}
          <button
            type="button"
            onClick={() => void saveToday(todayDraft)}
            disabled={saving || loading || !focusLoaded || Boolean(focusError) || Boolean(focus?.truncated)}
            className="flex items-center gap-2 px-3 py-2 rounded-lg border border-emerald-400/35 bg-emerald-500/10 text-[#00ff88] text-xs font-semibold hover:bg-emerald-500/20 disabled:opacity-40"
          >
            <Save className="w-3.5 h-3.5" aria-hidden="true" />
            {saving ? "Saving…" : "Save today's plan"}
          </button>
        </section>

        <section className="hud-card p-5 space-y-4" aria-labelledby="goals-title">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-luminex-text">
              <CheckCircle2 className="w-4 h-4 text-[#00ff88]" aria-hidden="true" />
              <h3 id="goals-title">Your goals</h3>
            </div>
            {goals?.missing && <Badge variant="warning">NOT CREATED YET</Badge>}
          </div>
          {goals?.truncated && (
            <p role="status" className="text-[11px] text-amber-300">
              This file is too large to safely edit. Goal checkboxes are turned off so no text is lost.
            </p>
          )}
          {!goals?.goals.length && (
            <p className="text-xs text-luminex-textMuted">
              {goals?.missing ? "Your goals list has not been created yet." : "No goals found in your list."}
            </p>
          )}
          <div className="max-h-[390px] overflow-y-auto divide-y divide-emerald-500/10">
            {goals?.goals.map((goal) => (
              <label key={goal.line_index} className="flex items-start gap-3 py-3 text-xs text-luminex-text">
                <input
                  type="checkbox"
                  checked={goal.checked}
                  disabled={Boolean(goals.truncated)}
                  onChange={() => void toggleGoal(goal.line_index, goal.text)}
                  className="mt-0.5 accent-[#00ff88]"
                />
                <span className={goal.checked ? "text-luminex-textMuted line-through" : ""}>{goal.text}</span>
              </label>
            ))}
          </div>
        </section>
      </div>

      <section className="space-y-4" aria-labelledby="vpn-title">
        <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-luminex-text">
          <Cloud className="w-4 h-4 text-cyan-300" aria-hidden="true" />
          <h3 id="vpn-title">VPN data use</h3>
          <span className="ml-auto text-[10px] font-normal text-luminex-textMuted">Monthly limit: 95 GB</span>
        </div>
        <p className="text-[11px] text-luminex-textMuted">
          Check how much data your secure VPN connection has used. This does not change server settings.
        </p>
        {!servers.length && !loading && (
          <div className="hud-card p-6 text-center text-xs text-luminex-textMuted">No VPN servers have been saved yet.</div>
        )}
        <div className="grid grid-cols-1 xl:grid-cols-2 gap-4">
          {servers.map((server) => {
            const editor = editorFor(server);
            const used = server.last_used_gb;
            const percentage =
              used !== null && Number.isFinite(used) && editor.monthly_cap_gb > 0
                ? (used / editor.monthly_cap_gb) * 100
                : null;
            const probing = probingServerId === server.id;
            return (
              <article key={server.id} className="hud-card p-5 grid grid-cols-1 md:grid-cols-[1fr_auto] gap-4">
                <div className="space-y-3">
                  <div className="flex items-center justify-between gap-2">
                    <h4 className="text-sm font-semibold text-luminex-text">{server.label}</h4>
                    <Badge variant={server.last_error ? "danger" : "cyan"}>
                      {server.last_error ? "CHECK FAILED" : server.last_checked_ms ? "LAST CHECKED" : "NOT CHECKED"}
                    </Badge>
                  </div>
                  <div className="grid grid-cols-2 gap-2">
                    <label className="space-y-1">
                      <span className="block text-[10px] text-luminex-textMuted">Server name</span>
                      <input
                        aria-label={`${server.label} label`}
                        value={editor.label}
                        onChange={(event) => updateEditor({ ...editor, label: event.currentTarget.value })}
                        className="w-full rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text"
                      />
                    </label>
                    <label className="space-y-1">
                      <span className="block text-[10px] text-luminex-textMuted">Server address</span>
                      <input
                        aria-label={`${server.label} server address`}
                        value={editor.host}
                        onChange={(event) => updateEditor({ ...editor, host: event.currentTarget.value })}
                        className="w-full rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text font-mono"
                      />
                    </label>
                    <label className="space-y-1">
                      <span className="block text-[10px] text-luminex-textMuted">Server username</span>
                      <input
                        aria-label={`${server.label} server username`}
                        value={editor.ssh_user}
                        onChange={(event) => updateEditor({ ...editor, ssh_user: event.currentTarget.value })}
                        className="w-full rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text font-mono"
                      />
                    </label>
                    <label className="space-y-1">
                      <span className="block text-[10px] text-luminex-textMuted">Connection number</span>
                      <input
                        type="number"
                        min={1}
                        max={65535}
                        aria-label={`${server.label} connection number`}
                        value={editor.port}
                        onChange={(event) => updateEditor({ ...editor, port: Number(event.currentTarget.value) })}
                        className="w-full rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text font-mono"
                      />
                    </label>
                  </div>
                  <p className="text-[10px] text-luminex-textMuted">
                    {editor.ssh_user.trim()
                      ? "The app checks the server's identity and uses your saved secure connection key."
                      : "Enter and save the server username before checking data use."}
                  </p>
                  {server.last_error && <p role="status" className="text-[11px] text-red-300">{server.last_error}</p>}
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      onClick={() => void saveVpnServer(editor)}
                      className="px-3 py-1.5 rounded-lg border border-emerald-500/25 bg-luminex-panelHover text-xs text-luminex-text hover:border-emerald-400/50"
                    >
                      Save server details
                    </button>
                    <button
                      type="button"
                      onClick={() => void saveAndProbe(editor)}
                      disabled={probing || !editor.ssh_user.trim()}
                      className="px-3 py-1.5 rounded-lg border border-cyan-400/35 bg-cyan-500/10 text-xs font-semibold text-cyan-300 hover:bg-cyan-500/20 disabled:opacity-40"
                    >
                      {probing ? "Checking…" : "Save and check use"}
                    </button>
                  </div>
                </div>
                <div className="flex items-center justify-center">
                  <RadialGaugeMeter
                    value={percentage}
                    max={100}
                    label={server.label}
                    unit="%"
                    sublabel={`${used === null ? "—" : used.toFixed(2)} / ${editor.monthly_cap_gb.toFixed(2)} GB`}
                    invertThresholds={false}
                  />
                </div>
              </article>
            );
          })}
        </div>
      </section>
    </div>
  );
};
