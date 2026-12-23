//! تبديل حساب Steam تلقائياً ومباشرة من داخل M Launcher (بدون الحاجة لبرنامج خارجي).
//!
//! - **لعبة مو مثبتة:** لو مو في مكتبة الحساب الداخل، نعرف الحساب اللي فيه من مكتبات حساباتك على الجهاز.
//! - **لعبة مثبتة:** كثير منها يشتغل بمشاركة العائلة بدون تبديل، فنشغّلها أول، ونراقب سجل Steam
//!   (`logs\console_log.txt`). لو Steam رفض التشغيل (`LaunchApp changed task to Failed`)، صاحبها هو
//!   `LastOwner` في ملف `appmanifest` حقها.
//!
//! التبديل المدمج:
//! - لو ما فيه لعبة شغالة: يقفل Steam وعملياته بهدوء (`steam.exe -shutdown`) عشان ما تبقى عمليات
//!   `steamwebhelper.exe` يتيمة تمسك Win32Event / CCrossProcessPipe وتسبب كراش Steam.
//! - لو فيه لعبة شغالة (مثل Marvel Rivals): يقفل `steam.exe` و `steamwebhelper.exe` فقط بسرعة بدون
//!   `-shutdown` وبدون لمس `GameOverlayUI.exe` ولا اللعبة الشغالة.
//!
//! ثم يحدّث `loginusers.vdf` و `AutoLoginUser` ويعيد تشغيل Steam.

use crate::game::Game;
use crate::steam_owned;
use serde::Serialize;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const STEAM_REG: &str = r"Software\Valve\Steam";
/// نفس العمليات الثلاث اللي يراقبها MESH Account Switcher عند إغلاق Steam.
const STEAM_PROCESSES: &[&str] = &["steam.exe", "steamwebhelper.exe", "GameOverlayUI.exe"];

/// الحساب اللي نبدّل له.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub account: u32,
    /// اسم الحساب للعرض.
    pub name: String,
}

/// عمليات عميل Steam الأساسية (بدون GameOverlayUI المربوطة باللعبة الشغالة).
const STEAM_CORE_PROCESSES: &[&str] = &["steam.exe", "steamwebhelper.exe"];

/// هل أي عملية من القائمة المحددة شغالة حالياً؟
pub fn any_process_running(names: &[&str]) -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let Ok(mut system) = System::new() else { return false };
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().values().any(|p| {
        let name = p.name();
        names.iter().any(|s| name.eq_ignore_ascii_case(s))
    })
}

/// هل `steam.exe` نفسه شغال الحين؟
fn is_steam_exe_running() -> bool {
    any_process_running(&["steam.exe"])
}

/// هل فيه عملية من عمليات Steam شغالة الحين (`steam.exe` / `steamwebhelper.exe` / `GameOverlayUI.exe`)؟
pub fn is_steam_running() -> bool {
    any_process_running(STEAM_PROCESSES)
}

/// هل فيه لعبة Steam شغالة الحين؟
/// (نفس قاعدة MESH Account Switcher: لو Steam نفسه مقفّل، قيمة RunningAppID القديمة ما تعني شي.)
pub fn steam_game_running() -> bool {
    if !is_steam_running() {
        return false;
    }
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(STEAM_REG, KEY_READ)
        .and_then(|k| k.get_value::<u32, _>("RunningAppID"))
        .map(|id| id != 0)
        .unwrap_or(false)
}

/// يقفل عمليات Steam بطريقة تمنع كراش `CCrossProcessPipe` و `Win32Event`:
/// - لو ما فيه لعبة شغالة: إغلاق هادئ (`steam.exe -shutdown`) أولاً ثم تنظيف كامل للعمليات الثلاث.
/// - لو فيه لعبة شغالة: يقفل `steam.exe` و `steamwebhelper.exe` معاً بدون `-shutdown` وبدون لمس `GameOverlayUI.exe`.
fn stop_steam_for_switch(root: &Path) -> Result<(), String> {
    let game_on = steam_game_running() || any_process_running(&["GameOverlayUI.exe"]);
    if !game_on {
        let steam_exe = root.join("steam.exe");
        if steam_exe.is_file() {
            let _ = Command::new(&steam_exe)
                .arg("-shutdown")
                .current_dir(root)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        let began = Instant::now();
        while began.elapsed() < Duration::from_secs(6) {
            if !is_steam_running() {
                std::thread::sleep(Duration::from_millis(200));
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", "steam.exe", "/IM", "steamwebhelper.exe", "/IM", "GameOverlayUI.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let wait = Instant::now();
        while wait.elapsed() < Duration::from_secs(4) {
            if !is_steam_running() {
                std::thread::sleep(Duration::from_millis(250));
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        if !is_steam_exe_running() {
            std::thread::sleep(Duration::from_millis(250));
            return Ok(());
        }
    } else {
        // لعبة شغالة: نقفل steam.exe + steamwebhelper.exe معاً بدون -shutdown وبدون لمس GameOverlayUI.exe
        // عشان ما تبقى عمليات steamwebhelper يتيمة تكسر أنابيب Steam، وبنفس الوقت اللعبة الشغالة ما تفصل.
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", "steam.exe", "/IM", "steamwebhelper.exe"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        let wait = Instant::now();
        while wait.elapsed() < Duration::from_secs(4) {
            if !any_process_running(STEAM_CORE_PROCESSES) {
                std::thread::sleep(Duration::from_millis(220));
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        if !is_steam_exe_running() {
            std::thread::sleep(Duration::from_millis(220));
            return Ok(());
        }
    }
    Err(crate::util::tr(
        "ما قدرت أقفل Steam — غالباً Steam شغال بصلاحيات المدير (Admin)، اقفله يدويّاً وجرّب مرة ثانية",
        "Couldn't close Steam — Steam may be running as Administrator; close it manually and try again",
    )
    .into())
}

/// الحساب الداخل فعليّاً الآن من `ActiveProcess\ActiveUser` فقط (بدون الرجوع إلى `AutoLoginUser`).
fn live_active_process() -> (Option<u32>, u32) {
    let Ok(k) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Valve\Steam\ActiveProcess", KEY_READ)
    else {
        return (None, 0);
    };
    let user = k.get_value::<u32, _>("ActiveUser").ok().filter(|id| *id != 0);
    let pid = k.get_value::<u32, _>("pid").unwrap_or(0);
    (user, pid)
}

/// هل الحساب المطلوب داخل فعلاً داخل `steam.exe` شغال حالياً؟
fn is_live_on(account: u32) -> bool {
    if !is_steam_exe_running() {
        return false;
    }
    let (user, _) = live_active_process();
    user == Some(account)
}

/// يقفل عمليات Steam الثلاث بهدوء (`steam.exe -shutdown`) لتعديلات ملفات الإعدادات مثل `localconfig.vdf`.
fn stop_steam_processes_graceful(root: &Path) {
    let steam_exe = root.join("steam.exe");
    if steam_exe.is_file() {
        let _ = Command::new(&steam_exe)
            .arg("-shutdown")
            .current_dir(root)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(12) {
        if !is_steam_running() {
            return;
        }
        std::thread::sleep(Duration::from_millis(350));
    }
    for proc_name in STEAM_PROCESSES {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", proc_name])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    std::thread::sleep(Duration::from_millis(1200));
}

/// يقفل Steam بهدوء (`steam.exe -shutdown` + انتظار خروج كل عملياته)، ينفّذ تعديلك، ثم يعيد تشغيله لو كان شغالاً.
pub fn with_steam_stopped<T, F>(edit: F) -> Result<T, String>
where
    F: FnOnce(&Path) -> Result<T, String>,
{
    if steam_game_running() {
        return Err(crate::util::tr(
            "فيه لعبة Steam شغالة الحين — اقفلها أول عشان ما تنقطع لعبتك",
            "A Steam game is currently running — close it first so your session isn't interrupted",
        )
        .into());
    }
    let root = crate::steam::steam_root()
        .ok_or_else(|| crate::util::tr("ما لقيت مجلد Steam على الجهاز", "Steam installation not found").to_string())?;
    let steam_exe = root.join("steam.exe");
    let was_running = is_steam_running();
    if was_running {
        stop_steam_processes_graceful(&root);
    }
    let res = edit(&root);
    if was_running && steam_exe.is_file() {
        let _ = Command::new(&steam_exe).current_dir(&root).spawn();
    }
    res
}

/// اسم الدخول (`AccountName`) لحساب من ملف `loginusers.vdf`. دالة صافية.
pub fn login_for_account(loginusers_vdf: &str, account: u32) -> Option<String> {
    let id64 = (STEAM_ID64_BASE + account as u64).to_string();
    let parsed = crate::vdf::parse(loginusers_vdf);
    let entry = parsed.get("users")?.get(&id64)?;
    entry.str("AccountName").filter(|s| !s.is_empty()).map(String::from)
}

/// كل الحسابات المسجّلة في `loginusers.vdf` (رقم الحساب، اسم العرض) مرتبة بالأحدث أول. دالة صافية.
pub fn accounts_in_loginusers(loginusers_vdf: &str) -> Vec<(u32, String)> {
    let parsed = crate::vdf::parse(loginusers_vdf);
    let Some(users) = parsed.get("users") else { return Vec::new() };
    let mut rows: Vec<(u64, u32, String)> = users
        .entries()
        .iter()
        .filter_map(|(id64_str, entry)| {
            let id64: u64 = id64_str.parse().ok()?;
            let account = u32::try_from(id64.checked_sub(STEAM_ID64_BASE)?).ok()?;
            let name = entry
                .str("PersonaName")
                .filter(|s| !s.is_empty())
                .or_else(|| entry.str("AccountName").filter(|s| !s.is_empty()))
                .unwrap_or(id64_str)
                .to_string();
            let ts: u64 = entry.str("Timestamp").or_else(|| entry.str("timestamp")).and_then(|s| s.parse().ok()).unwrap_or(0);
            Some((ts, account, name))
        })
        .collect();
    rows.sort_by_key(|a| std::cmp::Reverse(a.0));
    rows.into_iter().map(|(_, id, name)| (id, name)).collect()
}

/// كل حسابات Steam المتاحة للتبديل على الجهاز (أسماء السويتشر لو موجود + كل حسابات `loginusers.vdf`).
pub fn local_accounts() -> Vec<(u32, String)> {
    let mut out = steam_owned::switcher_accounts();
    if let Some(root) = crate::steam::steam_root()
        && let Ok(vdf) = std::fs::read_to_string(root.join("config").join("loginusers.vdf")) {
            for (id, name) in accounts_in_loginusers(&vdf) {
                if !out.iter().any(|(existing, _)| *existing == id) {
                    out.push((id, name));
                }
            }
        }
    out
}

/// يحدّث `loginusers.vdf` بنفس منطق MESH Account Switcher بالضبط:
/// - `MostRecent` و `AutoLogin`: `"1"` للحساب المختار، و `"0"` للباقي.
/// - للحساب المختار فقط: `RememberPassword="1"`, `WantsOfflineMode="0"`, `SkipOfflineModeWarning="0"`،
///   و `AllowAutoLogin="1"` لو موجودة (باقي الحسابات تحتفظ بقيمة `RememberPassword` الخاصة فيها). دالة صافية.
pub fn update_loginusers_most_recent(vdf: &str, target_id64: &str) -> String {
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut current_id: Option<String> = None;
    let mut pending_key: Option<String> = None;
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .to_string();
    let mut saw_most_recent = false;
    let mut saw_auto_login = false;
    let mut saw_remember = false;
    let mut saw_offline = false;
    let mut saw_skip_warn = false;
    let mut saw_timestamp = false;

    for raw in vdf.lines() {
        let trimmed = raw.trim();
        if trimmed == "{" {
            depth += 1;
            if depth == 2 {
                current_id = pending_key.take();
                saw_most_recent = false;
                saw_auto_login = false;
                saw_remember = false;
                saw_offline = false;
                saw_skip_warn = false;
                saw_timestamp = false;
            }
            out.push(raw.to_string());
            continue;
        }
        if trimmed == "}" {
            if depth == 2 {
                if let Some(ref cid) = current_id {
                    let is_target = cid == target_id64;
                    let flag = if is_target { "1" } else { "0" };
                    if !saw_most_recent {
                        out.push(format!("\t\t\"MostRecent\"\t\t\"{flag}\""));
                    }
                    if !saw_auto_login {
                        out.push(format!("\t\t\"AutoLogin\"\t\t\"{flag}\""));
                    }
                    if is_target {
                        if !saw_remember {
                            out.push("\t\t\"RememberPassword\"\t\t\"1\"".to_string());
                        }
                        if !saw_offline {
                            out.push("\t\t\"WantsOfflineMode\"\t\t\"0\"".to_string());
                        }
                        if !saw_skip_warn {
                            out.push("\t\t\"SkipOfflineModeWarning\"\t\t\"0\"".to_string());
                        }
                        if !saw_timestamp && now_ts != "0" {
                            out.push(format!("\t\t\"Timestamp\"\t\t\"{now_ts}\""));
                        }
                    }
                }
                current_id = None;
            }
            depth = (depth - 1).max(0);
            out.push(raw.to_string());
            continue;
        }
        if depth == 1 && trimmed.starts_with('"') && trimmed.ends_with('"') && trimmed.matches('"').count() == 2 {
            pending_key = Some(trimmed.trim_matches('"').to_string());
            out.push(raw.to_string());
            continue;
        }
        if depth == 2
            && let Some(ref cid) = current_id {
                let is_target = cid == target_id64;
                let lower = trimmed.to_ascii_lowercase();
                let indent: String = raw.chars().take_while(|c| c.is_whitespace()).collect();
                let flag = if is_target { "1" } else { "0" };
                if lower.starts_with("\"mostrecent\"") {
                    saw_most_recent = true;
                    out.push(format!("{indent}\"MostRecent\"\t\t\"{flag}\""));
                    continue;
                }
                if lower.starts_with("\"autologin\"") {
                    saw_auto_login = true;
                    out.push(format!("{indent}\"AutoLogin\"\t\t\"{flag}\""));
                    continue;
                }
                if is_target {
                    if lower.starts_with("\"rememberpassword\"") {
                        saw_remember = true;
                        out.push(format!("{indent}\"RememberPassword\"\t\t\"1\""));
                        continue;
                    }
                    if lower.starts_with("\"wantsofflinemode\"") {
                        saw_offline = true;
                        out.push(format!("{indent}\"WantsOfflineMode\"\t\t\"0\""));
                        continue;
                    }
                    if lower.starts_with("\"skipofflinemodewarning\"") {
                        saw_skip_warn = true;
                        out.push(format!("{indent}\"SkipOfflineModeWarning\"\t\t\"0\""));
                        continue;
                    }
                    if lower.starts_with("\"allowautologin\"") {
                        out.push(format!("{indent}\"AllowAutoLogin\"\t\t\"1\""));
                        continue;
                    }
                    if lower.starts_with("\"timestamp\"") && now_ts != "0" {
                        saw_timestamp = true;
                        out.push(format!("{indent}\"Timestamp\"\t\t\"{now_ts}\""));
                        continue;
                    }
                }
            }
        out.push(raw.to_string());
    }
    let mut joined = out.join("\n");
    if vdf.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

/// يحدّث وقت آخر استخدام (`LastUsed`) في `%APPDATA%\Switcher\accounts.json` لو MESH Account Switcher موجود،
/// عشان يبقى البرنامجين متزامنين كبيئة وحدة.
fn sync_switcher_last_used(id64: &str) {
    let Some(appdata) = std::env::var_os("APPDATA") else { return };
    let path = std::path::PathBuf::from(appdata).join("Switcher").join("accounts.json");
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&text) else { return };
    let Some(arr) = val.as_array_mut() else { return };
    let mut changed = false;
    let now = chrono_like_utc_iso();
    for item in arr.iter_mut() {
        if item.get("Platform").and_then(|v| v.as_str()).is_some_and(|p| p.eq_ignore_ascii_case("steam"))
            && item.get("Id").and_then(|v| v.as_str()) == Some(id64)
            && let Some(obj) = item.as_object_mut() {
                obj.insert("LastUsed".into(), serde_json::Value::String(now.clone()));
                changed = true;
            }
    }
    if changed
        && let Ok(pretty) = serde_json::to_string_pretty(&val) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, pretty).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
}

fn chrono_like_utc_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // صيغة ISO-8601 UTC دقيقة (YYYY-MM-DDTHH:MM:SSZ) متوافقة مع DateTimeOffset في C#.
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let (h, m, s) = (sod / 3600, (sod % 3600) / 60, sod % 60);
    // Howard Hinnant civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

/// حفظ آمن مع نسخة احتياطية `.bak` وإعادة محاولة لو الملف كان مقفولاً لحظياً بعد إغلاق Steam.
pub fn write_with_backup(path: &Path, content: &str) -> Result<(), String> {
    let bak = path.with_extension("vdf.bak");
    if path.is_file() {
        let _ = std::fs::copy(path, &bak);
    }
    let tmp = path.with_extension("vdf.tmp");
    let mut last_err = String::new();
    for attempt in 0..10 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(100));
        }
        match std::fs::write(&tmp, content).and_then(|_| std::fs::rename(&tmp, path)) {
            Ok(()) => return Ok(()),
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                // في ويندوز أحياناً rename يتعثر لحظياً رغم أن الكتابة المباشرة تنجح.
                if std::fs::write(path, content).is_ok() {
                    return Ok(());
                }
                last_err = e.to_string();
            }
        }
    }
    Err(last_err)
}

/// اسم الحساب للعرض، إذا موجود على الجهاز.
fn in_local(account: u32) -> Option<Target> {
    local_accounts()
        .into_iter()
        .find(|(id, _)| *id == account)
        .map(|(account, name)| Target { account, name })
}

/// `LastOwner` من ملف appmanifest (SteamID64) كرقم حساب. دالة صافية.
pub fn last_owner(manifest: &str) -> Option<u32> {
    let parsed = crate::vdf::parse(manifest);
    let id64: u64 = parsed.get("AppState")?.str("LastOwner")?.parse().ok()?;
    u32::try_from(id64.checked_sub(STEAM_ID64_BASE)?).ok()
}

/// صاحب رخصة لعبة Steam المثبتة (`LastOwner`).
pub fn installed_owner(app_id: &str) -> Option<u32> {
    let root = crate::steam::steam_root()?;
    crate::steam::libraries(&root).into_iter().find_map(|lib| {
        let text = std::fs::read_to_string(lib.join("steamapps").join(format!("appmanifest_{app_id}.acf"))).ok()?;
        last_owner(&text)
    })
}

fn active() -> Option<u32> {
    steam_owned::active_account(&crate::steam::steam_root()?)
}

/// قبل التشغيل: هل اللعبة (المو مثبتة) تحتاج تبديل حساب؟ للمثبتة نرجع None ونشغّل أول.
pub fn needed_before(game: &Game) -> Option<Target> {
    if game.platform != "steam" || game.installed {
        return None;
    }
    let root = crate::steam::steam_root()?;
    let current = active();
    let owns = |account: u32| steam_owned::library_ids(&root, account).contains(&game.platform_id);
    if current.is_some_and(owns) {
        return None;
    }
    // أول حساب على الجهاز عنده اللعبة.
    local_accounts()
        .into_iter()
        .find(|(id, _)| Some(*id) != current && owns(*id))
        .map(|(account, name)| Target { account, name })
}

/// حساب عنده اللعبة، للاختيار قبل التشغيل.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub account: u32,
    pub name: String,
    /// دقايق لعب هالحساب في اللعبة.
    pub minutes: u64,
    /// هذا الحساب الداخل في Steam الحين.
    pub active: bool,
    /// صورة الحساب (نسخة من صورة Steam في مجلد البرنامج)، إذا موجودة.
    pub avatar: Option<String>,
    /// رانك اللعبة من MESH Ranks (إذا كانت من الألعاب المدعومة مثل Marvel Rivals أو Overwatch 2 أو CS2...).
    pub rank: Option<crate::ranks::RankInfo>,
}

/// صورة الحساب: Steam يحفظها في `configvatarcache\<SteamID>.png`. ننسخها لمجلد الأغلفة حق البرنامج
/// (الواجهة تقدر تعرض بس الملفات اللي فيه).
pub fn avatar(root: &std::path::Path, account: u32) -> Option<String> {
    let id64 = STEAM_ID64_BASE + account as u64;
    let source = root.join("config").join("avatarcache").join(format!("{id64}.png"));
    let target = crate::util::data_dir().ok()?.join("covers").join(format!("avatar-{id64}.png"));
    let fresh = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if !target.is_file() || fresh(&source) > fresh(&target) {
        std::fs::create_dir_all(target.parent()?).ok()?;
        std::fs::copy(&source, &target).ok()?;
    }
    Some(target.to_string_lossy().into_owned())
}

/// حساباتك اللي عندها اللعبة (في مكتبتها أو لعبت فيها)، الأكثر لعب أول.
pub fn accounts_for(app_id: &str) -> Vec<Choice> {
    let Some(root) = crate::steam::steam_root() else { return Vec::new() };
    let current = active();
    let ranks = crate::ranks::for_steam_app(app_id);
    let mut out: Vec<Choice> = steam_owned::selected_accounts()
        .into_iter()
        .filter_map(|account| {
            let config = root.join("userdata").join(account.to_string()).join("config");
            let minutes = std::fs::read_to_string(config.join("localconfig.vdf"))
                .map(|t| crate::playtime::steam_minutes(&t).get(app_id).copied().unwrap_or(0))
                .unwrap_or(0);
            let in_library = config.join("librarycache").join(format!("{app_id}.json")).is_file();
            (in_library || minutes > 0).then(|| Choice {
                account,
                name: steam_owned::account_name(account).unwrap_or_else(|| account.to_string()),
                minutes,
                active: current == Some(account),
                avatar: avatar(&root, account),
                rank: ranks.iter().find(|(id, _)| *id == account).map(|(_, r)| r.clone()),
            })
        })
        .collect();
    // مكتبات حسابات العائلة تعرض ألعاب بعض، فنبقي الحسابات اللي فعلاً لك فيها اللعبة.
    let pairs: Vec<(u32, u64)> = out.iter().map(|c| (c.account, c.minutes)).collect();
    let keep = narrow(&pairs, installed_owner(app_id));
    out.retain(|c| keep.contains(&c.account));
    out.sort_by(|a, b| b.minutes.cmp(&a.minutes).then(b.active.cmp(&a.active)));
    out
}

/// من الحسابات اللي تشوف اللعبة في مكتبتها (حساب، دقايق لعب)، نبقي اللي لعبت فيها أو صاحب النسخة المثبتة
/// (`LastOwner`). الباقي غالباً يشوفها بمشاركة العائلة بس. لو ولا واحد، نرجع الكل. دالة صافية.
pub fn narrow(choices: &[(u32, u64)], owner: Option<u32>) -> Vec<u32> {
    let real: Vec<u32> = choices.iter().filter(|(a, m)| *m > 0 || Some(*a) == owner).map(|(a, _)| *a).collect();
    if real.is_empty() {
        choices.iter().map(|(a, _)| *a).collect()
    } else {
        real
    }
}

const MEMORY_FILE: &str = "account-memory.json";

/// الحساب اللي اتعلمناه للعبة (بعد أول تبديل). يفيد لما Steam يرفض لعبة مثبتة ويطلب صاحبها،
/// أو لعبة مو مثبتة: المرات الجاية نبدّل له بدون سؤال.
pub fn learned(app_id: &str) -> Option<u32> {
    let memory: std::collections::BTreeMap<String, u32> = crate::util::read_json(MEMORY_FILE).unwrap_or_default();
    memory.get(app_id).copied()
}

pub fn learn(app_id: &str, account: u32) -> Result<(), String> {
    let mut memory: std::collections::BTreeMap<String, u32> = crate::util::read_json(MEMORY_FILE).unwrap_or_default();
    memory.insert(app_id.to_string(), account);
    crate::util::write_json(MEMORY_FILE, &memory)
}

const DEFAULTS_FILE: &str = "account-defaults.json";

/// الحساب الافتراضي اللي اخترته بنفسك للعبة اللي في أكثر من حساب (ما يسألك كل مرة).
pub fn default_for(app_id: &str) -> Option<u32> {
    let defaults: std::collections::BTreeMap<String, u32> = crate::util::read_json(DEFAULTS_FILE).unwrap_or_default();
    defaults.get(app_id).copied()
}

/// يحفظ الحساب الافتراضي للعبة، أو يشيله (None = اسألني كل مرة).
pub fn set_default(app_id: &str, account: Option<u32>) -> Result<(), String> {
    let mut defaults: std::collections::BTreeMap<String, u32> = crate::util::read_json(DEFAULTS_FILE).unwrap_or_default();
    match account {
        Some(a) => {
            defaults.insert(app_id.to_string(), a);
        }
        None => {
            defaults.remove(app_id);
        }
    }
    crate::util::write_json(DEFAULTS_FILE, &defaults)
}

/// حساب في الإعدادات: الداخل الحين، والباقي للتبديل.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Badge {
    pub account: u32,
    pub name: String,
    pub active: bool,
    pub avatar: Option<String>,
    /// رانك اللعبة المختارة في MESH Ranks (الافتراضي).
    pub rank: Option<crate::ranks::RankInfo>,
    /// كل الرانكات المسجّلة لهذا الحساب في MESH Ranks موزعة حسب معرّف اللعبة.
    #[serde(default)]
    pub ranks: std::collections::BTreeMap<String, crate::ranks::RankInfo>,
}

/// حساباتك على الجهاز مع الحساب الداخل الحين. الداخل أول، والباقي بالاسم.
pub fn badges() -> Vec<Badge> {
    let Some(root) = crate::steam::steam_root() else { return Vec::new() };
    let current = active();
    let mut snap = crate::ranks::snapshot();
    let mut ids = steam_owned::selected_accounts();
    for (id, _) in local_accounts() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if let Some(id) = current.filter(|id| !ids.contains(id)) {
        ids.push(id);
    }
    let mut out: Vec<Badge> = ids
        .into_iter()
        .map(|account| {
            let acc_ranks = snap.by_account.remove(&account).unwrap_or_default();
            let rank = acc_ranks.get(&snap.selected_game).cloned();
            Badge {
                account,
                name: steam_owned::account_name(account).unwrap_or_else(|| account.to_string()),
                active: current == Some(account),
                avatar: avatar(&root, account),
                rank,
                ranks: acc_ranks,
            }
        })
        .collect();
    out.sort_by(|a, b| b.active.cmp(&a.active).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

/// سطر في سجل Steam يقول إن تشغيل هاللعبة فشل. دالة صافية.
pub fn launch_failed(log_tail: &str, app_id: &str) -> bool {
    let tag = format!("[AppID {app_id},");
    log_tail.lines().any(|l| l.contains(&tag) && l.contains("LaunchApp changed task to Failed"))
}

/// بعد تشغيل لعبة Steam: يراقب سجل Steam 20 ثانية، ويرجع true لو Steam رفض التشغيل
/// (مثلاً مشاركة العائلة والرخصة مو متاحة).
pub fn launch_refused(game: &Game) -> bool {
    if game.platform != "steam" {
        return false;
    }
    let Some(log) = crate::steam::steam_root().map(|r| r.join("logs").join("console_log.txt")) else { return false };
    let start = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_secs(2));
        let Ok(bytes) = std::fs::read(&log) else { continue };
        let tail = String::from_utf8_lossy(bytes.get(start as usize..).unwrap_or_default());
        if launch_failed(&tail, &game.platform_id) {
            return true;
        }
    }
    false
}

/// صاحب لعبة Steam المثبتة، لو حساب على الجهاز غير الداخل.
pub fn owner_target(game: &Game) -> Option<Target> {
    let owner = installed_owner(&game.platform_id)?;
    (Some(owner) != active()).then(|| in_local(owner)).flatten()
}

/// يفتح شاشة إضافة حساب Steam جديد (يقفل Steam بأمان، يفضّي الدخول التلقائي بدون نسيان أي حساب محفوظ، ثم يشغّل Steam).
/// أول ما تسجّل دخول الحساب الجديد مع تفعيل «تذكرني»، ينضاف تلقائياً للتبديل السريع ومكتبات Steam.
pub fn open_add_account() -> Result<(), String> {
    let root = crate::steam::steam_root()
        .ok_or_else(|| crate::util::tr("ما لقيت مجلد Steam على الجهاز", "Steam installation not found").to_string())?;
    let steam_exe = root.join("steam.exe");
    if !steam_exe.is_file() {
        return Err(crate::util::tr("ما لقيت steam.exe", "steam.exe not found").into());
    }
    // إضافة حساب تقفل Steam: ما نسويها واللعبة شغالة (تنقطع عن Steam).
    if steam_game_running() || any_process_running(&["GameOverlayUI.exe"]) {
        return Err(crate::util::tr("سكّر اللعبة أول، بعدين أضف الحساب.", "Close your game first, then add the account.").into());
    }
    if any_process_running(STEAM_CORE_PROCESSES) {
        stop_steam_for_switch(&root)?;
    }
    let vdf_path = root.join("config").join("loginusers.vdf");
    if let Ok(vdf) = std::fs::read_to_string(&vdf_path) {
        let updated = update_loginusers_most_recent(&vdf, "");
        let _ = write_with_backup(&vdf_path, &updated);
    }
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(STEAM_REG, KEY_SET_VALUE) {
        let _ = key.set_value("AutoLoginUser", &"");
    }
    Command::new(&steam_exe)
        .current_dir(&root)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// ينفّذ تبديل حساب Steam الفعلي (يقفل `steam.exe` فقط، يحدّث `loginusers.vdf` والريجستري، ثم يشغّل Steam).
/// - `launch_app_id`: لو ممرّر، يفتح Steam مباشرة مع `-applaunch <app_id>` عشان اللعبة تبدأ أول ما يدخل الحساب.
/// - `wait_for_login`: ينتظر تأكيد الدخول الحقيقي من `ActiveProcess\ActiveUser` (مطلوب فقط لو بنشغّل رابط `steam://` بعدها).
fn perform_switch(account: u32, launch_app_id: Option<&str>, wait_for_login: bool) -> Result<bool, String> {
    if is_live_on(account) {
        return Ok(false);
    }
    let root = crate::steam::steam_root()
        .ok_or_else(|| crate::util::tr("ما لقيت مجلد Steam على الجهاز", "Steam installation not found").to_string())?;
    let vdf_path = root.join("config").join("loginusers.vdf");
    let vdf = std::fs::read_to_string(&vdf_path)
        .map_err(|_| crate::util::tr("ما قدرت أقرا ملف حسابات Steam (loginusers.vdf)", "Couldn't read Steam loginusers.vdf").to_string())?;
    let login = login_for_account(&vdf, account).ok_or_else(|| {
        crate::util::tr(
            "الحساب مو مسجّل في Steam على هالجهاز — سجّل دخوله مرة وحدة في Steam أول",
            "This account isn't saved in Steam on this PC — sign in to it once in Steam first",
        )
        .to_string()
    })?;

    let id64 = (STEAM_ID64_BASE + account as u64).to_string();
    let steam_exe = root.join("steam.exe");
    let (_, old_pid) = live_active_process();
    if any_process_running(STEAM_CORE_PROCESSES) {
        stop_steam_for_switch(&root)?;
    }

    // نحدّث ملف loginusers.vdf + ريجستري Steam (مع إعادة المحاولة لو الملف مقفول لحظياً).
    let latest_vdf = std::fs::read_to_string(&vdf_path).unwrap_or(vdf);
    let updated = update_loginusers_most_recent(&latest_vdf, &id64);
    write_with_backup(&vdf_path, &updated).map_err(|e| {
        format!(
            "{}: {e}",
            crate::util::tr("ما قدرت أحفظ ملف loginusers.vdf", "Couldn't save loginusers.vdf")
        )
    })?;

    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(STEAM_REG, KEY_SET_VALUE)
        .map_err(|e| format!("تعذّر تحديث إعدادات Steam: {e}"))?;
    key.set_value("AutoLoginUser", &login).map_err(|e| e.to_string())?;
    key.set_value("RememberPassword", &1u32).map_err(|e| e.to_string())?;

    sync_switcher_last_used(&id64);

    if !steam_exe.is_file() {
        return Err(crate::util::tr("ما لقيت steam.exe", "steam.exe not found").into());
    }
    let mut cmd = Command::new(&steam_exe);
    cmd.current_dir(&root);
    if let Some(app_id) = launch_app_id {
        cmd.args(["-applaunch", app_id]);
    }
    cmd.spawn().map_err(|e| format!("تعذّر تشغيل Steam: {e}"))?;

    if !wait_for_login {
        return Ok(true);
    }

    // ننتظر الدخول الحقيقي (ActiveProcess\ActiveUser == account مع عملية Steam جديدة، مو fallback).
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(60) {
        let (user, pid) = live_active_process();
        if user == Some(account) && (old_pid == 0 || pid != old_pid) && is_steam_exe_running() {
            std::thread::sleep(Duration::from_millis(1200));
            return Ok(true);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Err(crate::util::tr("Steam ما دخل بالحساب الجديد خلال دقيقة", "Steam didn't sign in to the new account within 60 seconds").into())
}

/// يبدّل حساب Steam فوراً (نفس سرعة TcNo: يقفل `steam.exe` فقط، يحدّث الملفات، ويشغّل Steam بدون تجميد الواجهة).
pub fn switch_to(account: u32) -> Result<(), String> {
    perform_switch(account, None, false)?;
    Ok(())
}

/// يبدّل حساب Steam وينتظر تأكيد الدخول الحقيقي قبل تنفيذ أمر `steam://` (مثل تثبيت لعبة).
pub fn switch_to_and_wait(account: u32) -> Result<(), String> {
    perform_switch(account, None, true)?;
    Ok(())
}

/// يبدّل حساب Steam ويشغّل اللعبة المثبتة مباشرة عبر `steam.exe -applaunch <app_id>` بدون تأخير أو سباق توقيت.
/// يرجع `true` لو تم التبديل والتشغيل مباشرة، أو `false` لو الحساب داخل أصلاً (فنكمل بالتشغيل العادي).
pub fn switch_and_launch_steam(account: u32, app_id: &str) -> Result<bool, String> {
    perform_switch(account, Some(app_id), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_owner_from_a_manifest() {
        let manifest = "\"AppState\"\n{\n\t\"appid\"\t\t\"934700\"\n\t\"LastOwner\"\t\t\"76561198000000001\"\n}\n";
        assert_eq!(last_owner(manifest), Some(39_734_273));
        assert_eq!(last_owner("\"AppState\" { }"), None);
    }

    #[test]
    fn spots_a_failed_launch_in_the_steam_log() {
        let log = "[2026-11-17 11:08:04] GameAction [AppID 934700, ActionID 3] : LaunchApp failed with AppError_5 with \"FamilySharing\"\n\
                   [2026-11-17 11:08:04] GameAction [AppID 934700, ActionID 3] : LaunchApp changed task to Failed with \"\"\n";
        assert!(launch_failed(log, "934700"));
        assert!(!launch_failed(log, "93470"), "a different app id that is a prefix");
        assert!(!launch_failed("[AppID 934700, ActionID 3] : LaunchApp changed task to Completed", "934700"));
    }

    #[test]
    fn keeps_the_accounts_that_really_have_the_game() {
        // How Many Dudes: في ثلاث مكتبات، بس لعبتها على حساب واحد وهو صاحب النسخة.
        assert_eq!(narrow(&[(1, 0), (2, 0), (3, 1449)], Some(3)), vec![3]);
        // Marvel: لعبتها على أكثر من حساب: كلهم يبقون (والبرنامج يسأل).
        assert_eq!(narrow(&[(1, 31762), (2, 1478), (3, 0)], Some(2)), vec![1, 2]);
        // صاحب النسخة بدون لعب يبقى.
        assert_eq!(narrow(&[(1, 0), (2, 0)], Some(2)), vec![2]);
        // ولا إشارة: الكل.
        assert_eq!(narrow(&[(1, 0), (2, 0)], None), vec![1, 2]);
    }

    #[test]
    fn reads_and_updates_loginusers_for_builtin_switch() {
        let vdf = "\"users\"\n{\n\t\"76561198000000001\"\n\t{\n\t\t\"AccountName\"\t\t\"alpha\"\n\t\t\"PersonaName\"\t\t\"Alpha\"\n\t\t\"MostRecent\"\t\t\"1\"\n\t\t\"Timestamp\"\t\t\"100\"\n\t}\n\t\"76561198000000002\"\n\t{\n\t\t\"AccountName\"\t\t\"beta\"\n\t\t\"PersonaName\"\t\t\"Beta\"\n\t\t\"MostRecent\"\t\t\"0\"\n\t\t\"Timestamp\"\t\t\"200\"\n\t}\n}\n";
        let a1 = (76561198000000001u64 - STEAM_ID64_BASE) as u32;
        let a2 = (76561198000000002u64 - STEAM_ID64_BASE) as u32;
        assert_eq!(login_for_account(vdf, a1).as_deref(), Some("alpha"));
        assert_eq!(login_for_account(vdf, a2).as_deref(), Some("beta"));
        assert_eq!(accounts_in_loginusers(vdf), vec![(a2, "Beta".into()), (a1, "Alpha".into())]);
        let updated = update_loginusers_most_recent(vdf, "76561198000000002");
        let parsed = crate::vdf::parse(&updated);
        let u1 = parsed.get("users").unwrap().get("76561198000000001").unwrap();
        let u2 = parsed.get("users").unwrap().get("76561198000000002").unwrap();
        assert_eq!(u1.str("MostRecent"), Some("0"));
        assert_eq!(u1.str("AutoLogin"), Some("0"));
        assert_eq!(u2.str("MostRecent"), Some("1"));
        assert_eq!(u2.str("AutoLogin"), Some("1"));
        assert_eq!(u2.str("RememberPassword"), Some("1"));
        assert_eq!(u2.str("WantsOfflineMode"), Some("0"));
        assert_eq!(u2.str("SkipOfflineModeWarning"), Some("0"));
        assert_eq!(u1.str("Timestamp"), Some("100"));
        assert!(u2.str("Timestamp").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) > 200);
    }
}

