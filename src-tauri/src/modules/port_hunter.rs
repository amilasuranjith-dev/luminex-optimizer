use crate::core::error::{AppError, AppResult};
use crate::core::module::{LuminexModule, ModuleContext, ModuleHealth};
use luminex_platform::{
    check_protected_process, KillExecutionResult, KillPreviewResponse, ProcessProbe, SocketEntry,
    WindowsProcessProbe,
};
use parking_lot::Mutex as SyncMutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{watch, Mutex as AsyncMutex};

#[derive(Clone, Debug)]
struct StoredKillPlan {
    pid: u32,
    expected_create_time_ms: u64,
    process_name: String,
    expires_at_ms: u64,
}

pub struct PortHunterModule {
    probe: Arc<dyn ProcessProbe>,
    health: Arc<AsyncMutex<ModuleHealth>>,
    sockets_tx: Arc<watch::Sender<Vec<SocketEntry>>>,
    sockets_rx: watch::Receiver<Vec<SocketEntry>>,
    plans: Arc<SyncMutex<HashMap<String, StoredKillPlan>>>,
}

impl PortHunterModule {
    pub fn new() -> Self {
        Self::with_probe(Arc::new(WindowsProcessProbe::new()))
    }

    pub fn with_probe(probe: Arc<dyn ProcessProbe>) -> Self {
        let (tx, rx) = watch::channel(Vec::new());
        Self {
            probe,
            health: Arc::new(AsyncMutex::new(ModuleHealth::Disabled)),
            sockets_tx: Arc::new(tx),
            sockets_rx: rx,
            plans: Arc::new(SyncMutex::new(HashMap::new())),
        }
    }

    fn ensure_running(&self) -> AppResult<()> {
        if self.health() == ModuleHealth::Disabled {
            return Err(AppError::Module {
                id: "port_hunter".to_string(),
                reason: "Port Hunter module is disabled in Settings".to_string(),
            });
        }
        Ok(())
    }

    fn cached_sockets(&self) -> Vec<SocketEntry> {
        self.sockets_rx.borrow().clone()
    }

    pub fn get_sockets(&self) -> AppResult<Vec<SocketEntry>> {
        self.ensure_running()?;
        Ok(self.cached_sockets())
    }

    pub async fn refresh_sockets_now(&self) -> AppResult<Vec<SocketEntry>> {
        self.ensure_running()?;
        let list = self.probe.get_sockets().await.map_err(AppError::Platform)?;
        let _ = self.sockets_tx.send(list.clone());
        Ok(list)
    }

    pub async fn preview_kill(&self, pid: u32) -> AppResult<KillPreviewResponse> {
        self.ensure_running()?;
        let details = self
            .probe
            .get_process_details(pid)
            .await
            .map_err(AppError::Platform)?;

        // 1. Check protected deny-list
        if let Err(e) = check_protected_process(pid, &details.name) {
            return Err(AppError::Platform(e));
        }

        // 2. Scan ports owned by this process
        let current_sockets = self.cached_sockets();
        let mut ports = Vec::new();
        for s in &current_sockets {
            if s.pid == pid && !ports.contains(&s.local_port) {
                ports.push(s.local_port);
            }
        }
        ports.sort_unstable();

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as u64;

        let expires_at_ms = now_ms.saturating_add(300_000); // 5 minutes TTL
        let plan_id = format!("kill-{}-{}", pid, now_ms);

        let warning = if details.is_system {
            Some(format!(
                "Warning: '{}' is a Windows system-level service. Terminating it may destabilize your session.",
                details.name
            ))
        } else {
            None
        };

        // 3. Store the plan in memory
        {
            let mut plans = self.plans.lock();
            // Prune expired plans
            plans.retain(|_, p| p.expires_at_ms > now_ms);
            plans.insert(
                plan_id.clone(),
                StoredKillPlan {
                    pid,
                    expected_create_time_ms: details.create_time_ms,
                    process_name: details.name.clone(),
                    expires_at_ms,
                },
            );
        }

        Ok(KillPreviewResponse {
            plan_id,
            pid,
            name: details.name,
            path: details.path,
            command_line: details.command_line,
            memory_bytes: details.memory_bytes,
            ports,
            is_system: details.is_system,
            is_protected: details.is_protected,
            warning,
            expires_at_ms,
        })
    }

    pub async fn execute_kill(
        &self,
        plan_id: &str,
        force: bool,
        tree: bool,
    ) -> AppResult<KillExecutionResult> {
        self.ensure_running()?;
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as u64;

        // 1. Retrieve and consume the stored plan (one-time use)
        let plan = {
            let mut plans = self.plans.lock();
            plans.remove(plan_id).ok_or_else(|| {
                AppError::Validation("Kill plan not found or already executed".into())
            })?
        };

        // 2. Validate expiration
        if plan.expires_at_ms <= now_ms {
            return Err(AppError::Validation(
                "Kill plan has expired. Please preview again.".into(),
            ));
        }

        // 3. Execute termination ladder with PID-reuse protection
        self.probe
            .terminate_process(plan.pid, plan.expected_create_time_ms, force, tree)
            .await
            .map_err(AppError::Platform)?;

        // 4. Update cached sockets
        let mut current = self.cached_sockets();
        current.retain(|s| s.pid != plan.pid);
        let _ = self.sockets_tx.send(current);

        Ok(KillExecutionResult {
            success: true,
            pid: plan.pid,
            message: format!(
                "Successfully terminated process '{}' (PID {})",
                plan.process_name, plan.pid
            ),
        })
    }
}

impl Default for PortHunterModule {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl LuminexModule for PortHunterModule {
    fn id(&self) -> &'static str {
        "port_hunter"
    }

    fn setting_key(&self) -> &'static str {
        "enable_port_hunter"
    }

    async fn start(&self, ctx: ModuleContext) -> AppResult<()> {
        let mut health_guard = self.health.lock().await;
        *health_guard = ModuleHealth::Running;
        drop(health_guard);

        let probe = Arc::clone(&self.probe);
        let tx = Arc::clone(&self.sockets_tx);
        let health = Arc::clone(&self.health);
        let cancel_token = ctx.cancel_token;

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(2000));
            loop {
                tokio::select! {
                    _ = cancel_token.cancelled() => {
                        let mut h = health.lock().await;
                        *h = ModuleHealth::Disabled;
                        break;
                    }
                    _ = interval.tick() => {
                        match probe.get_sockets().await {
                            Ok(sockets) => {
                                {
                                    let mut h = health.lock().await;
                                    if matches!(*h, ModuleHealth::Degraded(_)) {
                                        *h = ModuleHealth::Running;
                                    }
                                }
                                let _ = tx.send(sockets);
                            }
                            Err(e) => {
                                tracing::warn!("Failed to enumerate socket table: {}", e);
                                let mut h = health.lock().await;
                                *h = ModuleHealth::Degraded(format!("Socket table error: {}", e));
                            }
                        }
                    }
                }
            }
        });

        Ok(())
    }

    async fn stop(&self) -> AppResult<()> {
        let mut health_guard = self.health.lock().await;
        *health_guard = ModuleHealth::Disabled;
        drop(health_guard);

        // Release all stored plans and cached socket table
        self.plans.lock().clear();
        let _ = self.sockets_tx.send(Vec::new());

        Ok(())
    }

    fn health(&self) -> ModuleHealth {
        if let Ok(guard) = self.health.try_lock() {
            guard.clone()
        } else {
            ModuleHealth::Running
        }
    }
}

// ---------------------------------------------------------------------------
// Module Lifecycle & Fault-Injection Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use luminex_platform::FakeProcessProbe;
    use tokio_util::sync::CancellationToken;

    #[tokio::test]
    async fn test_port_hunter_module_lifecycle_and_kill() {
        let fake_probe = Arc::new(FakeProcessProbe::new());
        let module = PortHunterModule::with_probe(fake_probe.clone());

        assert_eq!(module.health(), ModuleHealth::Disabled);

        let token = CancellationToken::new();
        let db = match crate::storage::db::AppDb::new_in_memory() {
            Ok(d) => d,
            Err(_) => return,
        };
        let ctx = ModuleContext {
            cancel_token: token.clone(),
            db,
        };

        // Start module
        let start_res = module.start(ctx).await;
        assert!(start_res.is_ok());
        assert_eq!(module.health(), ModuleHealth::Running);

        // Query sockets
        let sockets = module.refresh_sockets_now().await;
        assert!(sockets.is_ok());
        let s_list = sockets.unwrap_or_default();
        assert_eq!(s_list.len(), 2);

        // Preview kill on dev server 31415
        let preview = module.preview_kill(31415).await;
        assert!(preview.is_ok());
        if let Ok(prev_res) = preview {
            assert_eq!(prev_res.pid, 31415);
            assert_eq!(prev_res.ports, vec![3000]);
            assert!(!prev_res.plan_id.is_empty());

            // Execute kill
            let exec = module.execute_kill(&prev_res.plan_id, false, false).await;
            assert!(exec.is_ok());
            assert_eq!(*fake_probe.killed_pids.lock(), vec![31415]);

            // Attempting to re-execute the same plan should fail (one-time token)
            let re_exec = module.execute_kill(&prev_res.plan_id, false, false).await;
            assert!(re_exec.is_err());
        }

        // Preview kill on protected System (PID 4) must fail
        let sys_prev = module.preview_kill(4).await;
        assert!(sys_prev.is_err());

        // Stop module
        token.cancel();
        let stop_res = module.stop().await;
        assert!(stop_res.is_ok());
        assert_eq!(module.health(), ModuleHealth::Disabled);
        assert!(matches!(module.get_sockets(), Err(AppError::Module { .. })));
    }

    #[tokio::test]
    async fn test_port_hunter_disabled_rejects_operational_calls() {
        let module = PortHunterModule::with_probe(Arc::new(FakeProcessProbe::new()));
        assert_eq!(module.health(), ModuleHealth::Disabled);
        assert!(matches!(module.get_sockets(), Err(AppError::Module { .. })));
        assert!(matches!(
            module.refresh_sockets_now().await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.preview_kill(31415).await,
            Err(AppError::Module { .. })
        ));
        assert!(matches!(
            module.execute_kill("missing-plan", false, false).await,
            Err(AppError::Module { .. })
        ));
    }
}
