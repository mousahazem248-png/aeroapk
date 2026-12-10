use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::engine::{LaunchConfig, RunningSession, RuntimeEngine, RuntimeKind, RuntimeStatus};
use crate::error::RuntimeError;

/// Extensible Headless Micro-VM / Isolated Android Runtime manager.
///
/// Designed to host a lightweight AOSP image via WHPX (Windows), KVM (Linux),
/// or HVF (macOS) with multi-instance isolation and fast copy-on-write snapshots.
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

#[async_trait]
impl RuntimeEngine for MicroVmBackend {
    fn kind(&self) -> RuntimeKind {
        RuntimeKind::MicroVm
    }

    fn display_name(&self) -> &'static str {
        "Aero Micro-VM (Isolated Headless AOSP)"
    }

    async fn probe(&self) -> RuntimeStatus {
        let has_qemu = which::which("qemu-system-x86_64").is_ok();
        let has_image = self.images_dir.join("system.img").exists();

        let detail = if has_qemu && has_image {
            "Micro-VM image ready (WHPX/KVM accelerated)".to_string()
        } else if has_qemu {
            "Hypervisor detected — download Aero AOSP base image to enable zero-config VM"
                .to_string()
        } else {
            "Extensible fallback backend (install QEMU/WHPX + AOSP micro-image)".to_string()
        };

        RuntimeStatus {
            kind: RuntimeKind::MicroVm,
            display_name: self.display_name().to_string(),
            available: has_qemu && has_image,
            running: false,
            endpoint: Some("127.0.0.1:5555".to_string()),
            detail,
            supports_multi_instance: true,
            supports_snapshots: true,
        }
    }

    async fn install_apk(&self, _apk_path: &Path) -> Result<(), RuntimeError> {
        Err(RuntimeError::Unavailable(
            "Micro-VM AOSP base image is not provisioned yet".to_string(),
        ))
    }

    async fn uninstall_package(&self, _package_name: &str) -> Result<(), RuntimeError> {
        Err(RuntimeError::Unavailable(
            "Micro-VM instance is not running".to_string(),
        ))
    }

    async fn launch_package(
        &self,
        _package_name: &str,
        _config: &LaunchConfig,
    ) -> Result<RunningSession, RuntimeError> {
        Err(RuntimeError::Unavailable(
            "Micro-VM AOSP base image is not provisioned yet".to_string(),
        ))
    }

    async fn push_file(
        &self,
        _local_path: &Path,
        _remote_dir: &str,
    ) -> Result<String, RuntimeError> {
        Err(RuntimeError::Unsupported(
            "Micro-VM file bridge requires an active VM instance".to_string(),
        ))
    }

    async fn sync_clipboard(&self, _text: &str) -> Result<(), RuntimeError> {
        Err(RuntimeError::Unsupported(
            "Micro-VM clipboard bridge requires an active VM instance".to_string(),
        ))
    }
}
