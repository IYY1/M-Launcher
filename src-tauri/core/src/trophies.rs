//! الكؤوس: لما تفتح إنجاز في لعبة Steam وانت تلعب، نعرف على طول ونطلّع إشعار فوق اللعبة.
//!
//! Steam يكتب إنجازاتك في `appcache\stats\UserGameStats_<حساب>_<لعبة>.bin` أول ما تفتحها. وقت ما
//! فيه لعبة Steam شغالة نشيك تاريخ الملف بس (خفيف)، ولو تغيّر نقراه ونقارن باللي كان مفتوح.
//! الدرجة من ندرة الإنجاز (كم % من لاعبين Steam عندهم): ذهب أقل من 10% (نفس «النادر» في Steam)،
//! فضة 10–30%، برونز أكثر. وبلاتينيوم لما تكمل كل إنجازات اللعبة. الكؤوس بلغة البرنامج (اسم الإنجاز بالعربي لو اللعبة فيها).

use crate::achievements::{self, Achievement};
use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::SystemTime;

const SETTINGS: &str = "trophies.json";
/// الكؤوس اللي طلعت لك قبل (لكل لعبة)، عشان ما تتكرر: لو بدّلت حسابك واللعبة رجعت فتحت نفس الإنجازات
/// (مثل Marvel Rivals)، أو انفتحت نفس اللعبة في حساب ثاني. "__platinum__" = طلع بلاتينيومها.
const SEEN: &str = "trophies-seen.json";
const PLATINUM_KEY: &str = "__platinum__";

fn seen_all() -> BTreeMap<String, BTreeSet<String>> {
    util::read_json(SEEN).unwrap_or_default()
}

/// يشيل اللي طلع قبل من الإشعارات، ويحفظ الباقي إنه طلع. دالة صافية على `seen`.
pub fn drop_repeats(popups: Vec<(Popup, String)>, seen: &mut BTreeSet<String>) -> Vec<Popup> {
    popups.into_iter().filter(|(_, key)| seen.insert(key.clone())).map(|(p, _)| p).collect()
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// إشعار فوق اللعبة لما تاخذ كأس.
    pub enabled: bool,
    pub sound: bool,
    /// "top-left" أو "top-right".
    pub position: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: true, sound: true, position: "top-left".into() }
    }
}

/// الإعدادات في الذاكرة (تنقرا من الملف أول مرة بس، وتتحدث مع `set_settings`).
static SETTINGS_MEMORY: std::sync::RwLock<Option<Settings>> = std::sync::RwLock::new(None);

pub fn settings() -> Settings {
    if cfg!(test) {
        return util::read_json(SETTINGS).unwrap_or_default();
    }
    if let Some(s) = SETTINGS_MEMORY.read().ok().and_then(|m| m.clone()) {
        return s;
    }
    let loaded: Settings = util::read_json(SETTINGS).unwrap_or_default();
    if let Ok(mut m) = SETTINGS_MEMORY.write() {
        *m = Some(loaded.clone());
    }
    loaded
}

pub fn set_settings(s: &Settings) -> Result<(), String> {
    util::write_json(SETTINGS, s)?;
    if let Ok(mut m) = SETTINGS_MEMORY.write() {
        *m = Some(s.clone());
    }
    Ok(())
}

/// إشعار واحد (كأس، أو بلاتينيوم).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Popup {
    /// "bronze" | "silver" | "gold" | "platinum"
    pub kind: String,
    pub name: String,
    pub desc: String,
    pub icon: Option<String>,
    pub percent: Option<f64>,
    pub game: String,
    pub unlocked: usize,
    pub total: usize,
    /// ساعات لعبك (للبلاتينيوم: «ختمتها في كذا ساعة»).
    pub hours: Option<f64>,
    /// غلاف اللعبة (للمسة لونية خفيفة في طرف بطاقة البلاتينيوم).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    pub sound: bool,
    /// لغة البرنامج إنجليزي؟ (نافذة الكأس تكتب نصوصها بنفس اللغة)
    pub en: bool,
}

/// درجة الكأس من ندرته. ما نعرف النسبة = برونز. دالة صافية.
pub fn tier(percent: Option<f64>) -> &'static str {
    match percent {
        Some(p) if p < 10.0 => "gold",
        Some(p) if p < 30.0 => "silver",
        _ => "bronze",
    }
}

/// الإنجازات اللي انفتحت من آخر مرة. دالة صافية.
pub fn newly_unlocked<'a>(before: &BTreeSet<String>, now: &'a [Achievement]) -> Vec<&'a Achievement> {
    let mut fresh: Vec<&Achievement> = now.iter().filter(|a| a.unlocked && !before.contains(&a.api)).collect();
    // بترتيب ما انفتحت
    fresh.sort_by_key(|a| a.at.unwrap_or(0));
    fresh
}

/// إشعارات لعبة: كأس لكل إنجاز جديد، وبعدها بلاتينيوم لو صارت كلها مفتوحة الحين (وما كانت قبل). دالة صافية.
pub fn popups(game: &str, before: &BTreeSet<String>, now: &achievements::Achievements, hours: Option<f64>, sound: bool) -> Vec<Popup> {
    keyed_popups(game, before, now, hours, sound).into_iter().map(|(p, _)| p).collect()
}

/// نفس `popups` ومع كل إشعار مفتاحه (اسم الإنجاز الداخلي، أو مفتاح البلاتينيوم). دالة صافية.
pub fn keyed_popups(game: &str, before: &BTreeSet<String>, now: &achievements::Achievements, hours: Option<f64>, sound: bool) -> Vec<(Popup, String)> {
    keyed_popups_with_meta(None, game, &[], None, before, now, hours, sound)
}

/// نفس `keyed_popups` مع تمرير `app_id` وأنواع اللعبة وغلافها عشان البلاتينيوم يجيب اسمه الحقيقي ولمسة لونه.
#[allow(clippy::too_many_arguments)]
pub fn keyed_popups_with_meta(
    app_id: Option<&str>,
    game: &str,
    genres: &[String],
    cover: Option<String>,
    before: &BTreeSet<String>,
    now: &achievements::Achievements,
    hours: Option<f64>,
    sound: bool,
) -> Vec<(Popup, String)> {
    let en = util::is_en();
    let fresh = newly_unlocked(before, &now.list);
    let mut out: Vec<(Popup, String)> = fresh
        .iter()
        .map(|a| (Popup {
            kind: tier(a.percent).into(),
            name: a.name.clone(),
            desc: a.desc.clone(),
            icon: a.icon.clone(),
            percent: a.percent,
            game: game.to_string(),
            unlocked: now.unlocked,
            total: now.total,
            hours,
            cover: None,
            sound,
            en,
        }, a.api.clone()))
        .collect();
    let all_now = now.total > 0 && now.unlocked == now.total;
    let all_before = before.len() >= now.total;
    if !fresh.is_empty() && all_now && !all_before {
        // نسبة اللي ختموها = أندر إنجاز في اللعبة (أقرب شي نعرفه)
        let rarest = now.list.iter().filter_map(|a| a.percent).fold(None, |m: Option<f64>, p| Some(m.map_or(p, |m| m.min(p))));
        let meta = crate::platinum::resolve(app_id, game, &now.list, genres, en);
        out.push((Popup {
            kind: "platinum".into(),
            name: meta.title,
            desc: meta.desc,
            icon: meta.icon,
            percent: rarest,
            game: game.to_string(),
            unlocked: now.unlocked,
            total: now.total,
            hours,
            cover,
            sound,
            en,
        }, PLATINUM_KEY.to_string()));
    }
    out
}

/// يجيب غلاف اللعبة من المكتبة المحلية (بدون أي اتصال نت) لإضفاء لمسة لون اللعبة على البلاتينيوم.
fn cached_cover(game_id: &str, app_id: &str, name: &str) -> Option<String> {
    if cfg!(test) {
        return None;
    }
    crate::library::cached()
        .into_iter()
        .find(|g| g.id == game_id || g.platform_id == app_id || g.name.eq_ignore_ascii_case(name))
        .and_then(|g| g.cover_path.or(g.cover_fallback))
}

/// يجيب أنواع اللعبة من كاش التفاصيل المحلي (بدون أي اتصال نت) لمساعدة محرك البلاتينيوم الذكي.
fn cached_genres(game_id: &str, app_id: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct Entry {
        #[serde(default)]
        details: Option<crate::details::Details>,
    }
    let cache: BTreeMap<String, Entry> = util::read_json("game-details.json").unwrap_or_default();
    for key in [
        format!("{game_id}:en"),
        format!("{game_id}:ar"),
        format!("steam:{app_id}:en"),
        format!("steam:{app_id}:ar"),
    ] {
        if let Some(g) = cache.get(&key).and_then(|e| e.details.as_ref()).map(|d| d.genres.clone())
            && !g.is_empty() {
                return g;
            }
    }
    Vec::new()
}

/// ملف إنجازات اللعبة الأحدث (الحساب اللي يلعب الحين).
fn stats_file(app_id: &str) -> Option<(PathBuf, SystemTime)> {
    let dir = crate::steam::steam_root()?.join("appcache").join("stats");
    let suffix = format!("_{app_id}.bin");
    std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("UserGameStats_") && n.ends_with(&suffix)
        })
        .filter_map(|e| Some((e.path(), e.metadata().ok()?.modified().ok()?)))
        .max_by_key(|(_, t)| *t)
}

/// ملف إنجازات اللعبة اللي يتغير لما تفتح إنجاز. "local:<رقم>" = ملفات اللعبة نفسها على الجهاز.
fn marker(id: &str) -> Option<(PathBuf, SystemTime)> {
    // Epic ما عنده ملف على الجهاز: نسأله كل 30 ثانية (الوقت يتغير كل 30 ثانية فيعيد القراءة)
    if id.starts_with("epic:") {
        let bucket = SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 30 * 30).unwrap_or(0);
        return Some((PathBuf::from(id), std::time::UNIX_EPOCH + std::time::Duration::from_secs(bucket)));
    }
    #[cfg(feature = "local-ach")]
    if let Some(app_id) = id.strip_prefix("local:") {
        return crate::local_ach::marker(app_id);
    }
    stats_file(id)
}

/// إنجازات اللعبة الحين (من Steam، أو من ملفاتها على الجهاز).
fn current(http: &dyn Http, id: &str) -> Option<achievements::Achievements> {
    if let Some(ns) = id.strip_prefix("epic:") {
        return crate::epic_ach::for_namespace(http, ns, !util::is_en());
    }
    #[cfg(feature = "local-ach")]
    if let Some(app_id) = id.strip_prefix("local:") {
        return crate::local_ach::for_app(http, app_id, !util::is_en());
    }
    achievements::for_app_in(http, id, !util::is_en())
}

/// رقم اللعبة في Steam بدون "local:" (نفس اللعبة ما تتكرر جوائزها بين Steam والملفات).
fn base_id(id: &str) -> &str {
    id.strip_prefix("local:").unwrap_or(id)
}

type WatchedGame = (Option<PathBuf>, Option<SystemTime>, BTreeSet<String>);

/// يتابع ألعاب Steam الشغالة. نسخة وحدة تعيش طول ما البرنامج شغال.
#[derive(Default)]
pub struct Watcher {
    /// لكل لعبة شغالة: ملفها وآخر تاريخ شفناه، والإنجازات المفتوحة وقتها.
    games: BTreeMap<String, WatchedGame>,
}

impl Watcher {
    /// ينادى كل ثانيتين بالألعاب الشغالة (رقمها في Steam واسمها، وساعات لعبها). يرجع الإشعارات الجديدة.
    pub fn tick(&mut self, http: &dyn Http, running: &[(String, String, Option<f64>)], sound: bool) -> Vec<Popup> {
        self.games.retain(|id, _| running.iter().any(|(r, _, _)| r == id));
        let mut out = Vec::new();
        for (id, name, hours) in running {
            let file = marker(id);
            let app_id = &base_id(id).to_string();
            let entry = self.games.entry(id.clone());
            let state = match entry {
                std::collections::btree_map::Entry::Vacant(v) => {
                    // أول مرة نشوف اللعبة: نحفظ وش مفتوح، بدون إشعارات. وكل اللي مفتوح في أي حساب
                    // على الجهاز ينحسب «طلع قبل»، فلو اللعبة رجعت فتحته في حساب ثاني ما يتكرر.
                    let now = current(http, id);
                    let open: BTreeSet<String> = now.as_ref().map(|a| a.list.iter().filter(|x| x.unlocked).map(|x| x.api.clone()).collect()).unwrap_or_default();
                    let mut all = seen_all();
                    let seen = all.entry(app_id.clone()).or_default();
                    let before = seen.len();
                    seen.extend(achievements::unlocked_any_account(app_id));
                    seen.extend(open.iter().cloned());
                    if now.as_ref().is_some_and(|a| a.total > 0 && a.unlocked == a.total) {
                        seen.insert(PLATINUM_KEY.into());
                    }
                    if seen.len() != before {
                        let _ = util::write_json(SEEN, &all);
                    }
                    v.insert((file.as_ref().map(|f| f.0.clone()), file.as_ref().map(|f| f.1), open));
                    continue;
                }
                std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
            };
            let Some((path, modified)) = file else { continue };
            if state.0.as_ref() == Some(&path) && state.1 == Some(modified) {
                continue;
            }
            state.0 = Some(path);
            state.1 = Some(modified);
            let Some(now) = current(http, id) else { continue };
            let genres = cached_genres(id, app_id);
            let cover = cached_cover(id, app_id, name);
            let fresh = keyed_popups_with_meta(Some(app_id), name, &genres, cover, &state.2, &now, *hours, sound);
            if !fresh.is_empty() {
                let mut all = seen_all();
                let shown = drop_repeats(fresh, all.entry(app_id.clone()).or_default());
                let _ = util::write_json(SEEN, &all);
                out.extend(shown);
            }
            state.2 = now.list.iter().filter(|a| a.unlocked).map(|a| a.api.clone()).collect();
        }
        out
    }
}

static SAMPLE_STEP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// إشعار تجربة من الإعدادات (شكل كل درجة).
/// في البلاتينيوم: يختار لعبة حقيقية من مكتبتك (ويتبدّل بينها كل ضغطة) مع اسم تروفي البلاتينيوم
/// الحقيقي من بلايستيشن أو المولّد ذكياً لها — وما يطلع "M Launcher" أبداً.
pub fn sample(kind: &str, sound: bool) -> Popup {
    let en = util::is_en();
    let step = SAMPLE_STEP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

    if kind == "platinum" {
        let library = if cfg!(test) { Vec::new() } else { crate::library::cached() };
        if !library.is_empty() {
            let mins = crate::playtime::minutes_for(&library);
            // نفضّل الألعاب المثبتة أو اللي لعبت فيها أو اللي عندها اسم بلايستيشن حقيقي
            let mut picks: Vec<&crate::game::Game> = library
                .iter()
                .filter(|g| !g.name.trim().is_empty())
                .collect();
            picks.sort_by(|a, b| {
                let a_ps = crate::platinum::lookup_playstation(Some(&a.platform_id), &a.name, en).is_some();
                let b_ps = crate::platinum::lookup_playstation(Some(&b.platform_id), &b.name, en).is_some();
                let a_m = mins.get(&a.id).copied().unwrap_or(0);
                let b_m = mins.get(&b.id).copied().unwrap_or(0);
                b.installed
                    .cmp(&a.installed)
                    .then(b_ps.cmp(&a_ps))
                    .then(b_m.cmp(&a_m))
                    .then(a.name.cmp(&b.name))
            });
            let pool = picks.len().min(12);
            if pool > 0 {
                let g = picks[step % pool];
                let genres = cached_genres(&g.id, &g.platform_id);
                let meta = crate::platinum::resolve(Some(&g.platform_id), &g.name, &[], &genres, en);
                let hours = mins
                    .get(&g.id)
                    .copied()
                    .filter(|&m| m >= 60)
                    .map(|m| ((m as f64 / 60.0) * 10.0).round() / 10.0);
                return Popup {
                    kind: "platinum".into(),
                    name: meta.title,
                    desc: meta.desc,
                    icon: meta.icon,
                    percent: Some(1.2),
                    game: g.name.clone(),
                    unlocked: 42,
                    total: 42,
                    hours,
                    cover: g.cover_path.clone().or_else(|| g.cover_fallback.clone()),
                    sound,
                    en,
                };
            }
        }
        let (app_id, game, hours, total, pct) = crate::platinum::fallback_showcase_game(step);
        let meta = crate::platinum::resolve(Some(app_id), game, &[], &[], en);
        return Popup {
            kind: "platinum".into(),
            name: meta.title,
            desc: meta.desc,
            icon: meta.icon,
            percent: Some(pct),
            game: game.into(),
            unlocked: total,
            total,
            hours: Some(hours),
            cover: None,
            sound,
            en,
        };
    }

    let (name, desc, percent) = match kind {
        "gold" => (if en { "Ghost in the Vault" } else { "شبح الخزنة" }, if en { "Finish a heist without being seen" } else { "خلّص سرقة بدون ما أحد يشوفك" }, Some(4.3)),
        "silver" => (if en { "Light Fingers" } else { "أصابع خفيفة" }, if en { "Steal 50 items in one night" } else { "اسرق 50 غرض في ليلة وحدة" }, Some(18.0)),
        _ => (if en { "First Steps" } else { "أول الخطوات" }, if en { "Finish the tutorial" } else { "خلّص الشرح" }, Some(62.4)),
    };
    Popup {
        kind: if ["bronze", "silver", "gold"].contains(&kind) { kind.into() } else { "bronze".into() },
        name: name.into(),
        desc: desc.into(),
        icon: None,
        percent,
        game: util::tr("تجربة", "Test").into(),
        unlocked: 28,
        total: 42,
        hours: Some(31.0),
        cover: None,
        sound,
        en,
    }
}

// ───────────────────── 3. إطفاء إشعارات Steam داخل الألعاب تلقائياً ─────────────────────

/// هل `"DisableToastsInGame"` مفعّل في `localconfig.vdf`؟ دالة صافية.
pub fn steam_toasts_disabled(vdf: &str) -> bool {
    let parsed = crate::vdf::parse(vdf);
    parsed
        .get("UserLocalConfigStore")
        .and_then(|root| root.str("DisableToastsInGame"))
        .is_some_and(|v| v == "1")
}

/// يعدّل (أو يضيف) `"DisableToastsInGame"` مباشرة داخل `"UserLocalConfigStore"` بدون ما يغيّر باقي الملف. دالة صافية.
pub fn set_steam_toasts_in_vdf(vdf: &str, disable: bool) -> String {
    let val = if disable { "1" } else { "0" };
    let mut out = Vec::new();
    let mut depth: i32 = 0;
    let mut replaced = false;

    for raw in vdf.lines() {
        let trimmed = raw.trim();
        if trimmed == "{" {
            depth += 1;
            out.push(raw.to_string());
            continue;
        }
        if trimmed == "}" {
            if depth == 1 && !replaced {
                out.push(format!("\t\"DisableToastsInGame\"\t\t\"{val}\""));
                replaced = true;
            }
            depth = (depth - 1).max(0);
            out.push(raw.to_string());
            continue;
        }
        if depth == 1 && trimmed.to_ascii_lowercase().starts_with("\"disabletoastsingame\"") {
            let indent: String = raw.chars().take_while(|c| c.is_whitespace()).collect();
            out.push(format!("{indent}\"DisableToastsInGame\"\t\t\"{val}\""));
            replaced = true;
            continue;
        }
        out.push(raw.to_string());
    }
    let mut joined = out.join("\n");
    if vdf.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

/// هل إشعارات Steam داخل الألعاب مطفية حالياً؟ (None لو Steam مو مثبت).
pub fn steam_toasts_muted() -> Option<bool> {
    let root = crate::steam::steam_root()?;
    let active = crate::steam_owned::active_account(&root);
    let candidate = active
        .map(|a| root.join("userdata").join(a.to_string()).join("config").join("localconfig.vdf"))
        .filter(|p| p.is_file())
        .or_else(|| {
            std::fs::read_dir(root.join("userdata"))
                .ok()?
                .flatten()
                .map(|e| e.path().join("config").join("localconfig.vdf"))
                .find(|p| p.is_file())
        })?;
    let text = std::fs::read_to_string(candidate).ok()?;
    Some(steam_toasts_disabled(&text))
}

/// يطفي أو يشغّل إشعارات Steam داخل الألعاب (`DisableToastsInGame`) لكل حسابات Steam على الجهاز.
/// يقفل Steam بهدوء وقت التعديل ثم يعيد تشغيله عشان Steam ما يمسح التغيير (ويرفض لو فيه لعبة شغالة).
pub fn set_steam_toasts_muted(disable: bool) -> Result<(), String> {
    crate::account_switch::with_steam_stopped(|root| {
        let ud = root.join("userdata");
        let entries = std::fs::read_dir(&ud).map_err(|_| {
            util::tr("ما لقيت مجلد حسابات Steam (userdata)", "Steam userdata folder not found").to_string()
        })?;
        let mut updated_any = false;
        for entry in entries.flatten() {
            let path = entry.path().join("config").join("localconfig.vdf");
            if !path.is_file() {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let next = set_steam_toasts_in_vdf(&text, disable);
            crate::account_switch::write_with_backup(&path, &next)?;
            updated_any = true;
        }
        if !updated_any {
            return Err(util::tr("ما لقيت ملف إعدادات Steam (localconfig.vdf)", "Steam localconfig.vdf not found").into());
        }
        Ok(())
    })
}

// ───────────────────── 4. مستوى ونقاط الكؤوس (بأسلوب بلايستيشن 1–999) ─────────────────────

pub const POINTS_BRONZE: u64 = 15;
pub const POINTS_SILVER: u64 = 30;
pub const POINTS_GOLD: u64 = 90;
pub const POINTS_PLATINUM: u64 = 300;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlatinumGame {
    pub id: String,
    pub name: String,
    pub total: usize,
    /// اسم تروفي البلاتينيوم الحقيقي من بلايستيشن أو المولّد ذكياً للعبة.
    pub platinum_title: String,
    /// ساعات اللعب لو متوفرة.
    pub hours: Option<f64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClosestGame {
    pub id: String,
    pub name: String,
    pub unlocked: usize,
    pub total: usize,
    pub pct: u8,
    pub remaining: usize,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrophyProfile {
    pub level: u32,
    /// "bronze" | "silver" | "gold" | "platinum"
    pub rank: String,
    pub points: u64,
    /// نسبة التقدّم نحو المستوى الجاي (0–99).
    pub progress_pct: u8,
    pub points_to_next: u64,
    pub bronze: u64,
    pub silver: u64,
    pub gold: u64,
    pub platinum: u64,
    pub total: u64,
    pub games_with_trophies: usize,
    pub platinum_games: Vec<PlatinumGame>,
    pub closest_games: Vec<ClosestGame>,
}

/// يحسب المستوى (1–999)، الدرجة، نسبة التقدّم، والنقاط المتبقية للمستوى الجاي (نظام نقاط بلايستيشن الحديث). دالة صافية.
pub fn level_from_points(points: u64) -> (u32, &'static str, u8, u64) {
    // شرائح المستويات: 1..99 (60 نقطة/مستوى)، 100..199 (90)، 200..299 (450)، ثم +450 كل 100 مستوى.
    let tiers: [(u32, u64); 10] = [
        (99, 60),
        (100, 90),
        (100, 450),
        (100, 900),
        (100, 1350),
        (100, 1800),
        (100, 2250),
        (100, 2700),
        (100, 3150),
        (100, 3600),
    ];
    let mut level: u32 = 1;
    let mut rem = points;
    for (span, step) in tiers {
        let band = span as u64 * step;
        if rem < band {
            let gained = (rem / step) as u32;
            level += gained;
            let in_level = rem % step;
            let pct = ((in_level * 100) / step).min(99) as u8;
            let to_next = step - in_level;
            return (level, rank_for_level(level), pct, to_next);
        }
        level += span;
        rem -= band;
    }
    (999, "platinum", 100, 0)
}

fn rank_for_level(level: u32) -> &'static str {
    match level {
        0..=99 => "bronze",
        100..=299 => "silver",
        300..=599 => "gold",
        _ => "platinum",
    }
}

struct OfflineHttp;
impl Http for OfflineHttp {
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

/// ملخص كؤوسك ومستواك من الملفات المحلية والكاش بدون أي طلبات نت (سريع جداً).
pub fn profile_summary(games: &[crate::game::Game]) -> TrophyProfile {
    let en = util::is_en();
    let mut bronze = 0u64;
    let mut silver = 0u64;
    let mut gold = 0u64;
    let mut platinum = 0u64;
    let mut games_with_trophies = 0usize;
    let mut platinum_games = Vec::new();
    let mut closest_games = Vec::new();
    let mut counted_steam: BTreeSet<String> = BTreeSet::new();
    let mins = crate::playtime::minutes_for(games);

    let by_steam: BTreeMap<&str, &crate::game::Game> = games
        .iter()
        .filter(|g| g.platform == "steam")
        .map(|g| (g.platform_id.as_str(), g))
        .collect();

    let mut tally = |id: String, app_id: &str, name: String, list: &achievements::Achievements| {
        if list.unlocked == 0 {
            return;
        }
        games_with_trophies += 1;
        for a in list.list.iter().filter(|a| a.unlocked) {
            match tier(a.percent) {
                "gold" => gold += 1,
                "silver" => silver += 1,
                _ => bronze += 1,
            }
        }
        if list.total > 0 && list.unlocked == list.total {
            platinum += 1;
            let genres = cached_genres(&id, app_id);
            let meta = crate::platinum::resolve(Some(app_id), &name, &list.list, &genres, en);
            let hours = mins
                .get(&id)
                .copied()
                .filter(|&m| m >= 30)
                .map(|m| ((m as f64 / 60.0) * 10.0).round() / 10.0);
            platinum_games.push(PlatinumGame {
                id,
                name,
                total: list.total,
                platinum_title: meta.title,
                hours,
            });
        } else if list.total >= 5 && list.unlocked < list.total {
            let pct = ((list.unlocked * 100) / list.total).min(99) as u8;
            if pct >= 50 {
                closest_games.push(ClosestGame {
                    id,
                    name,
                    unlocked: list.unlocked,
                    total: list.total,
                    pct,
                    remaining: list.total - list.unlocked,
                });
            }
        }
    };

    // 1. إنجازات Steam من ملفات appcache\stats مباشرة (بدون شبكة، وبأعلى عدد مفتوح عبر الحسابات)
    if let Some(stats_dir) = crate::steam::steam_root().map(|r| r.join("appcache").join("stats"))
        && let Ok(entries) = std::fs::read_dir(&stats_dir) {
            for entry in entries.flatten() {
                let fname = entry.file_name().to_string_lossy().to_string();
                let Some(app_id) = fname
                    .strip_prefix("UserGameStatsSchema_")
                    .and_then(|s| s.strip_suffix(".bin"))
                    .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
                else {
                    continue;
                };
                if !counted_steam.insert(app_id.to_string()) {
                    continue;
                }
                if let Some(list) = achievements::for_app_in(&OfflineHttp, app_id, false) {
                    let (gid, gname) = by_steam
                        .get(app_id)
                        .map(|g| (g.id.clone(), g.name.clone()))
                        .unwrap_or_else(|| (format!("steam:{app_id}"), format!("Steam #{app_id}")));
                    tally(gid, app_id, gname, &list);
                }
            }
        }

    // 2. إنجازات الألعاب المحلية (ميزة local-ach) اللي مو محسوبة فوق
    #[cfg(feature = "local-ach")]
    {
        for g in games.iter().filter(|g| g.platform != "steam") {
            let sid = g
                .alternatives
                .iter()
                .find(|a| a.platform == "steam")
                .and_then(|a| a.launch.target.strip_prefix("steam://rungameid/"))
                .map(String::from)
                .or_else(|| g.install_path.as_deref().and_then(crate::local_ach::app_id_for));
            let Some(sid) = sid else { continue };
            if !counted_steam.insert(sid.clone()) {
                continue;
            }
            if let Some(list) = crate::local_ach::for_app(&OfflineHttp, &sid, false) {
                tally(g.id.clone(), &sid, g.name.clone(), &list);
            }
        }
    }

    platinum_games.sort_by(|a, b| b.total.cmp(&a.total).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    closest_games.sort_by(|a, b| {
        b.pct
            .cmp(&a.pct)
            .then(a.remaining.cmp(&b.remaining))
            .then(b.total.cmp(&a.total))
    });
    closest_games.truncate(8);
    let points = bronze * POINTS_BRONZE + silver * POINTS_SILVER + gold * POINTS_GOLD + platinum * POINTS_PLATINUM;
    let total = bronze + silver + gold + platinum;
    let (level, rank, progress_pct, points_to_next) = level_from_points(points);
    TrophyProfile {
        level,
        rank: rank.into(),
        points,
        progress_pct,
        points_to_next,
        bronze,
        silver,
        gold,
        platinum,
        total,
        games_with_trophies,
        platinum_games,
        closest_games,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achievements::Achievements;

    fn ach(api: &str, unlocked: bool, at: u64, percent: f64) -> Achievement {
        Achievement { api: api.into(), name: api.into(), unlocked, at: unlocked.then_some(at), percent: Some(percent), ..Default::default() }
    }

    #[test]
    fn tiers_follow_rarity() {
        assert_eq!(tier(Some(62.0)), "bronze");
        assert_eq!(tier(Some(30.0)), "bronze");
        assert_eq!(tier(Some(18.0)), "silver");
        assert_eq!(tier(Some(9.9)), "gold");
        assert_eq!(tier(None), "bronze");
    }

    #[test]
    fn new_unlocks_and_platinum() {
        let before: BTreeSet<String> = ["a".to_string()].into();
        let now = Achievements {
            total: 3,
            unlocked: 3,
            account: None,
            list: vec![ach("a", true, 1, 70.0), ach("c", true, 30, 5.0), ach("b", true, 20, 20.0)],
        };
        let p = popups("Game", &before, &now, Some(12.0), true);
        let kinds: Vec<&str> = p.iter().map(|x| x.kind.as_str()).collect();
        assert_eq!(kinds, vec!["silver", "gold", "platinum"], "in unlock order, then platinum");
        assert_eq!(p[2].percent, Some(5.0));
        // ما فيه جديد: ولا شي
        let all: BTreeSet<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        assert!(popups("Game", &all, &now, None, true).is_empty());
        // جديد بس مو كلها: بدون بلاتينيوم
        let partial = Achievements { total: 3, unlocked: 2, account: None, list: vec![ach("a", true, 1, 70.0), ach("b", true, 2, 20.0), ach("c", false, 0, 5.0)] };
        assert_eq!(popups("Game", &before, &partial, None, true).len(), 1);
    }

    #[test]
    fn repeats_are_dropped() {
        let before: BTreeSet<String> = BTreeSet::new();
        let now = Achievements { total: 2, unlocked: 2, account: None, list: vec![ach("a", true, 1, 70.0), ach("b", true, 2, 5.0)] };
        // «a» طلع قبل (في حساب ثاني): يطلع «b» والبلاتينيوم بس
        let mut seen: BTreeSet<String> = ["a".to_string()].into();
        let shown = drop_repeats(keyed_popups("Game", &before, &now, None, true), &mut seen);
        let kinds: Vec<&str> = shown.iter().map(|p| p.kind.as_str()).collect();
        assert_eq!(kinds, vec!["gold", "platinum"]);
        // مرة ثانية (اللعبة رجعت فتحتهم): ولا شي
        assert!(drop_repeats(keyed_popups("Game", &before, &now, None, true), &mut seen).is_empty());
    }

    #[test]
    fn steam_toasts_vdf_toggle_preserves_rest() {
        let vdf = "\"UserLocalConfigStore\"\n{\n\t\"LibraryDisplaySize\"\t\t\"0\"\n}\n";
        assert!(!steam_toasts_disabled(vdf));
        let muted = set_steam_toasts_in_vdf(vdf, true);
        assert!(steam_toasts_disabled(&muted));
        assert!(muted.contains("\"LibraryDisplaySize\"\t\t\"0\""));
        let unmuted = set_steam_toasts_in_vdf(&muted, false);
        assert!(!steam_toasts_disabled(&unmuted));
        assert_eq!(unmuted.matches("DisableToastsInGame").count(), 1);
    }

    #[test]
    fn trophy_level_and_ranks_match_points() {
        assert_eq!(level_from_points(0), (1, "bronze", 0, 60));
        assert_eq!(level_from_points(30), (1, "bronze", 50, 30));
        assert_eq!(level_from_points(60), (2, "bronze", 0, 60));
        assert_eq!(level_from_points(99 * 60), (100, "silver", 0, 90));
        assert_eq!(level_from_points(99 * 60 + 100 * 90 + 100 * 450), (300, "gold", 0, 900));
    }
}
