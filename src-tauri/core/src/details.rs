//! تفاصيل اللعبة لصفحتها: وصف، أنواع، المطور، تاريخ النزول، صور، وتريلر. من متجر Steam (مجاني بدون مفتاح).
//!
//! - لعبة Steam: رقمها معروف.
//! - غيرها (Epic وغيره): ندور نفس اللعبة في متجر Steam باسمها (`storesearch`). لو ما لقينا تطابق واضح نرجع فاضي.
//! - الرد ينحفظ في `game-details.json` لكل لعبة ولغة، ويتجدد كل 30 يوم.

use crate::game::Game;
use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FILE: &str = "game-details.json";
const AGENT: (&str, &str) = ("User-Agent", "MESH-Launcher/0.1");
const MAX_AGE_DAYS: i64 = 30;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Trailer {
    pub name: String,
    /// رابط HLS (m3u8). الواجهة تشغله بـ hls.js.
    pub hls: String,
    pub thumbnail: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    /// رقم اللعبة في Steam (لصورها العريضة لو اللعبة من متجر ثاني).
    pub steam_id: String,
    pub description: String,
    pub genres: Vec<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub release: Option<String>,
    pub metacritic: Option<u32>,
    /// روابط الصور بالحجم الكامل.
    pub screenshots: Vec<String>,
    pub trailers: Vec<Trailer>,
    /// يوم الجلب (YYYY-MM-DD).
    pub fetched: String,
    /// اللعبة مو في Steam وسألنا IGDB عن صورها العريضة (عشان ما نعيد كل مرة).
    #[serde(default)]
    pub igdb_tried: bool,
    /// جرّبنا المصادر الجديدة (Microsoft DisplayCatalog و PCGamingWiki).
    #[serde(default)]
    pub meta_v2: bool,
}

/// فيه شي نعرضه؟ (من Steam أو Microsoft Store أو PCGamingWiki أو صور IGDB)
fn useful(d: &Details) -> bool {
    !d.steam_id.is_empty() || !d.screenshots.is_empty() || !d.description.is_empty() || !d.developers.is_empty()
}

/// صور عريضة من IGDB للعبة اللي مو في Steam (مثل Bloodborne)، لو مفتاح IGDB محفوظ على الجهاز.
fn igdb_images(http: &dyn Http, name: &str) -> Vec<String> {
    let Some(creds) = crate::secrets::load() else { return Vec::new() };
    let Ok(client) = crate::igdb::Client::connect(http, &creds) else { return Vec::new() };
    let Some(id) = client.by_name(name).ok().and_then(|ids| ids.first().copied()) else { return Vec::new() };
    client.wide_images(id).unwrap_or_default()
}

/// يشيل وسوم HTML ويفك أشهر الرموز. دالة صافية.
pub fn plain_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// من رد `appdetails`. دالة صافية.
pub fn parse_details(body: &str, app_id: &str, today: &str) -> Option<Details> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let entry = value.get(app_id)?;
    if entry.get("success")?.as_bool() != Some(true) {
        return None;
    }
    let data = entry.get("data")?;
    let strings = |key: &str| -> Vec<String> {
        data.get(key)
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect())
            .unwrap_or_default()
    };
    let genres = data
        .get("genres")
        .and_then(|g| g.as_array())
        .map(|a| a.iter().filter_map(|g| g.get("description")?.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let screenshots = data
        .get("screenshots")
        .and_then(|s| s.as_array())
        .map(|a| a.iter().filter_map(|s| s.get("path_full")?.as_str().map(String::from)).take(12).collect())
        .unwrap_or_default();
    let trailers = data
        .get("movies")
        .and_then(|m| m.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    Some(Trailer {
                        name: m.get("name")?.as_str()?.to_string(),
                        hls: m.get("hls_h264")?.as_str()?.to_string(),
                        thumbnail: m.get("thumbnail").and_then(|t| t.as_str()).unwrap_or_default().to_string(),
                    })
                })
                .take(4)
                .collect()
        })
        .unwrap_or_default();
    Some(Details {
        igdb_tried: false,
        meta_v2: true,
        steam_id: app_id.to_string(),
        description: plain_text(data.get("short_description").and_then(|d| d.as_str()).unwrap_or_default()),
        genres,
        developers: strings("developers"),
        publishers: strings("publishers"),
        release: data
            .get("release_date")
            .and_then(|r| r.get("date"))
            .and_then(|d| d.as_str())
            .filter(|d| !d.is_empty())
            .map(String::from),
        metacritic: data.get("metacritic").and_then(|m| m.get("score")).and_then(|s| s.as_u64()).map(|s| s as u32),
        screenshots,
        trailers,
        fetched: today.to_string(),
    })
}

/// اسم مبسط للمقارنة: حروف وأرقام بس، بدون ™ و® والرموز.
fn simple(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// من رد `storesearch`: رقم اللعبة اللي اسمها نفس الاسم (بعد التبسيط). دالة صافية.
pub fn match_search(body: &str, name: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let wanted = simple(name);
    value.get("items")?.as_array()?.iter().find_map(|item| {
        let found = simple(item.get("name")?.as_str()?);
        (found == wanted).then(|| item.get("id")?.as_u64().map(|id| id.to_string()))?
    })
}

fn steam_id_for(http: &dyn Http, game: &Game) -> Option<String> {
    if game.platform == "steam" {
        return Some(game.platform_id.clone());
    }
    let clean = crate::stores::clean_store_title(&game.name);
    steam_id_by_name(http, &clean).ok().flatten()
}

/// رقم اللعبة في متجر Steam من اسمها. Err = ما وصلنا لـ Steam، Ok(None) = ما فيه لعبة بنفس الاسم.
pub fn steam_id_by_name(http: &dyn Http, name: &str) -> Result<Option<String>, String> {
    let cleaned = crate::stores::clean_store_title(name);
    let term: String = cleaned.chars().filter(|c| !matches!(c, '™' | '®' | '©')).collect();
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        urlencoding_light(&term)
    );
    Ok(match_search(&http.get(&url, &[AGENT])?, &cleaned))
}

/// ترميز بسيط للرابط (المسافات والرموز).
fn urlencoding_light(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn days_between(a: &str, b: &str) -> i64 {
    let days = |d: &str| -> Option<i64> {
        let mut parts = d.split('-').map(|p| p.parse::<i64>().ok());
        let (y, m, day) = (parts.next()??, parts.next()??, parts.next()??);
        Some(y * 372 + m * 31 + day)
    };
    match (days(a), days(b)) {
        (Some(x), Some(y)) => (y - x).abs(),
        _ => i64::MAX,
    }
}

/// شبكة تتذكر لو أي طلب فشل، عشان ما نحفظ «ما لقينا» والنت مقطوع.
struct Watched<'a> {
    http: &'a dyn Http,
    failed: std::cell::Cell<bool>,
}

impl Watched<'_> {
    fn note(&self, reply: Result<String, String>) -> Result<String, String> {
        if reply.is_err() {
            self.failed.set(true);
        }
        reply
    }
}

impl Http for Watched<'_> {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
        self.note(self.http.get(url, headers))
    }
    fn post(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<String, String> {
        self.note(self.http.post(url, headers, body))
    }
    fn final_url(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
        self.note(self.http.final_url(url, headers))
    }
}

/// تفاصيل اللعبة: من الحفظ لو جديدة، وإلا من المتجر (Steam -> Microsoft Store لألعاب Xbox -> PCGamingWiki -> IGDB).
pub fn for_game(http: &dyn Http, game: &Game) -> Option<Details> {
    let lang = if util::is_en() { "english" } else { "arabic" };
    let key = format!("{}|{lang}", game.id);
    let mut cache: BTreeMap<String, Details> = util::read_json(FILE).unwrap_or_default();
    let today = util::today();
    // «ما لقينا» قديم (قبل إضافة مصادر Xbox و PCGW): نعيد المحاولة مرة وحدة بس.
    if let Some(found) = cache
        .get(&key)
        .filter(|d| days_between(&d.fetched, &today) < MAX_AGE_DAYS && (useful(d) || d.meta_v2 || (game.platform == "steam" && d.igdb_tried)))
    {
        return useful(found).then(|| found.clone());
    }
    let watched = Watched { http, failed: std::cell::Cell::new(false) };
    let http: &dyn Http = &watched;
    let clean_name = crate::stores::clean_store_title(&game.name);
    let details = steam_id_for(http, game)
        .and_then(|id| {
            let url = format!("https://store.steampowered.com/api/appdetails?appids={id}&l={lang}");
            parse_details(&http.get(&url, &[AGENT]).ok()?, &id, &today)
        })
        .or_else(|| {
            // لألعاب Xbox: نجيب التفاصيل والصور مباشرة من متجر Microsoft الرسمي
            if game.platform == "xbox"
                && let Some(store_id) = crate::stores::xbox_store_id(&game.id)
                    && let Some(ms) = crate::store_meta::ms_details_for(http, &store_id, &today) {
                        return Some(ms);
                    }
            None
        })
        .or_else(|| {
            // للألعاب اللي برا Steam (مثل VALORANT، League of Legends، World of Warcraft، Diablo III، Silent Hill 4):
            // نجيب الوصف والمطور والناشر والأنواع والتقييم من PCGamingWiki، ونكمّل الصور العريضة من IGDB إن وُجدت.
            let mut pcgw = crate::store_meta::pcgw_details_for(http, &clean_name, &today);
            if let Some(ref mut d) = pcgw {
                if d.screenshots.is_empty() {
                    d.screenshots = igdb_images(http, &clean_name);
                }
                d.igdb_tried = true;
                d.meta_v2 = true;
                return pcgw;
            }
            let shots = igdb_images(http, &clean_name);
            (!shots.is_empty()).then(|| Details { screenshots: shots, fetched: today.clone(), igdb_tried: true, meta_v2: true, ..Default::default() })
        });
    if details.is_none() && watched.failed.get() {
        return None;
    }
    // نحفظ حتى «ما لقينا» عشان ما نسأل كل مرة تنفتح الصفحة.
    cache.insert(key, details.clone().unwrap_or(Details { fetched: today, igdb_tried: true, meta_v2: true, ..Default::default() }));
    let _ = util::write_json(FILE, &cache);
    details
}

/// ينسى تفاصيل لعبة (بعد ما تغيّر اسمها) عشان تنجاب من جديد.
pub fn forget(id: &str) {
    let mut cache: BTreeMap<String, Details> = util::read_json(FILE).unwrap_or_default();
    let before = cache.len();
    let prefix = format!("{id}|");
    cache.retain(|k, _| !k.starts_with(&prefix));
    if cache.len() != before {
        let _ = util::write_json(FILE, &cache);
    }
}

/// تفاصيل أي لعبة في متجر Steam برقمها (لألعاب قائمة الرغبات اللي مو في مكتبتك).
pub fn for_steam_app(http: &dyn Http, app_id: &str) -> Option<Details> {
    if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let lang = if util::is_en() { "english" } else { "arabic" };
    let key = format!("steam-app:{app_id}|{lang}");
    let mut cache: BTreeMap<String, Details> = util::read_json(FILE).unwrap_or_default();
    let today = util::today();
    if let Some(found) = cache.get(&key).filter(|d| days_between(&d.fetched, &today) < MAX_AGE_DAYS) {
        return useful(found).then(|| found.clone());
    }
    let url = format!("https://store.steampowered.com/api/appdetails?appids={app_id}&l={lang}");
    let details = http.get(&url, &[AGENT]).ok().and_then(|body| parse_details(&body, app_id, &today));
    cache.insert(key, details.clone().unwrap_or(Details { fetched: today, ..Default::default() }));
    let _ = util::write_json(FILE, &cache);
    details
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_store_html() {
        assert_eq!(plain_text("<b>Hello</b> &quot;world&quot; &amp; <br>more"), "Hello \"world\" & more");
    }

    #[test]
    fn reads_store_details() {
        let body = r#"{"870780":{"success":true,"data":{"short_description":"A <i>supernatural</i> game.","genres":[{"id":"1","description":"Action"}],"developers":["Remedy"],"publishers":["Remedy"],"release_date":{"date":"27 Aug, 2020"},"metacritic":{"score":85},"screenshots":[{"path_full":"https://x/1.jpg"}],"movies":[{"name":"Trailer","thumbnail":"https://x/t.jpg","hls_h264":"https://x/m.m3u8"}]}}}"#;
        let d = parse_details(body, "870780", "2026-11-18").unwrap();
        assert_eq!(d.description, "A supernatural game.");
        assert_eq!(d.genres, vec!["Action"]);
        assert_eq!(d.metacritic, Some(85));
        assert_eq!(d.screenshots, vec!["https://x/1.jpg"]);
        assert_eq!(d.trailers[0].hls, "https://x/m.m3u8");
        assert!(parse_details(r#"{"1":{"success":false}}"#, "1", "2026-11-18").is_none());
    }

    #[test]
    fn matches_other_store_games_by_name() {
        let body = r#"{"items":[{"name":"Hogwarts Legacy Deluxe","id":1},{"name":"Hogwarts Legacy","id":990080}]}"#;
        assert_eq!(match_search(body, "Hogwarts Legacy™"), Some("990080".into()));
        assert_eq!(match_search(body, "Other Game"), None);
    }
}
