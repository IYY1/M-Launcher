//! أخبار اللعبة وتحديثاتها من Steam (`ISteamNews/GetNewsForApp`، مجاني بدون مفتاح).
//! نجيب إعلانات المطوّر بس (`steam_community_announcements`)، يعني التحديثات وملاحظات الباتشات، مو مواقع الأخبار.
//! تنحفظ في `game-news.json` لكل لعبة ست ساعات.

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FILE: &str = "game-news.json";
const MAX_AGE_SECS: u64 = 6 * 3600;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    pub title: String,
    pub url: String,
    /// ثواني يونكس.
    pub date: u64,
    /// أول كم سطر من الخبر، بدون وسوم.
    pub summary: String,
    /// العنوان يقول إنه تحديث أو باتش.
    pub is_update: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Entry {
    fetched_at: u64,
    items: Vec<NewsItem>,
}

/// يشيل وسوم BBCode و HTML وروابط الصور من نص الخبر، ويقصّه. دالة صافية.
pub fn clean_summary(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut depth_square = 0;
    let mut in_angle = false;
    for c in text.chars() {
        match c {
            '[' => depth_square += 1,
            ']' if depth_square > 0 => depth_square -= 1,
            '<' => in_angle = true,
            '>' if in_angle => in_angle = false,
            _ if depth_square == 0 && !in_angle => out.push(c),
            _ => {}
        }
    }
    let words: Vec<&str> = out
        .split_whitespace()
        .filter(|w| !w.starts_with("{STEAM_CLAN_IMAGE}") && !w.starts_with("http"))
        .collect();
    let joined = crate::details::plain_text(&words.join(" "));
    if joined.chars().count() <= max {
        return joined;
    }
    let cut: String = joined.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

/// من رد `GetNewsForApp`. دالة صافية.
pub fn parse(body: &str) -> Vec<NewsItem> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else { return Vec::new() };
    let Some(items) = value.pointer("/appnews/newsitems").and_then(|v| v.as_array()) else { return Vec::new() };
    items
        .iter()
        .filter_map(|n| {
            let title = n.get("title")?.as_str()?.trim().to_string();
            let lower = title.to_lowercase();
            // رابط الخبر الصحيح: Steam يعطي رابط التحويل (`externalpost/...`) اللي يودّي لرقم الإعلان الفعلي.
            // رقم `gid` لحاله هو رقم الخبر مو رقم الحدث، فوضعه داخل `/news/app/.../view/` يعلق صفحة Steam على Loading.
            let link = n.get("url").and_then(|u| u.as_str()).unwrap_or_default().trim();
            let gid = n.get("gid").and_then(|g| g.as_str()).filter(|g| !g.is_empty());
            let bare_store = link.trim_end_matches('/') == "https://store.steampowered.com";
            let url = if !link.is_empty() && !bare_store {
                link.to_string()
            } else {
                let gid = gid?;
                format!("https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/{gid}")
            };
            Some(NewsItem {
                is_update: ["patch", "update", "hotfix", "notes", "version", "fix"].iter().any(|w| lower.contains(w)),
                url,
                date: n.get("date")?.as_u64()?,
                summary: clean_summary(n.get("contents").and_then(|c| c.as_str()).unwrap_or_default(), 220),
                title,
            })
        })
        .collect()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// آخر أخبار لعبة Steam برقمها. من الحفظ لو جديدة، وإلا من Steam.
pub fn for_app(http: &dyn Http, steam_id: &str) -> Vec<NewsItem> {
    let mut cache: BTreeMap<String, Entry> = util::read_json(FILE).unwrap_or_default();
    if let Some(entry) = cache.get(steam_id).filter(|e| now().saturating_sub(e.fetched_at) < MAX_AGE_SECS) {
        return entry.items.clone();
    }
    let url = format!(
        "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={steam_id}&count=6&maxlength=600&feeds=steam_community_announcements&format=json"
    );
    let Ok(body) = http.get(&url, &[("User-Agent", "MESH-Launcher/0.1")]) else {
        // بدون نت: آخر شي محفوظ أحسن من ولا شي.
        return cache.get(steam_id).map(|e| e.items.clone()).unwrap_or_default();
    };
    let items = parse(&body);
    cache.insert(steam_id.to_string(), Entry { fetched_at: now(), items: items.clone() });
    let _ = util::write_json(FILE, &cache);
    items
}

/// يحوّل رابط الخبر القديم (`/news/app/<id>/view/<gid>`) لرابط التحويل الرسمي من Steam. دالة صافية.
pub fn normalize_post_url(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("https://store.steampowered.com/news/app/")
        && let Some((_, gid)) = rest.split_once("/view/") {
            let gid = gid.split(['?', '#', '/']).next().unwrap_or("");
            if !gid.is_empty() && gid.chars().all(|c| c.is_ascii_digit()) {
                return format!("https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/{gid}");
            }
        }
    url.to_string()
}

/// يفك تحويل `externalpost` بطلب HEAD سريع إلى رابط `steamcommunity.com/.../announcements/detail/...`
/// عشان يفتح داخل تطبيق Steam فوراً بدون تعليق على شاشة Loading.
pub fn resolve_post_url(url: &str) -> String {
    let target = normalize_post_url(url);
    if !target.starts_with("https://steamstore-a.akamaihd.net/news/externalpost/") {
        return target;
    }
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(6)).build();
    if let Ok(resp) = agent.head(&target).set("User-Agent", "MESH-Launcher/0.1").call() {
        let final_url = resp.get_url().to_string();
        if final_url.starts_with("https://steamcommunity.com/") || final_url.starts_with("https://store.steampowered.com/") {
            return final_url;
        }
    }
    target
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_developer_news() {
        let body = r#"{"appnews":{"newsitems":[
            {"title":"Marvel Rivals Version 20261119 Patch Notes","url":"https://x/1","date":1795080025,"contents":"[img]{STEAM_CLAN_IMAGE}/a.png[/img] Greetings, <b>Rivals</b>! New season."},
            {"title":"Season 10 trailer","url":"https://x/2","date":1794587310,"contents":"Watch it."}
        ]}}"#;
        let news = parse(body);
        assert_eq!(news.len(), 2);
        assert!(news[0].is_update);
        assert_eq!(news[0].summary, "Greetings, Rivals! New season.");
        assert!(!news[1].is_update);
        assert!(parse("oops").is_empty());
    }

    #[test]
    fn long_summaries_are_cut() {
        let long = "word ".repeat(100);
        let s = clean_summary(&long, 20);
        assert!(s.ends_with('…') && s.chars().count() <= 21);
    }

    #[test]
    fn every_news_item_links_to_its_own_post() {
        let body = r#"{"appnews":{"newsitems":[
            {"gid":"111","appid":2767030,"title":"A","url":"https://store.steampowered.com","date":1,"contents":""},
            {"gid":"222","appid":2767030,"title":"B","url":"https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/222","date":2,"contents":""},
            {"title":"C","url":"https://x/3","date":3,"contents":""}]}}"#;
        let items = parse(body);
        assert_eq!(items[0].url, "https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/111");
        assert_eq!(items[1].url, "https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/222");
        assert_eq!(items[2].url, "https://x/3");
        assert_eq!(
            normalize_post_url("https://store.steampowered.com/news/app/2357570/view/1849827110429569"),
            "https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/1849827110429569"
        );
    }
}
