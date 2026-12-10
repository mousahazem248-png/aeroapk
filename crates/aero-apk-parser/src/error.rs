use std::path::PathBuf;
use thiserror::Error;

/// Errors returned while inspecting an Android `.apk` archive.
#[derive(Debug, Error)]
pub enum ApkParseError {
    #[error("APK file not found: {0}")]
    FileNotFound(PathBuf),

    #[error("I/O error while reading APK: {0}")]
    Io(#[from] std::io::Error),

    #[error("invalid or corrupted ZIP archive: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("missing AndroidManifest.xml in APK archive")]
    MissingManifest,

    #[error("malformed Android Binary XML (AXML): {0}")]
    MalformedAxml(String),

    #[error("failed to decode APK icon image: {0}")]
    IconDecode(#[from] image::ImageError),
}
