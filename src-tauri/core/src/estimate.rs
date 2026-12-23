//! التوقع قبل التشغيل: من متطلبات اللعبة في Steam وجدول قوة الكروت (`data/gpus.json`).
//!
//! الفكرة: الكرت «الموصى فيه» في Steam عادة مكتوب عشان قريب 60 فريم على 1080p.
//! فإذا كرت المستخدم أقوى منه بـ X مرة، الفريمات تقريباً 60 × X.
//! هذا تقدير خشن (ثقة low)، والقياس وأنت تلعب يصححه بعدين.

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

static GPUS_JSON: &str = include_str!("../../../data/gpus.json");
const FILE: &str = "requirements.json";
const REFRESH: u64 = 90 * 86_400;
/// كرت متوسط اللي يجيب 60 على 1080p يجيب قريب 70% منها على 1440p.
const FACTOR_1440: f64 = 0.7;
/// تصحيح من المقارنة بالقياسات (2026-11-15): متطلبات Steam محافظة، والتوقع بدون تصحيح طلع أقل من
/// الحقيقة. نسبة (القياس ÷ منتصف التوقع) في 6 ألعاب فيها قياس على 1440p: Lies of P 1.5، Dead Space 1.43،
/// Dead Island 2 2.36، Cyberpunk 1.31، Crimson Desert 1.23، RE4 0.8 (مع Ray Tracing). الوسيط قريب 1.35.
/// هذا الرقم الافتراضي بس: لما يصير عندنا 3 ألعاب أو أكثر انقاست على جهاز المستخدم والكرت فيها
/// هو الحد، نتعلم التصحيح منها (`learned`).
const CALIBRATION: f64 = 1.35;
/// أقل عدد ألعاب مقاسة عشان نثق بالتصحيح المتعلم.
const MIN_SAMPLES: usize = 3;
const LABELS: [&str; 8] = [
    "directx:", "storage:", "network:", "sound card:", "additional notes:", "vr support:", "memory:", "os:",
];

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub vendor: String,
    pub perf1440: Option<f64>,
    pub perf1080: Option<f64>,
    #[serde(default)]
    pub estimated: bool,
}

#[derive(Deserialize)]
struct Table {
    gpus: Vec<Gpu>,
}

pub fn gpus() -> Vec<Gpu> {
    serde_json::from_str::<Table>(GPUS_JSON).map(|t| t.gpus).unwrap_or_default()
}

/// كم نضرب التوقع الخام. يا الافتراضي (1.35) يا متعلم من قياسات الجهاز.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calibration {
    pub factor: f64,
    /// عدد الألعاب المقاسة اللي تعلمنا منها. صفر = الرقم الافتراضي.
    pub samples: usize,
}

impl Default for Calibration {
    fn default() -> Self {
        Calibration { factor: CALIBRATION, samples: 0 }
    }
}

impl Calibration {
    /// بدون تصحيح، عشان نقارن القياس بالتوقع الخام.
    const RAW: Calibration = Calibration { factor: 1.0, samples: 0 };
}

/// التصحيح من نسب (القياس ÷ التوقع الخام). الوسيط عشان لعبة شاذة وحدة ما تخرب الكل.
/// أقل من 3 ألعاب = الرقم الافتراضي.
pub fn calibration_from(ratios: &[f64]) -> Calibration {
    let mut r: Vec<f64> = ratios.iter().copied().filter(|v| v.is_finite() && *v > 0.2 && *v < 5.0).collect();
    if r.len() < MIN_SAMPLES {
        return Calibration::default();
    }
    r.sort_by(f64::total_cmp);
    let mid = r.len() / 2;
    let median = if r.len() % 2 == 1 { r[mid] } else { (r[mid - 1] + r[mid]) / 2.0 };
    Calibration { factor: (median * 100.0).round() / 100.0, samples: r.len() }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    /// "recommended" | "minimum"
    pub level: String,
    /// سطر كرت الشاشة مثل ما في Steam.
    pub requirement: String,
    pub matched_gpu: String,
    pub user_gpu: String,
    /// مدى الفريمات المتوقع على 1440p و 1080p.
    pub fps1440: [u32; 2],
    pub fps1080: [u32; 2],
    pub basis: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Entry {
    fetched_at: u64,
    minimum: String,
    recommended: String,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// يشيل وسوم HTML ويوحّد المسافات.
fn strip_html(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// نص سطر كرت الشاشة («Graphics: ...») من المتطلبات.
pub fn graphics_line(requirements: &str) -> Option<String> {
    let lower = requirements.to_lowercase();
    let start = ["graphics:", "video card:", "video:", "gpu:"]
        .iter()
        .find_map(|label| lower.find(label).map(|i| i + label.len()))?;
    let rest = &lower[start..];
    let end = LABELS.iter().filter_map(|l| rest.find(l)).min().unwrap_or(rest.len());
    // نرجع النص الأصلي (بحروفه) لنفس المدى.
    let original: String = requirements.chars().skip(lower[..start].chars().count()).take(rest[..end].chars().count()).collect();
    let line = original.trim().to_string();
    (!line.is_empty()).then_some(line)
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .replace(['／', '/', ',', '(', ')'], " ")
        .replace("geforce", " ")
        .replace("radeon", " ")
        .replace("nvidia", " ")
        .replace("amd", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// الكروت المذكورة في السطر، بالترتيب. أطول اسم يغلب (عشان «RTX 3060 Ti» ما تنقرا «RTX 3060»).
pub fn match_gpus<'a>(line: &str, table: &'a [Gpu]) -> Vec<&'a Gpu> {
    let text = format!(" {} ", normalize(line));
    let mut candidates: Vec<(String, &Gpu)> = table
        .iter()
        .flat_map(|g| g.aliases.iter().chain(std::iter::once(&g.name)).map(move |a| (normalize(a), g)))
        .filter(|(a, _)| !a.is_empty())
        .collect();
    candidates.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
    let mut taken = vec![false; text.len()];
    let mut found: Vec<(usize, &Gpu)> = Vec::new();
    for (alias, gpu) in candidates {
        let pattern = format!(" {alias} ");
        let mut from = 0;
        while let Some(pos) = text[from..].find(&pattern) {
            let start = from + pos + 1;
            let end = start + alias.len();
            if !taken[start..end].iter().any(|t| *t) {
                taken[start..end].iter_mut().for_each(|t| *t = true);
                found.push((start, gpu));
            }
            from = start;
        }
    }
    found.sort_by_key(|(pos, _)| *pos);
    let mut out: Vec<&Gpu> = Vec::new();
    for (_, gpu) in found {
        if !out.iter().any(|g| g.name == gpu.name) {
            out.push(gpu);
        }
    }
    out
}

fn find_user_gpu<'a>(user: &str, table: &'a [Gpu]) -> Option<&'a Gpu> {
    let wanted = normalize(user);
    table.iter().find(|g| normalize(&g.name) == wanted).or_else(|| match_gpus(user, table).into_iter().next())
}

fn range(center: f64) -> [u32; 2] {
    [(center * 0.8).round() as u32, (center * 1.2).round() as u32]
}

/// التوقع من نص متطلبات واحد. دالة صافية.
pub fn estimate_from(
    level: &str,
    requirements: &str,
    user_gpu: &str,
    url: &str,
    table: &[Gpu],
    calibration: Calibration,
) -> Option<Estimate> {
    let line = graphics_line(requirements)?;
    let mentioned = match_gpus(&line, table);
    let user = find_user_gpu(user_gpu, table)?;
    // نفضّل كرت من نفس شركة كرت المستخدم، لأن المقارنة بينهم أدق.
    let rec = mentioned
        .iter()
        .find(|g| g.vendor == user.vendor && g.perf1080.is_some())
        .or_else(|| mentioned.iter().find(|g| g.perf1080.is_some()))?;
    let (u1080, r1080) = (user.perf1080?, rec.perf1080?);
    let (u1440, r1440) = (user.perf1440.unwrap_or(u1080), rec.perf1440.unwrap_or(r1080));
    let fps1080 = 60.0 * calibration.factor * u1080 / r1080;
    let fps1440 = 60.0 * calibration.factor * FACTOR_1440 * u1440 / r1440;
    let correction = if calibration.samples > 0 {
        crate::trf!(
            "ومضروب في {:.2}: هذا التصحيح متعلم من {} ألعاب انقاست على جهازك والكرت فيها هو الحد", "multiplied by {:.2}, a correction learned from {} games measured on your PC where the GPU was the limit",
            calibration.factor, calibration.samples
        )
    } else {
        crate::util::tr("ومضروب في 1.35 لأن متطلبات Steam طلعت محافظة مقارنة بالقياسات (يتعدل لحاله لما ينقاس 3 ألعاب على جهازك والكرت فيها هو الحد)", "multiplied by 1.35 because Steam requirements turned out conservative compared with measurements (it adjusts itself once 3 games where the GPU is the limit are measured on your PC)").into()
    };
    let target = if level == "minimum" { crate::util::tr("أقل شي يشغّلها (غالباً 30–60 فريم على إعدادات منخفضة)", "the minimum to run it (usually 30–60 fps on low settings)") } else { crate::util::tr("قريب 60 فريم على 1080p", "about 60 fps at 1080p") };
    let estimated = if rec.estimated { crate::util::tr(" قوة الكرت المطلوب في الجدول محسوبة مو مقاسة مباشرة.", " The required GPU's strength in the table is calculated, not directly measured.") } else { "" };
    Some(Estimate {
        level: level.into(),
        requirement: line,
        matched_gpu: rec.name.clone(),
        user_gpu: user.name.clone(),
        fps1440: range(fps1440),
        fps1080: range(fps1080),
        basis: crate::trf!(
            "Steam يطلب {} عشان {target}. كرتك أقوى منه {:.1} مرة على 1440p حسب جدول قوة الكروت، {correction}. تقدير خشن بثقة low، والقياس وأنت تلعب يصححه.{estimated}", "Steam asks for {} for {target}. Your GPU is {:.1}x stronger at 1440p according to the GPU table, {correction}. A rough low-confidence estimate; measuring while you play corrects it.{estimated}",
            rec.name,
            u1440 / r1440
        ),
        url: url.into(),
    })
}

/// متطلبات اللعبة من Steam (مع كاش 90 يوم).
fn requirements(http: &dyn Http, app_id: &str) -> Result<Entry, String> {
    let mut store: BTreeMap<String, Entry> = util::read_json(FILE).unwrap_or_default();
    if let Some(entry) = store.get(app_id).filter(|e| now().saturating_sub(e.fetched_at) < REFRESH) {
        return Ok(entry.clone());
    }
    let url = format!("https://store.steampowered.com/api/appdetails?appids={app_id}&cc=us&l=english");
    let body = http.get(&url, &[("User-Agent", "MESH-Launcher/0.1")])?;
    let json: serde_json::Value = serde_json::from_str(&body).map_err(|_| crate::util::tr("رد Steam مو مفهوم", "Unreadable reply from Steam").to_string())?;
    let req = &json[app_id]["data"]["pc_requirements"];
    let entry = Entry {
        fetched_at: now(),
        minimum: strip_html(req["minimum"].as_str().unwrap_or("")),
        recommended: strip_html(req["recommended"].as_str().unwrap_or("")),
    };
    store.insert(app_id.into(), entry.clone());
    let _ = util::write_json(FILE, &store);
    Ok(entry)
}

/// يجيب متطلبات اللعبة من Steam ويحسب التوقع.
/// None إذا اللعبة مو من Steam، أو ما فيها كرت نعرفه، أو كرت المستخدم مو في الجدول.
pub fn for_steam_game(http: &dyn Http, app_id: &str, user_gpu: &str, calibration: Calibration) -> Result<Option<Estimate>, String> {
    let entry = requirements(http, app_id)?;
    let url = format!("https://store.steampowered.com/app/{app_id}");
    let table = gpus();
    Ok(estimate_from("recommended", &entry.recommended, user_gpu, &url, &table, calibration)
        .or_else(|| estimate_from("minimum", &entry.minimum, user_gpu, &url, &table, calibration)))
}

/// التعلم: يقارن كل لعبة Steam انقاست والكرت فيها هو الحد بتوقعها الخام، ويطلع التصحيح.
/// الألعاب اللي المعالج أو قفل الفريمات هو حدها ما تنفع، لأن رقمها ما يقول شي عن قوة الكرت.
pub fn learned(http: &dyn Http, games: &[crate::game::Game], user_gpu: &str, height: u32) -> Calibration {
    let sessions = crate::measure::all_sessions();
    let mut ratios = Vec::new();
    for game in games.iter().filter(|g| g.platform == "steam") {
        let Some(session) = sessions.get(&game.id).and_then(|list| list.iter().rev().find(|s| s.limit == "gpu")) else {
            continue;
        };
        let Ok(Some(raw)) = for_steam_game(http, &game.platform_id, user_gpu, Calibration::RAW) else {
            continue;
        };
        let fps = if height >= 1440 { raw.fps1440 } else { raw.fps1080 };
        let center = (fps[0] + fps[1]) as f64 / 2.0;
        if center > 0.0 {
            ratios.push(session.fps_avg / center);
        }
    }
    calibration_from(&ratios)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// نص متطلبات Lies of P الحقيقي من Steam (2026-11-15).
    const LIES_OF_P: &str = "Recommended: Requires a 64-bit processor and operating system OS: Windows 10 64bit Processor: AMD Ryzen 3 1200／Intel Core i3-6300 Memory: 16 GB RAM Graphics: AMD Radeon RX 6500 XT 4GB / NVIDIA GeForce GTX 1660 6GB DirectX: Version 12 Storage: 50 GB available space";

    #[test]
    fn reads_the_graphics_line() {
        assert_eq!(
            graphics_line(LIES_OF_P).as_deref(),
            Some("AMD Radeon RX 6500 XT 4GB / NVIDIA GeForce GTX 1660 6GB")
        );
        assert_eq!(graphics_line("no gpu here"), None);
    }

    #[test]
    fn matches_cards_and_prefers_the_longest_name() {
        let table = gpus();
        let names = |line: &str| match_gpus(line, &table).iter().map(|g| g.name.clone()).collect::<Vec<_>>();
        assert_eq!(names("AMD Radeon RX 6500 XT 4GB / NVIDIA GeForce GTX 1660 6GB"), ["AMD Radeon RX 6500 XT", "NVIDIA GeForce GTX 1660"]);
        assert_eq!(names("NVIDIA GeForce RTX 3060 Ti or better"), ["NVIDIA GeForce RTX 3060 Ti"]);
        assert_eq!(names("GTX 1660 Super"), ["NVIDIA GeForce GTX 1660 SUPER"]);
    }

    #[test]
    fn estimates_lies_of_p_on_a_5080() {
        let table = gpus();
        let e = estimate_from("recommended", LIES_OF_P, "NVIDIA GeForce RTX 5080", "u", &table, Calibration::default()).unwrap();
        assert_eq!(e.matched_gpu, "NVIDIA GeForce GTX 1660", "same vendor as the user's card wins");
        // القياس الحقيقي على 4080 كان 230 على 1440p. التوقع لازم يكون في نفس المنطقة.
        assert!(e.fps1440[0] <= 230 && e.fps1440[1] >= 230, "{:?}", e.fps1440);
        assert!(e.fps1080[0] > e.fps1440[0]);
    }

    #[test]
    fn every_table_row_has_a_name_and_vendor() {
        let table = gpus();
        assert!(table.len() >= 100);
        assert!(table.iter().all(|g| !g.name.is_empty() && ["nvidia", "amd", "intel"].contains(&g.vendor.as_str())));
    }

    #[test]
    fn calibration_is_learned_from_three_or_more_games() {
        assert_eq!(calibration_from(&[1.5, 1.2]), Calibration::default(), "two games are not enough");
        let c = calibration_from(&[1.1, 1.6, 1.2, 9.0]);
        assert_eq!(c.samples, 3, "absurd ratios are dropped");
        assert_eq!(c.factor, 1.2);
        let table = gpus();
        let base = estimate_from("recommended", LIES_OF_P, "NVIDIA GeForce RTX 5080", "u", &table, Calibration::default()).unwrap();
        let learned = estimate_from("recommended", LIES_OF_P, "NVIDIA GeForce RTX 5080", "u", &table, c).unwrap();
        assert!(learned.fps1440[1] < base.fps1440[1]);
        assert!(learned.basis.contains("3 ألعاب"), "{}", learned.basis);
    }
}
