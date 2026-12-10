use std::io::{Cursor, Read};

use byteorder::{LittleEndian, ReadBytesExt};
use serde::{Deserialize, Serialize};

use crate::error::ApkParseError;

const CHUNK_AXML_FILE: u16 = 0x0003;
const CHUNK_STRING_POOL: u16 = 0x0001;
const CHUNK_RESOURCE_IDS: u16 = 0x0180;
const CHUNK_START_ELEMENT: u16 = 0x0102;

const TYPE_STRING: u8 = 0x03;
const TYPE_INT_DEC: u8 = 0x10;
const TYPE_INT_HEX: u8 = 0x11;
const TYPE_INT_BOOLEAN: u8 = 0x12;

const FLAG_UTF8: u32 = 1 << 8;

/// Parsed metadata extracted directly from binary `AndroidManifest.xml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ManifestInfo {
    pub package_name: String,
    pub version_name: Option<String>,
    pub version_code: Option<u32>,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    pub app_label: Option<String>,
    pub debuggable: bool,
    pub allow_backup: bool,
    pub permissions: Vec<String>,
    pub launcher_activity: Option<String>,
}

/// Parses an Android Binary XML (`AndroidManifest.xml`) byte buffer in pure Rust.
pub fn parse_binary_manifest(bytes: &[u8]) -> Result<ManifestInfo, ApkParseError> {
    if bytes.len() < 8 {
        return Err(ApkParseError::MalformedAxml("buffer shorter than 8-byte header".into()));
    }

    let mut cursor = Cursor::new(bytes);
    let file_type = cursor.read_u16::<LittleEndian>()?;
    let _header_size = cursor.read_u16::<LittleEndian>()?;
    let _file_size = cursor.read_u32::<LittleEndian>()?;

    if file_type != CHUNK_AXML_FILE {
        return Err(ApkParseError::MalformedAxml(format!(
            "unexpected root chunk type: 0x{file_type:04X}"
        )));
    }

    let mut strings: Vec<String> = Vec::new();
    let mut info = ManifestInfo::default();
    let total_len = bytes.len() as u64;

    while cursor.position() + 8 <= total_len {
        let chunk_start = cursor.position();
        let chunk_type = cursor.read_u16::<LittleEndian>()?;
        let chunk_header_size = cursor.read_u16::<LittleEndian>()?;
        let chunk_size = cursor.read_u32::<LittleEndian>()?;

        if chunk_size < 8 || chunk_start + u64::from(chunk_size) > total_len {
            break;
        }

        match chunk_type {
            CHUNK_STRING_POOL => {
                strings = parse_string_pool(bytes, chunk_start as usize, chunk_size as usize)?;
            }
            CHUNK_RESOURCE_IDS => {
                // Resource ID map — skipped safely; attribute names are resolved via string pool.
            }
            CHUNK_START_ELEMENT => {
                parse_start_element(
                    &mut cursor,
                    chunk_start + u64::from(chunk_header_size),
                    &strings,
                    &mut info,
                )?;
            }
            _ => {}
        }

        cursor.set_position(chunk_start + u64::from(chunk_size));
    }

    if info.package_name.is_empty() {
        return Err(ApkParseError::MalformedAxml(
            "package name not found in manifest".into(),
        ));
    }

    Ok(info)
}

fn parse_string_pool(
    bytes: &[u8],
    chunk_start: usize,
    chunk_size: usize,
) -> Result<Vec<String>, ApkParseError> {
    let slice = &bytes[chunk_start..chunk_start + chunk_size];
    let mut c = Cursor::new(slice);
    c.set_position(8); // skip type, header_size, chunk_size

    let string_count = c.read_u32::<LittleEndian>()? as usize;
    let _style_count = c.read_u32::<LittleEndian>()?;
    let flags = c.read_u32::<LittleEndian>()?;
    let strings_start = c.read_u32::<LittleEndian>()? as usize;
    let _styles_start = c.read_u32::<LittleEndian>()?;

    let is_utf8 = (flags & FLAG_UTF8) != 0;
    let mut offsets = Vec::with_capacity(string_count);
    for _ in 0..string_count {
        offsets.push(c.read_u32::<LittleEndian>()? as usize);
    }

    let mut pool = Vec::with_capacity(string_count);
    for rel_offset in offsets {
        let pos = strings_start.saturating_add(rel_offset);
        if pos >= slice.len() {
            pool.push(String::new());
            continue;
        }

        let s = if is_utf8 {
            read_utf8_string(&slice[pos..])
        } else {
            read_utf16_string(&slice[pos..])
        };
        pool.push(s);
    }

    Ok(pool)
}

fn read_utf8_string(data: &[u8]) -> String {
    let mut idx = 0;
    if idx >= data.len() {
        return String::new();
    }
    // Skip UTF-16 char length (1 or 2 bytes)
    let char_len = data[idx];
    idx += if (char_len & 0x80) != 0 { 2 } else { 1 };
    if idx >= data.len() {
        return String::new();
    }
    // Read UTF-8 byte length (1 or 2 bytes)
    let byte_len = if (data[idx] & 0x80) != 0 && idx + 1 < data.len() {
        let len = ((usize::from(data[idx] & 0x7F)) << 8) | usize::from(data[idx + 1]);
        idx += 2;
        len
    } else {
        let len = usize::from(data[idx]);
        idx += 1;
        len
    };

    let end = idx.saturating_add(byte_len).min(data.len());
    String::from_utf8_lossy(&data[idx..end]).into_owned()
}

fn read_utf16_string(data: &[u8]) -> String {
    let mut c = Cursor::new(data);
    let Ok(first) = c.read_u16::<LittleEndian>() else {
        return String::new();
    };
    let char_len = if (first & 0x8000) != 0 {
        let Ok(second) = c.read_u16::<LittleEndian>() else {
            return String::new();
        };
        ((usize::from(first & 0x7FFF)) << 16) | usize::from(second)
    } else {
        usize::from(first)
    };

    let mut units = Vec::with_capacity(char_len.min(4096));
    for _ in 0..char_len {
        let Ok(u) = c.read_u16::<LittleEndian>() else {
            break;
        };
        units.push(u);
    }
    String::from_utf16_lossy(&units)
}

fn parse_start_element(
    cursor: &mut Cursor<&[u8]>,
    body_start: u64,
    strings: &[String],
    info: &mut ManifestInfo,
) -> Result<(), ApkParseError> {
    cursor.set_position(body_start);

    let _ns = cursor.read_i32::<LittleEndian>()?;
    let name_idx = cursor.read_i32::<LittleEndian>()?;
    let _attr_start = cursor.read_u16::<LittleEndian>()?;
    let attr_size = cursor.read_u16::<LittleEndian>()?;
    let attr_count = cursor.read_u16::<LittleEndian>()?;
    let _id_index = cursor.read_u16::<LittleEndian>()?;
    let _class_index = cursor.read_u16::<LittleEndian>()?;
    let _style_index = cursor.read_u16::<LittleEndian>()?;

    let tag_name = get_string(strings, name_idx).unwrap_or("");

    for _ in 0..attr_count {
        let attr_pos = cursor.position();
        let _attr_ns = cursor.read_i32::<LittleEndian>()?;
        let attr_name_idx = cursor.read_i32::<LittleEndian>()?;
        let attr_raw_val_idx = cursor.read_i32::<LittleEndian>()?;
        let _val_size = cursor.read_u16::<LittleEndian>()?;
        let _val_res0 = cursor.read_u8()?;
        let val_type = cursor.read_u8()?;
        let val_data = cursor.read_u32::<LittleEndian>()?;

        let attr_name = get_string(strings, attr_name_idx).unwrap_or("");
        let str_val = || {
            if val_type == TYPE_STRING {
                get_string(strings, val_data as i32)
            } else {
                get_string(strings, attr_raw_val_idx)
            }
        };

        match tag_name {
            "manifest" => match attr_name {
                "package" => {
                    if let Some(pkg) = str_val() {
                        info.package_name = pkg.to_string();
                    }
                }
                "versionName" => {
                    if let Some(v) = str_val() {
                        info.version_name = Some(v.to_string());
                    }
                }
                "versionCode" => {
                    if val_type == TYPE_INT_DEC || val_type == TYPE_INT_HEX {
                        info.version_code = Some(val_data);
                    }
                }
                _ => {}
            },
            "uses-sdk" => match attr_name {
                "minSdkVersion" if val_type == TYPE_INT_DEC || val_type == TYPE_INT_HEX => {
                    info.min_sdk = Some(val_data);
                }
                "targetSdkVersion" if val_type == TYPE_INT_DEC || val_type == TYPE_INT_HEX => {
                    info.target_sdk = Some(val_data);
                }
                _ => {}
            },
            "uses-permission" | "uses-permission-sdk-23" => {
                if attr_name == "name" {
                    if let Some(perm) = str_val() {
                        if !info.permissions.iter().any(|p| p == perm) {
                            info.permissions.push(perm.to_string());
                        }
                    }
                }
            }
            "application" => match attr_name {
                "label" => {
                    if let Some(lbl) = str_val() {
                        if !lbl.is_empty() {
                            info.app_label = Some(lbl.to_string());
                        }
                    }
                }
                "debuggable" if val_type == TYPE_INT_BOOLEAN => {
                    info.debuggable = val_data != 0;
                }
                "allowBackup" if val_type == TYPE_INT_BOOLEAN => {
                    info.allow_backup = val_data != 0;
                }
                _ => {}
            },
            "activity" | "activity-alias" => {
                if attr_name == "name" && info.launcher_activity.is_none() {
                    if let Some(act) = str_val() {
                        info.launcher_activity = Some(act.to_string());
                    }
                }
            }
            _ => {}
        }

        if attr_size > 20 {
            let mut skip = vec![0u8; usize::from(attr_size - 20)];
            let _ = cursor.read_exact(&mut skip);
        } else {
            cursor.set_position(attr_pos + u64::from(attr_size));
        }
    }

    Ok(())
}

fn get_string(pool: &[String], idx: i32) -> Option<&str> {
    usize::try_from(idx)
        .ok()
        .and_then(|i| pool.get(i))
        .map(String::as_str)
}
