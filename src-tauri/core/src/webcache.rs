//! نوافذ Steam و Discord المخفية (WebView2) تجمع كاش يكبر مع الوقت (صور وسكربتات وإضافات المتصفح):
//! وصل 270 ميجا. هنا ننظّفه لما يكبر، بدون ما نلمس الدخول (الكوكيز والتخزين المحلي تبقى).
//! ومجلدات حسابات Steam اللي ما عادت مسجّلة (مثلاً دخول ما كمل) تنشال بعد أسبوع.

use crate::util;
use std::fs;
use std::path::Path;

/// مجلدات الكاش في WebView2: ترجع تنبني لحالها. (الكوكيز في Network، والدخول في Local Storage: ما تنلمس.)
const CACHE_DIRS: &[&str] = &[
    "Cache",
    "Code Cache",
    "GPUCache",
    "GrShaderCache",
    "GraphiteDawnCache",
    "DawnCache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "ShaderCache",
    "component_crx_cache",
    "CacheStorage",
    "ScriptCache",
    "Crashpad",
];
/// ننظّف بس لو المجلد أكبر من كذا.
const LIMIT_BYTES: u64 = 80 * 1024 * 1024;
/// مجلد حساب مو مسجّل ينشال لو صار له أكثر من أسبوع.
const STALE_SECS: u64 = 7 * 24 * 3600;

/// اسم مجلد كاش؟ دالة صافية.
pub fn is_cache_dir(name: &str) -> bool {
    CACHE_DIRS.contains(&name)
}

/// حجم مجلد بالبايت.
pub fn size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size(&e.path()),
            Ok(_) => e.metadata().map(|m| m.len()).unwrap_or(0),
            Err(_) => 0,
        })
        .sum()
}

/// يمسح مجلدات الكاش داخل `dir` (بأي عمق). يرجع كم بايت انمسح. الملفات المقفولة تبقى.
pub fn trim(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    let mut freed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if is_cache_dir(&entry.file_name().to_string_lossy()) {
            let before = size(&path);
            let _ = fs::remove_dir_all(&path);
            freed += before.saturating_sub(size(&path));
        } else {
            freed += trim(&path);
        }
    }
    freed
}

/// مجلدات حسابات Steam اللي ما عادت مسجّلة وصار لها أسبوع. دالة صافية على الأسماء والأعمار.
pub fn stale_slots(on_disk: &[(String, u64)], keep: &[String], now: u64) -> Vec<String> {
    on_disk.iter().filter(|(name, modified)| !keep.contains(name) && now.saturating_sub(*modified) > STALE_SECS).map(|(name, _)| name.clone()).collect()
}

/// ينظّف لو لازم. يرجع كم ميجا انمسح (للسجل).
pub fn run() -> u64 {
    let Ok(data) = util::data_dir() else { return 0 };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut freed = 0;
    // حسابات Steam اللي ما عادت مسجّلة
    let steam = data.join("steam-web");
    let keep: Vec<String> = crate::wishlist::web_logins().into_iter().map(|l| l.slot).collect();
    if let Ok(entries) = fs::read_dir(&steam) {
        let on_disk: Vec<(String, u64)> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| {
                let modified = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(now);
                (e.file_name().to_string_lossy().to_string(), modified)
            })
            .collect();
        // لو ما قدرنا نقرا قائمة الدخولات (فاضية) ما نمسح أي حساب
        if !keep.is_empty() {
            for slot in stale_slots(&on_disk, &keep, now) {
                let dir = steam.join(&slot);
                let before = size(&dir);
                if fs::remove_dir_all(&dir).is_ok() {
                    freed += before;
                }
            }
        }
    }
    for dir in [steam, data.join("discord-web")] {
        if size(&dir) > LIMIT_BYTES {
            freed += trim(&dir);
        }
    }
    let mb = freed / (1024 * 1024);
    if mb > 0 {
        crate::errlog::log("cleanup", &format!("cleared {mb} MB of hidden browser cache"));
    }
    mb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_cache_folders() {
        assert!(is_cache_dir("Cache"));
        assert!(is_cache_dir("Code Cache"));
        assert!(is_cache_dir("component_crx_cache"));
        assert!(!is_cache_dir("Network"), "cookies live here");
        assert!(!is_cache_dir("Local Storage"));
        assert!(!is_cache_dir("IndexedDB"));
    }

    #[test]
    fn trims_only_cache_folders() {
        let root = std::env::temp_dir().join(format!("mesh-webcache-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let default = root.join("slot").join("EBWebView").join("Default");
        fs::create_dir_all(default.join("Cache").join("Cache_Data")).unwrap();
        fs::create_dir_all(default.join("Network")).unwrap();
        fs::write(default.join("Cache").join("Cache_Data").join("f_000001"), vec![0u8; 4096]).unwrap();
        fs::write(default.join("Network").join("Cookies"), b"keep me").unwrap();
        let freed = trim(&root);
        assert_eq!(freed, 4096);
        assert!(!default.join("Cache").exists());
        assert_eq!(fs::read(default.join("Network").join("Cookies")).unwrap(), b"keep me");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn removes_only_old_unknown_slots() {
        let now = 10_000_000;
        let on_disk = vec![("a".to_string(), now - 100), ("old".to_string(), now - STALE_SECS - 1), ("new".to_string(), now - 60)];
        assert_eq!(stale_slots(&on_disk, &["a".to_string()], now), vec!["old".to_string()]);
    }
}
