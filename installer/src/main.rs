#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Emitter, Manager};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(hwnd: isize, attr: u32, val: *const c_void, size: u32) -> i32;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHChangeNotify(event_id: i32, flags: u32, item1: *const c_void, item2: *const c_void);
}

/// يزيل الإطار الأبيض الافتراضي لويندوز 11 ويعطي النافذة زوايا دائرية ناعمة ووضع داكن حقيقي.
fn apply_dark_frameless_chrome(window: &tauri::WebviewWindow) {
    if let Ok(hwnd) = window.hwnd() {
        let h = hwnd.0 as isize;
        let dark: u32 = 1;
        let round: u32 = 2; // DWMWCP_ROUND
        let no_border: u32 = 0xFFFF_FFFE; // DWMWA_COLOR_NONE
        unsafe {
            let _ = DwmSetWindowAttribute(h, 20, &dark as *const u32 as *const c_void, 4);
            let _ = DwmSetWindowAttribute(h, 33, &round as *const u32 as *const c_void, 4);
            let _ = DwmSetWindowAttribute(h, 34, &no_border as *const u32 as *const c_void, 4);
        }
    }
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "M Launcher";
const EXE_NAME: &str = "m-launcher.exe";
const PAYLOAD_NAME: &str = "payload-setup.exe";

#[derive(Serialize, Clone)]
struct ProgressEvent {
    percent: u8,
    stage: &'static str,
}

fn emit_progress(app: &AppHandle, percent: u8, stage: &'static str) {
    let _ = app.emit("install-progress", ProgressEvent { percent, stage });
}

fn find_payload() -> Result<PathBuf, String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let next_to = dir.join(PAYLOAD_NAME);
            if next_to.is_file() {
                return Ok(next_to);
            }
        }
    }
    Err("The setup package (payload-setup.exe) is missing. / حزمة التثبيت مو موجودة.".into())
}

fn local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Desktop").join("M Launcher.lnk"))
}

fn set_autostart(exe: &Path, enabled: bool) -> Result<(), String> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
        .map_err(|e| e.to_string())?;
    if enabled {
        let cmd = format!("\"{}\" --hidden", exe.display());
        key.set_value(APP_NAME, &cmd).map_err(|e| e.to_string())?;
    } else {
        match key.delete_value(APP_NAME) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
    }
    // نحفظ إن التشغيل التلقائي تم ضبطه من المثبّت عشان ما يرجّعه أول تشغيل لو المستخدم طفّاه.
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("M-Launcher");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("autostart-initialized.json"), "true");
    }
    Ok(())
}

fn refresh_icon_cache() {
    // تحديث كاش أيقونات ويندوز فوراً عشان الشعار الجديد يبان على سطح المكتب وشريط المهام.
    unsafe {
        SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null());
    }
    let _ = Command::new("ie4uinit.exe")
        .arg("-ClearIconCache")
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    let _ = Command::new("ie4uinit.exe")
        .arg("-show")
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

#[tauri::command]
fn default_install_dir() -> String {
    local_app_data().join(APP_NAME).to_string_lossy().to_string()
}

/// MESH Ranks مثبّت من قبل؟ (عشان التحديث يخلي نفس اختيارك)
#[tauri::command]
fn has_mesh_ranks() -> bool {
    local_app_data().join(APP_NAME).join("mesh-ranks").join("MeshRanks.exe").is_file()
}

#[tauri::command(async)]
fn run_install(app: AppHandle, dir: String, desktop_shortcut: bool, autostart: bool, mesh_ranks: bool) -> Result<String, String> {
    let clean_dir = dir.trim().trim_matches('"').trim_end_matches('\\').to_string();
    if clean_dir.is_empty() {
        return Err("Please choose a valid install folder. / اختر مجلد تثبيت صحيح.".into());
    }
    let install_path = PathBuf::from(&clean_dir);

    emit_progress(&app, 14, "preparing");
    // نقفل M Launcher القديم فقط لو شغال (بدون ما نلمس أي برنامج ثاني).
    let killed = Command::new("taskkill")
        .args(["/F", "/IM", EXE_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if killed {
        std::thread::sleep(std::time::Duration::from_millis(900));
    }

    emit_progress(&app, 30, "extracting");
    let payload_setup = find_payload()?;

    emit_progress(&app, 52, "installing");
    // NSIS يشترط إن /D= يكون آخر وسيط وبدون علامات تنصيص حوله حتى مع المسافات.
    let status = Command::new(&payload_setup)
        .arg("/S")
        .raw_arg(format!("/D={clean_dir}"))
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Couldn't start the setup / تعذّر تشغيل التثبيت: {e}"))?;
    if !status.success() {
        let code = status.code().unwrap_or(-1);
        return Err(format!(
            "Setup failed (code {code}). Make sure M Launcher is closed and the folder is writable. / فشل التثبيت: تأكد إن البرنامج مقفل والمجلد متاح للكتابة."
        ));
    }

    emit_progress(&app, 82, "shortcuts");
    let exe_path = install_path.join(EXE_NAME);
    if !exe_path.is_file() {
        return Err("Setup finished, but m-launcher.exe is missing from the folder. / خلص التثبيت بس ما لقينا m-launcher.exe.".into());
    }

    // MESH Ranks اختياري: الحزمة تنزّله، ولو ما اخترته نشيل مجلده.
    if !mesh_ranks {
        let _ = std::fs::remove_dir_all(install_path.join("mesh-ranks"));
    }

    if !desktop_shortcut {
        if let Some(lnk) = desktop_shortcut_path() {
            let _ = std::fs::remove_file(lnk);
        }
    }

    let _ = set_autostart(&exe_path, autostart);

    emit_progress(&app, 94, "refreshing");
    refresh_icon_cache();
    std::thread::sleep(std::time::Duration::from_millis(220));

    emit_progress(&app, 100, "done");
    Ok(exe_path.to_string_lossy().to_string())
}

#[tauri::command]
fn launch_installed(app: AppHandle, exe_path: String) -> Result<(), String> {
    let path = PathBuf::from(&exe_path);
    let is_valid = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case(EXE_NAME))
        .unwrap_or(false);
    if !is_valid || !path.is_file() {
        return Err("Invalid app path. / مسار البرنامج غير صالح.".into());
    }
    Command::new(&path)
        .spawn()
        .map_err(|e| format!("Couldn't start M Launcher / تعذّر تشغيل M Launcher: {e}"))?;
    app.exit(0);
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if let Some(w) = app.get_webview_window("main") {
                apply_dark_frameless_chrome(&w);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            default_install_dir,
            has_mesh_ranks,
            run_install,
            launch_installed,
        ])
        .run(tauri::generate_context!())
        .expect("error while running M Launcher installer");
}
