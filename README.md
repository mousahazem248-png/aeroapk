# AeroAPK

**Ultra-fast, lightweight native Rust desktop application for inspecting, managing, and running Android `.apk` files on PC.**

## Architecture

AeroAPK is organized as a clean Cargo workspace separating binary parsing, runtime execution, domain state, and the Tauri v2 desktop shell:

```text
aeroapk/
├── Cargo.toml                        # Workspace manifest & strict clippy/rust lints
├── crates/
│   ├── aero-apk-parser/              # Pure-Rust APK/AXML binary parser, icon/accent extractor & Security Quick-Peek
│   ├── aero-runtime/                 # Async RuntimeEngine trait + WSA, Waydroid, ADB+scrcpy, and Micro-VM backends
│   └── aero-core/                    # App Library store, Device Profiles, Keymapping schema & Live Telemetry HUD
└── apps/
    └── desktop/                      # Tauri v2 desktop app (Rust IPC backend + React/TypeScript glassmorphism UI)
```

## Prerequisites

1. **Rust Toolchain (1.80+ stable)**:
   - Windows: `winget install Rustlang.Rustup` (or download from [rustup.rs](https://rustup.rs))
   - Linux/macOS: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
2. **Node.js 20+** (for the Tauri v2 Vite frontend)
3. **Android Runtime Bridge** (at least one for live execution):
   - **Windows**: WSA (`WsaClient.exe`) + `adb` (Android Platform Tools)
   - **Linux**: `waydroid`
   - **Cross-platform**: `adb` + `scrcpy` (v3.0+ for isolated `--new-display` virtual app windows)

## Quick Start

```bash
# 1. Verify Rust workspace compiles cleanly
cargo check --workspace

# 2. Install frontend dependencies
cd apps/desktop
npm install

# 3. Launch AeroAPK in development mode
npm run tauri dev
```
