//! قائمة الرغبات وأسعارها.
//!
//! - الألعاب: قائمتك في البرنامج (تضيفها بنفسك) + قوائم رغبات حسابات Steam اللي تختارها
//!   (`IWishlistService/GetWishlist`، تشتغل لو القائمة عامة).
//! - سعر Steam في الدول اللي تتابعها والتخفيض ونهايته: `IStoreBrowseService/GetItems`.
//! - الحساب والمقارنة من جوا بالريال، والعرض بالعملة اللي تختارها (`currency`).
//! - أسعار المتاجر الثانية (بالدولار): CheapShark (`/deals?steamAppID=`)، مجاني بدون مفتاح، طلب كل ثانية.
//!
//! كلها بدون مفاتيح. الأسعار تنحفظ ساعة في `wishlist-prices.json`.

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const SETTINGS: &str = "wishlist.json";
const PRICES: &str = "wishlist-prices.json";
const STORES: &str = "deal-stores.json";
const MAX_AGE_SECS: u64 = 3600;
const AGENT: (&str, &str) = ("User-Agent", "MESH-Launcher/0.1");
const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// ألعاب أضفتها بنفسك (أرقامها في Steam).
    pub local: Vec<String>,
    /// حسابات Steam اللي ناخذ قوائم رغباتها.
    pub accounts: Vec<u32>,
    /// متاجر CheapShark اللي تبي تشوف أسعارها (فاضي = كلها).
    pub stores: Vec<String>,
    /// دول Steam اللي تقارن أسعارها (فاضي = دولة العملة، شف `home_regions`).
    pub regions: Vec<String>,
    /// السعر اللي تبيه لكل لعبة (بالريال): لما يوصله أرخص سعر يجيك تنبيه.
    pub targets: BTreeMap<String, f64>,
    /// نفس السعر مثل ما كتبته لو بعملة غير الريال (عشان ما يتحرك مع سعر الصرف).
    pub target_inputs: BTreeMap<String, TargetInput>,
    /// العملة اللي تنعرض فيها الأسعار (وحدة من `CURRENCIES`).
    pub currency: String,
    /// الحساب اللي تنفتح عليه صفحات Steam من القائمة (None = اسألني).
    pub store_account: Option<u32>,
    /// ألعاب حذفها المستخدم من قائمة الرغبات وكانت جاية من حساب Steam عام (غير مسجّل دخول ويب) عشان ما ترجع مع التحديث.
    #[serde(default)]
    pub hidden: Vec<String>,
}

/// السعر اللي تبيه بالعملة اللي كتبته فيها.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct TargetInput {
    pub amount: f64,
    pub currency: String,
}

/// أقل سعر شفناه للعبة من بدينا نتابعها.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Low {
    pub sar: f64,
    /// وين ("Steam · UA" أو اسم المتجر).
    pub at_where: String,
    /// متى (ثواني).
    pub seen: u64,
}

const LOWS: &str = "price-lows.json";

pub fn lows() -> BTreeMap<String, Low> {
    util::read_json(LOWS).unwrap_or_default()
}

/// يحدّث أقل سعر لكل لعبة بالأسعار الجديدة. دالة صافية.
pub fn update_lows(mut lows: BTreeMap<String, Low>, now: &[(String, String, f64)], at: u64) -> BTreeMap<String, Low> {
    for (id, place, sar) in now {
        let lower = lows.get(id).is_none_or(|l| *sar < l.sar - 0.005);
        if lower {
            lows.insert(id.clone(), Low { sar: (*sar * 100.0).round() / 100.0, at_where: place.clone(), seen: at });
        }
    }
    lows
}

/// دول Steam اللي نقدر نقارن أسعارها، وعملة كل وحدة (للتحويل للريال).
pub const REGIONS: [(&str, &str); 12] = [
    ("SA", "SAR"),
    ("UA", "UAH"),
    ("US", "USD"),
    ("TR", "USD"),
    ("AR", "USD"),
    ("KZ", "KZT"),
    ("IN", "INR"),
    ("BR", "BRL"),
    ("DE", "EUR"),
    ("GB", "GBP"),
    ("CN", "CNY"),
    ("RU", "RUB"),
];

/// العملات اللي تقدر تعرض الأسعار فيها. لازم تطابق `CURRENCIES` في money.ts.
pub const CURRENCIES: [&str; 6] = ["USD", "EUR", "GBP", "CNY", "RUB", "SAR"];

/// دول Steam الافتراضية لكل عملة. لازم تطابق `HOME_REGIONS` في money.ts.
fn home_regions(currency: &str) -> &'static [&'static str] {
    match currency {
        "USD" => &["US"],
        "EUR" => &["DE"],
        "GBP" => &["GB"],
        "CNY" => &["CN"],
        "RUB" => &["RU"],
        _ => &["SA", "UA"],
    }
}

/// عملة الدولة المختارة في ويندوز (لأول تشغيل)، والدولار لأي دولة ما عندنا عملتها. دالة صافية.
fn currency_of_country(country: &str) -> &'static str {
    match country {
        "SA" => "SAR",
        "GB" => "GBP",
        "CN" => "CNY",
        "RU" => "RUB",
        "AT" | "BE" | "BG" | "CY" | "DE" | "EE" | "ES" | "FI" | "FR" | "GR" | "HR" | "IE" | "IT" | "LT" | "LU" | "LV" | "MT" | "NL" | "PT" | "SI" | "SK" => "EUR",
        _ => "USD",
    }
}

fn windows_country() -> String {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey("Control Panel\\International\\Geo")
        .and_then(|k| k.get_value("Name"))
        .unwrap_or_default()
}

/// العملة المحفوظة. جهاز جديد (ما فيه ملف): من دولة ويندوز. ملف قديم قبل ما تنضاف العملات: ريال مثل ما كان. دالة صافية.
fn pick_currency(saved: &str, has_file: bool, country: &str) -> String {
    match CURRENCIES.iter().find(|c| **c == saved) {
        Some(c) => c.to_string(),
        None if has_file => "SAR".into(),
        None => currency_of_country(country).into(),
    }
}

/// سعر بالريال مكتوب بالعملة المختارة (مثل «$9.99»)، وبالريال لو ما عندنا سعر صرف. دالة صافية.
pub fn show_money(sar: f64, currency: &str, rates: &BTreeMap<String, f64>) -> String {
    let (amount, code) = match rates.get(currency).filter(|r| **r > 0.0) {
        Some(rate) if currency != "SAR" => (sar * rate, currency),
        _ => (sar, "SAR"),
    };
    // العملات اللي وحدتها صغيرة نكتبها بدون كسور
    let cents = if matches!(code, "USD" | "EUR" | "GBP") || amount < 10.0 { (amount * 100.0).round() } else { amount.round() * 100.0 };
    crate::bundles::money(cents.max(0.0) as u64, code)
}

/// الأسعار اللي تبيها بالريال بسعر صرف اليوم. دالة صافية.
fn target_sar(s: &Settings, rates: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let mut out = s.targets.clone();
    for (id, typed) in &s.target_inputs {
        if let Some(rate) = rates.get(&typed.currency).filter(|r| **r > 0.0) {
            out.insert(id.clone(), typed.amount / rate);
        }
    }
    out
}

fn regions_of(s: &Settings) -> Vec<String> {
    if s.regions.is_empty() { home_regions(&s.currency).iter().map(|c| c.to_string()).collect() } else { s.regions.clone() }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RegionPrice {
    pub country: String,
    pub currency: String,
    pub price: String,
    pub discount: u32,
    /// تقريباً بالريال (بسعر صرف اليوم).
    pub sar: Option<f64>,
    /// متى ينتهي التخفيض في هالدولة.
    #[serde(default)]
    pub ends: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SteamPrice {
    pub price: String,
    pub original: Option<String>,
    pub discount: u32,
    /// نهاية التخفيض (ثواني يونكس).
    pub ends: Option<u64>,
    pub free: bool,
    /// السعر بأصغر وحدة (هللات، كوبيك...).
    #[serde(default)]
    pub cents: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Deal {
    pub store_id: String,
    pub price: f64,
    pub normal: f64,
    /// نسبة التخفيض.
    pub savings: f64,
    pub deal_id: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct WishItem {
    pub app_id: String,
    pub name: String,
    /// منين جت: "mesh" (قائمتك في البرنامج) أو اسم الحساب.
    pub from: Vec<String>,
    pub steam: Option<SteamPrice>,
    /// سعر Steam في كل دولة اخترتها.
    #[serde(default)]
    pub regions: Vec<RegionPrice>,
    /// عروض المتاجر بالدولار، الأرخص أول.
    pub deals: Vec<Deal>,
    /// لو اللعبة ما نزلت للحين: متى بتنزل. None = نازلة.
    #[serde(default)]
    pub coming: Option<Release>,
    /// مجانية على Epic الحين (أو جاية قريب).
    #[serde(default)]
    pub epic: Option<EpicFree>,
    /// مدة اللعبة من HowLongToBeat (القصة، والإضافات، والكامل).
    #[serde(default)]
    pub length: Option<crate::game::TimeToBeat>,
    /// حزم Steam أرخص لك من اللعبة لحالها (لأن عندك باقيها)، وحدة لكل دولة.
    #[serde(default)]
    pub bundles: Vec<crate::bundles::BundleDeal>,
    /// أرقام الحسابات اللي اللعبة في قائمة رغباتها (الأسماء ممكن تختلف بين Steam والسويتشر، الأرقام لا).
    #[serde(default)]
    pub from_accounts: Vec<u32>,
}

const LENGTHS: &str = "wish-lengths.json";
/// المدة ما تتغير كثير: نسأل مرة كل شهر، واللي ما لقيناها كل أسبوع.
const LENGTH_AGE: u64 = 30 * 24 * 3600;
const LENGTH_MISS_AGE: u64 = 7 * 24 * 3600;
/// أقصى عدد ألعاب نسأل عنها بكل تحديث (الباقي في التحديث الجاي)، عشان ما نثقل على الموقع.
const LENGTHS_PER_REFRESH: usize = 15;

#[derive(Serialize, Deserialize, Clone, Default)]
struct LengthEntry {
    time: Option<crate::game::TimeToBeat>,
    fetched_at: u64,
}

/// يحط المدة المحفوظة على كل لعبة.
fn attach_lengths(items: &mut [WishItem], saved: &BTreeMap<String, LengthEntry>) {
    for item in items.iter_mut() {
        item.length = saved.get(&item.app_id).and_then(|e| e.time.clone());
    }
}

/// يجيب مدة الألعاب الناقصة (أو القديمة) من IGDB ويحفظها (لو فيه مفاتيح).
fn fetch_lengths(http: &dyn Http, items: &[WishItem]) -> BTreeMap<String, LengthEntry> {
    let mut saved: BTreeMap<String, LengthEntry> = util::read_json(LENGTHS).unwrap_or_default();
    let stale = |e: Option<&LengthEntry>| match e {
        None => true,
        Some(e) => now().saturating_sub(e.fetched_at) > if e.time.is_some() { LENGTH_AGE } else { LENGTH_MISS_AGE },
    };
    #[allow(unused_mut)]
    let mut wanted: Vec<&WishItem> = items.iter().filter(|i| i.coming.is_none() && stale(saved.get(&i.app_id))).take(LENGTHS_PER_REFRESH).collect();
    if wanted.is_empty() {
        return saved;
    }
    // مع ميزة hltb: HowLongToBeat أول، والباقي يكمله IGDB تحت
    #[cfg(feature = "hltb")]
    if let Ok(client) = crate::hltb::Client::connect_with_delay(http, std::time::Duration::from_millis(1500)) {
        let total = wanted.len();
        let mut left = Vec::new();
        for (i, item) in wanted.iter().enumerate() {
            set_progress("lengths", i, total);
            match client.lookup_name(&item.name) {
                Ok(Some(found)) => {
                    saved.insert(item.app_id.clone(), LengthEntry { time: Some(found.time), fetched_at: now() });
                }
                Ok(None) => left.push(*item),
                Err(_) => {
                    // الموقع طايح: الباقي كله لـ IGDB
                    left.extend(wanted[i..].iter().copied());
                    break;
                }
            }
        }
        let _ = util::write_json(LENGTHS, &saved);
        wanted = left;
        if wanted.is_empty() {
            return saved;
        }
    }
    // IGDB (رسمي) لو فيه مفاتيح: كل الألعاب بطلبين
    if let Some(creds) = crate::secrets::load()
        && let Ok(client) = crate::igdb::Client::connect(http, &creds) {
            set_progress("lengths", 0, wanted.len());
            let ids: Vec<String> = wanted.iter().map(|i| i.app_id.clone()).collect();
            if let Ok(map) = client.by_steam_ids(&ids) {
                let game_ids: Vec<u64> = map.values().copied().collect();
                let times = client.times(&game_ids).unwrap_or_default();
                for item in &wanted {
                    let time = map.get(&item.app_id).and_then(|g| times.get(g)).cloned().filter(|t| t.story.is_some() || t.extras.is_some() || t.complete.is_some());
                    saved.insert(item.app_id.clone(), LengthEntry { time, fetched_at: now() });
                }
                let _ = util::write_json(LENGTHS, &saved);
            }
            return saved;
        }
    // بدون مفاتيح: خادم البرنامج
    let ids: Vec<String> = wanted.iter().map(|i| i.app_id.clone()).collect();
    if let Ok((by_steam, _)) = crate::durations::ask_server(http, &ids, &[]) {
        for item in &wanted {
            saved.insert(item.app_id.clone(), LengthEntry { time: by_steam.get(&item.app_id).cloned(), fetched_at: now() });
        }
        let _ = util::write_json(LENGTHS, &saved);
    }
    saved
}

/// لعبة من القائمة مجانية على متجر Epic.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EpicFree {
    pub url: String,
    /// true = مجانية الحين، false = بتصير مجانية.
    pub now: bool,
    /// تاريخ ISO للبداية والنهاية.
    pub starts: String,
    pub ends: String,
}

/// الاسم بدون رموز ومسافات، و«&» = «and» (عشان «Bread & Fred» في Steam = «Bread and Fred» في Epic). دالة صافية.
fn simple_name(name: &str) -> String {
    name.to_lowercase().replace('&', "and").chars().filter(|c| c.is_alphanumeric()).collect()
}

/// يربط ألعاب القائمة بالعروض المجانية في Epic بالاسم. دالة صافية.
pub fn match_epic(items: &mut [WishItem], free: &[crate::epic_free::FreeGame]) {
    for item in items.iter_mut() {
        let name = simple_name(&item.name);
        item.epic = free.iter().find(|f| !name.is_empty() && simple_name(&f.title) == name).map(|f| EpicFree {
            url: f.url.clone(),
            now: f.now,
            starts: f.starts.clone(),
            ends: f.ends.clone(),
        });
    }
}

/// موعد نزول لعبة ما نزلت للحين.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Release {
    /// التاريخ التقريبي (ثواني) لو معروف.
    pub date: Option<u64>,
    /// كيف ينعرض: date_full / date_month / date_quarter / date_year / text_tba / text_comingsoon.
    pub display: String,
    /// نص Steam لو ما فيه تاريخ (مثل "To be announced").
    pub text: Option<String>,
}

/// من رد `GetItems` (مع `include_release`): الألعاب اللي ما نزلت ومتى بتنزل. دالة صافية.
pub fn parse_coming(body: &str) -> BTreeMap<String, Release> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let Some(items) = value.pointer("/response/store_items").and_then(|i| i.as_array()) else { return BTreeMap::new() };
    items
        .iter()
        .filter_map(|i| {
            let release = i.get("release")?;
            if !release.get("is_coming_soon").and_then(|c| c.as_bool()).unwrap_or(false) {
                return None;
            }
            Some((
                i.get("appid")?.as_u64()?.to_string(),
                Release {
                    date: release.get("steam_release_date").and_then(|d| d.as_u64()),
                    display: release.get("coming_soon_display").and_then(|d| d.as_str()).unwrap_or_default().to_string(),
                    text: release.get("custom_release_date_message").and_then(|t| t.as_str()).map(String::from),
                },
            ))
        })
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub settings: Settings,
    pub items: Vec<WishItem>,
    /// متجر -> اسمه.
    pub stores: BTreeMap<String, String>,
    pub fetched_at: u64,
    /// كم لعبة رجعت من قائمة كل حساب (0 = خاصة أو فاضية).
    #[serde(default)]
    pub account_counts: BTreeMap<u32, usize>,
    /// الحسابات اللي بروفايلها خاص في Steam (قائمتها ما تنقرى).
    #[serde(default)]
    pub private: Vec<u32>,
    /// أسعار الصرف: كم وحدة من كل عملة = ريال واحد (للتحويل في الواجهة).
    #[serde(default)]
    pub rates: BTreeMap<String, f64>,
    /// الحسابات اللي سجّلت دخولها في نافذة Steam داخل البرنامج (قائمتها تنقرى حتى لو خاصة).
    #[serde(default)]
    pub signed_in: Vec<WebLogin>,
    /// تنبيهات من آخر تحديث: لعبة صار عليها تخفيض، أو لعبة نزلت. (ما تنحفظ.)
    #[serde(default)]
    pub alerts: Vec<Alert>,
    /// أقل سعر شفناه لكل لعبة.
    #[serde(default)]
    pub lows: BTreeMap<String, Low>,
}

/// تنبيه لقائمة الرغبات.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub app_id: String,
    pub name: String,
    /// "sale" (صار عليها تخفيض)، "released" (نزلت)، أو "target" (وصلت السعر اللي تبيه).
    pub kind: String,
    /// نسبة التخفيض (للتخفيض).
    pub discount: u32,
    /// أرخص مكان ("Steam · UA" أو اسم المتجر).
    pub best_where: String,
    /// أرخص سعر بالريال.
    pub best_sar: Option<f64>,
}

/// المتاجر اللي تنعرض لو ما اخترت شي (لازم تطابق `DEFAULT_STORES` في Wishlist.tsx).
const DEFAULT_STORES: [&str; 6] = ["1", "25", "7", "11", "15", "3"];

pub(crate) fn usd_to_sar(usd: f64, rates: &BTreeMap<String, f64>) -> Option<f64> {
    rates.get("USD").filter(|r| **r > 0.0).map(|r| usd / r)
}

/// أرخص سعر Steam بالريال (من كل الدول اللي تتابعها).
fn steam_min(item: &WishItem) -> Option<f64> {
    let cheapest = item.regions.iter().filter_map(|r| r.sar).reduce(f64::min);
    cheapest.or_else(|| item.steam.as_ref().filter(|s| s.cents > 0).map(|s| s.cents as f64 / 100.0))
}

/// أرخص متجر (غير Steam) من اللي اخترتها.
pub(crate) fn best_deal<'a>(item: &'a WishItem, stores: &[String]) -> Option<&'a Deal> {
    item.deals.iter().find(|d| d.store_id != "1" && stores.iter().any(|s| s == &d.store_id))
}

/// تخفيض حقيقي: Steam نفسه مخفّضها، أو متجر يبيعها أرخص من Steam. يرجع النسبة. دالة صافية.
pub fn real_sale(item: &WishItem, stores: &[String], rates: &BTreeMap<String, f64>) -> Option<u32> {
    let regions = item.regions.iter().map(|r| r.discount).max();
    let steam_off = regions.or_else(|| item.steam.as_ref().map(|s| s.discount)).unwrap_or(0);
    if steam_off > 0 {
        return Some(steam_off);
    }
    let deal = best_deal(item, stores)?;
    let sar = usd_to_sar(deal.price, rates)?;
    (deal.savings >= 10.0 && steam_min(item).is_none_or(|m| sar < m)).then_some(deal.savings.round() as u32)
}

/// أرخص سعر بالريال ووين. دالة صافية.
pub fn cheapest(item: &WishItem, stores: &[String], names: &BTreeMap<String, String>, rates: &BTreeMap<String, f64>) -> Option<(String, f64)> {
    if item.epic.as_ref().is_some_and(|e| e.now) {
        return Some(("Epic Games Store".into(), 0.0));
    }
    let mut all: Vec<(String, f64)> = item.regions.iter().filter_map(|r| Some((format!("Steam · {}", r.country), r.sar?))).collect();
    if let Some(d) = best_deal(item, stores)
        && let Some(sar) = usd_to_sar(d.price, rates) {
            all.push((names.get(&d.store_id).cloned().unwrap_or_else(|| d.store_id.clone()), sar));
        }
    all.into_iter().min_by(|a, b| a.1.total_cmp(&b.1))
}

/// وش تغيّر بين آخر تحديثين: ألعاب صار عليها تخفيض، وألعاب نزلت. دالة صافية.
/// أول مرة (ما فيه قائمة قديمة) ما يطلع شي، عشان ما تجيك عشرين رسالة.
pub fn alerts(
    old: &[WishItem],
    new: &[WishItem],
    stores: &[String],
    names: &BTreeMap<String, String>,
    rates: &BTreeMap<String, f64>,
    targets: &BTreeMap<String, f64>,
) -> Vec<Alert> {
    let mut out = Vec::new();
    for n in new {
        let epic_alert = |e: &EpicFree| Alert {
            app_id: n.app_id.clone(),
            name: n.name.clone(),
            kind: if e.now { "epic_free".into() } else { "epic_soon".into() },
            discount: 100,
            best_where: if e.now { e.ends.chars().take(10).collect() } else { e.starts.chars().take(10).collect() },
            best_sar: Some(0.0),
        };
        let Some(o) = old.iter().find(|o| o.app_id == n.app_id) else {
            // لعبة انضافت للقائمة الحين: لو مجانية (أو بتصير مجانية) على Epic نقول على طول.
            // (أول مرة خالص، القائمة القديمة فاضية، فما نطلع شي.)
            if !old.is_empty()
                && let Some(e) = &n.epic {
                    out.push(epic_alert(e));
                }
            continue;
        };
        // بتصير مجانية على Epic قريب (عرض جديد)
        if let Some(e) = n.epic.as_ref().filter(|e| !e.now)
            && o.epic.is_none() {
                out.push(epic_alert(e));
                continue;
            }
        // صارت مجانية على Epic: أحسن من أي تخفيض.
        if n.epic.as_ref().is_some_and(|e| e.now) && !o.epic.as_ref().is_some_and(|e| e.now) {
            out.push(Alert {
                app_id: n.app_id.clone(),
                name: n.name.clone(),
                kind: "epic_free".into(),
                discount: 100,
                best_where: n.epic.as_ref().map(|e| e.ends.chars().take(10).collect()).unwrap_or_default(),
                best_sar: Some(0.0),
            });
            continue;
        }
        // السعر اللي تبيه: أول ما ينزل أرخص سعر تحته (أو يساويه).
        if let Some(target) = targets.get(&n.app_id) {
            let now = cheapest(n, stores, names, rates);
            let before = cheapest(o, stores, names, rates).map(|b| b.1);
            if let Some((place, sar)) = now.filter(|(_, sar)| sar <= target)
                && before.is_none_or(|b| b > *target) {
                    out.push(Alert {
                        app_id: n.app_id.clone(),
                        name: n.name.clone(),
                        kind: "target".into(),
                        discount: real_sale(n, stores, rates).unwrap_or(0),
                        best_where: place,
                        best_sar: Some((sar * 100.0).round() / 100.0),
                    });
                    continue;
                }
        }
        let priced = n.steam.is_some() || !n.regions.is_empty();
        let best = cheapest(n, stores, names, rates);
        let alert = |kind: &str, discount: u32| Alert {
            app_id: n.app_id.clone(),
            name: n.name.clone(),
            kind: kind.to_string(),
            discount,
            best_where: best.as_ref().map(|b| b.0.clone()).unwrap_or_default(),
            best_sar: best.as_ref().map(|b| (b.1 * 100.0).round() / 100.0),
        };
        if o.coming.is_some() && n.coming.is_none() && priced {
            out.push(alert("released", real_sale(n, stores, rates).unwrap_or(0)));
        } else if n.coming.is_none()
            && let (Some(off), None) = (real_sale(n, stores, rates), real_sale(o, stores, rates)) {
                out.push(alert("sale", off));
            }
    }
    out
}

/// يزيد لما يتغير شكل البيانات المحفوظة (مثل موعد نزول الألعاب)، عشان القديم يتحدث مرة.
const PRICES_VERSION: u32 = 8;

#[derive(Serialize, Deserialize, Default)]
struct Prices {
    #[serde(default)]
    version: u32,
    fetched_at: u64,
    items: Vec<WishItem>,
    #[serde(default)]
    account_counts: BTreeMap<u32, usize>,
    #[serde(default)]
    private: Vec<u32>,
}

pub fn settings() -> Settings {
    let saved: Result<Settings, String> = util::read_json(SETTINGS);
    let has_file = util::data_dir().is_ok_and(|d| d.join(SETTINGS).exists());
    let mut s = saved.unwrap_or_default();
    if !CURRENCIES.contains(&s.currency.as_str()) {
        s.currency = pick_currency(&s.currency, has_file, &windows_country());
    }
    s
}

pub fn set_settings(s: &Settings) -> Result<(), String> {
    let mut clean = s.clone();
    // إذا المستخدم أعاد إضافة لعبة يدوياً للقائمة، نشيلها من المخفية تلقائياً.
    clean.hidden.retain(|id| !clean.local.contains(id));
    util::write_json(SETTINGS, &clean)
}

/// من رد `GetWishlist`: أرقام الألعاب. دالة صافية.
pub fn parse_wishlist(body: &str) -> Vec<String> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    value
        .pointer("/response/items")
        .and_then(|i| i.as_array())
        .map(|a| a.iter().filter_map(|i| i.get("appid")?.as_u64().map(|n| n.to_string())).collect())
        .unwrap_or_default()
}

/// من رد `GetItems`: رقم اللعبة -> (اسمها، سعرها في Steam). دالة صافية.
pub fn parse_items(body: &str) -> BTreeMap<String, (String, Option<SteamPrice>)> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let Some(items) = value.pointer("/response/store_items").and_then(|i| i.as_array()) else { return BTreeMap::new() };
    items
        .iter()
        .filter_map(|i| {
            let id = i.get("appid")?.as_u64()?.to_string();
            let name = i.get("name")?.as_str()?.to_string();
            let free = i.get("is_free").and_then(|f| f.as_bool()).unwrap_or(false);
            let price = i.get("best_purchase_option").map(|b| SteamPrice {
                price: b.get("formatted_final_price").and_then(|p| p.as_str()).unwrap_or_default().to_string(),
                original: b.get("formatted_original_price").and_then(|p| p.as_str()).map(String::from),
                discount: b.get("discount_pct").and_then(|d| d.as_u64()).unwrap_or(0) as u32,
                ends: b.pointer("/active_discounts/0/discount_end_date").and_then(|d| d.as_u64()),
                free,
                cents: b.get("final_price_in_cents").and_then(|c| c.as_str()).and_then(|c| c.parse().ok()).unwrap_or(0),
            });
            let price = price.or_else(|| free.then(|| SteamPrice { free: true, ..Default::default() }));
            Some((id, (name, price)))
        })
        .collect()
}

/// من رد CheapShark `/deals`: العروض، الأرخص أول. دالة صافية.
pub fn parse_deals(body: &str) -> Vec<Deal> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let num = |v: Option<&serde_json::Value>| v.and_then(|x| x.as_str()).and_then(|s| s.parse::<f64>().ok());
    let mut deals: Vec<Deal> = value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|d| {
                    Some(Deal {
                        store_id: d.get("storeID")?.as_str()?.to_string(),
                        price: num(d.get("salePrice"))?,
                        normal: num(d.get("normalPrice")).unwrap_or(0.0),
                        savings: num(d.get("savings")).unwrap_or(0.0).round(),
                        deal_id: d.get("dealID")?.as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    deals.sort_by(|a, b| a.price.partial_cmp(&b.price).unwrap_or(std::cmp::Ordering::Equal));
    // نفس المتجر مرة وحدة (أرخص عرض فيه).
    let mut seen = Vec::new();
    deals.retain(|d| {
        let fresh = !seen.contains(&d.store_id);
        seen.push(d.store_id.clone());
        fresh
    });
    deals
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub(crate) fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn stores(http: &dyn Http) -> BTreeMap<String, String> {
    let cached: BTreeMap<String, String> = util::read_json(STORES).unwrap_or_default();
    if !cached.is_empty() {
        return cached;
    }
    let Ok(body) = http.get("https://www.cheapshark.com/api/1.0/stores", &[AGENT]) else { return cached };
    let value: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    let map: BTreeMap<String, String> = value
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|s| s.get("isActive").and_then(|x| x.as_u64()) == Some(1))
                .filter_map(|s| Some((s.get("storeID")?.as_str()?.to_string(), s.get("storeName")?.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default();
    if !map.is_empty() {
        let _ = util::write_json(STORES, &map);
    }
    map
}

/// يوحّد اسم اللعبة للمقارنة (حروف وأرقام فقط بدون مسافات ولا رموز) عشان نلقط الألعاب المشتراة على متاجر ثانية مثل Epic/GOG.
fn norm_owned_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// يجمع كل أرقام Steam المملوكة + أسماء الألعاب المملوكة عبر كل حساباتك ومتاجرك (باستثناء المسترجعة refunded).
fn owned_games_snapshot(s: &Settings) -> (std::collections::BTreeSet<String>, std::collections::BTreeSet<String>) {
    let mut ids = crate::bundles::all_web_owned();
    let mut names = std::collections::BTreeSet::new();

    // 1. ألعاب Steam المملوكة من Steam Web API لكل الحسابات المقروءة.
    for list in crate::steam_api::cached().into_values() {
        if list.readable {
            for id in list.games.keys() {
                ids.insert(id.clone());
            }
        }
    }

    // 2. مكتبات حسابات Steam المحلية على الجهاز (الحسابات المختارة + حسابات قائمة الرغبات).
    if let Some(root) = crate::steam::steam_root() {
        let mut accs = crate::steam_owned::selected_accounts();
        for a in wishlist_accounts(s) {
            if !accs.contains(&a) {
                accs.push(a);
            }
        }
        for acc in accs {
            for id in crate::steam_owned::library_ids(&root, acc) {
                ids.insert(id);
            }
        }
    }

    // 3. مكتبة البرنامج المخبأة (كل المتاجر: Steam، Epic، GOG، EA، Ubisoft، Xbox، والألعاب المثبتة) باستثناء المسترجعة.
    for g in crate::library::cached() {
        if g.ownership.as_deref() == Some("refunded") {
            continue;
        }
        if g.platform == "steam" && !g.platform_id.is_empty() {
            ids.insert(g.platform_id.clone());
        } else {
            let n = norm_owned_name(&g.name);
            if n.len() >= 3 {
                names.insert(n);
            }
        }
        for alt in &g.alternatives {
            if alt.platform == "steam"
                && let Some(id) = alt.launch.target.strip_prefix("steam://rungameid/")
                    && !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
                        ids.insert(id.to_string());
                    }
        }
    }

    (ids, names)
}

/// يستبعد الألعاب اللي تملكها فعلاً (برقم Steam أو بالاسم على متجر ثاني). دالة صافية.
pub fn filter_owned_items(
    items: Vec<WishItem>,
    owned_ids: &std::collections::BTreeSet<String>,
    owned_names: &std::collections::BTreeSet<String>,
) -> Vec<WishItem> {
    items
        .into_iter()
        .filter(|i| {
            if owned_ids.contains(&i.app_id) {
                return false;
            }
            let n = norm_owned_name(&i.name);
            !(n.len() >= 3 && owned_names.contains(&n))
        })
        .collect()
}

/// الحالة المحفوظة (بدون نت) — تستبعد تلقائياً الألعاب المخفية والألعاب اللي اشتريتها على أي حساب أو متجر.
pub fn cached() -> State {
    let s = settings();
    let prices: Prices = util::read_json(PRICES).unwrap_or_default();
    let (owned_ids, owned_names) = owned_games_snapshot(&s);
    let visible: Vec<WishItem> = prices
        .items
        .into_iter()
        .filter(|i| !s.hidden.contains(&i.app_id) || s.local.contains(&i.app_id))
        .collect();
    let items = filter_owned_items(visible, &owned_ids, &owned_names);
    State {
        settings: s,
        items,
        stores: util::read_json(STORES).unwrap_or_default(),
        fetched_at: prices.fetched_at,
        account_counts: prices.account_counts,
        private: prices.private,
        rates: saved_rates().rates,
        signed_in: web_logins(),
        alerts: Vec::new(),
        lows: lows(),
    }
}

/// يحفظ كاش الأسعار مع احترام أي حذف/إخفاء حصل أثناء التحديث بالخلفية عشان ما ترجع لعبة حذفتها توّك.
fn save_prices_live(items: &mut Vec<WishItem>, account_counts: &BTreeMap<u32, usize>, private: &[u32]) {
    let latest = settings();
    items.retain(|i| !latest.hidden.contains(&i.app_id) || latest.local.contains(&i.app_id));
    let _ = util::write_json(
        PRICES,
        &Prices {
            version: PRICES_VERSION,
            fetched_at: now(),
            items: items.clone(),
            account_counts: account_counts.clone(),
            private: private.to_vec(),
        },
    );
}

/// يحذف لعبة من قائمة الرغبات محلياً (ومن كاش الأسعار مباشرة)، ولو كانت جاية من حساب Steam عام غير مسجّل دخول
/// يضيفها لـ `hidden` عشان ما ترجع مع المزامنة الجاية.
pub fn remove_item(app_id: &str, also_hide_steam: bool) -> Result<State, String> {
    let mut s = settings();
    s.local.retain(|id| id != app_id);
    s.targets.remove(app_id);
    if also_hide_steam && !s.hidden.iter().any(|id| id == app_id) {
        s.hidden.push(app_id.to_string());
    }
    set_settings(&s)?;
    let mut prices: Prices = util::read_json(PRICES).unwrap_or_default();
    prices.items.retain(|i| i.app_id != app_id);
    let _ = util::write_json(PRICES, &prices);
    Ok(cached())
}

/// يسترجع الألعاب المخفية من قوائم رغبات Steam العامة.
pub fn restore_hidden() -> Result<State, String> {
    let mut s = settings();
    s.hidden.clear();
    set_settings(&s)?;
    Ok(cached())
}

/// يجيب الأسعار من جديد لو قديمة (أو `force`).
pub fn refresh(http: &dyn Http, force: bool) -> State {
    refresh_with(http, force, &BTreeMap::new(), &|| {})
}

/// مثل `refresh`، ومعه قوائم الحسابات اللي سجّلت دخولها (قرتها صفحة Steam نفسها داخل البرنامج).
/// `early` ينادى أول ما تجهز الألعاب وأسعار Steam (قبل أسعار المتاجر اللي تاخذ ثانية لكل لعبة)،
/// عشان القائمة تطلع على طول.
/// وين وصل تحديث الأسعار: «12 من 40 · عروض المتاجر». None = ما فيه تحديث شغال.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// steam / stores / bundles / lengths
    pub step: String,
    pub done: usize,
    pub total: usize,
}

static PROGRESS: std::sync::Mutex<Option<Progress>> = std::sync::Mutex::new(None);

fn set_progress(step: &str, done: usize, total: usize) {
    *PROGRESS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Progress { step: step.into(), done, total });
}

fn clear_progress() {
    *PROGRESS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// وين وصل تحديث الأسعار الحين.
pub fn progress() -> Option<Progress> {
    PROGRESS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// يمسح التقدّم لما التحديث يخلص (أو يطلع بنص الطريق).
struct ProgressGuard;
impl Drop for ProgressGuard {
    fn drop(&mut self) {
        clear_progress();
    }
}

/// هل نحتاج تحديث الأسعار؟ نحدّث لو: الكاش قديم (أكثر من ساعة)، أو أي عرض محفوظ انتهى وقته (`ends <= now`)،
/// أو بدأ تخفيض موسمي في Steam بعد آخر تحديث. دالة صافية.
fn needs_price_refresh(old: &Prices, now_secs: u64, active_sale_start: Option<u64>) -> bool {
    if old.version != PRICES_VERSION || old.fetched_at == 0 {
        return true;
    }
    if now_secs.saturating_sub(old.fetched_at) >= MAX_AGE_SECS {
        return true;
    }
    if let Some(sale_start) = active_sale_start
        && sale_start > old.fetched_at && sale_start <= now_secs {
            return true;
        }
    // لو Steam لسا يرجع الخصم القديم بعد ما خلص: ما نعيد الطلب أكثر من مرة كل 10 دقايق.
    if now_secs.saturating_sub(old.fetched_at) < 600 {
        return false;
    }
    // أي لعبة عليها تخفيض وانتهى وقته المحفوظ (`ends <= now`): نحدّث فوراً عشان ما تظل «لين 17 ديسمبر» معلّقة!
    
    old.items.iter().any(|item| {
        let steam_exp = item
            .steam
            .as_ref()
            .is_some_and(|st| st.discount > 0 && st.ends.is_some_and(|e| e > 0 && e <= now_secs));
        let region_exp = item
            .regions
            .iter()
            .any(|r| r.discount > 0 && r.ends.is_some_and(|e| e > 0 && e <= now_secs));
        steam_exp || region_exp
    })
}

pub fn refresh_with(http: &dyn Http, force: bool, web: &BTreeMap<u32, Vec<String>>, early: &dyn Fn()) -> State {
    let s = settings();
    let old: Prices = util::read_json(PRICES).unwrap_or_default();
    let active_sale_start = crate::steam_sales::active_now(http)
        .and_then(|sale| u64::try_from(sale.starts).ok());
    if !force && !needs_price_refresh(&old, now(), active_sale_start) {
        return cached();
    }
    let (owned_ids, owned_names) = owned_games_snapshot(&s);
    // كل الألعاب ومنين جت (نستبعد المملوكة فعلاً على أي حساب من البداية).
    let mut from: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in &s.local {
        if !owned_ids.contains(id) {
            from.entry(id.clone()).or_default().push("mesh".into());
        }
    }
    let _guard = ProgressGuard;
    set_progress("steam", 0, 0);
    let Some((lists, account_counts, owners)) = account_lists(http, &s, web) else { return cached() };
    for (id, names) in lists {
        if owned_ids.contains(&id) {
            continue;
        }
        if s.hidden.contains(&id) && !s.local.contains(&id) {
            continue;
        }
        let list = from.entry(id).or_default();
        for name in names {
            if !list.contains(&name) {
                list.push(name);
            }
        }
    }
    let ids: Vec<String> = from.keys().cloned().collect();
    // سعر Steam في كل دولة: السعودية دايماً (للاسم والتخفيض)، والباقي للمقارنة.
    let mut countries = regions_of(&s);
    if !countries.contains(&"SA".to_string()) {
        countries.insert(0, "SA".into());
    }
    let mut by_country: BTreeMap<String, BTreeMap<String, (String, Option<SteamPrice>)>> = BTreeMap::new();
    let mut coming: BTreeMap<String, Release> = BTreeMap::new();
    // حزم كل لعبة في كل دولة (من نفس الطلب)
    let mut bundle_options: BTreeMap<String, BTreeMap<String, Vec<crate::bundles::BundleOption>>> = BTreeMap::new();
    for country in &countries {
        let mut info: BTreeMap<String, (String, Option<SteamPrice>)> = BTreeMap::new();
        for chunk in ids.chunks(40) {
            let list: Vec<String> = chunk.iter().map(|id| format!("{{\"appid\":{id}}}")).collect();
            let input = format!(
                "{{\"ids\":[{}],\"context\":{{\"language\":\"english\",\"country_code\":\"{country}\"}},\"data_request\":{{\"include_basic_info\":false,\"include_release\":true,\"include_all_purchase_options\":true}}}}",
                list.join(",")
            );
            if let Ok(body) = http.get(&format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}", encode(&input)), &[AGENT]) {
                info.extend(parse_items(&body));
                bundle_options.entry(country.clone()).or_default().extend(crate::bundles::parse_options(&body));
                if country == "SA" {
                    coming.extend(parse_coming(&body));
                }
            }
        }
        by_country.insert(country.clone(), info);
    }
    let info = by_country.get("SA").cloned().unwrap_or_default();
    let rates = exchange_rates(http);
    let wanted = regions_of(&s);
    // المرحلة الأولى: الألعاب وأسعار Steam (وعروض المتاجر القديمة لو عندنا)، وتنحفظ على طول.
    let old_deals: BTreeMap<String, Vec<Deal>> = old.items.iter().map(|i| (i.app_id.clone(), i.deals.clone())).collect();
    let old_bundles: BTreeMap<String, Vec<crate::bundles::BundleDeal>> = old.items.iter().map(|i| (i.app_id.clone(), i.bundles.clone())).collect();
    let mut items = Vec::new();
    for id in &ids {
        let deals = old_deals.get(id).cloned().unwrap_or_default();
        let (name, steam) = info.get(id).cloned().unwrap_or((id.clone(), None));
        let regions: Vec<RegionPrice> = wanted
            .iter()
            .filter_map(|country| {
                let price = by_country.get(country)?.get(id)?.1.clone()?;
                let currency = REGIONS.iter().find(|(c, _)| c == country).map(|(_, cur)| cur.to_string()).unwrap_or_default();
                Some(RegionPrice {
                    sar: to_sar(price.cents, &currency, &rates),
                    country: country.clone(),
                    currency,
                    price: price.price,
                    discount: price.discount,
                    ends: price.ends,
                })
            })
            .collect();
        items.push(WishItem { app_id: id.clone(), name, from: from.get(id).cloned().unwrap_or_default(), steam, regions, deals, coming: coming.get(id).cloned(), epic: None, length: None, bundles: old_bundles.get(id).cloned().unwrap_or_default(), from_accounts: owners.get(id).cloned().unwrap_or_default() });
    }
    let mut items = filter_owned_items(items, &owned_ids, &owned_names);
    sort_items(&mut items);
    attach_lengths(&mut items, &util::read_json(LENGTHS).unwrap_or_default());
    save_prices_live(&mut items, &account_counts, &old.private);
    early();

    // المرحلة الثانية: عروض المتاجر (CheapShark يطلب الهدوء: طلب كل ثانية).
    let total = items.len();
    for (i, item) in items.iter_mut().enumerate() {
        set_progress("stores", i, total);
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(1100));
        }
        if let Ok(body) = http.get(&format!("https://www.cheapshark.com/api/1.0/deals?steamAppID={}&pageSize=30", item.app_id), &[AGENT]) {
            item.deals = parse_deals(&body);
        }
    }
    // حزم أرخص لك (عندك باقيها): بس في الدول اللي تقارنها
    set_progress("bundles", 0, 0);
    bundle_options.retain(|country, _| wanted.contains(country));
    let named: Vec<(u32, String)> = wishlist_accounts(&s).into_iter().map(|a| (a, display_name(a))).collect();
    let found = crate::bundles::find(http, &items, &bundle_options, &named, &rates);
    for item in items.iter_mut() {
        item.bundles = found.get(&item.app_id).cloned().unwrap_or_default();
    }
    sort_items(&mut items);
    let signed = web_accounts();
    let private: Vec<u32> = private_accounts(http, &account_counts).into_iter().filter(|a| !signed.contains(a)).collect();
    save_prices_live(&mut items, &account_counts, &private);
    // مجانية على Epic؟ (نفس عروض صف «مجاناً على Epic» في الرئيسية)
    match_epic(&mut items, &crate::epic_free::current(http));
    // كم تاخذ كل لعبة (HowLongToBeat)
    let lengths = fetch_lengths(http, &items);
    attach_lengths(&mut items, &lengths);
    save_prices_live(&mut items, &account_counts, &private);
    let latest_s = settings();
    let names = stores(http);
    let chosen: Vec<String> = if latest_s.stores.is_empty() { DEFAULT_STORES.iter().map(|x| x.to_string()).collect() } else { latest_s.stores.clone() };
    let alerts = alerts(&old.items, &items, &chosen, &names, &rates, &target_sar(&latest_s, &rates));
    let seen: Vec<(String, String, f64)> = items
        .iter()
        .filter(|i| i.coming.is_none())
        .filter_map(|i| cheapest(i, &chosen, &names, &rates).map(|(place, sar)| (i.app_id.clone(), place, sar)))
        .collect();
    let lows = update_lows(lows(), &seen, now());
    let _ = util::write_json(LOWS, &lows);
    crate::price_history::record(&items, &chosen, &rates, now());
    State { settings: latest_s, items, stores: names, fetched_at: now(), account_counts, private, rates, signed_in: web_logins(), alerts, lows }
}

/// التخفيضات أول، وبعدها بالاسم.
fn sort_items(items: &mut [WishItem]) {
    items.sort_by(|a, b| {
        let off = |w: &WishItem| w.steam.as_ref().map(|s| s.discount).unwrap_or(0);
        off(b).cmp(&off(a)).then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// الحسابات اللي نجيب قوائمها: اللي اخترتها، أو (لو ما اخترت) كل حسابات Steam على الجهاز.
/// والحسابات اللي سجّلت دخولها في البرنامج دايماً معها.
fn wishlist_accounts(s: &Settings) -> Vec<u32> {
    let mut out: Vec<u32> =
        if !s.accounts.is_empty() { s.accounts.clone() } else { crate::steam_owned::accounts().into_iter().map(|a| a.id).collect() };
    for account in web_accounts() {
        if !out.contains(&account) {
            out.push(account);
        }
    }
    out
}

/// اسم الحساب: من Steam على الجهاز، أو الاسم اللي حفظناه وقت الدخول.
fn display_name(account: u32) -> String {
    crate::steam_owned::account_name(account)
        .or_else(|| web_logins().into_iter().find(|l| l.account == account).map(|l| l.name).filter(|n| !n.is_empty()))
        .unwrap_or_else(|| account.to_string())
}

/// قوائم رغبات الحسابات: رقم اللعبة -> أسماء الحسابات، وكم لعبة في كل حساب،
/// ورقم اللعبة -> أرقام الحسابات.
/// None لو النت طايح (ما رد ولا حساب)، عشان ما نمسح القائمة المحفوظة.
#[allow(clippy::type_complexity)]
fn account_lists(
    http: &dyn Http,
    s: &Settings,
    web: &BTreeMap<u32, Vec<String>>,
) -> Option<(BTreeMap<String, Vec<String>>, BTreeMap<u32, usize>, BTreeMap<String, Vec<u32>>)> {
    let accounts = wishlist_accounts(s);
    let mut lists: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut owners: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let mut counts = BTreeMap::new();
    for account in &accounts {
        let name = display_name(*account);
        // حساب مسجّل دخوله: قائمته جت من صفحة Steam نفسها (تشتغل حتى لو خاصة).
        let ids = match web.get(account) {
            Some(ids) => ids.clone(),
            None => {
                let id64 = STEAM_ID64_BASE + *account as u64;
                let Ok(body) = http.get(&format!("https://api.steampowered.com/IWishlistService/GetWishlist/v1/?steamid={id64}"), &[AGENT]) else { continue };
                parse_wishlist(&body)
            }
        };
        counts.insert(*account, ids.len());
        for id in ids {
            owners.entry(id.clone()).or_default().push(*account);
            lists.entry(id).or_default().push(name.clone());
        }
    }
    (accounts.is_empty() || !counts.is_empty()).then_some((lists, counts, owners))
}

/// اللي ترجعه صفحة Steam (داخل البرنامج) بعد ما تقرا قائمتك: `account=..&owned=..&ids=1,2,3`.
/// يرجع (رقم الحساب، ألعاب القائمة)، أو None لو مو داخل (الدخول منتهي). دالة صافية.
pub fn parse_page_result(query: &str) -> Option<(u32, Vec<String>)> {
    let mut account = 0u32;
    let mut owned = 0usize;
    let mut ids = Vec::new();
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "account" => account = value.parse().unwrap_or(0),
            "owned" => owned = value.parse().unwrap_or(0),
            "ids" => {
                ids = value
                    .replace("%2C", ",")
                    .replace("%2c", ",")
                    .split(',')
                    .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
                    .map(String::from)
                    .collect()
            }
            _ => {}
        }
    }
    (account > 0 && (owned > 0 || !ids.is_empty())).then_some((account, ids))
}

/// حساب Steam سجّلت دخوله في البرنامج. تقدر تضيف كم ما تبي.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WebLogin {
    pub account: u32,
    /// مجلد المتصفح حقه (`steam-web\<slot>`).
    pub slot: String,
    pub name: String,
    /// الدخول انتهى (Steam طلب دخول من جديد).
    pub expired: bool,
}

const WEB_LOGINS: &str = "steam-web.json";

pub fn web_logins() -> Vec<WebLogin> {
    util::read_json(WEB_LOGINS).unwrap_or_default()
}

/// أرقام الحسابات اللي سجّلت دخولها.
pub fn web_accounts() -> Vec<u32> {
    web_logins().into_iter().map(|l| l.account).collect()
}

/// يحفظ دخول حساب جديد (أو يبدّل دخوله القديم). يرجع مجلد الدخول القديم لو فيه، عشان ينمسح.
pub fn add_web_login(http: &dyn Http, account: u32, slot: &str) -> Result<Option<String>, String> {
    let mut list = web_logins();
    let old = list.iter().find(|l| l.account == account).map(|l| l.slot.clone()).filter(|old| old != slot);
    list.retain(|l| l.account != account);
    let id64 = STEAM_ID64_BASE + account as u64;
    // الاسم من صفحته العامة (يطلع حتى لو البروفايل خاص)، وإلا من Steam على الجهاز.
    let name = http
        .get(&format!("https://steamcommunity.com/profiles/{id64}/?xml=1"), &[AGENT])
        .ok()
        .and_then(|xml| profile_name(&xml))
        .or_else(|| crate::steam_owned::account_name(account))
        .unwrap_or_else(|| account.to_string());
    list.push(WebLogin { account, slot: slot.to_string(), name, expired: false });
    util::write_json(WEB_LOGINS, &list)?;
    Ok(old)
}

/// يشيل دخول الحساب. يرجع مجلده عشان ينمسح.
pub fn remove_web_login(account: u32) -> Result<Option<String>, String> {
    let mut list = web_logins();
    let slot = list.iter().find(|l| l.account == account).map(|l| l.slot.clone());
    list.retain(|l| l.account != account);
    util::write_json(WEB_LOGINS, &list)?;
    Ok(slot)
}

pub fn set_web_expired(account: u32, expired: bool) {
    let mut list = web_logins();
    let mut changed = false;
    for l in list.iter_mut().filter(|l| l.account == account && l.expired != expired) {
        l.expired = expired;
        changed = true;
    }
    if changed {
        let _ = util::write_json(WEB_LOGINS, &list);
    }
}

/// اسم الحساب من صفحة البروفايل (xml=1). دالة صافية.
pub fn profile_name(xml: &str) -> Option<String> {
    let start = xml.find("<steamID>")? + "<steamID>".len();
    let end = xml[start..].find("</steamID>")? + start;
    let name = xml[start..end].trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>").trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// من الحسابات اللي قائمتها فاضية: أي واحد بروفايله خاص (من صفحته العامة، بدون مفتاح).
fn private_accounts(http: &dyn Http, counts: &BTreeMap<u32, usize>) -> Vec<u32> {
    counts
        .iter()
        .filter(|(_, n)| **n == 0)
        .filter_map(|(account, _)| {
            let id64 = STEAM_ID64_BASE + *account as u64;
            let body = http.get(&format!("https://steamcommunity.com/profiles/{id64}/?xml=1"), &[AGENT]).ok()?;
            is_private_profile(&body).then_some(*account)
        })
        .collect()
}

/// صفحة البروفايل (xml=1) تقول إنه خاص. دالة صافية.
pub fn is_private_profile(xml: &str) -> bool {
    xml.contains("<privacyState>private</privacyState>") || xml.contains("<privacyState>friendsonly</privacyState>")
}

/// فحص خفيف (كل ربع ساعة): لو تغيرت قوائم رغبات الحسابات، نجيب الأسعار من جديد.
/// يرجع الحالة الجديدة لو تغير شي.
/// يقارن الألعاب وأي حساب فيه كل وحدة (عشان لو أضفت نفس اللعبة بحساب ثاني يطلع الرقم 2).
pub fn sync(http: &dyn Http, web: &BTreeMap<u32, Vec<String>>, early: &dyn Fn()) -> Option<State> {
    use std::collections::BTreeSet;
    let s = settings();
    let (lists, _, _) = account_lists(http, &s, web)?;
    let (owned_ids, owned_names) = owned_games_snapshot(&s);
    let saved: Prices = util::read_json(PRICES).unwrap_or_default();
    let saved_names: BTreeMap<String, String> = saved.items.into_iter().map(|i| (i.app_id, i.name)).collect();
    let old = cached();
    let had: BTreeMap<&String, BTreeSet<&String>> = old
        .items
        .iter()
        .filter(|i| i.from.iter().any(|f| f != "mesh"))
        .map(|i| (&i.app_id, i.from.iter().filter(|f| *f != "mesh").collect()))
        .collect();
    // نستبعد الألعاب المخفية يدوياً والألعاب المملوكة على أي حساب عشان ما يتكرر التحديث بلا داعي.
    let now: BTreeMap<&String, BTreeSet<&String>> = lists
        .iter()
        .filter(|(id, _)| {
            !owned_ids.contains(*id)
                && !(s.hidden.contains(*id) && !s.local.contains(*id))
                && saved_names
                    .get(*id)
                    .map(|n| !owned_names.contains(&norm_owned_name(n)))
                    .unwrap_or(true)
        })
        .map(|(id, names)| (id, names.iter().collect()))
        .collect();
    (had != now).then(|| refresh_with(http, true, web, early))
}

/// أسعار الصرف من الريال (كم وحدة من كل عملة = ريال واحد). مجاني بدون مفتاح، ينحفظ يوم.
#[derive(Serialize, Deserialize, Default)]
struct Rates {
    fetched_at: u64,
    rates: BTreeMap<String, f64>,
}

fn saved_rates() -> Rates {
    util::read_json("exchange-rates.json").unwrap_or_default()
}

fn exchange_rates(http: &dyn Http) -> BTreeMap<String, f64> {
    let cached = saved_rates();
    if cached.fetched_at > 0 && now().saturating_sub(cached.fetched_at) < 24 * 3600 {
        return cached.rates;
    }
    let Ok(body) = http.get("https://open.er-api.com/v6/latest/SAR", &[AGENT]) else { return cached.rates };
    let rates = parse_rates(&body);
    if rates.is_empty() {
        return cached.rates;
    }
    let _ = util::write_json("exchange-rates.json", &Rates { fetched_at: now(), rates: rates.clone() });
    rates
}

/// من رد open.er-api.com. دالة صافية.
pub fn parse_rates(body: &str) -> BTreeMap<String, f64> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    value
        .get("rates")
        .and_then(|r| r.as_object())
        .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect())
        .unwrap_or_default()
}

/// السعر (بأصغر وحدة) بالريال تقريباً. دالة صافية.
pub fn to_sar(cents: u64, currency: &str, rates: &BTreeMap<String, f64>) -> Option<f64> {
    if cents == 0 {
        return None;
    }
    let amount = cents as f64 / 100.0;
    if currency == "SAR" {
        return Some(amount);
    }
    rates.get(currency).filter(|r| **r > 0.0).map(|r| (amount / r * 100.0).round() / 100.0)
}

/// بحث عن لعبة في متجر Steam (عشان تضيفها). (رقمها، اسمها، سعرها).
pub fn search(http: &dyn Http, term: &str) -> Vec<(String, String, String)> {
    let currency = settings().currency;
    let country = home_regions(&currency)[0];
    let url = format!("https://store.steampowered.com/api/storesearch/?term={}&l=english&cc={country}", encode(term.trim()));
    let Ok(body) = http.get(&url, &[AGENT]) else { return Vec::new() };
    let value: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
    value
        .get("items")
        .and_then(|i| i.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|i| {
                    let id = i.get("id")?.as_u64()?.to_string();
                    let name = i.get("name")?.as_str()?.to_string();
                    let price = i
                        .pointer("/price/final")
                        .and_then(|p| p.as_u64())
                        .map(|c| crate::bundles::money(c, &currency))
                        .unwrap_or_default();
                    Some((id, name, price))
                })
                .take(8)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn currency_choice_and_defaults() {
        // المحفوظة تبقى، والملف القديم ريال، والجهاز الجديد من دولته
        assert_eq!(pick_currency("EUR", true, "SA"), "EUR");
        assert_eq!(pick_currency("", true, "US"), "SAR");
        assert_eq!(pick_currency("", false, "SA"), "SAR");
        assert_eq!(pick_currency("", false, "FR"), "EUR");
        assert_eq!(pick_currency("XXX", false, "EG"), "USD");
        // كل عملة لها دولة نعرف عملتها
        for c in CURRENCIES {
            let home = home_regions(c)[0];
            assert_eq!(REGIONS.iter().find(|(r, _)| *r == home).map(|(_, cur)| *cur), Some(c));
        }
        let s = Settings { currency: "USD".into(), ..Default::default() };
        assert_eq!(regions_of(&s), vec!["US"]);
        assert_eq!(regions_of(&Settings { regions: vec!["TR".into()], ..s }), vec!["TR"]);
    }

    #[test]
    fn shows_money_in_the_chosen_currency() {
        let rates = parse_rates(r#"{"rates":{"SAR":1,"USD":0.25,"EUR":0.2,"RUB":20,"CNY":2}}"#);
        assert_eq!(show_money(79.8, "USD", &rates), "$19.95");
        assert_eq!(show_money(100.0, "EUR", &rates), "20€");
        assert_eq!(show_money(79.8, "RUB", &rates), "1596 ₽");
        assert_eq!(show_money(43.2, "CNY", &rates), "¥86");
        assert_eq!(show_money(43.2, "SAR", &rates), "43 SR");
        // ما عندنا سعر صرف: بالريال، ما نخمّن
        assert_eq!(show_money(43.2, "GBP", &rates), "43 SR");
    }

    #[test]
    fn typed_targets_follow_todays_rate() {
        let rates = parse_rates(r#"{"rates":{"USD":0.25}}"#);
        let mut s = Settings::default();
        s.targets.insert("1".into(), 50.0);
        s.targets.insert("2".into(), 77.0);
        s.target_inputs.insert("2".into(), TargetInput { amount: 20.0, currency: "USD".into() });
        let t = target_sar(&s, &rates);
        assert_eq!((t["1"], t["2"]), (50.0, 80.0));
        assert_eq!(target_sar(&s, &BTreeMap::new())["2"], 77.0);
    }

    #[test]
    fn reads_wishlists_prices_and_deals() {
        assert_eq!(parse_wishlist(r#"{"response":{"items":[{"appid":1245620},{"appid":620}]}}"#), vec!["1245620", "620"]);
        assert!(parse_wishlist(r#"{"response":{}}"#).is_empty());

        let items = parse_items(r#"{"response":{"store_items":[{"appid":1,"name":"FF7","best_purchase_option":{"formatted_final_price":"28.50 SR","formatted_original_price":"190.00 SR","discount_pct":85,"active_discounts":[{"discount_end_date":1796234400}]}},{"appid":2,"name":"Free","is_free":true}]}}"#);
        let (name, price) = &items["1"];
        assert_eq!(name, "FF7");
        let price = price.as_ref().unwrap();
        assert_eq!((price.discount, price.ends), (85, Some(1796234400)));
        assert!(items["2"].1.as_ref().unwrap().free);

        let deals = parse_deals(r#"[{"storeID":"1","salePrice":"59.99","normalPrice":"59.99","savings":"0.000","dealID":"a"},{"storeID":"23","salePrice":"52.69","normalPrice":"59.99","savings":"12.17","dealID":"b"},{"storeID":"23","salePrice":"55.00","normalPrice":"59.99","savings":"8","dealID":"c"}]"#);
        assert_eq!(deals.iter().map(|d| d.store_id.as_str()).collect::<Vec<_>>(), vec!["23", "1"]);
        assert_eq!(deals[0].savings, 12.0);
    }

    #[test]
    fn reads_signed_in_wishlist() {
        assert_eq!(parse_page_result("account=701266465&owned=120&ids=1245620,1091500"), Some((701266465, vec!["1245620".into(), "1091500".into()])));
        assert_eq!(parse_page_result("account=701266465&owned=120&ids=1245620%2C1091500"), Some((701266465, vec!["1245620".into(), "1091500".into()])));
        assert_eq!(parse_page_result("account=701266465&owned=120&ids="), Some((701266465, vec![])));
        assert_eq!(parse_page_result("account=0&owned=0&ids="), None);
        assert_eq!(parse_page_result("error=1"), None);
        assert_eq!(profile_name("<profile><steamID><![CDATA[MESH]]></steamID></profile>"), Some("MESH".into()));
        assert_eq!(profile_name("<profile></profile>"), None);
    }

    #[test]
    fn spots_unreleased_games() {
        let body = r#"{"response":{"store_items":[{"appid":1,"release":{"steam_release_date":1645744078}},{"appid":2,"release":{"is_coming_soon":true,"custom_release_date_message":"To be announced","coming_soon_display":"text_tba"}},{"appid":3,"release":{"steam_release_date":1814338800,"is_coming_soon":true,"coming_soon_display":"date_quarter"}}]}}"#;
        let coming = parse_coming(body);
        assert!(!coming.contains_key("1"));
        assert_eq!(coming["2"].text.as_deref(), Some("To be announced"));
        assert_eq!(coming["3"], Release { date: Some(1814338800), display: "date_quarter".into(), text: None });
    }

    #[test]
    fn spots_private_profiles() {
        assert!(is_private_profile("<profile><privacyState>private</privacyState></profile>"));
        assert!(!is_private_profile("<profile><privacyState>public</privacyState></profile>"));
    }

    #[test]
    fn converts_regional_prices_to_riyals() {
        let rates = parse_rates(r#"{"result":"success","rates":{"SAR":1,"UAH":12.0,"USD":0.2667}}"#);
        assert_eq!(to_sar(179900, "UAH", &rates), Some(149.92));
        assert_eq!(to_sar(24900, "SAR", &rates), Some(249.0));
        assert_eq!(to_sar(5999, "USD", &rates), Some(224.93));
        assert_eq!(to_sar(1000, "XYZ", &rates), None);
        assert_eq!(to_sar(0, "SAR", &rates), None);
    }

    #[test]
    fn alerts_only_on_new_sales_and_releases() {
        let rates: BTreeMap<String, f64> = [("USD".to_string(), 0.2667)].into();
        let stores = vec!["15".to_string()];
        let names: BTreeMap<String, String> = [("15".to_string(), "Fanatical".to_string())].into();
        let item = |id: &str, off: u32, coming: bool| WishItem {
            app_id: id.into(),
            name: format!("Game {id}"),
            from: vec![],
            steam: Some(SteamPrice { price: "100 SR".into(), discount: off, cents: 10000, ..Default::default() }),
            regions: vec![RegionPrice { country: "UA".into(), currency: "UAH".into(), price: "x".into(), discount: off, sar: Some(60.0), ends: None }],
            deals: vec![Deal { store_id: "15".into(), price: 20.0, normal: 20.0, savings: 0.0, deal_id: "d".into() }],
            coming: coming.then(Release::default),
            epic: None,
            length: None,
            bundles: vec![],
            from_accounts: vec![],
        };
        let old = vec![item("1", 0, false), item("2", 50, false), item("3", 0, true)];
        let new = vec![item("1", 70, false), item("2", 60, false), item("3", 0, false), item("4", 90, false)];
        let a = alerts(&old, &new, &stores, &names, &rates, &BTreeMap::new());
        assert_eq!(a.len(), 2, "{a:?}");
        assert_eq!((a[0].app_id.as_str(), a[0].kind.as_str(), a[0].discount), ("1", "sale", 70));
        assert_eq!(a[0].best_where, "Steam · UA");
        assert_eq!((a[1].app_id.as_str(), a[1].kind.as_str()), ("3", "released"));
        // a store discount that's still pricier than Steam isn't a sale
        let mut pricey = item("5", 0, false);
        pricey.deals[0].savings = 30.0;
        assert_eq!(real_sale(&pricey, &stores, &rates), None);
        pricey.deals[0].price = 10.0; // ≈ 37 SR < 60 SR
        assert_eq!(real_sale(&pricey, &stores, &rates), Some(30));

        // target price: alert once when the cheapest price drops to it
        let targets: BTreeMap<String, f64> = [("1".to_string(), 50.0)].into();
        let mut cheap = item("1", 0, false);
        cheap.regions[0].sar = Some(45.0);
        let t = alerts(&[item("1", 0, false)], &[cheap.clone()], &stores, &names, &rates, &targets);
        assert_eq!((t[0].kind.as_str(), t[0].best_sar), ("target", Some(45.0)));
        assert!(alerts(&[cheap.clone()], &[cheap], &stores, &names, &rates, &targets).is_empty());
    }

    #[test]
    fn spots_wishlist_games_free_on_epic() {
        let free = vec![crate::epic_free::FreeGame {
            title: "Bread & Fred™".into(),
            store: "epic".into(),
            app_id: None,
            url: "https://store.epicgames.com/p/bread-and-fred".into(),
            image: None,
            wide_image: None,
            description: None,
            starts: "2026-11-26T16:00:00.000Z".into(),
            ends: "2026-12-03T16:00:00.000Z".into(),
            now: true,
        }];
        let mut items = vec![
            WishItem { app_id: "1".into(), name: "Bread and Fred".into(), ..Default::default() },
            WishItem { app_id: "2".into(), name: "Bread & Fred".into(), ..Default::default() },
            WishItem { app_id: "3".into(), name: "Breadfred".into(), ..Default::default() },
        ];
        match_epic(&mut items, &free);
        assert!(items[0].epic.is_some(), "«and» = «&»");
        assert!(items[1].epic.as_ref().is_some_and(|e| e.now));
        assert!(items[2].epic.is_none());
        // an Epic freebie becomes an alert and the cheapest price is 0
        let old = vec![WishItem { epic: None, ..items[1].clone() }];
        let a = alerts(&old, &items, &[], &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new());
        assert_eq!((a[0].kind.as_str(), a[0].best_where.as_str()), ("epic_free", "2026-12-03"));
        assert_eq!(cheapest(&items[1], &[], &BTreeMap::new(), &BTreeMap::new()).map(|c| c.1), Some(0.0));
    }

    #[test]
    fn keeps_the_lowest_price_seen() {
        let lows = update_lows(BTreeMap::new(), &[("1".into(), "Steam · UA".into(), 60.0)], 10);
        let lows = update_lows(lows, &[("1".into(), "Fanatical".into(), 70.0)], 20);
        assert_eq!(lows["1"], Low { sar: 60.0, at_where: "Steam · UA".into(), seen: 10 });
        let lows = update_lows(lows, &[("1".into(), "Fanatical".into(), 40.0)], 30);
        assert_eq!(lows["1"].sar, 40.0);
        assert_eq!(lows["1"].seen, 30);
    }

    #[test]
    fn epic_freebies_alert_for_new_games_and_upcoming_ones() {
        let soon = EpicFree { url: "u".into(), now: false, starts: "2026-11-26T16:00:00.000Z".into(), ends: "2026-12-03T16:00:00.000Z".into() };
        let other = WishItem { app_id: "9".into(), name: "Old".into(), ..Default::default() };
        let added = WishItem { app_id: "1".into(), name: "Bread & Fred".into(), epic: Some(soon.clone()), ..Default::default() };
        let a = alerts(std::slice::from_ref(&other), &[other.clone(), added.clone()], &[], &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new());
        assert_eq!((a[0].kind.as_str(), a[0].best_where.as_str()), ("epic_soon", "2026-11-26"));
        // already known as upcoming: no repeat
        assert!(alerts(std::slice::from_ref(&added), std::slice::from_ref(&added), &[], &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new()).is_empty());
        // first run ever: quiet
        assert!(alerts(&[], &[added], &[], &BTreeMap::new(), &BTreeMap::new(), &BTreeMap::new()).is_empty());
    }

    #[test]
    fn filters_owned_games_by_steam_id_and_cross_store_name() {
        use std::collections::BTreeSet;
        let mut owned_ids = BTreeSet::new();
        owned_ids.insert("1245620".to_string());
        let mut owned_names = BTreeSet::new();
        owned_names.insert(norm_owned_name("Hollow Knight: Silksong"));

        let items = vec![
            WishItem { app_id: "1245620".into(), name: "ELDEN RING".into(), ..Default::default() },
            WishItem { app_id: "1030300".into(), name: "Hollow Knight: Silksong™".into(), ..Default::default() },
            WishItem { app_id: "1091500".into(), name: "Cyberpunk 2077".into(), ..Default::default() },
        ];
        let items = filter_owned_items(items, &owned_ids, &owned_names);
        let kept: Vec<&str> = items.iter().map(|i| i.app_id.as_str()).collect();
        assert_eq!(kept, vec!["1091500"]);
    }

    #[test]
    fn refreshes_when_cached_sale_expires_or_seasonal_sale_starts() {
        let base = 1_797_518_105u64; // 17:35
        let sale_end = 1_797_530_400u64; // 21:00
        let fresh = Prices {
            version: PRICES_VERSION,
            fetched_at: base,
            items: vec![WishItem {
                app_id: "100".into(),
                name: "Test".into(),
                steam: Some(SteamPrice {
                    price: "50 SR".into(),
                    discount: 50,
                    ends: Some(sale_end),
                    cents: 5000,
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        };
        // بعد 30 دقيقة والخصم لسا شغال وما بدأ موسم تخفيضات جديد: الكاش كافي
        assert!(!needs_price_refresh(&fresh, base + 1800, None));
        // بمجرد ما يمر وقت انتهاء الخصم (ends <= now): لازم يحدّث فوراً حتى لو عمر الكاش أقل من ساعة!
        assert!(needs_price_refresh(&fresh, sale_end + 10, None));
        // بمجرد ما يبدأ تخفيض Steam موسمي بعد آخر تحديث: لازم يحدّث فوراً!
        assert!(needs_price_refresh(&fresh, base + 1800, Some(base + 600)));
        // بعد مرور ساعة: يحدّث تلقائياً
        assert!(needs_price_refresh(&fresh, base + MAX_AGE_SECS + 1, None));
        // خصم خلص بس Steam لسا يرجعه: ما نعيد الطلب قبل 10 دقايق من آخر مرة.
        let mut stale = fresh;
        stale.fetched_at = sale_end + 5;
        assert!(!needs_price_refresh(&stale, sale_end + 300, None));
        assert!(needs_price_refresh(&stale, sale_end + 700, None));
    }
}
