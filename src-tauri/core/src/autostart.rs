//! التشغيل مع ويندوز: مدخل في `HKCU\...\Run` (نفس اللي تستخدمه أغلب البرامج، وينشاف في
//! Task Manager > Startup apps). البرنامج يفتح مخفي جنب الساعة ويكمل المراقبة والقياس.

use std::path::Path;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "M Launcher";
/// يتكوّن أول مرة نفعّل فيها التشغيل التلقائي، عشان لو المستخدم طفّاه ما نرجع نشغله.
const FIRST_RUN_MARK: &str = "autostart-initialized.json";
/// الوسيط اللي يخلي البرنامج يفتح مخفي.
pub const HIDDEN_ARG: &str = "--hidden";

/// الأمر اللي ينكتب في الريجستري لهالملف.
pub fn command_for(exe: &Path) -> String {
    format!("\"{}\" {HIDDEN_ARG}", exe.display())
}

fn current_exe() -> Result<std::path::PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

pub fn is_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN, KEY_READ)
        .and_then(|k| k.get_value::<String, _>(NAME))
        .is_ok()
}

pub fn set_enabled(on: bool) -> Result<(), String> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN, KEY_SET_VALUE)
        .map_err(|e| e.to_string())?;
    let _ = crate::util::write_json(FIRST_RUN_MARK, &true);
    if on {
        key.set_value(NAME, &command_for(&current_exe()?)).map_err(|e| e.to_string())
    } else {
        match key.delete_value(NAME) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}

/// كل ما يفتح البرنامج: أول مرة نفعّل التشغيل التلقائي، وبعدها لو مفعّل نحدّث المسار
/// (لو انتقل البرنامج أو انثبت من ملف التثبيت).
pub fn on_launch() {
    let initialized = crate::util::read_json::<bool>(FIRST_RUN_MARK).unwrap_or(false);
    if !initialized || is_enabled() {
        let _ = set_enabled(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_run_command_quotes_the_path_and_starts_hidden() {
        assert_eq!(
            command_for(Path::new(r"C:\Program Files\MESH Launcher\mesh-launcher.exe")),
            r#""C:\Program Files\MESH Launcher\mesh-launcher.exe" --hidden"#
        );
    }
}
