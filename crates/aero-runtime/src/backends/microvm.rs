use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use tokio::process::Command;

use crate::backends::{resolve_adb, resolve_emulator, run_tool};
use crate::engine::{LaunchConfig, RunningSession, RuntimeEngine, RuntimeKind, RuntimeStatus};
use crate::error::RuntimeError;

/// Extensible Headless Micro-VM / Android SDK Emulator runtime manager.
///
/// Auto-discovers Android SDK `emulator` + AVDs (and optional QEMU AOSP micro-images),
/// boots an isolated instance on demand, waits for ADB readiness, and launches APKs.
#[derive(Debug, Clone)]
pub struct MicroVmBackend {
    pub images_dir: PathBuf,
}

impl Default for MicroVmBackend {
    fn default() -> Self {
        Self {
            images_dir: PathBuf::from(".aeroapk/microvm"),
        }
    }
}

impl MicroVmBackend {
    async fn first_avd() -> Option<String> {
        let out = run_tool("emulator", &["-list-avds"]).await.ok()?;
        out.lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with("INFO"))
            .map(str::to_string)
    }

    async fn has_running_emulator() -> bool {
        run_tool("adb", &["devices"])
            .await
            .map(|out| out.lines().any(|l| l.starts_with("emulator-") && l.contains("\tdevice")))
            .unwrap_or(false)
    }
}

#[async_trait]
impl RuntimeEngine for MicroVmBackend {
    fn kind(&self) -> RuntimeKind {
        RuntimeKind::MicroVm
    }

    fn display_name(&self) -> &'static str {
        "Aero Micro-VM / Android Emulator"
    }

    async fn probe(&self) -> RuntimeStatus {
        let has_emulator = resolve_emulator().is_some();
        let has_adb = resolve_adb().is_some();
        let avd = if has_emulator {
            Self::first_avd().await
        } else {
            None
        };
        let running = if has_adb {
            Self::has_running_emulator().await
        } else {
            false
        };

        let detail = match (has_emulator, &avd, running) {
            (true, Some(name), true) => format!("Emulator AVD '{name}' is running"),
            (true, Some(name), false) => {
                format!("AVD '{name}' ready — will auto-boot on first launch")
            }
            (true, None, _) => {
                "Android Emulator detected, but no AVD created yet (create one in Android Studio or Device Manager)".to_string()
            }
            (false, _, _) => {
                "Install Android Studio / SDK Emulator or WSA to run APKs locally".to_string()
            }
        };

        RuntimeStatus {
            kind: RuntimeKind::MicroVm,
            display_name: self.display_name().to_string(),
            available: has_emulator && has_adb && avd.is_some(),
            running,
            endpoint: avd,
            detail,
            supports_multi_instance: true,
            supports_snapshots: true,
        }
    }

    async fn install_apk(&self, apk_path: &Path) -> Result<(), RuntimeError> {
        if !Self::has_running_emulator().await {
            let avd = Self::first_avd().await.ok_or_else(|| {
                RuntimeError::Unavailable(
                    "No Android Virtual Device (AVD) found. Create an AVD in Android Studio or connect a phone via USB."
                        .to_string(),
                )
            })?;
            let emu = resolve_emulator().ok_or_else(|| {
                RuntimeError::Unavailable("Android emulator binary not found".to_string())
            })?;
            Command::new(emu)
                .args(["-avd", &avd, "-no-boot-anim", "-gpu", "auto"])
                .spawn()?;

            // Wait up to 60s for the emulator to come online over ADB
            for _ in 0..30 {
                if Self::has_running_emulator().await {
                    break;
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }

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
        _config: &LaunchConfig,
    ) -> Result<RunningSession, RuntimeError> {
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
            session_id: format!("microvm-{package_name}"),
            package_name: package_name.to_string(),
            runtime: RuntimeKind::MicroVm,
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
