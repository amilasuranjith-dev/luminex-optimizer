import React, { useEffect, useMemo, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import {
  AlertTriangle,
  Briefcase,
  CheckCircle2,
  Clapperboard,
  Copy,
  FolderOpen,
  KeyRound,
  MessageSquare,
  Power,
  RefreshCw,
  Save,
  Sparkles,
  X,
} from "lucide-react";
import {
  useAiStudioStore,
  type PipelineStage,
  type StudioLanguage,
  type StudioPlatform,
} from "../../store/aiStudioStore";
import { useSettingsStore } from "../../store/settingsStore";
import { Badge } from "../../components/ui/Badge";
import type { AiStudioConfig } from "../../bindings/AiStudioConfig";
import type { StudioDraft } from "../../bindings/StudioDraft";

type OutputTab = "linkedin" | "social" | "reel";

const TAB_META: Record<OutputTab, { label: string; icon: React.ComponentType<{ className?: string }> }> = {
  linkedin: { label: "LinkedIn", icon: Briefcase },
  social: { label: "FB / IG", icon: MessageSquare },
  reel: { label: "Reel", icon: Clapperboard },
};

const PLATFORMS: StudioPlatform[] = ["All", "LinkedIn", "Social", "Reel"];
const LANGUAGES: StudioLanguage[] = ["English", "Singlish"];
const STAGE_ORDER: PipelineStage[] = ["harvesting", "compressing", "drafting", "done"];

const formatBytes = (bytes: number): string => {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
};

const formatWhen = (ms: number): string => {
  if (!Number.isFinite(ms) || ms <= 0) return "Unknown time";
  return new Date(ms).toLocaleString();
};

const stepState = (stage: PipelineStage, step: PipelineStage): "done" | "active" | "idle" | "failed" => {
  if (stage === "error") return "idle";
  if (stage === "done") return "done";
  const current = STAGE_ORDER.indexOf(stage);
  const target = STAGE_ORDER.indexOf(step);
  if (current < 0 || target < 0) return "idle";
  if (target < current) return "done";
  if (target === current) return "active";
  return "idle";
};

const copyText = async (text: string): Promise<boolean> => {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
};

const draftTextFor = (draft: StudioDraft, tab: OutputTab): string | null => {
  if (tab === "linkedin") return draft.linkedin;
  if (tab === "social") return draft.social;
  return draft.reel;
};

const DisabledCard: React.FC<{ onEnable: () => void }> = ({ onEnable }) => (
  <div className="hud-card p-10 flex flex-col items-center justify-center text-center space-y-4">
    <Power className="w-10 h-10 text-luminex-textMuted" aria-hidden="true" />
    <h3 className="text-sm font-bold text-luminex-text">AI writing tools are turned off</h3>
    <p className="text-xs text-luminex-textMuted max-w-md">
      Turn them on to gather your notes and project history and create draft posts.
    </p>
    <button
      onClick={onEnable}
      className="px-4 py-2 rounded-lg bg-[#00ff88] text-[#04110b] font-bold text-xs hover:opacity-90"
    >
      Turn on AI writing
    </button>
  </div>
);

export const AiStudioView: React.FC = () => {
  const { settings, updateSetting } = useSettingsStore(
    useShallow((s) => ({ settings: s.settings, updateSetting: s.updateSetting }))
  );
  const {
    status,
    preview,
    hooks,
    draft,
    drafts,
    language,
    platform,
    stage,
    loading,
    saving,
    error,
    lastSave,
    clearError,
    setLanguage,
    setPlatform,
    loadStatus,
    saveConfig,
    saveGeminiKey,
    previewContext,
    runPipeline,
    saveDraft,
  } = useAiStudioStore(
    useShallow((s) => ({
      status: s.status,
      preview: s.preview,
      hooks: s.hooks,
      draft: s.draft,
      drafts: s.drafts,
      language: s.language,
      platform: s.platform,
      stage: s.stage,
      loading: s.loading,
      saving: s.saving,
      error: s.error,
      lastSave: s.lastSave,
      clearError: s.clearError,
      setLanguage: s.setLanguage,
      setPlatform: s.setPlatform,
      loadStatus: s.loadStatus,
      saveConfig: s.saveConfig,
      saveGeminiKey: s.saveGeminiKey,
      previewContext: s.previewContext,
      runPipeline: s.runPipeline,
      saveDraft: s.saveDraft,
    }))
  );

  const [vault, setVault] = useState("");
  const [model, setModel] = useState("");
  const [careerRoot, setCareerRoot] = useState("");
  const [projectsText, setProjectsText] = useState("");
  const [configDirty, setConfigDirty] = useState(false);
  const [geminiKey, setGeminiKey] = useState("");
  const [tab, setTab] = useState<OutputTab>("linkedin");
  const [fileStem, setFileStem] = useState("");
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (settings.enable_ai_studio) {
      void loadStatus();
    }
  }, [settings.enable_ai_studio, loadStatus]);

  useEffect(() => {
    // Preserve unsaved local folder/model edits when status refreshes (e.g., saving Gemini key) (A-28).
    if (status && !configDirty) {
      setVault(status.config.learning_vault_path);
      setModel(status.config.gemini_model);
      setCareerRoot(status.config.career_hub_root);
      setProjectsText(status.config.projects.join("\n"));
    }
  }, [status, configDirty]);

  const projects = useMemo(
    () =>
      projectsText
        .split("\n")
        .map((line) => line.trim())
        .filter((line) => line.length > 0),
    [projectsText]
  );

  const availableTabs = useMemo<OutputTab[]>(() => {
    if (!draft) return [];
    return (["linkedin", "social", "reel"] as OutputTab[]).filter((t) => draftTextFor(draft, t) !== null);
  }, [draft]);

  const activeTab: OutputTab | null = availableTabs.includes(tab) ? tab : availableTabs[0] ?? null;
  const activeText = draft && activeTab ? draftTextFor(draft, activeTab) : null;

  if (!settings.enable_ai_studio) {
    return <DisabledCard onEnable={() => void updateSetting("enable_ai_studio", "true")} />;
  }

  const handleSaveConfig = async (): Promise<void> => {
    const config: AiStudioConfig = {
      learning_vault_path: vault.trim(),
      gemini_model: model.trim(),
      career_hub_root: careerRoot.trim(),
      projects,
    };
    const ok = await saveConfig(config);
    if (ok) {
      setConfigDirty(false);
    }
  };

  const handleSaveKey = async (): Promise<void> => {
    const ok = await saveGeminiKey(geminiKey);
    if (ok) setGeminiKey("");
  };

  const handleCopy = async (): Promise<void> => {
    if (!activeText) return;
    const ok = await copyText(activeText);
    setCopied(ok);
    if (ok) window.setTimeout(() => setCopied(false), 1500);
  };

  const handleSave = async (): Promise<void> => {
    if (!activeText || !activeTab) return;
    const stem = fileStem.trim() || `${activeTab}-${new Date().toISOString().slice(0, 10)}`;
    await saveDraft(stem, activeText);
  };

  const running = stage === "harvesting" || stage === "compressing" || stage === "drafting";

  return (
    <div className="space-y-6">
      <div className="hud-card p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <Sparkles className="w-5 h-5 text-[#00ff88]" aria-hidden="true" />
          <div>
            <h2 className="text-base font-bold text-luminex-text tracking-tight">AI Writing Studio</h2>
            <p className="text-xs text-luminex-textMuted">
              Create social posts and short video scripts from your notes and project history.
              Drafts are saved to CAREER-HUB/posts.
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Badge variant={status?.has_gemini_key ? "success" : "warning"}>
            Gemini access {status?.has_gemini_key ? status.gemini_key_masked ?? "key saved" : "key needed"}
          </Badge>
          <Badge variant={status?.active_claude_label ? "cyan" : "warning"}>
            Claude {status?.active_claude_label ?? "no key chosen"}
          </Badge>
          <button
            onClick={() => void loadStatus()}
            disabled={loading}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg border border-emerald-500/30 bg-luminex-panelHover text-luminex-text text-xs font-semibold hover:border-[#00ff88] disabled:opacity-40"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} aria-hidden="true" />
            Refresh
          </button>
        </div>
      </div>

      {error && (
        <div role="alert" className="hud-card p-4 flex items-start justify-between gap-3 border-red-400/40">
          <div className="flex items-start gap-2 text-sm text-red-300">
            <AlertTriangle className="w-4 h-4 mt-0.5 shrink-0" aria-hidden="true" />
            <span>{error}</span>
          </div>
          <button onClick={clearError} aria-label="Dismiss error" className="text-luminex-textMuted hover:text-luminex-text">
            <X className="w-4 h-4" />
          </button>
        </div>
      )}

      {!status && loading && (
        <div className="hud-card p-10 text-center text-sm text-luminex-textMuted">Loading writing tools…</div>
      )}

      <div className="grid grid-cols-1 xl:grid-cols-3 gap-6">
        {/* Configuration */}
        <div className="hud-card p-5 space-y-4">
          <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-luminex-text">
            <FolderOpen className="w-4 h-4 text-[#00ff88]" aria-hidden="true" />
            Notes and access keys
          </div>
          <label className="block space-y-1">
            <span className="text-[11px] text-luminex-textMuted">Learning notes folder</span>
            <input
              value={vault}
              onChange={(e) => {
                setVault(e.target.value);
                setConfigDirty(true);
              }}
              className="w-full rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text"
            />
          </label>
          <label className="block space-y-1">
            <span className="text-[11px] text-luminex-textMuted">Daily notes folder</span>
            <input
              value={careerRoot}
              onChange={(e) => {
                setCareerRoot(e.target.value);
                setConfigDirty(true);
              }}
              className="w-full rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text"
            />
          </label>
          <label className="block space-y-1">
            <span className="text-[11px] text-luminex-textMuted">Gemini writing model</span>
            <input
              value={model}
              placeholder="gemini-3.6-flash"
              onChange={(e) => {
                setModel(e.target.value);
                setConfigDirty(true);
              }}
              className="w-full rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text"
            />
          </label>
          <label className="block space-y-1">
            <span className="text-[11px] text-luminex-textMuted">Project folders (one per line)</span>
            <textarea
              rows={4}
              value={projectsText}
              onChange={(e) => {
                setProjectsText(e.target.value);
                setConfigDirty(true);
              }}
              className="w-full rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text font-mono"
            />
          </label>
          <button
            onClick={() => void handleSaveConfig()}
            className="w-full px-3 py-2 rounded-lg border border-cyan-400/40 bg-cyan-500/10 text-cyan-300 text-xs font-semibold hover:bg-cyan-500/20"
          >
            Save folders
          </button>

          <div className="pt-3 border-t border-emerald-500/15 space-y-2">
            <div className="flex items-center gap-2 text-[11px] text-luminex-textMuted">
              <KeyRound className="w-3.5 h-3.5" aria-hidden="true" />
              Gemini access key (saved on this PC and hidden)
            </div>
            <input
              type="password"
              autoComplete="off"
              value={geminiKey}
              onChange={(e) => setGeminiKey(e.target.value)}
              placeholder={status?.has_gemini_key ? "Replace saved key" : "Enter your Gemini key"}
              className="w-full rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text"
            />
            <div className="flex gap-2">
              <button
                onClick={() => void handleSaveKey()}
                disabled={geminiKey.trim().length === 0}
                className="flex-1 px-3 py-2 rounded-lg border border-emerald-500/30 text-xs text-luminex-text hover:border-[#00ff88] disabled:opacity-40"
              >
                Save key
              </button>
              <button
                onClick={() => void saveGeminiKey("")}
                disabled={!status?.has_gemini_key}
                className="px-3 py-2 rounded-lg border border-red-400/30 text-xs text-red-300 disabled:opacity-40"
              >
                Remove
              </button>
            </div>
          </div>
        </div>

        {/* Pipeline + context + output */}
        <div className="xl:col-span-2 space-y-6">
          <div className="hud-card p-5 space-y-4">
            <div className="flex flex-wrap items-end gap-3">
              <label className="space-y-1">
                <span className="block text-[11px] text-luminex-textMuted">Language</span>
                <select
                  value={language}
                  onChange={(e) => setLanguage(e.target.value as StudioLanguage)}
                  className="rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text"
                >
                  {LANGUAGES.map((l) => (
                    <option key={l} value={l}>
                      {l}
                    </option>
                  ))}
                </select>
              </label>
              <label className="space-y-1">
                <span className="block text-[11px] text-luminex-textMuted">Where to post</span>
                <select
                  value={platform}
                  onChange={(e) => setPlatform(e.target.value as StudioPlatform)}
                  className="rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text"
                >
                  {PLATFORMS.map((p) => (
                    <option key={p} value={p}>
                      {p}
                    </option>
                  ))}
                </select>
              </label>
              <button
                onClick={() => void previewContext(projects)}
                disabled={running}
                className="px-3 py-2 rounded-lg border border-emerald-500/30 bg-luminex-panelHover text-xs text-luminex-text hover:border-[#00ff88] disabled:opacity-40"
              >
                Preview what will be used
              </button>
              <button
                onClick={() => void runPipeline(projects)}
                disabled={running}
                className="px-4 py-2 rounded-lg bg-[#00ff88] text-[#04110b] font-bold text-xs hover:opacity-90 disabled:opacity-40"
              >
                {running ? "Creating drafts…" : "Create drafts"}
              </button>
            </div>

            <ol className="grid grid-cols-2 md:grid-cols-4 gap-2 text-[11px]" aria-label="Draft progress">
              {[
                { key: "harvesting" as const, label: "1. Gather information" },
                { key: "compressing" as const, label: "2. Prepare notes" },
                { key: "drafting" as const, label: "3. Write drafts" },
                { key: "done" as const, label: "4. Ready" },
              ].map((step) => {
                const state = stepState(stage, step.key);
                const color =
                  state === "done"
                    ? "text-[#00ff88] border-emerald-400/40"
                    : state === "active"
                    ? "text-cyan-300 border-cyan-400/40"
                    : "text-luminex-textMuted border-emerald-500/15";
                return (
                  <li key={step.key} className={`rounded-md border px-2 py-1.5 ${color}`}>
                    {step.label}
                    {state === "done" && <CheckCircle2 className="inline w-3 h-3 ml-1" aria-hidden="true" />}
                  </li>
                );
              })}
            </ol>
            {stage === "error" && (
              <p className="text-xs text-red-300">Draft creation stopped. Fix the issue above and try again.</p>
            )}
          </div>

          {/* Context preview */}
          <div className="hud-card p-5 space-y-3">
            <h3 className="text-sm font-semibold text-luminex-text">Information preview</h3>
            {!preview && (
              <p className="text-xs text-luminex-textMuted">
                Nothing collected yet. Preview the information before it is sent to an AI service.
              </p>
            )}
            {preview && (
              <>
                <div className="flex flex-wrap gap-2">
                  {preview.sources.map((s) => (
                    <Badge key={s.label} variant={s.truncated ? "warning" : "outline"}>
                      {s.label} · {formatBytes(s.bytes)}
                      {s.truncated ? " (limited)" : ""}
                    </Badge>
                  ))}
                  {preview.sources.length === 0 && <Badge variant="warning">No information found</Badge>}
                </div>
                {preview.git_projects.map((g) => (
                  <p key={g.name} className="text-xs text-luminex-textMuted">
                    <span className="font-mono text-luminex-text">{g.name}</span> ·{" "}
                    {g.ok ? `${g.commit_lines} recent project changes` : `Project history unavailable: ${g.message}`}
                  </p>
                ))}
                {preview.notes.map((n) => (
                  <p key={n} className="text-xs text-amber-300">
                    {n}
                  </p>
                ))}
                <pre className="max-h-48 overflow-auto rounded-md bg-black/40 p-3 text-[11px] text-luminex-textMuted whitespace-pre-wrap">
                  {preview.excerpt || "(empty)"}
                </pre>
              </>
            )}
          </div>

          {/* Output */}
          <div className="hud-card p-5 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-sm font-semibold text-luminex-text">Drafts</h3>
              {hooks && (
                <span className="text-[11px] text-luminex-textMuted">
                  Writing ideas from {hooks.gemini_model} · {hooks.source_count} sources
                </span>
              )}
            </div>
            {!draft && (
              <p className="text-xs text-luminex-textMuted">
                {running ? "Writing drafts…" : "No drafts yet. Create drafts for LinkedIn, Facebook, Instagram, or short videos."}
              </p>
            )}
            {draft && activeTab && (
              <>
                <div role="tablist" className="flex gap-2">
                  {availableTabs.map((t) => {
                    const Icon = TAB_META[t].icon;
                    return (
                      <button
                        key={t}
                        role="tab"
                        aria-selected={t === activeTab}
                        onClick={() => setTab(t)}
                        className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs border ${
                          t === activeTab
                            ? "border-[#00ff88] text-[#00ff88] bg-emerald-500/10"
                            : "border-emerald-500/20 text-luminex-textMuted"
                        }`}
                      >
                        <Icon className="w-3.5 h-3.5" aria-hidden="true" />
                        {TAB_META[t].label}
                      </button>
                    );
                  })}
                </div>
                <textarea
                  readOnly
                  aria-label="Draft text"
                  rows={12}
                  value={activeText ?? ""}
                  className="w-full rounded-md bg-black/40 border border-emerald-500/20 p-3 text-xs text-luminex-text font-mono"
                />
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    onClick={() => void handleCopy()}
                    className="flex items-center gap-1.5 px-3 py-2 rounded-lg border border-emerald-500/30 text-xs text-luminex-text hover:border-[#00ff88]"
                  >
                    <Copy className="w-3.5 h-3.5" aria-hidden="true" />
                    {copied ? "Copied" : "Copy"}
                  </button>
                  <input
                    value={fileStem}
                    onChange={(e) => setFileStem(e.target.value)}
                    placeholder={`${activeTab}-${new Date().toISOString().slice(0, 10)}`}
                    aria-label="Draft name"
                    className="rounded-md bg-luminex-panelHover border border-emerald-500/20 px-2 py-1.5 text-xs text-luminex-text w-56"
                  />
                  <button
                    onClick={() => void handleSave()}
                    disabled={saving}
                    className="flex items-center gap-1.5 px-3 py-2 rounded-lg border border-cyan-400/40 bg-cyan-500/10 text-cyan-300 text-xs font-semibold hover:bg-cyan-500/20 disabled:opacity-40"
                  >
                    <Save className="w-3.5 h-3.5" aria-hidden="true" />
                    {saving ? "Saving…" : "Save draft"}
                  </button>
                  {lastSave && (
                    <span className="text-[11px] text-[#00ff88]">Saved {lastSave.file_name}</span>
                  )}
                </div>
              </>
            )}

            <div className="pt-3 border-t border-emerald-500/15 space-y-2">
              <h4 className="text-xs font-semibold text-luminex-text">History</h4>
              {drafts.length === 0 && <p className="text-xs text-luminex-textMuted">No saved drafts yet.</p>}
              {drafts.slice(0, 10).map((d) => (
                <div key={d.id} className="flex flex-wrap items-center justify-between gap-2 text-xs text-luminex-textMuted">
                  <span>
                    {formatWhen(d.created_at_ms)} · {d.language} · {d.platform}
                  </span>
                  <button
                    onClick={() => useAiStudioStore.setState({ draft: d, stage: "done" })}
                    className="px-2 py-1 rounded border border-emerald-500/20 hover:border-[#00ff88]"
                  >
                    Open
                  </button>
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
