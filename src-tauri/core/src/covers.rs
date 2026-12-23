//! أغلفة الألعاب المحفوظة محلياً في `%APPDATA%\MESH-Launcher\covers`.
//!
//! الحين: ننسخ غلاف لعبة Steam من كاش Steam نفسه، فيطلع بدون إنترنت وحتى للألعاب
//! الجديدة اللي رابطها على سيرفرات Steam مختلف.

use crate::game::Game;
use std::fs;
use std::path::{Path, PathBuf};

const STEAM_COVER: &str = "library_600x900.jpg";
const STEAM_COVER_NEW: &str = "library_capsule.jpg";

/// يدور الغلاف العمودي في كاش Steam. النسخ الجديدة تحطه داخل مجلد فرعي باسم عشوائي.
pub fn steam_cover_source(steam_root: &Path, app_id: &str) -> Option<PathBuf> {
    let dir = steam_root.join("appcache").join("librarycache").join(app_id);
    let mut folders = vec![dir.clone()];
    folders.extend(fs::read_dir(&dir).ok()?.flatten().map(|entry| entry.path()));
    // الألعاب الجديدة غلافها باسم library_capsule.jpg بدل library_600x900.jpg.
    [STEAM_COVER, STEAM_COVER_NEW].iter().find_map(|name| {
        folders
            .iter()
            .map(|folder| folder.join(name))
            .find(|path| path.is_file())
    })
}

/// ينسخ أغلفة ألعاب Steam إلى `dest` ويخلي `cover_path` يأشر على النسخة المحلية.
/// الرابط القديم يبقى في `cover_fallback` لو الملف المحلي ما اشتغل.
pub fn cache_steam(games: &mut [Game], steam_root: &Path, dest: &Path) {
    if fs::create_dir_all(dest).is_err() {
        return;
    }
    for game in games.iter_mut().filter(|g| g.platform == "steam") {
        let target = dest.join(format!("steam-{}.jpg", game.platform_id));
        if !target.is_file() {
            let Some(source) = steam_cover_source(steam_root, &game.platform_id) else {
                continue;
            };
            if fs::copy(&source, &target).is_err() {
                continue;
            }
        }
        game.cover_fallback = game.cover_path.take();
        game.cover_path = Some(target.to_string_lossy().into_owned());
    }
}

/// شعار اللعبة اللي داخل مجلدها (Xbox): الواجهة ما تقدر تفتح إلا مجلد أغلفتنا، فننسخه فيه.
pub fn cache_fallbacks(games: &mut [Game], dest: &Path) {
    if fs::create_dir_all(dest).is_err() {
        return;
    }
    for game in games {
        let Some(source) = game.cover_fallback.take().filter(|s| !s.starts_with("http")) else { continue };
        let id: String = game.platform_id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' }).collect();
        let target = dest.join(format!("{}-{id}.png", game.platform));
        if target.is_file() || fs::copy(&source, &target).is_ok() {
            game.cover_fallback = Some(target.to_string_lossy().into_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steam;

    #[test]
    fn copies_from_both_cache_layouts() {
        let root = std::env::temp_dir().join(format!("mesh-covers-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let cache = root.join("appcache").join("librarycache");
        fs::create_dir_all(cache.join("620")).unwrap();
        fs::write(cache.join("620").join(STEAM_COVER), b"old-layout").unwrap();
        fs::create_dir_all(cache.join("777").join("abc123")).unwrap();
        fs::write(cache.join("777").join("abc123").join(STEAM_COVER), b"new-layout").unwrap();

        fs::create_dir_all(cache.join("888").join("def456")).unwrap();
        fs::write(cache.join("888").join("def456").join(STEAM_COVER_NEW), b"capsule").unwrap();

        let manifest = |id: &str| format!(r#""AppState" {{ "appid" "{id}" "name" "Game {id}" "installdir" "x" }}"#);
        let mut games: Vec<Game> = ["620", "777", "999", "888"]
            .iter()
            .map(|id| steam::parse_manifest(&manifest(id), &root).unwrap())
            .collect();
        let dest = root.join("covers");
        cache_steam(&mut games, &root, &dest);

        assert_eq!(fs::read(dest.join("steam-620.jpg")).unwrap(), b"old-layout");
        assert_eq!(fs::read(dest.join("steam-777.jpg")).unwrap(), b"new-layout");
        assert_eq!(fs::read(dest.join("steam-888.jpg")).unwrap(), b"capsule");
        assert!(games[0].cover_path.as_deref().unwrap().ends_with("steam-620.jpg"));
        assert!(games[0].cover_fallback.as_deref().unwrap().starts_with("https://"));
        // لعبة ما لها غلاف في الكاش تبقى على رابط الإنترنت.
        assert!(games[2].cover_path.as_deref().unwrap().starts_with("https://"));
        assert!(games[2].cover_fallback.is_none());

        fs::remove_dir_all(&root).unwrap();
    }
}
