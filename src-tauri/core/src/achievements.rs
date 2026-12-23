//! إنجازات Steam للعبة: من ملفات Steam نفسه على الجهاز (`appcache\stats`)، بدون مفتاح ولا تسجيل دخول.
//! - `UserGameStatsSchema_<لعبة>.bin`: أسماء الإنجازات ووصفها وأيقوناتها (وبالعربي لو اللعبة فيها).
//! - `UserGameStats_<حساب>_<لعبة>.bin`: وش فتحت ومتى (Steam يحدّثه لما تلعب).
//!
//! ونسبة اللاعبين اللي فتحوا كل إنجاز من Steam (عام، بدون مفتاح)، عشان «أسهل اللي باقية لك».

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// قيمة من ملف KeyValues الثنائي حق Steam.
#[derive(Debug, Clone, PartialEq)]
pub enum Kv {
    Map(BTreeMap<String, Kv>),
    Str(String),
    Int(i64),
    Float(f32),
}

impl Kv {
    pub fn get(&self, key: &str) -> Option<&Kv> {
        match self {
            Kv::Map(m) => m.get(key),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Kv::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn int(&self) -> Option<i64> {
        match self {
            Kv::Int(i) => Some(*i),
            Kv::Str(s) => s.parse().ok(),
            _ => None,
        }
    }
    pub fn map(&self) -> Option<&BTreeMap<String, Kv>> {
        match self {
            Kv::Map(m) => Some(m),
            _ => None,
        }
    }
}

/// يقرا KeyValues الثنائي (نوع بايت، اسم ينتهي بصفر، قيمة). دالة صافية.
pub fn parse_kv(bytes: &[u8]) -> Option<Kv> {
    fn cstr(b: &[u8], i: &mut usize) -> Option<String> {
        let end = b.get(*i..)?.iter().position(|&c| c == 0)? + *i;
        let s = String::from_utf8_lossy(&b[*i..end]).into_owned();
        *i = end + 1;
        Some(s)
    }
    fn map(b: &[u8], i: &mut usize, depth: usize) -> Option<BTreeMap<String, Kv>> {
        if depth > 32 {
            return None;
        }
        let mut out = BTreeMap::new();
        while *i < b.len() {
            let t = b[*i];
            *i += 1;
            if t == 0x08 || t == 0x0B {
                return Some(out);
            }
            let name = cstr(b, i)?;
            let value = match t {
                0x00 => Kv::Map(map(b, i, depth + 1)?),
                0x01 => Kv::Str(cstr(b, i)?),
                0x02 | 0x04 | 0x06 => {
                    let v = i32::from_le_bytes(b.get(*i..*i + 4)?.try_into().ok()?);
                    *i += 4;
                    Kv::Int(v as i64)
                }
                0x03 => {
                    let v = f32::from_le_bytes(b.get(*i..*i + 4)?.try_into().ok()?);
                    *i += 4;
                    Kv::Float(v)
                }
                0x07 | 0x0A => {
                    let v = u64::from_le_bytes(b.get(*i..*i + 8)?.try_into().ok()?);
                    *i += 8;
                    Kv::Int(v as i64)
                }
                _ => return None,
            };
            out.insert(name, value);
        }
        Some(out)
    }
    let mut i = 0;
    map(bytes, &mut i, 0).map(Kv::Map)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Achievement {
    pub api: String,
    pub name: String,
    pub desc: String,
    /// الأيقونة الملوّنة (حتى لو ما فتحته، والواجهة تخليها رمادية).
    pub icon: Option<String>,
    /// أيقونة Steam الرمادية (لو ما فتحته).
    pub icon_gray: Option<String>,
    pub hidden: bool,
    pub unlocked: bool,
    /// متى فتحته (ثواني يونكس).
    pub at: Option<u64>,
    /// كم % من اللاعبين فتحوه.
    pub percent: Option<f64>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Achievements {
    pub total: usize,
    pub unlocked: usize,
    /// اسم الحساب اللي فيه هالإنجازات.
    pub account: Option<String>,
    pub list: Vec<Achievement>,
}

/// النص بلغة المستخدم لو موجود، وإلا بالإنجليزي. `display.name` ممكن يكون نص أو قائمة لغات.
fn localized(v: Option<&Kv>, arabic: bool) -> String {
    match v {
        Some(Kv::Str(s)) => s.clone(),
        Some(Kv::Map(m)) => {
            let pick = |k: &str| m.get(k).and_then(|x| x.str()).filter(|s| !s.is_empty()).map(String::from);
            (if arabic { pick("arabic") } else { None }).or_else(|| pick("english")).or_else(|| m.values().find_map(|x| x.str().map(String::from))).unwrap_or_default()
        }
        _ => String::new(),
    }
}

/// من الـ schema وملف المستخدم إلى قائمة الإنجازات. دالة صافية.
pub fn build(app_id: &str, schema: &Kv, user: Option<&Kv>, arabic: bool) -> Vec<Achievement> {
    let Some(stats) = schema.get(app_id).and_then(|a| a.get("stats")).and_then(|s| s.map()) else { return Vec::new() };
    let cache = user.and_then(|u| u.get("cache"));
    let mut out = Vec::new();
    for (stat_id, stat) in stats {
        let Some(bits) = stat.get("bits").and_then(|b| b.map()) else { continue };
        let saved = cache.and_then(|c| c.get(stat_id));
        let data = saved.and_then(|s| s.get("data")).and_then(|d| d.int()).unwrap_or(0) as u32;
        let times = saved.and_then(|s| s.get("AchievementTimes"));
        let mut list: Vec<(u32, &Kv)> = bits.iter().filter_map(|(k, v)| Some((k.parse::<u32>().ok()?, v))).collect();
        list.sort_by_key(|(bit, _)| *bit);
        for (bit, ach) in list {
            let display = ach.get("display");
            let unlocked = bit < 32 && data & (1 << bit) != 0;
            let at = times.and_then(|t| t.get(&bit.to_string())).and_then(|t| t.int()).filter(|t| *t > 0).map(|t| t as u64);
            let url = |key: &str| display.and_then(|d| d.get(key)).and_then(|i| i.str()).filter(|s| !s.is_empty()).map(|f| format!("https://shared.fastly.steamstatic.com/community_assets/images/apps/{app_id}/{f}"));
            let (icon, icon_gray) = (url("icon"), url("icon_gray"));
            out.push(Achievement {
                api: ach.get("name").and_then(|n| n.str()).unwrap_or_default().to_string(),
                name: localized(display.and_then(|d| d.get("name")), arabic),
                desc: localized(display.and_then(|d| d.get("desc")), arabic),
                icon,
                icon_gray,
                hidden: display.and_then(|d| d.get("hidden")).and_then(|h| h.int()).unwrap_or(0) != 0,
                unlocked,
                at: if unlocked { at } else { None },
                percent: None,
            });
        }
    }
    out
}

/// نسبة اللاعبين لكل إنجاز (اسمه الداخلي -> %). دالة صافية.
pub fn parse_percentages(body: &str) -> BTreeMap<String, f64> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    value["achievementpercentages"]["achievements"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|a| {
                    let p = a["percent"].as_f64().or_else(|| a["percent"].as_str()?.parse().ok())?;
                    Some((a["name"].as_str()?.to_string(), p))
                })
                .collect()
        })
        .unwrap_or_default()
}

const PERCENT_CACHE: &str = "achievement-percent.json";
const PERCENT_AGE: u64 = 7 * 24 * 3600;

pub(crate) fn percentages(http: &dyn Http, app_id: &str) -> BTreeMap<String, f64> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut cache: BTreeMap<String, (u64, BTreeMap<String, f64>)> = util::read_json(PERCENT_CACHE).unwrap_or_default();
    if let Some((at, p)) = cache.get(app_id).filter(|(at, _)| now.saturating_sub(*at) < PERCENT_AGE) {
        let _ = at;
        return p.clone();
    }
    let url = format!("https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v0002/?gameid={app_id}");
    let Ok(body) = http.get(&url, &[("User-Agent", "MESH-Launcher/0.1")]) else {
        return cache.get(app_id).map(|(_, p)| p.clone()).unwrap_or_default();
    };
    let p = parse_percentages(&body);
    cache.insert(app_id.to_string(), (now, p.clone()));
    let _ = util::write_json(PERCENT_CACHE, &cache);
    p
}

/// النسخة فيها قراءة الإنجازات من ملفات الجهاز؟ (ميزة local-ach)
pub const HAS_LOCAL: bool = cfg!(feature = "local-ach");

/// أسماء إنجازات اللعبة من Steam على الجهاز، كلها مقفلة (لو Steam حمّل وصفها قبل).
pub fn schema_only(app_id: &str, arabic: bool) -> Vec<Achievement> {
    let Some(dir) = crate::steam::steam_root().map(|r| r.join("appcache").join("stats")) else { return Vec::new() };
    let Some(schema) = std::fs::read(dir.join(format!("UserGameStatsSchema_{app_id}.bin"))).ok().and_then(|b| parse_kv(&b)) else { return Vec::new() };
    build(app_id, &schema, None, arabic)
}

/// الإنجازات المفتوحة في أي حساب على الجهاز (أسماؤها الداخلية). للكؤوس: اللي عندك في حساب ما يتكرر في الثاني.
pub fn unlocked_any_account(app_id: &str) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let Some(dir) = crate::steam::steam_root().map(|r| r.join("appcache").join("stats")) else { return out };
    let Some(schema) = std::fs::read(dir.join(format!("UserGameStatsSchema_{app_id}.bin"))).ok().and_then(|b| parse_kv(&b)) else { return out };
    let suffix = format!("_{app_id}.bin");
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !(name.starts_with("UserGameStats_") && name.ends_with(&suffix)) {
            continue;
        }
        let Some(user) = std::fs::read(entry.path()).ok().and_then(|b| parse_kv(&b)) else { continue };
        out.extend(build(app_id, &schema, Some(&user), false).into_iter().filter(|a| a.unlocked).map(|a| a.api));
    }
    out
}

/// إنجازات لعبة Steam. لو أكثر من حساب عنده ملف لها، ناخذ اللي فاتح أكثر. None = اللعبة ما فيها إنجازات (أو Steam ما حمّلها بعد).
pub fn for_app(http: &dyn Http, app_id: &str) -> Option<Achievements> {
    for_app_in(http, app_id, !util::is_en())
}

/// نفس `for_app` بلغة محددة (الكؤوس دايم إنجليزي).
pub fn for_app_in(http: &dyn Http, app_id: &str, arabic: bool) -> Option<Achievements> {
    let dir = crate::steam::steam_root()?.join("appcache").join("stats");
    let schema = parse_kv(&std::fs::read(dir.join(format!("UserGameStatsSchema_{app_id}.bin"))).ok()?)?;
    let suffix = format!("_{app_id}.bin");
    // كل حساب على الجهاز عنده ملف لهاللعبة
    let mut best: Option<(Option<u32>, Vec<Achievement>)> = None;
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(account) = name.strip_prefix("UserGameStats_").and_then(|r| r.strip_suffix(&suffix)).and_then(|a| a.parse::<u32>().ok()) else { continue };
            let Some(user) = std::fs::read(entry.path()).ok().and_then(|b| parse_kv(&b)) else { continue };
            let list = build(app_id, &schema, Some(&user), arabic);
            let count = list.iter().filter(|a| a.unlocked).count();
            if best.as_ref().is_none_or(|(_, b)| count > b.iter().filter(|a| a.unlocked).count()) {
                best = Some((Some(account), list));
            }
        }
    }
    let (account, mut list) = best.unwrap_or_else(|| (None, build(app_id, &schema, None, arabic)));
    if list.is_empty() {
        return None;
    }
    let percent = percentages(http, app_id);
    for a in list.iter_mut() {
        a.percent = percent.get(&a.api).copied();
    }
    Some(Achievements {
        total: list.len(),
        unlocked: list.iter().filter(|a| a.unlocked).count(),
        account: account.and_then(crate::steam_owned::account_name),
        list,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// يبني KeyValues ثنائي صغير للاختبار.
    fn kv(entries: &[(&str, KvIn)]) -> Vec<u8> {
        let mut b = Vec::new();
        for (name, value) in entries {
            match value {
                KvIn::Map(inner) => {
                    b.push(0x00);
                    b.extend(name.as_bytes());
                    b.push(0);
                    b.extend(kv(inner));
                }
                KvIn::Str(s) => {
                    b.push(0x01);
                    b.extend(name.as_bytes());
                    b.push(0);
                    b.extend(s.as_bytes());
                    b.push(0);
                }
                KvIn::Int(i) => {
                    b.push(0x02);
                    b.extend(name.as_bytes());
                    b.push(0);
                    b.extend(i.to_le_bytes());
                }
            }
        }
        b.push(0x08);
        b
    }
    enum KvIn<'a> {
        Map(Vec<(&'a str, KvIn<'a>)>),
        Str(&'a str),
        Int(i32),
    }
    use KvIn::*;

    fn ach<'a>(api: &'a str, en: &'a str, ar: &'a str) -> KvIn<'a> {
        Map(vec![
            ("name", Str(api)),
            ("display", Map(vec![("name", Map(vec![("english", Str(en)), ("arabic", Str(ar))])), ("desc", Map(vec![("english", Str("Do it."))])), ("hidden", Int(0)), ("icon", Str("on.jpg")), ("icon_gray", Str("off.jpg"))])),
        ])
    }

    #[test]
    fn reads_unlocked_achievements() {
        let schema = kv(&[("620", Map(vec![("stats", Map(vec![
            ("1", Map(vec![("type", Str("INT")), ("name", Str("STAT_X"))])),
            ("3", Map(vec![("bits", Map(vec![("0", ach("ACH_A", "First", "الأول")), ("1", ach("ACH_B", "Second", "")), ("18", ach("ACH_C", "Third", ""))]))])),
        ]))]))]);
        let user = kv(&[("cache", Map(vec![("crc", Int(1)), ("3", Map(vec![("data", Int((1 << 0) | (1 << 18))), ("AchievementTimes", Map(vec![("0", Int(1_795_487_964)), ("18", Int(1_795_532_747))]))]))]))]);
        let schema = parse_kv(&schema).unwrap();
        let user = parse_kv(&user).unwrap();
        let list = build("620", &schema, Some(&user), true);
        assert_eq!(list.len(), 3, "the plain stat isn't an achievement");
        assert_eq!((list[0].name.as_str(), list[0].unlocked, list[0].at), ("الأول", true, Some(1_795_487_964)));
        assert_eq!((list[1].name.as_str(), list[1].unlocked), ("Second", false), "empty arabic falls back to english");
        assert!(list[1].icon.as_deref().unwrap().ends_with("/620/on.jpg"));
        assert!(list[1].icon_gray.as_deref().unwrap().ends_with("/620/off.jpg"));
        assert!(list[2].unlocked);
        assert_eq!(build("620", &schema, None, false).iter().filter(|a| a.unlocked).count(), 0);
        assert!(parse_kv(&[0x01, b'a']).is_none(), "cut-off file");
    }

    #[test]
    fn reads_global_percentages() {
        let p = parse_percentages(r#"{"achievementpercentages":{"achievements":[{"name":"ACH.A","percent":"74.0"},{"name":"ACH.B","percent":12.5}]}}"#);
        assert_eq!(p.get("ACH.A"), Some(&74.0));
        assert_eq!(p.get("ACH.B"), Some(&12.5));
    }
}

#[cfg(test)]
mod real_files {
    struct Offline;
    impl crate::igdb::Http for Offline {
        fn get(&self, _: &str, _: &[(&str, &str)]) -> Result<String, String> {
            Err("offline".into())
        }
        fn post(&self, _: &str, _: &[(&str, &str)], _: &str) -> Result<String, String> {
            Err("offline".into())
        }
        fn final_url(&self, _: &str, _: &[(&str, &str)]) -> Result<String, String> {
            Err("offline".into())
        }
    }

    /// يقرا ملفات Steam الحقيقية على هالجهاز (يدوي: cargo test -- --ignored real_steam_achievements --nocapture).
    #[test]
    #[ignore]
    fn real_steam_achievements() {
        let app = std::env::var("ACH_APP").unwrap_or_else(|_| "4348910".into());
        let a = super::for_app(&Offline, &app).expect("no achievements");
        println!("{} of {} unlocked; first: {:?}", a.unlocked, a.total, a.list.first().map(|x| (&x.name, x.unlocked)));
        assert!(a.total > 0);
    }
}

#[cfg(test)]
mod all_real_files {
    /// يقرا كل ملفات إنجازات Steam على الجهاز (يدوي: cargo test -- --ignored every_real_schema --nocapture).
    #[test]
    #[ignore]
    fn every_real_schema() {
        let dir = crate::steam::steam_root().unwrap().join("appcache").join("stats");
        let (mut ok, mut bad, mut with_ach, mut users, mut users_bad) = (0, Vec::new(), 0, 0, 0);
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let bytes = std::fs::read(entry.path()).unwrap_or_default();
            if let Some(app) = name.strip_prefix("UserGameStatsSchema_").and_then(|r| r.strip_suffix(".bin")) {
                match super::parse_kv(&bytes) {
                    Some(kv) => {
                        ok += 1;
                        if !super::build(app, &kv, None, false).is_empty() {
                            with_ach += 1;
                        }
                    }
                    None => bad.push(app.to_string()),
                }
            } else if name.starts_with("UserGameStats_") {
                users += 1;
                if super::parse_kv(&bytes).is_none() {
                    users_bad += 1;
                }
            }
        }
        println!("schemas ok {ok}, with achievements {with_ach}, unreadable {}: {:?}; user files {users}, unreadable {users_bad}", bad.len(), bad.iter().take(10).collect::<Vec<_>>());
        assert!(bad.is_empty() && users_bad == 0);
    }
}
