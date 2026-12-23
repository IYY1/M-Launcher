//! رادار التخفيضات حسب ذوقك.
//!
//! 1. ذوقك: من أكثر ألعاب Steam لعبتها (الساعات بوزن مخفف، عشان لعبة 1,700 ساعة ما تغطي على الباقي)
//!    ومن «ألعاب أحبها» اللي تختارها بنفسك (وزنها أكبر ومضمون تمثيلها). أنواع كل لعبة من SteamSpy (محفوظة).
//! 2. المرشحين: لكل نوع من أنواعك (أول 8)، SteamSpy يعطي ألعابه بطلب واحد — مع كاش محلي للأنواع
//!    عشان التحديث وتغيير «ألعاب أحبها» يكون بثواني بدل إعادة تحميل كل شي.
//! 3. الترتيب: الشبه بذوقك أولاً (بمقياس أدق 0..100)، مع دفعة ذكية للألعاب الجديدة والأعلى تقييماً والأقوى تخفيضاً.
//! 4. السعر المباشر من Steam بطلب واحد لأول 50 لعبة، مع تكرير أدق لتاقات الألعاب المرشحة في الخلفية بدون ما يعلّق المستخدم.
//! 5. قفل طلب واحد (Single-Flight): لو رجع المستخدم للصفحة أو ضغط تحديث أكثر من مرة ما تتكرر الطلبات ولا يصير حظر من SteamSpy.
//!
//! الربط بالبرنامج في `lib.rs`، و«2D» و«Atmospheric» تنحسب في الذوق.

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

const FILE: &str = "radar.json";
const TAGS: &str = "steamspy-tags.json";
const TAG_SETS: &str = "steamspy-tag-sets.json";
const LOVES: &str = "radar-loves.json";
const MAX_AGE_SECS: u64 = 24 * 3600;
/// صلاحية كاش قوائم الأنواع (SteamSpy يحدّث بياناته تقريباً مرة باليوم).
const TAG_SET_TTL_SECS: u64 = 12 * 3600;
/// مع التحديث اليدوي: إذا الكاش عمره أقل من 3 ساعات نكتفي بتحديث أسعار Steam المباشرة (ثانية واحدة تقريباً).
const TAG_SET_FORCE_TTL_SECS: u64 = 3 * 3600;
/// تنظيف الأنواع القديمة من الكاش بعد أسبوع عشان ما يكبر الملف.
const TAG_SET_PRUNE_SECS: u64 = 7 * 24 * 3600;
/// الحد الأدنى بين بداية كل طلب لـ SteamSpy (بدل انتظار 1100ms كاملة بعد انتهاء الطلب).
const SPY_INTERVAL_MS: u64 = 1050;
const AGENT: (&str, &str) = ("User-Agent", "MESH-Launcher/0.1");

/// تاقات عامة أو تقنية ما تعبّر عن ذوق حقيقي (أغلب ألعاب Steam فيها «Action» أو «Adventure»).
/// «2D» و «Atmospheric» مو منها: فيه ناس يحبونها بالذات.
const GENERIC: [&str; 26] = [
    "Singleplayer",
    "Single-player",
    "Multiplayer",
    "Multi-player",
    "Great Soundtrack",
    "Soundtrack",
    "Early Access",
    "Free to Play",
    "Indie",
    "Controller",
    "Full controller support",
    "Partial Controller Support",
    "Steam Achievements",
    "Steam Cloud",
    "Action",
    "Adventure",
    "Casual",
    "3D",
    "Classic",
    "Moddable",
    "Replay Value",
    "Violent",
    "Gore",
    "Sexual Content",
    "Nudity",
    "Mature",
];

/// كم نوع من أنواعك نسأل عنه (نفس العدد المعروض في الواجهة).
const TASTE_TAGS: usize = 8;
/// أقل تخفيض، وأقل تقييمات، وأقل نسبة إيجابية.
const MIN_DISCOUNT: u32 = 20;
const MIN_REVIEWS: u64 = 500;
const MIN_POSITIVE: f64 = 0.75;
/// أقصى عدد ألعاب مرشحة نحدث تاقاتها بشكل متزامن داخل التحديث السريع (الباقي يتكمّل بالخلفية).
const MAX_SYNC_REFINE: usize = 4;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Loves {
    /// ألعاب تحبها (أرقامها في Steam) وأسماؤها.
    pub loves: Vec<(String, String)>,
    /// ألعاب ما تبيها تأثر على ذوقك (مثل لعبة تلعبها مع الشباب بس).
    pub ignore: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Pick {
    pub app_id: String,
    pub name: String,
    pub savings: u32,
    /// السعر بالدولار (Steam أمريكا) قبل وبعد.
    pub price: f64,
    pub normal: f64,
    pub deal_id: String,
    /// كم تشبه ذوقك (0..100).
    pub score: u32,
    /// ليش: الأنواع اللي تشبه ذوقك.
    pub why: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Radar {
    pub fetched_at: u64,
    pub picks: Vec<Pick>,
    /// أكثر الأنواع اللي تحبها (للعرض).
    pub taste: Vec<String>,
    pub loves: Loves,
}

/// لعبة من قائمة نوع في SteamSpy (`request=tag`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Candidate {
    pub app_id: String,
    pub name: String,
    pub discount: u32,
    /// بالدولار.
    pub price: f64,
    pub normal: f64,
    pub positive: u64,
    pub negative: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
struct CachedTagSet {
    fetched_at: u64,
    candidates: Vec<Candidate>,
}

struct FlightState {
    running: bool,
    completed_gen: u64,
    last: Option<Radar>,
}

static FLIGHT: OnceLock<(Mutex<FlightState>, Condvar)> = OnceLock::new();
static FILE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static SPY_LAST: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
static FOREGROUND_ACTIVE: AtomicBool = AtomicBool::new(false);
static BG_REFINING: AtomicBool = AtomicBool::new(false);
static LOVES_GEN: AtomicU64 = AtomicU64::new(0);

fn flight() -> &'static (Mutex<FlightState>, Condvar) {
    FLIGHT.get_or_init(|| {
        (
            Mutex::new(FlightState {
                running: false,
                completed_gen: 0,
                last: None,
            }),
            Condvar::new(),
        )
    })
}

fn file_lock() -> &'static Mutex<()> {
    FILE_LOCK.get_or_init(|| Mutex::new(()))
}

struct FlightGuard {
    loves_gen: u64,
    result: Option<Radar>,
}

impl Drop for FlightGuard {
    fn drop(&mut self) {
        FOREGROUND_ACTIVE.store(false, Ordering::Release);
        let (lock, cvar) = flight();
        if let Ok(mut f) = lock.lock() {
            f.running = false;
            if let Some(r) = self.result.take() {
                f.completed_gen = self.loves_gen;
                f.last = Some(r);
            }
            cvar.notify_all();
        }
    }
}

struct FlagGuard(&'static AtomicBool);

impl Drop for FlagGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// ترميز اسم النوع للرابط (يحل مشكلة الأنواع اللي فيها `&` مثل `Point & Click`).
fn encode_tag(tag: &str) -> String {
    let mut out = String::with_capacity(tag.len());
    for b in tag.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
    out
}

/// طلب SteamSpy مع احترام حد 1 طلب/ثانية بحساب الوقت الفعلي (بدل نوم ثابت 1.1 ثانية بعد كل رد).
fn spy_get(http: &dyn Http, url: &str) -> Option<String> {
    let lock = SPY_LAST.get_or_init(|| Mutex::new(None));
    let wait = {
        let mut last = lock.lock().unwrap_or_else(|e| e.into_inner());
        let now_inst = Instant::now();
        let next_allowed = match *last {
            Some(prev) => {
                let target = prev + Duration::from_millis(SPY_INTERVAL_MS);
                if target > now_inst { target } else { now_inst }
            }
            None => now_inst,
        };
        *last = Some(next_allowed);
        next_allowed.saturating_duration_since(now_inst)
    };
    if !wait.is_zero() {
        std::thread::sleep(wait);
    }
    let body = http.get(url, &[AGENT]).ok()?;
    // نتأكد إنه JSON فعلي وليس صفحة خطأ/حظر مؤقت من SteamSpy
    if !body.trim_start().starts_with('{') {
        return None;
    }
    Some(body)
}

fn read_tags_cache() -> BTreeMap<String, Vec<(String, u64)>> {
    let _g = file_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut cache: BTreeMap<String, Vec<(String, u64)>> = util::read_json(TAGS).unwrap_or_default();
    // تنظيف أي إدخالات فاضية من كاش سابق تالف
    cache.retain(|_, v| !v.is_empty());
    cache
}

fn save_tags_merged(updates: &BTreeMap<String, Vec<(String, u64)>>) {
    if updates.is_empty() {
        return;
    }
    let _g = file_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut disk: BTreeMap<String, Vec<(String, u64)>> = util::read_json(TAGS).unwrap_or_default();
    disk.retain(|_, v| !v.is_empty());
    for (k, v) in updates {
        if !v.is_empty() {
            disk.insert(k.clone(), v.clone());
        }
    }
    let _ = util::write_json(TAGS, &disk);
}

fn read_tag_sets_cache() -> BTreeMap<String, CachedTagSet> {
    let _g = file_lock().lock().unwrap_or_else(|e| e.into_inner());
    util::read_json(TAG_SETS).unwrap_or_default()
}

fn save_tag_sets_cache(cache: &BTreeMap<String, CachedTagSet>) {
    let _g = file_lock().lock().unwrap_or_else(|e| e.into_inner());
    let _ = util::write_json(TAG_SETS, cache);
}

pub fn loves() -> Loves {
    let _g = file_lock().lock().unwrap_or_else(|e| e.into_inner());
    util::read_json(LOVES).unwrap_or_default()
}

pub fn set_loves(l: &Loves) -> Result<(), String> {
    let _g = file_lock().lock().unwrap_or_else(|e| e.into_inner());
    LOVES_GEN.fetch_add(1, Ordering::AcqRel);
    util::write_json(LOVES, l)?;
    // الذوق تغيّر: الرادار يعيد الحساب أول ما تفتحه
    if let Ok(mut r) = util::read_json::<Radar>(FILE) {
        r.fetched_at = 0;
        r.loves = l.clone();
        let _ = util::write_json(FILE, &r);
    }
    Ok(())
}

pub fn cached() -> Radar {
    let _g = file_lock().lock().unwrap_or_else(|e| e.into_inner());
    let mut r: Radar = util::read_json(FILE).unwrap_or_default();
    r.loves = util::read_json(LOVES).unwrap_or_default();
    r
}

/// تاقات SteamSpy: (التاق، عدد الأصوات)، الأكثر أصوات أول، أول 10. دالة صافية.
pub fn parse_tags(body: &str) -> Vec<(String, u64)> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let mut tags: Vec<(String, u64)> = value
        .get("tags")
        .and_then(|t| t.as_object())
        .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_u64()?))).collect())
        .unwrap_or_default();
    tags.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    tags.truncate(10);
    tags
}

/// ذوقك: وزن كل نوع. `played`: (رقم اللعبة، ساعات). `loves`: ألعاب تحبها. دالة صافية.
pub fn taste(played: &[(String, f64)], loves: &[String], tags: &BTreeMap<String, Vec<(String, u64)>>) -> BTreeMap<String, f64> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    let mut add = |id: &str, weight: f64| {
        for (rank, (tag, _)) in tags.get(id).into_iter().flatten().enumerate() {
            if GENERIC.contains(&tag.as_str()) {
                continue;
            }
            *out.entry(tag.clone()).or_default() += weight * (10 - rank.min(9)) as f64 / 10.0;
        }
    };
    let mut strongest: f64 = 1.0;
    for (id, hours) in played {
        let w = (1.0 + hours.max(0.0)).ln();
        strongest = strongest.max(w);
        add(id, w);
    }
    // اللي تحبها: وزن واضح أكبر من أقوى لعبة لعبتها، عشان تبان حتى لو ما لعبتها كثير
    for id in loves {
        add(id, strongest * 2.5);
    }
    out
}

/// كم تشبه لعبة ذوقك (0..100) والأنواع المشتركة. دالة صافية.
/// المقياس محسوب مقارنةً بأقوى 5 أنواع بذوقك (مع نفس معامل الترتيب) عشان الألعاب الممتازة تاخذ نسب منطقية (75%..98%).
pub fn score(game_tags: &[(String, u64)], taste: &BTreeMap<String, f64>) -> (u32, Vec<String>) {
    let mut top: Vec<f64> = taste.values().copied().collect();
    top.sort_by(|a, b| b.total_cmp(a));
    let best: f64 = top
        .iter()
        .take(5)
        .enumerate()
        .map(|(rank, w)| w * (10 - rank.min(9)) as f64 / 10.0)
        .sum();
    if best <= 0.0 {
        return (0, Vec::new());
    }
    let mut matched: Vec<(String, f64)> = Vec::new();
    let mut total = 0.0;
    for (rank, (tag, _)) in game_tags.iter().enumerate() {
        if let Some(w) = taste.get(tag) {
            let part = w * (10 - rank.min(9)) as f64 / 10.0;
            total += part;
            matched.push((tag.clone(), part));
        }
    }
    matched.sort_by(|a, b| b.1.total_cmp(&a.1));
    (
        ((total / best) * 100.0).round().min(100.0) as u32,
        matched.into_iter().take(3).map(|m| m.0).collect(),
    )
}

/// رد SteamSpy لنوع واحد: كل ألعابه. دالة صافية.
pub fn parse_tag_set(body: &str) -> Vec<Candidate> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let num = |v: &serde_json::Value| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0);
    value
        .as_object()
        .map(|m| {
            m.values()
                .filter_map(|g| {
                    Some(Candidate {
                        app_id: num(&g["appid"]).to_string(),
                        name: g["name"].as_str()?.to_string(),
                        discount: num(&g["discount"]) as u32,
                        price: num(&g["price"]) as f64 / 100.0,
                        normal: num(&g["initialprice"]) as f64 / 100.0,
                        positive: num(&g["positive"]),
                        negative: num(&g["negative"]),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// تخفيض حقيقي وتقييمها زين ومشهورة شوي. دالة صافية.
pub fn worth_it(c: &Candidate) -> bool {
    let reviews = c.positive + c.negative;
    c.discount >= MIN_DISCOUNT && c.price > 0.0 && reviews >= MIN_REVIEWS && c.positive as f64 / reviews as f64 >= MIN_POSITIVE
}

/// كم اللعبة جديدة (0 قديمة مرة .. 1 جديدة)، من رقمها في Steam. دالة صافية.
pub fn newness(app_id: &str) -> f64 {
    let id: f64 = app_id.parse().unwrap_or(0.0);
    ((id - 200_000.0) / 2_800_000.0).clamp(0.0, 1.0)
}

/// كم تشبه ذوقك (0..100) من الأنواع اللي هي فيها من أنواعك، وأقوى 3 منها. دالة صافية.
pub fn match_score(in_tags: &[String], taste: &[(String, f64)]) -> (u32, Vec<String>) {
    let best: f64 = taste.iter().take(5).map(|t| t.1).sum();
    if best <= 0.0 {
        return (0, Vec::new());
    }
    let mut matched: Vec<&(String, f64)> = taste.iter().filter(|(t, _)| in_tags.contains(t)).collect();
    matched.sort_by(|a, b| b.1.total_cmp(&a.1));
    let total: f64 = matched.iter().map(|m| m.1).sum();
    (
        ((total / best) * 100.0).round().min(100.0) as u32,
        matched.iter().take(3).map(|m| m.0.clone()).collect(),
    )
}

/// ترتيب العرض الأساسي: الشبه بذوقك أول، والجديدة تتقدم شوي. دالة صافية.
pub fn rank(score: u32, app_id: &str) -> f64 {
    score as f64 * (0.7 + 0.3 * newness(app_id))
}

/// عامل جودة التقييمات والشعبية: يقدّم الألعاب ذات التقييم العالي والمجرّبة. دالة صافية.
pub fn quality_factor(positive: u64, negative: u64) -> f64 {
    let total = positive + negative;
    if total == 0 {
        return 1.0;
    }
    let ratio = positive as f64 / total as f64;
    let rating_boost = 0.90 + ((ratio - 0.75) / 0.20).clamp(0.0, 1.0) * 0.20;
    let pop_boost = 0.95 + ((total as f64).log10() - 2.5).clamp(0.0, 2.5) * 0.04;
    rating_boost * pop_boost
}

/// ترتيب العرض المحسّن: الشبه بذوقك أولاً، مع مراعاة الحداثة وجودة التقييمات وقوة التخفيض. دالة صافية.
pub fn rank_pick(score: u32, app_id: &str, savings: u32, positive: u64, negative: u64) -> f64 {
    let base = rank(score, app_id);
    let q = quality_factor(positive, negative);
    let deal_boost = 0.98 + (savings.saturating_sub(MIN_DISCOUNT) as f64 / 60.0).clamp(0.0, 1.0) * 0.07;
    base * q * deal_boost
}

/// رد Steam `appdetails?filters=price_overview` لكذا لعبة: (التخفيض، السعر، قبل) بالدولار. دالة صافية.
pub fn parse_prices(body: &str) -> BTreeMap<String, (u32, f64, f64)> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    value
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(id, v)| {
                    let p = v.get("data")?.get("price_overview")?;
                    Some((
                        id.clone(),
                        (
                            p["discount_percent"].as_u64()? as u32,
                            p["final"].as_f64()? / 100.0,
                            p["initial"].as_f64()? / 100.0,
                        ),
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// تاقات لعبة من SteamSpy (لا يحفظ ردود فاضية أو فاشلة).
fn tags_for(http: &dyn Http, id: &str, cache: &mut BTreeMap<String, Vec<(String, u64)>>, new_entries: &mut BTreeMap<String, Vec<(String, u64)>>) {
    if matches!(cache.get(id), Some(v) if !v.is_empty()) {
        return;
    }
    let url = format!("https://steamspy.com/api.php?request=appdetails&appid={id}");
    if let Some(body) = spy_get(http, &url) {
        let parsed = parse_tags(&body);
        if !parsed.is_empty() {
            new_entries.insert(id.to_string(), parsed.clone());
            cache.insert(id.to_string(), parsed);
        }
    }
}

/// يختار أهم أنواع ذوقك مع ضمان تمثيل أقوى نوعين من «ألعاب أحبها».
fn select_top_tags(
    taste_map: &BTreeMap<String, f64>,
    love_ids: &[String],
    tags_cache: &BTreeMap<String, Vec<(String, u64)>>,
) -> Vec<(String, f64)> {
    let mut top: Vec<(String, f64)> = taste_map.iter().map(|(k, &v)| (k.clone(), v)).collect();
    top.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top.truncate(TASTE_TAGS);

    if !love_ids.is_empty() {
        let love_taste = taste(&[], love_ids, tags_cache);
        let mut love_top: Vec<(String, f64)> = love_taste.into_iter().collect();
        love_top.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (tag, _) in love_top.into_iter().take(2) {
            if !top.iter().any(|(t, _)| t == &tag)
                && let Some(&w) = taste_map.get(&tag) {
                    if top.len() >= TASTE_TAGS {
                        top.pop();
                    }
                    top.push((tag, w));
                }
        }
        top.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    }
    top
}

fn pick_played(played: &[(String, f64)], ignore: &[String]) -> Vec<(String, f64)> {
    let mut list: Vec<(String, f64)> = played
        .iter()
        .filter(|(id, hours)| !ignore.contains(id) && *hours >= 0.5)
        .cloned()
        .collect();
    if list.is_empty() {
        list = played.iter().filter(|(id, _)| !ignore.contains(id)).cloned().collect();
    }
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    list.truncate(12);
    list
}

/// تجهيز تاقات ألعاب في الخلفية (مثلاً فور إضافة لعبة في «ألعاب أحبها»). يتوقف فوراً لو بدأ تحديث رئيسي.
pub fn prefetch_tags(http: &dyn Http, ids: &[String]) {
    if FOREGROUND_ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let mut cache = read_tags_cache();
    let mut new_entries: BTreeMap<String, Vec<(String, u64)>> = BTreeMap::new();
    for id in ids {
        if FOREGROUND_ACTIVE.load(Ordering::Acquire) {
            break;
        }
        if matches!(cache.get(id), Some(v) if !v.is_empty()) {
            continue;
        }
        tags_for(http, id, &mut cache, &mut new_entries);
    }
    save_tags_merged(&new_entries);
}

/// يكمل في الخلفية تحميل تاقات الألعاب المرشحة غير المحفوظة ويعيد ترتيب `radar.json` بدقة أعلى بدون تعطيل المستخدم.
pub fn refine_cached_picks(http: &dyn Http, played: &[(String, f64)], skip: &BTreeSet<String>) {
    if FOREGROUND_ACTIVE.load(Ordering::Acquire) {
        return;
    }
    if BG_REFINING.swap(true, Ordering::AcqRel) {
        return;
    }
    let _bg_guard = FlagGuard(&BG_REFINING);
    let start_gen = LOVES_GEN.load(Ordering::Acquire);

    let mut radar = cached();
    if radar.picks.is_empty() || radar.fetched_at == 0 {
        return;
    }

    let mut cache = read_tags_cache();
    let missing: Vec<String> = radar
        .picks
        .iter()
        .map(|p| p.app_id.clone())
        .filter(|id| !matches!(cache.get(id), Some(v) if !v.is_empty()))
        .collect();
    if missing.is_empty() {
        return;
    }

    let mut new_entries: BTreeMap<String, Vec<(String, u64)>> = BTreeMap::new();
    for (idx, id) in missing.iter().enumerate() {
        if FOREGROUND_ACTIVE.load(Ordering::Acquire) || LOVES_GEN.load(Ordering::Acquire) != start_gen {
            save_tags_merged(&new_entries);
            return;
        }
        tags_for(http, id, &mut cache, &mut new_entries);
        // حفظ دوري كل 4 ألعاب عشان لو أُغلق البرنامج ما يضيع التقدم
        if (idx + 1) % 4 == 0 && !new_entries.is_empty() {
            save_tags_merged(&new_entries);
            new_entries.clear();
        }
    }
    save_tags_merged(&new_entries);

    if FOREGROUND_ACTIVE.load(Ordering::Acquire) || LOVES_GEN.load(Ordering::Acquire) != start_gen {
        return;
    }

    let l = loves();
    let played_list = pick_played(played, &l.ignore);
    let love_ids: Vec<String> = l.loves.iter().map(|(id, _)| id.clone()).collect();
    let t = taste(&played_list, &love_ids, &cache);

    // نجمع أعداد التقييمات من كاش الأنواع للحفاظ على نفس دقة الترتيب
    let tag_sets = read_tag_sets_cache();
    let mut reviews_by_id: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for entry in tag_sets.values() {
        for c in &entry.candidates {
            reviews_by_id.entry(c.app_id.clone()).or_insert((c.positive, c.negative));
        }
    }

    for pick in radar.picks.iter_mut() {
        if let Some(game_tags) = cache.get(&pick.app_id) {
            let (s, why) = score(game_tags, &t);
            if s > 0 {
                pick.score = s;
            }
            if !why.is_empty() {
                pick.why = why;
            }
        }
    }
    radar.picks.retain(|p| p.score >= 15 && !skip.contains(&p.app_id) && !l.ignore.contains(&p.app_id));
    radar.picks.sort_by(|a, b| {
        let (ap, an) = reviews_by_id.get(&a.app_id).copied().unwrap_or((0, 0));
        let (bp, bn) = reviews_by_id.get(&b.app_id).copied().unwrap_or((0, 0));
        rank_pick(b.score, &b.app_id, b.savings, bp, bn)
            .total_cmp(&rank_pick(a.score, &a.app_id, a.savings, ap, an))
            .then(b.savings.cmp(&a.savings))
    });

    let _g = file_lock().lock().unwrap_or_else(|e| e.into_inner());
    if LOVES_GEN.load(Ordering::Acquire) == start_gen
        && let Ok(disk) = util::read_json::<Radar>(FILE)
            && disk.fetched_at == radar.fetched_at && disk.fetched_at > 0 {
                let _ = util::write_json(FILE, &radar);
            }
}

/// يبني الرادار (أو يرجع المحفوظ لو جديد). محمي بقفل Single-Flight لمنع تكرار الطلبات عند التنقل بين الصفحات.
pub fn refresh(http: &dyn Http, force: bool, played: &[(String, f64)], skip: &BTreeSet<String>) -> Radar {
    if !force {
        let old = cached();
        if old.fetched_at > 0 && now().saturating_sub(old.fetched_at) < MAX_AGE_SECS && !old.picks.is_empty() {
            return old;
        }
    }

    // قفل Single-Flight: إذا فيه تحديث شغال بالفعل ننتظره ونرجع نتيجته بدل فتح طلب ثانٍ
    let my_gen = loop {
        let (lock, cvar) = flight();
        let mut f = lock.lock().unwrap_or_else(|e| e.into_inner());
        if f.running {
            while f.running {
                f = cvar.wait(f).unwrap_or_else(|e| e.into_inner());
            }
            let current_gen = LOVES_GEN.load(Ordering::Acquire);
            if f.completed_gen == current_gen
                && let Some(ref res) = f.last {
                    return res.clone();
                }
            // لو تغيرت «ألعاب أحبها» أثناء الانتظار نكمل ونحدّث
            continue;
        }
        f.running = true;
        break LOVES_GEN.load(Ordering::Acquire);
    };

    FOREGROUND_ACTIVE.store(true, Ordering::Release);
    let mut guard = FlightGuard { loves_gen: my_gen, result: None };
    let radar = refresh_inner(http, force, played, skip, my_gen);
    guard.result = Some(radar.clone());
    radar
}

fn refresh_inner(http: &dyn Http, force: bool, played: &[(String, f64)], skip: &BTreeSet<String>, my_gen: u64) -> Radar {
    let started = Instant::now();
    let old = cached();
    if !force && old.fetched_at > 0 && now().saturating_sub(old.fetched_at) < MAX_AGE_SECS && !old.picks.is_empty() {
        return old;
    }

    let l = loves();
    let played_list = pick_played(played, &l.ignore);
    let love_ids: Vec<String> = l.loves.iter().map(|(id, _)| id.clone()).collect();

    // 1. ذوقك من تاقات ألعابك (محفوظة، فبعد أول مرة ما تنطلب)
    let mut cache = read_tags_cache();
    let mut new_tag_entries: BTreeMap<String, Vec<(String, u64)>> = BTreeMap::new();
    for id in played_list.iter().map(|p| &p.0).chain(love_ids.iter()) {
        tags_for(http, id, &mut cache, &mut new_tag_entries);
    }
    save_tags_merged(&new_tag_entries);
    new_tag_entries.clear();

    let t = taste(&played_list, &love_ids, &cache);
    let top = select_top_tags(&t, &love_ids, &cache);

    // 2. المرشحين: من كاش الأنواع إن كان حديثاً، أو من SteamSpy مع حفظه محلياً
    let now_ts = now();
    let tag_ttl = if force { TAG_SET_FORCE_TTL_SECS } else { TAG_SET_TTL_SECS };
    let mut tag_sets_cache = read_tag_sets_cache();
    let mut tag_sets_dirty = false;
    let mut found: BTreeMap<String, (Candidate, Vec<String>)> = BTreeMap::new();
    let mut got_any_tag = false;

    for (tag, _) in &top {
        let cached_entry = tag_sets_cache.get(tag).cloned();
        let fresh = cached_entry
            .as_ref()
            .filter(|e| e.fetched_at > 0 && now_ts.saturating_sub(e.fetched_at) < tag_ttl && !e.candidates.is_empty());

        let candidates: Vec<Candidate> = if let Some(entry) = fresh {
            got_any_tag = true;
            entry.candidates.clone()
        } else {
            let url = format!("https://steamspy.com/api.php?request=tag&tag={}", encode_tag(tag));
            if let Some(body) = spy_get(http, &url) {
                let filtered: Vec<Candidate> = parse_tag_set(&body).into_iter().filter(worth_it).collect();
                got_any_tag = true;
                if !filtered.is_empty() {
                    tag_sets_cache.insert(
                        tag.clone(),
                        CachedTagSet {
                            fetched_at: now_ts,
                            candidates: filtered.clone(),
                        },
                    );
                    tag_sets_dirty = true;
                }
                filtered
            } else if let Some(stale) = cached_entry.filter(|e| !e.candidates.is_empty()) {
                // إذا تعذّر الاتصال المؤقت بـ SteamSpy نستخدم النسخة المحفوظة بدل فشل التحديث
                got_any_tag = true;
                stale.candidates
            } else {
                continue;
            }
        };

        for c in candidates {
            if skip.contains(&c.app_id) || l.ignore.contains(&c.app_id) {
                continue;
            }
            found.entry(c.app_id.clone()).or_insert_with(|| (c, Vec::new())).1.push(tag.clone());
        }
    }

    if tag_sets_dirty {
        tag_sets_cache.retain(|_, e| now_ts.saturating_sub(e.fetched_at) < TAG_SET_PRUNE_SECS);
        save_tag_sets_cache(&tag_sets_cache);
    }

    if !got_any_tag {
        return old;
    }

    let mut reviews_by_id: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut picks: Vec<Pick> = found
        .into_values()
        .filter_map(|(c, tags)| {
            let (s, why) = match_score(&tags, &top);
            if s < 15 {
                return None;
            }
            reviews_by_id.insert(c.app_id.clone(), (c.positive, c.negative));
            Some(Pick {
                app_id: c.app_id,
                name: c.name,
                savings: c.discount,
                price: c.price,
                normal: c.normal,
                deal_id: String::new(),
                score: s,
                why,
            })
        })
        .collect();

    picks.sort_by(|a, b| {
        let (ap, an) = reviews_by_id.get(&a.app_id).copied().unwrap_or((0, 0));
        let (bp, bn) = reviews_by_id.get(&b.app_id).copied().unwrap_or((0, 0));
        rank_pick(b.score, &b.app_id, b.savings, bp, bn)
            .total_cmp(&rank_pick(a.score, &a.app_id, a.savings, ap, an))
            .then(b.savings.cmp(&a.savings))
    });
    picks.truncate(60);

    // 3. السعر المباشر من Steam: أول 50 لعبة بطلب واحد، ونوقف فوراً لو طلع عندنا 28+ تخفيض نشط
    let mut live: BTreeMap<String, (u32, f64, f64)> = BTreeMap::new();
    let mut checked = false;
    for chunk in picks.chunks(50) {
        let ids: Vec<&str> = chunk.iter().map(|p| p.app_id.as_str()).collect();
        let url = format!(
            "https://store.steampowered.com/api/appdetails?appids={}&cc=us&filters=price_overview",
            ids.join(",")
        );
        if let Ok(body) = http.get(&url, &[AGENT]) {
            checked = true;
            live.extend(parse_prices(&body));
            let active = live.values().filter(|(off, _, _)| *off >= MIN_DISCOUNT).count();
            if active >= 28 {
                break;
            }
        }
    }
    if checked && !live.is_empty() {
        picks.retain_mut(|p| match live.get(&p.app_id) {
            Some(&(off, price, normal)) if off >= MIN_DISCOUNT => {
                (p.savings, p.price, p.normal) = (off, price, normal);
                true
            }
            _ => false,
        });
    }

    // 4. تدقيق التاقات: نستخدم كل اللي محفوظ بالكاش فوراً، ونطلب عدد محدود جداً فقط إذا التحديث كان سريع
    // (باقي الألعاب الجديدة تتدقق في الخلفية عبر refine_cached_picks بدون تعطيل الواجهة)
    picks.truncate(30);
    let sync_budget = if started.elapsed() < Duration::from_secs(4) { MAX_SYNC_REFINE } else { 0 };
    let mut fetched_sync = 0usize;
    for pick in &picks {
        if fetched_sync >= sync_budget {
            break;
        }
        if !matches!(cache.get(&pick.app_id), Some(v) if !v.is_empty()) {
            tags_for(http, &pick.app_id, &mut cache, &mut new_tag_entries);
            fetched_sync += 1;
        }
    }
    save_tags_merged(&new_tag_entries);

    for pick in picks.iter_mut() {
        if let Some(game_tags) = cache.get(&pick.app_id) {
            let (s, why) = score(game_tags, &t);
            pick.score = s;
            if !why.is_empty() {
                pick.why = why;
            }
        }
    }

    picks.retain(|p| p.score >= 15);
    picks.sort_by(|a, b| {
        let (ap, an) = reviews_by_id.get(&a.app_id).copied().unwrap_or((0, 0));
        let (bp, bn) = reviews_by_id.get(&b.app_id).copied().unwrap_or((0, 0));
        rank_pick(b.score, &b.app_id, b.savings, bp, bn)
            .total_cmp(&rank_pick(a.score, &a.app_id, a.savings, ap, an))
            .then(b.savings.cmp(&a.savings))
    });
    picks.truncate(24);

    let taste_display: Vec<String> = top.into_iter().take(8).map(|t| t.0).collect();

    // نحفظ النتيجة تحت القفل مع التأكد إن «ألعاب أحبها» ما تغيرت أثناء التحديث
    let _g = file_lock().lock().unwrap_or_else(|e| e.into_inner());
    let loves_changed = LOVES_GEN.load(Ordering::Acquire) != my_gen;
    let final_loves = if loves_changed {
        util::read_json(LOVES).unwrap_or(l)
    } else {
        l
    };
    let radar = Radar {
        fetched_at: if loves_changed { 0 } else { now() },
        picks,
        taste: taste_display,
        loves: final_loves,
    };
    let _ = util::write_json(FILE, &radar);
    radar
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taste_counts_loves_and_tones_down_huge_playtimes() {
        let tags: BTreeMap<String, Vec<(String, u64)>> = [
            ("marvel".to_string(), vec![("Hero Shooter".to_string(), 900), ("PvP".to_string(), 800), ("Multiplayer".to_string(), 700)]),
            ("clair".to_string(), vec![("RPG".to_string(), 900), ("Turn-Based Combat".to_string(), 800)]),
        ]
        .into();
        let t = taste(&[("marvel".into(), 1700.0)], &["clair".into()], &tags);
        assert!(!t.contains_key("Multiplayer"), "generic tags are skipped");
        assert!(t["RPG"] > t["Hero Shooter"], "a loved game outweighs hours played");
        let (s, why) = score(&[("RPG".to_string(), 5), ("Fantasy".to_string(), 3)], &t);
        assert!(s > 0);
        assert_eq!(why, vec!["RPG".to_string()]);
        assert_eq!(score(&[("Racing".to_string(), 5)], &t).0, 0);
    }

    #[test]
    fn keeps_2d_and_atmospheric_in_taste() {
        let tags: BTreeMap<String, Vec<(String, u64)>> =
            [("hk".to_string(), vec![("2D".to_string(), 900), ("Atmospheric".to_string(), 800), ("Action".to_string(), 700)])].into();
        let t = taste(&[("hk".into(), 50.0)], &[], &tags);
        assert!(t.contains_key("2D") && t.contains_key("Atmospheric"));
        assert!(!t.contains_key("Action"));
    }

    #[test]
    fn reads_steamspy_tags_tag_sets_and_steam_prices() {
        let tags = parse_tags(r#"{"tags":{"Action":50,"RPG":900,"Indie":10}}"#);
        assert_eq!(tags[0], ("RPG".to_string(), 900));
        let set = parse_tag_set(
            r#"{"1086940":{"appid":1086940,"name":"Baldur's Gate 3","positive":700000,"negative":20000,"price":"4199","initialprice":"5999","discount":"30"},
                "8190":{"appid":8190,"name":"Just Cause 2","positive":40000,"negative":5000,"price":"149","initialprice":"1499","discount":"90"},
                "9":{"appid":9,"name":"Tiny","positive":10,"negative":0,"price":"100","initialprice":"500","discount":"80"},
                "10":{"appid":10,"name":"Full price","positive":9000,"negative":10,"price":"999","initialprice":"999","discount":"0"}}"#,
        );
        assert_eq!(set.len(), 4);
        let bg3 = set.iter().find(|c| c.app_id == "1086940").unwrap();
        assert_eq!((bg3.discount, bg3.price, bg3.normal), (30, 41.99, 59.99));
        let ok: Vec<&str> = set.iter().filter(|c| worth_it(c)).map(|c| c.name.as_str()).collect();
        assert!(ok.contains(&"Baldur's Gate 3") && ok.contains(&"Just Cause 2"));
        assert!(!ok.contains(&"Tiny"), "few reviews");
        assert!(!ok.contains(&"Full price"), "no discount");
        let prices = parse_prices(
            r#"{"1086940":{"success":true,"data":{"price_overview":{"discount_percent":30,"initial":5999,"final":4199}}},"5":{"success":false}}"#,
        );
        assert_eq!(prices["1086940"], (30, 41.99, 59.99));
        assert!(!prices.contains_key("5"));
    }

    #[test]
    fn newer_games_and_higher_quality_rank_higher() {
        let taste = vec![("RPG".to_string(), 3.0), ("Story Rich".to_string(), 2.0), ("Open World".to_string(), 1.0)];
        let (s, why) = match_score(&["Open World".to_string(), "RPG".to_string()], &taste);
        assert_eq!(s, 67);
        assert_eq!(why, vec!["RPG".to_string(), "Open World".to_string()]);
        assert!(rank(60, "2358720") > rank(60, "8190"));
        assert!(rank(80, "8190") > rank(50, "2358720"), "a much better match still wins");
        assert!(newness("8190") == 0.0 && newness("3500000") == 1.0);
        assert!(
            rank_pick(70, "2000000", 50, 95_000, 5_000) > rank_pick(70, "2000000", 20, 450, 150),
            "better reviews and stronger discount rank higher"
        );
        assert_eq!(encode_tag("Point & Click"), "Point+%26+Click");
    }
}

#[cfg(test)]
mod real_radar {
    /// يبني الرادار من مكتبتك الحقيقية (يدوي). ملاحظة: يكتب radar.json.
    #[test]
    #[ignore]
    fn real_radar() {
        let games = crate::library::cached();
        let minutes = crate::playtime::minutes_for(&games);
        let played: Vec<(String, f64)> = games
            .iter()
            .filter(|g| g.platform == "steam")
            .filter_map(|g| minutes.get(&g.id).map(|m| (g.platform_id.clone(), *m as f64 / 60.0)))
            .collect();
        let mut skip: std::collections::BTreeSet<String> = games.iter().filter(|g| g.platform == "steam").map(|g| g.platform_id.clone()).collect();
        skip.extend(crate::wishlist::cached().items.into_iter().map(|i| i.app_id));
        let started = std::time::Instant::now();
        let r = super::refresh(&crate::igdb::Net, true, &played, &skip);
        println!("took {:?}; taste {:?}", started.elapsed(), r.taste);
        for p in &r.picks {
            println!("{:>3}% -{:>2}% ${:>6.2} {} {:?}", p.score, p.savings, p.price, p.name, p.why);
        }
    }
}
