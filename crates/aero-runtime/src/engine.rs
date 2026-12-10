use std::path::Path;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::RuntimeError;

/// Supported execution engine families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeKind {
    /// Windows Subsystem for Android (native Windows integration).
    Wsa,
    /// Waydroid Linux container runtime.
    Waydroid,
    /// Universal ADB + scrcpy-inspired low-latency video/input streaming bridge.
    AdbScrcpy,
    /// Extensible isolated Micro-VM / Headless Android Runtime fallback.
    MicroVm,
}

/// Live health and capability probe for a runtime backend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeStatus {
    pub kind: RuntimeKind,
    pub display_name: String,
    pub available: bool,
    pub running: bool,
    pub endpoint: Option<String>,
    pub detail: String,
    pub supports_multi_instance: bool,
    pub supports_snapshots: bool,
}

/// Resolution, DPI, and refresh parameters applied when launching an APK.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchConfig {
    pub profile_id: String,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub target_fps: u32,
    pub enable_clipboard_sync: bool,
    pub floating_window: bool,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            profile_id: "gaming-phone".to_string(),
            width: 1080,
            height: 2400,
            dpi: 420,
            target_fps: 120,
            enable_clipboard_sync: true,
            floating_window: false,
        }
    }
}

/// Handle returned when an Android application session is launched.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningSession {
    pub session_id: String,
    pub package_name: String,
    pub runtime: RuntimeKind,
    pub pid: Option<u32>,
}

/// Modular async abstraction over any Android APK execution backend.
#[async_trait]
pub trait RuntimeEngine: Send + Sync {
    /// Unique identifier for this backend.
    fn kind(&self) -> RuntimeKind;

    /// Human-readable label shown in the UI runtime switcher.
    fn display_name(&self) -> &'static str;

    /// Checks whether this runtime is installed, reachable, and ready.
    async fn probe(&self) -> RuntimeStatus;

    /// Installs an `.apk` into the runtime environment.
    async fn install_apk(&self, apk_path: &Path) -> Result<(), RuntimeError>;

    /// Uninstalls a package by its Android application ID.
    async fn uninstall_package(&self, package_name: &str) -> Result<(), RuntimeError>;

    /// Launches an installed package with the given device profile configuration.
    async fn launch_package(
        &self,
        package_name: &str,
        config: &LaunchConfig,
    ) -> Result<RunningSession, RuntimeError>;

    /// Transfers a local PC file into the running Android environment (Smart File Sharing).
    async fn push_file(
        &self,
        local_path: &Path,
        remote_dir: &str,
    ) -> Result<String, RuntimeError>;

    /// Pushes PC clipboard text into the Android session.
    async fn sync_clipboard(&self, text: &str) -> Result<(), RuntimeError>;
}
