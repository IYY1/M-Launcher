//! ألعاب Steam المدفوعة اللي تصير مجانية 100% لفترة محدودة (Free to Keep).
//!
//! نجيبها مباشرة من بحث متجر Steam الرسمي (`maxprice=free&specials=1&category1=998&infinite=1`) بدون
//! أي مفتاح API، ونتأكد إن عليها خصم `-100%` فعلي (عشان ما تطلع ألعاب الـ Free-to-Play الدائمة).
//! تنحفظ ساعتين في `steam-free.json`، ولكل عرض جديد يُرسل إشعار ويندوز مرة وحدة بس.

use crate::epic_free::FreeGame;
use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FILE: &str = "steam-free.json";
const NOTIFIED_FILE: &str = "steam-free-notified.json";
const MAX_AGE_SECS: u64 = 2 * 3600;
const DEDUPE_SECS: u64 = 30 * 86_400;
const PRUNE_SECS: u64 = 90 * 86_400;
const SEARCH_URL: &str =
    "https://store.steampowered.com/search/results/?maxprice=free&specials=1&category1=998&infinite=1&l=english&cc=SA";
const UA: &str = "M-Launcher/0.1";

#[derive(Serialize, Deserialize, Default)]
struct Cache {
    fetched_at: u64,
    games: Vec<FreeGame>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn unescape_html(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&trade;", "™")
        .replace("&reg;", "®")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
}

fn extract_attr<'a>(chunk: &'a str, attr: &str) -> Option<&'a str> {
    let needle = format!(r#"{attr}=""#);
    let after = chunk.split(&needle).nth(1)?;
    after.split('"').next()
}

fn extract_title(chunk: &str) -> Option<String> {
    let after = chunk.split(r#"class="title">"#).nth(1)?;
    let raw = after.split("</span>").next()?;
    let clean = unescape_html(raw);
    (!clean.is_empty()).then_some(clean)
}

/// يحلّل رد Steam Search (`infinite=1`) ويستخرج `(app_id, title)` للألعاب اللي عليها خصم `-100%` فقط. دالة صافية.
pub fn parse_search_results(body: &str) -> Vec<(String, String)> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(html) = val.get("results_html").and_then(|v| v.as_str()) else {
        return Vec::new();
    };
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for part in html.split("<a ").skip(1) {
        let block = part.split("</a>").next().unwrap_or(part);
        // نتأكد إنه خصم 100% فعلي (مو لعبة مجانية دائماً ولا خصم جزئي).
        if !block.contains("-100%") {
            continue;
        }
        let Some(raw_ids) = extract_attr(block, "data-ds-appid") else {
            continue;
        };
        let Some(app_id) = raw_ids
            .split(',')
            .map(str::trim)
            .find(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        else {
            continue;
        };
        if seen.iter().any(|x| x == app_id) {
            continue;
        }
        let Some(title) = extract_title(block) else {
            continue;
        };
        seen.push(app_id.to_string());
        out.push((app_id.to_string(), title));
    }
    out
}

type AppDetails = (Option<String>, Option<String>, Option<String>, bool);

/// يقرأ تفاصيل اللعبة من `appdetails` (لتأكيد إنها لعبة وليست DLC وجلب الوصف والغلاف). دالة صافية.
fn parse_appdetails(body: &str, app_id: &str) -> Option<AppDetails> {
    let val: serde_json::Value = serde_json::from_str(body).ok()?;
    let entry = val.get(app_id)?;
    if !entry.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    let data = entry.get("data")?;
    let kind = data.get("type").and_then(|v| v.as_str()).unwrap_or("game");
    if kind != "game" {
        return Some((None, None, None, false));
    }
    let name = data
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let desc = data
        .get("short_description")
        .and_then(|v| v.as_str())
        .map(unescape_html)
        .filter(|s| !s.is_empty());
    let header = data
        .get("header_image")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| s.starts_with("http"))
        .map(String::from);
    Some((name, desc, header, true))
}

fn fetch_live(http: &dyn Http) -> Option<Vec<FreeGame>> {
    let body = http.get(SEARCH_URL, &[("User-Agent", UA)]).ok()?;
    let hits = parse_search_results(&body);
    let today = format!("{}T00:00:00.000Z", util::today());
    let mut out = Vec::new();
    for (app_id, fallback_title) in hits.into_iter().take(8) {
        let mut title = fallback_title;
        let mut description = None;
        let mut wide_image = Some(format!(
            "https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/header.jpg"
        ));
        let url_details = format!("https://store.steampowered.com/api/appdetails?appids={app_id}&cc=SA&l=english");
        if let Ok(det_body) = http.get(&url_details, &[("User-Agent", UA)])
            && let Some((det_name, det_desc, det_header, is_game)) = parse_appdetails(&det_body, &app_id) {
                if !is_game {
                    continue;
                }
                if let Some(n) = det_name {
                    title = n;
                }
                description = det_desc;
                if let Some(h) = det_header {
                    wide_image = Some(h);
                }
            }
        out.push(FreeGame {
            title,
            store: "steam".into(),
            app_id: Some(app_id.clone()),
            url: format!("https://store.steampowered.com/app/{app_id}/"),
            image: Some(format!(
                "https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/library_600x900_2x.jpg"
            )),
            wide_image,
            description,
            starts: today.clone(),
            ends: String::new(),
            now: true,
        });
    }
    Some(out)
}

/// ألعاب Steam المجانية 100% الآن. من الكاش لو أحدث من ساعتين، وإلا من متجر Steam الرسمي.
pub fn current(http: &dyn Http) -> Vec<FreeGame> {
    let cache: Cache = util::read_json(FILE).unwrap_or_default();
    if cache.fetched_at > 0 && now_secs().saturating_sub(cache.fetched_at) < MAX_AGE_SECS {
        return cache.games;
    }
    let Some(games) = fetch_live(http) else {
        return cache.games;
    };
    let _ = util::write_json(
        FILE,
        &Cache {
            fetched_at: now_secs(),
            games: games.clone(),
        },
    );
    games
}

/// يختار العروض الجديدة فقط اللي ما أُرسل عنها إشعار خلال آخر 30 يوم، ويحدّث سجل الإشعارات. دالة صافية.
pub fn pick_unnotified(current: &[FreeGame], told: &mut BTreeMap<String, u64>, now_unix: u64) -> Vec<FreeGame> {
    told.retain(|_, ts| now_unix.saturating_sub(*ts) < PRUNE_SECS);
    let mut fresh = Vec::new();
    for g in current {
        if g.store != "steam" || !g.now {
            continue;
        }
        let key = g.app_id.clone().unwrap_or_else(|| g.title.to_lowercase());
        let already = told
            .get(&key)
            .is_some_and(|&ts| now_unix.saturating_sub(ts) < DEDUPE_SECS);
        if !already {
            told.insert(key, now_unix);
            fresh.push(g.clone());
        }
    }
    fresh
}

/// يفحص العروض الجديدة ويرجع فقط الألعاب اللي تحتاج إشعار ويندوز الحين (ويحفظ إنها أُرسلت).
pub fn newly_free_for_notification(http: &dyn Http) -> Vec<FreeGame> {
    let list = current(http);
    if list.is_empty() {
        return Vec::new();
    }
    let mut told: BTreeMap<String, u64> = util::read_json(NOTIFIED_FILE).unwrap_or_default();
    let fresh = pick_unnotified(&list, &mut told, now_secs());
    if !fresh.is_empty() {
        let _ = util::write_json(NOTIFIED_FILE, &told);
    }
    fresh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_100_percent_off_steam_games() {
        let json = serde_json::json!({
            "success": 1,
            "total_count": 3,
            "results_html": r#"
                <a href="https://store.steampowered.com/app/220/" data-ds-appid="220" class="search_result_row">
                  <span class="title">Half-Life 2 &amp; Episodes</span>
                  <div class="discount_pct">-100%</div>
                </a>
                <a href="https://store.steampowered.com/app/730/" data-ds-appid="730" class="search_result_row">
                  <span class="title">Counter-Strike 2</span>
                  <div class="discount_final_price">Free</div>
                </a>
                <a href="https://store.steampowered.com/app/620/" data-ds-appid="620" class="search_result_row">
                  <span class="title">Portal 2</span>
                  <div class="discount_pct">-80%</div>
                </a>
            "#
        })
        .to_string();

        let got = parse_search_results(&json);
        assert_eq!(got, vec![("220".into(), "Half-Life 2 & Episodes".into())]);
    }

    #[test]
    fn deduplicates_steam_free_notifications_within_30_days() {
        let g = FreeGame {
            title: "Half-Life 2".into(),
            store: "steam".into(),
            app_id: Some("220".into()),
            url: "https://store.steampowered.com/app/220/".into(),
            image: None,
            wide_image: None,
            description: None,
            starts: "2026-12-17T00:00:00.000Z".into(),
            ends: String::new(),
            now: true,
        };
        let mut told = BTreeMap::new();
        let t0 = 1_797_000_000u64;
        assert_eq!(pick_unnotified(std::slice::from_ref(&g), &mut told, t0).len(), 1);
        // نفس اليوم: ما يكرر الإشعار
        assert_eq!(pick_unnotified(std::slice::from_ref(&g), &mut told, t0 + 3600).len(), 0);
        // بعد 31 يوم: لو رجعت مجانية بعرض جديد ينبّه من جديد
        assert_eq!(pick_unnotified(&[g], &mut told, t0 + 31 * 86_400).len(), 1);
    }
}
