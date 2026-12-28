import { useShallow } from "zustand/react/shallow";
import React, { useEffect, useMemo, useState } from "react";
import { useAiHubStore } from "../../store/aiHubStore";
import { useSettingsStore } from "../../store/settingsStore";
import { QuotaBarChart, RadialGaugeMeter } from "../../components/charts";
import { Badge } from "../../components/ui/Badge";
import type { ClaudeKeyInput } from "../../bindings/ClaudeKeyInput";
import type { ClaudeKeyProfile } from "../../bindings/ClaudeKeyProfile";
import type { ClaudeKeyStatus } from "../../bindings/ClaudeKeyStatus";
import {
  AlertTriangle,
  CheckCircle2,
  Edit3,
  KeyRound,
  Mail,
  Plus,
  PowerOff,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
  X,
  Zap,
} from "lucide-react";

const statusBadgeVariant = (
  status: ClaudeKeyStatus
): "success" | "warning" | "danger" | "secondary" => {
  switch (status) {
    case "Healthy":
      return "success";
    case "Warning":
      return "warning";
    case "Exhausted":
    case "Invalid":
    case "Error":
      return "danger";
    default:
      return "secondary";
  }
};

const statusLabel = (status: ClaudeKeyStatus): string => {
  switch (status) {
    case "Healthy":
      return "Good";
    case "Warning":
      return "Running low";
    case "Exhausted":
      return "Used up";
    case "Invalid":
      return "Needs attention";
    case "Error":
      return "Check failed";
    default:
      return "Not checked";
  }
};

const formatTokens = (tokens: number | null): string => {
  if (tokens === null) return "Not checked";
  if (tokens >= 1_000_000) return `${(tokens / 1_000_000).toFixed(2)}M text units`;
  if (tokens >= 1_000) return `${Math.round(tokens / 1_000)}K text units`;
  return `${tokens} text units`;
};

const emptyForm: ClaudeKeyInput = {
  id: null,
  label: "",
  account_email: "",
  base_url: "https://api.ai.kodekloud.com",
  api_key: "",
  default_model: "claude-haiku-5-5",
  budget_usd: 0.5,
};

export const AiHubView: React.FC = () => {
  const { settings, updateSetting } = useSettingsStore(useShallow((s) => ({ settings: s.settings, updateSetting: s.updateSetting })));
  const {
    keys,
    loading,
    probingKeyId,
    probingAll,
    switchingKeyId,
    error,
    lastSwitch,
    lastProbe,
    loadKeys,
    upsertKey,
    deleteKey,
    probeKey,
    probeAllKeys,
    activateKey,
    autoSwitchHealthiest,
    clearError,
  } = useAiHubStore(useShallow((s) => ({ keys: s.keys, loading: s.loading, probingKeyId: s.probingKeyId, probingAll: s.probingAll, switchingKeyId: s.switchingKeyId, error: s.error, lastSwitch: s.lastSwitch, lastProbe: s.lastProbe, loadKeys: s.loadKeys, upsertKey: s.upsertKey, deleteKey: s.deleteKey, probeKey: s.probeKey, probeAllKeys: s.probeAllKeys, activateKey: s.activateKey, autoSwitchHealthiest: s.autoSwitchHealthiest, clearError: s.clearError })));

  const [modalOpen, setModalOpen] = useState(false);
  const [form, setForm] = useState<ClaudeKeyInput>(emptyForm);
  const [saving, setSaving] = useState(false);
  const [pendingDelete, setPendingDelete] = useState<ClaudeKeyProfile | null>(null);
  const [deleting, setDeleting] = useState(false);

  useEffect(() => {
    if (settings.enable_ai_hub) {
      void loadKeys();
    }
  }, [settings.enable_ai_hub, loadKeys]);

  const activeProfile = useMemo(
    () => keys.find((k) => k.is_active) ?? keys[0] ?? null,
    [keys]
  );

  const quotaChartData = useMemo(
    () =>
      keys.map((k) => ({
        name: k.label,
        remainingPct: k.last_remaining_pct,
        status: k.last_status,
      })),
    [keys]
  );

  const openCreateModal = () => {
    setForm({
      ...emptyForm,
      label: `KodeKloud #${keys.length + 1}`,
    });
    setModalOpen(true);
  };

  const openEditModal = (profile: ClaudeKeyProfile) => {
    setForm({
      id: profile.id,
      label: profile.label,
      account_email: profile.account_email,
      base_url: profile.base_url,
      api_key: "",
      default_model: profile.default_model,
      budget_usd: profile.budget_usd,
    });
    setModalOpen(true);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    const ok = await upsertKey(form);
    setSaving(false);
    if (ok) {
      setModalOpen(false);
      setForm(emptyForm);
    }
  };

  return (
    <div className="space-y-6">
      {/* Top HUD Banner */}
      <div className="hud-card p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <div className="h-10 w-10 rounded-xl border border-emerald-400/35 bg-emerald-500/10 shadow-glow grid place-items-center">
            <KeyRound className="w-5 h-5 text-[#00ff88]" aria-hidden="true" />
          </div>
          <div>
            <h2 className="text-base font-bold text-luminex-text tracking-tight">
              Claude account keys and usage
            </h2>
            <p className="text-xs text-luminex-textMuted">
              Check how much use is left, choose which saved key to use, and keep a backup when
              switching.
            </p>
          </div>
        </div>

        {settings.enable_ai_hub && (
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void autoSwitchHealthiest()}
              disabled={keys.length === 0 || switchingKeyId !== null}
              className="flex items-center gap-1.5 px-3 py-2 rounded-lg border border-cyan-400/40 bg-cyan-500/10 text-cyan-300 text-xs font-semibold hover:bg-cyan-500/20 disabled:opacity-40"
            >
              <Sparkles className="w-3.5 h-3.5" />
              <span>Choose key with most use left</span>
            </button>
            <button
              type="button"
              onClick={() => void probeAllKeys()}
              disabled={keys.length === 0 || probingAll}
              className="flex items-center gap-1.5 px-3 py-2 rounded-lg border border-emerald-500/30 bg-luminex-panelHover text-luminex-text text-xs font-semibold hover:border-[#00ff88] disabled:opacity-40"
            >
              <RefreshCw className={`w-3.5 h-3.5 text-[#00ff88] ${probingAll ? "animate-spin" : ""}`} />
              <span>Check all keys</span>
            </button>
            <button
              type="button"
              onClick={openCreateModal}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-[#00ff88] text-[#04110b] text-xs font-bold hover:opacity-90 shadow-glow"
            >
              <Plus className="w-4 h-4" />
              <span>Add access key</span>
            </button>
          </div>
        )}
      </div>

      {/* Kill-Switch Disabled State */}
      {!settings.enable_ai_hub ? (
        <div className="hud-card p-10 flex flex-col items-center justify-center text-center space-y-4">
          <PowerOff className="w-10 h-10 text-luminex-textMuted" />
          <div>
            <h3 className="text-sm font-bold text-luminex-text">
              Claude account keys are turned off
            </h3>
            <p className="text-xs text-luminex-textMuted mt-1 max-w-md">
              Turn this on to save Claude account keys, check their remaining usage, and choose
              which key to use.
            </p>
          </div>
          <button
            type="button"
            onClick={() => void updateSetting("enable_ai_hub", "true")}
            className="px-4 py-2 rounded-lg bg-[#00ff88] text-[#04110b] font-semibold text-xs hover:opacity-90 shadow-glow"
          >
            Turn on AI keys
          </button>
        </div>
      ) : (
        <div className="space-y-5">
          {/* Error Banner */}
          {error && (
            <div className="p-3.5 rounded-xl border border-red-500/40 bg-red-950/30 text-red-300 text-xs flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <AlertTriangle className="w-4 h-4 shrink-0" />
                <span>{error}</span>
              </div>
              <button
                type="button"
                onClick={clearError}
                className="text-red-300/80 hover:text-red-100"
                aria-label="Dismiss error"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
          )}

          {/* Switch / Probe Feedback Banner */}
          {lastSwitch && (
            <div className="p-3.5 rounded-xl border border-emerald-400/40 bg-emerald-500/10 text-[#00ff88] text-xs flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <CheckCircle2 className="w-4 h-4 shrink-0" />
                <span>
                  Now using <strong>{lastSwitch.label}</strong>
                </span>
              </div>
              {lastSwitch.backup_path && (
                <Badge variant="success" className="numeric">
                  Backup saved
                </Badge>
              )}
            </div>
          )}

          {lastProbe && (
            <div className="p-3 rounded-xl border border-cyan-500/25 bg-cyan-950/20 text-cyan-200 text-xs flex items-center justify-between gap-2">
              <span>
                Last check: <strong className="numeric">{lastProbe.message}</strong>
              </span>
              <Badge variant={statusBadgeVariant(lastProbe.status)}>{statusLabel(lastProbe.status)}</Badge>
            </div>
          )}

          {/* Bento Row: Active Key Radial Gauge + 5-Key Quota Bar Comparison */}
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
            <div className="hud-card p-5 flex flex-col items-center justify-between">
              <div className="w-full flex items-center justify-between mb-2">
                <span className="text-xs font-bold uppercase tracking-wider text-luminex-textMuted">
                  Selected key use
                </span>
                <Badge variant={activeProfile ? statusBadgeVariant(activeProfile.last_status) : "secondary"}>
                  {activeProfile ? statusLabel(activeProfile.last_status) : "No key chosen"}
                </Badge>
              </div>

              <RadialGaugeMeter
                value={activeProfile?.last_remaining_pct ?? null}
                label={activeProfile ? activeProfile.label : "No key chosen"}
                sublabel={
                  activeProfile
                    ? formatTokens(activeProfile.est_tokens_left)
                    : "Add a key"
                }
                accentColor="#00ff88"
                invertThresholds={true}
                size={172}
              />

              <div className="w-full mt-3 pt-3 border-t border-emerald-500/15 flex items-center justify-between text-[11px] text-luminex-textMuted numeric">
                <span>
                  Used:{" "}
                  {activeProfile?.last_spend_usd != null
                    ? `$${activeProfile.last_spend_usd.toFixed(4)}`
                    : "—"}
                </span>
                <span>
                  Limit: ${activeProfile ? activeProfile.budget_usd.toFixed(2) : "0.50"}
                </span>
              </div>
            </div>

            <div className="hud-card p-5 lg:col-span-2 flex flex-col justify-between">
              <div className="flex items-center justify-between mb-3">
                <div>
                  <h3 className="text-sm font-semibold text-luminex-text">
                    Use left for each key
                  </h3>
                  <p className="text-[11px] text-luminex-textMuted">
                    Compare how much use remains on each saved key.
                  </p>
                </div>
                <Badge variant="outline" className="numeric">
                  {keys.length} key{keys.length === 1 ? "" : "s"}
                </Badge>
              </div>
              <QuotaBarChart
                data={quotaChartData}
                height={195}
                emptyMessage="Add your account keys to compare how much use is left."
              />
            </div>
          </div>

          {/* Loading / Empty / Key Cards Grid */}
          {loading && keys.length === 0 ? (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
              {[1, 2].map((i) => (
                <div key={i} className="hud-card p-5 space-y-3">
                  <div className="h-4 w-36 skeleton rounded" />
                  <div className="h-3 w-52 skeleton rounded" />
                  <div className="h-8 w-full skeleton rounded" />
                </div>
              ))}
            </div>
          ) : keys.length === 0 ? (
            <div className="hud-card p-10 flex flex-col items-center justify-center text-center space-y-3">
              <ShieldCheck className="w-10 h-10 text-[#00ff88]/70" />
              <h3 className="text-sm font-bold text-luminex-text">
                No Claude account keys yet
              </h3>
              <p className="text-xs text-luminex-textMuted max-w-md">
                Add your keys here. They are saved on this PC and hidden on screen. A backup is
                kept when you switch keys.
              </p>
              <button
                type="button"
                onClick={openCreateModal}
                className="mt-1 px-4 py-2 rounded-lg bg-[#00ff88] text-[#04110b] font-bold text-xs hover:opacity-90 shadow-glow"
              >
                Add your first key
              </button>
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
              {keys.map((profile) => {
                const isProbing = probingKeyId === profile.id;
                const isSwitching = switchingKeyId === profile.id;
                const pct = profile.last_remaining_pct;

                return (
                  <div
                    key={profile.id}
                    className={`hud-card hud-card-interactive p-5 flex flex-col justify-between space-y-4 ${
                      profile.is_active ? "border-[#00ff88]/60 shadow-glow" : ""
                    }`}
                  >
                    <div className="space-y-2.5">
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <h3 className="text-sm font-bold text-luminex-text truncate">
                              {profile.label}
                            </h3>
                            {profile.is_active && (
                              <Badge variant="success">IN USE</Badge>
                            )}
                          </div>
                          {profile.account_email && (
                            <div className="flex items-center gap-1.5 text-[11px] text-luminex-textMuted mt-1 truncate">
                              <Mail className="w-3 h-3 text-cyan-400 shrink-0" />
                              <span className="truncate">{profile.account_email}</span>
                            </div>
                          )}
                        </div>
                        <Badge variant={statusBadgeVariant(profile.last_status)}>
                          {statusLabel(profile.last_status)}
                        </Badge>
                      </div>

                      <div className="rounded-lg border border-emerald-500/15 bg-[#05080d]/70 p-3 space-y-1.5 text-[11px] numeric">
                        <div className="flex items-center justify-between">
                          <span className="text-luminex-textMuted">Access key</span>
                          <span className="text-luminex-text font-semibold">
                            {profile.api_key_masked}
                          </span>
                        </div>
                        <div className="flex items-center justify-between">
                          <span className="text-luminex-textMuted">AI model</span>
                          <span className="text-cyan-300">{profile.default_model}</span>
                        </div>
                        <div className="flex items-center justify-between">
                          <span className="text-luminex-textMuted">Use left</span>
                          <span className="text-[#00ff88] font-bold">
                            {pct != null ? `${pct.toFixed(1)}%` : "Not checked"} ·{" "}
                            {formatTokens(profile.est_tokens_left)}
                          </span>
                        </div>
                      </div>
                    </div>

                    <div className="flex items-center justify-between gap-2 pt-2 border-t border-emerald-500/15">
                      <div className="flex items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() => void probeKey(profile.id)}
                          disabled={isProbing}
                          className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg border border-emerald-500/25 bg-luminex-panelHover text-xs text-luminex-text hover:border-[#00ff88] disabled:opacity-50"
                        >
                          <RefreshCw className={`w-3.5 h-3.5 text-cyan-400 ${isProbing ? "animate-spin" : ""}`} />
                          <span>Check use</span>
                        </button>
                        <button
                          type="button"
                          onClick={() => void activateKey(profile.id)}
                          disabled={isSwitching}
                          className={`flex items-center gap-1 px-3 py-1.5 rounded-lg text-xs font-bold transition-all disabled:opacity-50 ${
                            profile.is_active
                              ? "border border-emerald-400/40 bg-emerald-500/15 text-[#00ff88]"
                              : "bg-[#00ff88] text-[#04110b] hover:opacity-90"
                          }`}
                        >
                          <Zap className="w-3.5 h-3.5" />
                          <span>{profile.is_active ? "Use this key again" : "Use this key"}</span>
                        </button>
                      </div>

                      <div className="flex items-center gap-1">
                        <button
                          type="button"
                          onClick={() => openEditModal(profile)}
                          aria-label={`Edit ${profile.label}`}
                          className="p-1.5 rounded-lg border border-transparent text-luminex-textMuted hover:border-emerald-500/25 hover:text-luminex-text"
                        >
                          <Edit3 className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => setPendingDelete(profile)}
                          aria-label={`Delete ${profile.label}`}
                          className="p-1.5 rounded-lg border border-transparent text-luminex-textMuted hover:border-red-500/30 hover:text-red-400"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Add or edit an account key */}
      {modalOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={form.id ? "Edit Claude account key" : "Add Claude account key"}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
        >
          <div className="hud-card w-full max-w-md p-6 space-y-4 border-emerald-400/40 shadow-glow">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold text-luminex-text">
                {form.id ? "Edit account key" : "Add Claude account key"}
              </h3>
              <button
                type="button"
                onClick={() => setModalOpen(false)}
                aria-label="Close modal"
                className="text-luminex-textMuted hover:text-luminex-text"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <form onSubmit={(e) => void handleSubmit(e)} className="space-y-3 text-xs">
              {error && (
                <div
                  role="alert"
                  className="p-2.5 rounded-lg border border-red-500/40 bg-red-950/30 text-red-300 text-xs flex items-center gap-2"
                >
                  <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                  <span>{error}</span>
                </div>
              )}
              <div>
                <label className="block text-luminex-textMuted mb-1">Name</label>
                <input
                  type="text"
                  required
                  value={form.label}
                  onChange={(e) => setForm({ ...form, label: e.target.value })}
                  placeholder="KodeKloud #1"
                  className="w-full rounded-lg border border-emerald-500/25 bg-[#05080d] px-3 py-2 text-luminex-text focus:border-[#00ff88] focus:outline-none"
                />
              </div>

              <div>
                <label className="block text-luminex-textMuted mb-1">Account email</label>
                <input
                  type="email"
                  value={form.account_email}
                  onChange={(e) => setForm({ ...form, account_email: e.target.value })}
                  placeholder="account1@gmail.com"
                  className="w-full rounded-lg border border-emerald-500/25 bg-[#05080d] px-3 py-2 text-luminex-text focus:border-[#00ff88] focus:outline-none"
                />
              </div>

              <div>
                <label className="block text-luminex-textMuted mb-1">
                  Access key {form.id ? "(leave blank to keep the current key)" : "(saved on this PC)"}
                </label>
                <input
                  type="password"
                  required={!form.id}
                  value={form.api_key}
                  onChange={(e) => setForm({ ...form, api_key: e.target.value })}
                  placeholder="sk-..."
                  className="w-full rounded-lg border border-emerald-500/25 bg-[#05080d] px-3 py-2 text-luminex-text numeric focus:border-[#00ff88] focus:outline-none"
                />
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="block text-luminex-textMuted mb-1">AI model</label>
                  <input
                    type="text"
                    value={form.default_model}
                    onChange={(e) => setForm({ ...form, default_model: e.target.value })}
                    className="w-full rounded-lg border border-emerald-500/25 bg-[#05080d] px-3 py-2 text-luminex-text numeric focus:border-[#00ff88] focus:outline-none"
                  />
                </div>
                <div>
                  <label className="block text-luminex-textMuted mb-1">Spending limit (USD)</label>
                  <input
                    type="number"
                    step="0.05"
                    min="0.05"
                    value={form.budget_usd ?? 0.5}
                    onChange={(e) =>
                      setForm({ ...form, budget_usd: Number(e.target.value) || 0.5 })
                    }
                    className="w-full rounded-lg border border-emerald-500/25 bg-[#05080d] px-3 py-2 text-luminex-text numeric focus:border-[#00ff88] focus:outline-none"
                  />
                </div>
              </div>

              <div>
                <label className="block text-luminex-textMuted mb-1">Service website address</label>
                <input
                  type="url"
                  required
                  value={form.base_url}
                  onChange={(e) => setForm({ ...form, base_url: e.target.value })}
                  className="w-full rounded-lg border border-emerald-500/25 bg-[#05080d] px-3 py-2 text-luminex-text numeric focus:border-[#00ff88] focus:outline-none"
                />
              </div>

              <div className="flex items-center justify-end gap-2 pt-3 border-t border-emerald-500/15">
                <button
                  type="button"
                  onClick={() => setModalOpen(false)}
                  className="px-3.5 py-2 rounded-lg border border-emerald-500/25 text-luminex-textMuted hover:text-luminex-text"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  disabled={saving}
                  className="px-4 py-2 rounded-lg bg-[#00ff88] text-[#04110b] font-bold hover:opacity-90 disabled:opacity-50"
                >
                  {saving ? "Saving…" : "Save key"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Confirm delete key modal (A-27) */}
      {pendingDelete && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Delete Claude account key"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
        >
          <div className="hud-card w-full max-w-sm p-6 space-y-4 border-red-500/40">
            <div className="flex items-center gap-2 text-red-400">
              <AlertTriangle className="w-5 h-5 shrink-0" />
              <h3 className="text-sm font-bold text-luminex-text">Delete account key?</h3>
            </div>
            <p className="text-xs text-luminex-textMuted leading-relaxed">
              Remove <strong className="text-luminex-text">{pendingDelete.label}</strong> (
              <span className="numeric">{pendingDelete.api_key_masked}</span>) from this PC? You
              will need to re-enter the key if you want to use it again.
            </p>
            <div className="flex items-center justify-end gap-2 pt-2 border-t border-emerald-500/15">
              <button
                type="button"
                onClick={() => setPendingDelete(null)}
                disabled={deleting}
                className="px-3.5 py-2 rounded-lg border border-emerald-500/25 text-xs text-luminex-textMuted hover:text-luminex-text disabled:opacity-50"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={deleting}
                onClick={async () => {
                  setDeleting(true);
                  await deleteKey(pendingDelete.id);
                  setDeleting(false);
                  setPendingDelete(null);
                }}
                className="px-4 py-2 rounded-lg bg-red-600 text-white text-xs font-bold hover:bg-red-500 disabled:opacity-50"
              >
                {deleting ? "Deleting…" : "Confirm delete"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
