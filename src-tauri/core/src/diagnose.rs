//! «ليش لعبتي تقطّع؟»: فحص سريع للجهاز بقواعد واضحة، بدون صلاحيات مسؤول.
//!
//! جزئين مفصولين عن قصد:
//! - `collect` يقرا حالة الجهاز (الرام، البرامج الشغالة، القرص، الشاشة، الطاقة...).
//! - `analyze` يحول الحالة لقائمة مشاكل. دالة صافية، فكل قاعدة تنختبر ببيانات وهمية
//!   بدون ما نغير شي في جهاز المستخدم.

use crate::game::Game;
use crate::hardware::{self, Hardware};
use crate::presets::Optimization;
use crate::util;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// برنامج شغال (مجمّع بالاسم، لأن المتصفحات مثلاً تفتح عشرات العمليات).
#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub name: String,
    pub memory_mb: u64,
    /// نسبة من المعالج كامل (0–100).
    pub cpu: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiskKind {
    Ssd,
    Hdd,
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiskFacts {
    pub mount: String,
    pub kind: DiskKind,
    pub free_gb: f32,
    pub total_gb: f32,
}

/// كل اللي نعرفه عن الجهاز وقت الفحص.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub hardware: Hardware,
    pub ram_total_gb: f32,
    pub ram_free_gb: f32,
    /// البرامج الشغالة غير اللعبة نفسها وغير أجزاء ويندوز اللي ما تنقفل.
    pub procs: Vec<Proc>,
    pub game_running: bool,
    pub disk: Option<DiskFacts>,
    /// GUID خطة الطاقة الحالية.
    pub power_scheme: Option<String>,
    pub on_battery: Option<bool>,
    /// None = ما عرفنا. Some(false) = ملف الصفحات مطفي.
    pub pagefile_enabled: Option<bool>,
    /// None = الإعداد مو مكتوب (ويندوز يقرر). Some(false) = مطفي صراحة.
    pub hags: Option<bool>,
    pub game_mode: Option<bool>,
    /// عمر تعريف كرت الشاشة بالأيام.
    pub driver_age_days: Option<i64>,
    pub game_name: String,
    pub optimization: Option<Optimization>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// "high" | "medium" | "low" | "info"
    pub level: &'static str,
    pub title: String,
    /// ليش يسبب تقطيع، بكلام بسيط.
    pub why: String,
    /// خطوات الحل.
    pub fix: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub game: String,
    pub game_running: bool,
    /// مرتبة من الأكثر تأثير للأقل.
    pub findings: Vec<Finding>,
    /// اللي فحصناه وطلع سليم، عشان المستخدم يعرف وش انفحص.
    pub checked: Vec<String>,
    pub took_ms: u64,
}

const POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

/// أجزاء من ويندوز ما ينفع نقول للمستخدم يقفلها.
const SYSTEM_PROCS: [&str; 16] = [
    "system idle process",
    "idle",
    "system",
    "registry",
    "memory compression",
    "secure system",
    "svchost.exe",
    "dwm.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "smss.exe",
    "msmpeng.exe",
    "mesh-launcher.exe",
];

/// برامج معروفة تاخذ من الكرت أو المعالج وهي شغالة في الخلفية: (اسم الملف، الاسم، الشرح).
const KNOWN_HEAVY: [(&str, &str, &str, &str); 4] = [
    (
        "wallpaper64.exe",
        "Wallpaper Engine",
        "يرسم خلفية متحركة بكرت الشاشة. عادة يوقف نفسه لما تلعب بشاشة كاملة، بس إذا مضبوط يكمل يشتغل فهو ياخذ من الكرت.",
        "Draws an animated wallpaper with the GPU. It usually pauses during fullscreen games, but if set to keep running it takes GPU time.",
    ),
    (
        "wallpaper32.exe",
        "Wallpaper Engine",
        "يرسم خلفية متحركة بكرت الشاشة. عادة يوقف نفسه لما تلعب بشاشة كاملة، بس إذا مضبوط يكمل يشتغل فهو ياخذ من الكرت.",
        "Draws an animated wallpaper with the GPU. It usually pauses during fullscreen games, but if set to keep running it takes GPU time.",
    ),
    (
        "obs64.exe",
        "OBS",
        "برنامج تسجيل وبث. لو شغال يسجل أو يبث، ياخذ من الكرت والمعالج.",
        "Recording and streaming software. While recording or streaming it uses the GPU and CPU.",
    ),
    (
        "obs32.exe",
        "OBS",
        "برنامج تسجيل وبث. لو شغال يسجل أو يبث، ياخذ من الكرت والمعالج.",
        "Recording and streaming software. While recording or streaming it uses the GPU and CPU.",
    ),
];

// ---------------------------------------------------------------- القراءة

/// أيام من 1970-01-01. عكس `util::iso_date`.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// "10-19-2026" (شكل ويندوز M-D-YYYY) -> أيام من 1970.
fn parse_driver_date(text: &str) -> Option<i64> {
    let mut parts = text.trim().split('-').map(|p| p.parse::<i64>().ok());
    let (m, d, y) = (parts.next()??, parts.next()??, parts.next()??);
    ((1..=12).contains(&m) && (1..=31).contains(&d) && y > 1990).then(|| days_from_civil(y, m, d))
}

fn today_days() -> i64 {
    let today = util::today();
    let mut parts = today.split('-').map(|p| p.parse::<i64>().unwrap_or(0));
    let (y, m, d) = (parts.next().unwrap_or(1970), parts.next().unwrap_or(1), parts.next().unwrap_or(1));
    days_from_civil(y, m, d)
}

fn reg_u32(hive: winreg::HKEY, path: &str, name: &str) -> Option<u32> {
    RegKey::predef(hive).open_subkey(path).ok()?.get_value(name).ok()
}

fn power_scheme() -> Option<String> {
    let value: String = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes")
        .ok()?
        .get_value("ActivePowerScheme")
        .ok()?;
    Some(value.to_lowercase())
}

fn pagefile_enabled() -> Option<bool> {
    let files: Vec<String> = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management")
        .ok()?
        .get_value("PagingFiles")
        .ok()?;
    Some(files.iter().any(|f| !f.trim().is_empty()))
}

fn game_disk(install: &str) -> Option<DiskFacts> {
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    let target = util::norm(Path::new(install));
    let gb = |bytes: u64| (bytes as f64 / 1024.0 / 1024.0 / 1024.0) as f32;
    disks
        .iter()
        .filter(|disk| {
            let mount = util::norm(disk.mount_point());
            // جذر القرص بعد `norm` يصير "c:" بدون "\".
            !mount.is_empty() && (target == mount || target.starts_with(&format!("{mount}\\")))
        })
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(|disk| DiskFacts {
            mount: disk.mount_point().to_string_lossy().into_owned(),
            kind: match disk.kind() {
                sysinfo::DiskKind::SSD => DiskKind::Ssd,
                sysinfo::DiskKind::HDD => DiskKind::Hdd,
                _ => DiskKind::Unknown,
            },
            free_gb: gb(disk.available_space()),
            total_gb: gb(disk.total_space()),
        })
}

/// البرامج الشغالة مجمّعة بالاسم، مع استهلاك المعالج خلال ثانية.
/// يرجع (البرامج، هل اللعبة نفسها شغالة).
fn processes(game: &Game, threads: u32) -> (Vec<Proc>, bool) {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut system) = System::new() else {
        return (Vec::new(), false);
    };
    let kind = ProcessRefreshKind::nothing()
        .with_memory()
        .with_cpu()
        .with_exe(UpdateKind::OnlyIfNotSet);
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    // استهلاك المعالج يتحسب من الفرق بين قراءتين.
    std::thread::sleep(Duration::from_millis(1000));
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);

    let install = game.install_path.as_deref().map(|p| util::norm(Path::new(p)));
    let launch_exe = game
        .launch
        .as_ref()
        .filter(|l| l.kind == "exe")
        .map(|l| util::norm(Path::new(&l.target)));
    let is_game = |exe: Option<&Path>| {
        let Some(exe) = exe.map(util::norm) else { return false };
        install.as_deref().is_some_and(|dir| util::is_inside(&exe, dir))
            || launch_exe.as_deref() == Some(exe.as_str())
    };

    let threads = threads.max(1) as f32;
    let mut game_running = false;
    let mut grouped: HashMap<String, Proc> = HashMap::new();
    for process in system.processes().values() {
        if is_game(process.exe()) {
            game_running = true;
            continue;
        }
        let name = process.name().to_string_lossy().into_owned();
        if SYSTEM_PROCS.contains(&name.to_lowercase().as_str()) {
            continue;
        }
        let entry = grouped.entry(name.to_lowercase()).or_insert_with(|| Proc {
            name: name.clone(),
            memory_mb: 0,
            cpu: 0.0,
        });
        entry.memory_mb += process.memory() / 1024 / 1024;
        entry.cpu += process.cpu_usage() / threads;
    }
    (grouped.into_values().collect(), game_running)
}

/// يقرا حالة الجهاز. ياخذ قريب ثانية (عشان استهلاك المعالج). ما يغير أي شي.
pub fn collect(game: &Game, optimization: Option<Optimization>) -> Facts {
    let hardware = hardware::detect();
    let (ram_total_gb, ram_free_gb) = hardware::memory();
    let (procs, game_running) = processes(game, hardware.threads);
    let driver_age_days =
        parse_driver_date(&hardware.gpu_driver_date).map(|date| today_days() - date);
    Facts {
        ram_total_gb,
        ram_free_gb,
        procs,
        game_running,
        disk: game.install_path.as_deref().and_then(game_disk),
        power_scheme: power_scheme(),
        on_battery: hardware::on_battery(),
        pagefile_enabled: pagefile_enabled(),
        hags: reg_u32(
            HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
            "HwSchMode",
        )
        .map(|v| v == 2),
        game_mode: reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\GameBar", "AutoGameModeEnabled")
            .map(|v| v != 0),
        driver_age_days,
        game_name: game.name.clone(),
        optimization,
        hardware,
    }
}

// ---------------------------------------------------------------- القواعد

fn level_rank(level: &str) -> u8 {
    match level {
        "high" => 3,
        "medium" => 2,
        "low" => 1,
        _ => 0,
    }
}

fn finding(level: &'static str, title: String, why: &str, fix: &[&str]) -> Finding {
    Finding {
        level,
        title,
        why: why.to_string(),
        fix: fix.iter().map(|s| s.to_string()).collect(),
    }
}

fn gb(value: f32) -> String {
    format!("{value:.0}")
}

/// يحول حالة الجهاز لقائمة مشاكل مرتبة، وقائمة باللي طلع سليم.
pub fn analyze(f: &Facts) -> (Vec<Finding>, Vec<String>) {
    let mut found = Vec::new();
    let mut ok = Vec::new();
    let hw = &f.hardware;

    // الشاشة
    if hw.max_refresh > 0 && hw.refresh + 5 < hw.max_refresh {
        found.push(Finding {
            level: "high",
            title: crate::trf!("شاشتك شغالة على {}Hz وهي تدعم {}Hz", "Your screen runs at {}Hz but supports {}Hz", hw.refresh, hw.max_refresh),
            why: crate::trf!(
                "مهما طلّعت اللعبة فريمات، الشاشة تعرض {} بس في الثانية. فتحس الحركة أثقل وأقل نعومة من اللي جهازك يقدر عليه.", "However many frames the game makes, the screen shows only {} per second, so motion feels heavier and less smooth than your PC can do.",
                hw.refresh
            ),
            fix: vec![
                crate::util::tr("افتح Settings من قائمة ابدأ.", "Open Settings from the Start menu.").into(),
                crate::util::tr("روح System ثم Display ثم Advanced display.", "Go to System, then Display, then Advanced display.").into(),
                crate::trf!("من Choose a refresh rate اختر {}Hz.", "Under Choose a refresh rate, pick {}Hz.", hw.max_refresh),
            ],
        });
    } else if hw.refresh > 0 {
        ok.push(crate::trf!("الشاشة: {}Hz، أعلى شي تدعمه", "Screen: {}Hz, the highest it supports", hw.refresh));
    }

    // الرام
    if f.ram_total_gb > 0.0 {
        let used = 1.0 - f.ram_free_gb / f.ram_total_gb;
        let mut top: Vec<&Proc> = f.procs.iter().filter(|p| p.memory_mb >= 300).collect();
        top.sort_by_key(|a| std::cmp::Reverse(a.memory_mb));
        let names: Vec<String> = top
            .iter()
            .take(3)
            .map(|p| crate::trf!("{} ({} ميجا)", "{} ({} MB)", p.name, p.memory_mb))
            .collect();
        if used >= 0.75 {
            let mut fix = vec![crate::util::tr("قفّل البرامج اللي ما تحتاجها وأنت تلعب.", "Close the programs you don't need while playing.").to_string()];
            if !names.is_empty() {
                fix.push(crate::trf!("أكثر شي ماكل رام الحين: {}.", "Using the most RAM right now: {}.", names.join(crate::util::tr("، ", ", "))));
            }
            fix.push(crate::util::tr("المتصفح بتبويبات كثيرة من أكثر الأشياء اللي تاكل رام.", "A browser with many tabs is one of the biggest RAM users.").into());
            found.push(Finding {
                level: if used >= 0.85 { "high" } else { "medium" },
                title: crate::trf!(
                    "الرام شبه ممتلئة: {}% مستخدمة من {} جيجا", "RAM is nearly full: {}% used of {} GB",
                    (used * 100.0).round(),
                    gb(f.ram_total_gb)
                ),
                why: crate::util::tr("لما تمتلي الرام، ويندوز ينقل أجزاء من اللعبة للقرص وهو أبطأ بمراحل، فتطلع وقفات قصيرة وأنت تلعب.", "When RAM fills up, Windows moves parts of the game to the disk, which is far slower, causing short pauses while you play.").into(),
                fix,
            });
        } else {
            ok.push(crate::trf!(
                "الرام: {}% مستخدمة من {} جيجا", "RAM: {}% used of {} GB",
                (used * 100.0).round(),
                gb(f.ram_total_gb)
            ));
        }
    }

    // برامج تاكل المعالج
    let mut busy: Vec<&Proc> = f.procs.iter().filter(|p| p.cpu >= 10.0).collect();
    busy.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
    if busy.is_empty() {
        ok.push(crate::util::tr("ما فيه برنامج في الخلفية ماكل المعالج", "No background program is hogging the CPU").into());
    } else {
        let names: Vec<String> = busy
            .iter()
            .take(3)
            .map(|p| format!("{} ({}%)", p.name, p.cpu.round()))
            .collect();
        found.push(Finding {
            level: "medium",
            title: crate::trf!("برامج في الخلفية ماكلة المعالج: {}", "Background programs using the CPU: {}", names.join(crate::util::tr("، ", ", "))),
            why: crate::util::tr("المعالج يتقاسم وقته بينها وبين اللعبة. لما تزحم عليه، اللعبة تتأخر في تجهيز الفريم الجاي وتطلع تقطيعات.", "The CPU splits its time between them and the game. When it's crowded, the game is late preparing the next frame and stutters.").into(),
            fix: vec![
                crate::util::tr("إذا ما تحتاج هالبرامج وأنت تلعب، قفّلها.", "If you don't need these programs while playing, close them.").into(),
                crate::util::tr("إذا ما تعرف وش هي، افتح Task Manager (Ctrl+Shift+Esc) وشف اسمها كامل قبل ما تقفلها.", "If you don't know what they are, open Task Manager (Ctrl+Shift+Esc) and check their full name before closing them.").into(),
            ],
        });
    }

    // برامج معروفة تاخذ من الكرت
    let mut seen = Vec::new();
    for (exe, name, why_ar, why_en) in KNOWN_HEAVY {
        let why = crate::util::tr(why_ar, why_en);
        if seen.contains(&name) || !f.procs.iter().any(|p| p.name.eq_ignore_ascii_case(exe)) {
            continue;
        }
        seen.push(name);
        found.push(finding(
            "low",
            crate::trf!("{name} شغال", "{name} is running"),
            why,
            &[crate::util::tr("إذا لاحظت تقطيع، قفّله وجرب مرة ثانية. إذا الفرق واضح، خله مقفول وأنت تلعب.", "If you notice stutter, close it and try again. If the difference is clear, keep it closed while playing.")],
        ));
    }

    // القرص
    match &f.disk {
        Some(disk) => {
            if disk.kind == DiskKind::Hdd {
                found.push(finding(
                    "high",
                    crate::trf!("اللعبة على قرص صلب قديم (HDD) في {}", "The game is on an old hard drive (HDD) at {}", disk.mount),
                    crate::util::tr("الألعاب الحديثة تحمّل أجزاء العالم وأنت تتحرك. القرص القديم بطيء عليها، فتطلع وقفات لما تدخل منطقة جديدة.", "Modern games load parts of the world as you move. An old hard drive is too slow for that, causing pauses when you enter a new area."),
                    &[
                        crate::util::tr("انقل اللعبة لقرص SSD إذا عندك.", "Move the game to an SSD if you have one."),
                        crate::util::tr("في Steam: كليك يمين على اللعبة ← Properties ← Installed Files ← Move install folder.", "In Steam: right-click the game → Properties → Installed Files → Move install folder."),
                    ],
                ));
            }
            let low_space =
                disk.total_gb > 0.0 && (disk.free_gb < 15.0 || disk.free_gb / disk.total_gb < 0.08);
            if low_space {
                found.push(finding(
                    "medium",
                    crate::trf!("القرص {} شبه ممتلئ: {} جيجا فاضية بس", "Drive {} is nearly full: only {} GB free", disk.mount, gb(disk.free_gb)),
                    crate::util::tr("اللعبة وكرت الشاشة يحتاجون مساحة يحفظون فيها ملفات مؤقتة (مثل الشيدرز). لما ما يلقون، يعيدون تجهيزها كل مرة وتطلع تقطيعات.", "The game and GPU driver need space for temporary files (like shaders). Without it they rebuild them every time, causing stutter."),
                    &[crate::util::tr("فضّي 20 جيجا على الأقل: احذف ألعاب ما تلعبها، أو شغّل Disk Cleanup.", "Free at least 20 GB: delete games you don't play, or run Disk Cleanup.")],
                ));
            }
            if disk.kind != DiskKind::Hdd && !low_space {
                let kind = if disk.kind == DiskKind::Ssd { "SSD" } else { crate::util::tr("نوعه ما انعرف", "unknown type") };
                ok.push(crate::trf!(
                    "القرص اللي عليه اللعبة: {kind}، {} جيجا فاضية", "The game's drive: {kind}, {} GB free",
                    gb(disk.free_gb)
                ));
            }
        }
        None => ok.push(crate::util::tr("القرص: ما عرفنا وين اللعبة مثبتة، فما فحصناه", "Drive: we don't know where the game is installed, so it wasn't checked").into()),
    }

    // الطاقة
    if f.on_battery == Some(true) {
        found.push(finding(
            "high",
            crate::util::tr("اللابتوب شغال على البطارية", "The laptop is running on battery").into(),
            crate::util::tr("على البطارية ويندوز وكرت الشاشة يخففون سرعتهم عشان يوفرون، فالفريمات تطيح بشكل واضح.", "On battery, Windows and the GPU slow down to save power, so the frame rate drops noticeably."),
            &[crate::util::tr("وصّل الشاحن وأنت تلعب.", "Plug in the charger while playing.")],
        ));
    }
    match f.power_scheme.as_deref() {
        Some(POWER_SAVER) => found.push(finding(
            "high",
            crate::util::tr("خطة الطاقة على توفير الطاقة (Power saver)", "The power plan is set to Power saver").into(),
            crate::util::tr("هالخطة تخفف سرعة المعالج عن قصد، فاللعبة ما تاخذ قوته كاملة.", "This plan deliberately slows the CPU, so the game doesn't get its full power."),
            &[
                crate::util::tr("اضغط Win+R واكتب powercfg.cpl واضغط Enter.", "Press Win+R, type powercfg.cpl and press Enter."),
                crate::util::tr("اختر Balanced أو High performance.", "Choose Balanced or High performance."),
            ],
        )),
        Some(HIGH_PERFORMANCE) => ok.push(crate::util::tr("خطة الطاقة: High performance", "Power plan: High performance").into()),
        Some(ULTIMATE) => ok.push(crate::util::tr("خطة الطاقة: Ultimate Performance", "Power plan: Ultimate Performance").into()),
        Some(BALANCED) => ok.push(crate::util::tr("خطة الطاقة: Balanced، وهذي كافية للألعاب", "Power plan: Balanced, which is fine for games").into()),
        _ => {}
    }

    // ملف الصفحات
    match f.pagefile_enabled {
        Some(false) => found.push(finding(
            "medium",
            crate::util::tr("ملف الصفحات (Page file) مطفي", "The page file is turned off").into(),
            crate::util::tr("بدونه، لما تمتلي الرام اللعبة ما تلقى مكان احتياطي، فتقطّع بقوة أو تطلع فجأة.", "Without it, when RAM fills up the game has no fallback space, so it stutters hard or crashes."),
            &[
                crate::util::tr("اضغط Win+R واكتب sysdm.cpl واضغط Enter.", "Press Win+R, type sysdm.cpl and press Enter."),
                crate::util::tr("روح Advanced ثم Performance Settings ثم Advanced ثم Virtual memory Change.", "Go to Advanced, then Performance Settings, then Advanced, then Virtual memory Change."),
                crate::util::tr("فعّل Automatically manage paging file size for all drives، ثم أعد تشغيل الجهاز.", "Turn on Automatically manage paging file size for all drives, then restart the PC."),
            ],
        )),
        Some(true) => ok.push(crate::util::tr("ملف الصفحات شغال", "The page file is on").into()),
        None => {}
    }

    // جدولة كرت الشاشة (يحتاجها توليد الفريمات)
    let gpu = hw.gpu.to_lowercase();
    let frame_gen_card = ["rtx 40", "rtx 50"].iter().any(|s| gpu.contains(s));
    match f.hags {
        Some(false) if frame_gen_card => found.push(finding(
            "medium",
            crate::util::tr("Hardware-accelerated GPU scheduling مطفي", "Hardware-accelerated GPU scheduling is off").into(),
            crate::util::tr("توليد الفريمات (DLSS Frame Generation) ما يشتغل بدونه، فتخسر أكبر رفعة فريمات يقدر عليها كرتك في الألعاب اللي تدعمه.", "DLSS Frame Generation doesn't work without it, so you lose the biggest frame rate boost your GPU can give in games that support it."),
            &[
                crate::util::tr("افتح Settings ثم System ثم Display ثم Graphics.", "Open Settings, then System, then Display, then Graphics."),
                crate::util::tr("اضغط Change default graphics settings وشغّل Hardware-accelerated GPU scheduling.", "Click Change default graphics settings and turn on Hardware-accelerated GPU scheduling."),
                crate::util::tr("أعد تشغيل الجهاز.", "Restart the PC."),
            ],
        )),
        Some(true) => ok.push(crate::util::tr("Hardware-accelerated GPU scheduling شغال", "Hardware-accelerated GPU scheduling is on").into()),
        _ => {}
    }

    // وضع الألعاب
    if f.game_mode == Some(false) {
        found.push(finding(
            "low",
            crate::util::tr("وضع الألعاب (Game Mode) في ويندوز مطفي", "Windows Game Mode is off").into(),
            crate::util::tr("Game Mode يمنع تحديثات ويندوز تنزل وتشتغل وأنت تلعب، ويعطي اللعبة الأولوية. تأثيره على الفريمات بسيط، بس يمنع تقطيعات مفاجئة من شغل ويندوز في الخلفية.", "Game Mode stops Windows updates from installing while you play and gives the game priority. Its effect on frame rate is small, but it prevents sudden stutters from background Windows work."),
            &[crate::util::tr("افتح Settings ثم Gaming ثم Game Mode وشغّله.", "Open Settings, then Gaming, then Game Mode, and turn it on.")],
        ));
    } else if f.game_mode == Some(true) {
        ok.push(crate::util::tr("وضع الألعاب شغال", "Game Mode is on").into());
    }

    // تعريف كرت الشاشة
    match f.driver_age_days {
        Some(age) if age > 180 => found.push(finding(
            "low",
            crate::trf!("تعريف كرت الشاشة قديم: عمره قريب {} شهور", "The GPU driver is old: about {} months", age / 30),
            crate::util::tr("التعريفات الجديدة فيها إصلاحات أداء للألعاب الجديدة، وأحياناً حلول لتقطيعات معروفة.", "New drivers include performance fixes for new games, and sometimes fixes for known stutters."),
            &[crate::util::tr("حدّث التعريف من NVIDIA App أو AMD Software، أو من موقع الشركة.", "Update the driver from the NVIDIA App or AMD Software, or from the vendor's site.")],
        )),
        Some(age) => ok.push(crate::trf!("تعريف كرت الشاشة حديث (عمره {} يوم)", "The GPU driver is recent ({} days old)", age.max(0))),
        None => {}
    }

    // اللعبة نفسها
    if let Some(opt) = &f.optimization {
        if opt.bottleneck == "cpu" {
            found.push(Finding {
                level: "info",
                title: crate::trf!("في {}، المعالج هو اللي يحد الفريمات مو كرت الشاشة", "In {}, the CPU limits the frame rate, not the GPU", f.game_name),
                why: crate::util::tr("في هاللعبة تنزيل إعدادات الرسم ما يرفع الفريمات كثير ولا يحل التقطيع، لأن الكرت أصلاً مو هو المشكلة.", "In this game, lowering graphics settings won't raise the frame rate much or fix stutter, because the GPU isn't the problem.").into(),
                fix: vec![
                    crate::util::tr("شف وضع «أداء» في لوحة اللعبة: يقول وش الإعدادات اللي تخفف عن المعالج فعلاً.", "See the Performance mode in the game's panel: it lists the settings that actually ease the CPU.").into(),
                ],
            });
        }
        if opt.rating == "bad" {
            let mut fix: Vec<String> = opt.points.iter().take(2).cloned().collect();
            if fix.is_empty() {
                fix.push(crate::util::tr("شف وضع «أداء» في لوحة اللعبة.", "See the Performance mode in the game's panel.").into());
            }
            found.push(Finding {
                level: "info",
                title: crate::trf!("في {}، جزء من التقطيع من اللعبة نفسها", "In {}, part of the stutter comes from the game itself", f.game_name),
                why: opt.summary.clone(),
                fix,
            });
        }
    }

    found.sort_by_key(|item| std::cmp::Reverse(level_rank(item.level)));
    (found, ok)
}

/// الفحص كامل. ياخذ قريب ثانية ونص.
pub fn run(game: &Game, optimization: Option<Optimization>) -> Report {
    let start = Instant::now();
    let facts = collect(game, optimization);
    let (findings, checked) = analyze(&facts);
    Report {
        game: game.name.clone(),
        game_running: facts.game_running,
        findings,
        checked,
        took_ms: start.elapsed().as_millis() as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// جهاز سليم: ولا مشكلة.
    fn healthy() -> Facts {
        Facts {
            hardware: Hardware {
                gpu: "NVIDIA GeForce RTX 5080".into(),
                refresh: 240,
                max_refresh: 240,
                ..Default::default()
            },
            ram_total_gb: 32.0,
            ram_free_gb: 20.0,
            procs: vec![Proc {
                name: "Discord.exe".into(),
                memory_mb: 1300,
                cpu: 1.0,
            }],
            game_running: true,
            disk: Some(DiskFacts {
                mount: "D:\\".into(),
                kind: DiskKind::Ssd,
                free_gb: 400.0,
                total_gb: 1000.0,
            }),
            power_scheme: Some(HIGH_PERFORMANCE.into()),
            on_battery: None,
            pagefile_enabled: Some(true),
            hags: Some(true),
            game_mode: Some(true),
            driver_age_days: Some(20),
            game_name: "Cyberpunk 2077".into(),
            optimization: None,
        }
    }

    fn titles(f: &Facts) -> Vec<(&'static str, String)> {
        analyze(f).0.into_iter().map(|x| (x.level, x.title)).collect()
    }

    #[test]
    fn healthy_machine_has_no_findings_and_lists_what_was_checked() {
        let (found, ok) = analyze(&healthy());
        assert!(found.is_empty(), "{found:?}");
        assert!(ok.len() >= 7, "{ok:?}");
    }

    #[test]
    fn each_rule_fires_on_its_own() {
        let check = |change: fn(&mut Facts), level: &str, needle: &str| {
            let mut f = healthy();
            change(&mut f);
            let found = titles(&f);
            assert!(
                found.iter().any(|(l, t)| *l == level && t.contains(needle)),
                "expected {level} '{needle}', got {found:?}"
            );
        };
        check(|f| f.hardware.refresh = 60, "high", "60Hz");
        check(|f| f.ram_free_gb = 3.0, "high", "الرام");
        check(|f| f.ram_free_gb = 7.0, "medium", "الرام");
        check(
            |f| f.procs.push(Proc { name: "chrome.exe".into(), memory_mb: 900, cpu: 25.0 }),
            "medium",
            "chrome.exe",
        );
        check(
            |f| f.procs.push(Proc { name: "wallpaper64.exe".into(), memory_mb: 200, cpu: 1.0 }),
            "low",
            "Wallpaper Engine",
        );
        check(|f| f.disk.as_mut().unwrap().kind = DiskKind::Hdd, "high", "HDD");
        check(|f| f.disk.as_mut().unwrap().free_gb = 9.0, "medium", "شبه ممتلئ");
        check(|f| f.on_battery = Some(true), "high", "البطارية");
        check(|f| f.power_scheme = Some(POWER_SAVER.into()), "high", "توفير الطاقة");
        check(|f| f.pagefile_enabled = Some(false), "medium", "Page file");
        check(|f| f.hags = Some(false), "medium", "GPU scheduling");
        check(|f| f.game_mode = Some(false), "low", "Game Mode");
        check(|f| f.driver_age_days = Some(400), "low", "تعريف");
    }

    #[test]
    fn hags_only_matters_for_frame_generation_cards() {
        let mut f = healthy();
        f.hags = Some(false);
        f.hardware.gpu = "NVIDIA GeForce RTX 3080".into();
        assert!(titles(&f).is_empty());
    }

    #[test]
    fn findings_are_sorted_and_game_notes_come_last() {
        let mut f = healthy();
        f.game_mode = Some(false);
        f.hardware.refresh = 60;
        f.ram_free_gb = 7.0;
        f.optimization = Some(Optimization {
            rating: "bad".into(),
            bottleneck: "cpu".into(),
            engine: None,
            summary: "x".into(),
            points: vec!["p1".into()],
        });
        let levels: Vec<&str> = analyze(&f).0.iter().map(|x| x.level).collect();
        assert_eq!(levels, ["high", "medium", "low", "info", "info"]);
    }

    #[test]
    fn parses_windows_driver_dates() {
        assert_eq!(parse_driver_date("1-1-2000"), Some(10_957));
        assert_eq!(parse_driver_date("1-1-1970"), None);
        assert_eq!(parse_driver_date("10-19-2026"), Some(days_from_civil(2026, 10, 19)));
        assert_eq!(days_from_civil(2026, 11, 13), 1_794_528_000 / 86_400);
        assert_eq!(parse_driver_date("garbage"), None);
        assert_eq!(parse_driver_date("13-1-2026"), None);
    }
}
