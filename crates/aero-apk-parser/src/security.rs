use serde::{Deserialize, Serialize};

/// Severity level for a detected permission or tracker finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RiskLevel {
    Critical,
    High,
    Medium,
    Low,
}

/// An individual permission flagged by the Security Quick-Peek engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionFinding {
    pub permission: String,
    pub short_name: String,
    pub risk: RiskLevel,
    pub reason: String,
}

/// A known analytics, ad, or attribution tracker SDK detected inside the APK.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackerFinding {
    pub name: String,
    pub category: String,
    pub signature: String,
}

/// Complete Security "Quick Peek" report produced before launching an APK.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityReport {
    /// 0 (high risk) to 100 (clean).
    pub safety_score: u8,
    pub overall_risk: RiskLevel,
    pub flagged_permissions: Vec<PermissionFinding>,
    pub detected_trackers: Vec<TrackerFinding>,
    pub warnings: Vec<String>,
}

const SENSITIVE_PERMISSIONS: &[(&str, RiskLevel, &str)] = &[
    (
        "android.permission.SYSTEM_ALERT_WINDOW",
        RiskLevel::Critical,
        "Can draw overlays on top of other apps (tapjacking risk)",
    ),
    (
        "android.permission.BIND_ACCESSIBILITY_SERVICE",
        RiskLevel::Critical,
        "Can read screen contents and simulate user input",
    ),
    (
        "android.permission.REQUEST_INSTALL_PACKAGES",
        RiskLevel::High,
        "Can prompt to silently sideload additional APKs",
    ),
    (
        "android.permission.READ_SMS",
        RiskLevel::High,
        "Can read incoming SMS messages and OTP codes",
    ),
    (
        "android.permission.RECEIVE_SMS",
        RiskLevel::High,
        "Can intercept incoming SMS messages",
    ),
    (
        "android.permission.READ_CONTACTS",
        RiskLevel::High,
        "Can access your address book and contact details",
    ),
    (
        "android.permission.RECORD_AUDIO",
        RiskLevel::High,
        "Can record microphone audio",
    ),
    (
        "android.permission.CAMERA",
        RiskLevel::Medium,
        "Can access camera hardware",
    ),
    (
        "android.permission.ACCESS_FINE_LOCATION",
        RiskLevel::High,
        "Can track precise GPS location",
    ),
    (
        "android.permission.ACCESS_BACKGROUND_LOCATION",
        RiskLevel::Critical,
        "Can track GPS location continuously in the background",
    ),
    (
        "android.permission.MANAGE_EXTERNAL_STORAGE",
        RiskLevel::High,
        "Broad read/write access across shared storage",
    ),
    (
        "android.permission.READ_PHONE_STATE",
        RiskLevel::Medium,
        "Can read device identifiers and call state",
    ),
    (
        "android.permission.QUERY_ALL_PACKAGES",
        RiskLevel::Medium,
        "Can enumerate every installed application on the device",
    ),
];

const KNOWN_TRACKERS: &[(&str, &str, &str)] = &[
    ("AppsFlyer", "Attribution & Analytics", "appsflyer"),
    ("Adjust", "Attribution & Analytics", "adjust"),
    ("Meta / Facebook SDK", "Social & Ad Tracking", "facebook"),
    ("Google Firebase Analytics", "Telemetry & Analytics", "firebase"),
    ("Branch.io", "Deep-Link Attribution", "branch"),
    ("AppLovin", "Ad Network", "applovin"),
    ("Unity Ads", "Ad Network", "unityads"),
    ("IronSource", "Ad Mediation", "ironsource"),
    ("Mixpanel", "Behavioral Analytics", "mixpanel"),
    ("Amplitude", "Behavioral Analytics", "amplitude"),
    ("ByteDance Pangle", "Ad Network", "pangle"),
];

/// Runs a fast static security and privacy analysis over manifest permissions and archive paths.
pub fn analyze_security(
    permissions: &[String],
    archive_entries: &[String],
    debuggable: bool,
) -> SecurityReport {
    let mut flagged_permissions = Vec::new();
    let mut deduction: i32 = 0;

    for perm in permissions {
        if let Some((_, risk, reason)) = SENSITIVE_PERMISSIONS.iter().find(|(p, _, _)| p == perm) {
            let short_name = perm.rsplit('.').next().unwrap_or(perm).to_string();
            deduction += match risk {
                RiskLevel::Critical => 20,
                RiskLevel::High => 12,
                RiskLevel::Medium => 6,
                RiskLevel::Low => 2,
            };
            flagged_permissions.push(PermissionFinding {
                permission: perm.clone(),
                short_name,
                risk: *risk,
                reason: (*reason).to_string(),
            });
        }
    }

    let mut detected_trackers = Vec::new();
    for (name, category, sig) in KNOWN_TRACKERS {
        let matched = archive_entries
            .iter()
            .any(|entry| entry.to_ascii_lowercase().contains(sig));
        if matched {
            deduction += 5;
            detected_trackers.push(TrackerFinding {
                name: (*name).to_string(),
                category: (*category).to_string(),
                signature: (*sig).to_string(),
            });
        }
    }

    let mut warnings = Vec::new();
    if debuggable {
        deduction += 15;
        warnings.push("APK is built with android:debuggable=\"true\" (non-production build)".into());
    }

    let safety_score = (100 - deduction).clamp(0, 100) as u8;
    let overall_risk = match safety_score {
        80..=100 => RiskLevel::Low,
        55..=79 => RiskLevel::Medium,
        30..=54 => RiskLevel::High,
        _ => RiskLevel::Critical,
    };

    SecurityReport {
        safety_score,
        overall_risk,
        flagged_permissions,
        detected_trackers,
        warnings,
    }
}
