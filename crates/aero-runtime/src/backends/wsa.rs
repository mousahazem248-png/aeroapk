use std::path::Path;

use async_trait::async_trait;
use tokio::process::Command;

use crate::backends::{resolve_adb, run_tool};
use crate::engine::{LaunchConfig, RunningSession, RuntimeEngine, RuntimeKind, RuntimeStatus};
use crate::error::RuntimeError;

const WSA_ADB_ENDPOINT: &str = "127.0.0.1:58526";

/// Windows Subsystem for Android (WSA) runtime bridge.
#[derive(Debug, Default)]
pub struct WsaBackend;

impl WsaBackend {
    fn has_wsa_client() -> bool {
        cfg!(target_os = "windows") && which::which("WsaClient.exe").is_ok()
    }
}

#[async_trait]
impl RuntimeEngine for WsaBackend {
    fn kind(&self) -> RuntimeKind {
        RuntimeKind::Wsa
    }

    fn display_name(&self) -> &'static str {
        "Windows Subsystem for Android (WSA)"
    }

    async fn probe(&self) -> RuntimeStatus {
        let has_client = Self::has_wsa_client();
        let has_adb = resolve_adb().is_some();
        let running = if has_client && has_adb {
            run_tool("adb", &["connect", WSA_ADB_ENDPOINT])
                .await
                .map(|out| out.contains("connected"))
                .unwrap_or(false)
        } else {
            false
        };

        let detail = if !cfg!(target_os = "windows") {
            "Windows-only backend".to_string()
        } else if !has_client {
            "WSA not installed on this Windows host".to_string()
        } else if !has_adb {
            "WSA detected, but 'adb' was not found in PATH".to_string()
        } else if running {
            format!("Connected via ADB at {WSA_ADB_ENDPOINT}")
        } else {
            "WSA installed (sleeping — will wake on first launch)".to_string()
        };

        RuntimeStatus {
            kind: RuntimeKind::Wsa,
            display_name: self.display_name().to_string(),
            available: has_client && has_adb,
            running,
            endpoint: Some(WSA_ADB_ENDPOINT.to_string()),
            detail,
            supports_multi_instance: false,
            supports_snapshots: false,
        }
    }

    async fn install_apk(&self, apk_path: &Path) -> Result<(), RuntimeError> {
        let path_str = apk_path.to_string_lossy();
        let _ = run_tool("adb", &["connect", WSA_ADB_ENDPOINT]).await;
        run_tool("adb", &["-s", WSA_ADB_ENDPOINT, "install", "-r", &path_str]).await?;
        Ok(())
    }

    async fn uninstall_package(&self, package_name: &str) -> Result<(), RuntimeError> {
        run_tool("adb", &["-s", WSA_ADB_ENDPOINT, "uninstall", package_name]).await?;
        Ok(())
    }

    async fn launch_package(
        &self,
        package_name: &str,
        _config: &LaunchConfig,
    ) -> Result<RunningSession, RuntimeError> {
        let child = Command::new("WsaClient.exe")
            .args(["/launch", &format!("wsa://{package_name}")])
            .spawn()?;

        Ok(RunningSession {
            session_id: format!("wsa-{package_name}"),
            package_name: package_name.to_string(),
            runtime: RuntimeKind::Wsa,
            pid: child.id(),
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
        run_tool("adb", &["-s", WSA_ADB_ENDPOINT, "push", &local, &remote]).await?;
        Ok(remote)
    }

    async fn sync_clipboard(&self, text: &str) -> Result<(), RuntimeError> {
        run_tool(
            "adb",
            &[
                "-s",
                WSA_ADB_ENDPOINT,
                "shell",
                "cmd",
                "clipboard",
                "set",
                text,
            ],
        )
        .await?;
        Ok(())
    }
}
