//! تبديل أيقونة البرنامج على مستوى ويندوز حسب الثيم المختار:
//! - فورياً: أيقونة شريط المهام وهو شغال (Taskbar) + نافذة Alt+Tab + أيقونة صينية النظام جنب الساعة (Tray).
//! - بهدوء بالخلفية (وعند كل تشغيل بعد إعادة تشغيل الجهاز): اختصارات سطح المكتب وقائمة ابدأ وبحث ويندوز
//!   والمثبّت في شريط المهام عبر ملف `.ico` كامل متعدد المقاسات (16..256) بدون إطار مربع باهت.

use mesh_launcher_core::util;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Manager, WebviewWindow};

const FILE: &str = "theme-icon.json";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static CURRENT: OnceLock<Mutex<&'static str>> = OnceLock::new();

fn current_lock() -> &'static Mutex<&'static str> {
    CURRENT.get_or_init(|| {
        let saved: String = util::read_json(FILE).unwrap_or_default();
        Mutex::new(canonical_key(&saved))
    })
}

fn canonical_key(k: &str) -> &'static str {
    match k {
        "theme-midnight" => "theme-midnight",
        "theme-oled" => "theme-oled",
        "theme-cyberpunk" => "theme-cyberpunk",
        "theme-clair" => "theme-clair",
        "theme-horror" => "theme-horror",
        "theme-synthwave" => "theme-synthwave",
        "accent-emerald" => "accent-emerald",
        "accent-ember" => "accent-ember",
        "accent-violet" => "accent-violet",
        _ => "default",
    }
}

/// يحوّل اسم الثيم واللون إلى مفتاح الأيقونة المطابق للواجهة. دالة صافية.
pub fn resolve_key(theme: &str, accent: &str) -> &'static str {
    match theme {
        "midnight" => "theme-midnight",
        "oled" => "theme-oled",
        "cyberpunk" => "theme-cyberpunk",
        "clair" => "theme-clair",
        "horror" => "theme-horror",
        "synthwave" => "theme-synthwave",
        _ => match accent {
            "emerald" => "accent-emerald",
            "ember" => "accent-ember",
            "violet" => "accent-violet",
            _ => "default",
        },
    }
}

fn png_bytes(key: &str) -> &'static [u8] {
    match key {
        "theme-midnight" => include_bytes!("../../public/icons/theme-midnight.png"),
        "theme-oled" => include_bytes!("../../public/icons/theme-oled.png"),
        "theme-cyberpunk" => include_bytes!("../../public/icons/theme-cyberpunk.png"),
        "theme-clair" => include_bytes!("../../public/icons/theme-clair.png"),
        "theme-horror" => include_bytes!("../../public/icons/theme-horror.png"),
        "theme-synthwave" => include_bytes!("../../public/icons/theme-synthwave.png"),
        "accent-emerald" => include_bytes!("../../public/icons/accent-emerald.png"),
        "accent-ember" => include_bytes!("../../public/icons/accent-ember.png"),
        "accent-violet" => include_bytes!("../../public/icons/accent-violet.png"),
        _ => include_bytes!("../icons/128x128.png"),
    }
}

/// ملف `.ico` كامل متعدد المقاسات (16, 24, 32, 48, 64, 256) عشان سطح مكتب ويندوز ما يرسم مربع حول الأيقونة.
fn ico_bytes(key: &str) -> &'static [u8] {
    match key {
        "theme-midnight" => include_bytes!("../icons/themes/theme-midnight.ico"),
        "theme-oled" => include_bytes!("../icons/themes/theme-oled.ico"),
        "theme-cyberpunk" => include_bytes!("../icons/themes/theme-cyberpunk.ico"),
        "theme-clair" => include_bytes!("../icons/themes/theme-clair.ico"),
        "theme-horror" => include_bytes!("../icons/themes/theme-horror.ico"),
        "theme-synthwave" => include_bytes!("../icons/themes/theme-synthwave.ico"),
        "accent-emerald" => include_bytes!("../icons/themes/accent-emerald.ico"),
        "accent-ember" => include_bytes!("../icons/themes/accent-ember.ico"),
        "accent-violet" => include_bytes!("../icons/themes/accent-violet.ico"),
        _ => include_bytes!("../icons/icon.ico"),
    }
}

fn load_image(key: &str) -> Option<tauri::image::Image<'static>> {
    tauri::image::Image::from_bytes(png_bytes(key)).ok().map(|img| img.to_owned())
}

/// أيقونة بداية التشغيل (تقرأ آخر ثيم محفوظ عشان التراي والنافذة تبدأ باللون الصحيح مباشرة).
pub fn startup_icon() -> Option<tauri::image::Image<'static>> {
    let key = *current_lock().lock().unwrap_or_else(|e| e.into_inner());
    load_image(key)
}

/// يطبّق الأيقونة الحالية على نافذة (مثل عند إعادة فتح النافذة من صينية النظام).
pub fn apply_to_window(window: &WebviewWindow) {
    let key = *current_lock().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(img) = load_image(key) {
        let _ = window.set_icon(img);
    }
}

/// يتأكد عند تشغيل البرنامج (حتى بعد إعادة تشغيل الجهاز أو التحديث) إن اختصارات سطح المكتب
/// وقائمة ابدأ وشريط المهام محفوظة على آخر ثيم اختاره المستخدم بدون ما ترجع للافتراضي.
pub fn ensure_startup_shortcuts() {
    let key = *current_lock().lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(windows)]
    update_windows_shortcuts(key, false);
}

/// يغيّر أيقونة النافذة وصينية النظام فوراً، ويحدّث اختصارات ويندوز بهدوء بالخلفية إذا تغيّر الثيم.
pub fn set(app: &AppHandle, theme: &str, accent: &str) {
    let key = resolve_key(theme, accent);
    let changed = {
        let mut cur = current_lock().lock().unwrap_or_else(|e| e.into_inner());
        let diff = *cur != key;
        *cur = key;
        diff
    };

    if let Some(img) = load_image(key) {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.set_icon(img.clone());
        }
        if let Some(tray) = app.tray_by_id("main") {
            let _ = tray.set_icon(Some(img));
        }
    }

    if changed {
        let _ = util::write_json(FILE, key);
        #[cfg(windows)]
        std::thread::spawn(move || update_windows_shortcuts(key, true));
    }
}

/// يحدّث اختصارات M Launcher فقط (سطح المكتب، قائمة ابدأ، المثبّت في شريط المهام) إلى ملف `.ico`
/// متعدد المقاسات خاص بالثيم الحالي، ثم ينبّه Windows Shell بهدوء بدون إعادة تشغيل Explorer.
#[cfg(windows)]
fn update_windows_shortcuts(key: &'static str, force_notify: bool) {
    use std::os::windows::process::CommandExt;
    let Ok(dir) = util::data_dir() else { return };
    let ico_dir = dir.join("theme-icons");
    if std::fs::create_dir_all(&ico_dir).is_err() {
        return;
    }
    // نمسح النسخة القديمة أحادية المقاس (v1) لو موجودة عشان ويندوز ما يمسك كاش الإطار المربع القديم.
    let _ = std::fs::remove_file(ico_dir.join(format!("{key}.ico")));
    let ico_path = ico_dir.join(format!("{key}-v2.ico"));
    let expected = ico_bytes(key);
    let needs_write = std::fs::metadata(&ico_path).map(|m| m.len() != expected.len() as u64).unwrap_or(true);
    if needs_write && std::fs::write(&ico_path, expected).is_err() {
        return;
    }
    let script = r#"
$ico = $env:ML_ICON_PATH
$force = $env:ML_FORCE -eq "1"
if (-not $ico -or -not (Test-Path $ico)) { exit 0 }
$desired = "$ico,0"
$sh = New-Object -ComObject WScript.Shell
$targets = [System.Collections.Generic.HashSet[string]]::new([System.StringComparer]::OrdinalIgnoreCase)
foreach ($p in @(
  "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\M Launcher.lnk",
  "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\M Launcher\M Launcher.lnk",
  (Join-Path ([Environment]::GetFolderPath("Desktop")) "M Launcher.lnk"),
  "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\M Launcher.lnk"
)) {
  if (Test-Path $p -PathType Leaf) { [void]$targets.Add($p) }
}
$changedPaths = @()
foreach ($p in $targets) {
  try {
    $l = $sh.CreateShortcut($p)
    if (-not $l.TargetPath -or $l.TargetPath -like "*\M Launcher\m-launcher.exe") {
      if ($force -or ($l.IconLocation -ine $desired)) {
        $l.IconLocation = $desired
        $l.Save()
        $changedPaths += $p
      }
    }
  } catch {}
}
if ($changedPaths.Count -gt 0) {
  try {
    Add-Type -Namespace Win32 -Name ShIcon -MemberDefinition '
      [System.Runtime.InteropServices.DllImport("shell32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
      public static extern void SHChangeNotify(int e, uint f, string a, System.IntPtr b);
      [System.Runtime.InteropServices.DllImport("shell32.dll")]
      public static extern void SHChangeNotify(int e, uint f, System.IntPtr a, System.IntPtr b);
    ' -ErrorAction SilentlyContinue
    foreach ($cp in $changedPaths) {
      [Win32.ShIcon]::SHChangeNotify(0x00002000, 0x0005, $cp, [IntPtr]::Zero)
    }
    [Win32.ShIcon]::SHChangeNotify(0x08000000, 0x0000, [IntPtr]::Zero, [IntPtr]::Zero)
  } catch {}
}
"#;
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .env("ML_ICON_PATH", &ico_path)
        .env("ML_FORCE", if force_notify { "1" } else { "0" })
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_theme_and_accent_icon_keys() {
        assert_eq!(resolve_key("cyberpunk", "violet"), "theme-cyberpunk");
        assert_eq!(resolve_key("clair", "default"), "theme-clair");
        assert_eq!(resolve_key("horror", "emerald"), "theme-horror");
        assert_eq!(resolve_key("default", "emerald"), "accent-emerald");
        assert_eq!(resolve_key("default", "default"), "default");
    }

    #[test]
    fn embedded_themed_icos_are_multi_resolution_with_256px_frame() {
        for key in [
            "default",
            "theme-midnight",
            "theme-oled",
            "theme-cyberpunk",
            "theme-clair",
            "theme-horror",
            "theme-synthwave",
            "accent-emerald",
            "accent-ember",
            "accent-violet",
        ] {
            let ico = ico_bytes(key);
            assert_eq!(&ico[..4], &[0, 0, 1, 0], "{key}: valid ICO header");
            let count = u16::from_le_bytes([ico[4], ico[5]]);
            assert!(count >= 6, "{key}: multi-resolution ICO (>=6 frames, got {count})");
            // 256px frame is encoded as width=0, height=0 so Windows Desktop never draws a fallback box
            let has_256 = (0..count as usize).any(|i| ico[6 + i * 16] == 0 && ico[7 + i * 16] == 0);
            assert!(has_256, "{key}: includes 256x256 frame");
        }
    }
}
