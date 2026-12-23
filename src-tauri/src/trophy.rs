//! إشعار الكأس فوق اللعبة: نافذة صغيرة شفافة فوق يسار (أو يمين)، دايم فوق، ما تاخذ الماوس ولا
//! الكيبورد من اللعبة. تنسوى لما يجي كأس وتنسكر بعده، فما تاكل ذاكرة وقت ما فيه شي.
//!
//! الصفحة نفسها (`index.html#trophy`) تاخذ الإشعارات وحدة وحدة بـ `trophy_next`، وتشغّل الصوت،
//! ولما تخلص تطلب `trophy_close`.

use mesh_launcher_core::trophies::{self, Popup};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const LABEL: &str = "trophy";
const WIDTH: f64 = 660.0;
const HEIGHT: f64 = 256.0;
const MARGIN: f64 = 24.0;

static QUEUE: Mutex<VecDeque<Popup>> = Mutex::new(VecDeque::new());
/// كؤوس الجلسة الحالية لكل لعبة (اسم اللعبة -> كؤوسها) لملخص ما بعد اللعب.
static SESSION_TROPHIES: Mutex<BTreeMap<String, SessionCups>> = Mutex::new(BTreeMap::new());

/// الكؤوس اللي فتحتها في جلسة لعب: كم من كل درجة، وأسماؤها بترتيب ما انفتحت.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct SessionCups {
    pub bronze: u32,
    pub silver: u32,
    pub gold: u32,
    pub platinum: u32,
    /// (الدرجة، اسم الإنجاز). البلاتينيوم ما له اسم إنجاز.
    pub names: Vec<(String, String)>,
}
/// ألعاب Steam الشغالة الحين (رقمها، اسمها، ساعات لعبها). المراقب الرئيسي يحدّثها كل 5 ثواني.
static RUNNING: Mutex<Vec<(String, String, Option<f64>)>> = Mutex::new(Vec::new());

/// يسجّل كأس انفتح خلال الجلسة الحالية لملخص ما بعد اللعب.
fn record_session_trophy(game: &str, kind: &str, name: &str) {
    if let Ok(mut map) = SESSION_TROPHIES.lock() {
        let e = map.entry(game.to_lowercase()).or_default();
        match kind {
            "platinum" => e.platinum += 1,
            "gold" => e.gold += 1,
            "silver" => e.silver += 1,
            _ => e.bronze += 1,
        }
        if kind != "platinum" && !name.trim().is_empty() {
            e.names.push((kind.to_string(), name.trim().to_string()));
        }
    }
}

/// ياخذ ويصفّر كؤوس الجلسة للعبة بعد ما تنقفل.
pub fn take_session_trophies(game: &str) -> SessionCups {
    SESSION_TROPHIES.lock().ok().and_then(|mut map| map.remove(&game.to_lowercase())).unwrap_or_default()
}

/// المراقب الرئيسي: هذي ألعاب Steam الشغالة.
pub fn set_running(list: Vec<(String, String, Option<f64>)>) {
    if let Ok(mut r) = RUNNING.lock() {
        *r = list;
    }
}

/// يطلّع إشعار (أو يحطه في الدور لو فيه واحد ظاهر).
pub fn show(app: &AppHandle, popup: Popup) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push_back(popup);
    }
    if app.get_webview_window(LABEL).is_none() && !OPENING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        // من خيط ثاني: لو انبنت النافذة من الخيط الرئيسي في ويندوز، البرنامج كله يعلّق (ينتظر نفسه)
        let app2 = app.clone();
        std::thread::spawn(move || {
            if app2.get_webview_window(LABEL).is_none() {
                let _ = open(&app2);
            }
            OPENING.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    }
}

/// نافذة قاعدة تنبني الحين (عشان إشعارين ورا بعض ما يبنون نافذتين).
static OPENING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn open(app: &AppHandle) -> Result<(), String> {
    let settings = trophies::settings();
    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html#trophy".into()))
        .title("M Launcher")
        .inner_size(WIDTH, HEIGHT)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        // متصفح لحاله: عشان الصوت يشتغل بدون ما تضغط شي (الصفحة العادية تحتاج ضغطة قبل الصوت)
        .data_directory(mesh_launcher_core::util::data_dir()?.join("trophy-webview"))
        .additional_browser_args("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required");
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone()).map_err(|e| e.to_string())?;
    }
    // المكان: فوق يسار الشاشة الرئيسية (أو يمين)
    if let Ok(Some(monitor)) = app.primary_monitor() {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let (ax, ay) = (area.position.x as f64 / scale, area.position.y as f64 / scale);
        let aw = area.size.width as f64 / scale;
        let x = if settings.position == "top-right" { ax + aw - WIDTH - MARGIN } else { ax + MARGIN };
        builder = builder.position(x, ay + MARGIN);
    }
    let window = builder.build().map_err(|e| e.to_string())?;
    let _ = window.set_ignore_cursor_events(true);
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        show_without_focus(hwnd.0 as isize);
    }
    #[cfg(not(windows))]
    let _ = window.show();
    Ok(())
}

/// يظهر النافذة بدون ما ياخذ التركيز من اللعبة (ولا تطلع في Alt+Tab).
#[cfg(windows)]
fn show_without_focus(hwnd: isize) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
        fn SetWindowLongPtrW(hwnd: isize, index: i32, value: isize) -> isize;
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
    }
    const GWL_EXSTYLE: i32 = -20;
    const WS_EX_NOACTIVATE: isize = 0x0800_0000;
    const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
    const SW_SHOWNOACTIVATE: i32 = 4;
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// الصفحة: الإشعار الجاي (None = خلصت).
#[tauri::command]
pub fn trophy_next() -> Option<Popup> {
    QUEUE.lock().ok().and_then(|mut q| q.pop_front())
}

/// الصفحة خلصت كل الإشعارات: نسكر النافذة (إلا لو جا واحد جديد بالنص، فترجع false وتكمل).
#[tauri::command(async)]
pub fn trophy_close(app: AppHandle) -> bool {
    if QUEUE.lock().map(|q| !q.is_empty()).unwrap_or(false) {
        return false;
    }
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.destroy();
    }
    true
}

#[tauri::command]
pub fn trophy_settings() -> trophies::Settings {
    trophies::settings()
}

#[tauri::command]
pub fn set_trophy_settings(settings: trophies::Settings) -> Result<(), String> {
    trophies::set_settings(&settings)
}

/// زر «جرّب» في الإعدادات: يطلّع شكل الدرجة.
#[tauri::command(async)]
pub fn trophy_test(app: AppHandle, kind: String) {
    show(&app, trophies::sample(&kind, trophies::settings().sound));
}

/// يتابع ألعاب Steam الشغالة كل ثانيتين، ويطلّع كأس لكل إنجاز جديد.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut watcher = trophies::Watcher::default();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let running = RUNNING.lock().map(|r| r.clone()).unwrap_or_default();
            if running.is_empty() {
                watcher = trophies::Watcher::default();
                continue;
            }
            let settings = trophies::settings();
            if !settings.enabled {
                continue;
            }
            for popup in watcher.tick(&mesh_launcher_core::igdb::Net, &running, settings.sound) {
                record_session_trophy(&popup.game, &popup.kind, &popup.name);
                show(&app, popup);
            }
        }
    });
}
