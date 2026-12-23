//! القياس وأنت تلعب: PresentMon من Intel يسجل وقت كل فريم، ومنه نحسب متوسط الفريمات،
//! وأقل 1%، والتقطيعات، ووش اللي يحد الفريمات (المعالج أو الكرت أو قفل الفريمات).
//!
//! يحتاج حساب المستخدم في مجموعة «Performance Log Users» (مرة وحدة)، وإلا PresentMon يرفض.
//! أعمدة الـ CSV (`--v2_metrics`) انفحصت على PresentMon 2.6.0:
//! FrameTime و GPUBusy بالمللي ثانية لكل فريم.
//!
//! نقيس الجلسة كاملة (لين تنقفل اللعبة أو 40 دقيقة)، ثم نقسمها لقطع 30 ثانية ونشيل القوائم
//! والتحميل ونحسب الأرقام من اللعب بس. انضبطت على ماتش Marvel Rivals كامل (2026-11-17):
//! القوائم الكرت فيها ~25% واللعب ~80%، والتحميل فيه فريمات أطول من 400ms.

use crate::game::Game;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::BufRead;
use std::ops::Range;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const FILE: &str = "measurements.json";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// ننتظر شوي بعد ما تفتح اللعبة عشان تجهز نافذتها.
const WARMUP: Duration = Duration::from_secs(10);
/// أقصى مدة للقياس. يوقف قبلها إذا انقفلت اللعبة.
const CAPTURE_SECS: u32 = 2400;
/// أقل عدد فريمات عشان نعتبر القياس صالح.
const MIN_FRAMES: usize = 300;
/// أقل وقت لعب عشان نحفظ القياس. لعبة انفتحت ثواني (شاشة البداية بس) ما تعطي رقم يعتمد عليه.
const MIN_SECONDS: f64 = 60.0;
/// طول القطعة اللي نحكم عليها: لعب أو قوائم.
const WINDOW_MS: f64 = 30_000.0;
/// فريم أطول من كذا = شاشة تحميل.
const LOADING_MS: f64 = 400.0;
/// أقل من كذا قطع (دقيقتين) ما نفصل، ناخذ الجلسة كلها.
const MIN_WINDOWS: usize = 4;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    /// YYYY-MM-DD
    pub date: String,
    pub exe: String,
    /// ثواني اللعب المحسوبة (بدون القوائم والتحميل).
    pub seconds: f64,
    pub frames: usize,
    pub fps_avg: f64,
    /// الفريمات في أبطأ 1% من الوقت.
    pub fps_low1: f64,
    /// وسيط (وقت شغل الكرت ÷ وقت الفريم). قريب 1 = الكرت هو الحد.
    pub gpu_busy: f64,
    /// "gpu" | "cpu" | "cap"
    pub limit: String,
    /// فريمات أطول من 2.5 ضعف الوسيط، لكل دقيقة.
    pub stutters_per_min: f64,
    /// ثواني القوائم والتحميل اللي انشالت من القياس.
    #[serde(default)]
    pub skipped_seconds: f64,
}

struct Frame {
    ms: f64,
    /// وقت شغل الكرت ÷ وقت الفريم.
    busy: Option<f64>,
}

/// القياس اختياري: PresentMon (أداة Intel) يجي مع المثبّت جنب البرنامج، والقياس يشتغل بس لو فعّلته.
/// (قبل كان يتحمّل لمجلد البيانات لما تفعّله، و Defender اعتبر «برنامج حمّل ملف تشغيل وشغّله مخفي
/// يوقف جلسات تتبّع ويندوز» سلوك مشبوه وحذف البرنامج، 24 نوفمبر. فرجع يجي مع المثبّت.)
const MEASURING: &str = "measuring.json";

/// PresentMon اللي كان يتحمّل (النسخ من 24 نوفمبر): ينشال أول ما يشتغل البرنامج.
pub fn remove_downloaded_copy() {
    if let Ok(dir) = util::data_dir() {
        let tools = dir.join("tools");
        let _ = std::fs::remove_file(tools.join("PresentMon.exe"));
        let _ = std::fs::remove_file(tools.join("PresentMon.download"));
        let _ = std::fs::remove_dir(tools);
    }
}

/// يشغّل أو يوقف القياس.
pub fn set_measuring(on: bool) -> Result<(), String> {
    if on && find_presentmon().is_none() {
        return Err(util::tr("ما لقيت PresentMon جنب البرنامج. ثبّت البرنامج من جديد.", "PresentMon wasn't found next to the launcher. Reinstall the launcher.").into());
    }
    util::write_json(MEASURING, &on)
}

/// القياس مفعّل؟ (فعّلته، و PresentMon موجود)
pub fn measuring_enabled() -> bool {
    util::read_json::<bool>(MEASURING).unwrap_or(false) && find_presentmon().is_some()
}

/// يلقى PresentMon: جنب البرنامج (يجي مع المثبّت)، أو في `tools/presentmon` في مجلد المشروع (وقت التطوير).
pub fn find_presentmon() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent()?.to_path_buf();
    for _ in 0..6 {
        for candidate in [
            dir.join("PresentMon.exe"),
            dir.join("tools").join("presentmon").join("PresentMon-2.6.0-x64.exe"),
        ] {
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        dir = dir.parent()?.to_path_buf();
    }
    None
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i.min(sorted.len() - 1)]
}

/// يقرا فريمات ملف تشغيل واحد من CSV حق PresentMon.
fn parse<S: AsRef<str>>(mut lines: impl Iterator<Item = S>, exe: &str) -> Option<Vec<Frame>> {
    // من مخرجات PresentMon المباشرة ممكن يجي سطر تحذير قبل العناوين.
    let first = lines.find(|l| l.as_ref().contains("Application") && l.as_ref().contains("FrameTime"))?;
    let header: Vec<&str> = first.as_ref().trim_start_matches('\u{feff}').split(',').collect();
    let col = |name: &str| header.iter().position(|h| *h == name);
    let (app, frame_time, gpu_busy) = (col("Application")?, col("FrameTime")?, col("GPUBusy")?);
    let mut frames = Vec::new();
    for line in lines {
        let cells: Vec<&str> = line.as_ref().split(',').collect();
        if !cells.get(app).is_some_and(|a| a.eq_ignore_ascii_case(exe)) {
            continue;
        }
        let Some(ms) = cells.get(frame_time).and_then(|v| v.parse::<f64>().ok()).filter(|v| *v > 0.0) else {
            continue;
        };
        let busy = cells.get(gpu_busy).and_then(|v| v.parse::<f64>().ok()).map(|gb| (gb / ms).min(1.5));
        frames.push(Frame { ms, busy });
    }
    Some(frames)
}

fn median_busy(frames: &[Frame]) -> f64 {
    let mut busy: Vec<f64> = frames.iter().filter_map(|f| f.busy).collect();
    if busy.is_empty() {
        return 0.0;
    }
    busy.sort_by(f64::total_cmp);
    percentile(&busy, 0.5)
}

/// قطع الجلسة (30 ثانية) اللي هي لعب فعلي. نشيل:
/// - قطع فيها تحميل (فريم أطول من 400ms) والقطعة اللي بعدها (اختيار الشخصية وبداية الجولة).
/// - قطع الكرت فيها أقل من 60% من شغله المعتاد (القوائم وشاشات النهاية مقفولة وخفيفة).
///
/// اللعبة اللي كلها نفس الحال (مثل لعبة مقفولة على حد الشاشة) تنحسب كاملة.
fn gameplay_windows(frames: &[Frame]) -> Vec<Range<usize>> {
    let all = std::iter::once(0..frames.len()).collect();
    let mut windows = Vec::new();
    let (mut start, mut elapsed) = (0, 0.0);
    for (i, frame) in frames.iter().enumerate() {
        elapsed += frame.ms;
        if elapsed >= WINDOW_MS {
            windows.push(start..i + 1);
            (start, elapsed) = (i + 1, 0.0);
        }
    }
    if start < frames.len() {
        windows.push(start..frames.len());
    }
    if windows.len() < MIN_WINDOWS {
        return all;
    }
    let busy: Vec<f64> = windows.iter().map(|w| median_busy(&frames[w.clone()])).collect();
    let loading: Vec<bool> = windows.iter().map(|w| frames[w.clone()].iter().any(|f| f.ms > LOADING_MS)).collect();
    let fps: Vec<f64> = windows
        .iter()
        .map(|w| {
            let ms: f64 = frames[w.clone()].iter().map(|f| f.ms).sum();
            1000.0 * w.len() as f64 / ms
        })
        .collect();
    let mut sorted = busy.clone();
    sorted.sort_by(f64::total_cmp);
    let threshold = percentile(&sorted, 0.75) * 0.6;
    let mut sorted_fps = fps.clone();
    sorted_fps.sort_by(f64::total_cmp);
    let typical_fps = percentile(&sorted_fps, 0.5);
    // القائمة = الكرت أخف بكثير *و* الفريمات غير عن اللعب. في لعبة مقفولة (Devil May Cry 5 على 240)
    // المشهد الخفيف يظل لعب، لأن الفريمات نفسها.
    let menu = |i: usize| busy[i] < threshold && (fps[i] / typical_fps - 1.0).abs() > 0.1;
    let kept: Vec<Range<usize>> = windows
        .iter()
        .enumerate()
        .filter(|(i, _)| !loading[*i] && !(*i > 0 && loading[i - 1]) && !menu(*i))
        .map(|(_, w)| w.clone())
        .collect();
    if kept.iter().map(|w| w.len()).sum::<usize>() < MIN_FRAMES {
        all
    } else {
        kept
    }
}

/// يحسب القياس من CSV حق PresentMon لملف تشغيل واحد. دالة صافية.
pub fn analyze_csv(csv: &str, exe: &str, refresh: u32, date: &str) -> Option<Session> {
    analyze(parse(csv.lines(), exe)?, exe, refresh, date)
}

/// مثل `analyze_csv` بس يقرا الملف سطر سطر (جلسة 40 دقيقة ممكن توصل 100 ميجا).
pub fn analyze_file(path: &Path, exe: &str, refresh: u32, date: &str) -> Option<Session> {
    let file = std::fs::File::open(path).ok()?;
    let lines = std::io::BufReader::new(file).lines().map_while(Result::ok);
    analyze(parse(lines, exe)?, exe, refresh, date)
}

fn analyze(all: Vec<Frame>, exe: &str, refresh: u32, date: &str) -> Option<Session> {
    if all.len() < MIN_FRAMES {
        return None;
    }
    let total_ms: f64 = all.iter().map(|f| f.ms).sum();
    let frames: Vec<&Frame> = gameplay_windows(&all).into_iter().flat_map(|w| &all[w]).collect();

    let played_ms: f64 = frames.iter().map(|f| f.ms).sum();
    let mut sorted: Vec<f64> = frames.iter().map(|f| f.ms).collect();
    sorted.sort_by(f64::total_cmp);
    let median = percentile(&sorted, 0.5);
    let fps_avg = 1000.0 * frames.len() as f64 / played_ms;
    let fps_low1 = 1000.0 / percentile(&sorted, 0.99);
    let mut busy: Vec<f64> = frames.iter().filter_map(|f| f.busy).collect();
    busy.sort_by(f64::total_cmp);
    let gpu_busy = if busy.is_empty() { 0.0 } else { percentile(&busy, 0.5) };
    let stutters = frames.iter().filter(|f| f.ms > median * 2.5 && f.ms > 25.0).count();

    // أوقات الفريمات ثابتة جداً حول رقم واحد = قفل فريمات (من اللعبة أو الشاشة).
    let spread = percentile(&sorted, 0.9) / percentile(&sorted, 0.1);
    // وصلت حد الشاشة والكرت فاضي = الحد من الشاشة أو V-Sync، حتى لو الفريمات تتذبذب
    // (شاشات التحميل والتنقل تخرب الثبات). انقاس على Silksong: 232 من 240 والكرت 16%.
    let at_refresh = fps_avg >= refresh as f64 * 0.95 && gpu_busy < 0.8;
    let capped = at_refresh || (spread < 1.15 && gpu_busy < 0.8);
    let limit = if capped {
        "cap"
    } else if gpu_busy >= 0.85 {
        "gpu"
    } else {
        "cpu"
    };
    let round1 = |v: f64| (v * 10.0).round() / 10.0;

    Some(Session {
        date: date.into(),
        exe: exe.into(),
        seconds: round1(played_ms / 1000.0),
        frames: frames.len(),
        fps_avg: round1(fps_avg),
        fps_low1: round1(fps_low1),
        gpu_busy: (gpu_busy * 100.0).round() / 100.0,
        limit: limit.into(),
        stutters_per_min: round1(stutters as f64 / (played_ms / 60_000.0)),
        skipped_seconds: round1((total_ms - played_ms) / 1000.0),
    })
}

/// يشغل PresentMon على ملف تشغيل واحد ويكتب الـ CSV في `out`. يوقف إذا انقفلت اللعبة.
/// `pid`: إذا موجود نقيس هالعملية بالضبط، وإلا كل عملية بنفس اسم الملف.
pub fn capture(presentmon: &Path, exe: &str, pid: Option<u32>, seconds: u32, out: &Path) -> Result<(), String> {
    let pid_text = pid.map(|p| p.to_string()).unwrap_or_default();
    let target: [&str; 2] = match pid {
        Some(_) => ["--process_id", &pid_text],
        None => ["--process_name", exe],
    };
    // اسم جلسة لكل عملية، عشان قياس لعبتين مع بعض ما يوقف واحد الثاني.
    let session = session_name(pid.unwrap_or(0));
    let _ = std::fs::remove_file(out);
    let mut child = Command::new(presentmon)
        .args(target)
        .args(["--v2_metrics", "--no_console_stats", "--terminate_after_timed", "--terminate_on_proc_exit"])
        .args(["--timed", &seconds.to_string(), "--session_name", &session])
        .arg("--output_file")
        .arg(out)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| crate::trf!("ما قدرت أشغل PresentMon: {e}", "Couldn't start PresentMon: {e}"))?;
    // `--terminate_on_proc_exit` ما يوقف دايماً (انجرب 2026-11-17: لعبتين انقفلت بالقوة وظل يسجل)،
    // فنراقب اللعبة بنفسنا ونوقف الجلسة لما تنقفل.
    if let Some(pid) = pid {
        loop {
            std::thread::sleep(Duration::from_secs(5));
            if child.try_wait().ok().flatten().is_some() {
                break;
            }
            if !alive(pid) {
                std::thread::sleep(Duration::from_secs(2));
                let _ = Command::new(presentmon)
                    .args(["--terminate_existing_session", "--session_name", &session])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
                break;
            }
        }
    }
    let status = child.wait_with_output().map_err(|e| crate::trf!("PresentMon وقف بخطأ: {e}", "PresentMon stopped with an error: {e}"))?;
    if std::fs::metadata(out).map(|m| m.len()).unwrap_or(0) == 0 {
        let err = String::from_utf8_lossy(&status.stderr).to_lowercase()
            + &String::from_utf8_lossy(&status.stdout).to_lowercase();
        return Err(if err.contains("access denied") {
            crate::util::tr("PresentMon يحتاج حسابك في مجموعة Performance Log Users", "PresentMon needs your account in the Performance Log Users group").into()
        } else {
            crate::util::tr("PresentMon ما سجل أي فريم", "PresentMon recorded no frames").into()
        });
    }
    Ok(())
}

/// اسم جلسة القياس: مختلف كل مرة، عشان ما نحتاج نوقف أي جلسة موجودة (Defender يعتبر إيقاف
/// جلسات التتبّع سلوك مشبوه). نوقف بس جلستنا لما اللعبة تنقفل.
fn session_name(pid: u32) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("MeshLauncherMeasure{pid}x{now}")
}

/// مجموعة «Performance Log Users» بمعرّفها الثابت (اسمها يتغير مع لغة ويندوز).
const PERF_LOG_USERS: &str = "S-1-5-32-559";

/// أمر يضيف الحساب لمجموعة القياس. داخل '...' في PowerShell، علامة ' تنكتب ''. دالة صافية.
fn admin_group_command(member: &str) -> String {
    let member = member.replace('\'', "''");
    format!("Add-LocalGroupMember -SID {PERF_LOG_USERS} -Member '{member}' -ErrorAction SilentlyContinue")
}

/// هل حساب المستخدم يقدر يقيس الحين؟ (العضوية تشتغل بعد تسجيل خروج ودخول.)
pub fn has_permission() -> bool {
    // المسار كامل: لو Git مثبت، فيه whoami ثاني في PATH ما يفهم /groups.
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    Command::new(std::path::Path::new(&system).join("System32").join("whoami.exe"))
        .arg("/groups")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(PERF_LOG_USERS))
}

/// يضيف حساب المستخدم للمجموعة. ويندوز يطلب موافقة المدير (UAC)، والمستخدم هو اللي يوافق.
/// نكتب اسم الحساب في السكربت قبل الرفع، لأن نافذة المدير ممكن تكون بحساب ثاني.
pub fn fix_permission() -> Result<(), String> {
    let domain = std::env::var("USERDOMAIN").map_err(|e| e.to_string())?;
    let user = std::env::var("USERNAME").map_err(|e| e.to_string())?;
    // الأمر ينرسل مباشرة، بدون ملف سكربت مؤقت (برنامج ثاني كان يقدر يبدّله قبل ما توافق على صلاحية المدير).
    let command = admin_group_command(&format!(r"{domain}\{user}"));
    let status = Command::new("powershell")
        .args(["-NoProfile", "-Command"])
        .arg(format!(
            "Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile','-Command','{}'",
            command.replace('\'', "''")
        ))
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(crate::util::tr("ما تمت الموافقة على صلاحية المدير", "Administrator approval was not given").into())
    }
}

/// مثل `capture` بس بدون أي ملف: PresentMon يرسل الفريمات للبرنامج مباشرة (`--output_stdout`)،
/// ونحتفظ برقمين بس لكل فريم في الذاكرة (قريب 10 ميجا لـ 40 دقيقة). ما فيه أي كتابة على القرص.
fn capture_frames(presentmon: &Path, exe: &str, pid: u32, seconds: u32) -> Result<Vec<Frame>, String> {
    use std::process::Stdio;
    let session = session_name(pid);
    let mut child = Command::new(presentmon)
        .args(["--process_id", &pid.to_string()])
        .args(["--v2_metrics", "--no_console_stats", "--terminate_after_timed", "--terminate_on_proc_exit"])
        .args(["--timed", &seconds.to_string(), "--session_name", &session])
        .arg("--output_stdout")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| crate::trf!("ما قدرت أشغل PresentMon: {e}", "Couldn't start PresentMon: {e}"))?;
    let stdout = child.stdout.take().ok_or("PresentMon stdout")?;
    let exe_name = exe.to_string();
    let reader = std::thread::spawn(move || {
        let lines = std::io::BufReader::new(stdout).lines().map_while(Result::ok);
        parse(lines, &exe_name).unwrap_or_default()
    });
    // `--terminate_on_proc_exit` ما يوقف دايماً، فنراقب اللعبة بنفسنا ونوقف الجلسة لما تنقفل.
    loop {
        std::thread::sleep(Duration::from_secs(5));
        if child.try_wait().ok().flatten().is_some() {
            break;
        }
        if !alive(pid) {
            std::thread::sleep(Duration::from_secs(2));
            let _ = Command::new(presentmon)
                .args(["--terminate_existing_session", "--session_name", &session])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            break;
        }
    }
    let output = child.wait_with_output().map_err(|e| crate::trf!("PresentMon وقف بخطأ: {e}", "PresentMon stopped with an error: {e}"))?;
    let frames = reader.join().unwrap_or_default();
    if frames.is_empty() {
        let err = String::from_utf8_lossy(&output.stderr).to_lowercase();
        return Err(if err.contains("access denied") {
            crate::util::tr("PresentMon يحتاج حسابك في مجموعة Performance Log Users", "PresentMon needs your account in the Performance Log Users group").into()
        } else {
            crate::util::tr("PresentMon ما سجل أي فريم", "PresentMon recorded no frames").into()
        });
    }
    Ok(frames)
}

/// يقيس عملية لعدد ثواني ويرجع النتيجة بدون حفظ (للتجربة).
pub fn measure_for(exe: &str, pid: u32, seconds: u32, refresh: u32) -> Result<Session, String> {
    let presentmon = find_presentmon().ok_or("PresentMon not found")?;
    let frames = capture_frames(&presentmon, exe, pid, seconds)?;
    analyze(frames, exe, refresh, "now").ok_or_else(|| "too few frames".to_string())
}

fn store() -> BTreeMap<String, Vec<Session>> {
    util::read_json(FILE).unwrap_or_default()
}

const MODE_FILE: &str = "measure-mode.json";
const REQUESTS_FILE: &str = "measure-requests.json";

/// متى نقيس: كل مرة، أو مرة وحدة لكل لعبة (الوضع يختلف: مثلاً تلعب وأنت تبث لأخوياك).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct MeasureMode {
    pub once: bool,
}

pub fn mode() -> MeasureMode {
    util::read_json(MODE_FILE).unwrap_or_default()
}

pub fn set_mode(mode: &MeasureMode) -> Result<(), String> {
    util::write_json(MODE_FILE, mode)
}

/// الألعاب اللي المستخدم طلب تنقاس جلستها الجاية.
pub fn requested() -> Vec<String> {
    util::read_json(REQUESTS_FILE).unwrap_or_default()
}

/// «قِس المرة الجاية» (أو إلغاؤه).
pub fn request(game_id: &str, on: bool) -> Result<(), String> {
    let mut list = requested();
    list.retain(|id| id != game_id);
    if on {
        list.push(game_id.to_string());
    }
    util::write_json(REQUESTS_FILE, &list)
}

/// نقيس هالجلسة؟ دالة صافية: كل مرة، أو (مرة وحدة) لو ما فيه قياس، أو انطلب، أو فيه تطبيق يحتاج تأكيد.
pub fn decide(once: bool, has_measurement: bool, requested: bool, waiting_check: bool) -> bool {
    !once || !has_measurement || requested || waiting_check
}

pub fn should_measure(game_id: &str) -> bool {
    decide(
        mode().once,
        !sessions(game_id).is_empty(),
        requested().iter().any(|id| id == game_id),
        crate::apply::waiting_check(game_id),
    )
}

/// كل قياسات كل الألعاب.
pub fn all_sessions() -> BTreeMap<String, Vec<Session>> {
    store()
}

/// كل قياسات اللعبة، الأحدث آخر.
pub fn sessions(game_id: &str) -> Vec<Session> {
    let mut list = store().remove(game_id).unwrap_or_default();
    // قياسات لعبة في الخلفية انحفظت قبل هالقاعدة: ما نعتمد عليها.
    list.retain(looks_like_play);
    // قياسات قديمة انحفظت قبل قاعدة «حد الشاشة»: نصححها وقت القراءة.
    let refresh = crate::hardware::display().2;
    for s in &mut list {
        if s.limit == "cpu" && refresh > 0 && s.fps_avg >= refresh as f64 * 0.95 && s.gpu_busy < 0.8 {
            s.limit = "cap".into();
        }
    }
    list
}

/// برامج مساعدة في مجلد اللعبة (لانشر اللعبة، تقارير الأعطال، الحماية...). مو هي اللعبة، فما نقيسها
/// ولا نعتبر اللعبة شغالة بسببها. مثال: Marvel Rivals يفتح `MarvelRivals_Launcher.exe` قبل اللعبة.
pub fn helper_process(name: &str) -> bool {
    let n = name.to_lowercase();
    ["launcher", "crash", "report", "qtwebengine", "unins", "diagnose", "upload", "capturepro", "anticheat", "be_service", "setup", "redist"]
        .iter()
        .any(|w| n.contains(w))
}

/// برامج من مكتبة Steam مو ألعاب (Wallpaper Engine يشتغل طول الوقت، و SteamVR أداة): ما نقيسها،
/// ولا نحسب لها وقت لعب، ولا تطلع في صفوف الألعاب.
const ALWAYS_ON: [&str; 2] = ["steam:431960", "steam:250820"]; // Wallpaper Engine, SteamVR

/// برنامج يشتغل طول الوقت (مو لعبة)؟ ما يطلع في «آخر ألعابك» ولا في «سنتك في الألعاب».
pub fn always_on(game_id: &str) -> bool {
    ALWAYS_ON.contains(&game_id)
}

/// الألعاب الشغالة الحين من المكتبة: (اللعبة، رقم العملية، اسم ملف التشغيل).
/// لكل لعبة ناخذ أكبر عملية في مجلدها (اللانشرات والمساعدات الصغيرة ما نبيها).
pub fn detect_running(games: &[Game]) -> Vec<(Game, u32, String)> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    // نفس القائمة تعيش بين كل فحص والثاني (كل 5 ثواني): البرامج اللي ما تغيرت ما نسأل ويندوز عن مسارها من
    // جديد، واللي انقفلت تنشال لحالها.
    static PROCESSES: std::sync::Mutex<Option<System>> = std::sync::Mutex::new(None);
    let Ok(mut guard) = PROCESSES.lock() else { return Vec::new() };
    if guard.is_none() {
        let Ok(fresh) = System::new() else { return Vec::new() };
        *guard = Some(fresh);
    }
    let Some(system) = guard.as_mut() else { return Vec::new() };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory().with_exe(UpdateKind::OnlyIfNotSet),
    );
    let installs: Vec<(&Game, String)> = games
        .iter()
        .filter_map(|g| g.install_path.as_deref().map(|p| (g, util::norm(Path::new(p)))))
        .filter(|(_, dir)| dir.len() > 3)
        .collect();
    let mut best: BTreeMap<String, (u64, u32, String, Game)> = BTreeMap::new();
    for (pid, process) in system.processes() {
        let Some(exe) = process.exe().map(util::norm) else { continue };
        let Some((game, _)) = installs.iter().find(|(_, dir)| util::is_inside(&exe, dir)) else { continue };
        // برامج شغالة طول الوقت (مثل Wallpaper Engine): تطلع في المكتبة، بس مو «لعبة شغالة».
        if ALWAYS_ON.contains(&game.id.as_str()) {
            continue;
        }
        if helper_process(&process.name().to_string_lossy()) {
            continue;
        }
        let memory = process.memory();
        let entry = best.entry(game.id.clone()).or_insert((0, 0, String::new(), (*game).clone()));
        if memory > entry.0 {
            *entry = (memory, pid.as_u32(), process.name().to_string_lossy().into_owned(), (*game).clone());
        }
    }
    best.into_values().map(|(_, pid, exe, game)| (game, pid, exe)).collect()
}

/// هل العملية لسا شغالة؟
pub fn alive(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let Ok(mut system) = System::new() else { return false };
    let pid = Pid::from_u32(pid);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    system.process(pid).is_some()
}

/// قياس فيه لعب فعلي؟ لعبة مصغّرة أو في الخلفية أو عالقة في التحميل تطلع: الكرت شبه فاضي والفريمات
/// قليلة، أو تقطيعات بالمئات كل دقيقة. انقاس على Marvel Rivals في الخلفية (2026-11-17): 32 فريم،
/// الكرت 4%، و 745 تقطيع في الدقيقة. اللعب الحقيقي حتى لو مقفول (Silksong) الكرت فيه أكثر من 10% والفريمات عالية.
pub fn looks_like_play(s: &Session) -> bool {
    let idle = s.gpu_busy < 0.1 && s.fps_avg < 60.0;
    let broken = s.stutters_per_min > 200.0;
    !idle && !broken
}

/// يقيس لعبة شغالة (من أي لانشر) لين تنقفل أو 40 دقيقة، ويحسب الأرقام من اللعب بس، ويحفظ.
pub fn measure_running(game: &Game, pid: u32, exe: &str, refresh: u32) -> Result<Session, String> {
    let presentmon = find_presentmon().ok_or(crate::util::tr("ما لقيت PresentMon", "PresentMon not found"))?;
    let started = std::time::SystemTime::now();
    std::thread::sleep(WARMUP);
    if !alive(pid) {
        return Err(crate::util::tr("اللعبة انقفلت قبل ما يبدأ القياس", "The game closed before measuring started").into());
    }
    let frames = capture_frames(&presentmon, exe, pid, CAPTURE_SECS)?;
    let session = analyze(frames, exe, refresh, &util::today());
    let session = session
        .filter(|s| s.seconds >= MIN_SECONDS)
        .ok_or(crate::util::tr("القياس كان أقل من دقيقة لعب، ما انحفظ", "Less than a minute of play was measured, so it wasn't saved"))?;
    if !looks_like_play(&session) {
        return Err(crate::util::tr(
            "اللعبة كانت في الخلفية أو تحمّل طول الوقت، فالقياس ما انحفظ",
            "The game was in the background or loading the whole time, so the measurement wasn't saved",
        )
        .into());
    }
    save(&game.id, &session)?;
    let _ = request(&game.id, false);
    crate::apply::after_session(game, started, &session);
    Ok(session)
}

fn save(game_id: &str, session: &Session) -> Result<(), String> {
    let mut all = store();
    let list = all.entry(game_id.to_string()).or_default();
    list.push(session.clone());
    if list.len() > 20 {
        list.remove(0);
    }
    util::write_json(FILE, &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn csv(rows: &[(&str, f64, f64)]) -> String {
        let mut out = String::from("\u{feff}Application,ProcessID,FrameTime,CPUBusy,GPUBusy\n");
        for (app, ft, gb) in rows {
            out.push_str(&format!("{app},1,{ft},1.0,{gb}\n"));
        }
        out
    }

    #[test]
    fn gpu_bound_game() {
        // 100 فريم بالثانية، والكرت شغال 95% من الوقت.
        let rows: Vec<_> = (0..1000).map(|i| ("game.exe", if i % 10 == 0 { 11.0 } else { 9.9 }, 9.5)).collect();
        let s = analyze_csv(&csv(&rows), "game.exe", 240, "2026-11-15").unwrap();
        assert!((s.fps_avg - 99.0).abs() < 2.0, "{s:?}");
        assert_eq!(s.limit, "gpu");
        assert_eq!(s.stutters_per_min, 0.0);
    }

    #[test]
    fn cpu_bound_game_with_stutters() {
        // الكرت شغال 50% بس، وكل 200 فريم فيه فريم 60ms.
        let rows: Vec<_> = (0..2000)
            .map(|i| ("Marvel-Win64-Shipping.exe", if i % 200 == 0 { 60.0 } else { 4.0 + (i % 7) as f64 * 0.3 }, 2.2))
            .collect();
        let s = analyze_csv(&csv(&rows), "marvel-win64-shipping.exe", 240, "d").unwrap();
        assert_eq!(s.limit, "cpu");
        assert!(s.stutters_per_min > 0.0);
        assert!(s.fps_low1 < s.fps_avg);
    }

    #[test]
    fn reaching_the_refresh_rate_with_an_idle_gpu_is_a_cap() {
        // مثل قياس Silksong الحقيقي: قريب 232 من 240، الكرت 16%، والفريمات تتذبذب.
        let rows: Vec<_> = (0..3000).map(|i| ("hk.exe", if i % 50 == 0 { 9.0 } else { 4.2 }, 0.7)).collect();
        let s = analyze_csv(&csv(&rows), "hk.exe", 240, "d").unwrap();
        assert!(s.fps_avg > 228.0, "{s:?}");
        assert_eq!(s.limit, "cap");
    }

    #[test]
    fn capped_game_and_other_apps_ignored() {
        let mut rows: Vec<_> = (0..1000).map(|_| ("dbd.exe", 8.33, 4.0)).collect();
        rows.extend((0..500).map(|_| ("claude.exe", 16.6, 1.0)));
        let s = analyze_csv(&csv(&rows), "dbd.exe", 240, "d").unwrap();
        assert_eq!(s.frames, 1000);
        assert_eq!(s.limit, "cap");
        assert!(analyze_csv(&csv(&rows[..10]), "dbd.exe", 240, "d").is_none(), "too few frames");
    }

    #[test]
    fn light_scenes_in_a_capped_game_still_count_as_play() {
        // مثل Devil May Cry 5 على 240 (V-Sync): مشاهد مظلمة الكرت فيها 20% ومشاهد 50%، والفريمات نفسها.
        let rows: Vec<_> = (0..86_400)
            .map(|i| ("dmc5.exe", 4.17, if (i / 7_200) % 2 == 0 { 2.1 } else { 0.8 }))
            .collect();
        let s = analyze_csv(&csv(&rows), "dmc5.exe", 240, "d").unwrap();
        assert_eq!(s.skipped_seconds, 0.0, "{s:?}");
        assert_eq!(s.limit, "cap");
    }

    #[test]
    fn menus_and_loading_are_left_out() {
        // مثل ماتش Marvel Rivals: دقيقتين قوائم مقفولة على 100 والكرت 25%، تحميل، ثم 6 دقايق
        // لعب على 160 والكرت 80%، ثم شاشة النهاية.
        let mut rows: Vec<(&str, f64, f64)> = Vec::new();
        rows.extend((0..12_000).map(|_| ("m.exe", 10.0, 2.5)));
        rows.push(("m.exe", 900.0, 10.0));
        rows.extend((0..6_000).map(|_| ("m.exe", 5.0, 4.0)));
        rows.extend((0..57_600).map(|i| ("m.exe", if i % 500 == 0 { 50.0 } else { 6.25 }, 5.0)));
        rows.extend((0..6_000).map(|_| ("m.exe", 15.0, 4.5)));
        let s = analyze_csv(&csv(&rows), "m.exe", 240, "d").unwrap();
        assert!((s.fps_avg - 158.0).abs() < 5.0, "{s:?}");
        assert!(s.skipped_seconds > 200.0, "{s:?}");
        assert!(s.seconds > 300.0 && s.seconds < 370.0, "{s:?}");
        assert_eq!(s.limit, "cpu");
    }

    #[test]
    fn a_game_left_in_the_background_is_not_play() {
        let mut s = analyze_csv(&csv(&(0..2000).map(|_| ("m.exe", 31.0, 1.2)).collect::<Vec<_>>()), "m.exe", 240, "d").unwrap();
        s.gpu_busy = 0.04;
        assert!(!looks_like_play(&s), "Marvel in the background: 32 fps, GPU 4%");
        s.gpu_busy = 0.16;
        s.fps_avg = 232.0;
        assert!(looks_like_play(&s), "Silksong at the screen's limit with an idle GPU is real play");
        s.stutters_per_min = 745.0;
        assert!(!looks_like_play(&s));
    }

    #[test]
    fn measure_once_skips_games_that_were_measured() {
        assert!(decide(false, true, false, false), "every time");
        assert!(decide(true, false, false, false), "once: first time");
        assert!(!decide(true, true, false, false), "once: already measured");
        assert!(decide(true, true, true, false), "once: the user asked for the next session");
        assert!(decide(true, true, false, true), "once: a change still needs checking");
    }

    #[test]
    fn launchers_and_helpers_are_not_the_game() {
        assert!(helper_process("MarvelRivals_Launcher.exe"));
        assert!(helper_process("QtWebEngineProcess.exe"));
        assert!(helper_process("UnityCrashHandler64.exe"));
        assert!(helper_process("client_diagnose.exe"));
        assert!(!helper_process("Marvel-Win64-Shipping.exe"));
        assert!(!helper_process("DevilMayCry5.exe"));
    }
}

