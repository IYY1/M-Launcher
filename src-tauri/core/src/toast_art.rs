//! صور إشعارات ويندوز (الصورة العريضة فوق الإشعار، والغلاف بدل أيقونة البرنامج).
//!
//! إشعارات ويندوز لبرنامج مثل برنامجنا ما تعرض صور من النت، لازم تكون ملف على الجهاز. فنحمّل الصورة مرة
//! وحدة لمجلد `toast-art` داخل بيانات البرنامج (ويندوز يقبل لين 3 ميقا للصورة)، ونرجع مسارها. لو ما قدرنا،
//! الإشعار يطلع بدون صورة عادي.

use crate::game::Game;
use crate::util;
use std::io::Read;
use std::path::PathBuf;

/// أكبر صورة يقبلها ويندوز في الإشعار.
const MAX_BYTES: u64 = 3 * 1024 * 1024;

fn cache_dir() -> Option<PathBuf> {
    let dir = util::data_dir().ok()?.join("toast-art");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// اسم ثابت للرابط (FNV-1a). دالة صافية.
pub fn name_for(url: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in url.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let ext = if url.to_lowercase().contains(".png") { "png" } else { "jpg" };
    format!("{h:016x}.{ext}")
}

/// مسار صورة على الجهاز: ملف موجود يرجع زي ما هو، ورابط ينحمّل مرة وحدة ويرجع مساره. None لو ما صار.
pub fn local(src: &str) -> Option<PathBuf> {
    let src = src.trim();
    if src.is_empty() {
        return None;
    }
    if src.starts_with("http://") {
        return None; // بدون تشفير: ما نحمّلها
    }
    if !src.starts_with("https://") {
        let path = PathBuf::from(src);
        return path.is_file().then_some(path);
    }
    let path = cache_dir()?.join(name_for(src));
    if path.is_file() {
        return Some(path);
    }
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(10)).build();
    let resp = agent.get(src).set("User-Agent", "M-Launcher/0.1").call().ok()?;
    let mut bytes = Vec::new();
    resp.into_reader().take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    // صفحة خطأ صغيرة أو صورة أكبر من اللي يقبله ويندوز: بدون صورة
    if bytes.len() < 1000 || bytes.len() as u64 > MAX_BYTES {
        return None;
    }
    std::fs::write(&path, &bytes).ok()?;
    Some(path)
}

/// الصورة العريضة للعبة في Steam (خلفية صفحتها).
fn steam_hero(app_id: &str) -> String {
    crate::steam_art::cached()
        .get(app_id)
        .and_then(|a| a.hero.clone())
        .unwrap_or_else(|| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/library_hero.jpg"))
}

/// (الصورة العريضة، الغلاف) للعبة من مكتبتك. ألعاب Steam عريضتها من Steam، و Epic صورتها العريضة من مكتبة Epic.
pub fn for_game(game: &Game) -> (Option<PathBuf>, Option<PathBuf>) {
    let wide = if game.platform == "steam" {
        Some(steam_hero(&game.platform_id))
    } else {
        game.cover_fallback.clone().filter(|u| u.starts_with("http"))
    };
    let cover = game.cover_path.clone().or_else(|| game.cover_fallback.clone());
    (wide.and_then(|w| local(&w)), cover.and_then(|c| local(&c)))
}

/// (الصورة العريضة، الغلاف) لأي لعبة في متجر Steam برقمها (قائمة الرغبات).
pub fn for_steam_app(app_id: &str) -> (Option<PathBuf>, Option<PathBuf>) {
    if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_digit()) {
        return (None, None);
    }
    let cover = crate::steam_art::cached()
        .get(app_id)
        .and_then(|a| a.capsule.clone())
        .unwrap_or_else(|| format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/library_600x900.jpg"));
    (local(&steam_hero(app_id)), local(&cover))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_names_and_local_files() {
        assert_eq!(name_for("https://x/a.jpg"), name_for("https://x/a.jpg"));
        assert_ne!(name_for("https://x/a.jpg"), name_for("https://x/b.jpg"));
        assert!(name_for("https://x/logo.PNG").ends_with(".png"));
        assert!(name_for("https://cdn1.epicgames.com/abc?resize=1&w=400").ends_with(".jpg"));
        assert_eq!(local(""), None);
        assert_eq!(local(r"C:\does\not\exist.jpg"), None);
        assert_eq!(for_steam_app("not-a-number"), (None, None));
    }
}
