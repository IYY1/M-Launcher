//! سجل أخطاء صغير (errors.log في مجلد البيانات): وش صار ومتى، عشان لو صار شي غلط نعرف السبب بدل ما نخمّن.
//! ما ينكتب فيه أي كلمة سر أو مفتاح: مسار المستخدم ينشال، وأي نص طويل يشبه مفتاح أو توكن ينخفى.
//! المستخدم يحفظه ملف ويرسله بنفسه (الإعدادات ← الأمان). ما ينرسل لأي مكان لحاله.

use crate::util;
use std::fs;
use std::io::Write;

const FILE: &str = "errors.log";
/// يكبر لين 400 سطر وبعدها يبقى آخر 300.
const MAX_LINES: usize = 400;
const KEEP_LINES: usize = 300;

/// يشيل الأشياء الخاصة من النص. دالة صافية.
/// `home`: مجلد المستخدم (C:\Users\الاسم) ينكتب %USERPROFILE%.
pub fn scrub(text: &str, home: Option<&str>) -> String {
    let mut out = text.replace(['\r', '\n'], " ");
    if let Some(home) = home.filter(|h| h.len() > 3) {
        out = out.replace(home, "%USERPROFILE%").replace(&home.replace('\\', "/"), "%USERPROFILE%");
    }
    // أي كلمة طويلة من حروف وأرقام بس (مفاتيح، توكنات، كوكيز) تنخفى
    out.split(' ')
        .map(|word| {
            let core: String = word.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
            let long = core.len() >= 28 && core.chars().any(|c| c.is_ascii_digit()) && core.chars().any(|c| c.is_ascii_alphabetic());
            if long && !word.contains('/') && !word.contains('\\') { "[مخفي]" } else { word }
        })
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(600)
        .collect()
}

/// يكتب سطر في السجل: «2026-11-24 17:22:40 [المكان] الرسالة».
pub fn log(place: &str, message: &str) {
    let Ok(dir) = util::data_dir() else { return };
    let home = std::env::var("USERPROFILE").ok();
    let line = format!("{} [{}] {}\n", stamp(), scrub(place, home.as_deref()), scrub(message, home.as_deref()));
    let path = dir.join(FILE);
    let _ = fs::create_dir_all(&dir);
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
    // يقص القديم
    if let Ok(text) = fs::read_to_string(&path) {
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() > MAX_LINES {
            let kept = lines[lines.len() - KEEP_LINES..].join("\n") + "\n";
            let _ = fs::write(&path, kept);
        }
    }
}

/// الوقت بتوقيت الجهاز: «2026-11-24 17:22:40».
fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) + util::local_offset();
    let secs = secs.max(0) as u64;
    let t = secs % 86_400;
    format!("{} {:02}:{:02}:{:02}", util::iso_date(secs), t / 3600, t / 60 % 60, t % 60)
}

/// السجل كله (آخر الأسطر تحت).
pub fn read() -> String {
    util::data_dir().ok().and_then(|d| fs::read_to_string(d.join(FILE)).ok()).unwrap_or_default()
}

pub fn clear() -> Result<(), String> {
    let path = util::data_dir()?.join(FILE);
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// يحفظ السجل في ملف تختاره، ومعه نسخة البرنامج وويندوز (عشان نعرف وين صار).
pub fn export(target: &std::path::Path, app_version: &str) -> Result<usize, String> {
    let log = read();
    let os = sysinfo::System::long_os_version().unwrap_or_default();
    let header = format!("M Launcher {app_version}\n{os}\n{}\n\n", stamp());
    fs::write(target, header + &log).map_err(|e| crate::trf!("ما قدرت أحفظ السجل: {e}", "Couldn't save the log: {e}"))?;
    Ok(log.lines().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_private_things() {
        let home = r"C:\Users\Someone";
        let msg = "Couldn't read C:\\Users\\Someone\\AppData\\Roaming\\x.json\nkey=a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7 ok";
        let out = scrub(msg, Some(home));
        assert!(!out.contains("Someone"), "{out}");
        assert!(out.contains("%USERPROFILE%\\AppData"), "{out}");
        assert!(out.contains("[مخفي]"), "{out}");
        assert!(!out.contains('\n'));
        assert!(out.ends_with("ok"));
        // كلام عادي ما ينلمس
        assert_eq!(scrub("HTTP 403 from Steam", None), "HTTP 403 from Steam");
    }
}
