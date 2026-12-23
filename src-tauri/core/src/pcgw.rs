//! معلومات تقنية عن أي لعبة من PCGamingWiki، تلقائياً وبدون مفتاح.
//!
//! الطريقة (انفحصت 2026-11-14):
//! 1. `GET /api/appid.php?appid=<رقم Steam>` يحول للصفحة الصحيحة. للألعاب اللي مو من Steam
//!    نجرب اسم اللعبة كعنوان صفحة.
//! 2. `GET /w/api.php?action=parse&prop=wikitext&page=<العنوان>&redirects=1` يرجع نص الصفحة.
//!    (استعلامات Cargo المباشرة مقفولة على الزوار، فنقرا النص بنفسنا.)
//!
//! من النص ناخذ: المحرك، تقنيات التكبير، توليد الفريمات، Ray Tracing، حد الفريمات،
//! مكان ملف الإعدادات، وعناوين المشاكل اللي ما انحلت.
//! النتيجة تنحفظ في `pcgw.json`، وتتحدث كل 30 يوم.

use crate::game::Game;
use crate::igdb::{Http, key};
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SITE: &str = "https://www.pcgamingwiki.com";
const FILE: &str = "pcgw.json";
const USER_AGENT: &str = "MESH-Launcher/0.1 (personal game launcher)";
const DAY: u64 = 86_400;
const REFRESH: u64 = 30 * DAY;
/// لعبة ما لقينا صفحتها: نجرب مرة كل أسبوع.
const RETRY_MISSING: u64 = 7 * DAY;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub page: String,
    pub url: String,
    pub engine: Option<String>,
    /// مثل ["DLSS 4", "FSR 3.1", "XeSS 2.0"].
    pub upscaling: Vec<String>,
    pub frame_gen: bool,
    pub ray_tracing: Option<bool>,
    /// "true" | "false" | "limited" مثل ما في الصفحة.
    pub fps_60: Option<String>,
    pub fps_120: Option<String>,
    /// ملاحظات الفريمات العالية بعد التنظيف (مثل «Capped at 120 FPS»).
    pub fps_notes: Option<String>,
    /// حد الفريمات إذا الصفحة تقوله.
    pub frame_cap: Option<u32>,
    /// مسار ملف الإعدادات على ويندوز، بصيغة presets (%LOCALAPPDATA% و <install>...).
    pub config_path: Option<String>,
    /// عناوين قسم «Issues unresolved».
    pub issues: Vec<String>,
    /// مكان ملفات الحفظ على ويندوز، بنفس الصيغة (و `<steam>` و `<uid>`).
    #[serde(default)]
    pub save_path: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct Entry {
    fetched_at: u64,
    facts: Option<Facts>,
    /// 2 = فيها مكان ملفات الحفظ. الأقدم ننسألها مرة ثانية.
    #[serde(default)]
    version: u32,
}

const ENTRY_VERSION: u32 = 2;

type Store = BTreeMap<String, Entry>;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------- قراءة النص

/// قيمة سطر مثل `|upscaling tech = DLSS 4, FSR 3` في قالب الصفحة.
fn field(wikitext: &str, name: &str) -> Option<String> {
    wikitext.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix('|')?;
        let (k, v) = rest.split_once('=')?;
        (k.trim().eq_ignore_ascii_case(name)).then(|| v.trim().to_string())
    })
}

/// يشيل الحواشي والقوالب والروابط من نص الويكي ويخلي الكلام بس.
fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    // الحواشي <ref ...>...</ref> و <ref .../>
    while let Some(start) = rest.find("<ref") {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let end = if let Some(close) = after.find("</ref>") {
            let self_close = after.find("/>").filter(|&p| p < after.find('>').unwrap_or(usize::MAX) + 1);
            self_close.map(|p| p + 2).unwrap_or(close + 6)
        } else {
            after.find('>').map(|p| p + 1).unwrap_or(after.len())
        };
        rest = &after[end.min(after.len())..];
    }
    out.push_str(rest);

    // القوالب {{...}}: نحذفها (غالباً أيقونات ومراجع).
    let mut plain = String::new();
    let mut depth = 0;
    let chars: Vec<char> = out.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{' && chars.get(i + 1) == Some(&'{') {
            depth += 1;
            i += 2;
            continue;
        }
        if chars[i] == '}' && chars.get(i + 1) == Some(&'}') && depth > 0 {
            depth -= 1;
            i += 2;
            continue;
        }
        if depth == 0 {
            plain.push(chars[i]);
        }
        i += 1;
    }

    // [[صفحة|نص]] -> نص، [[صفحة]] -> صفحة، [رابط نص] -> نص
    let mut text = String::new();
    let mut rest = plain.as_str();
    while let Some(start) = rest.find('[') {
        text.push_str(&rest[..start]);
        let double = rest[start..].starts_with("[[");
        let open = if double { 2 } else { 1 };
        let close_pat = if double { "]]" } else { "]" };
        let inner_start = start + open;
        let Some(len) = rest[inner_start..].find(close_pat) else {
            text.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let inner = &rest[inner_start..inner_start + len];
        let shown = if double {
            inner.rsplit('|').next().unwrap_or(inner).trim_start_matches('#')
        } else {
            inner.split_once(' ').map(|(_, t)| t).unwrap_or("")
        };
        text.push_str(shown);
        rest = &rest[inner_start + len + close_pat.len()..];
    }
    text.push_str(rest);
    text.replace("'''", "").replace("''", "").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// حد فريمات صريح: «capped at 120 FPS» أو «locked to 30 FPS» في جملة مو عن القوائم.
/// الأرقام الثانية (مثل «slider from 30 to 240» أو «issues above 250 fps») ما تنحسب حد.
fn cap_from_notes(notes: &str) -> Option<u32> {
    notes.split(['.', ';', '<']).find_map(|sentence| {
        let lower = sentence.to_lowercase();
        if lower.contains("menu") {
            return None;
        }
        let words: Vec<&str> = lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        words.windows(4).find_map(|w| {
            let verb = w[0].starts_with("cap") || w[0].starts_with("lock") || w[0].starts_with("limited");
            let n: u32 = w[2].parse().ok()?;
            (verb && (w[1] == "at" || w[1] == "to") && w[3].starts_with("fps") && (24..=1000).contains(&n))
                .then_some(n)
        })
    })
}

/// `{{P|localappdata}}\Game` -> `%LOCALAPPDATA%\Game`.
fn config_path(wikitext: &str) -> Option<String> {
    game_data_path(wikitext, "config")
}

/// مكان ملفات الحفظ على ويندوز (`{{Game data/saves|Windows|...}}`). فيه `<steam>` و `<uid>` لمجلد Steam.
fn save_path(wikitext: &str) -> Option<String> {
    game_data_path(wikitext, "saves")
}

fn game_data_path(wikitext: &str, kind: &str) -> Option<String> {
    let marker = format!("{{{{Game data/{kind}|Windows|");
    let line = wikitext.lines().find(|l| l.contains(&marker))?;
    let start = line.find(&marker)? + marker.len();
    // نهاية القالب: آخر "}}" بالسطر.
    let body = line[start..].trim_end();
    let body = body.strip_suffix("}}").unwrap_or(body);
    // أول مسار بس (ممكن فيه أكثر من واحد مفصولين بـ |).
    let mut first = String::new();
    let mut depth = 0;
    for (i, c) in body.char_indices() {
        if body[i..].starts_with("{{") {
            depth += 1;
        } else if body[i..].starts_with("}}") && depth > 0 {
            depth -= 1;
        } else if c == '|' && depth == 0 {
            break;
        }
        first.push(c);
    }
    let mut path = first.trim().to_string();
    for (from, to) in [
        ("{{P|localappdata}}", "%LOCALAPPDATA%"),
        ("{{P|appdata}}", "%APPDATA%"),
        ("{{P|userprofile\\Documents}}", "%USERPROFILE%\\Documents"),
        ("{{P|userprofile\\documents}}", "%USERPROFILE%\\Documents"),
        ("{{P|userprofile}}", "%USERPROFILE%"),
        ("{{P|game}}", "<install>"),
        ("{{P|userprofile\\Saved Games}}", "%USERPROFILE%\\Saved Games"),
        ("{{P|programdata}}", "%PROGRAMDATA%"),
        ("{{P|public}}", "%PUBLIC%"),
        ("{{P|steam}}", "<steam>"),
        ("{{P|uid}}", "<uid>"),
    ] {
        path = path.replace(from, to);
    }
    // أي قالب باقي (مثل مسار ريجستري أو Steam) ما نقدر نترجمه.
    (!path.is_empty() && !path.contains("{{")).then_some(path)
}

/// عناوين `===...===` تحت `==Issues unresolved==`.
fn issues(wikitext: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in wikitext.lines() {
        let t = line.trim();
        if t.starts_with("==") && !t.starts_with("===") {
            inside = t.trim_matches('=').trim().eq_ignore_ascii_case("Issues unresolved");
            continue;
        }
        if inside && t.starts_with("===") && !t.starts_with("====") {
            let title = clean(t.trim_matches('='));
            if !title.is_empty() {
                out.push(title);
            }
        }
    }
    out
}

fn is_true(value: Option<&String>) -> Option<bool> {
    match value.map(|v| v.trim().to_lowercase()).as_deref() {
        Some("true" | "limited" | "hackable") => Some(true),
        Some("false" | "n/a") => Some(false),
        _ => None,
    }
}

/// يحول نص صفحة PCGamingWiki لمعلومات. دالة صافية، تنختبر بدون شبكة.
pub fn parse(page: &str, wikitext: &str) -> Facts {
    let engine = wikitext
        .lines()
        .find_map(|l| l.split("{{Infobox game/row/engine|").nth(1))
        .map(|rest| {
            let body = rest.split("}}").next().unwrap_or("");
            let mut parts = body.split('|');
            let first = parts.next().unwrap_or("").trim().to_string();
            parts
                .find_map(|p| p.trim().strip_prefix("name=").map(|n| n.trim().to_string()))
                .unwrap_or(first)
        })
        .filter(|e| !e.is_empty());

    let upscaling: Vec<String> = field(wikitext, "upscaling tech")
        .map(|v| clean(&v))
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let frame_gen = is_true(field(wikitext, "frame gen").as_ref()).unwrap_or(false)
        || upscaling.iter().any(|u| {
            let u = u.to_lowercase();
            u.starts_with("dlss 3") || u.starts_with("dlss 4") || u.starts_with("fsr 3") || u.starts_with("fsr 4")
        });

    let fps_120 = field(wikitext, "120 fps");
    let notes = field(wikitext, "120 fps notes").map(|n| clean(&n)).filter(|n| !n.is_empty());
    let frame_cap = notes.as_deref().and_then(cap_from_notes).or_else(|| {
        // 60 تشتغل و 120 لا = اللعبة مقفولة على 60.
        (is_true(field(wikitext, "60 fps").as_ref()) == Some(true) && is_true(fps_120.as_ref()) == Some(false))
            .then_some(60)
    });

    Facts {
        page: page.to_string(),
        url: format!("{SITE}/wiki/{}", page.replace(' ', "_")),
        engine,
        upscaling,
        frame_gen,
        ray_tracing: is_true(field(wikitext, "ray tracing").as_ref()),
        fps_60: field(wikitext, "60 fps"),
        fps_120,
        fps_notes: notes,
        frame_cap,
        config_path: config_path(wikitext),
        save_path: save_path(wikitext),
        issues: issues(wikitext),
    }
}

// ---------------------------------------------------------------- الشبكة

/// `%20` وأخواتها -> أحرف عادية.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(&text[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "_".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn headers() -> [(&'static str, &'static str); 1] {
    [("User-Agent", USER_AGENT)]
}

/// PCGamingWiki يسمح بـ 60 طلب بالدقيقة (ويحظر دقيقة لو زدت). كل طلب ينتظر لين يمر 1.1 ثانية من اللي قبله.
const MIN_GAP: Duration = Duration::from_millis(1100);
static LAST_REQUEST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

fn pace() {
    let mut last = LAST_REQUEST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(at) = *last {
        let since = at.elapsed();
        if since < MIN_GAP {
            std::thread::sleep(MIN_GAP - since);
        }
    }
    *last = Some(std::time::Instant::now());
}

fn get(http: &dyn Http, url: &str) -> Result<String, String> {
    if !cfg!(test) {
        pace();
    }
    http.get(url, &headers())
}

/// عنوان الصفحة للعبة: من رقم Steam إذا موجود، وإلا اسم اللعبة.
fn page_title(http: &dyn Http, game: &Game) -> Result<Option<String>, String> {
    if game.platform == "steam" {
        let url = format!("{SITE}/api/appid.php?appid={}", game.platform_id);
        if !cfg!(test) {
            pace();
        }
        if let Ok(final_url) = http.final_url(&url, &headers())
            && let Some(title) = final_url.split("/wiki/").nth(1) {
                return Ok(Some(percent_decode(title).replace('_', " ")));
            }
    }
    Ok(Some(game.name.clone()))
}

/// يدور صفحة اسمها يطابق اسم اللعبة (بعد التنظيف). أول 5 نتائج بس.
fn search(http: &dyn Http, name: &str) -> Result<Option<String>, String> {
    let url = format!(
        "{SITE}/w/api.php?action=query&list=search&srlimit=5&format=json&formatversion=2&srsearch={}",
        encode(name).replace('_', "%20")
    );
    let json: serde_json::Value = serde_json::from_str(&get(http, &url)?)
        .map_err(|_| crate::util::tr("رد PCGamingWiki مو مفهوم", "Unreadable reply from PCGamingWiki").to_string())?;
    let wanted = key(name);
    Ok(json["query"]["search"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|hit| hit["title"].as_str())
        .find(|title| key(title) == wanted)
        .map(String::from))
}

fn fetch(http: &dyn Http, game: &Game) -> Result<Option<Facts>, String> {
    let Some(title) = page_title(http, game)? else {
        return Ok(None);
    };
    let url = format!(
        "{SITE}/w/api.php?action=parse&prop=wikitext&format=json&formatversion=2&redirects=1&page={}",
        encode(&title)
    );
    let body = get(http, &url)?;
    let mut json: serde_json::Value =
        serde_json::from_str(&body).map_err(|_| crate::util::tr("رد PCGamingWiki مو مفهوم", "Unreadable reply from PCGamingWiki").to_string())?;
    if json.get("error").is_some() {
        // العنوان المباشر ما له صفحة (مثلاً فرق أحرف كبيرة وصغيرة): ندور بالاسم.
        let Some(found) = search(http, &game.name)? else {
            return Ok(None);
        };
        let url = format!(
            "{SITE}/w/api.php?action=parse&prop=wikitext&format=json&formatversion=2&redirects=1&page={}",
            encode(&found)
        );
        json = serde_json::from_str(&get(http, &url)?)
            .map_err(|_| crate::util::tr("رد PCGamingWiki مو مفهوم", "Unreadable reply from PCGamingWiki").to_string())?;
        if json.get("error").is_some() {
            return Ok(None);
        }
    }
    let page = json["parse"]["title"].as_str().unwrap_or(&title).to_string();
    let Some(wikitext) = json["parse"]["wikitext"].as_str() else {
        return Ok(None);
    };
    // لعبة بالاسم بس: نتأكد إن الصفحة هي نفس اللعبة.
    if game.platform != "steam" && key(&page) != key(&game.name) {
        return Ok(None);
    }
    Ok(Some(parse(&page, wikitext)))
}

fn is_stale(entry: Option<&Entry>, now: u64) -> bool {
    match entry {
        None => true,
        // صفحة انقرت قبل ما نقرا مكان ملفات الحفظ: نقراها مرة ثانية.
        Some(e) if e.facts.is_some() && e.version < ENTRY_VERSION => true,
        Some(e) => {
            let max_age = if e.facts.is_some() { REFRESH } else { RETRY_MISSING };
            now.saturating_sub(e.fetched_at) > max_age
        }
    }
}

/// يجيب معلومات الألعاب اللي ما عندها أو معلوماتها قديمة. يرجع عدد اللي سأل عنها.
pub fn refresh_with(http: &dyn Http, games: &[&Game], delay: Duration) -> Result<usize, String> {
    let mut store: Store = util::read_json(FILE)?;
    let now = now();
    let mut asked = 0;
    let mut last_error = None;
    for game in games {
        if !is_stale(store.get(&game.id), now) {
            continue;
        }
        std::thread::sleep(delay);
        asked += 1;
        match fetch(http, game) {
            Ok(facts) => {
                store.insert(game.id.clone(), Entry { fetched_at: now, facts, version: ENTRY_VERSION });
                // نحفظ كل 25 لعبة، عشان لو انقفل البرنامج في النص ما نعيد من الأول.
                if asked % 25 == 0 {
                    let _ = util::write_json(FILE, &store);
                }
            }
            // مشكلة شبكة: ما نسجل «ما لها صفحة»، نجرب المرة الجاية.
            Err(error) => last_error = Some(error),
        }
    }
    util::write_json(FILE, &store)?;
    match last_error {
        Some(error) if asked > 0 && store.values().all(|e| e.facts.is_none()) => Err(error),
        _ => Ok(asked),
    }
}

pub fn refresh(http: &dyn Http, games: &[&Game]) -> Result<usize, String> {
    refresh_with(http, games, Duration::from_millis(300))
}

/// المعلومات المحفوظة للعبة. ما يلمس الشبكة.
pub fn cached(game_id: &str) -> Option<Facts> {
    let store: Store = util::read_json(FILE).ok()?;
    store.get(game_id)?.facts.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::TimeToBeat;
    use crate::igdb::tests::Fake;

    /// مقطع من صفحة Cyberpunk 2077 الحقيقية (2026-11-14) مع إضافات تختبر الحالات.
    const SAMPLE: &str = r#"{{Infobox game
{{Infobox game/row/engine|REDengine|name=REDengine 4}}
}}
==Game data==
{{Game data|
{{Game data/config|Windows|{{P|localappdata}}\CD Projekt Red\Cyberpunk 2077}}
{{Game data/config|OS X|{{P|osxhome}}/Library/Application Support}}
}}
{{Video
|upscaling                  = true
|upscaling tech             = DLSS 4, FSR 2.1, FSR 3, XeSS 1.3<ref>{{Refurl|url=x}}</ref>
|ray tracing                = true
|60 fps                     = true
|60 fps notes               =
|120 fps                    = true
|120 fps notes              = Up to 240 FPS. See [[#High frame rate|High frame rate]] for more.
}}
==Issues unresolved==
===Traversal stutter===
Some text.
====Sub heading====
===[[Glossary:Shader|Shader]] compilation stutter===
==Issues fixed==
===Old crash===
"#;

    #[test]
    fn parses_a_real_page() {
        let f = parse("Cyberpunk 2077", SAMPLE);
        assert_eq!(f.engine.as_deref(), Some("REDengine 4"));
        assert_eq!(f.upscaling, ["DLSS 4", "FSR 2.1", "FSR 3", "XeSS 1.3"]);
        assert!(f.frame_gen);
        assert_eq!(f.ray_tracing, Some(true));
        assert_eq!(f.frame_cap, None, "«Up to 240» مو حد");
        assert_eq!(f.fps_notes.as_deref(), Some("Up to 240 FPS. See High frame rate for more."));
        assert_eq!(f.config_path.as_deref(), Some(r"%LOCALAPPDATA%\CD Projekt Red\Cyberpunk 2077"));
        assert_eq!(f.issues, ["Traversal stutter", "Shader compilation stutter"]);
        assert_eq!(f.url, "https://www.pcgamingwiki.com/wiki/Cyberpunk_2077");
    }

    #[test]
    fn reads_frame_caps() {
        let capped = SAMPLE.replace("Up to 240 FPS.", "Capped at 120 FPS, unlocking breaks physics.");
        assert_eq!(parse("x", &capped).frame_cap, Some(120));
        let sixty = SAMPLE.replace("|120 fps                    = true", "|120 fps                    = false");
        assert_eq!(parse("x", &sixty).frame_cap, Some(60));
        assert_eq!(cap_from_notes("Frame rate is locked to 30 FPS"), Some(30));
        assert_eq!(cap_from_notes("Runs at 240 FPS"), None);
        // نصوص حقيقية من الموقع كانت تنقرا غلط:
        assert_eq!(cap_from_notes("Slider limit from 30 FPS to 240 FPS. The frame rate will be capped in menu and in game."), None);
        assert_eq!(cap_from_notes("Separate framerate limiters for gameplay and menus are available (both default to 400 & 120 FPS respectively)."), None);
        assert_eq!(cap_from_notes("Some issues might occur at really high frame rates (250+ fps). Consider capping the framerate to a lower value."), None);
        assert_eq!(cap_from_notes("Capped at 120 FPS (use RE5Fix to uncap). Frame rates above 30 FPS may break certain boss fights."), Some(120));
    }

    #[test]
    fn cleans_wiki_markup() {
        assert_eq!(clean("'''DLSS''' [[Nvidia|NVIDIA]] [https://x.com site] {{cn}} text"), "DLSS NVIDIA site text");
        assert_eq!(percent_decode("Marvel%27s_Guardians"), "Marvel's_Guardians");
        assert_eq!(encode("Lies of P"), "Lies_of_P");
    }

    fn game(platform: &str, id: &str, name: &str) -> Game {
        Game {
            id: format!("{platform}:{id}"),
            name: name.into(),
            platform: platform.into(),
            platform_id: id.into(),
            install_path: None,
            installed: true,
            cover_path: None,
            cover_fallback: None,
            alternatives: Vec::new(),
            launch: None,
            time_to_beat: TimeToBeat::default(),
            last_played: None,
            ownership: None,
            owner: None,
        }
    }

    #[test]
    fn fetches_by_steam_id_and_checks_names_for_others() {
        let wikitext = serde_json::json!({ "parse": { "title": "Cyberpunk 2077", "wikitext": SAMPLE } }).to_string();
        let fake = Fake::new(&[
            ("appid.php", "https://www.pcgamingwiki.com/wiki/Cyberpunk_2077"),
            ("api.php", wikitext.as_str()),
        ]);
        let facts = fetch(&fake, &game("steam", "1091500", "Whatever")).unwrap().unwrap();
        assert_eq!(facts.page, "Cyberpunk 2077");
        assert!(fake.log.borrow()[1].0.contains("page=Cyberpunk_2077"));

        // لعبة مو من Steam واسمها ما يطابق الصفحة: ما ناخذها.
        assert!(fetch(&fake, &game("epic", "x", "Some Other Game")).unwrap().is_none());
        assert!(fetch(&fake, &game("epic", "x", "Cyberpunk 2077")).unwrap().is_some());
    }

    #[test]
    fn reads_the_save_location() {
        let text = r"{{Game data|
{{Game data/config|Windows|{{P|localappdata}}\Marvel\Saved\Config\Windows\}}
{{Game data/saves|Windows|{{P|steam}}\userdata\{{P|uid}}\2767030\}}
}}";
        assert_eq!(save_path(text).as_deref(), Some(r"<steam>\userdata\<uid>\2767030\"));
        assert_eq!(config_path(text).as_deref(), Some(r"%LOCALAPPDATA%\Marvel\Saved\Config\Windows\"));
        let docs = r"{{Game data/saves|Windows|{{P|userprofile\Documents}}\My Games\Game\}}";
        assert_eq!(save_path(docs).as_deref(), Some(r"%USERPROFILE%\Documents\My Games\Game\"));
        assert_eq!(save_path(r"{{Game data/saves|Windows|{{P|hkcu}}\Software\X}}"), None);
    }
}

