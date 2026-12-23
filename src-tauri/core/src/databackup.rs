//! نسخة احتياطية لبيانات البرنامج نفسه في ملف واحد: سجل الأسعار، القياسات، وقت اللعب، «ألعاب أحبها»،
//! قوائمك، الحسابات الافتراضية، الإعدادات، والنسخ الأصلية لإعدادات الألعاب (مجلد backups).
//! الملفات اللي تنجاب من النت من جديد (صور، تفاصيل، أخبار، أسعار الصرف...) ما تدخل.
//! هذي غير «نسخ ملفات الحفظ» (تقدّمك داخل الألعاب).

use crate::util;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const KIND: &str = "mesh-launcher-backup";
const VERSION: u32 = 1;
/// قبل ما نرجّع نسخة، نحفظ الحالية هنا (لو غيّرت رأيك).
pub const SAFETY: &str = "before-restore-backup.json";

/// ملفات تنجاب من النت من جديد: ما لها داعي في النسخة.
const CACHES: &[&str] = &[
    "library-cache.json",
    "steam-art.json",
    "pcgw.json",
    "game-details.json",
    "steamspy-tags.json",
    "game-news.json",
    "steam-bundles.json",
    "steam-owned.json",
    "steam-owned-web.json",
    "requirements.json",
    "steam-top.json",
    "radar.json",
    "exchange-rates.json",
    "epic-free.json",
    "steam-sales.json",
    "wish-lengths.json",
    "session-state.json",
    "autostart-initialized.json",
    SAFETY,
];

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct Bundle {
    pub kind: String,
    pub version: u32,
    pub created: String,
    /// اسم الملف -> محتواه (JSON).
    pub files: BTreeMap<String, serde_json::Value>,
    /// ملفات مجلد backups (النسخ الأصلية لإعدادات الألعاب) بـ base64.
    #[serde(default)]
    pub binary: BTreeMap<String, String>,
}

/// ملف بيانات يدخل النسخة؟ (JSON في المجلد الرئيسي ومو من الكاش). دالة صافية.
pub fn worth_keeping(name: &str) -> bool {
    name.ends_with(".json") && !name.contains('/') && !name.contains('\\') && !CACHES.contains(&name)
}

/// مسار ملف في النسخة آمن نكتبه؟ (ما يطلع برا مجلد البيانات). دالة صافية.
pub fn safe_binary_path(path: &str) -> bool {
    path.starts_with("backups/") && !path.contains("..") && !path.contains(':') && !path.contains('\\') && !path.ends_with('/')
}

/// يجمع النسخة من مجلد البيانات.
pub fn collect() -> Result<Bundle, String> {
    let dir = util::data_dir()?;
    let mut files = BTreeMap::new();
    // جهاز جديد (المجلد للحين ما انسوى): نسخة فاضية
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Bundle { kind: KIND.into(), version: VERSION, created: util::today(), ..Default::default() }),
        Err(e) => return Err(e.to_string()),
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !entry.path().is_file() || !worth_keeping(&name) {
            continue;
        }
        // ملف ما ينقرا ما يوقف النسخة كلها
        if let Some(value) = fs::read_to_string(entry.path()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            files.insert(name, value);
        }
    }
    let mut binary = BTreeMap::new();
    collect_binary(&dir, &dir.join("backups"), &mut binary);
    Ok(Bundle { kind: KIND.into(), version: VERSION, created: util::today(), files, binary })
}

fn collect_binary(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_binary(root, &path, out);
        } else if let (Ok(bytes), Ok(rel)) = (fs::read(&path), path.strip_prefix(root)) {
            // ملفات إعدادات الألعاب صغيرة. أي شي أكبر من 5 ميجا مو منها.
            if bytes.len() <= 5 * 1024 * 1024 {
                let rel = rel.to_string_lossy().replace('\\', "/");
                out.insert(rel, base64::engine::general_purpose::STANDARD.encode(bytes));
            }
        }
    }
}

/// يحفظ نسخة في الملف اللي اخترته. يرجع كم ملف دخل.
pub fn export(target: &Path) -> Result<usize, String> {
    let bundle = collect()?;
    let count = bundle.files.len() + bundle.binary.len();
    let text = serde_json::to_string(&bundle).map_err(|e| e.to_string())?;
    fs::write(target, text).map_err(|e| crate::trf!("ما قدرت أحفظ النسخة: {e}", "Couldn't save the backup: {e}"))?;
    Ok(count)
}

/// يقرا ملف نسخة ويتأكد إنه من البرنامج. دالة صافية.
pub fn parse(text: &str) -> Result<Bundle, String> {
    let bundle: Bundle = serde_json::from_str(text).map_err(|_| util::tr("هذا مو ملف نسخة من البرنامج.", "This isn't a launcher backup file.").to_string())?;
    if bundle.kind != KIND {
        return Err(util::tr("هذا مو ملف نسخة من البرنامج.", "This isn't a launcher backup file.").into());
    }
    if bundle.version > VERSION {
        return Err(util::tr("النسخة من إصدار أحدث من البرنامج. حدّث البرنامج أول.", "The backup is from a newer version of the launcher. Update it first.").into());
    }
    Ok(bundle)
}

/// يرجّع نسخة: يحفظ الحالية أول (before-restore-backup.json)، وبعدين يكتب ملفات النسخة فوقها.
/// الملفات اللي مو في النسخة تبقى مثل ما هي. يرجع كم ملف رجع.
pub fn import(source: &Path) -> Result<usize, String> {
    let text = fs::read_to_string(source).map_err(|e| crate::trf!("ما قدرت أقرا الملف: {e}", "Couldn't read the file: {e}"))?;
    let bundle = parse(&text)?;
    let dir = util::data_dir()?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let current = collect()?;
    fs::write(dir.join(SAFETY), serde_json::to_string(&current).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut count = 0;
    for (name, value) in &bundle.files {
        if worth_keeping(name) && util::write_json(name, value).is_ok() {
            count += 1;
        }
    }
    for (rel, data) in &bundle.binary {
        if !safe_binary_path(rel) {
            continue;
        }
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) else { continue };
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::write(&path, bytes).is_ok() {
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_your_data_not_caches() {
        assert!(worth_keeping("price-history.json"));
        assert!(worth_keeping("measurements.json"));
        assert!(worth_keeping("radar-loves.json"));
        assert!(!worth_keeping("library-cache.json"));
        assert!(!worth_keeping("steam-art.json"));
        assert!(!worth_keeping("measurements.json.prev"));
        assert!(!worth_keeping("../evil.json"));
        assert!(!worth_keeping(SAFETY));
    }

    #[test]
    fn never_writes_outside_the_data_folder() {
        assert!(safe_binary_path("backups/steam-1/GameUserSettings.ini"));
        assert!(!safe_binary_path("backups/../../Windows/x.dll"));
        assert!(!safe_binary_path("C:/Windows/x.dll"));
        assert!(!safe_binary_path("tools/PresentMon.exe"));
        assert!(!safe_binary_path("backups\\..\\x"));
    }

    #[test]
    fn reads_only_launcher_backups() {
        let good = r#"{"kind":"mesh-launcher-backup","version":1,"created":"2026-11-24","files":{"collections.json":{"lists":[]}}}"#;
        let b = parse(good).unwrap();
        assert_eq!(b.files.len(), 1);
        assert!(b.binary.is_empty());
        assert!(parse(r#"{"kind":"other","version":1,"created":"","files":{}}"#).is_err());
        assert!(parse(r#"{"kind":"mesh-launcher-backup","version":99,"created":"","files":{}}"#).is_err());
        assert!(parse("not json").is_err());
    }
}
