use std::path::Path;

use async_trait::async_trait;

use crate::backends::run_tool;
use crate::engine::{LaunchConfig, RunningSession, RuntimeEngine, RuntimeKind, RuntimeStatus};
use crate::error::RuntimeError;

/// Linux Waydroid container runtime bridge.
#[derive(Debug, Default)]
pub struct WaydroidBackend;

#[async_trait]
impl RuntimeEngine for WaydroidBackend {
    fn kind(&self) -> RuntimeKind {
        RuntimeKind::Waydroid
    }

    fn display_name(&self) -> &'static str {
        "Waydroid (Linux Native Container)"
    }

    async fn probe(&self) -> RuntimeStatus {
        let installed = cfg!(target_os = "linux") && which::which("waydroid").is_ok();
        let running = if installed {
            run_tool("waydroid", &["status"])
                .await
                .map(|s| s.contains("RUNNING"))
                .unwrap_or(false)
        } else {
            false
        };

        let detail = if !cfg!(target_os = "linux") {
            "Linux-only backend".to_string()
        } else if !installed {
            "waydroid CLI not found in PATH".to_string()
        } else if running {
            "Waydroid container is running".to_string()
        } else {
            "Waydroid installed (session stopped)".to_string()
        };

        RuntimeStatus {
            kind: RuntimeKind::Waydroid,
            display_name: self.display_name().to_string(),
            available: installed,
            running,
            endpoint: None,
            detail,
            supports_multi_instance: false,
            supports_snapshots: false,
        }
    }

    async fn install_apk(&self, apk_path: &Path) -> Result<(), RuntimeError> {
        let path_str = apk_path.to_string_lossy();
        run_tool("waydroid", &["app", "install", &path_str]).await?;
        Ok(())
    }

    async fn uninstall_package(&self, package_name: &str) -> Result<(), RuntimeError> {
        run_tool("waydroid", &["app", "remove", package_name]).await?;
        Ok(())
    }

    async fn launch_package(
        &self,
        package_name: &str,
        _config: &LaunchConfig,
    ) -> Result<RunningSession, RuntimeError> {
        run_tool("waydroid", &["app", "launch", package_name]).await?;
        Ok(RunningSession {
            session_id: format!("waydroid-{package_name}"),
            package_name: package_name.to_string(),
            runtime: RuntimeKind::Waydroid,
            pid: None,
        })
    }

    async fn push_file(
        &self,
        local_path: &Path,
        remote_dir: &str,
    ) -> Result<String, RuntimeError> {
        let local = local_path.to_string_lossy();
        let filename = local_path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_else(|| "shared_file".to_string());
        let remote = format!("{}/{filename}", remote_dir.trim_end_matches('/'));
        run_tool("adb", &["push", &local, &remote]).await?;
        Ok(remote)
    }

    async fn sync_clipboard(&self, text: &str) -> Result<(), RuntimeError> {
        run_tool("adb", &["shell", "cmd", "clipboard", "set", text]).await?;
        Ok(())
    }
}
