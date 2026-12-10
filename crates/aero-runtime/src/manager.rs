use std::sync::Arc;

use futures::future::join_all;

use crate::backends::adb_scrcpy::AdbScrcpyBackend;
use crate::backends::microvm::MicroVmBackend;
use crate::backends::waydroid::WaydroidBackend;
use crate::backends::wsa::WsaBackend;
use crate::engine::{RuntimeEngine, RuntimeKind, RuntimeStatus};
use crate::error::RuntimeError;

/// Discovers, ranks, and dispatches commands across all registered Android runtimes.
pub struct RuntimeManager {
    engines: Vec<Arc<dyn RuntimeEngine>>,
}

impl Default for RuntimeManager {
    fn default() -> Self {
        Self::new()
    }
}

impl RuntimeManager {
    /// Creates a manager pre-populated with all built-in runtime backends.
    pub fn new() -> Self {
        let engines: Vec<Arc<dyn RuntimeEngine>> = vec![
            Arc::new(WsaBackend),
            Arc::new(WaydroidBackend),
            Arc::new(AdbScrcpyBackend),
            Arc::new(MicroVmBackend::default()),
        ];
        Self { engines }
    }

    /// Probes every registered backend concurrently for live availability and health.
    pub async fn probe_all(&self) -> Vec<RuntimeStatus> {
        let probes = self.engines.iter().map(|engine| engine.probe());
        join_all(probes).await
    }

    /// Returns a specific backend by `RuntimeKind`.
    pub fn get(&self, kind: RuntimeKind) -> Option<Arc<dyn RuntimeEngine>> {
        self.engines.iter().find(|e| e.kind() == kind).cloned()
    }

    /// Automatically selects the best ready runtime (prefers running > available).
    pub async fn select_best(&self) -> Result<Arc<dyn RuntimeEngine>, RuntimeError> {
        let statuses = self.probe_all().await;

        if let Some(running) = statuses.iter().find(|s| s.available && s.running) {
            if let Some(engine) = self.get(running.kind) {
                return Ok(engine);
            }
        }

        if let Some(available) = statuses.iter().find(|s| s.available) {
            if let Some(engine) = self.get(available.kind) {
                return Ok(engine);
            }
        }

        Err(RuntimeError::NoRuntimeFound)
    }
}
