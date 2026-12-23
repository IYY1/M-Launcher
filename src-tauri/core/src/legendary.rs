//! التحميل السريع لألعاب Epic داخل M Launcher عبر Legendary (للتحميل فقط؛ التشغيل يظل عبر لانشر Epic الرسمي).
//!
//! - `legendary.exe` يُحمّل عند أول استخدام من إصدارات GitHub الرسمية (`legendary-gl/legendary`) إلى
//!   `%APPDATA%\M-Launcher\tools\legendary.exe` حتى لا يزيد حجم مثبّت M Launcher.
//! - إعدادات وحساب Legendary معزولة في `%APPDATA%\M-Launcher\legendary` (`LEGENDARY_CONFIG_PATH`).
//! - بعد اكتمال التحميل، نسجّل اللعبة تلقائياً في لانشر Epic الرسمي (الإصدار الجديد `eglv2\installations.jsonl`
//!   وكذلك القديم `Manifests\*.item` لو موجود) بحيث يتعرف عليها Epic و M Launcher فوراً.

use crate::epic;
use crate::game::Download;
use crate::hardware::{self, DiskSpace};
use crate::updater;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FALLBACK_URL: &str =
    "https://github.com/legendary-gl/legendary/releases/download/0.21.1/legendary_windows_x64.exe";
const SETTINGS_FILE: &str = "legendary-settings.json";
const MIN_BINARY_BYTES: u64 = 1_000_000;
/// بصمة `legendary_windows_x64.exe` نسخة 0.21.1 (من صفحة الإصدار في GitHub). أي ملف ما يطابقها ما يشتغل.
const FALLBACK_SHA256: &str = "6be77857dc0a6dd33ea7442ce8b5291944ec6da53757f81ca95b57ce794baf5b";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    base_dir: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LegendaryStatus {
    pub binary_installed: bool,
    pub logged_in: bool,
    pub account: Option<String>,
    pub base_dir: String,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub game_id: String,
    pub app_name: String,
    pub game_name: String,
    pub base_dir: String,
    /// "tool" | "preparing" | "downloading" | "verifying" | "registering" | "done" | "cancelled" | "error"
    pub phase: String,
    pub percent: f64,
    pub downloaded_mib: f64,
    pub total_mib: f64,
    pub speed_mib_s: f64,
    pub eta: Option<String>,
    pub message: Option<String>,
}

struct ActiveDownload {
    progress: DownloadProgress,
    pid: Option<u32>,
    cancelled: Arc<AtomicBool>,
}

static ACTIVE: Mutex<Option<ActiveDownload>> = Mutex::new(None);

fn is_active_phase(phase: &str) -> bool {
    matches!(phase, "tool" | "preparing" | "downloading" | "verifying" | "registering")
}

/// مسار `legendary.exe` المحلي داخل بيانات M Launcher.
pub fn binary_path() -> Result<PathBuf, String> {
    Ok(util::data_dir()?.join("tools").join("legendary.exe"))
}

/// مجلد إعدادات وحساب Legendary المعزول داخل M Launcher.
pub fn config_dir() -> Result<PathBuf, String> {
    let dir = util::data_dir()?.join("legendary");
    let _ = fs::create_dir_all(&dir);
    Ok(dir)
}

pub fn binary_installed() -> bool {
    binary_path()
        .ok()
        .and_then(|p| fs::metadata(p).ok())
        .is_some_and(|m| m.is_file() && m.len() >= MIN_BINARY_BYTES)
}

/// اسم حساب Epic الداخل في Legendary (يقرأ `user.json` مباشرة بدون تشغيل subprocess).
pub fn auth_user() -> Option<String> {
    let path = config_dir().ok()?.join("user.json");
    let text = fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let refresh = v.get("refresh_token").and_then(|x| x.as_str()).unwrap_or("");
    if refresh.is_empty() {
        return None;
    }
    let name = v
        .get("displayName")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Epic");
    Some(name.to_string())
}

/// يختار المجلد الافتراضي للتحميل من قائمة الأقراص (يفضّل أكبر قرص غير C: مثل D:\Epic Games). دالة صافية.
pub fn default_base_dir_from_disks(disks: &[DiskSpace]) -> String {
    let non_c = disks
        .iter()
        .filter(|d| !d.mount.to_ascii_uppercase().starts_with("C:"))
        .max_by(|a, b| a.free_gb.total_cmp(&b.free_gb));
    if let Some(d) = non_c {
        let mount = d.mount.trim_end_matches(['\\', '/']);
        return format!(r"{mount}\Epic Games");
    }
    if let Some(c) = disks.first() {
        let mount = c.mount.trim_end_matches(['\\', '/']);
        return format!(r"{mount}\Epic Games");
    }
    r"C:\Epic Games".to_string()
}

/// مجلد التثبيت المفضّل لألعاب Epic (المحفوظ، أو أكبر قرص فاضي).
pub fn preferred_base_dir() -> String {
    let saved: Settings = util::read_json(SETTINGS_FILE).unwrap_or_default();
    let trimmed = saved.base_dir.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    default_base_dir_from_disks(&hardware::disks())
}

pub fn set_preferred_base_dir(dir: &str) -> Result<String, String> {
    let clean = dir.trim().trim_end_matches(['\\', '/']).to_string();
    if clean.is_empty() {
        return Err(util::tr("مسار التثبيت غير صالح.", "Invalid install folder.").into());
    }
    util::write_json(SETTINGS_FILE, &Settings { base_dir: clean.clone() })?;
    Ok(clean)
}

/// الحالة الحالية لـ Legendary (هل الأداة محمّلة؟ هل داخل حساب Epic؟ وما المجلد الافتراضي؟).
pub fn status() -> LegendaryStatus {
    let account = auth_user();
    LegendaryStatus {
        binary_installed: binary_installed(),
        logged_in: account.is_some(),
        account,
        base_dir: preferred_base_dir(),
    }
}

/// حالة التحميل النشط حالياً إن وجد.
pub fn active_progress() -> Option<DownloadProgress> {
    ACTIVE.lock().ok().and_then(|g| g.as_ref().map(|a| a.progress.clone()))
}

/// يحوّل التحميل النشط لصيغة `Download` لدمجه في `store_downloads`.
pub fn active_store_download() -> BTreeMap<String, Download> {
    let mut out = BTreeMap::new();
    if let Some(p) = active_progress()
        && is_active_phase(&p.phase) {
            out.insert(
                p.game_id,
                Download {
                    percent: Some(p.percent.round().clamp(0.0, 100.0) as u32),
                    running: true,
                    update: false,
                },
            );
        }
    out
}

fn update_active(progress: DownloadProgress) {
    if let Ok(mut guard) = ACTIVE.lock()
        && let Some(active) = guard.as_mut() {
            active.progress = progress;
        }
}

fn set_active_pid(pid: Option<u32>) {
    if let Ok(mut guard) = ACTIVE.lock()
        && let Some(active) = guard.as_mut() {
            active.pid = pid;
        }
}

/// يوقف التحميل النشط فوراً (وينهي شجرة العمليات بالكامل؛ Legendary يستأنف من آخر نقطة بالمرة الجاية).
pub fn cancel_active() -> Result<bool, String> {
    let (pid, cancelled) = {
        let guard = ACTIVE.lock().map_err(|_| "lock poisoned".to_string())?;
        let Some(active) = guard.as_ref() else {
            return Ok(false);
        };
        if !is_active_phase(&active.progress.phase) {
            return Ok(false);
        }
        (active.pid, Arc::clone(&active.cancelled))
    };
    cancelled.store(true, Ordering::SeqCst);
    if let Some(pid) = pid {
        kill_process_tree(pid);
    }
    Ok(true)
}

fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
    }
}

fn legendary_cmd(bin: &Path, cfg: &Path) -> Command {
    let mut cmd = Command::new(bin);
    cmd.env("LEGENDARY_CONFIG_PATH", cfg)
        .env("PYTHONUNBUFFERED", "1")
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// يقرأ رابط `legendary_windows_x64.exe` من رد GitHub Releases JSON. دالة صافية.
pub fn parse_release_download_url(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let assets = v.get("assets")?.as_array()?;
    let pick = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|n| n.as_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("legendary_windows_x64.exe"))
        })
        .or_else(|| {
            assets.iter().find(|a| {
                a.get("name")
                    .and_then(|n| n.as_str())
                    .is_some_and(|n| n.to_ascii_lowercase().ends_with(".exe"))
            })
        })?;
    let url = pick.get("browser_download_url")?.as_str()?.to_string();
    updater::is_trusted_download_url(&url).then_some(url)
}

/// يتأكد من وجود `legendary.exe` ويحمّله من GitHub الرسمي عند أول استخدام فقط.
pub fn ensure_binary<F>(mut on_progress: F) -> Result<PathBuf, String>
where
    F: FnMut(u64, Option<u64>),
{
    let dest = binary_path()?;
    if dest.is_file()
        && fs::metadata(&dest).map(|m| m.len() >= MIN_BINARY_BYTES).unwrap_or(false)
        && util::sha256_of(&dest).as_deref() == Some(FALLBACK_SHA256)
    {
        return Ok(dest);
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    // نسخة ثابتة ببصمة معروفة: ما ننزّل «آخر إصدار» بدون ما نعرف وش فيه.
    let url = FALLBACK_URL.to_string();
    if !updater::is_trusted_download_url(&url) {
        return Err(util::tr("رابط تحميل Legendary غير موثوق.", "Untrusted Legendary download URL.").into());
    }
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(180)).build();
    let resp = agent
        .get(&url)
        .set("User-Agent", "M-Launcher/0.1")
        .call()
        .map_err(|e| {
            format!(
                "{} ({e})",
                util::tr("تعذّر تحميل أداة Legendary من GitHub.", "Failed to download Legendary from GitHub.")
            )
        })?;
    let total = resp
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&n| n > 0);
    let part = dest.with_extension("exe.part");
    let mut reader = resp.into_reader();
    let mut file = fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_emit = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        downloaded += n as u64;
        if downloaded.saturating_sub(last_emit) >= 256 * 1024 || total.is_some_and(|t| downloaded >= t) {
            last_emit = downloaded;
            on_progress(downloaded, total);
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    if downloaded < MIN_BINARY_BYTES {
        let _ = fs::remove_file(&part);
        return Err(util::tr("ملف Legendary المحمّل ناقص أو تالف.", "Downloaded Legendary binary is incomplete.").into());
    }
    if util::sha256_of(&part).as_deref() != Some(FALLBACK_SHA256) {
        let _ = fs::remove_file(&part);
        return Err(util::tr("ملف Legendary المحمّل ما يطابق النسخة الأصلية، ما شغّلته.", "Downloaded Legendary doesn't match the official build; not used.").into());
    }
    let _ = fs::remove_file(&dest);
    fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// يوثّق حساب Epic في Legendary عبر رمز التفويض (من نافذة دخول Epic داخل البرنامج).
pub fn auth_with_code(code: &str) -> Result<String, String> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return Err(util::tr("رمز الدخول فاضي.", "Authorization code is empty.").into());
    }
    let bin = ensure_binary(|_, _| {})?;
    let cfg = config_dir()?;
    let out = legendary_cmd(&bin, &cfg)
        .args(["auth", "--code", trimmed])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let msg = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Epic auth failed").trim();
        return Err(format!("{}: {msg}", util::tr("فشل ربط حساب Epic بـ Legendary", "Legendary Epic auth failed")));
    }
    Ok(auth_user().unwrap_or_else(|| "Epic".into()))
}

/// يسجّل خروج Legendary من حساب Epic (يمسح `user.json` في مجلد M Launcher المعزول فقط).
pub fn logout() -> Result<(), String> {
    let cfg = config_dir()?;
    let user_json = cfg.join("user.json");
    if user_json.is_file() {
        fs::remove_file(&user_json).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ---------- تحليل سطور التقدّم من Legendary (دالة صافية) ----------

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for nc in chars.by_ref() {
                if nc.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_first_f64(s: &str) -> Option<f64> {
    let token = s
        .trim_start()
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find(|t| !t.is_empty())?;
    token.parse::<f64>().ok()
}

/// يحدّث `DownloadProgress` من سطر مخرجات Legendary. يرجع `true` لو تغيّرت بيانات التقدّم. دالة صافية.
pub fn apply_output_line(p: &mut DownloadProgress, raw_line: &str) -> bool {
    let line = strip_ansi(raw_line);
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }

    // "[cli] INFO: Download size: 42310.12 MiB"
    if let Some(rest) = trimmed.split("Download size:").nth(1)
        && let Some(mib) = parse_first_f64(rest)
            && mib > 0.0 {
                p.total_mib = mib;
                return true;
            }

    // "[DLManager] INFO: = Progress: 4.14% (3936/95027), Running for 00:02:08, ETA: 00:49:28"
    if let Some(rest) = trimmed.split("Progress:").nth(1) {
        let mut changed = false;
        if let Some(pct) = parse_first_f64(rest) {
            p.phase = "downloading".into();
            p.percent = pct.clamp(0.0, 100.0);
            changed = true;
        }
        if let Some(eta_part) = rest.split("ETA:").nth(1) {
            let eta = eta_part.split_whitespace().next().unwrap_or("").trim();
            if !eta.is_empty() {
                p.eta = Some(eta.to_string());
                changed = true;
            }
        }
        return changed;
    }

    // "[DLManager] INFO: - Downloaded: 1245.50 MiB, Written: 1100.20 MiB"
    if let Some(rest) = trimmed.split("Downloaded:").nth(1)
        && let Some(mib) = parse_first_f64(rest) {
            p.phase = "downloading".into();
            p.downloaded_mib = mib.max(0.0);
            return true;
        }

    // "[DLManager] INFO: + Download - 45.20 MiB/s (raw) / 42.10 MiB/s (decompressed)"
    if let Some(rest) = trimmed.split("+ Download -").nth(1)
        && let Some(speed) = parse_first_f64(rest) {
            p.phase = "downloading".into();
            p.speed_mib_s = speed.max(0.0);
            return true;
        }

    // Verification stage
    let lower = trimmed.to_ascii_lowercase();
    if (lower.contains("verifying") || lower.contains("verification"))
        && p.phase != "verifying" {
            p.phase = "verifying".into();
            return true;
        }

    false
}

// ---------- تسجيل اللعبة في لانشر Epic الرسمي (v2 + v1) ----------

#[derive(Clone, Debug)]
pub struct InstalledRecord {
    pub app_name: String,
    pub display_name: String,
    pub install_path: String,
    pub version: String,
    pub executable: String,
    pub launch_parameters: String,
    pub namespace: String,
    pub item_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct LegendaryInstalledEntry {
    app_name: String,
    title: String,
    install_path: String,
    version: String,
    executable: String,
    launch_parameters: String,
}

/// تنسيق الوقت الحالي UTC بصيغة ISO-8601 (`2026-12-17T05:30:00Z`) بدون مكتبات إضافية. دالة صافية.
pub fn format_utc_iso(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let h = rem / 3600;
    let m = (rem % 3600) / 60;
    let s = rem % 60;
    // خوارزمية Howard Hinnant (civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if mo <= 2 { y + 1 } else { y };
    format!("{yr:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

fn now_utc_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_utc_iso(secs)
}

/// معرّف تثبيت ثابت 32 حرف Hex (بنفس صيغة GUID بدون شرطات اللي يستخدمها `eglv2`). دالة صافية.
pub fn installation_guid(app_name: &str, install_path: &str) -> String {
    // FNV-1a 128-bit بسيط وثابت لكل (app_name, install_path)
    let mut hash: u128 = 0x6c62272e07bb0142_62b821756295c58d;
    for b in app_name.bytes().chain(std::iter::once(b':')).chain(install_path.bytes()) {
        hash ^= b as u128;
        hash = hash.wrapping_mul(0x0000000001000000_000000000000013b);
    }
    format!("{hash:032X}")
}

/// يضيف أو يحدّث سطر اللعبة في `installations.jsonl` للانشر Epic الجديد (`eglv2`) مع تحديث العداد `entries`. دالة صافية.
pub fn upsert_eglv2_installation(existing_jsonl: &str, rec: &InstalledRecord, now_iso: &str) -> String {
    let mut existing_id: Option<String> = None;
    let mut kept_lines: Vec<String> = Vec::new();
    let mut version: u64 = 1;

    for (idx, raw) in existing_jsonl.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        if idx == 0 && v.get("entries").is_some() && v.get("artifactId").is_none() {
            if let Some(ver) = v.get("version").and_then(|x| x.as_u64()) {
                version = ver;
            }
            continue;
        }
        if let Some(aid) = v.get("artifactId").and_then(|x| x.as_str())
            && aid.eq_ignore_ascii_case(&rec.app_name) {
                if let Some(id) = v.get("installationId").and_then(|x| x.as_str())
                    && !id.is_empty() {
                        existing_id = Some(id.to_string());
                    }
                continue;
            }
        kept_lines.push(trimmed.to_string());
    }

    let install_id = existing_id.unwrap_or_else(|| installation_guid(&rec.app_name, &rec.install_path));
    let dir_win = rec.install_path.replace('/', "\\");
    let exe_win = rec.executable.replace('/', "\\");

    let new_entry = serde_json::json!({
        "installationId": install_id,
        "complete": true,
        "dir": dir_win,
        "platform": "Windows",
        "namespace": rec.namespace,
        "itemId": rec.item_id,
        "artifactId": rec.app_name,
        "version": rec.version,
        "tags": [""],
        "sidecar": { "revision": 0 },
        "launchCommand": rec.launch_parameters,
        "launchExecutable": exe_win,
        "writtenAt": now_iso,
    });
    kept_lines.push(new_entry.to_string());

    let header = serde_json::json!({
        "version": version,
        "writtenAt": now_iso,
        "entries": kept_lines.len(),
    });

    let mut out = String::new();
    out.push_str(&header.to_string());
    out.push('\n');
    for line in kept_lines {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

fn read_legendary_installed_entry(app_name: &str) -> Option<LegendaryInstalledEntry> {
    let path = config_dir().ok()?.join("installed.json");
    let text = fs::read_to_string(path).ok()?;
    let map: BTreeMap<String, LegendaryInstalledEntry> = serde_json::from_str(&text).ok()?;
    if let Some(e) = map.get(app_name) {
        return Some(LegendaryInstalledEntry {
            app_name: if e.app_name.is_empty() { app_name.to_string() } else { e.app_name.clone() },
            title: e.title.clone(),
            install_path: e.install_path.clone(),
            version: e.version.clone(),
            executable: e.executable.clone(),
            launch_parameters: e.launch_parameters.clone(),
        });
    }
    map.into_iter()
        .find(|(k, e)| k.eq_ignore_ascii_case(app_name) || e.app_name.eq_ignore_ascii_case(app_name))
        .map(|(_, e)| e)
}

/// يسجّل اللعبة المثبتة عبر Legendary في لانشر Epic الرسمي (الإصدار الجديد `eglv2` والقديم لو موجود).
pub fn register_in_official_epic(rec: &InstalledRecord) -> Result<(), String> {
    let now_iso = now_utc_iso();
    let mut registered_any = false;

    // 1. Epic Games Launcher v2 (`%LOCALAPPDATA%\com.epicgames.eglv2\installations.jsonl`)
    if let Some(v2_dir) = epic::v2_dir() {
        let jsonl_path = v2_dir.join("installations.jsonl");
        let existing = fs::read_to_string(&jsonl_path).unwrap_or_default();
        if !existing.is_empty() {
            let bak = v2_dir.join("installations.jsonl.m-launcher.bak");
            let _ = fs::write(&bak, &existing);
        }
        let updated = upsert_eglv2_installation(&existing, rec, &now_iso);
        let tmp = v2_dir.join("installations.jsonl.tmp");
        fs::write(&tmp, updated.as_bytes()).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&jsonl_path);
        fs::rename(&tmp, &jsonl_path).map_err(|e| e.to_string())?;
        registered_any = true;
    }

    // 2. Epic Games Launcher v1 (`C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item`)
    let v1_dir = epic::manifests_dir();
    if v1_dir.is_dir() {
        #[derive(Serialize)]
        struct V1Manifest<'a> {
            #[serde(rename = "FormatVersion")]
            format_version: u32,
            #[serde(rename = "bIsIncompleteInstall")]
            incomplete: bool,
            #[serde(rename = "LaunchCommand")]
            launch_command: &'a str,
            #[serde(rename = "LaunchExecutable")]
            launch_executable: &'a str,
            #[serde(rename = "ManifestLocation")]
            manifest_location: String,
            #[serde(rename = "bIsApplication")]
            is_application: bool,
            #[serde(rename = "bIsExecutable")]
            is_executable: bool,
            #[serde(rename = "bIsManaged")]
            is_managed: bool,
            #[serde(rename = "bNeedsValidation")]
            needs_validation: bool,
            #[serde(rename = "bRequiresAuth")]
            requires_auth: bool,
            #[serde(rename = "bAllowMultipleInstances")]
            allow_multiple: bool,
            #[serde(rename = "bCanRunOffline")]
            can_run_offline: bool,
            #[serde(rename = "BuildLabel")]
            build_label: &'static str,
            #[serde(rename = "AppCategories")]
            app_categories: [&'static str; 3],
            #[serde(rename = "DisplayName")]
            display_name: &'a str,
            #[serde(rename = "InstallationGuid")]
            installation_guid: &'a str,
            #[serde(rename = "InstallLocation")]
            install_location: &'a str,
            #[serde(rename = "StagingLocation")]
            staging_location: String,
            #[serde(rename = "TechnicalType")]
            technical_type: &'static str,
            #[serde(rename = "CatalogNamespace")]
            catalog_namespace: &'a str,
            #[serde(rename = "CatalogItemId")]
            catalog_item_id: &'a str,
            #[serde(rename = "AppName")]
            app_name: &'a str,
            #[serde(rename = "AppVersionString")]
            app_version_string: &'a str,
            #[serde(rename = "MainGameCatalogNamespace")]
            main_namespace: &'a str,
            #[serde(rename = "MainGameCatalogItemId")]
            main_item_id: &'a str,
            #[serde(rename = "MainGameAppName")]
            main_app_name: &'a str,
        }
        let guid = installation_guid(&rec.app_name, &rec.install_path);
        let dir_win = rec.install_path.replace('/', "\\");
        let exe_win = rec.executable.replace('/', "\\");
        let manifest = V1Manifest {
            format_version: 0,
            incomplete: false,
            launch_command: &rec.launch_parameters,
            launch_executable: &exe_win,
            manifest_location: format!(r"{dir_win}\.egstore"),
            is_application: true,
            is_executable: true,
            is_managed: false,
            needs_validation: false,
            requires_auth: true,
            allow_multiple: false,
            can_run_offline: true,
            build_label: "Live",
            app_categories: ["public", "games", "applications"],
            display_name: &rec.display_name,
            installation_guid: &guid,
            install_location: &dir_win,
            staging_location: format!(r"{dir_win}\.egstore\bps"),
            technical_type: "public,games,applications",
            catalog_namespace: &rec.namespace,
            catalog_item_id: &rec.item_id,
            app_name: &rec.app_name,
            app_version_string: &rec.version,
            main_namespace: &rec.namespace,
            main_item_id: &rec.item_id,
            main_app_name: &rec.app_name,
        };
        let item_path = v1_dir.join(format!("{guid}.item"));
        if let Ok(pretty) = serde_json::to_string_pretty(&manifest)
            && fs::write(&item_path, pretty).is_ok() {
                registered_any = true;
            }
    }

    if !registered_any {
        crate::errlog::log("legendary", "No official Epic Launcher directory found for registration; game remains installed in Legendary.");
    }
    Ok(())
}

/// يحمّل ويثبّت لعبة Epic مباشرة داخل M Launcher عبر Legendary، ويبث التقدّم لحظياً، ثم يسجّلها في لانشر Epic الرسمي.
pub fn install_game<F>(
    game_id: String,
    app_name: String,
    game_name: String,
    namespace: String,
    item_id: String,
    base_dir: String,
    mut on_progress: F,
) -> Result<String, String>
where
    F: FnMut(&DownloadProgress),
{
    let base_clean = set_preferred_base_dir(&base_dir)?;
    let cancelled = Arc::new(AtomicBool::new(false));
    let mut progress = DownloadProgress {
        game_id: game_id.clone(),
        app_name: app_name.clone(),
        game_name: game_name.clone(),
        base_dir: base_clean.clone(),
        phase: "tool".into(),
        percent: 0.0,
        downloaded_mib: 0.0,
        total_mib: 0.0,
        speed_mib_s: 0.0,
        eta: None,
        message: None,
    };

    // نمنع تشغيل تحميلين في نفس الوقت.
    {
        let mut guard = ACTIVE.lock().map_err(|_| "lock poisoned".to_string())?;
        if let Some(cur) = guard.as_ref()
            && is_active_phase(&cur.progress.phase) {
                return Err(util::tr(
                    "فيه لعبة Epic قاعدة تتحمّل الحين. انتظرها تخلص أو ألغِها أول.",
                    "Another Epic game is already downloading. Wait for it or cancel it first.",
                )
                .into());
            }
        *guard = Some(ActiveDownload {
            progress: progress.clone(),
            pid: None,
            cancelled: Arc::clone(&cancelled),
        });
    }

    let mut emit = |p: &DownloadProgress| {
        update_active(p.clone());
        on_progress(p);
    };

    // 1. تنزيل `legendary.exe` عند أول استخدام فقط
    if !binary_installed() {
        progress.phase = "tool".into();
        progress.message = Some(util::tr("جاري تجهيز محرك التحميل السريع (Legendary)…", "Downloading fast download engine (Legendary)…").into());
        emit(&progress);
    }
    let bin = match ensure_binary(|dl, total| {
        progress.phase = "tool".into();
        progress.downloaded_mib = dl as f64 / (1024.0 * 1024.0);
        if let Some(t) = total {
            progress.total_mib = t as f64 / (1024.0 * 1024.0);
            progress.percent = ((dl as f64 / t as f64) * 100.0).clamp(0.0, 100.0);
        }
        emit(&progress);
    }) {
        Ok(b) => b,
        Err(e) => {
            progress.phase = "error".into();
            progress.message = Some(e.clone());
            emit(&progress);
            return Err(e);
        }
    };

    // 2. التحقق من تسجيل الدخول في Legendary
    if auth_user().is_none() {
        let err = "NOT_LOGGED_IN".to_string();
        progress.phase = "error".into();
        progress.message = Some(util::tr("سجّل دخولك في Epic للتحميل السريع أول.", "Sign in to Epic for fast download first.").into());
        emit(&progress);
        return Err(err);
    }

    // 3. تجهيز مجلد التثبيت وتشغيل `legendary -y install <app> --base-path <dir> --skip-sdl --with-dlcs`
    if let Err(e) = fs::create_dir_all(&base_clean) {
        let msg = format!("{}: {e}", util::tr("ما قدرت أسوّي مجلد التثبيت", "Couldn't create install folder"));
        progress.phase = "error".into();
        progress.message = Some(msg.clone());
        emit(&progress);
        return Err(msg);
    }

    progress.phase = "preparing".into();
    progress.percent = 0.0;
    progress.downloaded_mib = 0.0;
    progress.total_mib = 0.0;
    progress.speed_mib_s = 0.0;
    progress.eta = None;
    progress.message = Some(util::tr("جاري تجهيز ملفات اللعبة من خوادم Epic…", "Preparing game files from Epic servers…").into());
    emit(&progress);

    let cfg = config_dir()?;
    let mut child = match legendary_cmd(&bin, &cfg)
        .args(["-y", "install", &app_name, "--base-path", &base_clean, "--skip-sdl", "--with-dlcs"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("{}: {e}", util::tr("ما قدرت أشغّل Legendary", "Couldn't start Legendary"));
            progress.phase = "error".into();
            progress.message = Some(msg.clone());
            emit(&progress);
            return Err(msg);
        }
    };

    set_active_pid(Some(child.id()));

    // نقرأ stdout و stderr بالتوازي عشان ما ينسد أي pipe.
    let (tx, rx) = mpsc::channel::<String>();
    if let Some(stdout) = child.stdout.take() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let _ = tx.send(line);
            }
        });
    }
    drop(tx);

    let mut last_error_line: Option<String> = None;
    for line in rx {
        let clean = strip_ansi(&line);
        let trimmed = clean.trim();
        if trimmed.contains("ERROR:") || trimmed.contains("CRITICAL:") {
            last_error_line = Some(trimmed.to_string());
        }
        if apply_output_line(&mut progress, trimmed) {
            progress.message = None;
            emit(&progress);
        }
    }

    let status = child.wait().map_err(|e| e.to_string());
    set_active_pid(None);

    if cancelled.load(Ordering::SeqCst) {
        progress.phase = "cancelled".into();
        progress.speed_mib_s = 0.0;
        progress.eta = None;
        progress.message = Some(util::tr("تم إلغاء التحميل (تقدر تكمل من نفس النقطة لاحقاً).", "Download cancelled (resumes from where it left off next time).").into());
        emit(&progress);
        return Err("CANCELLED".into());
    }

    let ok = status.as_ref().is_ok_and(|s| s.success());
    if !ok {
        let detail = last_error_line.unwrap_or_else(|| {
            util::tr("توقّف التحميل بشكل غير متوقع.", "Download exited unexpectedly.").into()
        });
        crate::errlog::log("legendary", &format!("install {app_name} failed: {detail}"));
        progress.phase = "error".into();
        progress.speed_mib_s = 0.0;
        progress.eta = None;
        progress.message = Some(detail.clone());
        emit(&progress);
        return Err(detail);
    }

    // 4. تسجيل اللعبة في لانشر Epic الرسمي (v2 + v1)
    progress.phase = "registering".into();
    progress.percent = 100.0;
    progress.speed_mib_s = 0.0;
    progress.eta = None;
    progress.message = Some(util::tr("جاري تسجيل اللعبة في لانشر Epic الرسمي…", "Registering game with official Epic Games Launcher…").into());
    emit(&progress);

    let installed = read_legendary_installed_entry(&app_name);
    let (ns, item) = if !namespace.is_empty() && !item_id.is_empty() {
        (namespace, item_id)
    } else {
        epic::v2_catalog_ids(&app_name).unwrap_or_default()
    };

    let final_path = installed
        .as_ref()
        .map(|i| i.install_path.clone())
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| format!(r"{base_clean}\{app_name}"));

    if !ns.is_empty() && !item.is_empty() {
        let rec = InstalledRecord {
            app_name: app_name.clone(),
            display_name: installed
                .as_ref()
                .map(|i| i.title.clone())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| game_name.clone()),
            install_path: final_path.clone(),
            version: installed.as_ref().map(|i| i.version.clone()).unwrap_or_default(),
            executable: installed.as_ref().map(|i| i.executable.clone()).unwrap_or_default(),
            launch_parameters: installed.as_ref().map(|i| i.launch_parameters.clone()).unwrap_or_default(),
            namespace: ns,
            item_id: item,
        };
        if let Err(e) = register_in_official_epic(&rec) {
            crate::errlog::log("legendary", &format!("register_in_official_epic({app_name}): {e}"));
        }
    }

    progress.phase = "done".into();
    progress.percent = 100.0;
    progress.speed_mib_s = 0.0;
    progress.eta = None;
    progress.message = Some(util::tr("اكتمل التحميل والتسجيل بنجاح ✓", "Download & Epic registration complete ✓").into());
    emit(&progress);

    Ok(final_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_legendary_dlmanager_progress_lines() {
        let mut p = DownloadProgress {
            game_id: "epic:abc".into(),
            app_name: "abc".into(),
            game_name: "Test".into(),
            base_dir: r"D:\Epic Games".into(),
            phase: "preparing".into(),
            ..Default::default()
        };

        assert!(apply_output_line(&mut p, "[cli] INFO: Download size: 42310.50 MiB"));
        assert!((p.total_mib - 42310.50).abs() < 0.01);

        assert!(apply_output_line(
            &mut p,
            "[DLManager] INFO: = Progress: 45.25% (3936/95027), Running for 00:02:08, ETA: 00:12:34"
        ));
        assert_eq!(p.phase, "downloading");
        assert!((p.percent - 45.25).abs() < 0.01);
        assert_eq!(p.eta.as_deref(), Some("00:12:34"));

        assert!(apply_output_line(
            &mut p,
            "[DLManager] INFO: - Downloaded: 19145.50 MiB, Written: 18500.20 MiB"
        ));
        assert!((p.downloaded_mib - 19145.50).abs() < 0.01);

        assert!(apply_output_line(
            &mut p,
            "\x1b[32m[DLManager] INFO: + Download - 88.40 MiB/s (raw) / 84.10 MiB/s (decompressed)\x1b[0m"
        ));
        assert!((p.speed_mib_s - 88.40).abs() < 0.01);

        assert!(apply_output_line(&mut p, "[cli] INFO: Verifying files..."));
        assert_eq!(p.phase, "verifying");
    }

    #[test]
    fn upserts_eglv2_installations_jsonl_preserving_existing_games() {
        let existing = concat!(
            "{\"version\":1,\"writtenAt\":\"2026-12-16T23:59:13Z\",\"entries\":1}\n",
            "{\"installationId\":\"0123456789ABCDEF0123456789ABCDEF\",\"complete\":true,\"dir\":\"D:\\\\Epic Games\\\\HogwartsLegacy\",\"platform\":\"Windows\",\"namespace\":\"ns1\",\"itemId\":\"item1\",\"artifactId\":\"app1\",\"version\":\"100\",\"tags\":[\"\"],\"sidecar\":{\"revision\":0},\"launchCommand\":\"\",\"launchExecutable\":\"Game.exe\",\"writtenAt\":\"2026-12-11T17:23:18Z\"}\n"
        );
        let rec = InstalledRecord {
            app_name: "app2".into(),
            display_name: "Alan Wake 2".into(),
            install_path: r"D:\Epic Games\AlanWake2".into(),
            version: "2.1.0".into(),
            executable: "AlanWake2.exe".into(),
            launch_parameters: "-dx12".into(),
            namespace: "ns2".into(),
            item_id: "item2".into(),
        };
        let out = upsert_eglv2_installation(existing, &rec, "2026-12-17T05:30:00Z");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 3);
        let header: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(header["entries"], 2);
        assert_eq!(header["writtenAt"], "2026-12-17T05:30:00Z");

        // Verify epic::parse_installations reads both games cleanly!
        let installs = epic::parse_installations(&out);
        assert_eq!(installs.len(), 2);
        assert_eq!(installs[0].artifact_id, "app1");
        assert_eq!(installs[1].artifact_id, "app2");
        assert_eq!(installs[1].dir, r"D:\Epic Games\AlanWake2");
        assert!(installs[1].complete);

        // Updating an existing game keeps entries count = 2 and preserves its installationId
        let rec_update = InstalledRecord {
            version: "2.2.0".into(),
            ..rec
        };
        let out2 = upsert_eglv2_installation(&out, &rec_update, "2026-12-17T06:00:00Z");
        let lines2: Vec<&str> = out2.lines().collect();
        assert_eq!(lines2.len(), 3);
        let h2: serde_json::Value = serde_json::from_str(lines2[0]).unwrap();
        assert_eq!(h2["entries"], 2);
        let entry2: serde_json::Value = serde_json::from_str(lines2[2]).unwrap();
        assert_eq!(entry2["version"], "2.2.0");
    }

    #[test]
    fn picks_largest_non_c_drive_as_default_base_dir() {
        let disks = vec![
            DiskSpace { mount: "C:".into(), free_gb: 90.0, total_gb: 500.0 },
            DiskSpace { mount: "D:".into(), free_gb: 740.0, total_gb: 2000.0 },
        ];
        assert_eq!(default_base_dir_from_disks(&disks), r"D:\Epic Games");
    }

    #[test]
    fn parses_github_release_for_windows_x64_binary() {
        let json = r#"{
            "tag_name": "0.21.1",
            "assets": [
                {"name": "legendary_macos_arm64", "browser_download_url": "https://github.com/legendary-gl/legendary/releases/download/0.21.1/legendary_macos_arm64"},
                {"name": "legendary_windows_x64.exe", "browser_download_url": "https://github.com/legendary-gl/legendary/releases/download/0.21.1/legendary_windows_x64.exe"}
            ]
        }"#;
        assert_eq!(
            parse_release_download_url(json).as_deref(),
            Some("https://github.com/legendary-gl/legendary/releases/download/0.21.1/legendary_windows_x64.exe")
        );
    }

    #[test]
    fn formats_utc_iso_timestamps_accurately() {
        assert_eq!(format_utc_iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc_iso(1_766_000_000), "2025-12-17T19:33:20Z");
    }
}
