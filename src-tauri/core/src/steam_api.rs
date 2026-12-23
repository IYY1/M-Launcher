//! مفاتيح Steam Web API: قائمة الألعاب اللي كل حساب يملكها فعلاً (بدون الريفند)، من Steam نفسه.
//!
//! كل مفتاح يقرا حسابه دايماً، وأي حساب ثاني «تفاصيل ألعابه» عامة. فلكل حساب مختار نجرب المفاتيح
//! لين واحد يرجع قائمته (`IPlayerService/GetOwnedGames`)، والحساب اللي ما ينقرا يظل «خاص».
//! المفاتيح في خزنة ويندوز بس، وما تنكتب في ملف ولا رسالة. القوائم في `steam-api-owned.json`
//! وتتحدث كل ساعة.
//!
//! **التصنيف** (`classify`): لعبة في قائمة حساب ينقرا = «لك». لعبة مثبتة ورخصتها (`LastOwner`) من
//! حساب ينقرا بس مو في قائمته = مسترجعة. رخصتها من حساب برا حساباتك = «عائلة». الباقي «ما تأكدنا»
//! (يا عائلة يا مسترجعة، ما فيه شي على الجهاز يفرق بينهم).

use crate::igdb::Http;
use crate::util;
use keyring::Entry;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "steam-api-owned.json";
const REFRESH_SECS: u64 = 3600;
const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

/// ألعاب حساب واحد كما يقول Steam.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct AccountGames {
    pub fetched_at: u64,
    /// انقرت قائمته (عامة أو بمفتاحه).
    pub readable: bool,
    /// رقم اللعبة -> اسمها.
    pub games: BTreeMap<String, String>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn entry() -> Result<Entry, String> {
    Entry::new("M-Launcher", "steam-api")
        .map_err(|_| util::tr("ما قدرت أفتح خزنة ويندوز", "Couldn't open Windows Credential Manager").to_string())
}

fn legacy_entry() -> Option<Entry> {
    Entry::new("MESH-Launcher", "steam-api").ok()
}

/// المفاتيح المحفوظة (كل مفتاح بسطر). نقرا من M-Launcher أول، ولو ما فيه نكمل من MESH-Launcher.
pub fn keys() -> Vec<String> {
    let raw = match entry().ok().and_then(|e| e.get_password().ok()) {
        Some(v) => Some(v),
        None => legacy_entry().and_then(|e| e.get_password().ok()),
    };
    raw.map(|v| v.lines().map(str::trim).filter(|k| !k.is_empty()).map(String::from).collect())
        .unwrap_or_default()
}

/// شكل المفتاح: 32 حرف hex.
pub fn looks_like_key(key: &str) -> bool {
    key.len() == 32 && key.chars().all(|c| c.is_ascii_hexdigit())
}

/// يتأكد إن المفتاح شغال عند Steam، ويضيفه للخزنة.
pub fn add_key(http: &dyn Http, key: &str) -> Result<(), String> {
    let key = key.trim();
    if !looks_like_key(key) {
        return Err(util::tr("المفتاح لازم يكون 32 حرف (أرقام وحروف A إلى F)", "The key must be 32 characters (digits and letters A to F)").into());
    }
    let url = format!("https://api.steampowered.com/ISteamWebAPIUtil/GetSupportedAPIList/v1/?key={key}");
    http.get(&url, &[]).map_err(|e| {
        if e.starts_with("HTTP 401") || e.starts_with("HTTP 403") {
            util::tr("Steam يقول المفتاح مو صحيح", "Steam says the key isn't valid").to_string()
        } else {
            e
        }
    })?;
    let mut all = keys();
    if !all.iter().any(|k| k.eq_ignore_ascii_case(key)) {
        all.push(key.to_string());
    }
    entry()?
        .set_password(&all.join("\n"))
        .map_err(|_| util::tr("ما قدرت أحفظ المفتاح في خزنة ويندوز", "Couldn't save the key in Windows Credential Manager").into())
}

pub fn clear_keys() -> Result<(), String> {
    if legacy_entry().and_then(|e| e.get_password().ok()).is_some() {
        entry()?
            .set_password("")
            .map_err(|_| util::tr("ما قدرت أحذف المفاتيح من خزنة ويندوز", "Couldn't delete the keys from Windows Credential Manager").to_string())?;
        let _ = util::write_json(FILE, &BTreeMap::<u32, AccountGames>::new());
        return Ok(());
    }
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {
            let _ = util::write_json(FILE, &BTreeMap::<u32, AccountGames>::new());
            Ok(())
        }
        Err(_) => Err(util::tr("ما قدرت أحذف المفاتيح من خزنة ويندوز", "Couldn't delete the keys from Windows Credential Manager").into()),
    }
}

/// قائمة الألعاب من رد `GetOwnedGames`. None = الحساب خاص (الرد فاضي). دالة صافية.
pub fn parse_owned(body: &str) -> Option<BTreeMap<String, String>> {
    let json: serde_json::Value = serde_json::from_str(body).ok()?;
    let response = json.get("response")?;
    response.get("game_count")?;
    let games = response["games"].as_array().cloned().unwrap_or_default();
    Some(
        games
            .iter()
            .filter_map(|g| Some((g["appid"].as_u64()?.to_string(), g["name"].as_str().unwrap_or_default().to_string())))
            .collect(),
    )
}

pub fn cached() -> BTreeMap<u32, AccountGames> {
    util::read_json(FILE).unwrap_or_default()
}

/// يحدّث قوائم الحسابات المختارة (اللي صار لها أكثر من ساعة، أو كلها لو `force`). يرجع true لو تغير شي.
pub fn refresh(http: &dyn Http, force: bool) -> bool {
    let keys = keys();
    if keys.is_empty() {
        return false;
    }
    let mut store = cached();
    let mut changed = false;
    for account in crate::steam_owned::selected_accounts() {
        if !force && store.get(&account).is_some_and(|a| now().saturating_sub(a.fetched_at) < REFRESH_SECS) {
            continue;
        }
        let id64 = STEAM_ID64_BASE + account as u64;
        let mut result = AccountGames { fetched_at: now(), ..Default::default() };
        for key in &keys {
            let url = format!(
                "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={key}&steamid={id64}&include_appinfo=1&include_played_free_games=1&format=json"
            );
            // خطأ شبكة: نوقف ونحاول الساعة الجاية، بدون ما نعلّم الحساب «خاص» غلط.
            let Ok(body) = http.get(&url, &[]) else { return changed };
            if let Some(games) = parse_owned(&body) {
                result.readable = true;
                result.games = games;
                break;
            }
        }
        if store.get(&account).map(|a| (&a.games, a.readable)) != Some((&result.games, result.readable)) {
            changed = true;
        }
        store.insert(account, result);
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    let _ = util::write_json(FILE, &store);
    changed
}

/// تصنيف لعبة Steam.
#[derive(Debug, Clone, PartialEq)]
pub enum Class {
    /// يملكها هالحساب (مؤكد من Steam).
    Mine(u32),
    Family,
    Unsure,
    /// مثبتة ورخصتها من حسابك، بس Steam يقول ما تملكها.
    Refunded,
}

/// يصنّف لعبة. `last_owner`: صاحب الرخصة من ملف appmanifest للمثبتة. `own`: حساباتك (السويتشر/المختارة).
/// None = ما فيه ولا حساب ينقرا، يعني ما نقدر نحكم. دالة صافية.
pub fn classify(app_id: &str, last_owner: Option<u32>, lists: &BTreeMap<u32, AccountGames>, own: &[u32]) -> Option<Class> {
    if !lists.values().any(|a| a.readable) {
        return None;
    }
    // نفس ترتيب حساباتك، عشان «لك» يختار نفس الحساب كل مرة.
    if let Some(account) = own
        .iter()
        .chain(lists.keys().filter(|k| !own.contains(k)))
        .find(|a| lists.get(a).is_some_and(|l| l.readable && l.games.contains_key(app_id)))
    {
        return Some(Class::Mine(*account));
    }
    Some(match last_owner {
        Some(owner) if lists.get(&owner).is_some_and(|l| l.readable) => Class::Refunded,
        Some(owner) if own.contains(&owner) => Class::Unsure,
        Some(_) => Class::Family,
        None => Class::Unsure,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(readable: bool, ids: &[&str]) -> AccountGames {
        AccountGames { fetched_at: 1, readable, games: ids.iter().map(|i| (i.to_string(), format!("Game {i}"))).collect() }
    }

    #[test]
    fn reads_owned_games_and_spots_private_profiles() {
        let ok = r#"{"response":{"game_count":2,"games":[{"appid":21690,"name":"Resident Evil 5","playtime_forever":30},{"appid":752590,"name":"A Plague Tale: Innocence"}]}}"#;
        let games = parse_owned(ok).unwrap();
        assert_eq!(games.get("21690").map(String::as_str), Some("Resident Evil 5"));
        assert_eq!(games.len(), 2);
        assert_eq!(parse_owned(r#"{"response":{}}"#), None, "private profile");
        assert_eq!(parse_owned(r#"{"response":{"game_count":0}}"#), Some(BTreeMap::new()), "public, no games");
    }

    #[test]
    fn checks_the_key_shape() {
        assert!(looks_like_key("0123456789ABCDEF0123456789abcdef"));
        assert!(!looks_like_key("not-a-key"));
    }

    #[test]
    fn classifies_mine_refunded_family_and_unsure() {
        let (acc_a, acc_b, private_own, stranger) = (100_001, 100_002, 100_003, 5);
        let lists = BTreeMap::from([(acc_a, list(true, &["21690"])), (acc_b, list(true, &["1627720"])), (private_own, list(false, &[]))]);
        let own = [acc_b, acc_a, private_own];
        assert_eq!(classify("21690", None, &lists, &own), Some(Class::Mine(acc_a)));
        // Dead Island 2: مثبتة، رخصتها من acc_a، ومو في قائمته = ريفند.
        assert_eq!(classify("934700", Some(acc_a), &lists, &own), Some(Class::Refunded));
        assert_eq!(classify("1030300", Some(stranger), &lists, &own), Some(Class::Family));
        assert_eq!(classify("999", Some(private_own), &lists, &own), Some(Class::Unsure));
        assert_eq!(classify("999", None, &lists, &own), Some(Class::Unsure), "not installed, not owned");
        assert_eq!(classify("21690", None, &BTreeMap::new(), &own), None, "no keys");
    }
}
