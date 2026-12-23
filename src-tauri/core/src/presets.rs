//! «فهم اللعبة»: لكل لعبة ملف JSON في `presets/` يقول وش اللي يخنقها وكيف تحسينها،
//! ومنه وضعين للجهاز: جودة وأداء، مع فريمات تقديرية ومن وين جا التقدير.
//!
//! الملفات مدموجة داخل البرنامج وقت البناء. وأي ملف في
//! `%APPDATA%\MESH-Launcher\presets\` يغلب على المدموج بنفس الاسم، عشان المستخدم
//! يعدل أو يضيف لعبة بدون ما يعيد بناء البرنامج.
//!
//! الصيغة وطريقة فهم لعبة جديدة موثقين في `presets/README.md`.

use crate::game::Game;
use crate::hardware::Hardware;
use crate::{igdb, util};
use include_dir::{Dir, include_dir};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

static BUILT_IN: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../presets");

const TIERS_FILE: &str = "tiers.json";

/// قيمة وحدة لكل الفئات، أو قيمة لكل فئة.
#[derive(Deserialize, Clone)]
#[serde(untagged)]
enum Tiered {
    Same(String),
    Per { low: String, mid: String, high: String },
}

impl Tiered {
    fn get(&self, tier: &str) -> &str {
        match self {
            Tiered::Same(value) => value,
            Tiered::Per { low, mid, high } => match tier {
                "high" => high,
                "mid" => mid,
                _ => low,
            },
        }
    }
}

/// إعداد من مصدر اختبره، بقيمة لكل فئة جهاز.
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SettingDef {
    /// الاسم مثل ما يطلع داخل اللعبة.
    name: String,
    #[serde(default)]
    menu: Option<String>,
    value: Tiered,
    what: String,
    why: Tiered,
    /// "light" | "medium" | "heavy"
    impact: String,
    #[serde(default)]
    verify: bool,
}

/// إعداد داخل وضع الجودة أو الأداء.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct ModeSettingDef {
    name: String,
    value: String,
    /// ليش هالقيمة في هاللعبة بالذات.
    #[serde(default)]
    why: String,
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct ModeDef {
    /// الفريمات المتوقعة، مثل "120–150".
    fps: String,
    /// "high" | "medium" | "low": قد إيش التقدير قريب من قياس حقيقي.
    confidence: String,
    /// كيف وصلنا للرقم: أي جزء قياس وأي جزء استنتاج.
    basis: String,
    settings: Vec<ModeSettingDef>,
}

/// وضعين مكتوبين لجهاز معين.
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ModesDef {
    /// الجهاز اللي انحسبت له الأرقام.
    built_for: String,
    quality: ModeDef,
    performance: ModeDef,
}

/// وش نفهم عن تحسين اللعبة.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Optimization {
    /// "bad" | "average" | "good"، أو "unknown" في الفهم التلقائي
    pub rating: String,
    /// "cpu" | "gpu" | "balanced": وش اللي يحد الفريمات على جهاز قوي.
    pub bottleneck: String,
    #[serde(default)]
    pub engine: Option<String>,
    /// جملة وحدة: مشكلة اللعبة أو ميزتها.
    pub summary: String,
    /// نقاط لازم تعرفها قبل ما تغير الإعدادات.
    #[serde(default)]
    pub points: Vec<String>,
}

/// قياس حقيقي انبنى عليه التقدير.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub text: String,
    /// رابط القياس. بدونه القياس من جهاز المستخدم نفسه.
    #[serde(default)]
    pub url: Option<String>,
}

/// المصدر اللي اختبر الإعدادات.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Source {
    pub name: String,
    pub title: String,
    pub url: String,
    /// تاريخ النشر YYYY-MM-DD. الألعاب تتحدث، فالتاريخ يهم.
    pub date: String,
    /// على أي جهاز انجربت.
    pub tested_on: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PresetFile {
    name: String,
    /// معرّف اللعبة في كل متجر: {"steam": "1091500"}.
    #[serde(default)]
    ids: HashMap<String, String>,
    /// وين اللعبة تحفظ إعداداتها. يدعم %LOCALAPPDATA% و %USERPROFILE% و %APPDATA% و <install>.
    #[serde(default)]
    config_path: Option<String>,
    #[serde(default)]
    config_note: Option<String>,
    #[serde(default)]
    optimization: Option<Optimization>,
    #[serde(default)]
    anchors: Vec<Anchor>,
    #[serde(default)]
    modes: Option<ModesDef>,
    /// مصدر الإعدادات المختبرة في `settings`.
    #[serde(default)]
    source: Option<Source>,
    #[serde(default)]
    settings: Vec<SettingDef>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TierTable {
    rules: Vec<TierRule>,
    vram_fallback: Vec<VramRule>,
    default: String,
}

#[derive(Deserialize)]
struct TierRule {
    contains: String,
    tier: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VramRule {
    min_gb: f32,
    tier: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SettingView {
    pub name: String,
    pub menu: Option<String>,
    pub value: String,
    pub what: String,
    pub why: String,
    pub impact: String,
    pub verify: bool,
}

/// مجموعة إعدادات وحدة للعبة: وضع الجودة، وضع الأداء، أو المختبرة من مصدر.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    /// "quality" | "performance" | "tested"
    pub id: String,
    /// الفريمات المتوقعة (للجودة والأداء).
    pub fps: Option<String>,
    pub confidence: Option<String>,
    pub basis: Option<String>,
    pub built_for: Option<String>,
    /// مصدر الاختبار (للمختبرة).
    pub source: Option<Source>,
    pub settings: Vec<SettingView>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PresetView {
    pub tier: String,
    /// وين اللعبة تحفظ إعداداتها على هالجهاز، بعد تعبئة المسار.
    pub config_path: Option<String>,
    pub config_exists: bool,
    pub config_note: Option<String>,
    pub optimization: Option<Optimization>,
    pub anchors: Vec<Anchor>,
    /// الجودة، ثم الأداء، ثم المختبرة إذا موجودة.
    pub profiles: Vec<ProfileView>,
    /// true = فهم تلقائي من ملفات اللعبة (ما لها ملف في `presets/`).
    pub auto: bool,
}

fn user_dir() -> Option<PathBuf> {
    util::data_dir().ok().map(|d| d.join("presets"))
}

/// نص ملف من مجلد المستخدم إذا موجود، وإلا من المدموج.
/// بالإنجليزي نجرب النسخة اللي في `en/` أول، وإذا ما فيه نرجع للعربي.
fn read(name: &str) -> Option<String> {
    let from = |name: &str| {
        user_dir()
            .and_then(|dir| std::fs::read_to_string(dir.join(name)).ok())
            .or_else(|| BUILT_IN.get_file(name)?.contents_utf8().map(String::from))
    };
    if util::is_en()
        && let Some(text) = from(&format!("en/{name}")) {
            return Some(text);
        }
    from(name)
}

/// يقارن شكل ملف مترجم بالأصل: نفس المفاتيح، نفس طول القوائم، ونفس كل شي مو نص
/// (الأرقام والمعرّفات والروابط والثقة والتقييم). يرجع أول فرق.
pub fn translation_mismatch(original: &serde_json::Value, translated: &serde_json::Value, path: &str) -> Option<String> {
    mismatch(original, translated, path, false)
}

/// `free`: داخل حقل نص (مثل `why` اللي فيه شرح لكل فئة جهاز)، فالنصوص تختلف بس الشكل لازم يطابق.
fn mismatch(original: &serde_json::Value, translated: &serde_json::Value, path: &str, free: bool) -> Option<String> {
    use serde_json::Value;
    // نصوص تتغير مع الترجمة. الباقي (روابط، معرّفات، الثقة، التقييم، المحرك) لازم يطابق.
    const FREE_TEXT: [&str; 10] = ["summary", "text", "why", "basis", "fps", "value", "what", "note", "configNote", "testedOn"];
    match (original, translated) {
        (Value::Object(a), Value::Object(b)) => {
            if a.keys().collect::<Vec<_>>() != b.keys().collect::<Vec<_>>() {
                return Some(format!("{path}: keys differ"));
            }
            a.iter().find_map(|(k, v)| {
                // اسم الإعداد ممكن يكون عربي في الأصل (مثل «حد الفريمات (Frame limit)»).
                let text = FREE_TEXT.contains(&k.as_str()) || (k == "name" && path.contains("settings["));
                match (v, &b[k]) {
                    (Value::String(_), Value::String(_)) if text || free => None,
                    (Value::Array(x), Value::Array(y)) if k == "points" => {
                        (x.len() != y.len()).then(|| format!("{path}.{k}: {} vs {} points", x.len(), y.len()))
                    }
                    (x, y) => mismatch(x, y, &format!("{path}.{k}"), free || text),
                }
            })
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: {} vs {} items", a.len(), b.len()));
            }
            a.iter().zip(b).enumerate().find_map(|(i, (x, y))| mismatch(x, y, &format!("{path}[{i}]"), free))
        }
        (Value::String(_), Value::String(_)) if free => None,
        (a, b) => (a != b).then(|| format!("{path}: {a} vs {b}")),
    }
}

fn all_presets() -> Vec<PresetFile> {
    let mut names: Vec<String> = BUILT_IN
        .files()
        .filter_map(|f| f.path().file_name()?.to_str().map(String::from))
        .collect();
    if let Some(entries) = user_dir().and_then(|dir| std::fs::read_dir(dir).ok()) {
        names.extend(entries.flatten().filter_map(|e| e.file_name().to_str().map(String::from)));
    }
    names.sort();
    names.dedup();
    names
        .iter()
        .filter(|name| name.ends_with(".json") && *name != TIERS_FILE)
        .filter_map(|name| serde_json::from_str(&read(name)?).ok())
        .collect()
}

fn tier_from(table: &TierTable, hw: &Hardware) -> String {
    let gpu = hw.gpu.to_lowercase();
    table
        .rules
        .iter()
        .find(|rule| gpu.contains(&rule.contains.to_lowercase()))
        .map(|rule| rule.tier.clone())
        .or_else(|| {
            table
                .vram_fallback
                .iter()
                .find(|rule| hw.vram_gb >= rule.min_gb)
                .map(|rule| rule.tier.clone())
        })
        .unwrap_or_else(|| table.default.clone())
}

/// فئة الجهاز: "low" أو "mid" أو "high".
pub fn tier_for(hw: &Hardware) -> String {
    read(TIERS_FILE)
        .and_then(|text| serde_json::from_str::<TierTable>(&text).ok())
        .map(|table| tier_from(&table, hw))
        .unwrap_or_else(|| "low".into())
}

fn matches(preset: &PresetFile, game: &Game) -> bool {
    let by_id = |platform: &str, id: &str| preset.ids.get(platform).is_some_and(|wanted| wanted == id);
    by_id(&game.platform, &game.platform_id) || igdb::key(&preset.name) == igdb::key(&game.name)
}

pub(crate) fn expand(path: &str, game: &Game) -> String {
    let mut out = path.replace("<install>", game.install_path.as_deref().unwrap_or("<install>"));
    for var in ["LOCALAPPDATA", "APPDATA", "USERPROFILE"] {
        if let Ok(value) = std::env::var(var) {
            out = out.replace(&format!("%{var}%"), &value);
        }
    }
    out
}

fn mode_profile(id: &str, mode: &ModeDef, built_for: &str) -> ProfileView {
    ProfileView {
        id: id.into(),
        fps: Some(mode.fps.clone()),
        confidence: Some(mode.confidence.clone()),
        basis: Some(mode.basis.clone()),
        built_for: Some(built_for.to_string()),
        source: None,
        settings: mode
            .settings
            .iter()
            .map(|s| SettingView {
                name: s.name.clone(),
                menu: None,
                value: s.value.clone(),
                what: String::new(),
                why: s.why.clone(),
                impact: String::new(),
                verify: false,
            })
            .collect(),
    }
}

fn tested_profile(preset: &PresetFile, tier: &str) -> ProfileView {
    ProfileView {
        id: "tested".into(),
        fps: None,
        confidence: None,
        basis: None,
        built_for: None,
        source: preset.source.clone(),
        settings: preset
            .settings
            .iter()
            .map(|s| SettingView {
                name: s.name.clone(),
                menu: s.menu.clone(),
                value: s.value.get(tier).to_string(),
                what: s.what.clone(),
                why: s.why.get(tier).to_string(),
                impact: s.impact.clone(),
                verify: s.verify,
            })
            .collect(),
    }
}

fn view(preset: &PresetFile, game: &Game, tier: &str) -> PresetView {
    let mut profiles = Vec::new();
    if let Some(modes) = &preset.modes {
        profiles.push(mode_profile("quality", &modes.quality, &modes.built_for));
        profiles.push(mode_profile("performance", &modes.performance, &modes.built_for));
    }
    if !preset.settings.is_empty() {
        profiles.push(tested_profile(preset, tier));
    }
    let config_path = preset.config_path.as_deref().map(|p| expand(p, game));
    PresetView {
        tier: tier.to_string(),
        // المسار ممكن يكون ملف أو مجلد.
        config_exists: config_path.as_deref().is_some_and(|p| std::path::Path::new(p).exists()),
        config_path,
        config_note: preset.config_note.clone(),
        optimization: preset.optimization.clone(),
        anchors: preset.anchors.clone(),
        profiles,
        auto: false,
    }
}

/// فهم اللعبة من ملفها في `presets/`. None إذا ما لها ملف.
pub fn for_game(game: &Game, tier: &str) -> Option<PresetView> {
    let mut found = all_presets()
        .iter()
        .find(|preset| matches(preset, game))
        .map(|preset| view(preset, game, tier))?;
    // حتى الملفات المكتوبة تستفيد من PCGamingWiki: المشاكل المعروفة ومكان الإعدادات.
    if let Some(wiki) = crate::pcgw::cached(&game.id) {
        if let Some(opt) = found.optimization.as_mut()
            && !wiki.issues.is_empty() {
                opt.points.extend(crate::auto_preset::wiki_points(&pcgw_issues_only(&wiki)));
            }
        if found.config_path.is_none() {
            found.config_path = wiki.config_path.as_deref().map(|p| expand(p, game));
            found.config_exists = found.config_path.as_deref().is_some_and(|p| std::path::Path::new(p).exists());
        }
    }
    Some(found)
}

/// للملفات المكتوبة نضيف المشاكل بس: الفريمات مكتوبة فيها بقياسات.
fn pcgw_issues_only(wiki: &crate::pcgw::Facts) -> crate::pcgw::Facts {
    crate::pcgw::Facts {
        issues: wiki.issues.clone(),
        ..Default::default()
    }
}

/// مثل `for_game`، وإذا ما لها ملف يبني فهم تلقائي من ملفات اللعبة على الجهاز.
/// None فقط إذا ما نعرف وين اللعبة مثبتة.
pub fn for_game_or_auto(game: &Game, hw: &Hardware) -> Option<PresetView> {
    let tier = tier_for(hw);
    let mut view = for_game(game, &tier).or_else(|| crate::auto_preset::build(game, hw, &tier))?;
    apply_measurements(&mut view, &crate::measure::sessions(&game.id), hw.refresh.max(60));
    Some(view)
}

fn mode_setting(name: &str, value: &str, why: String) -> SettingView {
    SettingView {
        name: name.into(),
        menu: None,
        value: value.into(),
        what: String::new(),
        why,
        impact: String::new(),
        verify: false,
    }
}

/// قياسات المستخدم تغير الفهم: القياس أصدق من أي بحث، لأنه على نفس الجهاز.
/// للفهم التلقائي: الحد والتقييم والفريمات والإعدادات كلها من القياس.
/// للفهم المكتوب: نضيف القياس كدليل ونقطة، والإعدادات المبحوثة تبقى.
pub fn apply_measurements(view: &mut PresetView, sessions: &[crate::measure::Session], refresh: u32) {
    let Some(last) = sessions.last() else { return };
    let busy = (last.gpu_busy * 100.0).round();
    let (avg, low) = (last.fps_avg.round(), last.fps_low1.round());
    let limit_text = match last.limit.as_str() {
        "gpu" => crate::util::tr("كرت الشاشة هو الحد", "the GPU is the limit"),
        "cpu" => crate::util::tr("المعالج هو الحد", "the CPU is the limit"),
        _ => crate::util::tr("الفريمات مقفولة", "the frame rate is capped"),
    };
    view.anchors.insert(
        0,
        Anchor {
            text: crate::trf!(
                "قياس على جهازك ({}، {} جلسة): متوسط {avg} فريم، أقل 1% {low}، الكرت شغال {busy}% من الوقت، {limit_text}.", "Measured on your PC ({}, {} sessions): average {avg} fps, 1% low {low}, GPU busy {busy}% of the time, {limit_text}.",
                last.date,
                sessions.len()
            ),
            url: None,
        },
    );

    let stuttery = last.stutters_per_min >= 3.0 || last.fps_low1 < last.fps_avg * 0.5;
    let explain = match last.limit.as_str() {
        "cpu" => crate::trf!("قياسك: الكرت كان شغال {busy}% بس من وقت كل فريم، يعني المعالج (أو اللعبة نفسها) هو اللي يوقف الفريمات عند قريب {avg}. رفع الرسوميات ما راح ينقصها، وتنزيلها ما راح يرفعها كثير.", "Your measurement: the GPU was only {busy}% busy per frame, so the CPU (or the game itself) holds the frame rate around {avg}. Raising graphics won't lower it, and lowering them won't raise it much."),
        "gpu" => crate::trf!("قياسك: الكرت شغال {busy}% من الوقت، يعني هو الحد. تنزيل الإعدادات الثقيلة أو تشغيل DLSS يرفع الفريمات فعلاً.", "Your measurement: the GPU is {busy}% busy, so it's the limit. Lowering heavy settings or turning on DLSS really raises the frame rate."),
        _ => crate::trf!("قياسك: الفريمات ثابتة عند قريب {avg}، يعني فيه قفل من اللعبة أو من حد الشاشة أو من V-Sync.", "Your measurement: the frame rate holds around {avg}, so there's a cap from the game, the screen's limit or V-Sync."),
    };
    let Some(opt) = view.optimization.as_mut() else { return };
    opt.points.insert(0, explain);
    if stuttery {
        opt.points.insert(
            1,
            crate::trf!("قياسك فيه تقطيع واضح: {} في الدقيقة، وأقل 1% ({low}) بعيد عن المتوسط ({avg}). جرب «ليش لعبتي تقطّع؟».", "Your measurement shows clear stutter: {} per minute, and the 1% low ({low}) is far from the average ({avg}). Try Why does my game stutter?", last.stutters_per_min),
        );
    }
    if !view.auto {
        return;
    }

    // الفهم التلقائي: القياس يحل محل «ما نعرف».
    opt.bottleneck = match last.limit.as_str() {
        "cpu" => "cpu",
        "gpu" => "gpu",
        _ => "balanced",
    }
    .into();
    opt.rating = if stuttery {
        "bad"
    } else if last.stutters_per_min < 0.5 && last.fps_low1 >= last.fps_avg * 0.7 {
        "good"
    } else {
        "average"
    }
    .into();
    opt.summary = crate::trf!("مفهومة من لعبك أنت: متوسط {avg} فريم على جهازك، و{limit_text}.", "Understood from your own play: average {avg} fps on your PC, and {limit_text}.");

    let measured_basis = crate::util::tr("من قياسك على جهازك بالإعدادات اللي كنت تلعب فيها. الإعدادات تحت تتغير حسب وش اللي يحد اللعبة.", "From your measurement on your PC with the settings you played on. The settings below depend on what limits the game.").to_string();
    for p in view.profiles.iter_mut().filter(|p| p.id == "quality" || p.id == "performance") {
        p.confidence = Some("high".into());
        p.basis = Some(measured_basis.clone());
        p.fps = Some(crate::trf!("قريب {avg} بإعداداتك الحالية", "About {avg} with your current settings"));
    }
    let (quality, rest) = view.profiles.split_at_mut(1);
    let (Some(quality), Some(performance)) = (quality.first_mut(), rest.first_mut()) else { return };
    match last.limit.as_str() {
        "cpu" => {
            quality.settings.insert(0, mode_setting(
                "Graphics Quality",
                crate::util::tr("ارفعها لأعلى خيار", "Raise to the highest option"),
                crate::trf!("الكرت كان فاضي ({busy}% شغل بس)، فرفع الشكل ما ينقص الفريمات.", "The GPU had room ({busy}% busy), so better visuals won't lower the frame rate."),
            ));
            quality.settings.insert(1, mode_setting(
                crate::util::tr("DLAA / الدقة الأصلية", "DLAA / native resolution"),
                crate::util::tr("On إذا موجود، بدل DLSS", "On if available, instead of DLSS"),
                crate::util::tr("الكرت عنده قوة زايدة، فخله ينعّم الصورة بالدقة الكاملة.", "The GPU has power to spare, so let it smooth the image at full resolution.").into(),
            ));
            performance.settings.insert(0, mode_setting(
                "Crowd / Population / View Distance",
                "Medium",
                crate::util::tr("هذي الإعدادات تخفف عن المعالج، وهو الحد في هاللعبة.", "These settings ease the CPU, which is the limit in this game.").into(),
            ));
            performance.settings.insert(1, mode_setting(
                "Frame Generation",
                crate::util::tr("On إذا موجود", "On if available"),
                crate::trf!("يعدي حد المعالج: يرفع المعروض فوق {avg} بدون ما يحتاج معالج أسرع.", "Gets past the CPU limit: raises displayed frames above {avg} without needing a faster CPU."),
            ));
        }
        "gpu" if (last.fps_avg as u32) < refresh * 9 / 10 => {
            performance.settings.insert(0, mode_setting(
                "DLSS / FSR / XeSS",
                crate::util::tr("Quality، وإذا ما كفى Balanced", "Quality, or Balanced if that's not enough"),
                crate::trf!("الكرت هو الحد ({busy}% شغل)، والتكبير أكبر رفعة فريمات.", "The GPU is the limit ({busy}% busy), and upscaling is the biggest frame rate gain."),
            ));
            performance.settings.insert(1, mode_setting(
                "Shadows / Volumetric / Ray Tracing",
                "Medium / Off",
                crate::util::tr("أثقل الإعدادات على الكرت في أغلب الألعاب.", "The heaviest settings for the GPU in most games.").into(),
            ));
        }
        "cap" => {
            performance.settings.insert(0, mode_setting(
                "Frame limit / V-Sync",
                crate::util::tr("شيّك عليها", "Check it"),
                crate::trf!("الفريمات ثابتة عند قريب {avg}. إذا هذا مو حد شاشتك ({refresh})، دور على حد فريمات أو V-Sync في إعدادات اللعبة.", "The frame rate holds around {avg}. If that isn't your screen's limit ({refresh}), look for a frame limit or V-Sync in the game's settings."),
            ));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::TimeToBeat;

    fn hw(gpu: &str, vram_gb: f32) -> Hardware {
        Hardware {
            gpu: gpu.into(),
            vram_gb,
            ..Default::default()
        }
    }

    fn game(platform: &str, id: &str, name: &str) -> Game {
        Game {
            id: format!("{platform}:{id}"),
            name: name.into(),
            platform: platform.into(),
            platform_id: id.into(),
            install_path: Some(r"D:\Games\X".into()),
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

    fn built_in_table() -> TierTable {
        serde_json::from_str(BUILT_IN.get_file(TIERS_FILE).unwrap().contents_utf8().unwrap()).unwrap()
    }

    #[test]
    fn classifies_gpus() {
        let table = built_in_table();
        let tier = |gpu: &str, vram: f32| tier_from(&table, &hw(gpu, vram));
        assert_eq!(tier("NVIDIA GeForce RTX 5080", 16.0), "high");
        assert_eq!(tier("NVIDIA GeForce RTX 4070 Ti SUPER", 16.0), "high");
        assert_eq!(tier("NVIDIA GeForce RTX 3060 Ti", 8.0), "mid");
        assert_eq!(tier("AMD Radeon RX 6600 XT", 8.0), "mid");
        assert_eq!(tier("NVIDIA GeForce GTX 1650", 4.0), "low");
        assert_eq!(tier("AMD Radeon(TM) Graphics", 0.5), "low");
        // كرت ما نعرفه: نحكم بالذاكرة.
        assert_eq!(tier("Some Future Card 9000", 24.0), "high");
        assert_eq!(tier("Some Future Card 9000", 8.0), "mid");
    }

    /// كل ملف مدموج لازم ينقرا ويكون كامل، وما فيه رقم بدون أساس.
    #[test]
    fn every_built_in_preset_is_valid() {
        let https = |url: &str| url.starts_with("https://");
        let mut count = 0;
        for file in BUILT_IN.files() {
            let name = file.path().file_name().unwrap().to_str().unwrap();
            if !name.ends_with(".json") || name == TIERS_FILE {
                continue;
            }
            let preset: PresetFile = serde_json::from_str(file.contents_utf8().unwrap())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(
                preset.modes.is_some() || !preset.settings.is_empty(),
                "{name}: needs modes or tested settings"
            );

            if let Some(optimization) = &preset.optimization {
                assert!(["bad", "average", "good"].contains(&optimization.rating.as_str()), "{name}: rating");
                assert!(["cpu", "gpu", "balanced"].contains(&optimization.bottleneck.as_str()), "{name}: bottleneck");
                assert!(!optimization.summary.trim().is_empty(), "{name}: summary");
            }
            for anchor in &preset.anchors {
                assert!(!anchor.text.trim().is_empty(), "{name}: anchor text");
                assert!(anchor.url.as_deref().is_none_or(https), "{name}: anchor url");
            }

            if let Some(modes) = &preset.modes {
                // الوضعين يحتاجون فهم اللعبة، وكل رقم يحتاج أساس.
                assert!(preset.optimization.is_some(), "{name}: modes need an optimization block");
                assert!(!modes.built_for.trim().is_empty(), "{name}: builtFor");
                for (id, mode) in [("quality", &modes.quality), ("performance", &modes.performance)] {
                    assert!(!mode.fps.trim().is_empty(), "{name}: {id} fps");
                    assert!(!mode.basis.trim().is_empty(), "{name}: {id} basis");
                    assert!(["high", "medium", "low"].contains(&mode.confidence.as_str()), "{name}: {id} confidence");
                    // ثقة عالية أو متوسطة لازم وراها قياس حقيقي.
                    assert!(
                        mode.confidence == "low" || !preset.anchors.is_empty(),
                        "{name}: {id} claims {} confidence without an anchor",
                        mode.confidence
                    );
                    assert!(!mode.settings.is_empty(), "{name}: {id} settings");
                }
            }

            if !preset.settings.is_empty() {
                // القاعدة: ما نشحن إعدادات «مختبرة» بدون مصدر اختبرها.
                let source = preset.source.as_ref().unwrap_or_else(|| panic!("{name}: no source"));
                assert!(https(&source.url), "{name}: source url");
                assert!(source.date.len() == 10, "{name}: source date");
            }
            for setting in &preset.settings {
                assert!(
                    ["light", "medium", "heavy"].contains(&setting.impact.as_str()),
                    "{name}: {} has impact {:?}",
                    setting.name,
                    setting.impact
                );
                for tier in ["low", "mid", "high"] {
                    assert!(!setting.value.get(tier).trim().is_empty(), "{name}: {} value", setting.name);
                    assert!(!setting.why.get(tier).trim().is_empty(), "{name}: {} why", setting.name);
                }
                assert!(!setting.what.trim().is_empty(), "{name}: {} what", setting.name);
            }
            count += 1;
        }
        assert!(count >= 5, "expected at least 5 presets, found {count}");
    }

    #[test]
    fn builds_quality_and_performance_then_tested() {
        let by_id = for_game(&game("steam", "1091500", "Whatever Name"), "high").expect("by id");
        let by_name = for_game(&game("epic", "abc", "Cyberpunk 2077"), "low").expect("by name");
        let ids: Vec<&str> = by_id.profiles.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["quality", "performance", "tested"]);
        assert!(by_id.optimization.is_some());
        assert!(!by_id.anchors.is_empty());

        let quality = &by_id.profiles[0];
        assert!(quality.fps.is_some() && quality.basis.is_some() && quality.built_for.is_some());
        // وضع الأداء لازم يختلف عن الجودة.
        assert_ne!(quality.fps, by_id.profiles[1].fps);

        // المختبرة تتغير حسب فئة الجهاز.
        let (high, low) = (&by_id.profiles[2], &by_name.profiles[2]);
        assert!(high.source.is_some());
        assert!(high.settings.iter().zip(&low.settings).any(|(a, b)| a.value != b.value));

        // لعبة عندها الوضعين بس، بدون مختبرة.
        let rivals = for_game(&game("steam", "2767030", "x"), "high").expect("marvel rivals");
        assert_eq!(rivals.profiles.len(), 2);
        assert!(for_game(&game("steam", "1", "No Such Game"), "high").is_none());
    }

    #[test]
    fn measurements_change_the_automatic_understanding() {
        let session = |limit: &str, avg: f64, low: f64, stutters: f64| crate::measure::Session {
            date: "2026-11-17".into(),
            exe: "game.exe".into(),
            seconds: 300.0,
            frames: 30000,
            fps_avg: avg,
            fps_low1: low,
            gpu_busy: if limit == "gpu" { 0.97 } else { 0.45 },
            limit: limit.into(),
            stutters_per_min: stutters,
            skipped_seconds: 0.0,
        };
        let hw = Hardware { gpu: "NVIDIA GeForce RTX 5080".into(), width: 2560, height: 1440, refresh: 240, ..Default::default() };
        let signals = crate::auto_preset::Signals { engine: Some("Unreal Engine"), dlss: true, size_gb: 60.0, ..Default::default() };

        let mut view = crate::auto_preset::from_signals(&signals, None, &hw, "high");
        apply_measurements(&mut view, &[session("cpu", 140.0, 110.0, 0.2)], 240);
        let opt = view.optimization.as_ref().unwrap();
        assert_eq!(opt.bottleneck, "cpu");
        assert_eq!(opt.rating, "good");
        assert!(view.anchors[0].url.is_none() && view.anchors[0].text.contains("140"));
        assert_eq!(view.profiles[0].confidence.as_deref(), Some("high"));
        assert!(view.profiles[0].settings[0].value.contains("ارفع"));
        assert!(view.profiles[1].settings.iter().any(|s| s.name == "Frame Generation"));

        let mut view = crate::auto_preset::from_signals(&signals, None, &hw, "high");
        apply_measurements(&mut view, &[session("gpu", 70.0, 30.0, 5.0)], 240);
        let opt = view.optimization.as_ref().unwrap();
        assert_eq!((opt.bottleneck.as_str(), opt.rating.as_str()), ("gpu", "bad"));
        assert!(view.profiles[1].settings[0].name.contains("DLSS"));

        // الفهم المكتوب: القياس ينضاف بس، والإعدادات المبحوثة ما تتغير.
        let mut written = for_game(&game("steam", "1091500", "x"), "high").unwrap();
        let before = written.profiles[0].settings.len();
        apply_measurements(&mut written, &[session("gpu", 120.0, 90.0, 0.0)], 240);
        assert_eq!(written.profiles[0].settings.len(), before);
        assert!(written.anchors[0].url.is_none());
    }

    #[test]
    fn expands_config_paths() {
        let g = game("steam", "1", "X");
        assert_eq!(expand(r"<install>\local_config.ini", &g), r"D:\Games\X\local_config.ini");
        let local = std::env::var("LOCALAPPDATA").unwrap();
        assert_eq!(expand(r"%LOCALAPPDATA%\Game\a.ini", &g), format!(r"{local}\Game\a.ini"));
    }

    #[test]
    fn english_presets_match_their_arabic_originals() {
        let Some(en) = BUILT_IN.get_dir("en") else { return };
        for file in en.files() {
            let name = file.path().file_name().unwrap().to_str().unwrap();
            let original = BUILT_IN.get_file(name).unwrap_or_else(|| panic!("en/{name} has no Arabic original"));
            let parse = |t: &str| serde_json::from_str::<serde_json::Value>(t).unwrap_or_else(|e| panic!("{name}: {e}"));
            let a = parse(original.contents_utf8().unwrap());
            let b = parse(file.contents_utf8().unwrap());
            assert_eq!(translation_mismatch(&a, &b, ""), None, "en/{name}");
        }
    }

    #[test]
    fn translation_check_catches_changed_numbers_and_missing_points() {
        let a: serde_json::Value = serde_json::json!({"rating": "bad", "points": ["أ", "ب"], "modes": {"quality": {"confidence": "high", "fps": "٢٤٠"}}});
        let ok = serde_json::json!({"rating": "bad", "points": ["a", "b"], "modes": {"quality": {"confidence": "high", "fps": "240"}}});
        assert_eq!(translation_mismatch(&a, &ok, ""), None);
        let fewer = serde_json::json!({"rating": "bad", "points": ["a"], "modes": {"quality": {"confidence": "high", "fps": "240"}}});
        assert!(translation_mismatch(&a, &fewer, "").is_some());
        let changed = serde_json::json!({"rating": "good", "points": ["a", "b"], "modes": {"quality": {"confidence": "high", "fps": "240"}}});
        assert!(translation_mismatch(&a, &changed, "").unwrap().contains("rating"));
    }
}

