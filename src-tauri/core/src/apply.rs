//! تطبيق الإعدادات على ملف اللعبة نفسه، بطريقة شاملة لأغلب المحركات.
//!
//! كل محرك يحفظ إعداداته بشكل غير (Unreal: `sg.ShadowQuality=3`، RE Engine: `ShadowQuality=HIGHEST`،
//! Remedy: `"m_eShadowDetailQuality": 2` في JSON)، بس **المعنى** واحد. فبدل كود لكل محرك:
//! 1. **نلقى الملف:** مكان تعلمناه من جلسة لعب سابقة، أو من PCGamingWiki، أو مكان Unreal المعروف،
//!    أو ملف إعدادات في مجلد اللعبة.
//! 2. **نقراه:** ini (`مفتاح=قيمة`) أو JSON (حقول مباشرة أو `{"name": ..., "value": ...}`).
//! 3. **نفهمه بقاموس:** اسم المفتاح يقول وش هو (ظلال، خامات، انعكاسات...) ووش ياخذ (الكرت أو المعالج)،
//!    والقيمة على سلم نعرفه (0–4، أو Low إلى Ultra، أو LOW إلى HIGHEST). اللي ما نفهمه ما نلمسه.
//! 4. **نتأكد بعد اللعب:** إذا اللعبة رجعت القيم أو تجاهلتها، نرجّع ملفك الأصلي لحاله ونتذكر.
//!
//! الأمان: نغير بس مفاتيح موجودة، ناخذ نسخة من الأصل قبل أول تعديل (وما نكتب فوقها، فـ «رجّع إعداداتي»
//! يرجع لإعداداتك أنت)، وما نطبق واللعبة شغالة لأنها تكتب فوق ملفها لما تنقفل.

use crate::game::Game;
use crate::measure::Session;
use crate::util;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const LOCATIONS: &str = "config-locations.json";
const APPLIED: &str = "applied-settings.json";
/// أقل عدد إعدادات مفهومة عشان نعتبر الملف ملف إعدادات رسم.
const MIN_SCORE: usize = 3;
/// أكبر ملف نقراه. ملفات الإعدادات صغيرة، والكبير غالباً حفظ أو بيانات.
const MAX_FILE: u64 = 512 * 1024;

// ───────────────────────────── القاموس ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cost {
    /// ياخذ من الكرت بس.
    Gpu,
    /// ياخذ من ذاكرة الكرت، مو من وقته.
    Vram,
    /// ياخذ من المعالج بس.
    Cpu,
    /// ياخذ من الاثنين.
    Both,
}

/// اسم المعنى بالإنجليزي.
fn label_en(ar: &str) -> &'static str {
    match ar {
        "تتبع الأشعة" => "Ray tracing",
        "الإضاءة العامة" => "Global illumination",
        "الظلال" => "Shadows",
        "الانعكاسات" => "Reflections",
        "الإضاءة الحجمية والضباب" => "Volumetric lighting and fog",
        "الإطباق المحيطي (AO)" => "Ambient occlusion",
        "مؤثرات ما بعد المعالجة" => "Post-processing",
        "المؤثرات" => "Effects",
        "التظليل" => "Shading",
        "النباتات" => "Foliage",
        "مسافة الرؤية والتفاصيل" => "View distance and detail",
        "الشفافية" => "Transparency",
        "تنعيم الحواف" => "Anti-aliasing",
        "الخامات" => "Textures",
        _ => "Setting",
    }
}

/// المعاني بترتيب ثقلها على الكرت (الأثقل أول). الكلمات تنقارن مع اسم المفتاح بحروف صغيرة.
const CATEGORIES: [(&str, &[&str], Cost); 14] = [
    ("تتبع الأشعة", &["raytrac", "pathtrac", "m_ert", "m_ept", "rtquality", "ptquality", "rtgi", "rtreflection"], Cost::Gpu),
    ("الإضاءة العامة", &["globalillumination", "giquality", "m_egi", "lumen"], Cost::Gpu),
    ("الظلال", &["shadow"], Cost::Both),
    ("الانعكاسات", &["reflection", "ssr"], Cost::Gpu),
    ("الإضاءة الحجمية والضباب", &["volumetric", "volumelight", "fog", "cloud"], Cost::Gpu),
    ("الإطباق المحيطي (AO)", &["ambientocclusion", "ssao", "aosetting", "aoquality", "hbao"], Cost::Gpu),
    ("مؤثرات ما بعد المعالجة", &["postprocess"], Cost::Gpu),
    ("المؤثرات", &["effect", "particle"], Cost::Both),
    ("التظليل", &["shading"], Cost::Gpu),
    ("النباتات", &["foliage", "grass", "vegetation"], Cost::Both),
    ("مسافة الرؤية والتفاصيل", &["viewdistance", "drawdistance", "lod", "meshquality", "geometry", "objectdetail"], Cost::Cpu),
    ("الشفافية", &["transparen"], Cost::Gpu),
    ("تنعيم الحواف", &["antialias"], Cost::Gpu),
    ("الخامات", &["texture"], Cost::Vram),
];

/// كلمات تعني إن المفتاح مو إعداد رسم (صوت، تحكم، شاشة...) حتى لو فيه كلمة من القاموس.
const NOT_GRAPHICS: [&str; 24] = [
    "audio", "sound", "music", "voice", "sfx", "brightness", "gamma", "fov", "sensitivity", "subtitle",
    "language", "hdr", "nits", "mouse", "keybind", "input", "controller", "camera", "colorblind", "debug",
    "version", "benchmark", "bias", "filtering",
];

/// سلالم القيم بالكلمات، من الأخف للأثقل. نختار السلم اللي يطابق أكثر كلمات في الملف نفسه.
const WORD_LADDERS: [&[&str]; 6] = [
    &["low", "middle", "high", "highest"],
    &["low", "medium", "high", "ultra"],
    &["low", "medium", "high", "veryhigh", "ultra"],
    &["low", "medium", "high", "epic", "cinematic"],
    &["verylow", "low", "medium", "high", "veryhigh"],
    &["low", "medium", "high", "max"],
];

fn category(key: &str) -> Option<(&'static str, Cost)> {
    // «RecShadowQuality» وأمثالها: الدرجة اللي اللعبة نفسها تنصح فيها، مو إعداد. تغييرها ما يغير شي.
    if key.starts_with("Rec") && key[3..].starts_with(|c: char| c.is_ascii_uppercase()) {
        return None;
    }
    let k = key.to_lowercase();
    if k.contains("recommend") {
        return None;
    }
    // «volume» صوت إلا إذا كان إضاءة حجمية.
    if k.contains("volume") && !k.contains("volumetric") && !k.contains("volumelight") {
        return None;
    }
    if NOT_GRAPHICS.iter().any(|w| k.contains(w)) {
        return None;
    }
    CATEGORIES.iter().find(|(_, words, _)| words.iter().any(|w| k.contains(w))).map(|(label, _, cost)| (*label, *cost))
}

/// مفتاح رقمه سلم جودة (مو رقم ثاني مثل الدقة أو الحجم).
fn numeric_ladder_key(key: &str) -> bool {
    let k = key.to_lowercase();
    k.starts_with("sg.") || ["quality", "detail", "resolution", "setting", "level"].iter().any(|w| k.contains(w))
}

fn is_frame_limit(key: &str) -> bool {
    let k = key.to_lowercase();
    (k.contains("framerate") || k.contains("fps"))
        && ["limit", "cap", "max"].iter().any(|w| k.contains(w))
        && !["dlss", "fsr", "xess", "fg", "lobby", "menu", "background", "inactive"].iter().any(|w| k.contains(w))
}

// ───────────────────────────── قراءة الملف ─────────────────────────────

#[derive(Clone, Debug, PartialEq)]
enum Loc {
    /// رقم السطر في ملف ini.
    Line(usize),
    /// مسار القيمة في JSON.
    Json(Vec<String>),
}

#[derive(Clone, Debug)]
struct Entry {
    loc: Loc,
    key: String,
    value: String,
}

fn is_json(text: &str) -> bool {
    text.trim_start().starts_with('{')
}

fn read_entries(text: &str) -> Vec<Entry> {
    if is_json(text) {
        let mut out = Vec::new();
        if let Ok(value) = serde_json::from_str::<Value>(text) {
            walk_json(&value, &mut Vec::new(), &mut out);
        }
        return out;
    }
    text.lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let line = line.trim();
            if line.starts_with(['[', ';', '#']) {
                return None;
            }
            let (k, v) = split_line(line)?;
            Some(Entry { loc: Loc::Line(i), key: k.trim().to_string(), value: ini_value(v).trim_matches('"').to_string() })
        })
        .collect()
}

/// `مفتاح=قيمة`، أو `مفتاح قيمة` بدون = (Frostbite: `GstRender.ShadowQuality 3`، وألعاب Source).
fn split_line(line: &str) -> Option<(&str, &str)> {
    if let Some(pair) = line.split_once('=') {
        return Some(pair);
    }
    let trimmed = line.trim_start();
    let key_len = trimmed.find(char::is_whitespace)?;
    if !trimmed[..key_len].chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_')) {
        return None;
    }
    // المسافة تروح مع القيمة عشان الكتابة تحافظ عليها.
    let (key, rest) = line.split_at(line.len() - trimmed.len() + key_len);
    // قيمة وحدة بس، مو جملة.
    let value = ini_value(rest);
    (!value.is_empty() && !value.contains(char::is_whitespace)).then_some((key, rest))
}

/// القيمة بدون تعليق جنبها (`VSYNC=1   // 0 : no vsync`).
fn ini_value(raw: &str) -> &str {
    let cut = [raw.find("//"), raw.find(" ;"), raw.find("	;")].into_iter().flatten().min().unwrap_or(raw.len());
    raw[..cut].trim()
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn walk_json(value: &Value, path: &mut Vec<String>, out: &mut Vec<Entry>) {
    match value {
        Value::Object(map) => {
            // نمط {"name": "ShadowQuality", "value": "High"} (مثل Cyberpunk).
            if let (Some(Value::String(name)), Some(v)) = (map.get("name"), map.get("value"))
                && let Some(s) = scalar(v) {
                    let mut p = path.clone();
                    p.push("value".into());
                    out.push(Entry { loc: Loc::Json(p), key: name.clone(), value: s });
                }
            for (k, v) in map {
                path.push(k.clone());
                match scalar(v) {
                    Some(s) if k != "value" && k != "name" => {
                        out.push(Entry { loc: Loc::Json(path.clone()), key: k.clone(), value: s })
                    }
                    _ => walk_json(v, path, out),
                }
                path.pop();
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                path.push(i.to_string());
                walk_json(v, path, out);
                path.pop();
            }
        }
        _ => {}
    }
}

// ───────────────────────────── السلالم ─────────────────────────────

/// إعداد رسم فهمناه: وش هو، ووين قيمته على السلم.
#[derive(Clone, Debug)]
struct Known {
    entry: Entry,
    label: &'static str,
    cost: Cost,
    /// قيم السلم بنفس كتابة الملف (حروف كبيرة أو صغيرة).
    ladder: Vec<String>,
    index: usize,
    /// أعلى درجة نرفع لها (بدون «سينمائي» حق Unreal، ولا فوق أعلى رقم شفناه في الملف).
    top: usize,
}

fn same_case(word: &str, like: &str) -> String {
    if like.chars().all(|c| !c.is_lowercase()) {
        word.to_uppercase()
    } else if like.chars().next().is_some_and(|c| c.is_uppercase()) {
        let mut w = word.to_string();
        // VeryHigh: نكبّر بداية كل كلمة معروفة.
        w = w.replace("very", "Very").replace("high", "High").replace("low", "Low");
        let mut chars = w.chars();
        chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
    } else {
        word.to_string()
    }
}

fn understand(entries: &[Entry]) -> Vec<Known> {
    // السلم بالكلمات: اللي يطابق أكثر قيم في الملف نفسه.
    let words: Vec<String> = entries.iter().map(|e| e.value.to_lowercase()).collect();
    let ladder = WORD_LADDERS
        .iter()
        .max_by_key(|l| l.iter().filter(|w| words.iter().any(|v| v == *w)).count())
        .copied()
        .unwrap_or(WORD_LADDERS[0]);
    // أعلى رقم في مفاتيح الجودة الرقمية: ما نرفع فوقه لأنا ما نعرف إذا اللعبة تقبل أكثر.
    let numeric_top = entries
        .iter()
        .filter(|e| category(&e.key).is_some() && numeric_ladder_key(&e.key))
        .filter_map(|e| e.value.parse::<usize>().ok())
        .filter(|n| *n <= 5)
        .max()
        .unwrap_or(0);

    entries
        .iter()
        .filter_map(|e| {
            let (label, cost) = category(&e.key)?;
            let lower = e.value.to_lowercase();
            if let Some(index) = ladder.iter().position(|w| *w == lower) {
                let top = ladder.len() - 1 - usize::from(ladder.last() == Some(&"cinematic"));
                return Some(Known {
                    entry: e.clone(),
                    label,
                    cost,
                    ladder: ladder.iter().map(|w| same_case(w, &e.value)).collect(),
                    index,
                    top,
                });
            }
            let n = e.value.parse::<usize>().ok().filter(|n| *n <= 5)?;
            // Unreal سلمه معروف (0–4)، و 4 = سينمائي للتصوير مو للعب. غيره نعرف السلم من أعلى رقم في الملف.
            let (last, top) = if e.key.to_lowercase().starts_with("sg.") {
                (4, 3)
            } else if numeric_ladder_key(&e.key) && numeric_top >= 2 {
                (numeric_top.max(n), numeric_top)
            } else {
                return None;
            };
            Some(Known {
                entry: e.clone(),
                label,
                cost,
                ladder: (0..=last).map(|i| i.to_string()).collect(),
                index: n,
                top,
            })
        })
        .collect()
}

/// كم إعداد رسم نفهم في ملف (للفحص والأمثلة).
pub fn understood(path: &Path) -> usize {
    read_small(path).map(|t| score(&t)).unwrap_or(0)
}

/// كم إعداد رسم نفهم في هالنص. نستخدمه عشان نعرف إذا الملف ملف إعدادات.
fn score(text: &str) -> usize {
    understand(&read_entries(text)).len()
}

// ───────────────────────────── القرار ─────────────────────────────

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// اسم المفتاح في الملف.
    pub key: String,
    /// اسمه بلغة المستخدم.
    pub label: String,
    /// القيمة في الملف قبل وبعد (اللي تنكتب).
    pub from: String,
    pub to: String,
    /// نفس القيم بكلام يفهمه المستخدم («منخفض» بدل 0).
    #[serde(default)]
    pub from_name: String,
    #[serde(default)]
    pub to_name: String,
}

/// اسم درجة بلغة المستخدم. `ladder`: كل قيم السلم في الملف، عشان الأرقام تتسمى حسب طول السلم.
pub fn level_name(key: &str, value: &str, ladder: &[String]) -> String {
    let words: [(&str, &str, &str); 11] = [
        ("verylow", "منخفض جداً", "Very low"),
        ("lowest", "الأقل", "Lowest"),
        ("low", "منخفض", "Low"),
        ("medium", "متوسط", "Medium"),
        ("middle", "متوسط", "Medium"),
        ("high", "عالي", "High"),
        ("veryhigh", "عالي جداً", "Very high"),
        ("highest", "الأعلى", "Highest"),
        ("ultra", "ألترا", "Ultra"),
        ("epic", "ملحمي", "Epic"),
        ("cinematic", "سينمائي", "Cinematic"),
    ];
    let pick = |ar: &str, en: &str| crate::util::tr(ar, en).to_string();
    let lower = value.to_lowercase();
    if let Some((_, ar, en)) = words.iter().find(|(w, _, _)| *w == lower) {
        return pick(ar, en);
    }
    if lower == "max" {
        return pick("الأقصى", "Max");
    }
    let Ok(n) = value.parse::<usize>() else { return value.to_string() };
    // Unreal: 0 منخفض، 1 متوسط، 2 عالي، 3 ملحمي، 4 سينمائي. غيره حسب طول السلم.
    let names: &[(&str, &str)] = if key.to_lowercase().starts_with("sg.") {
        &[("منخفض", "Low"), ("متوسط", "Medium"), ("عالي", "High"), ("ملحمي", "Epic"), ("سينمائي", "Cinematic")]
    } else {
        match ladder.len() {
            3 => &[("منخفض", "Low"), ("متوسط", "Medium"), ("عالي", "High")],
            4 => &[("منخفض", "Low"), ("متوسط", "Medium"), ("عالي", "High"), ("ألترا", "Ultra")],
            5 => &[("منخفض", "Low"), ("متوسط", "Medium"), ("عالي", "High"), ("عالي جداً", "Very high"), ("ألترا", "Ultra")],
            _ => &[],
        }
    };
    names.get(n).map(|(ar, en)| pick(ar, en)).unwrap_or_else(|| value.to_string())
}

/// يقرر التغييرات من نص ملف الإعدادات وآخر قياس. دالة صافية.
/// `mode`: "quality" أو "performance" ("tested" تنعامل مثل الجودة).
/// توليد الفريمات (DLSS FG أو FSR FG): كم فريم يطلع على الشاشة لكل فريم حقيقي. None = مقفول.
/// PresentMon يقيس الفريمات الحقيقية بس، فاللي على شاشتك تقريباً القياس × هالرقم. دالة صافية.
fn frame_gen(entries: &[Entry]) -> Option<u32> {
    entries.iter().find_map(|e| {
        let key = e.key.to_lowercase();
        let value = e.value.to_lowercase();
        if !(key.contains("framegen") || key.contains("frame_gen") || key.contains("framegeneration")) {
            return None;
        }
        let off = ["off", "none", "disabled", "false", "0"];
        if off.contains(&value.trim()) || value.contains("mode=off") || value.contains("mode=none") || value.trim().is_empty() {
            return None;
        }
        // «NumFramesInterpolated=3» يعني 3 مولّدة + 1 حقيقي = 4×.
        if let Some(i) = value.find("numframesinterpolated=") {
            let n: u32 = value[i + 22..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()?;
            return Some(n + 1);
        }
        for m in [4, 3, 2] {
            if value.contains(&format!("x{m}")) {
                return Some(m);
            }
        }
        Some(2)
    })
}

pub fn plan_changes(text: &str, session: &Session, mode: &str, refresh: u32) -> (Vec<Change>, String) {
    let entries = read_entries(text);
    let known = understand(&entries);
    if known.is_empty() {
        return (Vec::new(), crate::util::tr("فتحت ملف الإعدادات بس ما فهمت فيه إعدادات رسم أقدر أغيرها بأمان.", "I opened the settings file but found no graphics settings I can change safely.").into());
    }
    let performance = mode == "performance";
    let fps = session.fps_avg.round();
    let step = |k: &Known, to: usize| Change {
        key: k.entry.key.clone(),
        label: crate::util::tr(k.label, label_en(k.label)).into(),
        from: k.entry.value.clone(),
        to: k.ladder[to].clone(),
        from_name: level_name(&k.entry.key, &k.entry.value, &k.ladder),
        to_name: level_name(&k.entry.key, &k.ladder[to], &k.ladder),
    };
    // أدنى درجة ننزل لها: الثانية من تحت (تحتها الشكل يخرب والفرق صغير).
    let floor = 1;
    // وضع الأداء: لو اللي يطلع على شاشتك (مع توليد الفريمات) فوق الهدف، ما ننزل شي.
    let target = if performance { refresh as f64 * 0.9 } else { 60.0 };
    let generated = frame_gen(&entries);
    if performance && session.limit != "cap" {
        let shown = session.fps_avg * generated.unwrap_or(1) as f64;
        if shown >= target {
            return (
                Vec::new(),
                match generated {
                    Some(m) => crate::trf!(
                        "اللعبة فيها توليد فريمات ({m}×): {fps} فريم حقيقي، يعني قريب {} على شاشتك، فوق الهدف ({}). ما يحتاج تنزّل شي.",
                        "Frame generation is on ({m}×): {fps} real fps, about {} on your screen, above the target ({}). Nothing needs lowering.",
                        shown.round(),
                        target.round()
                    ),
                    None => crate::trf!("الفريمات ({fps}) فوق الهدف ({}). ما يحتاج تنزّل شي.", "The frame rate ({fps}) is above the target ({}). Nothing needs lowering.", target.round()),
                },
            );
        }
    }

    match session.limit.as_str() {
        "cap" => {
            if session.fps_avg >= refresh as f64 * 0.95 {
                return (Vec::new(), crate::trf!("اللعبة توصل حد شاشتك ({refresh}) أصلاً، فما فيه شي يحتاج يتغير.", "The game already reaches your screen's limit ({refresh}), so nothing needs to change."));
            }
            let limit = entries.iter().find(|e| is_frame_limit(&e.key)).and_then(|e| {
                let n = e.value.parse::<f64>().ok()?;
                Some((e, n))
            });
            if let Some((e, n)) = limit.filter(|(_, n)| performance && *n > 0.0 && *n < refresh as f64 * 0.95) {
                let to = if e.value.contains('.') { format!("{refresh}.000000") } else { refresh.to_string() };
                let change = Change {
                    key: e.key.clone(),
                    label: crate::util::tr("حد الفريمات", "Frame limit").into(),
                    from: e.value.clone(),
                    from_name: format!("{}", n.round()),
                    to_name: refresh.to_string(),
                    to,
                };
                return (vec![change], crate::trf!("اللعبة مقفولة على {} من إعداداتها، وكرتك فاضي. نرفع الحد لحد شاشتك.", "The game is capped at {} in its settings and your GPU has headroom. Raising the cap to your screen's limit.", n.round()));
            }
            (Vec::new(), crate::trf!("الفريمات مقفولة على قريب {fps} (من اللعبة أو V-Sync). شيّك على حد الفريمات في إعدادات اللعبة.", "Frame rate is capped around {fps} (by the game or V-Sync). Check the frame limit in the game's settings."))
        }
        "cpu" if !performance => {
            let roomy = session.gpu_busy < 0.7;
            let changes: Vec<Change> = known
                .iter()
                .filter(|k| k.index < k.top && (k.cost == Cost::Vram || (roomy && k.cost == Cost::Gpu)))
                .map(|k| step(k, k.index + 1))
                .collect();
            let note = crate::trf!(
                "المعالج هو الحد ({fps} فريم) والكرت شغال {}% بس، فرفع رسوم الكرت ما ينقص الفريمات.", "The CPU is the limit ({fps} fps) and the GPU is only {}% busy, so raising GPU settings won't lower the frame rate.",
                (session.gpu_busy * 100.0).round()
            );
            if changes.is_empty() {
                return (Vec::new(), crate::trf!(
                    "المعالج هو الحد ({fps} فريم)، وإعدادات الكرت اللي ترتفع ببلاش على أعلى شي أصلاً. ما فيه شي يتغير.",
                    "The CPU is the limit ({fps} fps), and the GPU settings that cost nothing are already at their highest. Nothing to change."
                ));
            }
            (changes, note)
        }
        "cpu" => {
            let changes: Vec<Change> = known
                .iter()
                .filter(|k| k.index > floor && matches!(k.cost, Cost::Cpu | Cost::Both))
                .map(|k| step(k, k.index - 1))
                .collect();
            let note = crate::trf!(
                "المعالج هو الحد ({fps} فريم). تنزيل رسوم الكرت ما يفيد، فنخفف بس اللي ياخذ من المعالج (مسافة الرؤية والظلال والمؤثرات والنباتات). الفرق متوقع يكون صغير.", "The CPU is the limit ({fps} fps). Lowering GPU settings won't help, so only CPU-heavy settings are lowered (view distance, shadows, effects, foliage). Expect a small difference."
            );
            if changes.is_empty() {
                return (Vec::new(), crate::trf!(
                    "المعالج هو الحد ({fps} فريم)، وكل اللي يخفف عن المعالج على أقل شي أصلاً. ما فيه شي يتغير.",
                    "The CPU is the limit ({fps} fps), and everything that eases the CPU is already at its lowest. Nothing to change."
                ));
            }
            (changes, note)
        }
        _ => {
            if session.fps_avg >= target {
                return (
                    Vec::new(),
                    crate::trf!("الكرت هو الحد بس الفريمات ({fps}) فوق الهدف ({}). ما يحتاج تنزّل شي.", "The GPU is the limit, but the frame rate ({fps}) is above the target ({}). Nothing needs lowering.", target.round()),
                );
            }
            let gain = target / session.fps_avg;
            let count = if gain < 1.15 { 2 } else if gain < 1.35 { 4 } else { usize::MAX };
            // الترتيب حسب القاموس (الأثقل أول).
            let mut heavy: Vec<&Known> =
                known.iter().filter(|k| k.index > floor && matches!(k.cost, Cost::Gpu | Cost::Both)).collect();
            heavy.sort_by_key(|k| CATEGORIES.iter().position(|(l, _, _)| *l == k.label));
            let changes: Vec<Change> = heavy.into_iter().take(count).map(|k| step(k, k.index - 1)).collect();
            if changes.is_empty() {
                return (Vec::new(), crate::trf!(
                    "الكرت هو الحد ({fps} فريم)، والإعدادات الثقيلة على أقل شي أصلاً. جرّب DLSS أو تقليل الدقة من داخل اللعبة.",
                    "The GPU is the limit ({fps} fps), and the heavy settings are already at their lowest. Try DLSS or a lower resolution in the game."
                ));
            }
            let note = crate::trf!(
                "الكرت هو الحد ({fps} فريم والهدف {}). ننزّل الأثقل خطوة وحدة، والخامات ما نلمسها لأنها من ذاكرة الكرت مو من وقته.", "The GPU is the limit ({fps} fps, target {}). Lowering the heaviest settings one step; textures stay because they use video memory, not GPU time.",
                target.round()
            );
            (changes, note)
        }
    }
}

// ───────────────────────────── الكتابة ─────────────────────────────

/// يكتب التغييرات في النص ويحافظ على كل شي ثاني (الترتيب ونهايات الأسطر وعلامات التنصيص).
pub fn rewrite(text: &str, changes: &[Change]) -> String {
    let entries = read_entries(text);
    let target = |e: &Entry| changes.iter().find(|c| c.key == e.key && c.from == e.value).map(|c| c.to.clone());
    if is_json(text) {
        let Ok(mut root) = serde_json::from_str::<Value>(text) else { return text.to_string() };
        for e in &entries {
            let (Some(to), Loc::Json(path)) = (target(e), &e.loc) else { continue };
            let mut node = &mut root;
            for step in path {
                node = match node {
                    Value::Object(map) => map.get_mut(step.as_str()).unwrap(),
                    Value::Array(items) => &mut items[step.parse::<usize>().unwrap()],
                    _ => unreachable!(),
                };
            }
            *node = match node {
                Value::Number(_) => to.parse::<i64>().map(Value::from).unwrap_or(Value::String(to)),
                _ => Value::String(to),
            };
        }
        let mut out = serde_json::to_string_pretty(&root).unwrap_or_else(|_| text.to_string());
        if text.contains("\r\n") {
            out = out.replace('\n', "\r\n");
        }
        if text.ends_with('\n') && !out.ends_with('\n') {
            out.push_str(if text.contains("\r\n") { "\r\n" } else { "\n" });
        }
        return out;
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    for e in &entries {
        let (Some(to), Loc::Line(i)) = (target(e), &e.loc) else { continue };
        // نبدل القيمة بس، والمسافات والتعليق اللي جنبها تظل.
        let line = lines[*i].clone();
        let Some((k, v)) = split_line(&line) else { continue };
        let sep = if line[k.len()..].starts_with('=') { "=" } else { "" };
        let value = ini_value(v);
        let start = v.find(value).unwrap_or(0);
        let bare = value.trim_matches('"');
        let new_value = value.replacen(bare, &to, 1);
        lines[*i] = format!("{k}{sep}{}{new_value}{}", &v[..start], &v[start + value.len()..]);
    }
    let mut out = lines.join(newline);
    if text.ends_with('\n') {
        out.push_str(newline);
    }
    out
}

// ───────────────────────────── وين الملف ─────────────────────────────

fn read_small(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    Some(text.trim_start_matches('\u{feff}').to_string())
}

fn config_like(path: &Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "ini" | "cfg" | "json" | "txt" | "conf" | "")
        && !path.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("default"))
}

/// أحسن ملف إعدادات في مجلد (لين عمق معين). `since`: الملفات اللي تعدلت بعد هالوقت بس.
fn best_in(dir: &Path, depth: usize, since: Option<SystemTime>) -> Option<(PathBuf, usize)> {
    let mut best: Option<(PathBuf, usize)> = None;
    let mut stack = vec![(dir.to_path_buf(), 0)];
    let mut seen = 0;
    while let Some((d, level)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            seen += 1;
            if seen > 20_000 {
                return best;
            }
            let path = e.path();
            if path.is_dir() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                let skip = ["cache", "shader", "logs", "crash", "temp", "packages", "microsoft", "nvidia", "google", "mozilla"];
                if level < depth && !skip.iter().any(|s| name.contains(s)) {
                    stack.push((path, level + 1));
                }
                continue;
            }
            if !config_like(&path) {
                continue;
            }
            if let Some(since) = since {
                let modified = e.metadata().and_then(|m| m.modified()).ok();
                if modified.is_none_or(|m| m < since) {
                    continue;
                }
            }
            let Some(text) = read_small(&path) else { continue };
            let s = score(&text);
            if s >= MIN_SCORE && best.as_ref().is_none_or(|(_, b)| s > *b) {
                best = Some((path, s));
            }
        }
    }
    best
}

/// أسماء مشروع Unreal من مجلد اللعبة: المجلد اللي فيه `Binaries\Win64\*-Shipping.exe`، واسم الملف قبل `-Win64`.
fn unreal_projects(install: &Path) -> Vec<String> {
    let mut names = Vec::new();
    let mut stack = vec![(install.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(dir.join("Binaries").join("Win64")) {
            for e in entries.flatten() {
                let file = e.file_name().to_string_lossy().to_string();
                if file.to_lowercase().ends_with("-shipping.exe") {
                    if let Some(name) = dir.file_name() {
                        names.push(name.to_string_lossy().to_string());
                    }
                    if let Some(prefix) = file.split('-').next() {
                        names.push(prefix.to_string());
                    }
                }
            }
        }
        if depth < 3
            && let Ok(entries) = std::fs::read_dir(&dir) {
                stack.extend(entries.flatten().filter(|e| e.path().is_dir()).map(|e| (e.path(), depth + 1)));
            }
    }
    names.dedup();
    names
}

/// مكان Unreal المعروف: `<root>\<Project>\Saved\Config\<Platform>\GameUserSettings.ini`.
pub fn find_unreal_config(install: &Path, roots: &[PathBuf]) -> Option<PathBuf> {
    for project in unreal_projects(install) {
        for root in roots {
            for platform in ["Windows", "WindowsNoEditor", "WinGDK"] {
                let path = root.join(&project).join("Saved").join("Config").join(platform).join("GameUserSettings.ini");
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

/// الأماكن اللي الألعاب تحفظ فيها إعداداتها.
fn user_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(local) = env_dir("LOCALAPPDATA") {
        roots.push(local.parent().map(|p| p.join("LocalLow")).unwrap_or_default());
        roots.push(local);
    }
    if let Some(roaming) = env_dir("APPDATA") {
        roots.push(roaming);
    }
    if let Some(home) = env_dir("USERPROFILE") {
        roots.push(home.join("Documents").join("My Games"));
        roots.push(home.join("Documents"));
        roots.push(home.join("Saved Games"));
    }
    roots.into_iter().filter(|r| r.is_dir()).collect()
}

fn squash(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// مجلد باسم اللعبة في الأماكن المعروفة (`HogwartsLegacy` لـ Hogwarts Legacy، `Dead Space (2023)` لـ Dead Space)،
/// وفيه ملف إعدادات رسم نفهمه.
pub fn by_name(name: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let wanted = squash(name);
    if wanted.len() < 4 {
        return None;
    }
    let mut best: Option<(PathBuf, usize)> = None;
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else { continue };
        for e in entries.flatten().filter(|e| e.path().is_dir()) {
            let dir = squash(&e.file_name().to_string_lossy());
            let matches = dir == wanted || (dir.len() >= 5 && (dir.contains(&wanted) || wanted.contains(&dir)));
            if !matches {
                continue;
            }
            if let Some((path, s)) = best_in(&e.path(), 5, None)
                && best.as_ref().is_none_or(|(_, b)| s > *b) {
                    best = Some((path, s));
                }
        }
    }
    best.map(|(p, _)| p)
}

/// مكان ملف إعدادات اللعبة، بالترتيب: اللي تعلمناه، PCGamingWiki، Unreal، مجلد اللعبة.
pub fn find_config(game: &Game) -> Option<PathBuf> {
    let learned: BTreeMap<String, String> = util::read_json(LOCATIONS).unwrap_or_default();
    if let Some(path) = learned.get(&game.id).map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(path);
    }
    if let Some(hint) = crate::pcgw::cached(&game.id).and_then(|f| f.config_path) {
        let path = PathBuf::from(crate::presets::expand(&hint, game));
        if path.is_file() && read_small(&path).is_some_and(|t| score(&t) >= MIN_SCORE) {
            return Some(path);
        }
        if path.is_dir()
            && let Some((found, _)) = best_in(&path, 3, None) {
                return Some(found);
            }
    }
    let install = PathBuf::from(game.install_path.as_deref()?);
    let roots = user_roots();
    if let Some(path) = find_unreal_config(&install, &roots) {
        return Some(path);
    }
    if let Some(path) = by_name(&game.name, &roots) {
        return Some(path);
    }
    best_in(&install, 2, None).map(|(p, _)| p)
}

/// بعد جلسة لعب: أي ملف إعدادات تعدل خلال الجلسة هو ملف اللعبة. نتذكره للمرات الجاية.
/// يدور بس إذا ما نعرف مكان الملف أصلاً.
pub fn learn_location(game: &Game, started: SystemTime) {
    if find_config(game).is_some() {
        return;
    }
    let since = started - std::time::Duration::from_secs(60);
    let mut roots = user_roots();
    if let Some(install) = game.install_path.as_deref() {
        roots.push(PathBuf::from(install));
    }
    let best = roots
        .iter()
        .filter_map(|r| best_in(r, 5, Some(since)))
        .max_by_key(|(_, s)| *s);
    if let Some((path, _)) = best {
        let mut learned: BTreeMap<String, String> = util::read_json(LOCATIONS).unwrap_or_default();
        learned.insert(game.id.clone(), path.to_string_lossy().to_string());
        let _ = util::write_json(LOCATIONS, &learned);
    }
}

// ───────────────────────────── التطبيق والتأكد ─────────────────────────────

/// سجل آخر تطبيق، عشان نتأكد بعد اللعب.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct Applied {
    file: String,
    changes: Vec<Change>,
    /// متوسط الفريمات قبل التطبيق.
    before_fps: f64,
    date: String,
    /// النتيجة بعد أول جلسة: نص يبين للمستخدم.
    #[serde(default)]
    result: Option<String>,
    /// اللعبة رفضت التعديل، فما نعرض التطبيق لها مرة ثانية.
    #[serde(default)]
    rejected: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// مسار ملف الإعدادات. None = ما لقيناه.
    pub file: Option<String>,
    pub changes: Vec<Change>,
    /// ليش هالتغييرات (أو ليش ما فيه تغيير).
    pub note: String,
    /// فيه نسخة من إعداداتك الأصلية نقدر نرجعها.
    pub backed_up: bool,
    /// وش صار بعد آخر تطبيق.
    pub result: Option<String>,
    /// يوم آخر تطبيق (YYYY-MM-DD)، عشان نعلّمه على رسم «الأداء جلسة بجلسة».
    pub applied_on: Option<String>,
}

fn backup_dir(game: &Game) -> Result<PathBuf, String> {
    let safe: String = game.id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    Ok(util::data_dir()?.join("backups").join(safe))
}

fn backup_file(game: &Game) -> Option<PathBuf> {
    let dir = backup_dir(game).ok()?;
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_none_or(|e| e != "path"))
}

fn running(game: &Game) -> bool {
    crate::measure::detect_running(std::slice::from_ref(game)).iter().any(|(g, _, _)| g.id == game.id)
}

/// الخطة لهاللعبة بدون ما نغير شي، ومعها يوم آخر تطبيق (لو اللعبة قبلته).
pub fn plan(game: &Game, mode: &str, refresh: u32) -> Plan {
    let applied: BTreeMap<String, Applied> = util::read_json(APPLIED).unwrap_or_default();
    let applied_on = applied.get(&game.id).filter(|a| !a.rejected).map(|a| a.date.clone());
    Plan { applied_on, ..plan_inner(game, mode, refresh) }
}

fn plan_inner(game: &Game, mode: &str, refresh: u32) -> Plan {
    let backed_up = backup_file(game).is_some();
    let applied: BTreeMap<String, Applied> = util::read_json(APPLIED).unwrap_or_default();
    let record = applied.get(&game.id);
    let result = record.and_then(|a| a.result.clone());
    if record.is_some_and(|a| a.rejected) {
        return Plan {
            note: crate::util::tr("هاللعبة رجّعت التعديل أو تجاهلته، فرجّعت ملفك الأصلي. غيّر إعداداتها من داخل اللعبة.", "This game reverted or ignored the change, so your original file was restored. Change its settings inside the game.").into(),
            backed_up,
            result,
            ..Default::default()
        };
    }
    let Some(file) = find_config(game) else {
        return Plan {
            note: crate::util::tr("لسا ما أعرف وين اللعبة تحفظ إعداداتها. العبها مرة والبرنامج يدور الملف لحاله، أو تكون إعداداتها بصيغة ما نقدر نعدلها بأمان.", "I don't know where this game saves its settings yet. Play it once and the launcher will find the file, unless its settings use a format that can't be edited safely.").into(),
            backed_up,
            result,
            ..Default::default()
        };
    };
    let shown = Some(file.to_string_lossy().to_string());
    let Some(session) = crate::measure::sessions(&game.id).pop() else {
        return Plan {
            file: shown,
            note: crate::util::tr("نحتاج قياس واحد على الأقل. العب اللعبة شوي والبرنامج يقيسها لحاله، وبعدها يقرر.", "At least one measurement is needed. Play the game for a bit; the launcher measures it and then decides.").into(),
            backed_up,
            result,
            ..Default::default()
        };
    };
    let text = read_small(&file).unwrap_or_default();
    let (changes, note) = plan_changes(&text, &session, mode, refresh);
    Plan { file: shown, changes, note, backed_up, result, applied_on: None }
}

/// التطبيق التلقائي بعد كل قياس: شغال أو لا، وبأي وضع.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AutoApply {
    pub enabled: bool,
    /// "quality" أو "performance".
    pub mode: String,
}

impl Default for AutoApply {
    fn default() -> Self {
        AutoApply { enabled: false, mode: "quality".into() }
    }
}

const AUTO_FILE: &str = "auto-apply.json";

pub fn auto_apply() -> AutoApply {
    util::read_json(AUTO_FILE).unwrap_or_default()
}

pub fn set_auto_apply(setting: &AutoApply) -> Result<(), String> {
    util::write_json(AUTO_FILE, setting)
}

/// بعد قياس جديد: لو التطبيق التلقائي شغال، يطبق خطوة وحدة. يرجع التغييرات اللي انطبقت (فاضي لو ما فيه شي).
pub fn apply_after_measurement(game: &Game, refresh: u32) -> Vec<Change> {
    let setting = auto_apply();
    if !setting.enabled {
        return Vec::new();
    }
    apply(game, &setting.mode, refresh).map(|plan| plan.changes).unwrap_or_default()
}

/// فيه تطبيق على هاللعبة لسا ما انقاس بعده (نحتاج جلسة نتأكد فيها إن اللعبة قبلت التغيير).
pub fn waiting_check(game_id: &str) -> bool {
    let applied: BTreeMap<String, Applied> = util::read_json(APPLIED).unwrap_or_default();
    applied.get(game_id).is_some_and(|a| a.result.is_none())
}

/// يطبق الخطة على ملف اللعبة. ياخذ نسخة من الأصل أول مرة بس.
pub fn apply(game: &Game, mode: &str, refresh: u32) -> Result<Plan, String> {
    if running(game) {
        return Err(crate::util::tr("اقفل اللعبة أول. هي تكتب فوق ملف إعداداتها لما تنقفل، فالتغيير بيضيع.", "Close the game first. It overwrites its settings file when it closes, so the change would be lost.").into());
    }
    let plan = plan(game, mode, refresh);
    let file = plan.file.clone().ok_or_else(|| plan.note.clone())?;
    if plan.changes.is_empty() {
        return Err(plan.note);
    }
    let path = PathBuf::from(&file);
    if std::fs::metadata(&path).map(|m| m.permissions().readonly()).unwrap_or(false) {
        return Err(crate::util::tr("ملف الإعدادات للقراءة بس (يمكن أنت أو برنامج ثاني قفله). ما غيرت شي.", "The settings file is read-only (you or another program may have locked it). Nothing was changed.").into());
    }
    let text = read_small(&path).ok_or(crate::util::tr("ما قدرت أقرا ملف الإعدادات", "Couldn't read the settings file"))?;
    if backup_file(game).is_none() {
        let dir = backup_dir(game)?;
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = path.file_name().ok_or(crate::util::tr("اسم ملف غريب", "Unexpected file name"))?;
        std::fs::copy(&path, dir.join(name)).map_err(|e| crate::trf!("ما قدرت آخذ نسخة احتياطية، فما غيرت شي: {e}", "Couldn't make a backup, so nothing was changed: {e}"))?;
        std::fs::write(dir.join("original.path"), &file).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, rewrite(&text, &plan.changes)).map_err(|e| crate::trf!("ما قدرت أكتب ملف الإعدادات: {e}", "Couldn't write the settings file: {e}"))?;

    let mut applied: BTreeMap<String, Applied> = util::read_json(APPLIED).unwrap_or_default();
    let before_fps = crate::measure::sessions(&game.id).last().map(|s| s.fps_avg).unwrap_or(0.0);
    applied.insert(
        game.id.clone(),
        Applied { file, changes: plan.changes.clone(), before_fps, date: util::today(), result: None, rejected: false },
    );
    let _ = util::write_json(APPLIED, &applied);
    Ok(Plan { backed_up: true, result: None, applied_on: Some(util::today()), ..plan })
}

/// يرجع ملف الإعدادات الأصلي (قبل أول تطبيق) ويمسح النسخة والسجل.
pub fn restore(game: &Game) -> Result<(), String> {
    if running(game) {
        return Err(crate::util::tr("اقفل اللعبة أول، وبعدين رجّع إعداداتك.", "Close the game first, then restore your settings.").into());
    }
    restore_now(game)?;
    let mut applied: BTreeMap<String, Applied> = util::read_json(APPLIED).unwrap_or_default();
    applied.remove(&game.id);
    let _ = util::write_json(APPLIED, &applied);
    Ok(())
}

fn restore_now(game: &Game) -> Result<(), String> {
    let backup = backup_file(game).ok_or(crate::util::tr("ما فيه نسخة احتياطية. يعني البرنامج ما غير إعدادات هاللعبة.", "There's no backup, so the launcher never changed this game's settings."))?;
    let dir = backup_dir(game)?;
    let target = std::fs::read_to_string(dir.join("original.path")).map_err(|_| crate::util::tr("ما أعرف وين كان الملف الأصلي", "I don't know where the original file was"))?;
    std::fs::copy(&backup, &target).map_err(|e| crate::trf!("ما قدرت أرجع الملف: {e}", "Couldn't restore the file: {e}"))?;
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(())
}

/// بعد كل جلسة لعب انقاست: نتعلم مكان الملف، ونتأكد من آخر تطبيق.
/// إذا اللعبة رجّعت القيم، نرجّع ملف المستخدم الأصلي ونتذكر إنها ترفض.
pub fn after_session(game: &Game, started: SystemTime, session: &Session) {
    learn_location(game, started);
    let mut applied: BTreeMap<String, Applied> = util::read_json(APPLIED).unwrap_or_default();
    let Some(record) = applied.get_mut(&game.id).filter(|a| a.result.is_none()) else { return };
    let entries = read_small(Path::new(&record.file)).map(|t| read_entries(&t)).unwrap_or_default();
    let kept = record
        .changes
        .iter()
        .all(|c| entries.iter().any(|e| e.key == c.key && e.value.eq_ignore_ascii_case(&c.to)));
    if !kept {
        let _ = restore_now(game);
        record.rejected = true;
        record.result = Some(crate::util::tr("اللعبة رجّعت القيم بعد ما اشتغلت، فرجّعت ملفك الأصلي.", "The game reverted the values after it ran, so your original file was restored.").into());
    } else {
        let before = record.before_fps.round();
        let after = session.fps_avg.round();
        record.result = Some(if before > 0.0 {
            crate::trf!("بعد التطبيق: {before} ← {after} فريم في المتوسط.", "After applying: {before} → {after} fps on average.")
        } else {
            crate::trf!("بعد التطبيق: {after} فريم في المتوسط.", "After applying: {after} fps on average.")
        });
    }
    let _ = util::write_json(APPLIED, &applied);
}

#[cfg(test)]
mod tests {
    use super::*;

    const DI2: &str = include_str!("../tests/fixtures/deadisland-gameusersettings.ini");
    const MARVEL: &str = include_str!("../tests/fixtures/marvel-gameusersettings.ini");
    const DMC5: &str = include_str!("../tests/fixtures/dmc5config.ini");
    const CONTROL: &str = include_str!("../tests/fixtures/control-renderer.ini");

    fn session(limit: &str, fps: f64, busy: f64) -> Session {
        Session {
            date: "2026-11-17".into(),
            exe: "game.exe".into(),
            seconds: 600.0,
            frames: 60_000,
            fps_avg: fps,
            fps_low1: fps * 0.7,
            gpu_busy: busy,
            limit: limit.into(),
            stutters_per_min: 0.0,
            skipped_seconds: 0.0,
        }
    }

    fn keys(changes: &[Change]) -> Vec<&str> {
        changes.iter().map(|c| c.key.as_str()).collect()
    }

    #[test]
    fn understands_four_real_files_from_three_engines() {
        for (name, text, at_least) in [("di2", DI2, 8), ("marvel", MARVEL, 8), ("dmc5", DMC5, 5), ("control", CONTROL, 10)] {
            let known = understand(&read_entries(text));
            assert!(known.len() >= at_least, "{name}: {:?}", known.iter().map(|k| &k.entry.key).collect::<Vec<_>>());
        }
        let dmc5 = understand(&read_entries(DMC5));
        assert!(!dmc5.iter().any(|k| k.entry.key == "EffectVolume"), "a sound volume is not graphics");
        let shadow = dmc5.iter().find(|k| k.entry.key == "ShadowQuality").unwrap();
        assert_eq!(shadow.ladder, ["LOW", "MIDDLE", "HIGH", "HIGHEST"], "RE Engine words, same case");
    }

    #[test]
    fn unreal_gpu_bound_lowers_the_heaviest_first_and_never_textures() {
        let (changes, _) = plan_changes(DI2, &session("gpu", 55.0, 0.98), "quality", 240);
        assert_eq!(keys(&changes), ["sg.ShadowQuality", "sg.IndirectShadowQuality"], "a small gap lowers the two heaviest");
        assert!(changes.iter().all(|c| c.from == "3" && c.to == "2"));
        let (changes, _) = plan_changes(DI2, &session("gpu", 120.0, 0.98), "performance", 240);
        assert!(changes.len() >= 6);
        assert!(!keys(&changes).contains(&"sg.TextureQuality"));
        let (changes, _) = plan_changes(DI2, &session("gpu", 90.0, 0.98), "quality", 240);
        assert!(changes.is_empty(), "90 is above the quality target");
    }

    #[test]
    fn re_engine_words_step_down_in_their_own_vocabulary() {
        let (changes, _) = plan_changes(DMC5, &session("gpu", 50.0, 0.98), "quality", 240);
        let shadow = changes.iter().find(|c| c.key == "ShadowQuality").unwrap();
        assert_eq!((shadow.from.as_str(), shadow.to.as_str()), ("HIGHEST", "HIGH"));
        let out = rewrite(DMC5, &changes);
        assert!(out.contains("ShadowQuality=HIGH\r\n") || out.contains("ShadowQuality=HIGH\n"));
        assert!(out.contains("TextureQuality=HIGHEST"), "textures untouched");
        assert_eq!(out.lines().count(), DMC5.lines().count());
    }

    #[test]
    fn json_numbers_are_changed_in_place_and_stay_numbers() {
        let (changes, _) = plan_changes(CONTROL, &session("gpu", 50.0, 0.98), "quality", 240);
        // تتبع الأشعة هو الأثقل، فينزل أول.
        assert!(changes.iter().any(|c| c.key == "m_ePTQuality" && c.to == "2"), "{changes:?}");
        let out = rewrite(CONTROL, &changes);
        assert!(out.contains("\"m_ePTQuality\": 2"), "still a number");
        assert!(out.contains("\"m_fBrightness\": 0.5"), "other values untouched");
        let first_keys = |t: &str| t.lines().take(5).map(String::from).collect::<Vec<_>>();
        assert_eq!(first_keys(&out), first_keys(CONTROL), "key order kept");
    }

    #[test]
    fn cpu_bound_raises_gpu_only_settings_in_quality_and_trims_cpu_ones_in_performance() {
        let low = DI2.replace("Quality=3", "Quality=1");
        let (changes, _) = plan_changes(&low, &session("cpu", 150.0, 0.5), "quality", 240);
        assert!(changes.iter().any(|c| c.key == "sg.TextureQuality" && c.to == "2"));
        assert!(!keys(&changes).contains(&"sg.ViewDistanceQuality"), "view distance costs CPU");
        let (changes, _) = plan_changes(DI2, &session("cpu", 150.0, 0.5), "performance", 240);
        assert!(keys(&changes).contains(&"sg.ViewDistanceQuality") && !keys(&changes).contains(&"sg.TextureQuality"));
    }

    #[test]
    fn capped_at_the_refresh_rate_changes_nothing_but_a_game_cap_is_lifted() {
        let (changes, _) = plan_changes(DI2, &session("cap", 238.0, 0.4), "performance", 240);
        assert!(changes.is_empty());
        let capped = DI2.replace("FrameRateLimit=0.000000", "FrameRateLimit=120.000000");
        let (changes, _) = plan_changes(&capped, &session("cap", 119.0, 0.4), "performance", 240);
        assert_eq!(changes[0].to, "240.000000");
        let (changes, _) = plan_changes(&capped, &session("cap", 119.0, 0.4), "quality", 240);
        assert!(changes.is_empty(), "quality mode keeps the user's own cap");
        // حد اللوبي في Marvel مو حد اللعب.
        assert!(!is_frame_limit("FrameRateLimitLobby"));
    }

    #[test]
    fn finds_unreal_config_from_the_shipping_exe_and_scores_files() {
        let root = std::env::temp_dir().join(format!("mesh-apply-test-{}", std::process::id()));
        let install = root.join("Dead Island 2");
        std::fs::create_dir_all(install.join("DeadIsland/Binaries/Win64")).unwrap();
        std::fs::write(install.join("DeadIsland/Binaries/Win64/DeadIsland-Win64-Shipping.exe"), "").unwrap();
        let local = root.join("Local");
        let config = local.join("DeadIsland/Saved/Config/WindowsNoEditor");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::write(config.join("GameUserSettings.ini"), DI2).unwrap();
        std::fs::write(config.join("Engine.ini"), "[Core.System]\nPaths=../../Content\n").unwrap();
        assert_eq!(find_unreal_config(&install, std::slice::from_ref(&local)), Some(config.join("GameUserSettings.ini")));
        let (best, _) = best_in(&local, 5, None).unwrap();
        assert_eq!(best, config.join("GameUserSettings.ini"), "the graphics file wins over Engine.ini");
        assert!(score("[Core.System]\nPaths=../../Content\n") < MIN_SCORE);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn inline_comments_are_read_and_kept() {
        let text = "SHADOWS=3          // 0 : Low / 3 : Ultra
TEXTURES=2 // q
EFFECTS=3
SHADOWQUALITY=3
";
        let entries = read_entries(text);
        assert_eq!(entries[0].value, "3");
        let changes = vec![Change { key: "SHADOWS".into(), label: String::new(), from: "3".into(), to: "2".into(), from_name: String::new(), to_name: String::new() }];
        let out = rewrite(text, &changes);
        assert!(out.starts_with("SHADOWS=2          // 0 : Low / 3 : Ultra
"), "{out:?}");
    }

    #[test]
    fn finds_a_folder_named_after_the_game() {
        let root = std::env::temp_dir().join(format!("mesh-byname-test-{}", std::process::id()));
        let dir = root.join("HogwartsLegacy").join("Saved").join("Config").join("WindowsNoEditor");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("GameUserSettings.ini"), DI2).unwrap();
        std::fs::create_dir_all(root.join("Other")).unwrap();
        assert_eq!(by_name("Hogwarts Legacy", std::slice::from_ref(&root)), Some(dir.join("GameUserSettings.ini")));
        assert_eq!(by_name("Balatro", std::slice::from_ref(&root)), None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn frostbite_style_key_space_value() {
        let text = "GstRender.ShadowQuality 3
GstRender.TextureQuality 3
GstRender.EffectsQuality 3
GstRender.MeshQuality 2
GstAudio.Volume 0.8
";
        let known = understand(&read_entries(text));
        assert_eq!(known.len(), 4, "audio volume ignored");
        let changes = vec![Change { key: "GstRender.ShadowQuality".into(), label: String::new(), from: "3".into(), to: "2".into(), from_name: String::new(), to_name: String::new() }];
        assert!(rewrite(text, &changes).starts_with("GstRender.ShadowQuality 2
GstRender.TextureQuality 3
"));
    }

    #[test]
    fn levels_get_readable_names() {
        let unreal: Vec<String> = (0..=4).map(|i| i.to_string()).collect();
        assert_eq!(level_name("sg.TextureQuality", "0", &unreal), "منخفض");
        assert_eq!(level_name("sg.TextureQuality", "1", &unreal), "متوسط");
        assert_eq!(level_name("ShadowQuality", "HIGHEST", &[]), "الأعلى");
        let control: Vec<String> = (0..=3).map(|i| i.to_string()).collect();
        assert_eq!(level_name("m_ePTQuality", "3", &control), "ألترا");
        assert_eq!(level_name("FrameRateLimit", "240.000000", &[]), "240.000000");
        let (changes, _) = plan_changes(MARVEL, &session("cpu", 205.0, 0.81), "quality", 240);
        let texture = changes.iter().find(|c| c.key == "sg.TextureQuality").unwrap();
        assert_eq!((texture.from_name.as_str(), texture.to_name.as_str()), ("منخفض", "متوسط"));
    }

    const HOGWARTS: &str = "[ScalabilityGroups]\nsg.ViewDistanceQuality=3\nsg.ShadowQuality=3\nsg.EffectsQuality=3\nsg.FoliageQuality=3\n\n[/Script/Phoenix.PhoenixGameUserSettings]\nRecViewDistanceQuality=2\nRecShadowQuality=2\nFrameGeneration=(Mode=Nvidia_DLSSG,NumFramesInterpolated=3,LocStr=\"STREAMLINE_DLSSG_MODE_X4\")\n";

    #[test]
    fn frame_generation_counts_toward_the_target() {
        // 87 فريم حقيقي × 4 = 348 على الشاشة، فوق 216: ما ننزل شي.
        let (changes, note) = plan_changes(HOGWARTS, &session("cpu", 87.0, 0.78), "performance", 240);
        assert!(changes.is_empty(), "{changes:?}");
        assert!(note.contains("4"), "{note}");
        // بدون توليد فريمات: نخفف اللي ياخذ من المعالج، والقيم اللي تنصح فيها اللعبة (Rec...) ما تنلمس.
        let no_gen = HOGWARTS.replace("Mode=Nvidia_DLSSG,NumFramesInterpolated=3", "Mode=Off");
        let (changes, _) = plan_changes(&no_gen, &session("cpu", 87.0, 0.78), "performance", 240);
        assert!(!changes.is_empty());
        assert!(changes.iter().all(|c| c.key.starts_with("sg.")), "{changes:?}");
    }

    #[test]
    fn cpu_limited_but_above_target_changes_nothing() {
        let (changes, _) = plan_changes(DI2, &session("cpu", 230.0, 0.6), "performance", 240);
        assert!(changes.is_empty());
    }
}

