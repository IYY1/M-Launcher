//! متاجر الألعاب على ويندوز (بالإضافة إلى Steam و Epic و GOG):
//! - **Ubisoft Connect:** `HKLM\SOFTWARE\Ubisoft\Launcher\Installs\<id>`، والتشغيل `uplay://launch/<id>`.
//! - **EA App:** مداخل «إزالة البرامج» اللي مجلدها فيه `__Installer\installerdata.xml`، والتشغيل `origin2://game/launch?offerIds=...`.
//! - **Xbox / Game Pass:** `<قرص>\XboxGames\<اللعبة>\Content\MicrosoftGame.config` (وملفات الحزم المثبتة)
//!   مع قراءة `StoreId` (لجلب الغلاف والمعلومات من متجر Microsoft) والشعار المحلي كبديل فوري.
//! - **Battle.net:** مداخل «إزالة البرامج» لـ Blizzard/Activision + ملف `C:\ProgramData\Battle.net\Agent\product.db`
//!   والتشغيل عبر `Battle.net.exe --exec="launch <CODE>"` أو `battlenet://<CODE>`.
//! - **Riot Client:** `C:\ProgramData\Riot Games\RiotClientInstalls.json` وملفات `Metadata\*\*.product_settings.yaml`
//!   + مداخل «إزالة البرامج»، والتشغيل عبر `RiotClientServices.exe --launch-product=<id> --launch-patchline=<line>`.
//! - **Rockstar Games Launcher:** مفاتيح `HKLM\SOFTWARE\Rockstar Games\*` ومداخل «إزالة البرامج»،
//!   والتشغيل عبر `Launcher.exe -launchTitleInFolder <المجلد>`.
//! - **Amazon Games & itch.io:** مداخل «إزالة البرامج» وروابط التشغيل الرسمية.

use crate::game::{Game, LaunchTarget, TimeToBeat};
use crate::util;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

const XBOX_STORE_IDS_FILE: &str = "xbox-store-ids.json";

fn game(id: String, name: String, platform: &str, platform_id: String, dir: &Path, launch: LaunchTarget) -> Game {
    Game {
        id,
        name,
        platform: platform.into(),
        platform_id,
        install_path: Some(dir.to_string_lossy().into_owned()),
        installed: dir.is_dir(),
        cover_path: None,
        cover_fallback: None,
        alternatives: Vec::new(),
        launch: Some(launch),
        time_to_beat: TimeToBeat::default(),
        last_played: None,
        ownership: None,
        owner: None,
    }
}

fn folder_name(dir: &Path) -> Option<String> {
    dir.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty())
}

/// ينظّف اللواحق اللي تضيفها بعض المتاجر (خصوصاً Xbox/Microsoft Store) على اسم اللعبة
/// مثل `"Cooking Simulator Windows"` -> `"Cooking Simulator"` عشان تنلقط صورتها ومعلوماتها صح. دالة صافية.
pub fn clean_store_title(name: &str) -> String {
    let mut s = name.trim().to_string();
    loop {
        let lower = s.to_lowercase();
        let suffixes = [
            " for windows 10",
            " for windows 11",
            " for windows",
            " - windows 10 edition",
            " - windows edition",
            " - windows 10",
            " - windows",
            " (windows 10)",
            " (windows)",
            " windows 10 edition",
            " windows edition",
            " windows 10",
            " windows",
            " (pc)",
            " - pc",
            " pc edition",
        ];
        let mut stripped = false;
        for suf in suffixes {
            if lower.ends_with(suf) && s.len() > suf.len() + 2 {
                let keep = s.len() - suf.len();
                s = s[..keep].trim_end_matches([' ', '-', ':', '–', '—']).trim().to_string();
                stripped = true;
                break;
            }
        }
        if !stripped {
            break;
        }
    }
    s
}

// ───────────────────────────── Ubisoft ─────────────────────────────

/// `D:/Games/Far Cry 5/` -> `D:\Games\Far Cry 5`
pub fn ubisoft_dir(raw: &str) -> PathBuf {
    PathBuf::from(raw.replace('/', "\\").trim_end_matches('\\'))
}

pub fn ubisoft() -> Vec<Game> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut games: Vec<Game> = Vec::new();
    for root in [r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs", r"SOFTWARE\Ubisoft\Launcher\Installs"] {
        let Ok(key) = hklm.open_subkey(root) else { continue };
        for id in key.enum_keys().flatten() {
            if games.iter().any(|g| g.platform_id == id) {
                continue;
            }
            let Some(raw) = key.open_subkey(&id).ok().and_then(|k| k.get_value::<String, _>("InstallDir").ok()) else {
                continue;
            };
            let dir = ubisoft_dir(&raw);
            // الاسم من مدخل «إزالة البرامج» إذا موجود، وإلا من اسم المجلد (مثل Playnite).
            let name = uninstall_name(&format!("Uplay Install {id}")).or_else(|| folder_name(&dir));
            let Some(name) = name else { continue };
            games.push(game(
                format!("ubisoft:{id}"),
                name,
                "ubisoft",
                id.clone(),
                &dir,
                LaunchTarget::uri(format!("uplay://launch/{id}")),
            ));
        }
    }
    games
}

const UNINSTALL: [&str; 2] = [
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
];

fn uninstall_name(key: &str) -> Option<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    UNINSTALL
        .iter()
        .find_map(|root| hklm.open_subkey(format!(r"{root}\{key}")).ok()?.get_value::<String, _>("DisplayName").ok())
        .filter(|n| !n.is_empty())
}

// ───────────────────────────── EA ─────────────────────────────

/// قيمة أول وسم بهالاسم (مع خصائص أو بدون). نقرا XML بسيط بدون مكتبة.
fn tag_values<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut rest = xml;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start + open.len()..];
        // `<contentIDs>` مو `<contentID>`.
        if !after.starts_with(['>', ' ', '\t', '\r', '\n']) {
            rest = after;
            continue;
        }
        let Some(gt) = after.find('>') else { break };
        let body = &after[gt + 1..];
        let Some(end) = body.find(&close) else { break };
        out.push(body[..end].trim());
        rest = &body[end..];
    }
    out
}

/// (الاسم، معرّفات المحتوى) من `installerdata.xml`. يدعم الصيغة الجديدة (`DiPManifest` و `gameTitle`)
/// والقديمة (`title`).
pub fn parse_installer_data(xml: &str) -> (Option<String>, Vec<String>) {
    let ids: Vec<String> = tag_values(xml, "contentID").into_iter().filter(|s| !s.is_empty()).map(String::from).collect();
    let english = xml
        .split("<gameTitle")
        .skip(1)
        .find(|part| part.trim_start().starts_with("locale=\"en_US\""))
        .and_then(|part| Some(part[part.find('>')? + 1..part.find("</gameTitle>")?].trim().to_string()));
    let title = english
        .or_else(|| tag_values(xml, "gameTitle").first().map(|s| s.to_string()))
        .or_else(|| tag_values(xml, "title").first().map(|s| s.to_string()))
        .filter(|t| !t.is_empty());
    (title, ids)
}

pub fn ea() -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let root_key = RegKey::predef(hive);
        for root in UNINSTALL {
            let Ok(key) = root_key.open_subkey(root) else { continue };
            for sub in key.enum_keys().flatten() {
                let Ok(entry) = key.open_subkey(&sub) else { continue };
                let Ok(location) = entry.get_value::<String, _>("InstallLocation") else { continue };
                let dir = PathBuf::from(location.trim().trim_matches('"').trim_end_matches('\\'));
                // ألعاب EA اللي في Steam يشغلها Steam، فنخليها له.
                if dir.to_string_lossy().to_lowercase().contains("steamapps") {
                    continue;
                }
                let Ok(xml) = std::fs::read_to_string(dir.join("__Installer").join("installerdata.xml")) else {
                    continue;
                };
                let (title, ids) = parse_installer_data(&xml);
                let Some(first) = ids.first().cloned() else { continue };
                if games.iter().any(|g| g.platform_id == first) {
                    continue;
                }
                let display = entry.get_value::<String, _>("DisplayName").ok().filter(|n| !n.is_empty());
                let Some(name) = display.or(title).or_else(|| folder_name(&dir)) else { continue };
                games.push(game(
                    format!("ea:{first}"),
                    name,
                    "ea",
                    first,
                    &dir,
                    LaunchTarget::uri(format!("origin2://game/launch?offerIds={}", ids.join(","))),
                ));
            }
        }
    }
    games
}

// ───────────────────────────── Xbox / Microsoft Store ─────────────────────────────

/// اللي نحتاجه من `MicrosoftGame.config`.
#[derive(Debug, PartialEq)]
pub struct XboxConfig {
    /// اسم الحزمة (Identity Name).
    pub package: String,
    pub name: Option<String>,
    /// معرّف التطبيق اللي نشغله (أول Executable).
    pub app_id: String,
    /// معرّف المتجر الرسمي في Microsoft Store (12 حرفاً/رقماً، مثل `9PGW18NPBZV5`) لجلب الغلاف والمعلومات.
    pub store_id: Option<String>,
    /// مسار الشعار المحلي داخل مجلد `Content` (احتياطي لو ما فيه إنترنت).
    pub logo: Option<String>,
}

/// قيمة خاصية في أول وسم بهالاسم: `<Identity Name="X" .../>` -> X.
fn attr(xml: &str, tag: &str, name: &str) -> Option<String> {
    let start = xml.find(&format!("<{tag} "))?;
    let element = &xml[start..start + xml[start..].find('>')?];
    let key = format!("{name}=\"");
    let at = element.find(&key)? + key.len();
    let value = &element[at..at + element[at..].find('"')?];
    Some(value.to_string()).filter(|v| !v.is_empty())
}

pub fn parse_microsoft_game_config(xml: &str) -> Option<XboxConfig> {
    let package = attr(xml, "Identity", "Name")?;
    let app_id = attr(xml, "Executable", "Id").unwrap_or_else(|| "Game".into());
    // «ms-resource:» يعني الاسم في ملف ترجمة، فما نقدر نقراه هنا.
    let name = attr(xml, "ShellVisuals", "DefaultDisplayName").filter(|n| !n.starts_with("ms-resource:"));
    let store_id = tag_values(xml, "StoreId")
        .into_iter()
        .find(|s| s.len() >= 10 && s.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(|s| s.to_uppercase());
    let logo = attr(xml, "ShellVisuals", "Square480x480Logo")
        .or_else(|| attr(xml, "ShellVisuals", "Square150x150Logo"))
        .or_else(|| attr(xml, "ShellVisuals", "StoreLogo"))
        .or_else(|| attr(xml, "ShellVisuals", "SplashScreenImage"));
    Some(XboxConfig {
        package,
        name,
        app_id,
        store_id,
        logo,
    })
}

/// مجلدات الألعاب من ملف `.GamingRoot`: 8 بايت رأس، ثم مسارات UTF-16 تنتهي بصفر.
pub fn parse_gaming_root(bytes: &[u8]) -> Vec<String> {
    if bytes.len() <= 8 || &bytes[..4] != b"RGBX" {
        return Vec::new();
    }
    let units: Vec<u16> = bytes[8..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    units
        .split(|u| *u == 0)
        .filter_map(|s| String::from_utf16(s).ok())
        .map(|s| s.trim().trim_matches('\\').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// `Name_1.0.0.0_x64__8wekyb3d8bbwe` -> `Name_8wekyb3d8bbwe` لو يبدأ باسم الحزمة.
pub fn family_name(full_name: &str, package: &str) -> Option<String> {
    let rest = full_name.strip_prefix(package)?.strip_prefix('_')?;
    let publisher = rest.rsplit("__").next().filter(|p| !p.is_empty() && *p != rest)?;
    Some(format!("{package}_{publisher}"))
}

fn package_family(package: &str) -> Option<String> {
    let repo = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages")
        .ok()?;
    repo.enum_keys().flatten().find_map(|full| family_name(&full, package))
}

/// معرّف Microsoft Store (`StoreId`) المحفوظ للعبة Xbox (إن وُجد).
pub fn xbox_store_id(game_id: &str) -> Option<String> {
    let map: BTreeMap<String, String> = util::read_json(XBOX_STORE_IDS_FILE).unwrap_or_default();
    map.get(game_id).cloned()
}

/// كل معرّفات Microsoft Store المحفوظة لألعاب Xbox.
pub fn xbox_store_ids() -> BTreeMap<String, String> {
    util::read_json(XBOX_STORE_IDS_FILE).unwrap_or_default()
}

fn xbox_from_content(content: &Path, fallback_folder: &Path, store_ids: &mut BTreeMap<String, String>) -> Option<Game> {
    let xml = std::fs::read_to_string(content.join("MicrosoftGame.config")).ok()?;
    let config = parse_microsoft_game_config(&xml)?;
    // بدون اسم العائلة ما نقدر نشغلها (يعني ويندوز ما سجّلها لهالمستخدم).
    let family = package_family(&config.package)?;
    let raw_name = config.name.clone().or_else(|| folder_name(fallback_folder))?;
    let name = clean_store_title(&raw_name);
    let id = format!("xbox:{}", config.package);
    if let Some(sid) = config.store_id {
        store_ids.insert(id.clone(), sid);
    }
    let mut g = game(
        id,
        name,
        "xbox",
        config.package.clone(),
        content,
        LaunchTarget::shell(format!(r"shell:AppsFolder\{family}!{}", config.app_id)),
    );
    if let Some(logo_rel) = config.logo {
        let logo_path = content.join(logo_rel.replace('/', "\\"));
        if logo_path.is_file() {
            g.cover_fallback = Some(logo_path.to_string_lossy().into_owned());
        }
    }
    Some(g)
}

pub fn xbox() -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    let mut store_ids: BTreeMap<String, String> = util::read_json(XBOX_STORE_IDS_FILE).unwrap_or_default();
    let before = store_ids.clone();

    // 1. مجلدات `.GamingRoot` (مثل `C:\XboxGames`, `D:\XboxGames`)
    for letter in 'C'..='Z' {
        let drive = PathBuf::from(format!("{letter}:\\"));
        let Ok(bytes) = std::fs::read(drive.join(".GamingRoot")) else { continue };
        let mut folders = parse_gaming_root(&bytes);
        if folders.is_empty() {
            folders.push("XboxGames".into());
        }
        for folder in folders {
            let Ok(entries) = std::fs::read_dir(drive.join(&folder)) else { continue };
            for entry in entries.flatten() {
                let content = entry.path().join("Content");
                let Some(g) = xbox_from_content(&content, &entry.path(), &mut store_ids) else { continue };
                if !games.iter().any(|x| x.platform_id == g.platform_id) {
                    games.push(g);
                }
            }
        }
    }

    // 2. ألعاب Microsoft Store / Xbox GDK المثبتة برا مجلد XboxGames (إن أمكن قراءة مجلد الحزمة)
    if let Ok(repo) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages")
    {
        for full in repo.enum_keys().flatten() {
            let Ok(sub) = repo.open_subkey(&full) else { continue };
            let Ok(root_str) = sub.get_value::<String, _>("PackageRootFolder") else { continue };
            let root = PathBuf::from(root_str);
            if !root.join("MicrosoftGame.config").is_file() {
                continue;
            }
            let Some(g) = xbox_from_content(&root, &root, &mut store_ids) else { continue };
            if !games.iter().any(|x| x.platform_id == g.platform_id) {
                games.push(g);
            }
        }
    }

    if store_ids != before {
        let _ = util::write_json(XBOX_STORE_IDS_FILE, &store_ids);
    }
    games
}

// ───────────────────────────── Battle.net ─────────────────────────────

/// يحوّل معرّف Battle.net (`uid` أو `product_code`) إلى (كود التشغيل الرسمي، الاسم الافتراضي). دالة صافية.
pub fn battlenet_meta(uid: &str) -> Option<(&'static str, &'static str)> {
    let uid = uid.trim().to_ascii_lowercase();
    battlenet_code(&uid).or_else(|| {
        // `s2_engb` -> `s2`: بعض الألعاب القديمة تنحفظ مع لغتها
        let (base, locale) = uid.rsplit_once('_')?;
        (locale.len() == 4).then(|| battlenet_code(base))?
    })
}

fn battlenet_code(uid: &str) -> Option<(&'static str, &'static str)> {
    match uid {
        "wow" => Some(("WoW", "World of Warcraft")),
        "wow_classic" => Some(("WoWC", "World of Warcraft Classic")),
        "wow_classic_era" => Some(("WoWCE", "World of Warcraft Classic Era")),
        "prometheus" | "pro" => Some(("Pro", "Overwatch 2")),
        "fenris" | "fen" => Some(("Fen", "Diablo IV")),
        "diablo3" | "d3" => Some(("D3", "Diablo III")),
        "osi" | "d2r" => Some(("OSI", "Diablo II: Resurrected")),
        "anbs" => Some(("ANBS", "Diablo Immortal")),
        "hs_beta" | "wtcg" => Some(("WTCG", "Hearthstone")),
        "hero" | "heroes" => Some(("Hero", "Heroes of the Storm")),
        "s2" | "sc2" => Some(("S2", "StarCraft II")),
        "s1" => Some(("S1", "StarCraft: Remastered")),
        "w3" | "w3rt" => Some(("W3", "Warcraft III: Reforged")),
        "w1r" => Some(("W1R", "Warcraft: Remastered")),
        "w2r" => Some(("W2R", "Warcraft II: Remastered")),
        "gryphon" | "gry" => Some(("GRY", "Warcraft Rumble")),
        "rtro" => Some(("RTRO", "Blizzard Arcade Collection")),
        "odin" => Some(("ODIN", "Call of Duty: Modern Warfare")),
        "auks" => Some(("AUKS", "Call of Duty")),
        "pinta" | "pnta" => Some(("PNTA", "Call of Duty: Modern Warfare III")),
        "zeus" => Some(("ZEUS", "Call of Duty: Black Ops Cold War")),
        "fore" => Some(("FORE", "Call of Duty: Vanguard")),
        "lazarus" | "lazr" => Some(("LAZR", "Call of Duty: Modern Warfare 2 Campaign Remastered")),
        "viper" | "vipr" => Some(("VIPR", "Call of Duty: Black Ops 4")),
        "wlby" => Some(("WLBY", "Crash Bandicoot 4: It's About Time")),
        "aqua" => Some(("AQUA", "Avowed")),
        "arkansas" | "ark" => Some(("ARK", "The Outer Worlds 2")),
        "aris" => Some(("ARIS", "DOOM: The Dark Ages")),
        "scorpio" | "scor" => Some(("SCOR", "Sea of Thieves")),
        "libra" | "lbra" => Some(("LBRA", "Tony Hawk's Pro Skater 3 + 4")),
        _ => None,
    }
}

/// يستخرج `--uid=...` من سطر `UninstallString` حق Blizzard Uninstaller. دالة صافية.
pub fn parse_battlenet_uninstall_uid(uninstall_str: &str) -> Option<String> {
    let lower = uninstall_str.to_ascii_lowercase();
    if !lower.contains("blizzard uninstaller") && !lower.contains("battle.net") {
        return None;
    }
    let idx = lower.find("--uid=")?;
    let rest = &uninstall_str[idx + 6..];
    let uid: String = rest
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '"')
        .collect();
    if uid.is_empty() || uid.eq_ignore_ascii_case("battle.net") || uid.eq_ignore_ascii_case("agent") {
        return None;
    }
    Some(uid.to_ascii_lowercase())
}

/// عنصر واحد مقروء من `C:\ProgramData\Battle.net\Agent\product.db` (protobuf بسيط).
#[derive(Debug, PartialEq)]
pub struct BattleNetDbEntry {
    pub uid: String,
    pub product_code: String,
    pub install_path: String,
}

fn read_varint(bytes: &[u8], pos: &mut usize) -> Option<u64> {
    let mut val = 0u64;
    let mut shift = 0u32;
    while *pos < bytes.len() && shift < 64 {
        let b = bytes[*pos];
        *pos += 1;
        val |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Some(val);
        }
        shift += 7;
    }
    None
}

fn read_pb_field<'a>(bytes: &'a [u8], pos: &mut usize) -> Option<(u32, u8, &'a [u8])> {
    let tag = read_varint(bytes, pos)?;
    let field = (tag >> 3) as u32;
    let wire = (tag & 7) as u8;
    let len = match wire {
        0 => {
            let start = *pos;
            read_varint(bytes, pos)?;
            return Some((field, wire, &bytes[start..*pos]));
        }
        1 => 8,
        2 => usize::try_from(read_varint(bytes, pos)?).ok()?,
        5 => 4,
        _ => return None,
    };
    // Battle.net يكتب الملف وهو شغال: نصه ممكن ناقص، فالطول لازم يكون داخل الملف.
    let end = pos.checked_add(len).filter(|&end| end <= bytes.len())?;
    let slice = &bytes[*pos..end];
    *pos = end;
    Some((field, wire, slice))
}

/// يفك `product.db` حق Battle.net Agent بدون مكتبات خارجية. دالة صافية.
/// البنية القياسية:
/// Database { repeated ProductInstall product_install = 1; }
/// ProductInstall { string uid = 1; string product_code = 2; UserSettings settings = 3; }
/// UserSettings { string install_path = 1; }
pub fn parse_battlenet_product_db(bytes: &[u8]) -> Vec<BattleNetDbEntry> {
    let mut out = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let Some((field, wire, data)) = read_pb_field(bytes, &mut pos) else { break };
        if field != 1 || wire != 2 {
            continue;
        }
        let (mut uid, mut code, mut path) = (String::new(), String::new(), String::new());
        let mut p = 0;
        while p < data.len() {
            let Some((f, w, d)) = read_pb_field(data, &mut p) else { break };
            if w != 2 {
                continue;
            }
            match f {
                1 => uid = String::from_utf8_lossy(d).into_owned(),
                2 => code = String::from_utf8_lossy(d).into_owned(),
                3 => {
                    let mut sp = 0;
                    while sp < d.len() {
                        let Some((sf, sw, sd)) = read_pb_field(d, &mut sp) else { break };
                        if sf == 1 && sw == 2 {
                            path = String::from_utf8_lossy(sd).into_owned();
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
        let key = if !uid.is_empty() { uid.to_ascii_lowercase() } else { code.to_ascii_lowercase() };
        if key.is_empty() || key == "battle.net" || key == "agent" || key == "bna" || path.is_empty() {
            continue;
        }
        out.push(BattleNetDbEntry {
            uid: key,
            product_code: code.to_ascii_lowercase(),
            install_path: path.replace('/', "\\").trim_end_matches('\\').to_string(),
        });
    }
    out
}

fn battlenet_exe() -> Option<PathBuf> {
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let root_key = RegKey::predef(hive);
        for sub in [
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Battle.net",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Battle.net",
        ] {
            if let Ok(k) = root_key.open_subkey(sub)
                && let Ok(dir) = k.get_value::<String, _>("InstallLocation") {
                    let exe = PathBuf::from(dir.trim().trim_matches('"')).join("Battle.net.exe");
                    if exe.is_file() {
                        return Some(exe);
                    }
                }
        }
    }
    let default = PathBuf::from(r"C:\Program Files (x86)\Battle.net\Battle.net.exe");
    default.is_file().then_some(default)
}

fn battlenet_launch(code: &str, client: Option<&Path>) -> LaunchTarget {
    if let Some(exe) = client {
        LaunchTarget::exe_args(exe, vec![format!("--exec=launch {code}")])
    } else {
        LaunchTarget::uri(format!("battlenet://{code}"))
    }
}

pub fn battlenet() -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    let client = battlenet_exe();

    // 1. مداخل «إزالة البرامج» (فيها الاسم الظاهر + مسار التثبيت + --uid)
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let root_key = RegKey::predef(hive);
        for root in UNINSTALL {
            let Ok(key) = root_key.open_subkey(root) else { continue };
            for sub in key.enum_keys().flatten() {
                let Ok(entry) = key.open_subkey(&sub) else { continue };
                let Ok(uninst) = entry.get_value::<String, _>("UninstallString") else { continue };
                let Some(uid) = parse_battlenet_uninstall_uid(&uninst) else { continue };
                let Ok(loc) = entry.get_value::<String, _>("InstallLocation") else { continue };
                let dir = PathBuf::from(loc.trim().trim_matches('"').trim_end_matches('\\'));
                if !dir.is_dir() || games.iter().any(|g| g.platform_id == uid) {
                    continue;
                }
                let (code, canonical) = battlenet_meta(&uid)
                    .map(|(c, n)| (c.to_string(), Some(n.to_string())))
                    .unwrap_or_else(|| (uid.to_uppercase(), None));
                let display = entry
                    .get_value::<String, _>("DisplayName")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("Battle.net"));
                let Some(name) = display.or(canonical).or_else(|| folder_name(&dir)) else { continue };
                games.push(game(
                    format!("battlenet:{uid}"),
                    name,
                    "battlenet",
                    uid,
                    &dir,
                    battlenet_launch(&code, client.as_deref()),
                ));
            }
        }
    }

    // 2. احتياطي ومكمّل: `C:\ProgramData\Battle.net\Agent\product.db`
    let db_path = std::env::var("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\ProgramData"))
        .join("Battle.net")
        .join("Agent")
        .join("product.db");
    if let Ok(bytes) = std::fs::read(&db_path) {
        for item in parse_battlenet_product_db(&bytes) {
            let dir = PathBuf::from(&item.install_path);
            if !dir.is_dir() {
                continue;
            }
            if games.iter().any(|g| {
                g.platform_id == item.uid
                    || g.platform_id == item.product_code
                    || g.install_path.as_deref().is_some_and(|p| util::norm(Path::new(p)) == util::norm(&dir))
            }) {
                continue;
            }
            let meta = battlenet_meta(&item.uid).or_else(|| battlenet_meta(&item.product_code));
            let (code, name) = match meta {
                Some((c, n)) => (c.to_string(), n.to_string()),
                None => {
                    let Some(n) = folder_name(&dir) else { continue };
                    (item.product_code.to_uppercase(), n)
                }
            };
            games.push(game(
                format!("battlenet:{}", item.uid),
                name,
                "battlenet",
                item.uid,
                &dir,
                battlenet_launch(&code, client.as_deref()),
            ));
        }
    }
    games
}

// ───────────────────────────── Riot Client ─────────────────────────────

/// يقرأ مسار `RiotClientServices.exe` من `RiotClientInstalls.json`. دالة صافية.
pub fn parse_riot_client_exe(json: &str) -> Option<PathBuf> {
    let val: serde_json::Value = serde_json::from_str(json).ok()?;
    for key in ["rc_live", "rc_default", "rc_beta"] {
        if let Some(p) = val.get(key).and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
            return Some(PathBuf::from(p.replace('/', "\\")));
        }
    }
    if let Some(obj) = val.get("associated_client").and_then(|v| v.as_object()) {
        for (_, v) in obj {
            if let Some(p) = v.as_str().filter(|s| !s.is_empty()) {
                return Some(PathBuf::from(p.replace('/', "\\")));
            }
        }
    }
    None
}

/// يقرأ مسار التثبيت من `*.product_settings.yaml`. دالة صافية.
pub fn parse_riot_product_yaml(yaml: &str) -> Option<PathBuf> {
    for key in ["product_install_full_path:", "product_install_root:"] {
        if let Some(line) = yaml.lines().find(|l| l.trim_start().starts_with(key)) {
            let raw = line.trim_start()[key.len()..].trim().trim_matches('"').trim_matches('\'');
            if !raw.is_empty() {
                return Some(PathBuf::from(raw.replace('/', "\\").trim_end_matches('\\')));
            }
        }
    }
    None
}

/// يحوّل اسم مجلد الميتاداتا مثل `valorant.live` إلى `(product, patchline)`. دالة صافية.
pub fn parse_riot_metadata_id(folder: &str) -> Option<(String, String)> {
    let (product, patchline) = folder.rsplit_once('.')?;
    let p = product.trim().to_ascii_lowercase();
    let line = patchline.trim().to_ascii_lowercase();
    if p.is_empty() || line.is_empty() || p == "riot_client" || p == "vanguard" {
        return None;
    }
    Some((p, line))
}

/// الاسم الرسمي لألعاب Riot المعروفة. دالة صافية.
pub fn riot_display_name(product: &str) -> Option<&'static str> {
    match product.to_ascii_lowercase().as_str() {
        "valorant" => Some("VALORANT"),
        "league_of_legends" => Some("League of Legends"),
        "bacon" => Some("Legends of Runeterra"),
        "lion" => Some("2XKO"),
        _ => None,
    }
}

/// يستخرج `(product, patchline)` من سطر `UninstallString` حق Riot Client. دالة صافية.
pub fn parse_riot_uninstall(uninstall_str: &str) -> Option<(String, String)> {
    let lower = uninstall_str.to_ascii_lowercase();
    if !lower.contains("riotclientservices") && !lower.contains("--uninstall-product=") {
        return None;
    }
    let grab = |flag: &str| -> Option<String> {
        let i = lower.find(flag)?;
        let rest = &uninstall_str[i + flag.len()..];
        let v: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != '"').collect();
        (!v.is_empty()).then(|| v.to_ascii_lowercase())
    };
    let product = grab("--uninstall-product=")?;
    let patchline = grab("--uninstall-patchline=").unwrap_or_else(|| "live".into());
    Some((product, patchline))
}

pub fn riot() -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    let program_data = std::env::var("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\ProgramData"))
        .join("Riot Games");

    let client_exe = std::fs::read_to_string(program_data.join("RiotClientInstalls.json"))
        .ok()
        .and_then(|s| parse_riot_client_exe(&s))
        .filter(|p| p.is_file())
        .or_else(|| {
            let p = PathBuf::from(r"C:\Riot Games\Riot Client\RiotClientServices.exe");
            p.is_file().then_some(p)
        });

    let make_launch = |product: &str, patchline: &str| -> Option<LaunchTarget> {
        let exe = client_exe.as_ref()?;
        Some(LaunchTarget::exe_args(
            exe,
            vec![
                format!("--launch-product={product}"),
                format!("--launch-patchline={patchline}"),
            ],
        ))
    };

    // 1. ملفات `C:\ProgramData\Riot Games\Metadata\<product>.<patchline>\*.product_settings.yaml`
    if let Ok(entries) = std::fs::read_dir(program_data.join("Metadata")) {
        for entry in entries.flatten() {
            if !entry.path().is_dir() {
                continue;
            }
            let Some(fname) = folder_name(&entry.path()) else { continue };
            let Some((product, patchline)) = parse_riot_metadata_id(&fname) else { continue };
            let yaml_path = entry.path().join(format!("{fname}.product_settings.yaml"));
            let Ok(yaml) = std::fs::read_to_string(&yaml_path) else { continue };
            let Some(dir) = parse_riot_product_yaml(&yaml) else { continue };
            if !dir.is_dir() {
                continue;
            }
            let pid = format!("{product}.{patchline}");
            if games.iter().any(|g| g.platform_id == pid || g.platform_id.starts_with(&format!("{product}."))) {
                continue;
            }
            let Some(launch) = make_launch(&product, &patchline) else { continue };
            let name = riot_display_name(&product)
                .map(String::from)
                .or_else(|| {
                    // `VALORANT\live` -> خذ اسم المجلد الأب لو الحالي `live`
                    let n = folder_name(&dir)?;
                    if n.eq_ignore_ascii_case("live") || n.eq_ignore_ascii_case("pbe") {
                        dir.parent().and_then(folder_name)
                    } else {
                        Some(n)
                    }
                })
                .unwrap_or_else(|| product.clone());
            games.push(game(format!("riot:{product}"), name, "riot", pid, &dir, launch));
        }
    }

    // 2. احتياطي: مداخل «إزالة البرامج» (`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Riot Game *`)
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let root_key = RegKey::predef(hive);
        for root in UNINSTALL {
            let Ok(key) = root_key.open_subkey(root) else { continue };
            for sub in key.enum_keys().flatten() {
                if !sub.to_ascii_lowercase().starts_with("riot game") {
                    continue;
                }
                let Ok(entry) = key.open_subkey(&sub) else { continue };
                let Ok(uninst) = entry.get_value::<String, _>("UninstallString") else { continue };
                let Some((product, patchline)) = parse_riot_uninstall(&uninst) else { continue };
                if games.iter().any(|g| g.id == format!("riot:{product}")) {
                    continue;
                }
                let Ok(loc) = entry.get_value::<String, _>("InstallLocation") else { continue };
                let dir = PathBuf::from(loc.trim().trim_matches('"').trim_end_matches('\\'));
                if !dir.is_dir() {
                    continue;
                }
                let Some(launch) = make_launch(&product, &patchline) else { continue };
                let name = riot_display_name(&product)
                    .map(String::from)
                    .or_else(|| entry.get_value::<String, _>("DisplayName").ok().filter(|n| !n.is_empty()))
                    .unwrap_or_else(|| product.clone());
                games.push(game(
                    format!("riot:{product}"),
                    name,
                    "riot",
                    format!("{product}.{patchline}"),
                    &dir,
                    launch,
                ));
            }
        }
    }

    games
}

// ───────────────────────────── Rockstar Games Launcher ─────────────────────────────

fn rockstar_launcher_exe() -> Option<PathBuf> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for sub in [
        r"SOFTWARE\WOW6432Node\Rockstar Games\Launcher",
        r"SOFTWARE\Rockstar Games\Launcher",
    ] {
        if let Ok(k) = hklm.open_subkey(sub)
            && let Ok(dir) = k.get_value::<String, _>("InstallFolder") {
                let exe = PathBuf::from(dir.trim().trim_matches('"')).join("Launcher.exe");
                if exe.is_file() {
                    return Some(exe);
                }
            }
    }
    let default = PathBuf::from(r"C:\Program Files\Rockstar Games\Launcher\Launcher.exe");
    default.is_file().then_some(default)
}

/// رقم اللعبة من سطر `UninstallString` حق Rockstar (`... -enableFullMode -uninstall=rdr2`). دالة صافية.
pub fn parse_rockstar_uninstall(uninstall_str: &str) -> Option<String> {
    let lower = uninstall_str.to_ascii_lowercase();
    if !lower.contains("rockstar games") {
        return None;
    }
    let rest = &lower[lower.find("-uninstall=")? + "-uninstall=".len()..];
    let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    (!id.is_empty()).then_some(id)
}

/// `Launcher.exe -launchTitleInFolder <المجلد>`: يشغل أي لعبة من مجلدها، بدون ما نحتاج كودها.
/// بدون اللانشر: ملف `Play*.exe` داخل مجلد اللعبة.
fn rockstar_launch(launcher: Option<&Path>, dir: &Path) -> Option<LaunchTarget> {
    if let Some(exe) = launcher {
        return Some(LaunchTarget::exe_args(exe, vec!["-launchTitleInFolder".into(), dir.to_string_lossy().into_owned()]));
    }
    let play = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            && p.file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().starts_with("play"))
    })?;
    Some(LaunchTarget::exe(&play))
}

pub fn rockstar() -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    let launcher = rockstar_launcher_exe();
    let mut add = |name: String, raw_dir: String| {
        let dir = PathBuf::from(raw_dir.trim().trim_matches('"').trim_end_matches('\\'));
        let slug: String = name.to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        // نسخة Steam يعرفها Steam (ونسخة Epic تنشال في `library::store_games` لأن مجلدها نفسه)
        if slug.is_empty() || !dir.is_dir() || dir.to_string_lossy().to_ascii_lowercase().contains("steamapps") {
            return;
        }
        let here = util::norm(&dir);
        if games.iter().any(|g| g.platform_id == slug || g.install_path.as_deref().is_some_and(|p| util::norm(Path::new(p)) == here)) {
            return;
        }
        if let Some(launch) = rockstar_launch(launcher.as_deref(), &dir) {
            games.push(game(format!("rockstar:{slug}"), name, "rockstar", slug, &dir, launch));
        }
    };

    // 1. مفاتيح الألعاب نفسها
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    for root in [r"SOFTWARE\WOW6432Node\Rockstar Games", r"SOFTWARE\Rockstar Games"] {
        let Ok(key) = hklm.open_subkey(root) else { continue };
        for sub in key.enum_keys().flatten() {
            let lower = sub.to_ascii_lowercase();
            if lower.ends_with("launcher") || lower.contains("social club") || lower.contains("sdk") {
                continue;
            }
            let Ok(dir) = key.open_subkey(&sub).and_then(|e| e.get_value::<String, _>("InstallFolder")) else { continue };
            add(sub, dir);
        }
    }
    // 2. مداخل «إزالة البرامج» (الألعاب اللي ما لها مفتاح)
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let root_key = RegKey::predef(hive);
        for root in UNINSTALL {
            let Ok(key) = root_key.open_subkey(root) else { continue };
            for sub in key.enum_keys().flatten() {
                let Ok(entry) = key.open_subkey(&sub) else { continue };
                let Ok(uninst) = entry.get_value::<String, _>("UninstallString") else { continue };
                if parse_rockstar_uninstall(&uninst).is_none() {
                    continue;
                }
                if let (Ok(name), Ok(dir)) = (entry.get_value::<String, _>("DisplayName"), entry.get_value::<String, _>("InstallLocation")) {
                    add(name, dir);
                }
            }
        }
    }
    games
}

// ───────────────────────────── Amazon Games & itch.io ─────────────────────────────

/// معرّف لعبة Amazon Games: من سطر `"...\Amazon Game Remover.exe" -m Game -p <المعرّف>`، أو من اسم
/// المفتاح لو هو المعرّف نفسه. برنامج Amazon Games نفسه مو لعبة (None). دالة صافية.
pub fn parse_amazon_id(subkey: &str, uninstall_str: &str) -> Option<String> {
    if uninstall_str.to_ascii_lowercase().contains("amazon game remover") {
        let mut words = uninstall_str.split_whitespace().skip_while(|w| *w != "-p").skip(1);
        if let Some(id) = words.next().map(|w| w.trim_matches('"')).filter(|w| !w.is_empty()) {
            return Some(id.to_string());
        }
    }
    let id = subkey.strip_prefix("AmazonGames/")?.trim();
    id.starts_with("amzn1.").then(|| id.to_string())
}

pub fn amazon() -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let root_key = RegKey::predef(hive);
        for root in UNINSTALL {
            let Ok(key) = root_key.open_subkey(root) else { continue };
            for sub in key.enum_keys().flatten() {
                let Ok(entry) = key.open_subkey(&sub) else { continue };
                let Ok(uninst) = entry.get_value::<String, _>("UninstallString") else { continue };
                let Some(id) = parse_amazon_id(&sub, &uninst) else { continue };
                if games.iter().any(|g| g.platform_id == id) {
                    continue;
                }
                let Ok(loc) = entry.get_value::<String, _>("InstallLocation") else { continue };
                let dir = PathBuf::from(loc.trim().trim_matches('"').trim_end_matches('\\'));
                if !dir.is_dir() {
                    continue;
                }
                let name = entry
                    .get_value::<String, _>("DisplayName")
                    .ok()
                    .filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case("Amazon Games"))
                    .or_else(|| folder_name(&dir));
                let Some(name) = name else { continue };
                games.push(game(
                    format!("amazon:{id}"),
                    name,
                    "amazon",
                    id.clone(),
                    &dir,
                    LaunchTarget::uri(format!("amazon-games://play/{id}")),
                ));
            }
        }
    }
    games
}

/// ملف تشغيل لعبة itch: نفس طريقة الفحص العام (محرك اللعبة واسمها)، وإلا أكبر exe مو أداة.
fn itch_exe(dir: &Path) -> Option<PathBuf> {
    if let Some(found) = crate::folders::detect_in(dir).into_iter().next().and_then(|g| g.launch) {
        return Some(PathBuf::from(found.target));
    }
    let tool = ["unins", "crash", "setup", "redist", "notification_helper", "dxsetup", "updater"];
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")))
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            !tool.iter().any(|t| name.contains(t))
        })
        .max_by_key(|p| p.metadata().map(|m| m.len()).unwrap_or(0))
}

pub fn itch() -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    let Ok(appdata) = std::env::var("APPDATA") else { return games };
    let Ok(entries) = std::fs::read_dir(PathBuf::from(appdata).join("itch").join("apps")) else { return games };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(folder) = folder_name(&dir) else { continue };
        let slug: String = folder.to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        if slug.is_empty() || games.iter().any(|g| g.platform_id == slug) {
            continue;
        }
        let Some(exe) = itch_exe(&dir) else { continue };
        let name = crate::folders::clean_name(&folder);
        games.push(game(format!("itch:{slug}"), name, "itch", slug, &dir, LaunchTarget::exe(&exe)));
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_xbox_and_store_title_suffixes() {
        assert_eq!(clean_store_title("Cooking Simulator Windows"), "Cooking Simulator");
        assert_eq!(clean_store_title("Halo Infinite (PC)"), "Halo Infinite");
        assert_eq!(clean_store_title("Minecraft for Windows 10"), "Minecraft");
        assert_eq!(clean_store_title("Hollow Knight"), "Hollow Knight");
        assert_eq!(clean_store_title("Windows"), "Windows");
    }

    #[test]
    fn ubisoft_paths_use_backslashes_without_a_trailing_one() {
        assert_eq!(ubisoft_dir("D:/Games/Far Cry 5/"), PathBuf::from(r"D:\Games\Far Cry 5"));
        assert_eq!(folder_name(&ubisoft_dir("D:/Games/Far Cry 5/")).as_deref(), Some("Far Cry 5"));
    }

    #[test]
    fn reads_both_installer_data_formats() {
        let new = r#"<?xml version="1.0"?><DiPManifest version="4.0"><gameTitles><gameTitle locale="de_DE">Spiel</gameTitle><gameTitle locale="en_US">Battlefield 1</gameTitle></gameTitles><contentIDs><contentID>1026023</contentID><contentID>1035052</contentID></contentIDs><runtime><launcher><filePath>[HKEY_LOCAL_MACHINE\SOFTWARE\EA Games\Battlefield 1\Install Dir]bf1.exe</filePath></launcher></runtime></DiPManifest>"#;
        assert_eq!(parse_installer_data(new), (Some("Battlefield 1".into()), vec!["1026023".into(), "1035052".into()]));
        let old = "<game><metadata><localeInfo locale=\"en_US\"><title>Mass Effect</title></localeInfo></metadata><contentIDs>\n<contentID> 71331 </contentID>\n</contentIDs></game>";
        assert_eq!(parse_installer_data(old), (Some("Mass Effect".into()), vec!["71331".into()]));
        assert_eq!(parse_installer_data("<x/>"), (None, vec![]));
    }

    #[test]
    fn reads_microsoft_game_config_with_store_id_and_logo() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<Game configVersion="1">
  <Identity Name="Microsoft.Starfield" Publisher="CN=Bethesda" Version="1.0.0.0"/>
  <StoreId>9NCJSXWWTPMT</StoreId>
  <ExecutableList>
    <Executable Name="Starfield.exe" TargetDeviceFamily="PC" Id="Game"/>
  </ExecutableList>
  <ShellVisuals DefaultDisplayName="Starfield" PublisherDisplayName="Bethesda" Square480x480Logo="Assets/Logo480.png" Square150x150Logo="Logo.png"/>
</Game>"#;
        assert_eq!(
            parse_microsoft_game_config(xml),
            Some(XboxConfig {
                package: "Microsoft.Starfield".into(),
                name: Some("Starfield".into()),
                app_id: "Game".into(),
                store_id: Some("9NCJSXWWTPMT".into()),
                logo: Some("Assets/Logo480.png".into()),
            })
        );
        let resource = xml.replace("DefaultDisplayName=\"Starfield\"", "DefaultDisplayName=\"ms-resource:Title\"");
        assert_eq!(parse_microsoft_game_config(&resource).unwrap().name, None);
    }

    #[test]
    fn package_family_from_the_full_name() {
        assert_eq!(
            family_name("Microsoft.Starfield_1.7.23.0_x64__8wekyb3d8bbwe", "Microsoft.Starfield").as_deref(),
            Some("Microsoft.Starfield_8wekyb3d8bbwe")
        );
        assert_eq!(family_name("Microsoft.StarfieldTools_1.0_x64__abc", "Microsoft.Starfield"), None);
    }

    #[test]
    fn gaming_root_lists_folders() {
        let mut bytes = b"RGBX\x01\x00\x00\x00".to_vec();
        for unit in "XboxGames".encode_utf16().chain([0]) {
            bytes.extend(unit.to_le_bytes());
        }
        assert_eq!(parse_gaming_root(&bytes), ["XboxGames"]);
        assert!(parse_gaming_root(b"nope").is_empty());
    }

    #[test]
    fn parses_battlenet_uninstall_and_product_db() {
        assert_eq!(
            parse_battlenet_uninstall_uid(r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --lang=enUS --uid=prometheus --displayname="Overwatch 2""#).as_deref(),
            Some("prometheus")
        );
        assert_eq!(
            parse_battlenet_uninstall_uid(r#""C:\ProgramData\Battle.net\Agent\Blizzard Uninstaller.exe" --uid=battle.net"#),
            None
        );
        assert_eq!(battlenet_meta("prometheus"), Some(("Pro", "Overwatch 2")));
        assert_eq!(battlenet_meta("fenris"), Some(("Fen", "Diablo IV")));

        // نبني product.db مصغّر (protobuf): Database { product_install(1) { uid="wow"(1), product_code="wow"(2), settings(3) { install_path="D:/Games/WoW"(1) } } }
        fn pb_str(field: u32, s: &[u8]) -> Vec<u8> {
            let mut out = vec![((field << 3) | 2) as u8, s.len() as u8];
            out.extend_from_slice(s);
            out
        }
        let settings = pb_str(1, b"D:/Games/World of Warcraft");
        let mut install = pb_str(1, b"wow");
        install.extend(pb_str(2, b"wow"));
        install.extend(pb_str(3, &settings));
        let db = pb_str(1, &install);
        assert_eq!(
            parse_battlenet_product_db(&db),
            vec![BattleNetDbEntry {
                uid: "wow".into(),
                product_code: "wow".into(),
                install_path: r"D:\Games\World of Warcraft".into(),
            }]
        );
    }

    #[test]
    fn parses_riot_client_files_and_uninstall() {
        let installs = r#"{"rc_live":"C:/Riot Games/Riot Client/RiotClientServices.exe"}"#;
        assert_eq!(
            parse_riot_client_exe(installs),
            Some(PathBuf::from(r"C:\Riot Games\Riot Client\RiotClientServices.exe"))
        );
        let yaml = "product_install_full_path: \"D:/Riot Games/VALORANT/live\"\nproduct_install_root: \"D:/Riot Games\"\n";
        assert_eq!(parse_riot_product_yaml(yaml), Some(PathBuf::from(r"D:\Riot Games\VALORANT\live")));
        assert_eq!(parse_riot_metadata_id("valorant.live"), Some(("valorant".into(), "live".into())));
        assert_eq!(parse_riot_metadata_id("riot_client.live"), None);
        assert_eq!(riot_display_name("valorant"), Some("VALORANT"));
        assert_eq!(
            parse_riot_uninstall(r#""C:\Riot Games\Riot Client\RiotClientServices.exe" --uninstall-product=league_of_legends --uninstall-patchline=live"#),
            Some(("league_of_legends".into(), "live".into()))
        );
    }

    #[test]
    fn reads_rockstar_and_amazon_uninstall_lines() {
        assert_eq!(
            parse_rockstar_uninstall(r#""C:\Program Files\Rockstar Games\Launcher\Launcher.exe" -enableFullMode -uninstall=gta5_gen9"#).as_deref(),
            Some("gta5_gen9")
        );
        assert_eq!(parse_rockstar_uninstall(r#""C:\Program Files\Rockstar Games\Launcher\uninstall.exe""#), None);

        let remover = r#""C:\Users\x\AppData\Local\Amazon Games\App\Amazon Game Remover.exe" -m Game -p 12ab-34cd"#;
        assert_eq!(parse_amazon_id("AmazonGames/Fallout", remover).as_deref(), Some("12ab-34cd"));
        assert_eq!(parse_amazon_id("AmazonGames/amzn1.adg.product.123", "x").as_deref(), Some("amzn1.adg.product.123"));
        // برنامج Amazon Games نفسه مو لعبة
        assert_eq!(
            parse_amazon_id("{4DD10B06-78A4-4E6F-AA39-25E9C38FA568}", r"C:\Users\x\AppData\Local\Amazon Games\App\Uninstall Amazon Games.exe"),
            None
        );
    }

    #[test]
    fn battlenet_codes_and_half_written_db() {
        assert_eq!(battlenet_meta("diablo3_engb"), Some(("D3", "Diablo III")));
        assert_eq!(battlenet_meta("aqua"), Some(("AQUA", "Avowed")));
        assert_eq!(battlenet_meta("wow_classic"), Some(("WoWC", "World of Warcraft Classic")));
        assert_eq!(battlenet_meta("something"), None);
        // ملف ناقص أو طوله خربان: قائمة فاضية بدون ما يطيح
        assert!(parse_battlenet_product_db(&[0x0a, 0x50, 1, 2]).is_empty());
        assert!(parse_battlenet_product_db(&[0x0a, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01, 0]).is_empty());
    }
}
