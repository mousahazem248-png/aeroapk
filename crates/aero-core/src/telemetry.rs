use serde::{Deserialize, Serialize};
use sysinfo::System;

/// Snapshot of host and AeroAPK runtime performance metrics for the Live HUD.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceSnapshot {
    pub cpu_usage_percent: f32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub aero_process_ram_mb: u64,
    pub target_fps: u32,
}

/// Low-overhead system telemetry collector for the toggleable Performance HUD.
pub struct TelemetryCollector {
    sys: System,
    current_pid: sysinfo::Pid,
}

impl Default for TelemetryCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryCollector {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let current_pid = sysinfo::Pid::from_u32(std::process::id());
        Self { sys, current_pid }
    }

    pub fn sample(&mut self, target_fps: u32) -> PerformanceSnapshot {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.sys.refresh_processes(
            sysinfo::ProcessesToUpdate::Some(&[self.current_pid]),
            true,
        );

        let cpu_usage_percent = self.sys.global_cpu_usage();
        let ram_used_mb = self.sys.used_memory() / (1024 * 1024);
        let ram_total_mb = self.sys.total_memory() / (1024 * 1024);
        let aero_process_ram_mb = self
            .sys
            .process(self.current_pid)
            .map_or(0, |p| p.memory() / (1024 * 1024));

        PerformanceSnapshot {
            cpu_usage_percent,
            ram_used_mb,
            ram_total_mb,
            aero_process_ram_mb,
            target_fps,
        }
    }
}
