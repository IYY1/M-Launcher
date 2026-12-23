//! ألعاب Epic المجانية هالأسبوع والجاية، من رابط المتجر العام (`freeGamesPromotions`، بدون مفتاح).
//! اللعبة «مجانية» لما عرضها `discountPercentage = 0` (تدفع 0%). تنحفظ ست ساعات في `epic-free.json`.

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};

const FILE: &str = "epic-free.json";
const MAX_AGE_SECS: u64 = 6 * 3600;
/// أقل وقت بين طلبين لما يمر موعد عرض.
const RETRY_SECS: u64 = 600;
const URL: &str = "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=en-US&country=SA&allowCountries=SA";

fn default_store() -> String {
    "epic".to_string()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FreeGame {
    pub title: String,
    /// المتجر: `"epic"` أو `"steam"`.
    #[serde(default = "default_store")]
    pub store: String,
    /// رقم اللعبة في Steam (لألعاب Steam المجانية مؤقتاً، لفتحها مباشرة داخل تطبيق Steam).
    #[serde(default)]
    pub app_id: Option<String>,
    /// صفحة اللعبة في المتجر.
    pub url: String,
    pub image: Option<String>,
    /// الصورة العريضة (16:9) لكروت الشريط وصفحة اللعبة.
    #[serde(default)]
    pub wide_image: Option<String>,
    /// وصف مختصر من المتجر.
    #[serde(default)]
    pub description: Option<String>,
    /// تاريخ ISO لبداية ونهاية العرض (قد يكون فاضياً لعروض Steam بدون وقت نهاية صريح).
    pub starts: String,
    pub ends: String,
    /// true = مجانية الحين، false = جاية.
    pub now: bool,
}

#[derive(Serialize, Deserialize, Default)]
struct Cache {
    fetched_at: u64,
    games: Vec<FreeGame>,
}

const FREE_GAMES_PAGE: &str = "https://store.epicgames.com/en-US/free-games";

fn clean_slug(raw: &str) -> Option<&str> {
    let s = raw.trim().trim_end_matches("/home");
    let ok = !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '/'));
    ok.then_some(s)
}

fn utc_iso(secs: u64) -> String {
    let date = util::iso_date(secs);
    let rem = secs % 86_400;
    let h = rem / 3_600;
    let m = (rem % 3_600) / 60;
    let s = rem % 60;
    format!("{date}T{h:02}:{m:02}:{s:02}.000Z")
}

/// العروض المجانية (الحالية والجاية) من رد `freeGamesPromotions`. `now_iso`: وقت UTC الحالي بصيغة ISO. دالة صافية.
pub fn parse(body: &str, now_iso: &str) -> Vec<FreeGame> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else { return Vec::new() };
    let Some(elements) = value.pointer("/data/Catalog/searchStore/elements").and_then(|v| v.as_array()) else { return Vec::new() };
    let mut out = Vec::new();
    for e in elements {
        let Some(title) = e.get("title").and_then(|t| t.as_str()) else { continue };
        let slug = e
            .get("productSlug")
            .and_then(|s| s.as_str())
            .and_then(clean_slug)
            .or_else(|| e.pointer("/catalogNs/mappings/0/pageSlug").and_then(|s| s.as_str()).and_then(clean_slug))
            .or_else(|| e.pointer("/offerMappings/0/pageSlug").and_then(|s| s.as_str()).and_then(clean_slug));
        let url = match slug {
            Some(s) => format!("https://store.epicgames.com/p/{s}"),
            None => FREE_GAMES_PAGE.to_string(),
        };
        let pick_image = |kinds: &[&str]| {
            kinds.iter().find_map(|kind| {
                e.get("keyImages")?
                    .as_array()?
                    .iter()
                    .find(|k| k.get("type").and_then(|t| t.as_str()) == Some(*kind))?
                    .get("url")?
                    .as_str()
                    .map(String::from)
            })
        };
        let image = pick_image(&["OfferImageTall", "DieselStoreFrontTall", "Thumbnail", "OfferImageWide"]);
        let wide_image = pick_image(&["OfferImageWide", "DieselStoreFrontWide", "FeaturedMedia", "Thumbnail", "OfferImageTall"]);
        let description = e
            .get("description")
            .and_then(|d| d.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);
        for (key, now) in [("promotionalOffers", true), ("upcomingPromotionalOffers", false)] {
            let offers = e.pointer(&format!("/promotions/{key}")).and_then(|v| v.as_array()).cloned().unwrap_or_default();
            for group in offers {
                for offer in group.get("promotionalOffers").and_then(|o| o.as_array()).cloned().unwrap_or_default() {
                    let free = offer.pointer("/discountSetting/discountPercentage").and_then(|d| d.as_u64()) == Some(0);
                    let starts = offer.get("startDate").and_then(|s| s.as_str()).unwrap_or_default().to_string();
                    let ends = offer.get("endDate").and_then(|s| s.as_str()).unwrap_or_default().to_string();
                    // عرض انتهى (الرابط أحياناً يتأخر يشيله).
                    if !free || (!ends.is_empty() && ends.as_str() <= now_iso) {
                        continue;
                    }
                    out.push(FreeGame {
                        title: title.to_string(),
                        store: "epic".into(),
                        app_id: None,
                        url: url.clone(),
                        image: image.clone(),
                        wide_image: wide_image.clone(),
                        description: description.clone(),
                        starts,
                        ends,
                        now,
                    });
                }
            }
        }
    }
    // الحالية أول، وبعدها الجاية بالأقرب.
    out.sort_by(|a, b| b.now.cmp(&a.now).then(a.starts.cmp(&b.starts)));
    out
}

/// رابط يفتح صفحة اللعبة داخل تطبيق Epic نفسه (مو المتصفح). None لو الرابط مو صفحة لعبة. دالة صافية.
pub fn store_uri(url: &str) -> Option<String> {
    // لعبة غامضة (Mystery Game) ما لها صفحة بعد: نفتح صفحة الألعاب المجانية داخل تطبيق Epic.
    if url == FREE_GAMES_PAGE {
        return Some("com.epicgames.launcher://store/free-games".into());
    }
    let slug = url.strip_prefix("https://store.epicgames.com/p/")?;
    let ok = !slug.is_empty() && slug.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    ok.then(|| format!("com.epicgames.launcher://store/p/{slug}"))
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn cache_needs_refresh(cache: &Cache, now: u64) -> bool {
    if cache.fetched_at == 0 || now.saturating_sub(cache.fetched_at) >= MAX_AGE_SECS {
        return true;
    }
    let has_wide = cache.games.is_empty() || cache.games.iter().any(|g| g.wide_image.is_some());
    if !has_wide {
        return true;
    }
    // موعد عرض مر: نحدّث، بس مو أكثر من مرة كل 10 دقايق (لو Epic تأخر يحدّث موقعه ما نعيد الطلب كل فتحة).
    if now.saturating_sub(cache.fetched_at) < RETRY_SECS {
        return false;
    }
    let now_iso = utc_iso(now);
    cache.games.iter().any(|g| {
        g.url.contains("/p/[")
            || (g.now && !g.ends.is_empty() && g.ends.as_str() <= now_iso.as_str())
            || (!g.now && !g.starts.is_empty() && g.starts.as_str() <= now_iso.as_str())
    })
}

/// العروض المجانية. من الحفظ لو جديدة وما تغيّر موعد أي عرض، وإلا من Epic.
pub fn current(http: &dyn Http) -> Vec<FreeGame> {
    let cache: Cache = util::read_json(FILE).unwrap_or_default();
    let now = now_secs();
    if !cache_needs_refresh(&cache, now) {
        return cache.games;
    }
    let Ok(body) = http.get(URL, &[("User-Agent", "MESH-Launcher/0.1")]) else { return cache.games };
    let now_iso = utc_iso(now);
    let games = parse(&body, &now_iso);
    let _ = util::write_json(FILE, &Cache { fetched_at: now, games: games.clone() });
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_free_offers() {
        let body = r#"{"data":{"Catalog":{"searchStore":{"elements":[
          {"title":"Bread and Fred","productSlug":"bread-and-fred-1db362","keyImages":[{"type":"OfferImageTall","url":"https://x/t.jpg"}],
           "promotions":{"promotionalOffers":[],"upcomingPromotionalOffers":[{"promotionalOffers":[
             {"startDate":"2026-12-10T16:00:00.000Z","endDate":"2026-12-17T16:00:00.000Z","discountSetting":{"discountPercentage":40}},
             {"startDate":"2026-11-26T16:00:00.000Z","endDate":"2026-12-03T16:00:00.000Z","discountSetting":{"discountPercentage":0}}]}]}},
          {"title":"Now Free","productSlug":"now-free/home","keyImages":[],
           "promotions":{"promotionalOffers":[{"promotionalOffers":[
             {"startDate":"2026-11-19T16:00:00.000Z","endDate":"2026-11-26T16:00:00.000Z","discountSetting":{"discountPercentage":0}}]}]}},
          {"title":"Expired","productSlug":"old","promotions":{"promotionalOffers":[{"promotionalOffers":[
             {"startDate":"2026-11-01T16:00:00.000Z","endDate":"2026-11-08T16:00:00.000Z","discountSetting":{"discountPercentage":0}}]}]}},
          {"title":"No promo","productSlug":"none","promotions":null}
        ]}}}}"#;
        let games = parse(body, "2026-11-19T00:00:00.000Z");
        let titles: Vec<&str> = games.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, vec!["Now Free", "Bread and Fred"]);
        assert!(games[0].now && !games[1].now);
        assert_eq!(games[0].url, "https://store.epicgames.com/p/now-free");
        assert_eq!(games[1].image.as_deref(), Some("https://x/t.jpg"));
    }

    #[test]
    fn mystery_game_invalid_slug_and_expired_cache_refresh() {
        let body = r#"{"data":{"Catalog":{"searchStore":{"elements":[
          {"title":"Mystery Game 2","productSlug":"[]","keyImages":[{"type":"OfferImageWide","url":"https://x/w.jpg"}],
           "promotions":{"promotionalOffers":[],"upcomingPromotionalOffers":[{"promotionalOffers":[
             {"startDate":"2026-12-17T16:00:00.000Z","endDate":"2026-12-18T16:00:00.000Z","discountSetting":{"discountPercentage":0}}]}]}}
        ]}}}}"#;
        let games = parse(body, "2026-12-17T14:00:00.000Z");
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].url, FREE_GAMES_PAGE);

        // Before 16:00 UTC (1797523200): cache stays fresh.
        let cache = Cache { fetched_at: 1_797_518_105, games };
        assert!(!cache_needs_refresh(&cache, 1_797_520_000));
        // After 16:00 UTC: upcoming Mystery Game unlocked -> must refresh immediately.
        assert!(cache_needs_refresh(&cache, 1_797_523_205));
        // Epic تأخر يحدّث: ما نعيد الطلب قبل 10 دقايق من آخر مرة.
        let late = Cache { fetched_at: 1_797_523_205, games: cache.games.clone() };
        assert!(!cache_needs_refresh(&late, 1_797_523_500));
        assert!(cache_needs_refresh(&late, 1_797_523_900));
    }

    #[test]
    fn opens_store_pages_in_the_epic_app() {
        assert_eq!(store_uri("https://store.epicgames.com/p/bread-and-fred-1db362").as_deref(), Some("com.epicgames.launcher://store/p/bread-and-fred-1db362"));
        assert_eq!(store_uri("https://evil.example/p/x"), None);
        assert_eq!(store_uri("https://store.epicgames.com/p/x&y"), None);
        // لعبة غامضة: صفحة الألعاب المجانية في التطبيق
        assert_eq!(store_uri(FREE_GAMES_PAGE).as_deref(), Some("com.epicgames.launcher://store/free-games"));
    }
}

