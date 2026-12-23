//! فهم تلقائي للعبة اللي ما لها ملف في `presets/` (مثل لعبة جديدة نزلت بعدين).
//!
//! يقرا مجلد اللعبة على الجهاز: المحرك، هل فيها DLSS أو توليد فريمات أو FSR أو XeSS،
//! وحجمها عشان نفرق الخفيفة من الثقيلة. ومنها يطلع وضعين عامين بثقة low.
//! ما فيه أي رقم فريمات مخترع: اللعبة الثقيلة تقول «ما نعرف بدون قياس».

use crate::game::Game;
use crate::hardware::Hardware;
use crate::pcgw;
use crate::presets::{Anchor, Optimization, PresetView, ProfileView, SettingView};
use std::fs;
use std::path::Path;

/// اللي نقدر نعرفه عن اللعبة من ملفاتها.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Signals {
    pub engine: Option<&'static str>,
    pub dlss: bool,
    pub frame_gen: bool,
    pub fsr: bool,
    pub xess: bool,
    /// حجم مجلد اللعبة بالجيجا.
    pub size_gb: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Weight {
    Light,
    Medium,
    Heavy,
}

/// Unreal يحط DLSS ثمان مجلدات تحت: Engine\Plugins\Runtime\Nvidia\DLSS\Binaries\ThirdParty\Win64.
const MAX_DEPTH: u32 = 10;

fn walk(dir: &Path, depth: u32, s: &mut Signals, bytes: &mut u64) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut names = Vec::new();
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if meta.is_dir() {
            subdirs.push(entry.path());
        } else {
            *bytes += meta.len();
            names.push(name);
        }
    }
    let has = |n: &str| names.iter().any(|x| x == n);
    for name in &names {
        if name.starts_with("nvngx_dlssg") || name.starts_with("sl.dlss_g") {
            s.frame_gen = true;
        } else if name == "nvngx_dlss.dll" {
            s.dlss = true;
        } else if name.starts_with("libxess") {
            s.xess = true;
        } else if name.contains("ffx_fsr") || name.starts_with("amd_fidelityfx") || name.starts_with("ffx_") {
            s.fsr = true;
        }
        if s.engine.is_none() {
            s.engine = match name.as_str() {
                "unityplayer.dll" => Some("Unity"),
                "love.dll" => Some("LÖVE"),
                "monogame.framework.dll" | "fna.dll" => Some("MonoGame / FNA"),
                "re_chunk_000.pak" => Some("RE Engine"),
                n if n.ends_with("-win64-shipping.exe") => Some("Unreal Engine"),
                // Godot: ملف pck بنفس اسم ملف التشغيل.
                n if n.ends_with(".exe") && has(&format!("{}.pck", n.trim_end_matches(".exe"))) => Some("Godot"),
                _ => None,
            };
        }
    }
    // نكمل للآخر حتى بعد ما نعرف الحجم: ملفات DLSS عادة في مجلد فرعي عميق
    // (bind أو Binaries\Win64). الفحص سريع لأن العدد بالملفات مو بالحجم.
    if depth == 0 {
        return;
    }
    for sub in subdirs {
        walk(&sub, depth - 1, s, bytes);
    }
}

pub fn scan(dir: &Path) -> Signals {
    let mut s = Signals::default();
    let mut bytes = 0u64;
    walk(dir, MAX_DEPTH, &mut s, &mut bytes);
    s.size_gb = (bytes as f64 / 1_073_741_824.0) as f32;
    s
}

pub fn weight(s: &Signals) -> Weight {
    let light_engine = matches!(s.engine, Some("LÖVE" | "MonoGame / FNA" | "Godot"));
    if s.size_gb < 4.0 || (light_engine && s.size_gb < 8.0) {
        Weight::Light
    } else if s.size_gb < 30.0 && !s.frame_gen {
        Weight::Medium
    } else {
        Weight::Heavy
    }
}

fn setting(name: &str, value: &str, why: &str) -> SettingView {
    SettingView {
        name: name.into(),
        menu: None,
        value: value.into(),
        what: String::new(),
        why: why.into(),
        impact: String::new(),
        verify: false,
    }
}

fn profile(id: &str, fps: &str, basis: &str, built_for: &str, settings: Vec<SettingView>) -> ProfileView {
    ProfileView {
        id: id.into(),
        fps: Some(fps.into()),
        confidence: Some("low".into()),
        basis: Some(basis.into()),
        built_for: Some(built_for.into()),
        source: None,
        settings,
    }
}

/// أحسن تقنية تكبير موجودة في اللعبة: (اسمها كإعداد، القيمة).
fn upscaler(s: &Signals) -> Option<&'static str> {
    if s.dlss {
        Some("DLSS")
    } else if s.xess {
        Some("XeSS")
    } else if s.fsr {
        Some("FSR")
    } else {
        None
    }
}

/// يبني فهم تلقائي من ملفات اللعبة. None إذا ما نعرف وين اللعبة مثبتة.
pub fn build(game: &Game, hw: &Hardware, tier: &str) -> Option<PresetView> {
    let dir = game.install_path.as_deref().map(Path::new).filter(|p| p.is_dir())?;
    let wiki = pcgw::cached(&game.id);
    let mut view = from_signals(&scan(dir), wiki.as_ref(), hw, tier);
    view.config_path = wiki
        .as_ref()
        .and_then(|w| w.config_path.as_deref())
        .map(|p| crate::presets::expand(p, game));
    view.config_exists = view.config_path.as_deref().is_some_and(|p| Path::new(p).exists());
    Some(view)
}

/// نقاط من PCGamingWiki: ملاحظات الفريمات والمشاكل اللي ما انحلت.
pub fn wiki_points(w: &pcgw::Facts) -> Vec<String> {
    let mut points = Vec::new();
    if let Some(cap) = w.frame_cap {
        points.push(crate::trf!("اللعبة مقفولة على {cap} فريم حسب PCGamingWiki.", "The game is capped at {cap} fps according to PCGamingWiki."));
    }
    if let Some(notes) = w.fps_notes.as_deref() {
        let short: String = notes.chars().take(240).collect();
        points.push(crate::trf!("PCGamingWiki عن الفريمات: {short}", "PCGamingWiki on frame rate: {short}"));
    }
    if !w.issues.is_empty() {
        let list: Vec<&str> = w.issues.iter().take(4).map(String::as_str).collect();
        points.push(crate::trf!("مشاكل معروفة ما انحلت (PCGamingWiki): {}.", "Known unresolved issues (PCGamingWiki): {}.", list.join(crate::util::tr("، ", ", "))));
    }
    points
}

pub fn from_signals(files: &Signals, wiki: Option<&pcgw::Facts>, hw: &Hardware, tier: &str) -> PresetView {
    // معلومات PCGamingWiki أدق في المحرك والتقنيات، وملفات اللعبة تكمّل اللي ناقص.
    let mut merged = files.clone();
    if let Some(w) = wiki {
        let has = |p: &str| w.upscaling.iter().any(|u| u.to_lowercase().starts_with(p));
        merged.dlss |= has("dlss");
        merged.fsr |= has("fsr");
        merged.xess |= has("xess");
        merged.frame_gen |= w.frame_gen;
    }
    let s = &merged;
    let engine_name: Option<String> = wiki
        .and_then(|w| w.engine.clone())
        .filter(|e| !e.is_empty())
        .or_else(|| s.engine.map(String::from));
    let built_for = format!("{} · {}×{}", hw.gpu.replace("NVIDIA GeForce ", ""), hw.width, hw.height);
    let res_value = format!("{}×{}", hw.width, hw.height);
    let refresh = hw.refresh.max(60);
    let cap = crate::trf!("{refresh} أو بدون حد", "{refresh} or unlimited");
    let weight = weight(s);
    let gpu = hw.gpu.to_lowercase();
    let frame_gen_card = ["rtx 40", "rtx 50"].iter().any(|c| gpu.contains(c));

    let engine = engine_name.as_deref().unwrap_or(crate::util::tr("محرك ما عرفناه", "unknown engine"));
    let game_cap = wiki.and_then(|w| w.frame_cap).filter(|&c| c < refresh);
    let mut found = vec![crate::trf!("المحرك: {engine}", "Engine: {engine}"), crate::trf!("الحجم: {:.0} جيجا", "Size: {:.0} GB", s.size_gb)];
    for (has, name) in [(s.dlss, "DLSS"), (s.frame_gen, crate::util::tr("توليد الفريمات", "frame generation")), (s.fsr, "FSR"), (s.xess, "XeSS")] {
        if has {
            found.push(name.into());
        }
    }
    let found_line = crate::trf!(
        "اللي عرفناه {}: {}.", "What we found {}: {}.",
        if wiki.is_some() { crate::util::tr("من ملفاتها ومن PCGamingWiki", "from its files and PCGamingWiki") } else { crate::util::tr("من ملفاتها", "from its files") },
        found.join(crate::util::tr("، ", ", "))
    );

    let (summary, kind) = match weight {
        Weight::Light => (crate::util::tr("لعبة خفيفة على جهازك حسب حجمها ومحركها.", "A light game for your PC, judging by its size and engine."), crate::util::tr("خفيفة", "light")),
        Weight::Medium => (crate::util::tr("لعبة متوسطة الحجم. جهازك يتحملها غالباً بإعدادات عالية.", "A mid-size game. Your PC most likely handles it on high settings."), crate::util::tr("متوسطة", "mid-size")),
        Weight::Heavy => (crate::util::tr("لعبة كبيرة وغالباً ثقيلة. الإعدادات اللي تحت عامة لأغلب الألعاب الحديثة.", "A big and probably heavy game. The settings below are general ones for most modern games."), crate::util::tr("ثقيلة", "heavy")),
    };
    let mut points = vec![
        found_line,
        crate::util::tr("هذا فهم تلقائي من ملفات اللعبة، مو من قياس. أسماء الإعدادات عامة، فدوّر على أقرب خيار بنفس المعنى في قائمة اللعبة.", "This is an automatic profile from the game's files, not from a measurement. Setting names are generic, so look for the closest option with the same meaning in the game's menu.").into(),
    ];
    if let Some(w) = wiki {
        points.extend(wiki_points(w));
    }
    if s.frame_gen && !frame_gen_card {
        points.push(crate::util::tr("اللعبة فيها توليد فريمات، بس كرتك ما يدعمه (يحتاج RTX 40 أو أحدث).", "The game has frame generation, but your GPU doesn't support it (needs RTX 40 or newer).").into());
    }

    let res = setting(crate::util::tr("الدقة (Resolution)", "Resolution"), &res_value, crate::util::tr("الدقة الأصلية لشاشتك.", "Your screen's native resolution."));
    let cap_setting = setting(crate::util::tr("حد الفريمات (Frame limit)", "Frame limit"), &cap, crate::util::tr("فوق معدل شاشتك ما تشوف فرق.", "Above your screen's refresh rate you won't see a difference."));
    let blur = setting("Motion Blur", "Off", crate::util::tr("الصورة أوضح وأنت تتحرك.", "A clearer image while moving."));
    let up = upscaler(s);
    let basis_light = crate::trf!("تقدير: لعبة {kind} وكرتك أقوى من اللي تحتاجه. ما فيه قياس.", "Estimate: a {kind} game and your GPU is stronger than it needs. Not measured.");
    let basis_heavy = crate::util::tr("ما نعرف الفريمات بدون قياس لهاللعبة بالذات. الإعدادات مبنية على اللي يثقل أغلب الألعاب الحديثة.", "The frame rate is unknown without measuring this game. The settings are based on what weighs down most modern games.");
    let basis_cap = crate::trf!("الحد من اللعبة نفسها حسب PCGamingWiki، مو من جهازك.", "The cap comes from the game itself according to PCGamingWiki, not from your PC.");

    let (quality, performance) = match weight {
        Weight::Light => (
            profile("quality", &crate::trf!("{refresh} (حد شاشتك) غالباً", "{refresh} (your screen's limit), most likely"), &basis_light, &built_for, vec![
                res.clone(),
                setting("Graphics Quality", crate::util::tr("أعلى خيار", "Highest option"), crate::util::tr("كرتك فاضي في لعبة خفيفة.", "Your GPU has room to spare in a light game.")),
                cap_setting.clone(),
            ]),
            profile("performance", &crate::trf!("{refresh} (حد شاشتك) غالباً", "{refresh} (your screen's limit), most likely"), &basis_light, &built_for, vec![
                res,
                cap_setting,
                setting("V-Sync", "Off", crate::util::tr("أقل تأخير بين الضغطة والحركة.", "Lowest delay between input and motion.")),
                blur,
            ]),
        ),
        Weight::Medium | Weight::Heavy => {
            let heavy = weight == Weight::Heavy;
            let mut q = vec![
                res.clone(),
                setting(
                    "Graphics Quality",
                    if heavy && tier != "high" { "High" } else { crate::util::tr("Ultra أو أعلى خيار", "Ultra or the highest option") },
                    crate::util::tr("ابدأ من هنا، وإذا الفريمات طلعت أقل من اللي تبي نزّل درجة.", "Start here, and if the frame rate is lower than you want, go down one step."),
                ),
            ];
            if let Some(name) = up {
                q.push(setting(name, if heavy { "Quality" } else { crate::util::tr("Off أو Quality", "Off or Quality") }, crate::util::tr("يرفع الفريمات والصورة على 1440p تبقى نظيفة.", "Raises the frame rate and the image stays clean at 1440p.")));
            }
            if s.frame_gen && frame_gen_card {
                q.push(setting("Frame Generation", "On", crate::util::tr("يضاعف الفريمات المعروضة. استخدمه إذا الحقيقية فوق 60.", "Multiplies the displayed frames. Use it if the real frame rate is above 60.")));
            }
            let mut p = vec![
                res,
                setting("Shadows", "Medium", crate::util::tr("الظلال من أثقل الإعدادات في أغلب الألعاب، والفرق وأنت تتحرك بسيط.", "Shadows are among the heaviest settings in most games, and the difference in motion is small.")),
                setting("Volumetric Fog / Volumetric Lighting", "Medium", crate::util::tr("الضباب والإضاءة الحجمية ثقيلة في أغلب الألعاب الحديثة.", "Volumetric fog and lighting are heavy in most modern games.")),
                setting("Ray Tracing", "Off", crate::util::tr("أثقل شي في أي لعبة فيها.", "The heaviest thing in any game that has it.")),
            ];
            if let Some(name) = up {
                p.push(setting(name, crate::util::tr("Quality أو Balanced", "Quality or Balanced"), crate::util::tr("أكبر رفعة فريمات بعد Ray Tracing.", "The biggest frame rate gain after Ray Tracing.")));
            }
            if s.frame_gen && frame_gen_card {
                p.push(setting("Frame Generation", "On", crate::util::tr("عشان توصل لحد شاشتك.", "To reach your screen's limit.")));
            }
            p.push(blur);
            let fps = if heavy { crate::util::tr("ما نعرف بدون قياس", "Unknown without a measurement") } else { crate::util::tr("غالباً فوق 120", "Most likely above 120") };
            let basis = if heavy { basis_heavy.to_string() } else { basis_light.clone() };
            (
                profile("quality", fps, &basis, &built_for, q),
                profile("performance", fps, &basis, &built_for, p),
            )
        }
    };

    // لعبة مقفولة تحت معدل الشاشة: الرقم معروف من الحد نفسه.
    let (mut quality, mut performance) = (quality, performance);
    if let Some(cap) = game_cap {
        for p in [&mut quality, &mut performance] {
            p.fps = Some(crate::trf!("{cap} (حد اللعبة)", "{cap} (game's cap)"));
            p.basis = Some(basis_cap.clone());
            p.confidence = Some("medium".into());
        }
    }
    if wiki.and_then(|w| w.ray_tracing) == Some(false) {
        performance.settings.retain(|x| x.name != "Ray Tracing");
    }

    PresetView {
        tier: tier.to_string(),
        config_path: None,
        config_exists: false,
        config_note: None,
        optimization: Some(Optimization {
            rating: "unknown".into(),
            bottleneck: "unknown".into(),
            engine: engine_name.clone(),
            summary: summary.into(),
            points,
        }),
        anchors: wiki
            .map(|w| {
                vec![Anchor {
                    text: crate::trf!("صفحة {} في PCGamingWiki: المحرك والتقنيات وحد الفريمات والمشاكل المعروفة.", "{}'s PCGamingWiki page: engine, technologies, frame cap and known issues.", w.page),
                    url: Some(w.url.clone()),
                }]
            })
            .unwrap_or_default(),
        profiles: vec![quality, performance],
        auto: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mesh-auto-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn hw() -> Hardware {
        Hardware {
            gpu: "NVIDIA GeForce RTX 5080".into(),
            width: 2560,
            height: 1440,
            refresh: 240,
            ..Default::default()
        }
    }

    #[test]
    fn reads_engine_and_upscalers_from_files() {
        let dir = temp("unreal");
        fs::create_dir_all(dir.join("Game").join("Binaries").join("Win64")).unwrap();
        for f in ["Game-Win64-Shipping.exe", "nvngx_dlss.dll", "nvngx_dlssg.dll", "libxess.dll"] {
            fs::write(dir.join("Game").join("Binaries").join("Win64").join(f), b"x").unwrap();
        }
        let s = scan(&dir);
        assert_eq!(s.engine, Some("Unreal Engine"));
        assert!(s.dlss && s.frame_gen && s.xess && !s.fsr);

        let godot = temp("godot");
        fs::write(godot.join("MyGame.exe"), b"x").unwrap();
        fs::write(godot.join("MyGame.pck"), b"x").unwrap();
        fs::write(godot.join("other.pck"), b"x").unwrap();
        assert_eq!(scan(&godot).engine, Some("Godot"));

        // ملف pck بدون exe بنفس الاسم ما يكفي (A Plague Tale فيها pck وهي مو Godot).
        let not_godot = temp("pck");
        fs::write(not_godot.join("Game.exe"), b"x").unwrap();
        fs::write(not_godot.join("data.pck"), b"x").unwrap();
        assert_eq!(scan(&not_godot).engine, None);

        for d in [dir, godot, not_godot] {
            fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn weight_from_size_and_engine() {
        let s = |gb: f32, engine: Option<&'static str>, frame_gen: bool| Signals {
            engine,
            size_gb: gb,
            frame_gen,
            ..Default::default()
        };
        assert_eq!(weight(&s(1.0, Some("Unity"), false)), Weight::Light);
        assert_eq!(weight(&s(6.0, Some("Godot"), false)), Weight::Light);
        assert_eq!(weight(&s(12.0, Some("Unity"), false)), Weight::Medium);
        assert_eq!(weight(&s(12.0, Some("Unreal Engine"), true)), Weight::Heavy);
        assert_eq!(weight(&s(80.0, None, false)), Weight::Heavy);
    }

    #[test]
    fn heavy_game_never_invents_fps_and_uses_its_upscaler() {
        let signals = Signals {
            engine: Some("Unreal Engine"),
            dlss: true,
            frame_gen: true,
            size_gb: 90.0,
            ..Default::default()
        };
        let view = from_signals(&signals, None, &hw(), "high");
        assert!(view.auto);
        assert_eq!(view.profiles.len(), 2);
        for p in &view.profiles {
            assert_eq!(p.confidence.as_deref(), Some("low"));
            assert_eq!(p.fps.as_deref(), Some("ما نعرف بدون قياس"));
            assert!(p.settings.iter().any(|x| x.name == "DLSS"));
            assert!(p.settings.iter().any(|x| x.name == "Frame Generation"));
        }

        // كرت ما يدعم توليد الفريمات: ما نقترحه، ونقول ليش.
        let mut old = hw();
        old.gpu = "NVIDIA GeForce RTX 3080".into();
        let view = from_signals(&signals, None, &old, "high");
        assert!(view.profiles.iter().all(|p| p.settings.iter().all(|x| x.name != "Frame Generation")));
        assert!(view.optimization.unwrap().points.iter().any(|p| p.contains("RTX 40")));
    }

    #[test]
    fn wiki_facts_fill_gaps_and_set_caps() {
        let files = Signals { engine: Some("Unity"), size_gb: 2.0, ..Default::default() };
        let wiki = pcgw::Facts {
            page: "Stardew Valley".into(),
            url: "https://www.pcgamingwiki.com/wiki/Stardew_Valley".into(),
            engine: Some("MonoGame".into()),
            upscaling: vec!["DLSS 4".into()],
            frame_cap: Some(60),
            issues: vec!["Some bug".into()],
            ..Default::default()
        };
        let view = from_signals(&files, Some(&wiki), &hw(), "high");
        let opt = view.optimization.as_ref().unwrap();
        assert_eq!(opt.engine.as_deref(), Some("MonoGame"));
        assert!(opt.points.iter().any(|p| p.contains("مقفولة على 60")));
        assert!(opt.points.iter().any(|p| p.contains("Some bug")));
        assert_eq!(view.anchors.len(), 1);
        for p in &view.profiles {
            assert_eq!(p.fps.as_deref(), Some("60 (حد اللعبة)"));
            assert_eq!(p.confidence.as_deref(), Some("medium"));
        }
        // حد فوق معدل الشاشة ما يأثر.
        let high_cap = pcgw::Facts { frame_cap: Some(500), ..wiki };
        let view = from_signals(&files, Some(&high_cap), &hw(), "high");
        assert!(view.profiles.iter().all(|p| p.confidence.as_deref() == Some("low")));
    }
}
