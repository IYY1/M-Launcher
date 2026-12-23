//! إنجازات أي لعبة من الملفات اللي تحفظها اللعبة نفسها على الجهاز (محاكيات Steam مثل Goldberg و
//! CODEX و RLD! و 3DM و ALI213...). ميزة اختيارية (`--features local-ach`).
//!
//! البرنامج يقرا هالملفات بس، ما يكتب فيها ولا يعدّلها، وما يفحص من وين جت اللعبة.
//!
//! ثلاث خطوات:
//! 1. **رقم اللعبة في Steam** من مجلد تثبيتها (`steam_appid.txt` وملفات ini المعروفة)، وإلا
//!    باسمها من متجر Steam (وهنا لازم يكون لها ملف إنجازات على الجهاز). Steam مو أساس الكؤوس:
//!    ناخذ منه الأسماء والصور والندرة بس، والفتح نفسه من ملفات اللعبة.
//! 2. **وش انفتح ومتى**: ملف الإنجازات في مجلدات المحاكيات (`PLACES`)، أو داخل مجلد اللعبة
//!    (`IN_GAME`)، أو ريجستري GreenLuma. شكل الملف ينعرف من محتواه.
//! 3. **أسماء الإنجازات وصورها**: من Steam على الجهاز لو موجودة، وإلا من Steam Web API بمفتاحك
//!    (لو حاطه)، وإلا من `steam_settings\achievements.json` داخل مجلد اللعبة. والندرة من Steam (عام).
//!
//! الأماكن والأشكال تأكدنا منها في
//! كود Hydra (MIT) و Achievement Watcher (LGPL-3.0) و SuccessStory (MIT). الكود هنا مكتوب من عندنا،
//! بس الحقائق (المسارات وأسماء الحقول) منهم، فنشكرهم في صفحة السياسة.

use crate::achievements::{self, Achievement, Achievements};
use crate::igdb::Http;
use crate::util;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// ---------- وين الملفات ----------

/// وين يبدأ المسار.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Base {
    AppData,
    LocalAppData,
    Public,
    ProgramData,
    Documents,
}

/// أماكن ملفات الإنجازات. "{id}" = رقم اللعبة في Steam، "*" = أي مجلد (مثل اسم اللاعب).
const PLACES: &[(Base, &[&str])] = &[
    // Goldberg و gbe_fork
    (Base::AppData, &["Goldberg SteamEmu Saves", "{id}", "achievements.json"]),
    (Base::AppData, &["GSE Saves", "{id}", "achievements.json"]),
    // EMPRESS (نفس شكل Goldberg)
    (Base::AppData, &["EMPRESS", "{id}", "remote", "{id}", "achievements.json"]),
    (Base::AppData, &["EMPRESS", "remote", "{id}", "achievements.json"]),
    (Base::Public, &["Documents", "EMPRESS", "{id}", "remote", "{id}", "achievements.json"]),
    // CODEX و RUNE
    (Base::Public, &["Documents", "Steam", "CODEX", "{id}", "achievements.ini"]),
    (Base::AppData, &["Steam", "CODEX", "{id}", "achievements.ini"]),
    (Base::Public, &["Documents", "Steam", "RUNE", "{id}", "achievements.ini"]),
    (Base::AppData, &["Steam", "RUNE", "{id}", "achievements.ini"]),
    // OnlineFix
    (Base::Public, &["Documents", "OnlineFix", "{id}", "Stats", "Achievements.ini"]),
    (Base::Public, &["Documents", "OnlineFix", "{id}", "Achievements.ini"]),
    // RLD! و 3DM (ProgramData\Steam\<اسم اللاعب>)
    (Base::ProgramData, &["RLD!", "{id}", "achievements.ini"]),
    (Base::ProgramData, &["Steam", "*", "{id}", "stats", "achievements.ini"]),
    // SKIDROW و Hoodlum و DARKSiDERS
    (Base::LocalAppData, &["SKIDROW", "{id}", "achieve.dat"]),
    (Base::LocalAppData, &["SKIDROW", "{id}", "achiev.ini"]),
    (Base::LocalAppData, &["SKIDROW", "{id}", "SteamEmu", "UserStats", "achiev.ini"]),
    (Base::Documents, &["SkidRow", "{id}", "achieve.dat"]),
    (Base::Documents, &["*", "{id}", "SteamEmu", "UserStats", "achiev.ini"]),
    (Base::Documents, &["*", "{id}", "SteamEmu", "stats.ini"]),
    // ALI213 (SaveType=1)
    (Base::Documents, &["VALVE", "{id}", "*", "Stats", "Achievements.Bin"]),
    // SmartSteamEmu
    (Base::AppData, &["SmartSteamEmu", "{id}", "stats.bin"]),
    (Base::AppData, &["SmartSteamEmu", "{id}", "User", "Achievements.ini"]),
    // CreamAPI
    (Base::AppData, &["CreamAPI", "{id}", "stats", "CreamAPI.Achievements.cfg"]),
    // Razor1911 و RLE
    (Base::AppData, &[".1911", "{id}", "achievement"]),
    (Base::AppData, &["RLE", "{id}", "achievements.ini"]),
];

/// ملفات إنجازات داخل مجلد اللعبة نفسها (ندورها في مجلدها ولين 3 مستويات تحت).
const IN_GAME: &[&[&str]] = &[
    // ALI213 (SaveType=0 والقديم)، و Hoodlum القديم
    &["Profile", "*", "Stats", "Achievements.Bin"],
    &["Profile", "Stats", "Achievements.Bin"],
    // SKIDROW و Hoodlum و DARKSiDERS (UserDataFolder=.)
    &["SteamEmu", "UserStats", "achiev.ini"],
    &["SteamEmu", "stats.ini"],
    // 3DM (LocalStorage=true)
    &["3DMGAME", "*", "stats", "achievements.ini"],
    // ColdAPI
    &["SteamData", "user_stats.ini"],
];

/// مجلد المستندات الحقيقي (ممكن يكون منقول لـ OneDrive).
fn documents() -> Option<PathBuf> {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders")
        .ok();
    let raw: Option<String> = key.and_then(|k| k.get_value("Personal").ok());
    raw.map(|r| expand_env(&r))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Documents")))
}

/// "%USERPROFILE%\Documents" -> المسار الكامل. دالة صافية تقريباً (تقرا متغيرات البيئة).
fn expand_env(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                out.push_str(&std::env::var(name).unwrap_or_else(|_| format!("%{name}%")));
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn base_dir(base: Base) -> Option<PathBuf> {
    let var = match base {
        Base::AppData => "APPDATA",
        Base::LocalAppData => "LOCALAPPDATA",
        Base::Public => "PUBLIC",
        Base::ProgramData => "PROGRAMDATA",
        Base::Documents => return documents(),
    };
    std::env::var_os(var).map(PathBuf::from)
}

/// يمشي المسار جزء جزء: "{id}" رقم اللعبة، و "*" كل المجلدات. يرجع الملفات الموجودة بس.
fn expand(start: PathBuf, segments: &[&str], app_id: &str) -> Vec<PathBuf> {
    let mut paths = vec![start];
    for (i, seg) in segments.iter().enumerate() {
        let last = i + 1 == segments.len();
        let mut next = Vec::new();
        for p in paths {
            if *seg == "*" {
                for e in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                    if e.file_type().is_ok_and(|t| t.is_dir()) {
                        next.push(e.path());
                    }
                }
            } else {
                let q = p.join(if *seg == "{id}" { app_id } else { seg });
                if (last && q.is_file()) || (!last && q.is_dir()) {
                    next.push(q);
                }
            }
        }
        paths = next;
        if paths.is_empty() {
            break;
        }
    }
    paths
}

/// ملفات الإنجازات داخل مجلد اللعبة (ندورها مرة، وإذا ما لقينا شي نعيد بعد دقيقة).
static GAME_FILES: Mutex<BTreeMap<String, (Instant, Vec<PathBuf>)>> = Mutex::new(BTreeMap::new());

fn in_game_files(app_id: &str) -> Vec<PathBuf> {
    let Some(dir) = DIRS.lock().ok().and_then(|d| d.get(app_id).cloned()) else { return Vec::new() };
    if let Some((at, found)) = GAME_FILES.lock().ok().and_then(|m| m.get(app_id).cloned())
        && (!found.is_empty() || at.elapsed() < Duration::from_secs(60)) {
            return found.into_iter().filter(|p| p.is_file()).collect();
        }
    let mut found = Vec::new();
    let mut stack = vec![(dir, 0u8)];
    let mut budget = 400usize;
    while let Some((folder, depth)) = stack.pop() {
        if budget == 0 {
            break;
        }
        budget -= 1;
        for pattern in IN_GAME {
            found.extend(expand(folder.clone(), pattern, app_id));
        }
        if depth < 3 {
            for e in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    stack.push((e.path(), depth + 1));
                }
            }
        }
    }
    found.sort();
    found.dedup();
    if let Ok(mut m) = GAME_FILES.lock() {
        m.insert(app_id.to_string(), (Instant::now(), found.clone()));
    }
    found
}

/// ملفات الإنجازات الموجودة لهاللعبة، مع تاريخ آخر تعديل.
fn files(app_id: &str) -> Vec<(PathBuf, SystemTime)> {
    let mut out = files_with(app_id, base_dir);
    out.extend(in_game_files(app_id).into_iter().filter_map(|p| Some((p.clone(), std::fs::metadata(&p).ok()?.modified().ok()?))));
    out
}

/// نفس `files` (بدون مجلد اللعبة) بس المجلدات الأساسية من برا (للاختبار).
fn files_with(app_id: &str, base: impl Fn(Base) -> Option<PathBuf>) -> Vec<(PathBuf, SystemTime)> {
    let mut out: Vec<(PathBuf, SystemTime)> = Vec::new();
    for (b, segments) in PLACES {
        let Some(start) = base(*b) else { continue };
        for path in expand(start, segments, app_id) {
            if out.iter().any(|(p, _)| p == &path) {
                continue;
            }
            if let Some(t) = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok()) {
                out.push((path, t));
            }
        }
    }
    out
}

// ---------- GreenLuma (ريجستري) ----------

/// إنجازات GreenLuma من الريجستري، و«وقت» يتغير لما ينفتح شي (مجموع الأوقات).
fn greenluma(app_id: &str) -> Option<(Unlocked, SystemTime)> {
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let mut out = Unlocked::new();
    let mut found = false;
    for root in ["GLR", "GL2020"] {
        let Ok(key) = hkcu.open_subkey(format!("SOFTWARE\\{root}\\AppID\\{app_id}\\Achievements")) else { continue };
        found = true;
        for (name, _) in key.enum_values().flatten() {
            if name.ends_with("_Time") {
                continue;
            }
            let state: u32 = key.get_value(&name).unwrap_or(0);
            if state == 1 {
                let at: Option<u64> = key.get_value::<u32, _>(format!("{name}_Time")).ok().map(u64::from).filter(|t| *t > 0);
                out.insert(name, at);
            }
        }
    }
    if !found {
        return None;
    }
    let stamp = out.values().map(|t| t.unwrap_or(1)).sum::<u64>() + out.len() as u64;
    Some((out, UNIX_EPOCH + Duration::from_secs(stamp)))
}

// ---------- قراءة الملفات ----------

/// الإنجازات المفتوحة: اسمها الداخلي -> متى (ثواني يونكس، لو مكتوب).
/// SmartSteamEmu يحفظ الاسم مشفّر: المفتاح يكون "#crc:xxxxxxxx" وينحل مع قائمة الأسماء.
pub type Unlocked = BTreeMap<String, Option<u64>>;

const CRC_PREFIX: &str = "#crc:";

fn truthy(v: &serde_json::Value) -> bool {
    v.as_bool().unwrap_or(false) || v.as_i64().is_some_and(|n| n != 0) || v.as_str().is_some_and(is_true)
}

fn is_true(s: &str) -> bool {
    matches!(s.trim().trim_matches('"').to_ascii_lowercase().as_str(), "1" | "true")
}

/// وقت الفتح: ثواني يونكس. 7 أرقام = مقطوع (× 1000)، و 13 رقم = ملي ثانية. 0 = ما نعرف. دالة صافية.
pub fn parse_time(text: &str) -> Option<u64> {
    let digits = text.trim().trim_matches('"');
    let n: u64 = digits.parse().ok()?;
    let n = match digits.len() {
        7 => n * 1000,
        13.. => n / 1000,
        _ => n,
    };
    (n > 0).then_some(n)
}

/// قيمة RLD! و 3DM: نص hex، وأول 4 بايت رقم little-endian. دالة صافية.
pub fn hex_le_u32(text: &str) -> Option<u32> {
    let t = text.trim();
    if t.len() < 8 || !t.chars().take(8).all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut b = [0u8; 4];
    for (i, byte) in b.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(u32::from_le_bytes(b))
}

fn as_time(v: &serde_json::Value) -> Option<u64> {
    v.as_u64().filter(|t| *t > 0).or_else(|| parse_time(v.as_str()?))
}

/// ملف JSON (Goldberg و gbe_fork و EMPRESS): كائن بأسماء الإنجازات، أو قائمة فيها "name". دالة صافية.
pub fn parse_json(text: &str) -> Unlocked {
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
    let mut out = Unlocked::new();
    let mut add = |api: &str, entry: &serde_json::Value| {
        let earned = ["earned", "achieved", "unlocked"].iter().any(|k| entry.get(*k).is_some_and(truthy));
        if earned && !api.is_empty() {
            let at = ["earned_time", "unlock_time", "time"].iter().find_map(|k| entry.get(*k).and_then(as_time));
            out.insert(api.to_string(), at);
        }
    };
    if let Some(map) = value.as_object() {
        for (api, entry) in map {
            add(api, entry);
        }
    } else if let Some(list) = value.as_array() {
        for entry in list {
            add(entry["name"].as_str().unwrap_or_default(), entry);
        }
    }
    out
}

/// أقسام ملف INI بترتيبها: (اسم القسم، [(المفتاح، القيمة)]). دالة صافية.
fn ini_sections(text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            out.push((name.trim().to_string(), Vec::new()));
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        if out.is_empty() {
            out.push((String::new(), Vec::new()));
        }
        if let Some(last) = out.last_mut() {
            last.1.push((k.trim().trim_matches('"').to_string(), v.trim().to_string()));
        }
    }
    out
}

/// ملف INI بأي شكل من أشكال المحاكيات (ينعرف من الأقسام). دالة صافية.
pub fn parse_ini(text: &str) -> Unlocked {
    let sections = ini_sections(text);
    let get = |name: &str| sections.iter().find(|(s, _)| s.eq_ignore_ascii_case(name)).map(|(_, kv)| kv);
    let lookup = |kv: Option<&Vec<(String, String)>>, key: &str| kv.and_then(|kv| kv.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.clone()));
    let mut out = Unlocked::new();

    // ColdAPI: [ACHIEVEMENTS]  NAME = {unlocked = true, time = 1700000000}
    if let Some(list) = get("ACHIEVEMENTS").filter(|kv| kv.iter().any(|(_, v)| v.starts_with('{'))) {
        for (api, v) in list {
            let v = v.to_ascii_lowercase();
            let unlocked = v.split([',', '{', '}']).any(|p| p.split_once('=').is_some_and(|(k, val)| k.trim() == "unlocked" && is_true(val)));
            if unlocked {
                let at = v.split([',', '{', '}']).find_map(|p| p.split_once('=').filter(|(k, _)| k.trim() == "time").and_then(|(_, val)| parse_time(val)));
                out.insert(api.clone(), at);
            }
        }
        return out;
    }
    // SKIDROW و Hoodlum و DARKSiDERS: [Achievements] NAME=1 (أو 1@...@الوقت) و [AchievementsUnlockTimes]
    if let Some(list) = get("Achievements") {
        let times = get("AchievementsUnlockTimes");
        for (api, v) in list {
            let parts: Vec<&str> = v.split('@').collect();
            if parts.first().is_some_and(|p| p.trim() == "1") {
                let at = lookup(times, api).as_deref().and_then(parse_time).or_else(|| (parts.len() > 1).then(|| parse_time(parts[parts.len() - 1])).flatten());
                out.insert(api.clone(), at);
            }
        }
        return out;
    }
    // 3DM: [State] NAME=0101 و [Time] NAME=<hex>
    if let Some(state) = get("State") {
        let times = get("Time");
        for (api, v) in state {
            if v.trim() == "0101" {
                let at = lookup(times, api).as_deref().and_then(hex_le_u32).map(u64::from).filter(|t| *t > 0);
                out.insert(api.clone(), at);
            }
        }
        return out;
    }
    // SKIDROW القديم: [ACHIEVE_DATA] NAME=1 (بدون وقت)
    if let Some(list) = get("ACHIEVE_DATA") {
        for (api, v) in list {
            if v.trim() == "1" {
                out.insert(api.clone(), None);
            }
        }
        return out;
    }
    // الباقي: قسم لكل إنجاز (CODEX و RUNE و OnlineFix و RLD! و ALI213 و CreamAPI)
    const NOT_ACHIEVEMENTS: [&str; 8] = ["", "steam", "steam64", "steamachievements", "settings", "stats", "gamesettings", "main"];
    for (name, kv) in &sections {
        if NOT_ACHIEVEMENTS.contains(&name.to_ascii_lowercase().as_str()) {
            continue;
        }
        let field = |key: &str| lookup(Some(kv), key);
        // RLD!: State و Time نص hex
        let rld = field("State").as_deref().and_then(hex_le_u32);
        let earned = rld == Some(1)
            || ["Achieved", "Unlocked", "HaveAchieved"].iter().any(|k| field(k).is_some_and(|v| is_true(&v)))
            || field("State").is_some_and(|v| v.trim() == "1")
            // CODEX أحياناً (Gears 5): Achieved=0 بس التقدم كامل
            || matches!((field("CurProgress").and_then(|v| v.trim().parse::<u64>().ok()), field("MaxProgress").and_then(|v| v.trim().parse::<u64>().ok())), (Some(c), Some(m)) if m > 0 && c >= m);
        if !earned {
            continue;
        }
        let at = if rld.is_some() {
            field("Time").as_deref().and_then(hex_le_u32).map(u64::from).filter(|t| *t > 0)
        } else {
            ["UnlockTime", "timestamp", "TimeUnlocked", "HaveAchievedTime", "HaveHaveAchievedTime", "Time"]
                .iter()
                .find_map(|k| field(k).as_deref().and_then(parse_time))
        };
        out.insert(name.clone(), at);
    }
    out
}

/// Razor1911: سطر لكل إنجاز "NAME 1 1700000000". دالة صافية.
pub fn parse_lines(text: &str) -> Unlocked {
    text.lines()
        .filter_map(|l| {
            let mut parts = l.split_whitespace();
            let (name, state) = (parts.next()?, parts.next()?);
            (state == "1").then(|| (name.to_string(), parts.next().and_then(parse_time)))
        })
        .collect()
}

/// SmartSteamEmu `stats.bin`: عدد (4 بايت) وبعده سجلات 24 بايت: CRC32 الاسم، ... الوقت عند 8، والقيمة عند 20. دالة صافية.
pub fn parse_sse(bytes: &[u8]) -> Unlocked {
    let mut out = Unlocked::new();
    let le = |b: &[u8], at: usize| b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    let Some(count) = le(bytes, 0) else { return out };
    for i in 0..count.min(10_000) as usize {
        let start = 4 + i * 24;
        let Some(rec) = bytes.get(start..start + 24) else { break };
        let (Some(crc), Some(time), Some(value)) = (le(rec, 0), le(rec, 8), le(rec, 20)) else { break };
        if value == 1 {
            out.insert(format!("{CRC_PREFIX}{crc:08x}"), (time > 0).then_some(u64::from(time)));
        }
    }
    out
}

/// CRC32 (IEEE)، مثل SmartSteamEmu. دالة صافية.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// نص الملف: UTF-8، أو UTF-16 (بعض ملفات ini).
fn read_text(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(decode(&bytes))
}

fn decode(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

/// يقرا ملف إنجازات بأي شكل (من اسمه ومحتواه).
fn parse_file(path: &Path) -> Unlocked {
    let Ok(bytes) = std::fs::read(path) else { return Unlocked::new() };
    let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if name == "stats.bin" {
        return parse_sse(&bytes);
    }
    let text = decode(&bytes);
    if name == "achievement" {
        parse_lines(&text)
    } else if name.ends_with(".json") {
        parse_json(&text)
    } else {
        parse_ini(&text)
    }
}

/// أحدث تغيير في إنجازات هاللعبة (عشان نعرف إن شي انفتح). خفيفة: كم stat بس.
pub fn marker(app_id: &str) -> Option<(PathBuf, SystemTime)> {
    let mut all = files(app_id);
    if let Some((_, t)) = greenluma(app_id) {
        all.push((PathBuf::from(format!("HKCU\\SOFTWARE\\GreenLuma\\{app_id}")), t));
    }
    all.into_iter().max_by_key(|(_, t)| *t)
}

/// كل الإنجازات المفتوحة لهاللعبة من كل الأماكن. None = ما فيه ولا ملف.
pub fn unlocked(app_id: &str) -> Option<Unlocked> {
    let found = files(app_id);
    let green = greenluma(app_id);
    if found.is_empty() && green.is_none() {
        return None;
    }
    let mut out = Unlocked::new();
    let lists = found.iter().map(|(p, _)| parse_file(p)).chain(green.map(|(u, _)| u));
    for list in lists {
        for (api, at) in list {
            let slot = out.entry(api).or_insert(at);
            if slot.is_none() {
                *slot = at;
            }
        }
    }
    Some(out)
}

// ---------- رقم اللعبة من مجلدها ----------

/// ملفات فيها رقم اللعبة (حروف صغيرة).
const ID_FILES: &[&str] = &[
    "steam_appid.txt",
    "steam_emu.ini",
    "ali213.ini",
    "valve.ini",
    "steamconfig.ini",
    "hlm.ini",
    "ds.ini",
    "steam_api.ini",
    "cpy.ini",
    "coldclientloader.ini",
    "smartsteamemu.ini",
    "coldapi.ini",
    "cream_api.ini",
    "3dmgame.ini",
];

/// رقم اللعبة من ملف ini (أي قسم، المفتاح AppId). دالة صافية.
pub fn appid_from_ini(text: &str) -> Option<String> {
    ini_sections(text).into_iter().flat_map(|(_, kv)| kv).find_map(|(k, v)| {
        let v = v.trim().trim_matches('"');
        (k.eq_ignore_ascii_case("appid") && !v.is_empty() && v.len() <= 10 && v.chars().all(|c| c.is_ascii_digit())).then(|| v.to_string())
    })
}

fn appid_from_txt(text: &str) -> Option<String> {
    let v = text.trim().trim_start_matches('\u{feff}').lines().next()?.trim();
    (!v.is_empty() && v.len() <= 10 && v.chars().all(|c| c.is_ascii_digit())).then(|| v.to_string())
}

/// يدور رقم اللعبة في مجلدها (لين 3 مستويات تحت). الأولوية: `steam_settings\steam_appid.txt`، بعدها
/// الباقي. 480 (لعبة Spacewar التجريبية) آخر خيار، لأن بعض النسخ تحطه رقم وهمي. يوقف بعد 3000 ملف.
pub fn app_id_in(dir: &Path) -> Option<String> {
    let mut stack = vec![(dir.to_path_buf(), 0u8)];
    let mut budget = 3000usize;
    let mut best: Option<(u8, String)> = None;
    while let Some((folder, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            if budget == 0 {
                return best.map(|(_, id)| id);
            }
            budget -= 1;
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                if depth < 3 {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !ID_FILES.contains(&name.as_str()) || entry.metadata().is_ok_and(|m| m.len() > 64 * 1024) {
                continue;
            }
            let Some(text) = read_text(&path) else { continue };
            let id = if name.ends_with(".txt") { appid_from_txt(&text) } else { appid_from_ini(&text) };
            let Some(id) = id else { continue };
            let in_settings = folder.file_name().is_some_and(|f| f.eq_ignore_ascii_case("steam_settings"));
            let rank = if id == "480" { 0 } else if in_settings { 2 } else { 1 };
            if best.as_ref().is_none_or(|(r, _)| rank > *r) {
                best = Some((rank, id));
            }
            if rank == 2 {
                return best.map(|(_, id)| id);
            }
        }
    }
    best.map(|(_, id)| id)
}

/// مجلد كل لعبة عرفنا رقمها (عشان ملفاتها الداخلية وأسماء الإنجازات من `steam_settings`).
static DIRS: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());
/// مجلد التثبيت -> رقم اللعبة (ندور مرة وحدة بس لكل مجلد).
static IDS: Mutex<BTreeMap<String, Option<String>>> = Mutex::new(BTreeMap::new());

fn folder_of(install_path: &str) -> PathBuf {
    let dir = PathBuf::from(install_path);
    // اللعبة المضافة بيدها مسارها ملف exe: ندور في مجلده
    if dir.is_file() { dir.parent().map(Path::to_path_buf).unwrap_or(dir) } else { dir }
}

/// رقم لعبة Steam للعبة من مجلدها (مع حفظ النتيجة).
pub fn app_id_for(install_path: &str) -> Option<String> {
    if let Some(known) = IDS.lock().ok().and_then(|m| m.get(install_path).cloned()) {
        return known;
    }
    let dir = folder_of(install_path);
    let id = app_id_in(&dir);
    if let Ok(mut m) = IDS.lock() {
        m.insert(install_path.to_string(), id.clone());
    }
    if let (Some(id), Ok(mut d)) = (&id, DIRS.lock()) {
        d.insert(id.clone(), dir);
    }
    id
}

/// اسم اللعبة -> رقمها في Steam (ينحفظ، عشان ما نسأل Steam كل مرة).
const NAME_IDS: &str = "local-ach-ids.json";
static BY_NAME: Mutex<Option<BTreeMap<String, Option<String>>>> = Mutex::new(None);

fn id_by_name(http: &dyn Http, name: &str) -> Option<String> {
    let key = name.trim().to_lowercase();
    let mut guard = BY_NAME.lock().ok()?;
    let map = guard.get_or_insert_with(|| util::read_json(NAME_IDS).unwrap_or_default());
    if let Some(known) = map.get(&key) {
        return known.clone();
    }
    // ما وصلنا لـ Steam: ما نحفظ شي، نجرب المرة الجاية
    let found = crate::details::steam_id_by_name(http, name).ok()?;
    map.insert(key, found.clone());
    let _ = util::write_json(NAME_IDS, &*map);
    found
}

/// رقم Steam للعبة (أي لعبة، من أي مكان): من مجلدها، وإلا من اسمها لو لها ملف إنجازات على الجهاز.
pub fn app_id_for_game(http: &dyn Http, game: &crate::game::Game) -> Option<String> {
    if let Some(id) = game.install_path.as_deref().and_then(app_id_for) {
        return Some(id);
    }
    let id = id_by_name(http, &game.name)?;
    if let (Some(path), Ok(mut d)) = (game.install_path.as_deref(), DIRS.lock()) {
        d.entry(id.clone()).or_insert_with(|| folder_of(path));
    }
    marker(&id)?;
    Some(id)
}

// ---------- أسماء الإنجازات ----------

const SCHEMA_CACHE: &str = "achievement-schema.json";
const SCHEMA_AGE: u64 = 30 * 24 * 3600;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// رد `ISteamUserStats/GetSchemaForGame`. دالة صافية.
pub fn parse_web_schema(body: &str) -> Vec<Achievement> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let Some(list) = value["game"]["availableGameStats"]["achievements"].as_array() else { return Vec::new() };
    list.iter()
        .filter_map(|a| {
            Some(Achievement {
                api: a["name"].as_str()?.to_string(),
                name: a["displayName"].as_str().unwrap_or_default().to_string(),
                desc: a["description"].as_str().unwrap_or_default().to_string(),
                icon: a["icon"].as_str().filter(|s| !s.is_empty()).map(String::from),
                icon_gray: a["icongray"].as_str().filter(|s| !s.is_empty()).map(String::from),
                hidden: truthy(&a["hidden"]),
                ..Default::default()
            })
        })
        .collect()
}

/// `steam_settings\achievements.json` (اللي يجي مع Goldberg). دالة صافية.
pub fn parse_settings_schema(text: &str, arabic: bool) -> Vec<Achievement> {
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
    let pick = |v: &serde_json::Value| -> String {
        match v {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Object(m) => (if arabic { m.get("arabic") } else { None })
                .or_else(|| m.get("english"))
                .or_else(|| m.values().next())
                .and_then(|x| x.as_str())
                .unwrap_or_default()
                .to_string(),
            _ => String::new(),
        }
    };
    value
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    Some(Achievement {
                        api: a["name"].as_str()?.to_string(),
                        name: pick(&a["displayName"]),
                        desc: pick(&a["description"]),
                        hidden: truthy(&a["hidden"]),
                        ..Default::default()
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// الأسماء من Steam Web API بمفاتيحك (تنحفظ شهر). المفتاح ما ينكتب في أي ملف.
fn web_schema(http: &dyn Http, app_id: &str, arabic: bool) -> Vec<Achievement> {
    let lang = if arabic { "arabic" } else { "english" };
    let key = format!("{app_id}:{lang}");
    let mut cache: BTreeMap<String, (u64, Vec<Achievement>)> = util::read_json(SCHEMA_CACHE).unwrap_or_default();
    if let Some((at, list)) = cache.get(&key)
        && now().saturating_sub(*at) < SCHEMA_AGE {
            return list.clone();
        }
    for k in crate::steam_api::keys() {
        let url = format!("https://api.steampowered.com/ISteamUserStats/GetSchemaForGame/v2/?key={k}&appid={app_id}&l={lang}");
        let Ok(body) = http.get(&url, &[("User-Agent", "MESH-Launcher/0.1")]) else { continue };
        let list = parse_web_schema(&body);
        cache.insert(key, (now(), list.clone()));
        let _ = util::write_json(SCHEMA_CACHE, &cache);
        return list;
    }
    cache.get(&key).map(|(_, l)| l.clone()).unwrap_or_default()
}

fn settings_schema(app_id: &str, arabic: bool) -> Vec<Achievement> {
    let Some(dir) = DIRS.lock().ok().and_then(|d| d.get(app_id).cloned()) else { return Vec::new() };
    // steam_settings جنب steam_api.dll، ممكن يكون مستوى أو مستويين تحت
    let mut stack = vec![(dir, 0u8)];
    while let Some((folder, depth)) = stack.pop() {
        let file = folder.join("steam_settings").join("achievements.json");
        if let Some(text) = read_text(&file) {
            return parse_settings_schema(&text, arabic);
        }
        if depth < 2 {
            for e in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) {
                    stack.push((e.path(), depth + 1));
                }
            }
        }
    }
    Vec::new()
}

/// اسم مقروء من الاسم الداخلي لو ما لقينا الأسماء: "ACH_FIRST_BLOOD" -> "First Blood". دالة صافية.
pub fn pretty(api: &str) -> String {
    let trimmed = api.trim_start_matches("NEW_ACHIEVEMENT_").trim_start_matches("ACHIEVEMENT_").trim_start_matches("ACH_");
    trimmed
        .split(['_', '-', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let lower = w.to_lowercase();
            let mut c = lower.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// يحط وش انفتح على قائمة الأسماء (بدون فرق بين الحروف الكبيرة والصغيرة، والمشفّر بـ CRC32 ينحل
/// من القائمة). اللي مفتوح ومو في القائمة ينضاف باسمه الداخلي. دالة صافية.
pub fn merge(mut list: Vec<Achievement>, unlocked: &Unlocked) -> Vec<Achievement> {
    for a in list.iter_mut() {
        a.unlocked = false;
        a.at = None;
    }
    let by_name: BTreeMap<String, usize> = list.iter().enumerate().map(|(i, a)| (a.api.to_lowercase(), i)).collect();
    let by_crc: BTreeMap<u32, usize> = list.iter().enumerate().map(|(i, a)| (crc32(a.api.as_bytes()), i)).collect();
    let mut extra = Vec::new();
    for (api, at) in unlocked {
        let index = match api.strip_prefix(CRC_PREFIX) {
            Some(hex) => match u32::from_str_radix(hex, 16).ok().and_then(|c| by_crc.get(&c)) {
                Some(i) => Some(*i),
                None => continue, // اسم مشفّر وما نعرف أصله
            },
            None => by_name.get(&api.to_lowercase()).copied(),
        };
        match index {
            Some(i) => {
                list[i].unlocked = true;
                list[i].at = list[i].at.or(*at);
            }
            None => extra.push(Achievement { api: api.clone(), name: pretty(api), unlocked: true, at: *at, ..Default::default() }),
        }
    }
    list.extend(extra);
    list
}

/// إنجازات لعبة من ملفات الجهاز. None = ما لقينا لها ولا ملف ولا أسماء.
pub fn for_app(http: &dyn Http, app_id: &str, arabic: bool) -> Option<Achievements> {
    let open = unlocked(app_id).unwrap_or_default();
    let mut names = achievements::schema_only(app_id, arabic);
    if names.is_empty() {
        names = web_schema(http, app_id, arabic);
    }
    if names.is_empty() {
        names = settings_schema(app_id, arabic);
    }
    let mut list = merge(names, &open);
    if list.is_empty() {
        return None;
    }
    let percent = achievements::percentages(http, app_id);
    for a in list.iter_mut() {
        a.percent = percent.get(&a.api).copied();
    }
    Some(Achievements {
        total: list.len(),
        unlocked: list.iter().filter(|a| a.unlocked).count(),
        account: None,
        list,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_goldberg_json() {
        let text = r#"{"ACH_WIN":{"earned":true,"earned_time":1700000000},"ACH_LOSE":{"earned":false,"earned_time":0},"ACH_X":{"earned":true,"earned_time":0}}"#;
        let u = parse_json(text);
        assert_eq!(u.get("ACH_WIN"), Some(&Some(1700000000)));
        assert_eq!(u.get("ACH_X"), Some(&None));
        assert!(!u.contains_key("ACH_LOSE"));
        // شكل القائمة
        let list = parse_json(r#"[{"name":"ACH_A","earned":true,"earned_time":5}]"#);
        assert_eq!(list.get("ACH_A"), Some(&Some(5)));
        assert!(parse_json("not json").is_empty());
    }

    #[test]
    fn reads_codex_onlinefix_ali_cream_ini() {
        let codex = "[Steam]\nAppId=123\n\n[NEW_ACHIEVEMENT_1_1]\nAchieved=1\nCurProgress=0\nMaxProgress=0\nUnlockTime=1526071671\n[ACH_LOSE]\nAchieved=0\nUnlockTime=0\n[GEARS]\nAchieved=0\nCurProgress=5\nMaxProgress=5\nUnlockTime=0\n[SteamAchievements]\n00000=NEW_ACHIEVEMENT_1_1\nCount=1\n";
        let u = parse_ini(codex);
        assert_eq!(u.len(), 2);
        assert_eq!(u.get("NEW_ACHIEVEMENT_1_1"), Some(&Some(1526071671)));
        assert_eq!(u.get("GEARS"), Some(&None));
        let onlinefix = parse_ini("[ACH_A]\nachieved=true\ntimestamp=1700000000\n[ACH_B]\nAchieved=true\nTimeUnlocked=1700000500\n");
        assert_eq!(onlinefix.get("ACH_A"), Some(&Some(1700000000)));
        assert_eq!(onlinefix.get("ACH_B"), Some(&Some(1700000500)));
        let ali = parse_ini("[Steam]\nx=1\n[ACH_A]\nHaveAchieved=1\nHaveAchievedTime=1700000000\n[ACH_B]\nHaveAchieved=0\nHaveAchievedTime=0000000000\n");
        assert_eq!(ali.len(), 1);
        assert_eq!(ali.get("ACH_A"), Some(&Some(1700000000)));
        // CreamAPI: الوقت أحياناً 7 أرقام
        let cream = parse_ini("[ACH_A]\nachieved=true\nunlocktime=1583500\n");
        assert_eq!(cream.get("ACH_A"), Some(&Some(1583500000)));
    }

    #[test]
    fn reads_rld_and_3dm_hex() {
        assert_eq!(hex_le_u32("0100000001"), Some(1));
        assert_eq!(hex_le_u32("00655465"), Some(0x6554_6500));
        let rld = parse_ini("[Steam]\nAppId=1\n[ACH_A]\nState = 0100000001\nCurProgress = 0000000000\nMaxProgress = 0000000000\nTime = 0065546512\n[ACH_B]\nState = 0000000000\nTime = 0000000000\n");
        assert_eq!(rld.len(), 1);
        assert_eq!(rld.get("ACH_A"), Some(&Some(0x6554_6500)));
        let three = parse_ini("[State]\nACH_A=0101\nACH_B=0000\n[Time]\nACH_A=00655465\nACH_B=00000000\n");
        assert_eq!(three.len(), 1);
        assert_eq!(three.get("ACH_A"), Some(&Some(0x6554_6500)));
    }

    #[test]
    fn reads_skidrow_hoodlum_coldapi_razor() {
        let dual = parse_ini("[Achievements]\nACH_A=1\nACH_B=0\n[AchievementsUnlockTimes]\nACH_A=1700000000\n");
        assert_eq!(dual.len(), 1);
        assert_eq!(dual.get("ACH_A"), Some(&Some(1700000000)));
        let at = parse_ini("[Achievements]\nACH_A=1@0@1700000000\nACH_B=0@0@0\n");
        assert_eq!(at.get("ACH_A"), Some(&Some(1700000000)));
        assert_eq!(at.len(), 1);
        let old = parse_ini("[ACHIEVE_DATA]\nACH_A=1\nACH_B=0\n");
        assert_eq!(old.get("ACH_A"), Some(&None));
        let cold = parse_ini("[ACHIEVEMENTS]\nACH_A = {unlocked = true, time = 1700000000}\nACH_B = {unlocked = false, time = 0}\n");
        assert_eq!(cold.len(), 1);
        assert_eq!(cold.get("ACH_A"), Some(&Some(1700000000)));
        let razor = parse_lines("ACH_A 1 1700000000\nACH_B 0 0\n");
        assert_eq!(razor.len(), 1);
        assert_eq!(razor.get("ACH_A"), Some(&Some(1700000000)));
    }

    #[test]
    fn reads_sse_by_crc() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let mut bytes = 2u32.to_le_bytes().to_vec();
        for (name, time, value) in [("ACH_WIN", 1_700_000_000u32, 1u32), ("ACH_LOSE", 0, 0)] {
            let mut rec = [0u8; 24];
            rec[0..4].copy_from_slice(&crc32(name.as_bytes()).to_le_bytes());
            rec[8..12].copy_from_slice(&time.to_le_bytes());
            rec[20..24].copy_from_slice(&value.to_le_bytes());
            bytes.extend(rec);
        }
        let u = parse_sse(&bytes);
        assert_eq!(u.len(), 1);
        let list = vec![
            Achievement { api: "ACH_WIN".into(), name: "Winner".into(), ..Default::default() },
            Achievement { api: "ACH_LOSE".into(), ..Default::default() },
        ];
        let m = merge(list, &u);
        assert!(m[0].unlocked && m[0].at == Some(1_700_000_000));
        assert!(!m[1].unlocked);
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn finds_app_id_text() {
        assert_eq!(appid_from_txt("570\r\n").as_deref(), Some("570"));
        assert_eq!(appid_from_txt("abc"), None);
        assert_eq!(appid_from_ini("[Settings]\nAppId = 1245620\n").as_deref(), Some("1245620"));
        assert_eq!(appid_from_ini("[steam]\nappid = 730\n").as_deref(), Some("730"));
        assert_eq!(appid_from_ini("[Settings]\nAppId=\n"), None);
        assert_eq!(parse_time("0000000000"), None);
        assert_eq!(parse_time("1700000000123"), Some(1700000000));
    }

    #[test]
    fn reads_both_schemas() {
        let web = r#"{"game":{"availableGameStats":{"achievements":[{"name":"ACH_WIN","displayName":"Winner","description":"Win","hidden":0,"icon":"https://x/a.jpg","icongray":"https://x/b.jpg"}]}}}"#;
        let w = parse_web_schema(web);
        assert_eq!(w[0].name, "Winner");
        assert_eq!(w[0].icon.as_deref(), Some("https://x/a.jpg"));
        let local = r#"[{"name":"ACH_WIN","displayName":{"english":"Winner","arabic":"فائز"},"description":"Win","hidden":"1"}]"#;
        let l = parse_settings_schema(local, true);
        assert_eq!(l[0].name, "فائز");
        assert!(l[0].hidden);
    }

    #[test]
    fn reads_real_folders() {
        let root = std::env::temp_dir().join(format!("mesh-local-ach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Goldberg في AppData، و CODEX في Public (UTF-16)، و RLD! تحت اسم لاعب في ProgramData
        let gold = root.join("appdata").join("Goldberg SteamEmu Saves").join("480");
        std::fs::create_dir_all(&gold).unwrap();
        std::fs::write(gold.join("achievements.json"), r#"{"ACH_WIN_ONE_GAME":{"earned":true,"earned_time":1700000000}}"#).unwrap();
        let codex = root.join("public").join("Documents").join("Steam").join("CODEX").join("480");
        std::fs::create_dir_all(&codex).unwrap();
        let ini = "[ACH_TRAVEL_FAR_ACCUM]\r\nAchieved=1\r\nUnlockTime=1700000100\r\n";
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(ini.encode_utf16().flat_map(|u| u.to_le_bytes()));
        std::fs::write(codex.join("achievements.ini"), bytes).unwrap();
        let rld = root.join("programdata").join("Steam").join("Player").join("480").join("stats");
        std::fs::create_dir_all(&rld).unwrap();
        std::fs::write(rld.join("achievements.ini"), "[ACH_WIN_100_GAMES]\nState = 0100000001\nTime = 0065546512\n").unwrap();
        let base = |b: Base| match b {
            Base::AppData => Some(root.join("appdata")),
            Base::Public => Some(root.join("public")),
            Base::ProgramData => Some(root.join("programdata")),
            _ => None,
        };
        let found = files_with("480", base);
        assert_eq!(found.len(), 3);
        let mut u = Unlocked::new();
        for (p, _) in &found {
            u.extend(parse_file(p));
        }
        assert_eq!(u.get("ACH_WIN_ONE_GAME"), Some(&Some(1700000000)));
        assert_eq!(u.get("ACH_TRAVEL_FAR_ACCUM"), Some(&Some(1700000100)));
        assert_eq!(u.get("ACH_WIN_100_GAMES"), Some(&Some(0x6554_6500)));
        assert!(files_with("999", base).is_empty());

        // رقم اللعبة: steam_settings أول، و 480 الوهمي آخر خيار
        let game = root.join("My Game");
        std::fs::create_dir_all(game.join("bin").join("steam_settings")).unwrap();
        std::fs::write(game.join("bin").join("steam_appid.txt"), "480\n").unwrap();
        std::fs::write(game.join("bin").join("steam_settings").join("steam_appid.txt"), "1245620\n").unwrap();
        assert_eq!(app_id_in(&game).as_deref(), Some("1245620"));
        let other = root.join("Other Game");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("steam_appid.txt"), "480\n").unwrap();
        std::fs::write(other.join("steam_emu.ini"), "[Settings]\nAppId=730\n").unwrap();
        // ملف ini عادي للعبة ما ينحسب
        std::fs::write(other.join("graphics.ini"), "[Settings]\nAppId=1\n").unwrap();
        assert_eq!(app_id_in(&other).as_deref(), Some("730"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn merges_case_insensitive_and_names_unknown() {
        let list = vec![Achievement { api: "ACH_WIN".into(), name: "Winner".into(), ..Default::default() }];
        let mut open = Unlocked::new();
        open.insert("ach_win".into(), Some(5));
        open.insert("ACH_FIRST_BLOOD".into(), None);
        let m = merge(list, &open);
        assert!(m[0].unlocked && m[0].at == Some(5));
        assert_eq!(m.len(), 2);
        assert_eq!(m[1].name, "First Blood");
        assert_eq!(pretty("NEW_ACHIEVEMENT_1_2"), "1 2");
    }
}
