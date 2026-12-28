import { useShallow } from "zustand/react/shallow";
import React, { useEffect, useState, useMemo } from "react";
import { usePortsStore, DEV_PORTS } from "../../store/portsStore";
import { useSettingsStore } from "../../store/settingsStore";
import {
  Radio,
  Search,
  RefreshCw,
  Skull,
  AlertTriangle,
  ShieldAlert,
  Server,
  Zap,
  CheckCircle2,
  XCircle,
  HelpCircle,
} from "lucide-react";
import { Badge } from "../../components/ui/Badge";
import { Button } from "../../components/ui/Button";
import { Card, CardContent } from "../../components/ui/Card";
import { Input } from "../../components/ui/Input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "../../components/ui/Table";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "../../components/ui/Dialog";

export const PortsView: React.FC = () => {
  const {
    sockets,
    loading,
    error,
    filter,
    searchQuery,
    killPreview,
    killLoading,
    killError,
    killSuccessMessage,
    setFilter,
    setSearchQuery,
    fetchSockets,
    previewKill,
    closeKillModal,
    executeKill,
  } = usePortsStore(useShallow((s) => ({ sockets: s.sockets, loading: s.loading, error: s.error, filter: s.filter, searchQuery: s.searchQuery, killPreview: s.killPreview, killLoading: s.killLoading, killError: s.killError, killSuccessMessage: s.killSuccessMessage, setFilter: s.setFilter, setSearchQuery: s.setSearchQuery, fetchSockets: s.fetchSockets, previewKill: s.previewKill, closeKillModal: s.closeKillModal, executeKill: s.executeKill })));

  const { settings, updateSetting } = useSettingsStore(useShallow((s) => ({ settings: s.settings, updateSetting: s.updateSetting })));
  const isEnabled = settings.enable_port_hunter;

  const [forceKill, setForceKill] = useState(false);
  const [treeKill, setTreeKill] = useState(false);

  // Reset destructive checkboxes each time the confirmation dialog opens or changes target (A-33).
  useEffect(() => {
    setForceKill(false);
    setTreeKill(false);
  }, [killPreview?.plan_id]);

  useEffect(() => {
    if (isEnabled) {
      void fetchSockets();
      const interval = setInterval(() => {
        void fetchSockets();
      }, 3000);
      return () => clearInterval(interval);
    }
  }, [isEnabled, fetchSockets]);

  const filteredSockets = useMemo(() => {
    return sockets.filter((s) => {
      // Filter tab
      if (filter === "listening" && s.state !== "LISTEN") return false;
      if (filter === "established" && s.state !== "ESTABLISHED") return false;
      if (filter === "dev" && !DEV_PORTS.has(s.local_port)) return false;

      // Search query
      if (searchQuery.trim()) {
        const q = searchQuery.toLowerCase().trim();
        const portStr = s.local_port.toString();
        const pidStr = s.pid.toString();
        const name = s.process_name.toLowerCase();
        const state = s.state.toLowerCase();
        const addr = s.local_addr.toLowerCase();

        return (
          portStr.includes(q) ||
          pidStr.includes(q) ||
          name.includes(q) ||
          state.includes(q) ||
          addr.includes(q)
        );
      }
      return true;
    });
  }, [sockets, filter, searchQuery]);

  const stats = useMemo(() => {
    const total = sockets.length;
    const listening = sockets.filter((s) => s.state === "LISTEN").length;
    const dev = sockets.filter((s) => DEV_PORTS.has(s.local_port)).length;
    const zombies = sockets.filter((s) => DEV_PORTS.has(s.local_port) && s.pid !== 4).length;
    return { total, listening, dev, zombies };
  }, [sockets]);

  const handleConfirmKill = async () => {
    if (!killPreview) return;
    await executeKill(killPreview.plan_id, forceKill, treeKill);
  };

  if (!isEnabled) {
    return (
      <div className="flex flex-col items-center justify-center p-12 text-center max-w-lg mx-auto">
        <div className="w-14 h-14 rounded-full border border-luminex-border bg-luminex-surface flex items-center justify-center mb-4 text-luminex-textMuted">
          <Radio className="w-7 h-7" />
        </div>
        <h2 className="text-lg font-semibold tracking-tight text-luminex-text mb-2">
          Port Hunter is turned off
        </h2>
        <p className="text-xs text-luminex-textMuted mb-6 leading-relaxed">
          The Zombie Port &amp; Process Hunter module is currently stopped. Enable it to inspect
          active sockets, view memory usage, and terminate hanging developer processes.
        </p>
        <button
          onClick={() => void updateSetting("enable_port_hunter", "true")}
          className="px-5 py-2.5 rounded-lg bg-luminex-accent text-white text-sm font-medium hover:opacity-90 transition-all"
        >
          ENABLE PORT HUNTER
        </button>
      </div>
    );
  }

  return (
    <div className="space-y-7 max-w-7xl mx-auto">
      {/* Header and Controls */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
        <div>
          <div className="flex items-center space-x-2">
            <Radio className="w-5 h-5 text-luminex-accent" />
            <h2 className="text-2xl font-semibold tracking-tight text-luminex-text">
              Network Connections
            </h2>
          </div>
          <p className="text-xs text-luminex-textMuted mt-1">
            See which programs are using your network and stop a program if needed.
          </p>
        </div>

        <div className="flex items-center space-x-3">
          <Button
            onClick={() => void fetchSockets()}
            disabled={loading}
            variant="outline"
            size="sm"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            <span>Refresh</span>
          </Button>
        </div>
      </div>

      {/* Page-level Preview / Kill Error Banner (A-17) */}
      {!killPreview && killError && (
        <div
          role="alert"
          className="p-3.5 rounded-xl border border-red-500/40 bg-red-950/30 text-red-300 text-xs flex items-center justify-between gap-2"
        >
          <div className="flex items-center gap-2">
            <AlertTriangle className="w-4 h-4 shrink-0" />
            <span>{killError}</span>
          </div>
          <button
            type="button"
            onClick={closeKillModal}
            className="text-red-300/80 hover:text-red-100 text-[11px] font-semibold"
          >
            Dismiss
          </button>
        </div>
      )}

      {/* KPI Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-4">
        <Card><CardContent className="p-5">
          <div className="flex items-center justify-between text-sm text-muted-foreground mb-3">
            <span>Connections found</span>
            <Server className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-3xl font-semibold numeric text-luminex-text">{stats.total}</div>
          <div className="text-xs text-muted-foreground mt-1">Programs using your network</div>
        </CardContent></Card>

        <Card><CardContent className="p-5">
          <div className="flex items-center justify-between text-sm text-muted-foreground mb-3">
            <span>Waiting for connections</span>
            <Radio className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-3xl font-semibold numeric text-luminex-accent">{stats.listening}</div>
          <div className="text-xs text-muted-foreground mt-1">Accepting connections</div>
        </CardContent></Card>

        <Card><CardContent className="p-5">
          <div className="flex items-center justify-between text-sm text-muted-foreground mb-3">
            <span>Local project tools</span>
            <Zap className="w-4 h-4 text-luminex-accent" />
          </div>
          <div className="text-3xl font-semibold numeric text-luminex-text">{stats.dev}</div>
          <div className="text-xs text-muted-foreground mt-1">Common connection numbers</div>
        </CardContent></Card>

        <Card><CardContent className="p-5">
          <div className="flex items-center justify-between text-sm text-muted-foreground mb-3">
            <span>Needs attention</span>
            <Skull className="w-4 h-4 text-orange-500" />
          </div>
          <div className="text-3xl font-semibold numeric text-orange-500">{stats.zombies}</div>
          <div className="text-xs text-muted-foreground mt-1">Programs you may want to check</div>
        </CardContent></Card>
      </div>

      {/* Search and Filters Bar */}
      <Card className="p-2"><div className="flex flex-col sm:flex-row items-center justify-between gap-3 p-2">
        <div className="flex items-center space-x-1.5 w-full sm:w-auto">
          {(
            [
              { id: "all", label: "All connections" },
              { id: "listening", label: "Waiting for connections" },
              { id: "established", label: "Connected" },
              { id: "dev", label: "Local project tools" },
            ] as const
          ).map((tab) => (
            <button
              key={tab.id}
              onClick={() => setFilter(tab.id)}
              className={`px-3 py-1.5 rounded-md text-xs font-medium transition-all ${
                filter === tab.id
                  ? "bg-luminex-accentDim text-luminex-accent"
                  : "text-luminex-textMuted hover:text-luminex-text hover:bg-luminex-surface/60"
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>

        <div className="relative w-full sm:w-72">
          <Search className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-luminex-textMuted" />
          <Input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Find a connection or program..."
            className="h-9 pl-9 sm:w-80"
          />
        </div>
        </div>
      </Card>

      {/* Sockets Table */}
      <Card className="overflow-hidden">
        {error && (
          <div className="p-4 bg-red-500/10 border-b border-red-500/20 text-sm text-red-700 dark:text-red-300 flex items-center space-x-2">
            <AlertTriangle className="w-4 h-4 text-red-400 shrink-0" />
            <span>Could not load connections: {error}</span>
          </div>
        )}

        {loading && sockets.length === 0 ? (
          <div className="p-12 text-center text-muted-foreground text-sm">
            Checking active connections…
          </div>
        ) : filteredSockets.length === 0 ? (
          <div className="p-12 text-center text-muted-foreground text-sm">
            No connections match your choices.
          </div>
        ) : (
          <div className="overflow-x-auto">
            <Table>
              <TableHeader>
                <tr className="border-b border-luminex-border bg-luminex-surface/60 text-luminex-textMuted">
                  <TableHead>Connection #</TableHead><TableHead title="TCP or UDP connection type">Type</TableHead><TableHead>Status</TableHead>
                  <TableHead>Program</TableHead><TableHead>Program #</TableHead><TableHead>Memory in use</TableHead>
                  <TableHead className="text-right">Action</TableHead>
                </tr>
              </TableHeader>
              <TableBody>
                {filteredSockets.map((s, idx) => {
                  const isDev = DEV_PORTS.has(s.local_port);
                  const isProtected = s.pid === 0 || s.pid === 4;

                  return (
                    <TableRow
                      key={`${s.protocol}-${s.local_port}-${s.pid}-${idx}`}
                      className="hover:bg-muted/40"
                    >
                      <TableCell className="font-medium">
                        <span
                          className={
                            isDev
                              ? "text-luminex-accent text-sm"
                              : "text-luminex-text"
                          }
                        >
                          :{s.local_port}
                        </span>
                        <div className="text-[10px] text-luminex-textMuted font-normal">
                          {s.local_addr}
                        </div>
                      </TableCell>

                      <TableCell><Badge variant="outline">{s.protocol.toUpperCase()}</Badge></TableCell>

                      <TableCell><Badge variant={s.state === "LISTEN" ? "success" : s.state === "ESTABLISHED" ? "default" : "outline"}>{s.state === "LISTEN" ? "Waiting" : s.state === "ESTABLISHED" ? "Connected" : s.state}</Badge></TableCell>

                      <TableCell>
                        <div className="font-bold text-luminex-text">{s.process_name}</div>
                        {isProtected && (
                          <span className="text-[10px] text-amber-400">Important system program</span>
                        )}
                      </TableCell>

                      <TableCell className="numeric text-muted-foreground">{s.pid}</TableCell>

                      <TableCell className="numeric text-muted-foreground">
                        {s.memory_bytes > 0
                          ? `${(s.memory_bytes / 1024 / 1024).toFixed(1)} MB`
                          : "—"}
                      </TableCell>

                      <TableCell className="text-right">
                        {isProtected ? (
                          <span className="text-[10px] text-luminex-textMuted flex items-center justify-end space-x-1">
                            <ShieldAlert className="w-3.5 h-3.5 text-luminex-textMuted" />
                            <span>Protected</span>
                          </span>
                        ) : (
                          <Button
                            onClick={() => void previewKill(s.pid)}
                            variant="outline"
                            size="sm"
                            className="ml-auto"
                          >
                            <Skull className="w-3 h-3 text-red-400" />
                            <span>Stop program</span>
                          </Button>
                        )}
                      </TableCell>
                    </TableRow>
                  );
                })}
              </TableBody>
            </Table>
          </div>
        )}
      </Card>

      {/* Kill Confirmation Modal */}
      <Dialog
        open={Boolean(killPreview)}
        onOpenChange={(open) => {
          if (!open && !killLoading) closeKillModal();
        }}
      >
        {killPreview && (
          <DialogContent className="max-w-xl">
            {/* Modal Header */}
            <DialogHeader className="border-b border-border pb-4 pr-8">
              <div className="flex items-center gap-2 text-destructive">
                <Skull className="w-5 h-5" />
                <DialogTitle>Stop this program?</DialogTitle>
              </div>
              <DialogDescription>
                Review the details before stopping it. You can let it close normally or force it to stop.
              </DialogDescription>
            </DialogHeader>

            {/* Target Process Details */}
            <div className="p-4 rounded-lg border border-border bg-muted/50 space-y-3 text-sm">
              <div className="flex justify-between">
                <span className="text-muted-foreground">Program</span>
                <span className="font-medium text-foreground">{killPreview.name}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-muted-foreground">Program number</span>
                <span className="font-mono text-primary font-semibold">{killPreview.pid}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-muted-foreground">Memory usage</span>
                <span className="font-mono">{(killPreview.memory_bytes / 1024 / 1024).toFixed(1)} MB</span>
              </div>
              <div className="flex justify-between">
                <span className="text-muted-foreground">Connection numbers</span>
                <span className="font-mono text-primary">
                  {killPreview.ports.map((p) => `:${p}`).join(", ") || "None"}
                </span>
              </div>
              {killPreview.path && (
                <div className="text-xs text-muted-foreground truncate pt-2 border-t border-border">
                  {killPreview.path}
                </div>
              )}
            </div>

            {/* Redacted Command Line */}
            {killPreview.command_line && (
              <div className="space-y-1">
                <div className="text-xs text-muted-foreground flex items-center gap-1">
                  <HelpCircle className="w-3 h-3" />
                  <span>Program details (private text hidden)</span>
                </div>
                <div className="p-3 rounded-lg bg-muted border border-border text-xs font-mono text-muted-foreground break-all max-h-20 overflow-y-auto">
                  {killPreview.command_line}
                </div>
              </div>
            )}

            {/* Warning Alert if system service */}
            {killPreview.warning && (
              <div className="p-3 rounded-lg bg-warning/10 border border-warning/30 text-sm text-foreground flex items-start gap-2">
                <AlertTriangle className="w-4 h-4 text-warning shrink-0 mt-0.5" />
                <span>{killPreview.warning}</span>
              </div>
            )}

            {/* Execution Options */}
            <div className="space-y-3 pt-2 border-t border-border text-sm">
              <label className="flex items-center space-x-2 text-luminex-text cursor-pointer">
                <input
                  type="checkbox"
                  checked={treeKill}
                  onChange={(e) => setTreeKill(e.target.checked)}
                    className="rounded border-input bg-background text-primary focus:ring-2 focus:ring-ring"
                />
                <span>Also stop programs started by it</span>
              </label>

              <label className="flex items-center space-x-2 text-luminex-text cursor-pointer">
                <input
                  type="checkbox"
                  checked={forceKill}
                  onChange={(e) => setForceKill(e.target.checked)}
                    className="rounded border-input bg-background text-destructive focus:ring-2 focus:ring-ring"
                />
                <span>Force it to stop now (unsaved work may be lost)</span>
              </label>
            </div>

            {/* Status Messages */}
            {killError && (
              <div className="p-3 rounded-lg bg-destructive/10 border border-destructive/30 text-sm text-destructive flex items-center gap-2">
                <XCircle className="w-4 h-4 shrink-0" />
                <span>{killError}</span>
              </div>
            )}

            {killSuccessMessage && (
              <div className="p-3 rounded-lg bg-primary/10 border border-primary/30 text-sm text-primary flex items-center gap-2">
                <CheckCircle2 className="w-4 h-4 shrink-0" />
                <span>{killSuccessMessage}</span>
              </div>
            )}

            {/* Action Buttons */}
            <div className="flex items-center justify-end gap-3 pt-3 border-t border-border">
              <Button
                variant="outline"
                size="sm"
                onClick={closeKillModal}
                disabled={killLoading}
              >
                {killSuccessMessage ? "Close" : "Cancel"}
              </Button>

              {!killSuccessMessage && (
                <Button
                  variant="destructive"
                  size="sm"
                  onClick={() => void handleConfirmKill()}
                  disabled={killLoading}
                >
                  {killLoading ? (
                    <>
                      <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                      <span>Stopping…</span>
                    </>
                  ) : (
                    <>
                      <Skull className="w-3.5 h-3.5" />
                      <span>Stop program</span>
                    </>
                  )}
                </Button>
              )}
            </div>
          </DialogContent>
        )}
      </Dialog>
    </div>
  );
};
