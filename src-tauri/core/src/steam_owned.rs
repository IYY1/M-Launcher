//! ألعاب Steam اللي في مكتبتك ومو مثبتة، بدون مفتاح API.
//!
//! Steam يحفظ لكل حساب ملف لكل لعبة انعرضت في مكتبته: `userdata\<رقم الحساب>\config\librarycache\<appid>.json`.
//! المستخدم يختار الحسابات من الإعدادات (`steam-accounts.json`)؛ لو ما اختار، ناخذ الحساب اللي داخل الحين
//! (`ActiveUser`، أو آخر حساب دخل). الأرقام من أسماء الملفات.
//! الأسماء مو في هالملفات، فنجيبها من متجر Steam (`appdetails`، مجاني) شوي شوي في الخلفية، ونحفظها،
//! ونشيل اللي مو لعبة (إضافات، أدوات، موسيقى).

use crate::game::{Game, LaunchTarget, TimeToBeat};
use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

const FILE: &str = "steam-owned.json";
const ACCOUNTS_FILE: &str = "steam-accounts.json";
/// كم لعبة نسأل عنها في كل مرة. المتجر يحد الطلبات (قريب 200 كل 5 دقايق)، فنمشيها بهدوء:
/// طلب كل 1.6 ثانية، يعني مكتبة 400 لعبة تخلص في قريب 11 دقيقة.
const PER_REFRESH: usize = 600;
const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AppInfo {
    pub name: String,
    /// "game" أو "dlc" أو "music" أو "tool"... كما يقول المتجر.
    pub kind: String,
}

/// رقم الحساب (الجزء القصير من SteamID) للحساب اللي داخل الحين، أو آخر حساب دخل تلقائي.
pub fn active_account(steam_root: &Path) -> Option<u32> {
    let steam = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?;
    if let Some(id) = steam
        .open_subkey("ActiveProcess")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("ActiveUser").ok())
        .filter(|id| *id != 0)
    {
        return Some(id);
    }
    let login: String = steam.get_value("AutoLoginUser").ok()?;
    let users = std::fs::read_to_string(steam_root.join("config").join("loginusers.vdf")).ok()?;
    account_for_login(&users, &login)
}

/// من `loginusers.vdf`: رقم الحساب لاسم الدخول.
pub fn account_for_login(loginusers: &str, login: &str) -> Option<u32> {
    let parsed = crate::vdf::parse(loginusers);
    let users = parsed.get("users")?;
    users.entries().iter().find_map(|(id64, entry)| {
        let name = entry.str("AccountName")?;
        if !name.eq_ignore_ascii_case(login) {
            return None;
        }
        let id64: u64 = id64.parse().ok()?;
        u32::try_from(id64.checked_sub(STEAM_ID64_BASE)?).ok()
    })
}

/// حساب Steam دخل على هالجهاز.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: u32,
    pub name: String,
    /// الاسم في MESH Account Switcher (الاسم اللي سميته أو اسمه في Steam) إذا الحساب فيه.
    pub nickname: Option<String>,
    /// كم لعبة في مكتبته على هالجهاز.
    pub games: usize,
    pub selected: bool,
    /// Some(true) = قائمته انقرت من Steam بالمفاتيح، Some(false) = خاص، None = ما فيه مفاتيح أو لسا.
    pub verified: Option<bool>,
    /// صورة الحساب على الجهاز.
    pub avatar: Option<String>,
}

/// كل الحسابات اللي دخلت Steam على هالجهاز ولها مكتبة، الأكبر أول.
pub fn accounts() -> Vec<Account> {
    let Some(root) = crate::steam::steam_root() else { return Vec::new() };
    let Ok(users) = std::fs::read_to_string(root.join("config").join("loginusers.vdf")) else { return Vec::new() };
    let parsed = crate::vdf::parse(&users);
    let Some(list) = parsed.get("users") else { return Vec::new() };
    let chosen = selected(&root);
    let switcher = switcher_accounts();
    let lists = crate::steam_api::cached();
    let mut out: Vec<Account> = list
        .entries()
        .iter()
        .filter_map(|(id64, entry)| {
            let id = u32::try_from(id64.parse::<u64>().ok()?.checked_sub(STEAM_ID64_BASE)?).ok()?;
            let games = library_ids(&root, id).len();
            let name = entry.str("AccountName")?.to_string();
            let nickname = switcher.iter().find(|(sid, _)| *sid == id).map(|(_, n)| n.clone());
            let verified = lists.get(&id).map(|l| l.readable);
            (games > 0).then(|| Account {
                id,
                name,
                nickname,
                games,
                selected: chosen.contains(&id),
                verified,
                avatar: crate::account_switch::avatar(&root, id),
            })
        })
        .collect();
    out.sort_by(|a, b| b.games.cmp(&a.games).then(a.name.cmp(&b.name)));
    out
}

/// حسابات Steam في MESH Account Switcher (`%APPDATA%\Switcher\accounts.json`): (رقم الحساب، الاسم).
pub fn switcher_accounts() -> Vec<(u32, String)> {
    let Some(dir) = std::env::var_os("APPDATA").map(std::path::PathBuf::from) else { return Vec::new() };
    std::fs::read_to_string(dir.join("Switcher").join("accounts.json"))
        .map(|text| parse_switcher(&text))
        .unwrap_or_default()
}

/// دالة صافية: حسابات Steam من ملف السويتشر.
/// لو حسابين لهم نفس الاسم (مثل اثنين «PlayerOne»)، يتميّزون باسم الدخول: «PlayerOne (login)».
pub fn parse_switcher(text: &str) -> Vec<(u32, String)> {
    let Ok(serde_json::Value::Array(list)) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    let all: Vec<(u32, String, String)> = list
        .iter()
        .filter(|a| a["Platform"].as_str() == Some("steam"))
        .filter_map(|a| {
            let id64: u64 = a["Id"].as_str()?.parse().ok()?;
            let id = u32::try_from(id64.checked_sub(STEAM_ID64_BASE)?).ok()?;
            let name = [&a["CustomName"], &a["DisplayName"], &a["LoginName"]]
                .into_iter()
                .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
                .unwrap_or_default()
                .to_string();
            let login = a["LoginName"].as_str().unwrap_or_default().to_string();
            Some((id, name, login))
        })
        .collect();
    let same = |name: &str| all.iter().filter(|(_, n, _)| n.trim().eq_ignore_ascii_case(name.trim())).count() > 1;
    all.iter()
        .map(|(id, name, login)| {
            let label = if same(name) && !login.is_empty() && !login.eq_ignore_ascii_case(name) { format!("{name} ({login})") } else { name.clone() };
            (*id, label)
        })
        .collect()
}

/// الاختيار المحفوظ: قائمة أرقام، أو "switcher" = كل حسابات السويتشر (واللي ينضاف له بعدين).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum Choice {
    Mode(String),
    Ids(Vec<u32>),
}

pub fn choice() -> Option<Choice> {
    util::read_json::<Option<Choice>>(ACCOUNTS_FILE).ok().flatten()
}

/// الحسابات المختارة (أو الحساب الداخل).
pub fn selected_accounts() -> Vec<u32> {
    crate::steam::steam_root().map(|r| selected(&r)).unwrap_or_default()
}

/// الحسابات المختارة، أو الحساب الداخل لو ما اختار المستخدم شي.
fn selected(root: &Path) -> Vec<u32> {
    match choice() {
        Some(Choice::Mode(m)) if m == "switcher" => switcher_accounts().into_iter().map(|(id, _)| id).collect(),
        Some(Choice::Ids(ids)) if !ids.is_empty() => ids,
        _ => active_account(root).into_iter().collect(),
    }
}

pub fn set_accounts(ids: &[u32]) -> Result<(), String> {
    util::write_json(ACCOUNTS_FILE, ids)
}

/// كل حسابات السويتشر، وأي حساب ينضاف له بعدين ينضاف هنا لحاله.
pub fn use_switcher() -> Result<(), String> {
    util::write_json(ACCOUNTS_FILE, "switcher")
}

/// أرقام الألعاب في مكتبات الحسابات المختارة، بدون تكرار.
fn chosen_library(root: &Path) -> Vec<String> {
    let mut ids: Vec<String> = selected(root).into_iter().flat_map(|a| library_ids(root, a)).collect();
    ids.sort();
    ids.dedup();
    ids
}

/// أرقام الألعاب في مكتبة الحساب (من أسماء الملفات).
pub fn library_ids(steam_root: &Path, account: u32) -> Vec<String> {
    let dir = steam_root.join("userdata").join(account.to_string()).join("config").join("librarycache");
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut ids: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(String::from))
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        .collect();
    ids.sort();
    ids
}

fn store() -> BTreeMap<String, AppInfo> {
    util::read_json(FILE).unwrap_or_default()
}

/// اسم ونوع لعبة من رد `appdetails`. دالة صافية.
pub fn parse_details(body: &str, app_id: &str) -> Option<AppInfo> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    let entry = &json[app_id];
    if entry["success"].as_bool() != Some(true) {
        // اللعبة انشالت من المتجر: نحفظها كـ «مجهول» عشان ما نسأل عنها كل مرة.
        return Some(AppInfo { name: String::new(), kind: "unknown".into() });
    }
    let data = &entry["data"];
    Some(AppInfo { name: data["name"].as_str()?.to_string(), kind: data["type"].as_str().unwrap_or("game").to_string() })
}

/// يجيب أسماء الألعاب الناقصة من المتجر (لين `PER_REFRESH` في المرة). يرجع كم لعبة انضافت.
pub fn refresh(http: &dyn Http) -> usize {
    let Some(root) = crate::steam::steam_root() else { return 0 };
    let mut known = store();
    let missing: Vec<String> =
        chosen_library(&root).into_iter().filter(|id| !known.contains_key(id)).take(PER_REFRESH).collect();
    let mut added = 0;
    for id in missing {
        let url = format!("https://store.steampowered.com/api/appdetails?appids={id}&filters=basic&l=english");
        let Ok(body) = http.get(&url, &[("User-Agent", "MESH-Launcher/0.1")]) else { break };
        if let Some(info) = parse_details(&body, &id) {
            known.insert(id, info);
            added += 1;
            // نحفظ كل 25 عشان لو انقفل البرنامج في النص ما يضيع اللي جبناه.
            if added % 25 == 0 {
                let _ = util::write_json(FILE, &known);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(1600));
    }
    if added > 0 {
        let _ = util::write_json(FILE, &known);
    }
    added
}

/// اسم حساب: من السويتشر، وإلا اسم الدخول من Steam.
pub fn account_name(account: u32) -> Option<String> {
    if let Some((_, name)) = switcher_accounts().into_iter().find(|(id, _)| *id == account) {
        return Some(name);
    }
    let root = crate::steam::steam_root()?;
    let users = std::fs::read_to_string(root.join("config").join("loginusers.vdf")).ok()?;
    let parsed = crate::vdf::parse(&users);
    let id64 = (STEAM_ID64_BASE + account as u64).to_string();
    parsed.get("users")?.get(&id64)?.str("AccountName").map(String::from)
}

/// لعبة Steam مو مثبتة.
fn uninstalled(id: String, name: String, ownership: Option<&str>, owner: Option<String>) -> Game {
    Game {
        id: format!("steam:{id}"),
        name,
        platform: "steam".into(),
        installed: false,
        install_path: None,
        cover_path: Some(format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/library_600x900.jpg")),
        cover_fallback: Some(format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/header.jpg")),
        launch: Some(LaunchTarget::uri(format!("steam://install/{id}"))),
        platform_id: id,
        time_to_beat: TimeToBeat::default(),
        alternatives: Vec::new(),
        last_played: None,
        ownership: ownership.map(String::from),
        owner,
    }
}

/// ألعاب المكتبة اللي مو مثبتة. `installed`: أرقام ألعاب Steam المثبتة.
/// أول شي قوائم Steam الرسمية للحسابات اللي تنقرا (مؤكدة وبأسمائها)، وبعدها ملفات Steam المحلية
/// للباقي (عائلة أو حسابات خاصة، فتطلع «ما تأكدنا» لما فيه مفاتيح).
pub fn not_installed(installed: &[String]) -> Vec<Game> {
    let Some(root) = crate::steam::steam_root() else { return Vec::new() };
    let lists = crate::steam_api::cached();
    let has_keys = lists.values().any(|l| l.readable);
    let mut seen: Vec<String> = installed.to_vec();
    let mut out = Vec::new();
    for account in selected(&root) {
        let Some(list) = lists.get(&account).filter(|l| l.readable) else { continue };
        let owner = account_name(account);
        for (id, name) in &list.games {
            if name.is_empty() || seen.contains(id) {
                continue;
            }
            seen.push(id.clone());
            out.push(uninstalled(id.clone(), name.clone(), Some("mine"), owner.clone()));
        }
    }
    let known = store();
    for id in chosen_library(&root) {
        if seen.contains(&id) {
            continue;
        }
        let Some(info) = known.get(&id).filter(|i| i.kind == "game" && !i.name.is_empty()) else { continue };
        seen.push(id.clone());
        out.push(uninstalled(id, info.name.clone(), has_keys.then_some("unsure"), None));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_same_named_accounts_apart() {
        let text = r#"[
            {"Platform":"steam","Id":"76561198000000001","DisplayName":"PlayerOne","LoginName":"first_login"},
            {"Platform":"steam","Id":"76561198000000002","DisplayName":"PlayerOne","LoginName":"second_login"},
            {"Platform":"steam","Id":"76561198000000003","DisplayName":"PlayerTwo","LoginName":"k_login"}
        ]"#;
        let list = parse_switcher(text);
        assert_eq!(list[0], (39_734_273, "PlayerOne (first_login)".to_string()));
        assert_eq!(list[1].1, "PlayerOne (second_login)");
        assert_eq!(list[2].1, "PlayerTwo");
    }

    #[test]
    fn finds_the_account_for_a_login_name() {
        let users = r#""users"
{
	"76561198000000003"
	{
		"AccountName"		"player_alt"
		"MostRecent"		"1"
	}
	"76561198000000001"
	{
		"AccountName"		"player_main"
	}
}"#;
        assert_eq!(account_for_login(users, "PLAYER_ALT"), Some(39_734_275));
        assert_eq!(account_for_login(users, "nobody"), None);
    }

    #[test]
    fn reads_steam_accounts_from_the_switcher() {
        let text = r#"[
  {"Platform": "steam", "Id": "76561198000000001", "DisplayName": "PlayerOne", "CustomName": null, "LoginName": "player_main"},
  {"Platform": "discord", "Id": "123", "DisplayName": "x"},
  {"Platform": "steam", "Id": "76561198000000004", "DisplayName": "alt_user", "CustomName": "AltNick", "LoginName": "player_alt2"}
]"#;
        assert_eq!(parse_switcher(text), vec![(39_734_273, "PlayerOne".into()), (39_734_276, "AltNick".into())]);
        assert!(parse_switcher("not json").is_empty());
    }

    #[test]
    fn reads_store_details() {
        let ok = r#"{"1091500":{"success":true,"data":{"type":"game","name":"Cyberpunk 2077","steam_appid":1091500}}}"#;
        assert_eq!(parse_details(ok, "1091500"), Some(AppInfo { name: "Cyberpunk 2077".into(), kind: "game".into() }));
        let dlc = r#"{"2138330":{"success":true,"data":{"type":"dlc","name":"Phantom Liberty"}}}"#;
        assert_eq!(parse_details(dlc, "2138330").unwrap().kind, "dlc");
        let gone = r#"{"1":{"success":false}}"#;
        assert_eq!(parse_details(gone, "1").unwrap().kind, "unknown");
    }
}
