use std::path::PathBuf;

use aero_apk_parser::ApkMetadata;
use chrono::{DateTime, Utc};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("unable to resolve OS application data directory")]
    NoDataDir,
    #[error("I/O error accessing library store: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

/// An APK registered in the user's AeroAPK Library.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryEntry {
    pub metadata: ApkMetadata,
    pub pinned: bool,
    pub category: String,
    pub preferred_profile_id: String,
    pub added_at: DateTime<Utc>,
    pub last_launched_at: Option<DateTime<Utc>>,
}

/// Lightweight, atomic JSON-backed store for installed and pinned APKs.
#[derive(Debug)]
pub struct LibraryStore {
    store_path: PathBuf,
    entries: Vec<LibraryEntry>,
}

impl LibraryStore {
    /// Opens or initializes the library store in the OS-standard app data directory.
    pub fn open_default() -> Result<Self, LibraryError> {
        let dirs = ProjectDirs::from("dev", "aeroapk", "AeroAPK").ok_or(LibraryError::NoDataDir)?;
        let data_dir = dirs.data_dir();
        std::fs::create_dir_all(data_dir)?;
        let store_path = data_dir.join("library.json");

        let entries = if store_path.exists() {
            let raw = std::fs::read_to_string(&store_path)?;
            serde_json::from_str(&raw).unwrap_or_default()
        } else {
            Vec::new()
        };

        Ok(Self {
            store_path,
            entries,
        })
    }

    pub fn list(&self) -> &[LibraryEntry] {
        &self.entries
    }

    /// Inserts or updates an APK entry by `package_name` and persists to disk.
    pub fn upsert(&mut self, metadata: ApkMetadata, category: Option<String>) -> Result<LibraryEntry, LibraryError> {
        let now = Utc::now();
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.metadata.package_name == metadata.package_name)
        {
            existing.metadata = metadata;
            if let Some(cat) = category {
                existing.category = cat;
            }
            let cloned = existing.clone();
            self.save()?;
            return Ok(cloned);
        }

        let entry = LibraryEntry {
            metadata,
            pinned: false,
            category: category.unwrap_or_else(|| "Apps".to_string()),
            preferred_profile_id: "gaming-phone".to_string(),
            added_at: now,
            last_launched_at: None,
        };
        self.entries.push(entry.clone());
        self.save()?;
        Ok(entry)
    }

    pub fn toggle_pin(&mut self, package_name: &str) -> Result<bool, LibraryError> {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| e.metadata.package_name == package_name)
        {
            entry.pinned = !entry.pinned;
            let pinned = entry.pinned;
            self.save()?;
            return Ok(pinned);
        }
        Ok(false)
    }

    pub fn mark_launched(&mut self, package_name: &str) -> Result<(), LibraryError> {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| e.metadata.package_name == package_name)
        {
            entry.last_launched_at = Some(Utc::now());
            self.save()?;
        }
        Ok(())
    }

    pub fn remove(&mut self, package_name: &str) -> Result<bool, LibraryError> {
        let before = self.entries.len();
        self.entries
            .retain(|e| e.metadata.package_name != package_name);
        let removed = self.entries.len() < before;
        if removed {
            self.save()?;
        }
        Ok(removed)
    }

    fn save(&self) -> Result<(), LibraryError> {
        let json = serde_json::to_string_pretty(&self.entries)?;
        let tmp_path = self.store_path.with_extension("json.tmp");
        std::fs::write(&tmp_path, json)?;
        std::fs::rename(tmp_path, &self.store_path)?;
        Ok(())
    }
}
