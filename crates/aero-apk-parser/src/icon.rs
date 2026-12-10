use base64::Engine;
use image::GenericImageView;

/// Extracted app icon encoded for instant UI rendering alongside an adaptive accent color.
#[derive(Debug, Clone)]
pub struct ExtractedIcon {
    pub data_uri: String,
    pub accent_hex: String,
}

/// Scores candidate raster icon paths inside an APK, favoring higher-density `ic_launcher` assets.
pub fn score_icon_candidate(path: &str) -> Option<u32> {
    let lower = path.to_ascii_lowercase();
    if !(lower.ends_with(".png") || lower.ends_with(".webp")) {
        return None;
    }
    if !(lower.starts_with("res/mipmap") || lower.starts_with("res/drawable")) {
        return None;
    }
    if !(lower.contains("ic_launcher") || lower.contains("app_icon") || lower.contains("icon")) {
        return None;
    }
    // Avoid foreground/background masks when a composite icon exists
    if lower.contains("background") || lower.contains("monochrome") {
        return None;
    }

    let mut score = 10_u32;
    if lower.contains("ic_launcher_round") {
        score += 35;
    } else if lower.contains("ic_launcher") {
        score += 30;
    }

    if lower.contains("xxxhdpi") {
        score += 60;
    } else if lower.contains("xxhdpi") {
        score += 50;
    } else if lower.contains("xhdpi") {
        score += 40;
    } else if lower.contains("hdpi") {
        score += 30;
    } else if lower.contains("mdpi") {
        score += 20;
    }

    if lower.ends_with(".png") {
        score += 5;
    }

    Some(score)
}

/// Decodes an icon image, encodes a data URI, and computes an adaptive accent color (`#RRGGBB`).
pub fn extract_icon_and_accent(raw_bytes: &[u8], is_webp: bool) -> Option<ExtractedIcon> {
    let img = image::load_from_memory(raw_bytes).ok()?;
    let accent_hex = compute_vibrant_accent(&img);

    let mime = if is_webp { "image/webp" } else { "image/png" };
    let b64 = base64::engine::general_purpose::STANDARD.encode(raw_bytes);
    let data_uri = format!("data:{mime};base64,{b64}");

    Some(ExtractedIcon {
        data_uri,
        accent_hex,
    })
}

fn compute_vibrant_accent(img: &image::DynamicImage) -> String {
    let thumb = img.thumbnail(32, 32);
    let mut best_rgb = (99_u8, 102_u8, 241_u8); // Fallback sleek indigo (#6366F1)
    let mut best_score = 0.0_f32;

    for (_, _, px) in thumb.pixels() {
        let [r, g, b, a] = px.0;
        if a < 180 {
            continue;
        }
        let rf = f32::from(r) / 255.0;
        let gf = f32::from(g) / 255.0;
        let bf = f32::from(b) / 255.0;

        let max = rf.max(gf).max(bf);
        let min = rf.min(gf).min(bf);
        let chroma = max - min;
        let lightness = f32::midpoint(max, min);

        // Prefer saturated, mid-lightness pixels that pop nicely on dark glassmorphism UI
        if !(0.22..=0.82).contains(&lightness) {
            continue;
        }
        let saturation = if max > 0.0 { chroma / max } else { 0.0 };
        let vibrancy = saturation * (1.0 - (lightness - 0.55).abs());
        if vibrancy > best_score {
            best_score = vibrancy;
            best_rgb = (r, g, b);
        }
    }

    format!("#{:02X}{:02X}{:02X}", best_rgb.0, best_rgb.1, best_rgb.2)
}
