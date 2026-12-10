pub mod axml;
pub mod error;
pub mod icon;
pub mod security;

use std::collections::BTreeSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::axml::parse_binary_manifest;
use crate::error::ApkParseError;
use crate::icon::{extract_icon_and_accent, score_icon_candidate};
use crate::security::{analyze_security, SecurityReport};

/// Rich, UI-ready metadata extracted from an `.apk` file in milliseconds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApkMetadata {
    pub file_path: PathBuf,
    pub file_size_bytes: u64,
    pub sha256: String,
    pub package_name: String,
    pub display_name: String,
    pub version_name: String,
    pub version_code: u32,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    pub launcher_activity: Option<String>,
    pub native_abis: Vec<String>,
    pub permissions: Vec<String>,
    pub icon_data_uri: Option<String>,
    pub accent_color: String,
    pub security: SecurityReport,
    pub parse_duration_ms: u64,
}

/// Inspects an Android `.apk` file natively in pure Rust.
///
/// Extracts binary `AndroidManifest.xml`, native architectures (`arm64-v8a`, `x86_64`, etc.),
/// highest-resolution launcher icon, adaptive accent color, SHA-256 fingerprint, and a
/// Security "Quick Peek" report.
pub fn inspect_apk(path: impl AsRef<Path>) -> Result<ApkMetadata, ApkParseError> {
    let start = Instant::now();
    let path = path.as_ref();
    if !path.exists() {
        return Err(ApkParseError::FileNotFound(path.to_path_buf()));
    }

    let file_size_bytes = std::fs::metadata(path)?.len();
    let sha256 = compute_sha256(path)?;

    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file)?;

    let mut manifest_bytes: Option<Vec<u8>> = None;
    let mut best_icon_entry: Option<(String, u32)> = None;
    let mut native_abis = BTreeSet::new();
    let mut archive_entries = Vec::with_capacity(archive.len());

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();

        if name == "AndroidManifest.xml" {
            let mut buf = Vec::with_capacity(entry.size() as usize);
            entry.read_to_end(&mut buf)?;
            manifest_bytes = Some(buf);
        } else if let Some(abi) = name
            .strip_prefix("lib/")
            .and_then(|rest| rest.split('/').next())
            .filter(|seg| !seg.is_empty())
        {
            native_abis.insert(abi.to_string());
        } else if let Some(score) = score_icon_candidate(&name) {
            let is_better = best_icon_entry
                .as_ref()
                .is_none_or(|(_, best)| score > *best);
            if is_better {
                best_icon_entry = Some((name.clone(), score));
            }
        }

        archive_entries.push(name);
    }

    let manifest_buf = manifest_bytes.ok_or(ApkParseError::MissingManifest)?;
    let manifest = parse_binary_manifest(&manifest_buf)?;

    let (icon_data_uri, accent_color) = if let Some((icon_path, _)) = best_icon_entry {
        let mut icon_entry = archive.by_name(&icon_path)?;
        let mut icon_bytes = Vec::with_capacity(icon_entry.size() as usize);
        icon_entry.read_to_end(&mut icon_bytes)?;
        let is_webp = icon_path.to_ascii_lowercase().ends_with(".webp");
        match extract_icon_and_accent(&icon_bytes, is_webp) {
            Some(extracted) => (Some(extracted.data_uri), extracted.accent_hex),
            None => (None, "#6366F1".to_string()),
        }
    } else {
        (None, "#6366F1".to_string())
    };

    let security = analyze_security(&manifest.permissions, &archive_entries, manifest.debuggable);

    let display_name = manifest
        .app_label
        .filter(|l| !l.starts_with('@'))
        .unwrap_or_else(|| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| humanize_package_name(&manifest.package_name))
        });

    Ok(ApkMetadata {
        file_path: path.to_path_buf(),
        file_size_bytes,
        sha256,
        package_name: manifest.package_name,
        display_name,
        version_name: manifest.version_name.unwrap_or_else(|| "1.0".to_string()),
        version_code: manifest.version_code.unwrap_or(1),
        min_sdk: manifest.min_sdk,
        target_sdk: manifest.target_sdk,
        launcher_activity: manifest.launcher_activity,
        native_abis: native_abis.into_iter().collect(),
        permissions: manifest.permissions,
        icon_data_uri,
        accent_color,
        security,
        parse_duration_ms: start.elapsed().as_millis() as u64,
    })
}

fn compute_sha256(path: &Path) -> Result<String, std::io::Error> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn humanize_package_name(pkg: &str) -> String {
    let tail = pkg.rsplit('.').next().unwrap_or(pkg);
    let mut chars = tail.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => pkg.to_string(),
    }
}
