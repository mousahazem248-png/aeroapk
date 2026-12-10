import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Activity,
  Cpu,
  Pin,
  Play,
  RefreshCw,
  Search,
  ShieldAlert,
  ShieldCheck,
  Smartphone,
  Trash2,
  Upload,
} from "lucide-react";

interface PermissionFinding {
  permission: string;
  short_name: string;
  risk: "critical" | "high" | "medium" | "low";
  reason: string;
}

interface SecurityReport {
  safety_score: number;
  overall_risk: "critical" | "high" | "medium" | "low";
  flagged_permissions: PermissionFinding[];
  detected_trackers: { name: string; category: string }[];
  warnings: string[];
}

interface ApkMetadata {
  file_path: string;
  file_size_bytes: number;
  sha256: string;
  package_name: string;
  display_name: string;
  version_name: string;
  version_code: number;
  min_sdk?: number;
  target_sdk?: number;
  native_abis: string[];
  permissions: string[];
  icon_data_uri?: string;
  accent_color: string;
  security: SecurityReport;
  parse_duration_ms: number;
}

interface LibraryEntry {
  metadata: ApkMetadata;
  pinned: boolean;
  category: string;
  preferred_profile_id: string;
}

interface LaunchConfig {
  profile_id: string;
  width: number;
  height: number;
  dpi: number;
  target_fps: number;
  enable_clipboard_sync: boolean;
  floating_window: boolean;
}

interface DeviceProfile {
  id: string;
  name: string;
  tagline: string;
  launch: LaunchConfig;
}

interface RuntimeStatus {
  kind: "wsa" | "waydroid" | "adb_scrcpy" | "micro_vm";
  display_name: string;
  available: boolean;
  running: boolean;
  detail: string;
}

interface PerformanceSnapshot {
  cpu_usage_percent: number;
  ram_used_mb: number;
  ram_total_mb: number;
  aero_process_ram_mb: number;
  target_fps: number;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function App() {
  const [runtimes, setRuntimes] = useState<RuntimeStatus[]>([]);
  const [selectedRuntime, setSelectedRuntime] = useState<RuntimeStatus["kind"] | null>(null);
  const [profiles, setProfiles] = useState<DeviceProfile[]>([]);
  const [selectedProfileId, setSelectedProfileId] = useState<string>("gaming-phone");
  const [library, setLibrary] = useState<LibraryEntry[]>([]);
  const [search, setSearch] = useState("");
  const [preview, setPreview] = useState<ApkMetadata | null>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [hudVisible, setHudVisible] = useState(true);
  const [perf, setPerf] = useState<PerformanceSnapshot | null>(null);
  const [statusMsg, setStatusMsg] = useState<string>("Ready — drop any .apk file to inspect");

  const activeProfile = useMemo(
    () => profiles.find((p) => p.id === selectedProfileId) ?? profiles[0],
    [profiles, selectedProfileId]
  );

  async function refreshRuntimes() {
    try {
      const list = await invoke<RuntimeStatus[]>("probe_runtimes");
      setRuntimes(list);
    } catch (err) {
      setStatusMsg(String(err));
    }
  }

  async function refreshLibrary() {
    try {
      const list = await invoke<LibraryEntry[]>("get_library");
      setLibrary(list);
    } catch {
      // ignore initial read error
    }
  }

  useEffect(() => {
    refreshRuntimes();
    refreshLibrary();
    invoke<DeviceProfile[]>("get_device_profiles")
      .then((list) => {
        setProfiles(list);
        if (list.length > 0) setSelectedProfileId(list[0].id);
      })
      .catch(() => {});
  }, []);

  // OS-level Tauri v2 drag & drop listener
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "over") {
          setIsDragging(true);
        } else if (event.payload.type === "leave") {
          setIsDragging(false);
        } else if (event.payload.type === "drop") {
          setIsDragging(false);
          const first = event.payload.paths[0];
          if (!first) return;
          if (first.toLowerCase().endsWith(".apk")) {
            inspectPath(first);
          } else {
            // Smart File Sharing for non-APK files
            setStatusMsg(`Transferring ${first.split(/[\\/]/).pop()} to Android...`);
            invoke<string>("push_file_to_runtime", {
              localPath: first,
              runtime: selectedRuntime,
            })
              .then((remote) => setStatusMsg(`Transferred to ${remote}`))
              .catch((err) => setStatusMsg(`File transfer failed: ${String(err)}`));
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      if (unlisten) unlisten();
    };
  }, [selectedRuntime]);

  useEffect(() => {
    if (!hudVisible) return;
    const timer = setInterval(() => {
      invoke<PerformanceSnapshot>("sample_performance", {
        targetFps: activeProfile?.launch.target_fps ?? 120,
      })
        .then(setPerf)
        .catch(() => {});
    }, 1500);
    return () => clearInterval(timer);
  }, [hudVisible, activeProfile]);

  useEffect(() => {
    if (preview?.accent_color) {
      document.documentElement.style.setProperty("--accent", preview.accent_color);
    }
  }, [preview]);

  async function inspectPath(path: string) {
    try {
      const meta = await invoke<ApkMetadata>("inspect_apk_file", { path });
      setPreview(meta);
      await invoke("add_to_library", { metadata: meta, category: "Apps" });
      await refreshLibrary();
      setStatusMsg(`Inspected ${meta.display_name} in ${meta.parse_duration_ms} ms`);
    } catch (err) {
      setStatusMsg(`APK parse error: ${String(err)}`);
    }
  }

  async function pickApk() {
    const selected = await open({
      multiple: false,
      filters: [{ name: "Android Package", extensions: ["apk"] }],
    });
    if (typeof selected === "string") {
      await inspectPath(selected);
    }
  }

  async function launchApk(apkPath: string) {
    setStatusMsg("Installing & launching APK...");
    try {
      const session = await invoke<{ session_id: string }>("install_and_launch_apk", {
        apkPath,
        runtime: selectedRuntime,
        config: activeProfile?.launch ?? null,
      });
      setStatusMsg(`Running session: ${session.session_id}`);
      await refreshLibrary();
    } catch (err) {
      setStatusMsg(`Launch failed: ${String(err)}`);
    }
  }

  async function togglePin(pkg: string) {
    await invoke("toggle_pin_app", { packageName: pkg });
    await refreshLibrary();
  }

  async function removeApp(pkg: string) {
    await invoke("uninstall_app", { packageName: pkg, runtime: selectedRuntime });
    await refreshLibrary();
    if (preview?.package_name === pkg) setPreview(null);
    setStatusMsg(`Removed ${pkg}`);
  }

  const filteredLibrary = useMemo(() => {
    const q = search.trim().toLowerCase();
    return [...library]
      .filter(
        (e) =>
          !q ||
          e.metadata.display_name.toLowerCase().includes(q) ||
          e.metadata.package_name.toLowerCase().includes(q)
      )
      .sort((a, b) => Number(b.pinned) - Number(a.pinned));
  }, [library, search]);

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="brand">
          <div className="brand-mark">A</div>
          <div>
            <h1 style={{ fontSize: 20, fontWeight: 700, letterSpacing: "-0.02em" }}>AeroAPK</h1>
            <p style={{ fontSize: 12, color: "var(--text-muted)" }}>
              Ultra-Fast Native Rust Android Runtime Launcher
            </p>
          </div>
        </div>

        <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
          <button className="btn-ghost" onClick={refreshRuntimes} title="Refresh runtimes">
            <RefreshCw size={14} style={{ verticalAlign: "-2px" }} />
          </button>
          <button className="btn-ghost" onClick={() => setHudVisible((v) => !v)}>
            <Activity size={14} style={{ verticalAlign: "-2px", marginRight: 6 }} />
            {hudVisible ? "Hide HUD" : "Show HUD"}
          </button>
          <button className="btn-primary" onClick={pickApk}>
            <Upload size={14} style={{ verticalAlign: "-2px", marginRight: 6 }} />
            Open APK
          </button>
        </div>
      </header>

      <section
        className={`glass-panel dropzone ${isDragging ? "dropzone-active" : ""}`}
        onClick={pickApk}
      >
        <Upload size={30} style={{ color: "var(--accent)", marginBottom: 10 }} />
        <h2 style={{ fontSize: 18, marginBottom: 6 }}>
          {isDragging ? "Release to inspect APK" : "Drop any .apk file here to inspect & launch"}
        </h2>
        <p style={{ fontSize: 13, color: "var(--text-muted)" }}>
          Pure-Rust AXML inspection · Security Quick-Peek · Adaptive icon theming · Smart File Share
        </p>
      </section>

      {preview && (
        <section className="glass-panel" style={{ padding: 24, display: "grid", gap: 16 }}>
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 16 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 16 }}>
              {preview.icon_data_uri ? (
                <img
                  src={preview.icon_data_uri}
                  alt={preview.display_name}
                  style={{ width: 64, height: 64, borderRadius: 16 }}
                />
              ) : (
                <div className="brand-mark" style={{ width: 64, height: 64, fontSize: 24 }}>
                  {preview.display_name.slice(0, 1).toUpperCase()}
                </div>
              )}
              <div>
                <h3 style={{ fontSize: 20, fontWeight: 700 }}>{preview.display_name}</h3>
                <p style={{ fontSize: 13, color: "var(--text-muted)" }}>
                  {preview.package_name} · v{preview.version_name} ({preview.version_code}) ·{" "}
                  {formatBytes(preview.file_size_bytes)}
                </p>
                <p style={{ fontSize: 12, color: "var(--text-muted)", marginTop: 4 }}>
                  ABIs: {preview.native_abis.join(", ") || "universal"} · Parsed in{" "}
                  {preview.parse_duration_ms}ms
                </p>
              </div>
            </div>

            <button className="btn-primary" onClick={() => launchApk(preview.file_path)}>
              <Play size={14} style={{ verticalAlign: "-2px", marginRight: 6 }} />
              Launch App
            </button>
          </div>

          <div className="security-box">
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
              <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                {preview.security.safety_score >= 75 ? (
                  <ShieldCheck size={18} color="#34d399" />
                ) : (
                  <ShieldAlert size={18} color="#f59e0b" />
                )}
                <span style={{ fontSize: 13 }}>
                  Security Quick-Peek: <strong>{preview.security.safety_score}/100</strong> ·{" "}
                  {preview.security.flagged_permissions.length} sensitive permissions ·{" "}
                  {preview.security.detected_trackers.length} tracker SDKs
                </span>
              </div>
              <span className={`risk-pill risk-${preview.security.overall_risk}`}>
                {preview.security.overall_risk} risk
              </span>
            </div>

            {preview.security.flagged_permissions.length > 0 && (
              <div style={{ display: "flex", flexWrap: "wrap", gap: 6, marginTop: 10 }}>
                {preview.security.flagged_permissions.slice(0, 6).map((p) => (
                  <span key={p.permission} className="tag-pill" title={p.reason}>
                    {p.short_name}
                  </span>
                ))}
              </div>
            )}
          </div>
        </section>
      )}

      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 16 }}>
        <section className="glass-panel" style={{ padding: 18 }}>
          <h3 className="section-label">
            <Smartphone size={13} style={{ verticalAlign: "-2px", marginRight: 6 }} />
            DEVICE PROFILE
          </h3>
          <div style={{ display: "grid", gap: 8 }}>
            {profiles.map((prof) => (
              <button
                key={prof.id}
                className={`profile-row ${prof.id === selectedProfileId ? "profile-row-active" : ""}`}
                onClick={() => setSelectedProfileId(prof.id)}
              >
                <strong>{prof.name}</strong>
                <span>{prof.tagline}</span>
              </button>
            ))}
          </div>
        </section>

        <section className="glass-panel" style={{ padding: 18 }}>
          <h3 className="section-label">EXECUTION RUNTIMES</h3>
          <div style={{ display: "grid", gap: 8 }}>
            {runtimes.map((rt) => (
              <button
                key={rt.kind}
                className={`profile-row ${selectedRuntime === rt.kind ? "profile-row-active" : ""}`}
                onClick={() =>
                  setSelectedRuntime((prev) => (prev === rt.kind ? null : rt.kind))
                }
              >
                <div style={{ display: "flex", justifyContent: "space-between", width: "100%" }}>
                  <strong>{rt.display_name}</strong>
                  <span
                    style={{
                      fontSize: 11,
                      color: rt.running ? "#34d399" : rt.available ? "#60a5fa" : "var(--text-muted)",
                    }}
                  >
                    {rt.running ? "ONLINE" : rt.available ? "READY" : "OFFLINE"}
                  </span>
                </div>
                <span>{rt.detail}</span>
              </button>
            ))}
          </div>
        </section>
      </div>

      <section className="glass-panel" style={{ padding: 20 }}>
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: 14 }}>
          <h3 className="section-label" style={{ marginBottom: 0 }}>
            APP LIBRARY ({library.length})
          </h3>
          <div className="search-box">
            <Search size={13} color="var(--text-muted)" />
            <input
              placeholder="Search installed APKs..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>
        </div>

        {filteredLibrary.length === 0 ? (
          <p style={{ fontSize: 13, color: "var(--text-muted)", padding: "12px 0" }}>
            No APKs in your library yet. Drop an `.apk` file above to add it.
          </p>
        ) : (
          <div className="library-grid">
            {filteredLibrary.map((item) => (
              <div
                key={item.metadata.package_name}
                className="library-card"
                onClick={() => setPreview(item.metadata)}
              >
                <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                  {item.metadata.icon_data_uri ? (
                    <img
                      src={item.metadata.icon_data_uri}
                      alt={item.metadata.display_name}
                      style={{ width: 42, height: 42, borderRadius: 11 }}
                    />
                  ) : (
                    <div className="brand-mark" style={{ width: 42, height: 42 }}>
                      {item.metadata.display_name.slice(0, 1).toUpperCase()}
                    </div>
                  )}
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <strong style={{ display: "block", fontSize: 14, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {item.metadata.display_name}
                    </strong>
                    <span style={{ fontSize: 11, color: "var(--text-muted)" }}>
                      v{item.metadata.version_name}
                    </span>
                  </div>
                </div>
                <div style={{ display: "flex", gap: 6, marginTop: 12 }}>
                  <button
                    className="btn-primary"
                    style={{ flex: 1, padding: "6px 10px", fontSize: 12 }}
                    onClick={(e) => {
                      e.stopPropagation();
                      launchApk(item.metadata.file_path);
                    }}
                  >
                    <Play size={12} style={{ verticalAlign: "-1px", marginRight: 4 }} />
                    Launch
                  </button>
                  <button
                    className="btn-ghost"
                    style={{ padding: "6px 8px" }}
                    onClick={(e) => {
                      e.stopPropagation();
                      togglePin(item.metadata.package_name);
                    }}
                    title="Pin app"
                  >
                    <Pin size={12} color={item.pinned ? "var(--accent)" : undefined} />
                  </button>
                  <button
                    className="btn-ghost"
                    style={{ padding: "6px 8px" }}
                    onClick={(e) => {
                      e.stopPropagation();
                      removeApp(item.metadata.package_name);
                    }}
                    title="Uninstall"
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      <p style={{ fontSize: 12, color: "var(--text-muted)" }}>{statusMsg}</p>

      {hudVisible && perf && (
        <aside className="glass-panel hud-pill">
          <span>
            <Cpu size={12} style={{ verticalAlign: "-2px", marginRight: 4 }} />
            CPU <strong>{perf.cpu_usage_percent.toFixed(1)}%</strong>
          </span>
          <span>
            Aero RAM <strong>{perf.aero_process_ram_mb} MB</strong>
          </span>
          <span>
            Target <strong>{perf.target_fps} FPS</strong>
          </span>
        </aside>
      )}
    </div>
  );
}
