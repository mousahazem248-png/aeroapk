pub mod adb_scrcpy;
pub mod microvm;
pub mod waydroid;
pub mod wsa;

use tokio::process::Command;

use crate::error::RuntimeError;

/// Runs a short-lived CLI tool asynchronously and captures stdout on success.
pub(crate) async fn run_tool(program: &str, args: &[&str]) -> Result<String, RuntimeError> {
    let output = Command::new(program).args(args).output().await?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let message = if stderr.is_empty() { stdout } else { stderr };
        Err(RuntimeError::CommandFailed {
            tool: program.to_string(),
            message,
        })
    }
}
