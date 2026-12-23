//! نظام التحديث التلقائي عبر GitHub Releases.
//!
//! يشيك آخر إصدار منشور في `https://api.github.com/repos/<owner>/<repo>/releases/latest` (مجاني بدون مفتاح)،
//! يقارن الرقم مع إصدار البرنامج الحالي، ولو فيه نسخة أحدث يعطيك رابط تحميل `M-Launcher-Setup.exe`
//! ويحمّله في `%TEMP%` ويشغّله تلقائياً (ويتحقق إن رابط التحميل من GitHub الرسمي فقط).

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const CONFIG_FILE: &str = "updater.json";
pub const DEFAULT_REPO: &str = "IYY1/M-Launcher";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct Config {
    pub repo: String,
}

impl Default for Config {
    fn default() -> Self {
        Self { repo: DEFAULT_REPO.to_string() }
    }
}

/// يقرأ اسم مستودع GitHub (`owner/repo`).
pub fn repo() -> String {
    let cfg: Config = util::read_json(CONFIG_FILE).unwrap_or_default();
    let trimmed = cfg.repo.trim();
    if is_valid_repo(trimmed) {
        trimmed.to_string()
    } else {
        DEFAULT_REPO.to_string()
    }
}

/// يحفظ مستودع GitHub بعد التحقق من صيغته (`owner/repo`).
pub fn set_repo(next: &str) -> Result<String, String> {
    let clean = next
        .trim()
        .trim_start_matches("https://github.com/")
        .trim_start_matches("http://github.com/")
        .trim_end_matches('/')
        .trim_end_matches(".git");
    if !is_valid_repo(clean) {
        return Err(util::tr(
            "صيغة المستودع لازم تكون owner/repo (مثل IYY1/M-Launcher)",
            "Repository must be in owner/repo format (e.g. IYY1/M-Launcher)",
        )
        .into());
    }
    util::write_json(CONFIG_FILE, &Config { repo: clean.to_string() })?;
    Ok(clean.to_string())
}

pub fn is_valid_repo(s: &str) -> bool {
    let mut parts = s.split('/');
    let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let ok = |p: &str| !p.is_empty() && p.len() <= 80 && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    ok(a) && ok(b)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub available: bool,
    pub release_name: String,
    pub notes: String,
    pub download_url: Option<String>,
    pub html_url: String,
    pub size_bytes: Option<u64>,
    /// بصمة SHA-256 اللي يعطيها GitHub للملف. بدونها ما نشغّل المثبّت.
    pub sha256: Option<String>,
    pub repo: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: Option<String>,
    name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: Option<u64>,
    /// `sha256:<64 حرف>`
    digest: Option<String>,
}

/// يحوّل نص إصدار (مثل `v0.2.1` أو `0.2.1-beta`) لأرقام للمقارنة. دالة صافية.
fn parse_ver(s: &str) -> Vec<u32> {
    let trimmed = s.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    core.split('.')
        .filter_map(|p| p.parse::<u32>().ok())
        .collect()
}

/// هل `latest` أحدث من `current`؟ دالة صافية.
pub fn is_newer(latest: &str, current: &str) -> bool {
    let a = parse_ver(latest);
    let b = parse_ver(current);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let len = a.len().max(b.len());
    for i in 0..len {
        let va = a.get(i).copied().unwrap_or(0);
        let vb = b.get(i).copied().unwrap_or(0);
        if va != vb {
            return va > vb;
        }
    }
    false
}

/// يتحقق إن رابط التحميل تابع لـ GitHub الرسمي فقط (أمان).
pub fn is_trusted_download_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://github.com/")
        || lower.starts_with("https://objects.githubusercontent.com/")
        || lower.starts_with("https://release-assets.githubusercontent.com/")
}

/// ملف من إصدارات هالمستودع بالذات (مو أي مستودع ثاني على GitHub). دالة صافية.
fn is_release_asset_of(url: &str, repo_slug: &str) -> bool {
    let prefix = format!("https://github.com/{repo_slug}/releases/download/").to_ascii_lowercase();
    url.to_ascii_lowercase().starts_with(&prefix) && !url.contains("..")
}

/// `sha256:<64 حرف>` -> البصمة بأحرف صغيرة. دالة صافية.
fn parse_digest(s: &str) -> Option<String> {
    let hex = s.trim().strip_prefix("sha256:")?.to_ascii_lowercase();
    (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some(hex)
}

/// يقرأ رد GitHub Releases JSON ويبني `UpdateInfo`. دالة صافية.
pub fn parse_release(body: &str, current_version: &str, repo_slug: &str) -> Option<UpdateInfo> {
    let rel: GhRelease = serde_json::from_str(body).ok()?;
    if rel.draft || rel.prerelease {
        return None;
    }
    let raw_tag = rel.tag_name.unwrap_or_default();
    let latest_version = raw_tag.trim().trim_start_matches(['v', 'V']).to_string();
    if latest_version.is_empty() {
        return None;
    }
    // نفضّل ملف `M-Launcher-Setup.exe`، وإلا أول ملف `.exe` في الإصدار.
    let asset = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("M-Launcher-Setup.exe"))
        .or_else(|| rel.assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".exe")));
    let download_url = asset
        .map(|a| a.browser_download_url.clone())
        .filter(|u| is_release_asset_of(u, repo_slug));
    let size_bytes = asset.and_then(|a| a.size);
    let sha256 = asset.and_then(|a| a.digest.as_deref()).and_then(parse_digest);
    let notes = rel
        .body
        .unwrap_or_default()
        .trim()
        .chars()
        .take(1200)
        .collect::<String>();
    let release_name = rel
        .name
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| format!("v{latest_version}"));
    let html_url = rel
        .html_url
        .unwrap_or_else(|| format!("https://github.com/{repo_slug}/releases"));
    Some(UpdateInfo {
        current_version: current_version.to_string(),
        available: is_newer(&latest_version, current_version),
        latest_version,
        release_name,
        notes,
        download_url,
        html_url,
        size_bytes,
        sha256,
        repo: repo_slug.to_string(),
    })
}

/// يفحص آخر إصدار على GitHub Releases.
pub fn check(http: &dyn Http, current_version: &str) -> Result<UpdateInfo, String> {
    let r = repo();
    let url = format!("https://api.github.com/repos/{r}/releases/latest");
    let ua = format!("M-Launcher/{current_version}");
    let body = match http.get(
        &url,
        &[
            ("User-Agent", ua.as_str()),
            ("Accept", "application/vnd.github+json"),
        ],
    ) {
        Ok(b) => b,
        // GitHub يرجع 404 لما ما يكون فيه أي Release منشور بعد — مو خطأ فعلي.
        Err(e) if e.contains("HTTP 404") => {
            return Ok(UpdateInfo {
                current_version: current_version.to_string(),
                latest_version: current_version.to_string(),
                available: false,
                release_name: String::new(),
                notes: String::new(),
                download_url: None,
                html_url: format!("https://github.com/{r}/releases"),
                size_bytes: None,
                sha256: None,
                repo: r,
            });
        }
        Err(e) => return Err(e),
    };
    parse_release(&body, current_version, &r).ok_or_else(|| {
        util::tr(
            "ما لقيت إصدار منشور في GitHub Releases بعد.",
            "No published release found on GitHub Releases yet.",
        )
        .into()
    })
}

/// يسأل GitHub من جديد عن آخر إصدار، ويحمّل مثبّته ويتأكد من بصمته، ويرجع مساره.
/// ما ناخذ الرابط من الواجهة، عشان ما ينشغل إلا ملف من إصدارات المستودع نفسه.
pub fn download_latest(http: &dyn Http, current_version: &str) -> Result<PathBuf, String> {
    let info = check(http, current_version)?;
    if !info.available {
        return Err(util::tr("عندك آخر نسخة.", "You already have the latest version.").into());
    }
    let (Some(url), Some(sha256)) = (info.download_url, info.sha256) else {
        return Err(util::tr(
            "الإصدار ما معه بصمة نتأكد فيها من الملف. حمّله من صفحة GitHub.",
            "This release has no checksum to verify. Download it from the GitHub page.",
        )
        .into());
    };
    download_installer(&url, &sha256)
}

fn download_installer(url: &str, sha256: &str) -> Result<PathBuf, String> {
    if !is_trusted_download_url(url) {
        return Err(util::tr("رابط التحميل غير موثوق (لازم يكون من GitHub).", "Untrusted download URL (must be GitHub).").into());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(120))
        .build();
    let resp = agent
        .get(url)
        .set("User-Agent", "M-Launcher-Updater/1.0")
        .call()
        .map_err(|e| format!("download failed: {e}"))?;
    let mut reader = resp.into_reader();
    let dest = std::env::temp_dir().join("M-Launcher-Update.exe");
    let mut file = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
    let bytes = std::io::copy(&mut reader, &mut file).map_err(|e| e.to_string())?;
    drop(file);
    if bytes < 100_000 || util::sha256_of(&dest).as_deref() != Some(sha256) {
        let _ = std::fs::remove_file(&dest);
        return Err(util::tr("الملف المحمّل ناقص أو تالف.", "Downloaded installer appears incomplete.").into());
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semantic_versions() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.1.1", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
    }

    #[test]
    fn parses_github_release_and_picks_setup_exe() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "name": "M Launcher 0.2.0",
            "body": "- Platinum Cabinet\n- Right-click menu",
            "html_url": "https://github.com/IYY1/M-Launcher/releases/tag/v0.2.0",
            "assets": [
                {"name": "checksums.txt", "browser_download_url": "https://github.com/IYY1/M-Launcher/releases/download/v0.2.0/checksums.txt", "size": 120},
                {"name": "M-Launcher-Setup.exe", "browser_download_url": "https://github.com/IYY1/M-Launcher/releases/download/v0.2.0/M-Launcher-Setup.exe", "size": 5950000, "digest": "sha256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"}
            ]
        }"#;
        let info = parse_release(json, "0.1.0", "IYY1/M-Launcher").expect("valid release");
        assert!(info.available);
        assert_eq!(info.latest_version, "0.2.0");
        assert_eq!(
            info.download_url.as_deref(),
            Some("https://github.com/IYY1/M-Launcher/releases/download/v0.2.0/M-Launcher-Setup.exe")
        );
        assert_eq!(info.size_bytes, Some(5_950_000));
        assert_eq!(info.sha256, Some("a".repeat(64)));
        // نفس الملف بس المستودع غير: ما ناخذ الرابط
        assert_eq!(parse_release(json, "0.1.0", "someone/else").unwrap().download_url, None);
    }

    #[test]
    fn only_own_release_files_and_real_digests() {
        assert!(is_release_asset_of("https://github.com/IYY1/M-Launcher/releases/download/v1/a.exe", "IYY1/M-Launcher"));
        assert!(!is_release_asset_of("https://github.com/evil/M-Launcher/releases/download/v1/a.exe", "IYY1/M-Launcher"));
        assert!(!is_release_asset_of("https://github.com/IYY1/M-Launcher/releases/download/../../../../evil/x/a.exe", "IYY1/M-Launcher"));
        assert_eq!(parse_digest("sha256:abc"), None);
        assert_eq!(parse_digest(&format!("md5:{}", "a".repeat(64))), None);
    }

    #[test]
    fn validates_repo_and_trusted_urls() {
        assert!(is_valid_repo("IYY1/M-Launcher"));
        assert!(!is_valid_repo("invalid"));
        assert!(!is_valid_repo("a/b/c"));
        assert!(is_trusted_download_url("https://github.com/IYY1/M-Launcher/releases/download/v0.2.0/M-Launcher-Setup.exe"));
        assert!(!is_trusted_download_url("https://evil.example.com/M-Launcher-Setup.exe"));
    }

    #[test]
    fn treats_missing_github_release_404_as_up_to_date() {
        struct NotFound;
        impl Http for NotFound {
            fn get(&self, _: &str, _: &[(&str, &str)]) -> Result<String, String> {
                Err("HTTP 404".into())
            }
            fn post(&self, _: &str, _: &[(&str, &str)], _: &str) -> Result<String, String> {
                Err("unused".into())
            }
            fn final_url(&self, _: &str, _: &[(&str, &str)]) -> Result<String, String> {
                Err("unused".into())
            }
        }
        let info = check(&NotFound, "0.1.0").expect("404 should not fail");
        assert!(!info.available);
        assert_eq!(info.latest_version, "0.1.0");
    }
}
