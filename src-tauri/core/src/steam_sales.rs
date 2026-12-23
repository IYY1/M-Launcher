//! مواعيد تخفيضات Steam الكبيرة (الشتاء، الربيع، الصيف، الخريف).
//!
//! Steam يعلنها قبل بوقت في صفحة عامة للمطوّرين (Upcoming Steam Events)، بالشكل:
//! `Winter Sale 2026 | 17 December, 2026 - 4 January, 2027`. نقراها مرة باليوم، ولو ما قدرنا
//! نستخدم الجدول المحفوظ تحت (ينحدّث مع البرنامج).

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};

const URL: &str = "https://partner.steamgames.com/doc/marketing/upcoming_events";
const FILE: &str = "steam-sales.json";
const MAX_AGE_SECS: u64 = 24 * 3600;

/// لو الصفحة ما انقرت: آخر مواعيد معروفة.
const KNOWN: [(&str, &str, &str); 3] = [
    ("winter", "2026-12-17", "2027-01-04"),
    ("spring", "2027-03-18", "2027-03-25"),
    ("summer", "2027-06-24", "2027-07-08"),
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sale {
    /// winter / spring / summer / autumn
    pub season: String,
    /// ثواني يونكس.
    pub starts: i64,
    pub ends: i64,
}

#[derive(Serialize, Deserialize, Default)]
struct Cache {
    fetched_at: u64,
    sales: Vec<Sale>,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// أيام من 1970 لتاريخ (خوارزمية Howard Hinnant). دالة صافية.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// أول أحد من الشهر (بالأيام من 1970). 1970-01-01 كان خميس.
fn first_sunday(y: i64, m: i64) -> i64 {
    let first = days_from_civil(y, m, 1);
    first + (7 - (first + 4).rem_euclid(7)) % 7
}

/// التخفيضات تبدأ وتخلص الساعة 10 الصبح بتوقيت المحيط الهادئ: 18:00 UTC بالشتا (9 بالليل عندنا)،
/// و17:00 UTC وقت التوقيت الصيفي الأمريكي (من ثاني أحد في مارس لين أول أحد في نوفمبر). دالة صافية.
fn start_hour_utc(day: i64) -> i64 {
    // السنة: التقريب ممكن يغلط حول رأس السنة بس، وهذا ما يأثر على مارس-نوفمبر.
    let y = (day as f64 / 365.2425).floor() as i64 + 1970;
    let summer = day >= first_sunday(y, 3) + 7 && day < first_sunday(y, 11);
    if summer { 17 } else { 18 }
}

fn at(y: i64, m: i64, d: i64) -> i64 {
    let day = days_from_civil(y, m, d);
    day * 86400 + start_hour_utc(day) * 3600
}

fn month(name: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    MONTHS.iter().position(|m| *m == name.to_lowercase()).map(|i| i as i64 + 1)
}

/// «17 December, 2026» -> ثواني. دالة صافية.
fn parse_day(text: &str) -> Option<i64> {
    let cleaned = text.replace(',', " ");
    let parts: Vec<&str> = cleaned.split_whitespace().collect();
    let (d, m, y) = (parts.first()?.parse().ok()?, month(parts.get(1)?)?, parts.get(2)?.parse().ok()?);
    Some(at(y, m, d))
}

/// من صفحة Upcoming Steam Events: كل تخفيض كبير وموعده. دالة صافية.
pub fn parse(html: &str) -> Vec<Sale> {
    // نشيل الوسوم ونخلي كل نص بسطر
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                text.push('\n');
            }
            '>' => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(season) = ["winter", "spring", "summer", "autumn"].into_iter().find(|s| line.to_lowercase() == format!("{s} sale {}", line.rsplit(' ').next().unwrap_or(""))) else { continue };
        let Some(range) = lines.get(i + 1).and_then(|l| l.strip_prefix('|')) else { continue };
        let Some((a, b)) = range.split_once(" - ") else { continue };
        if let (Some(starts), Some(ends)) = (parse_day(a.trim()), parse_day(b.trim())) {
            out.push(Sale { season: season.to_string(), starts, ends });
        }
    }
    out
}

fn known() -> Vec<Sale> {
    let day = |s: &str| {
        let p: Vec<i64> = s.split('-').filter_map(|x| x.parse().ok()).collect();
        at(p[0], p[1], p[2])
    };
    KNOWN.iter().map(|(season, a, b)| Sale { season: season.to_string(), starts: day(a), ends: day(b) }).collect()
}

/// المواعيد: من الحفظ لو جديدة، وإلا من الصفحة، وإلا الجدول المحفوظ.
pub fn sales(http: &dyn Http) -> Vec<Sale> {
    let cached: Cache = util::read_json(FILE).unwrap_or_default();
    let hour_matches = cached.sales.iter().all(|s| s.starts.rem_euclid(86_400) == start_hour_utc(s.starts.div_euclid(86_400)) * 3600);
    if cached.fetched_at > 0 && hour_matches && (now() as u64).saturating_sub(cached.fetched_at) < MAX_AGE_SECS && !cached.sales.is_empty() {
        return cached.sales;
    }
    let fetched = http.get(URL, &[("User-Agent", "MESH-Launcher/0.1")]).map(|body| parse(&body)).unwrap_or_default();
    if fetched.is_empty() {
        return if cached.sales.is_empty() { known() } else { cached.sales };
    }
    let _ = util::write_json(FILE, &Cache { fetched_at: now() as u64, sales: fetched.clone() });
    fetched
}

/// التخفيض الشغال الحين، أو الجاي. (التخفيض، شغال؟) دالة صافية.
pub fn next(sales: &[Sale], now: i64) -> Option<(Sale, bool)> {
    if let Some(active) = sales.iter().find(|s| s.starts <= now && now < s.ends) {
        return Some((active.clone(), true));
    }
    sales.iter().filter(|s| s.starts > now).min_by_key(|s| s.starts).map(|s| (s.clone(), false))
}

/// للمراقب: التخفيض الشغال الحين (من الحفظ، بدون نت).
pub fn active_now(http: &dyn Http) -> Option<Sale> {
    next(&sales(http), now()).filter(|(_, active)| *active).map(|(s, _)| s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_sale_dates_from_steams_page() {
        let html = "<h3>Seasonal Sales</h3><p>Four times a year…</p><div><b>Winter Sale 2026</b></div><div>| 17 December, 2026 - 4 January, 2027</div>\
                    <div><b>Spring Sale 2027</b></div><div>| 18 March, 2027 - 25 March, 2027</div><div><b>Autumn Sale 2027</b></div><div>| TBD</div>";
        let sales = parse(html);
        assert_eq!(sales.len(), 2);
        assert_eq!(sales[0].season, "winter");
        assert_eq!(sales[0].starts, at(2026, 12, 17));
        assert_eq!(sales[0].ends, at(2027, 1, 4));
        assert_eq!(sales[1].season, "spring");
        // 2026-12-17 18:00 UTC (10 AM PST / 21:00 Riyadh)
        assert_eq!(at(2026, 12, 17), 1797530400);
        // الربيع والصيف وقت التوقيت الصيفي الأمريكي: 17:00 UTC (8 بالليل عندنا)
        assert_eq!(at(2027, 3, 18).rem_euclid(86400), 17 * 3600);
        assert_eq!(at(2027, 6, 24).rem_euclid(86400), 17 * 3600);
        // حدود التوقيت الصيفي 2027: يبدأ 14 مارس ويخلص 7 نوفمبر
        assert_eq!(at(2027, 3, 13).rem_euclid(86400), 18 * 3600);
        assert_eq!(at(2027, 3, 14).rem_euclid(86400), 17 * 3600);
        assert_eq!(at(2027, 11, 6).rem_euclid(86400), 17 * 3600);
        assert_eq!(at(2027, 11, 7).rem_euclid(86400), 18 * 3600);
    }

    #[test]
    fn finds_the_active_or_next_sale() {
        let sales = known();
        let (s, active) = next(&sales, at(2026, 11, 20)).unwrap();
        assert_eq!((s.season.as_str(), active), ("winter", false));
        let (s, active) = next(&sales, at(2026, 12, 25)).unwrap();
        assert_eq!((s.season.as_str(), active), ("winter", true));
        let (s, active) = next(&sales, at(2027, 2, 1)).unwrap();
        assert_eq!((s.season.as_str(), active), ("spring", false));
    }

    #[test]
    #[ignore = "reads a saved copy of the real page (STEAM_EVENTS_HTML)"]
    fn reads_the_real_page() {
        let path = std::env::var("STEAM_EVENTS_HTML").unwrap();
        let sales = parse(&std::fs::read_to_string(path).unwrap());
        println!("{sales:?}");
        assert!(sales.iter().any(|s| s.season == "winter"));
    }
}
