pub mod adb_scrcpy;
pub mod microvm;
pub mod waydroid;
pub mod wsa;

use std::path::PathBuf;

use tokio::process::Command;

use crate::error::RuntimeError;

/// Locates `adb` in PATH or standard Android SDK installation directories.
pub(crate) fn resolve_adb() -> Option<PathBuf> {
    if let Ok(path) = which::which("adb") {
        return Some(path);
    }

    let bin_name = if cfg!(target_os = "windows") {
        "adb.exe"
    } else {
        "adb"
    };

    for base in candidate_sdk_roots() {
        let candidate = base.join("platform-tools").join(bin_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Locates the Android SDK `emulator` binary in PATH or standard SDK directories.
pub(crate) fn resolve_emulator() -> Option<PathBuf> {
    if let Ok(path) = which::which("emulator") {
        return Some(path);
    }

    let bin_name = if cfg!(target_os = "windows") {
        "emulator.exe"
    } else {
        "emulator"
    };

    for base in candidate_sdk_roots() {
        let candidate = base.join("emulator").join(bin_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn candidate_sdk_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for env_key in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(val) = std::env::var(env_key) {
            if !val.is_empty() {
                roots.push(PathBuf::from(val));
            }
        }
    }
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        roots.push(PathBuf::from(local_app).join("Android").join("Sdk"));
    }
    if let Ok(home) = std::env::var("HOME") {
        roots.push(PathBuf::from(&home).join("Android").join("Sdk"));
        roots.push(PathBuf::from(home).join("Library").join("Android").join("sdk"));
    }
    roots
}

/// Runs a short-lived CLI tool asynchronously and captures stdout on success.
pub(crate) async fn run_tool(program: &str, args: &[&str]) -> Result<String, RuntimeError> {
    let resolved = if program == "adb" {
        resolve_adb()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| program.to_string())
    } else if program == "emulator" {
        resolve_emulator()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| program.to_string())
    } else {
        program.to_string()
    };

    let output = Command::new(&resolved).args(args).output().await?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let message = if stderr.is_empty() { stdout } else { stderr };
        Err(RuntimeError::CommandFailed {
            tool: resolved,
            message,
        })
    }
}
