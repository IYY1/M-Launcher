//! أغلفة ومعلومات الألعاب للمتاجر غير Steam/Epic (Xbox، Battle.net، Riot، Rockstar، GOG، EA، Ubisoft، Amazon، itch، والخارجية)
//! مجاناً بالكامل وبدون أي مفتاح API:
//! 1. **Microsoft DisplayCatalog API** لألعاب Xbox (`StoreId` من `MicrosoftGame.config`):
//!    بوستر 2:3 رسمي + بانر 4K + لقطات شاشة + وصف عربي/إنجليزي + مطوّر + ناشر + تاريخ نزول.
//! 2. **متجر Steam العام** (`storesearch` + `IStoreBrowseService/GetItems`) للألعاب المشتركة بين المتاجر.
//! 3. **PCGamingWiki** للألعاب الحصرية برا Steam (مثل VALORANT، League of Legends، World of Warcraft،
//!    Diablo III، Hearthstone، StarCraft II، Silent Hill 4، وغيرها).
//!
//! النتائج تنحفظ في `store-covers.json` وتُطبَّق محلياً في أقل من 1ms عند كل تشغيل.

use crate::details::Details;
use crate::game::Game;
use crate::igdb::Http;
use crate::{details, steam_art, stores, util};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const FILE: &str = "store-covers.json";
const AGENT: (&str, &str) = ("User-Agent", "M-Launcher/0.1 (personal game launcher)");
const DAY: u64 = 86_400;
const REFRESH_OK: u64 = 30 * DAY;
const REFRESH_MISS: u64 = 7 * DAY;
/// بين كل طلبين (نفس `pcgw::refresh`)، عشان ما نضغط على مواقعهم.
const PAUSE: Duration = Duration::from_millis(300);
/// تحديث واحد في نفس الوقت: أكثر من مكان يناديه، والملف واحد.
static BUSY: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CoverEntry {
    cover: Option<String>,
    fetched_at: u64,
}

type CoverStore = BTreeMap<String, CoverEntry>;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn https_uri(raw: &str) -> String {
    let s = raw.trim();
    if s.starts_with("//") {
        format!("https:{s}")
    } else {
        s.to_string()
    }
}

/// صور Microsoft تجي بحجمها الأصلي (خلفية 4K توصل 16 ميجا): نطلبها بالعرض اللي نحتاجه بس.
fn ms_image(raw: &str, width: u32) -> String {
    let url = https_uri(raw);
    if url.contains('?') { url } else { format!("{url}?w={width}&q=85") }
}

// ───────────────────────────── Microsoft Store DisplayCatalog ─────────────────────────────

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MsProduct {
    pub store_id: String,
    pub poster: Option<String>,
    pub hero: Option<String>,
    pub screenshots: Vec<String>,
    pub description: String,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub genres: Vec<String>,
    pub release: Option<String>,
}

/// يحلّل رد `displaycatalog.mp.microsoft.com/v7.0/products`. دالة صافية.
pub fn parse_ms_catalog(body: &str) -> BTreeMap<String, MsProduct> {
    let mut out = BTreeMap::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(body) else { return out };
    let Some(products) = val.get("Products").and_then(|v| v.as_array()) else { return out };

    for prod in products {
        let Some(store_id) = prod.get("ProductId").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let lp = prod.get("LocalizedProperties").and_then(|v| v.as_array()).and_then(|a| a.first());
        let mp = prod.get("MarketProperties").and_then(|v| v.as_array()).and_then(|a| a.first());
        let props = prod.get("Properties");

        let mut poster: Option<String> = None;
        let mut key_art: Option<String> = None;
        let mut box_art: Option<String> = None;
        let mut hero: Option<String> = None;
        let mut screenshots: Vec<String> = Vec::new();

        if let Some(images) = lp.and_then(|l| l.get("Images")).and_then(|v| v.as_array()) {
            for img in images {
                let Some(purpose) = img.get("ImagePurpose").and_then(|v| v.as_str()) else { continue };
                let Some(uri) = img.get("Uri").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else { continue };
                let cover = || Some(ms_image(uri, 600));
                let wide = || ms_image(uri, 1920);
                match purpose {
                    "Poster" if poster.is_none() => poster = cover(),
                    "BrandedKeyArt" if key_art.is_none() => key_art = cover(),
                    "BoxArt" if box_art.is_none() => box_art = cover(),
                    "SuperHeroArt" if hero.is_none() => hero = Some(wide()),
                    "TitledHeroArt" if hero.is_none() => hero = Some(wide()),
                    "FeaturePromotionalSquareArt" if box_art.is_none() => box_art = cover(),
                    // نفس الصورة تتكرر أحياناً لأكثر من جهاز
                    "Screenshot" if screenshots.len() < 10 && !screenshots.contains(&wide()) => screenshots.push(wide()),
                    _ => {}
                }
            }
        }

        let description = lp
            .and_then(|l| {
                l.get("ShortDescription")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| l.get("ProductDescription").and_then(|v| v.as_str()))
            })
            .map(|s| {
                let clean = s.split_whitespace().collect::<Vec<_>>().join(" ");
                if clean.chars().count() > 500 {
                    clean.chars().take(497).collect::<String>() + "…"
                } else {
                    clean
                }
            })
            .unwrap_or_default();

        let developers = lp
            .and_then(|l| l.get("DeveloperName").and_then(|v| v.as_str()))
            .filter(|s| !s.trim().is_empty())
            .map(|s| vec![s.trim().to_string()])
            .unwrap_or_default();
        let publishers = lp
            .and_then(|l| l.get("PublisherName").and_then(|v| v.as_str()))
            .filter(|s| !s.trim().is_empty())
            .map(|s| vec![s.trim().to_string()])
            .unwrap_or_default();

        let mut genres = Vec::new();
        if let Some(cats) = props.and_then(|p| p.get("Categories")).and_then(|v| v.as_array()) {
            for c in cats {
                if let Some(s) = c.as_str().filter(|s| !s.trim().is_empty()) {
                    genres.push(s.trim().to_string());
                }
            }
        }
        if genres.is_empty()
            && let Some(c) = props.and_then(|p| p.get("Category")).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                genres.push(c.trim().to_string());
            }

        let release = mp
            .and_then(|m| m.get("OriginalReleaseDate").and_then(|v| v.as_str()))
            .and_then(|s| s.get(..10))
            .filter(|d| d.len() == 10 && !d.starts_with("9999"))
            .map(String::from);

        out.insert(
            store_id.to_uppercase(),
            MsProduct {
                store_id: store_id.to_uppercase(),
                poster: poster.or(key_art).or(box_art),
                hero,
                screenshots,
                description,
                developers,
                publishers,
                genres,
                release,
            },
        );
    }
    out
}

/// يجلب بيانات منتجات Microsoft Store بدفعة واحدة (حتى 20 معرّف لكل طلب).
pub fn fetch_ms_products(http: &dyn Http, store_ids: &[String], arabic: bool) -> BTreeMap<String, MsProduct> {
    let mut out = BTreeMap::new();
    let langs = if arabic { "ar-SA,en-US" } else { "en-US" };
    let market = if arabic { "SA" } else { "US" };
    for chunk in store_ids.chunks(20) {
        let joined = chunk.join(",");
        let url = format!(
            "https://displaycatalog.mp.microsoft.com/v7.0/products?bigIds={}&market={}&languages={}",
            encode(&joined),
            market,
            encode(langs)
        );
        if let Ok(body) = http.get(&url, &[AGENT]) {
            out.extend(parse_ms_catalog(&body));
        }
    }
    out
}

/// تفاصيل صفحة اللعبة من Microsoft Store للعبة Xbox.
pub fn ms_details_for(http: &dyn Http, store_id: &str, today: &str) -> Option<Details> {
    let arabic = !util::is_en();
    let mut products = fetch_ms_products(http, &[store_id.to_string()], arabic);
    let prod = products.remove(&store_id.to_uppercase())?;
    let mut shots = Vec::new();
    if let Some(hero) = prod.hero {
        shots.push(hero);
    }
    shots.extend(prod.screenshots);
    if prod.description.is_empty() && shots.is_empty() && prod.developers.is_empty() {
        return None;
    }
    Some(Details {
        steam_id: String::new(),
        description: prod.description,
        genres: prod.genres,
        developers: prod.developers,
        publishers: prod.publishers,
        release: prod.release,
        metacritic: None,
        screenshots: shots,
        trailers: Vec::new(),
        fetched: today.to_string(),
        igdb_tried: true,
        meta_v2: true,
    })
}

// ───────────────────────────── PCGamingWiki (أغلفة وتفاصيل للألعاب برا Steam) ─────────────────────────────

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PcgwMeta {
    pub cover_file: Option<String>,
    pub steam_id: Option<String>,
    pub description: String,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub genres: Vec<String>,
    pub release: Option<String>,
    pub metacritic: Option<u32>,
}

fn clean_wiki_markup(raw: &str) -> String {
    let mut s = raw.to_string();
    // نحذف المراجع <ref ...>...</ref> و <ref .../>
    while let Some(start) = s.find("<ref") {
        let after = &s[start..];
        let end = if let Some(c) = after.find("</ref>") {
            c + 6
        } else if let Some(c) = after.find("/>") {
            c + 2
        } else {
            break;
        };
        s.replace_range(start..start + end, "");
    }
    // قوالب {{Glossary:Survival horror}} -> "Survival horror"
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() && chars[i] == '{' && chars[i + 1] == '{' {
            let start = i + 2;
            let mut depth = 1;
            let mut j = start;
            while j + 1 < chars.len() && depth > 0 {
                if chars[j] == '{' && chars[j + 1] == '{' {
                    depth += 1;
                    j += 2;
                } else if chars[j] == '}' && chars[j + 1] == '}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    j += 2;
                } else {
                    j += 1;
                }
            }
            let inner: String = chars[start..j].iter().collect();
            if let Some(term) = inner.strip_prefix("Glossary:") {
                let display = term.split('|').next_back().unwrap_or(term).trim();
                out.push_str(display);
            }
            i = (j + 2).min(chars.len());
            continue;
        }
        if i + 1 < chars.len() && chars[i] == '[' && chars[i + 1] == '[' {
            let start = i + 2;
            let mut j = start;
            while j + 1 < chars.len() && !(chars[j] == ']' && chars[j + 1] == ']') {
                j += 1;
            }
            let inner: String = chars[start..j].iter().collect();
            let display = inner.split('|').next_back().unwrap_or(&inner).trim();
            out.push_str(display);
            i = (j + 2).min(chars.len());
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out.replace("'''", "")
        .replace("''", "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn infobox_rows(wikitext: &str, prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    let pat = format!("{{{{{prefix}");
    let pat_low = pat.to_ascii_lowercase();
    for line in wikitext.lines() {
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        let Some(pos) = low.find(&pat_low) else { continue };
        let rest = &trimmed[pos + pat.len()..];
        let body = rest.split("}}").next().unwrap_or(rest);
        // نتخطى أول `|`
        let Some((_, after_pipe)) = body.split_once('|') else { continue };
        let val = after_pipe.split('|').next().unwrap_or(after_pipe).trim();
        let cleaned = clean_wiki_markup(val);
        if !cleaned.is_empty() && !out.contains(&cleaned) {
            out.push(cleaned);
        }
    }
    out
}

/// يحلّل نص ويكي PCGamingWiki ويستخرج اسم ملف الغلاف + المطور + الناشر + الأنواع + تاريخ النزول + الوصف + Metacritic. دالة صافية.
pub fn parse_pcgw_wikitext(wikitext: &str) -> PcgwMeta {
    let field = |name: &str| -> Option<String> {
        wikitext.lines().find_map(|line| {
            let rest = line.trim_start().strip_prefix('|')?;
            let (k, v) = rest.split_once('=')?;
            k.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_string()).filter(|s| !s.is_empty())
        })
    };

    let cover_file = field("cover").map(|c| c.trim_start_matches("File:").trim().to_string()).filter(|s| !s.is_empty());
    let steam_id = field("steam appid").filter(|s| s.chars().all(|c| c.is_ascii_digit()));
    let description = field("introduction").map(|s| clean_wiki_markup(&s)).unwrap_or_default();
    let developers = infobox_rows(wikitext, "Infobox game/row/developer");
    let publishers = infobox_rows(wikitext, "Infobox game/row/publisher");

    let mut genres = Vec::new();
    for raw in infobox_rows(wikitext, "Infobox game/row/taxonomy/genres") {
        for part in raw.split(',') {
            let g = part.trim().to_string();
            if !g.is_empty() && !genres.contains(&g) {
                genres.push(g);
            }
        }
    }

    let release = wikitext.lines().find_map(|line| {
        let t = line.trim();
        let low = t.to_ascii_lowercase();
        let pos = low.find("{{infobox game/row/date|")?;
        let rest = &t[pos + "{{infobox game/row/date|".len()..];
        let body = rest.split("}}").next()?;
        let mut parts = body.split('|');
        let plat = parts.next()?.trim();
        let date = parts.next()?.trim();
        (plat.eq_ignore_ascii_case("Windows") && !date.is_empty()).then(|| clean_wiki_markup(date))
    });

    let metacritic = wikitext.lines().find_map(|line| {
        let t = line.trim();
        let low = t.to_ascii_lowercase();
        let pos = low.find("{{infobox game/row/reception|")?;
        let rest = &t[pos + "{{infobox game/row/reception|".len()..];
        let body = rest.split("}}").next()?;
        let parts: Vec<&str> = body.split('|').map(|s| s.trim()).collect();
        if parts.first().is_some_and(|p| p.eq_ignore_ascii_case("Metacritic")) {
            parts.get(2)?.parse::<u32>().ok().filter(|&n| n > 0 && n <= 100)
        } else {
            None
        }
    });

    PcgwMeta {
        cover_file,
        steam_id,
        description,
        developers,
        publishers,
        genres,
        release,
        metacritic,
    }
}

/// يحلّل رابط الصورة المباشر من رد `action=query&prop=imageinfo`. دالة صافية.
pub fn parse_pcgw_image_url(body: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(body).ok()?;
    let pages = val.pointer("/query/pages")?.as_object()?;
    pages.values().find_map(|page| {
        page.get("imageinfo")?
            .as_array()?
            .first()?
            .get("url")?
            .as_str()
            .filter(|u| u.starts_with("http"))
            .map(String::from)
    })
}

/// Err = ما وصلنا للموقع، Ok(None) = ما له صفحة.
fn fetch_pcgw_meta(http: &dyn Http, name: &str) -> Result<Option<PcgwMeta>, String> {
    let clean = stores::clean_store_title(name);
    let page = clean.replace(' ', "_");
    let url = format!(
        "https://www.pcgamingwiki.com/w/api.php?action=parse&prop=wikitext&page={}&redirects=1&format=json",
        encode(&page)
    );
    let body = http.get(&url, &[AGENT])?;
    let val: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(val.pointer("/parse/wikitext/*").and_then(|v| v.as_str()).map(parse_pcgw_wikitext))
}

fn fetch_pcgw_image_url(http: &dyn Http, file: &str) -> Option<String> {
    let title = format!("File:{}", file.replace(' ', "_"));
    let url = format!(
        "https://www.pcgamingwiki.com/w/api.php?action=query&titles={}&prop=imageinfo&iiprop=url&format=json",
        encode(&title)
    );
    let body = http.get(&url, &[AGENT]).ok()?;
    parse_pcgw_image_url(&body)
}

/// تفاصيل صفحة اللعبة من PCGamingWiki للألعاب غير الموجودة في Steam.
pub fn pcgw_details_for(http: &dyn Http, name: &str, today: &str) -> Option<Details> {
    let meta = fetch_pcgw_meta(http, name).ok().flatten()?;
    if let Some(steam_id) = meta.steam_id
        && let Some(d) = details::for_steam_app(http, &steam_id) {
            return Some(d);
        }
    if meta.description.is_empty() && meta.developers.is_empty() && meta.genres.is_empty() {
        return None;
    }
    Some(Details {
        steam_id: String::new(),
        description: meta.description,
        genres: meta.genres,
        developers: meta.developers,
        publishers: meta.publishers,
        release: meta.release,
        metacritic: meta.metacritic,
        screenshots: Vec::new(),
        trailers: Vec::new(),
        fetched: today.to_string(),
        igdb_tried: false,
        meta_v2: true,
    })
}

// ───────────────────────────── تطبيق وجلب الأغلفة المخبأة ─────────────────────────────

/// يطبّق الأغلفة المحفوظة في `store-covers.json` على الألعاب اللي ما لها `cover_path` (بدون شبكة).
pub fn apply_covers(games: &mut [Game]) {
    let store: CoverStore = util::read_json(FILE).unwrap_or_default();
    if store.is_empty() {
        return;
    }
    for g in games.iter_mut() {
        if g.cover_path.is_some() {
            continue;
        }
        if let Some(cover) = store.get(&g.id).and_then(|e| e.cover.as_ref()) {
            g.cover_path = Some(cover.clone());
        }
    }
}

/// ينسى غلاف لعبة بعد تغيير اسمها.
pub fn forget(id: &str) {
    let mut store: CoverStore = util::read_json(FILE).unwrap_or_default();
    if store.remove(id).is_some() {
        let _ = util::write_json(FILE, &store);
    }
}

fn is_stale(entry: Option<&CoverEntry>, now: u64) -> bool {
    let Some(e) = entry else { return true };
    let ttl = if e.cover.is_some() { REFRESH_OK } else { REFRESH_MISS };
    now.saturating_sub(e.fetched_at) >= ttl
}

/// يجلب أغلفة الألعاب اللي بدون غلاف (Xbox، Battle.net، Riot، Rockstar، GOG، EA، Ubisoft، Amazon، itch، والخارجية).
/// يستدعي `on_progress` أول ما تتوفر دفعة جديدة عشان تتحدث الشبكة فوراً.
pub fn refresh_covers(http: &dyn Http, games: &[Game], on_progress: &dyn Fn()) -> usize {
    let Ok(_one) = BUSY.try_lock() else { return 0 };
    let ts = now();
    let mut store: CoverStore = util::read_json(FILE).unwrap_or_default();
    let todo: Vec<&Game> = games
        .iter()
        .filter(|g| g.platform != "steam" && g.cover_path.is_none() && is_stale(store.get(&g.id), ts))
        .collect();
    if todo.is_empty() {
        return 0;
    }

    let mut found = 0usize;
    let mut dirty = false;

    // 1. ألعاب Xbox اللي لها StoreId: دفعة واحدة من Microsoft DisplayCatalog API
    let xbox_ids = stores::xbox_store_ids();
    let mut ms_map: BTreeMap<String, Vec<String>> = BTreeMap::new(); // store_id -> [game.id]
    for g in &todo {
        if g.platform == "xbox"
            && let Some(sid) = xbox_ids.get(&g.id) {
                ms_map.entry(sid.clone()).or_default().push(g.id.clone());
            }
    }
    if !ms_map.is_empty() {
        let ids: Vec<String> = ms_map.keys().cloned().collect();
        let products = fetch_ms_products(http, &ids, !util::is_en());
        for (sid, game_ids) in &ms_map {
            if let Some(poster) = products.get(&sid.to_uppercase()).and_then(|p| p.poster.clone()) {
                for gid in game_ids {
                    store.insert(gid.clone(), CoverEntry { cover: Some(poster.clone()), fetched_at: ts });
                    found += 1;
                    dirty = true;
                }
            }
        }
        if dirty {
            let _ = util::write_json(FILE, &store);
            on_progress();
            dirty = false;
        }
    }

    // 2. الباقي: Steam Store بالاسم النظيف -> ثم PCGamingWiki للألعاب برا Steam (مثل VALORANT و WoW و LoL و Silent Hill 4)
    let mut steam_matches: Vec<(String, String)> = Vec::new(); // (game.id, steam_app_id)
    let mut pcgw_queue: Vec<&Game> = Vec::new();

    for g in &todo {
        if store.get(&g.id).is_some_and(|e| e.fetched_at == ts && e.cover.is_some()) {
            continue;
        }
        std::thread::sleep(PAUSE);
        match details::steam_id_by_name(http, &g.name) {
            Ok(Some(app_id)) => steam_matches.push((g.id.clone(), app_id)),
            Ok(None) => pcgw_queue.push(g),
            Err(_) => {} // شبكة مقطوعة: ما نكتب miss عشان يجرب المرة الجاية
        }
    }

    if !steam_matches.is_empty() {
        let ids: Vec<String> = steam_matches.iter().map(|(_, id)| id.clone()).collect();
        let art = steam_art::resolve(http, &ids);
        for (gid, app_id) in &steam_matches {
            let url = art
                .get(app_id)
                .and_then(|a| a.capsule.clone().or_else(|| a.header.clone()))
                .unwrap_or_else(|| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/library_600x900.jpg"));
            store.insert(gid.clone(), CoverEntry { cover: Some(url), fetched_at: ts });
            found += 1;
            dirty = true;
        }
        if dirty {
            let _ = util::write_json(FILE, &store);
            on_progress();
            dirty = false;
        }
    }

    // 3. PCGamingWiki للألعاب اللي ما انلقت في Steam
    for g in pcgw_queue {
        let mut cover_url: Option<String> = None;
        std::thread::sleep(PAUSE);
        // مشكلة شبكة: ما نسجل «ما له غلاف»، نجرب المرة الجاية.
        let Ok(meta) = fetch_pcgw_meta(http, &g.name) else { continue };
        if let Some(meta) = meta {
            if let Some(ref sid) = meta.steam_id {
                let art = steam_art::resolve(http, std::slice::from_ref(sid));
                cover_url = art
                    .get(sid)
                    .and_then(|a| a.capsule.clone().or_else(|| a.header.clone()))
                    .or_else(|| Some(format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{sid}/library_600x900.jpg")));
            }
            if cover_url.is_none()
                && let Some(ref file) = meta.cover_file {
                    cover_url = fetch_pcgw_image_url(http, file);
                }
        }
        if cover_url.is_some() {
            found += 1;
        }
        store.insert(g.id.clone(), CoverEntry { cover: cover_url, fetched_at: ts });
        dirty = true;
    }

    if dirty {
        let _ = util::write_json(FILE, &store);
        on_progress();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_microsoft_display_catalog_product() {
        let body = r#"{
          "Products": [{
            "ProductId": "9PGW18NPBZV5",
            "LocalizedProperties": [{
              "ProductTitle": "Minecraft Launcher",
              "ShortDescription": "Play Minecraft on PC.",
              "DeveloperName": "Mojang",
              "PublisherName": "Microsoft Studios",
              "Images": [
                {"ImagePurpose": "BoxArt", "Uri": "//store-images.s-microsoft.com/box.jpg"},
                {"ImagePurpose": "Poster", "Uri": "//store-images.s-microsoft.com/poster.jpg"},
                {"ImagePurpose": "SuperHeroArt", "Uri": "//store-images.s-microsoft.com/hero.jpg"},
                {"ImagePurpose": "Screenshot", "Uri": "//store-images.s-microsoft.com/s1.jpg"},
                {"ImagePurpose": "Screenshot", "Uri": "//store-images.s-microsoft.com/s1.jpg"}
              ]
            }],
            "MarketProperties": [{"OriginalReleaseDate": "2021-11-02T00:00:00Z"}],
            "Properties": {"Category": "Action & adventure"}
          }]
        }"#;
        let map = parse_ms_catalog(body);
        let p = &map["9PGW18NPBZV5"];
        assert_eq!(p.poster.as_deref(), Some("https://store-images.s-microsoft.com/poster.jpg?w=600&q=85"));
        assert_eq!(p.hero.as_deref(), Some("https://store-images.s-microsoft.com/hero.jpg?w=1920&q=85"));
        assert_eq!(p.screenshots, vec!["https://store-images.s-microsoft.com/s1.jpg?w=1920&q=85"]);
        assert_eq!(p.developers, vec!["Mojang"]);
        assert_eq!(p.publishers, vec!["Microsoft Studios"]);
        assert_eq!(p.genres, vec!["Action & adventure"]);
        assert_eq!(p.release.as_deref(), Some("2021-11-02"));
    }

    #[test]
    fn parses_pcgw_wikitext_and_image_url() {
        let wt = r#"{{Infobox game
|cover        = Valorant cover.jpg
|developers   =
{{Infobox game/row/developer|Riot Games}}
|publishers   =
{{Infobox game/row/publisher|Riot Games}}
|release dates=
{{Infobox game/row/date|Windows|June 2, 2020}}
|reception    =
{{Infobox game/row/reception|Metacritic|valorant|80}}
|taxonomy     =
{{Infobox game/row/taxonomy/genres | Shooter, Tactical}}
|steam appid  =
|introduction = '''''Valorant''''' is a {{Glossary:First-person}} shooter by [[Company:Riot Games|Riot Games]].
}}"#;
        let meta = parse_pcgw_wikitext(wt);
        assert_eq!(meta.cover_file.as_deref(), Some("Valorant cover.jpg"));
        assert_eq!(meta.developers, vec!["Riot Games"]);
        assert_eq!(meta.publishers, vec!["Riot Games"]);
        assert_eq!(meta.genres, vec!["Shooter", "Tactical"]);
        assert_eq!(meta.release.as_deref(), Some("June 2, 2020"));
        assert_eq!(meta.metacritic, Some(80));
        assert_eq!(meta.description, "Valorant is a First-person shooter by Riot Games.");

        let img_json = r#"{"query":{"pages":{"159024":{"imageinfo":[{"url":"https://images.pcgamingwiki.com/b/ba/Valorant_cover.jpg"}]}}}}"#;
        assert_eq!(parse_pcgw_image_url(img_json).as_deref(), Some("https://images.pcgamingwiki.com/b/ba/Valorant_cover.jpg"));
    }
}
