use std::path::Path;

use async_trait::async_trait;
use tokio::process::Command;

use crate::backends::{resolve_adb, run_tool};
use crate::engine::{LaunchConfig, RunningSession, RuntimeEngine, RuntimeKind, RuntimeStatus};
use crate::error::RuntimeError;

/// Universal ADB + scrcpy-inspired low-latency video/input streaming bridge.
#[derive(Debug, Default)]
pub struct AdbScrcpyBackend;

impl AdbScrcpyBackend {
    async fn first_online_device() -> Option<String> {
        let out = run_tool("adb", &["devices"]).await.ok()?;
        out.lines()
            .skip(1)
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let serial = parts.next()?;
                let state = parts.next()?;
                (state == "device").then(|| serial.to_string())
            })
            .next()
    }
}

#[async_trait]
impl RuntimeEngine for AdbScrcpyBackend {
    fn kind(&self) -> RuntimeKind {
        RuntimeKind::AdbScrcpy
    }

    fn display_name(&self) -> &'static str {
        "ADB + Low-Latency Stream Bridge"
    }

    async fn probe(&self) -> RuntimeStatus {
        let has_adb = resolve_adb().is_some();
        let has_scrcpy = which::which("scrcpy").is_ok();
        let device = if has_adb {
            Self::first_online_device().await
        } else {
            None
        };

        let detail = match (has_adb, has_scrcpy, &device) {
            (false, _, _) => "Install Android platform-tools ('adb') to enable".to_string(),
            (true, true, Some(serial)) => {
                format!("Ready — streaming via scrcpy to device {serial}")
            }
            (true, false, Some(serial)) => {
                format!("ADB device {serial} connected (install 'scrcpy' for low-latency video)")
            }
            (true, _, None) => {
                "ADB auto-detected — connect an Android phone via USB (USB Debugging) or start an emulator".to_string()
            }
        };

        RuntimeStatus {
            kind: RuntimeKind::AdbScrcpy,
            display_name: self.display_name().to_string(),
            available: has_adb,
            running: device.is_some(),
            endpoint: device,
            detail,
            supports_multi_instance: false,
            supports_snapshots: false,
        }
    }

    async fn install_apk(&self, apk_path: &Path) -> Result<(), RuntimeError> {
        let path_str = apk_path.to_string_lossy();
        run_tool("adb", &["install", "-r", &path_str]).await?;
        Ok(())
    }

    async fn uninstall_package(&self, package_name: &str) -> Result<(), RuntimeError> {
        run_tool("adb", &["uninstall", package_name]).await?;
        Ok(())
    }

    async fn launch_package(
        &self,
        package_name: &str,
        config: &LaunchConfig,
    ) -> Result<RunningSession, RuntimeError> {
        let fps = config.target_fps.to_string();
        let display_spec = format!("{}x{}/{}", config.width, config.height, config.dpi);

        // Prefer scrcpy virtual display mode (isolated app window at 60/120fps)
        if which::which("scrcpy").is_ok() {
            let mut cmd = Command::new("scrcpy");
            cmd.args([
                "--new-display",
                &display_spec,
                "--max-fps",
                &fps,
                "--start-app",
                package_name,
                "--window-title",
                &format!("AeroAPK — {package_name}"),
            ]);
            if config.floating_window {
                cmd.arg("--always-on-top");
            }
            if !config.enable_clipboard_sync {
                cmd.arg("--no-clipboard-autosync");
            }
            let child = cmd.spawn()?;
            return Ok(RunningSession {
                session_id: format!("scrcpy-{package_name}"),
                package_name: package_name.to_string(),
                runtime: RuntimeKind::AdbScrcpy,
                pid: child.id(),
            });
        }

        // Fallback: launch via monkey on the connected ADB target
        run_tool(
            "adb",
            &[
                "shell",
                "monkey",
                "-p",
                package_name,
                "-c",
                "android.intent.category.LAUNCHER",
                "1",
            ],
        )
        .await?;

        Ok(RunningSession {
            session_id: format!("adb-{package_name}"),
            package_name: package_name.to_string(),
            runtime: RuntimeKind::AdbScrcpy,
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
