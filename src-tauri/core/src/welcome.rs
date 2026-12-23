//! شاشات الترحيب: تطلع مرة وحدة بس، أول ما ينفتح البرنامج على جهاز جديد.
//!
//! «جهاز جديد» = ما فيه علامة `welcome.json`، ولا فيه أي ملف يدل إن أحد استخدم البرنامج قبل
//! (وقت لعب، قوائم، دخول Steam، قياسات). اللي عندهم البرنامج من قبل ما تطلع لهم، وتنحفظ العلامة.

use crate::util;
use std::path::Path;

const FILE: &str = "welcome.json";
/// ملفات ما تنسوى إلا بعد استخدام حقيقي (مو أول ما يشتغل البرنامج).
const USED: [&str; 6] = [
    "playtime.json",
    "playtime-daily.json",
    "collections.json",
    "steam-web.json",
    "measurements.json",
    "radar-loves.json",
];

/// نعرض الترحيب؟ دالة صافية على مجلد البيانات.
pub fn needed_in(dir: &Path) -> bool {
    !dir.join(FILE).exists() && !USED.iter().any(|f| dir.join(f).exists())
}

/// نعرض الترحيب؟ اللي استخدم البرنامج قبل: ننحفظ إنه شافه، وما يطلع له.
pub fn needed() -> bool {
    let Ok(dir) = util::data_dir() else { return false };
    if dir.join(FILE).exists() {
        return false;
    }
    if !needed_in(&dir) {
        let _ = done();
        return false;
    }
    true
}

/// خلص الترحيب (أو تخطاه).
pub fn done() -> Result<(), String> {
    util::write_json(FILE, &true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_for_a_new_install() {
        let dir = std::env::temp_dir().join(format!("mesh-welcome-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // البرنامج يسوي هذي أول ما يشتغل: ما تعني إن أحد استخدمه
        std::fs::write(dir.join("library-cache.json"), "[]").unwrap();
        std::fs::write(dir.join("durations.json"), "{}").unwrap();
        assert!(needed_in(&dir));
        // لعب قبل: مو جديد
        std::fs::write(dir.join("playtime.json"), "{}").unwrap();
        assert!(!needed_in(&dir));
        std::fs::remove_file(dir.join("playtime.json")).unwrap();
        // شاف الترحيب
        std::fs::write(dir.join(FILE), "true").unwrap();
        assert!(!needed_in(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
