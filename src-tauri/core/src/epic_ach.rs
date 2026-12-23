//! كؤوس ألعاب Epic: إنجازاتها الرسمية من Epic نفسه.
//!
//! Epic ما يحفظ الإنجازات على الجهاز، فنسأل خادمه (نفس اللي يسويه SuccessStory، رخصة MIT):
//! 1. **الأسماء والصور والندرة** (`Achievement` في GraphQL): عامة، بدون حساب، برقم اللعبة في Epic
//!    (namespace، من رابط تشغيلها).
//! 2. **وش فتحت ومتى** (`playerProfileAchievementsByProductId`): يحتاج رقم حسابك في Epic، ومفتاح
//!    دخول لو ملفك خاص.
//!
//! **الدخول:** تدخل بنفسك في صفحة Epic (نافذة داخل البرنامج)، و Epic يعطينا رمز نبدّله بمفتاح.
//! البرنامج ما يشوف الباسورد. المفتاح (refresh token) في خزنة ويندوز للباسوردات بس، والمفتاح القصير
//! (access token) في الذاكرة. نستخدم معرّف لانشر Epic العام، نفس Legendary و Heroic و SuccessStory.

use crate::achievements::{Achievement, Achievements};
use crate::igdb::Http;
use crate::util;
use keyring::Entry;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const CLIENT_ID: &str = "34a02cf8f4414e29b15921876da36f9a";
/// "<client id>:<client secret>" بـ base64 (معرّف لانشر Epic العام).
const CLIENT_AUTH: &str = "basic MzRhMDJjZjhmNDQxNGUyOWIxNTkyMTg3NmRhMzZmOWE6ZGFhZmJjY2M3Mzc3NDUwMzlkZmZlNTNkOTRmYzc2Y2Y=";
const TOKEN_URL: &str = "https://account-public-service-prod03.ol.epicgames.com/account/api/oauth/token";
const GRAPHQL: &str = "https://launcher.store.epicgames.com/graphql";
const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) EpicGamesLauncher";
/// الصفحة اللي يوديك لها Epic بعد الدخول، وفيها الرمز.
pub const REDIRECT: &str = "https://www.epicgames.com/id/api/redirect";

/// صفحة الدخول: بعدها Epic يوديك لـ `REDIRECT` ومعه الرمز.
pub fn login_url() -> String {
    let after = format!("{REDIRECT}?clientId={CLIENT_ID}&responseType=code");
    format!("https://www.epicgames.com/id/login?redirectUrl={}", encode(&after))
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------- الدخول ----------

/// اللي ينحفظ في خزنة ويندوز.
#[derive(Serialize, Deserialize, Clone, Default)]
struct Saved {
    refresh: String,
    account: String,
    name: String,
}

fn vault() -> Option<Entry> {
    Entry::new("M-Launcher", "epic").ok()
}

fn legacy_vault() -> Option<Entry> {
    Entry::new("MESH-Launcher", "epic").ok()
}

fn saved() -> Option<Saved> {
    // نقرا من خزنة M-Launcher أول، ولو ما فيها نكمل من دخول MESH-Launcher بدون ما تسجل من جديد.
    let raw = match vault()?.get_password().ok() {
        Some(v) if v.is_empty() => return None,
        Some(v) => v,
        None => legacy_vault()?.get_password().ok()?,
    };
    serde_json::from_str(&raw).ok()
}

/// المفتاح القصير: (المفتاح، رقم الحساب، ينتهي متى).
static ACCESS: Mutex<Option<(String, String, u64)>> = Mutex::new(None);

#[derive(Deserialize, Default)]
#[serde(default)]
struct TokenReply {
    access_token: String,
    expires_in: u64,
    refresh_token: String,
    account_id: String,
    #[serde(rename = "displayName")]
    display_name: String,
    #[serde(rename = "errorMessage")]
    error_message: String,
}

fn token(http: &dyn Http, body: &str) -> Result<TokenReply, String> {
    let reply = http.post(TOKEN_URL, &[("Authorization", CLIENT_AUTH), ("Content-Type", "application/x-www-form-urlencoded"), ("User-Agent", AGENT)], body)?;
    let t: TokenReply = serde_json::from_str(&reply).map_err(|e| e.to_string())?;
    if t.access_token.is_empty() {
        return Err(if t.error_message.is_empty() { "Epic sign-in failed".into() } else { t.error_message });
    }
    Ok(t)
}

fn keep(t: &TokenReply, name: Option<String>) {
    if let Ok(mut a) = ACCESS.lock() {
        *a = Some((t.access_token.clone(), t.account_id.clone(), now() + t.expires_in.saturating_sub(60)));
    }
    let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| t.display_name.clone());
    let s = Saved { refresh: t.refresh_token.clone(), account: t.account_id.clone(), name };
    if let (Some(v), Ok(text)) = (vault(), serde_json::to_string(&s)) {
        let _ = v.set_password(&text);
    }
}

/// بعد الدخول: نبدّل الرمز بمفتاح ونحفظه. يرجع اسمك في Epic.
pub fn finish_login(http: &dyn Http, code: &str) -> Result<String, String> {
    let t = token(http, &format!("grant_type=authorization_code&code={}&token_type=eg1", encode(code)))?;
    keep(&t, None);
    Ok(saved().map(|s| s.name).unwrap_or_default())
}

/// اسمك في Epic لو داخل.
pub fn account_name() -> Option<String> {
    saved().map(|s| if s.name.is_empty() { "Epic".into() } else { s.name })
}

/// تطلع من Epic في البرنامج (يمسح المفتاح من خزنة M-Launcher بدون ما يلمس MESH-Launcher).
pub fn logout() {
    if let Ok(mut a) = ACCESS.lock() {
        *a = None;
    }
    if let Some(v) = vault() {
        if legacy_vault().and_then(|e| e.get_password().ok()).is_some() {
            let _ = v.set_password("");
        } else {
            let _ = v.delete_credential();
        }
    }
}

/// مفتاح صالح ورقم الحساب (يجدد المفتاح لو خلص). None = مو داخل، أو الدخول انتهى.
fn access(http: &dyn Http) -> Option<(String, String)> {
    if let Some((tok, acc, until)) = ACCESS.lock().ok().and_then(|a| a.clone())
        && now() < until {
            return Some((tok, acc));
        }
    let s = saved()?;
    match token(http, &format!("grant_type=refresh_token&refresh_token={}&token_type=eg1", encode(&s.refresh))) {
        Ok(t) => {
            keep(&t, Some(s.name));
            Some((t.access_token, t.account_id))
        }
        Err(e) => {
            crate::errlog::log("epic", &format!("sign-in expired: {e}"));
            None
        }
    }
}

// ---------- الإنجازات ----------

const SCHEMA_QUERY: &str = "query Achievement($SandboxId: String!, $Locale: String!) { Achievement { productAchievementsRecordBySandbox(sandboxId: $SandboxId, locale: $Locale) { productId totalAchievements achievements { achievement { name hidden unlockedDisplayName lockedDisplayName unlockedDescription lockedDescription unlockedIconLink lockedIconLink rarity { percent } } } } } }";
const PLAYER_QUERY: &str = "query playerProfileAchievementsByProductId($EpicAccountId: String!, $ProductId: String!) { PlayerProfile { playerProfile(epicAccountId: $EpicAccountId) { productAchievements(productId: $ProductId) { ... on PlayerProductAchievementsResponseSuccess { data { totalUnlocked playerAchievements { playerAchievement { achievementName unlocked unlockDate } } } } } } } }";

fn graphql(http: &dyn Http, query: &str, variables: serde_json::Value, bearer: Option<&str>) -> Result<String, String> {
    let body = serde_json::json!({ "query": query, "variables": variables }).to_string();
    let auth = bearer.map(|t| format!("bearer {t}"));
    let mut headers = vec![("Content-Type", "application/json"), ("User-Agent", AGENT)];
    if let Some(a) = auth.as_deref() {
        headers.push(("Authorization", a));
    }
    http.post(GRAPHQL, &headers, &body)
}

/// رد أسماء الإنجازات: (رقم المنتج، القائمة كلها مقفلة). دالة صافية.
pub fn parse_schema(body: &str) -> Option<(String, Vec<Achievement>)> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let rec = &v["data"]["Achievement"]["productAchievementsRecordBySandbox"];
    let product = rec["productId"].as_str()?.to_string();
    let s = |x: &serde_json::Value| x.as_str().unwrap_or_default().to_string();
    let list = rec["achievements"]
        .as_array()?
        .iter()
        .filter_map(|w| {
            let a = &w["achievement"];
            let name = s(&a["unlockedDisplayName"]);
            Some(Achievement {
                api: a["name"].as_str()?.to_string(),
                name: if name.is_empty() { s(&a["lockedDisplayName"]) } else { name },
                desc: {
                    let d = s(&a["unlockedDescription"]);
                    if d.is_empty() { s(&a["lockedDescription"]) } else { d }
                },
                icon: a["unlockedIconLink"].as_str().filter(|x| !x.is_empty()).map(String::from),
                icon_gray: a["lockedIconLink"].as_str().filter(|x| !x.is_empty()).map(String::from),
                hidden: a["hidden"].as_bool().unwrap_or(false),
                percent: a["rarity"]["percent"].as_f64(),
                ..Default::default()
            })
        })
        .collect();
    Some((product, list))
}

/// رد اللي فتحته: اسم الإنجاز -> متى (ثواني يونكس). None = الرد فيه خطأ (ملف خاص أو الدخول خلص). دالة صافية.
pub fn parse_player(body: &str) -> Option<BTreeMap<String, Option<u64>>> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let data = &v["data"]["PlayerProfile"]["playerProfile"]["productAchievements"]["data"];
    if data.is_null() {
        // لعبة ما لعبتها أبد ترجع فاضي بدون خطأ
        return v["errors"].as_array().is_none_or(|e| e.is_empty()).then(BTreeMap::new);
    }
    Some(
        data["playerAchievements"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|w| {
                        let p = &w["playerAchievement"];
                        p["unlocked"].as_bool().filter(|u| *u)?;
                        Some((p["achievementName"].as_str()?.to_string(), p["unlockDate"].as_str().and_then(iso_seconds)))
                    })
                    .collect()
            })
            .unwrap_or_default(),
    )
}

/// "2024-05-01T12:34:56.789Z" -> ثواني يونكس. دالة صافية.
pub fn iso_seconds(text: &str) -> Option<u64> {
    let (date, time) = text.split_once('T')?;
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.trim_end_matches('Z').split(':');
    let (h, mi) = (t.next()?.parse::<i64>().ok()?, t.next()?.parse::<i64>().ok()?);
    let sec = t.next().and_then(|s| s.split('.').next()?.get(..2)?.parse::<i64>().ok()).unwrap_or(0);
    // أيام من 1970 (خوارزمية Howard Hinnant)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + h * 3600 + mi * 60 + sec).ok()
}

const SCHEMA_CACHE: &str = "epic-achievements.json";
const SCHEMA_AGE: u64 = 7 * 24 * 3600;

/// أسماء إنجازات اللعبة (تنحفظ أسبوع).
fn schema(http: &dyn Http, namespace: &str, arabic: bool) -> Option<(String, Vec<Achievement>)> {
    let locale = if arabic { "ar" } else { "en-US" };
    let key = format!("{namespace}:{locale}");
    let mut cache: BTreeMap<String, (u64, String, Vec<Achievement>)> = util::read_json(SCHEMA_CACHE).unwrap_or_default();
    if let Some((at, product, list)) = cache.get(&key)
        && now().saturating_sub(*at) < SCHEMA_AGE {
            return (!list.is_empty()).then(|| (product.clone(), list.clone()));
        }
    let body = graphql(http, SCHEMA_QUERY, serde_json::json!({ "SandboxId": namespace, "Locale": locale }), None).ok()?;
    let (product, list) = parse_schema(&body).unwrap_or_default();
    cache.insert(key, (now(), product.clone(), list.clone()));
    let _ = util::write_json(SCHEMA_CACHE, &cache);
    (!list.is_empty()).then_some((product, list))
}

/// رقم لعبة Epic (namespace) من رابط تشغيلها `com.epicgames.launcher://apps/<ns>%3A<item>%3A<app>`. دالة صافية.
pub fn namespace_from_uri(uri: &str) -> Option<String> {
    let rest = uri.split("/apps/").nth(1)?;
    let rest = rest.split('?').next()?;
    let parts: Vec<&str> = rest.split("%3A").collect();
    (parts.len() == 3 && !parts[0].is_empty()).then(|| parts[0].to_string())
}

/// كؤوس لعبة Epic. None = مو داخل Epic، أو اللعبة ما فيها إنجازات.
pub fn for_namespace(http: &dyn Http, namespace: &str, arabic: bool) -> Option<Achievements> {
    let (token, account) = access(http)?;
    let (product, mut list) = schema(http, namespace, arabic)?;
    let body = graphql(http, PLAYER_QUERY, serde_json::json!({ "EpicAccountId": account, "ProductId": product }), Some(&token)).ok()?;
    let open = parse_player(&body)?;
    for a in list.iter_mut() {
        if let Some(at) = open.get(&a.api) {
            a.unlocked = true;
            a.at = *at;
        }
    }
    Some(Achievements {
        total: list.len(),
        unlocked: list.iter().filter(|a| a.unlocked).count(),
        account: account_name(),
        list,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_schema_and_player() {
        let schema = r#"{"data":{"Achievement":{"productAchievementsRecordBySandbox":{"productId":"p1","totalAchievements":2,"achievements":[
            {"achievement":{"name":"A1","hidden":false,"unlockedDisplayName":"First","lockedDisplayName":"???","unlockedDescription":"Do it","lockedDescription":"","unlockedIconLink":"https://x/u.png","lockedIconLink":"https://x/l.png","rarity":{"percent":4.5}}},
            {"achievement":{"name":"A2","hidden":true,"unlockedDisplayName":"","lockedDisplayName":"Secret","unlockedDescription":"","lockedDescription":"Hidden","unlockedIconLink":"","lockedIconLink":"","rarity":{"percent":60}}}]}}}}"#;
        let (product, list) = parse_schema(schema).unwrap();
        assert_eq!(product, "p1");
        assert_eq!(list[0].name, "First");
        assert_eq!(list[0].percent, Some(4.5));
        assert_eq!(list[1].name, "Secret");
        assert!(list[1].hidden && list[1].icon.is_none());

        let player = r#"{"data":{"PlayerProfile":{"playerProfile":{"productAchievements":{"data":{"totalUnlocked":1,"playerAchievements":[
            {"playerAchievement":{"achievementName":"A1","unlocked":true,"unlockDate":"2024-05-01T12:34:56.789Z"}},
            {"playerAchievement":{"achievementName":"A2","unlocked":false,"unlockDate":null}}]}}}}}}"#;
        let open = parse_player(player).unwrap();
        assert_eq!(open.len(), 1);
        assert_eq!(open.get("A1"), Some(&Some(1_714_566_896)));
        // ما لعبتها: فاضي. خطأ: None
        assert_eq!(parse_player(r#"{"data":{"PlayerProfile":{"playerProfile":{"productAchievements":{}}}}}"#), Some(BTreeMap::new()));
        assert_eq!(parse_player(r#"{"errors":[{"message":"private"}],"data":{"PlayerProfile":null}}"#), None);
    }

    #[test]
    fn dates_namespace_and_login() {
        assert_eq!(iso_seconds("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(iso_seconds("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(namespace_from_uri("com.epicgames.launcher://apps/ns1%3Aitem%3AApp?action=launch&silent=true").as_deref(), Some("ns1"));
        assert_eq!(namespace_from_uri("com.epicgames.launcher://apps/App?action=launch"), None);
        assert!(login_url().starts_with("https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect"));
    }
}
