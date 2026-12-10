use aero_runtime::LaunchConfig;
use serde::{Deserialize, Serialize};

/// Preset or custom device form-factor profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceProfile {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub launch: LaunchConfig,
}

/// Single keyboard-to-touch binding for gaming and desktop productivity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyTouchBinding {
    pub key: String,
    pub label: String,
    /// Normalized X coordinate (0.0..=1.0) on the Android viewport.
    pub x: f32,
    /// Normalized Y coordinate (0.0..=1.0) on the Android viewport.
    pub y: f32,
}

/// Built-in curated device profiles shipped with AeroAPK.
pub fn builtin_profiles() -> Vec<DeviceProfile> {
    vec![
        DeviceProfile {
            id: "gaming-phone".to_string(),
            name: "High-FPS Gaming Phone".to_string(),
            tagline: "1080×2400 · 120 FPS · Low-Latency Input".to_string(),
            launch: LaunchConfig {
                profile_id: "gaming-phone".to_string(),
                width: 1080,
                height: 2400,
                dpi: 420,
                target_fps: 120,
                enable_clipboard_sync: true,
                floating_window: false,
            },
        },
        DeviceProfile {
            id: "tablet-mode".to_string(),
            name: "Tablet Mode".to_string(),
            tagline: "1920×1200 · 90 FPS · Widescreen Workspace".to_string(),
            launch: LaunchConfig {
                profile_id: "tablet-mode".to_string(),
                width: 1920,
                height: 1200,
                dpi: 280,
                target_fps: 90,
                enable_clipboard_sync: true,
                floating_window: false,
            },
        },
        DeviceProfile {
            id: "compact-float".to_string(),
            name: "Compact Floating Window".to_string(),
            tagline: "720×1480 · 60 FPS · Always-on-Top PiP".to_string(),
            launch: LaunchConfig {
                profile_id: "compact-float".to_string(),
                width: 720,
                height: 1480,
                dpi: 320,
                target_fps: 60,
                enable_clipboard_sync: true,
                floating_window: true,
            },
        },
    ]
}
