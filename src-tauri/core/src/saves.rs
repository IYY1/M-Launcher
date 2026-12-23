//! نسخ احتياطية لملفات الحفظ (تقدمك في اللعبة).
//!
//! وين نلقى ملفات الحفظ:
//! - Steam Cloud: `Steam\userdata\<الحساب>\<رقم اللعبة>\remote` لكل حساباتك.
//! - PCGamingWiki: مكان الحفظ على ويندوز (`%USERPROFILE%\...` أو `<install>` أو `<steam>\userdata\<uid>\...`).
//!
//! متى: بعد ما تخلص جلسة لعب، وبس لو تغيّر شي (عشان ما نكتب على القرص على الفاضي)، أو لما تطلبها.
//! نبقي آخر 3 نسخ لكل لعبة في `save-backups\<اللعبة>\<وقت النسخة>`، ونتجاوز الحفظ الأكبر من 1 جيجا.

use crate::game::Game;
use crate::util;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const KEEP: usize = 3;
const MAX_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    /// ثواني يونكس (هو نفسه اسم المجلد).
    pub when: u64,
    pub bytes: u64,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SaveInfo {
    /// أماكن الحفظ اللي لقيناها على الجهاز.
    pub locations: Vec<String>,
    /// النسخ، الأحدث أول.
    pub backups: Vec<Backup>,
    /// مجلد النسخ (لزر «افتح المجلد»).
    pub folder: Option<String>,
}

fn backups_root(game: &Game) -> Result<PathBuf, String> {
    let safe: String = game.id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    Ok(util::data_dir()?.join("save-backups").join(safe))
}

/// يحوّل مسار PCGamingWiki لمسارات حقيقية. `<uid>` يصير كل حسابات Steam اللي عندها المجلد. دالة شبه صافية:
/// `env` و `install` و `steam` و `uids` تجي من برا عشان الاختبار.
pub fn expand(pattern: &str, env: &dyn Fn(&str) -> Option<String>, install: Option<&str>, steam: Option<&Path>, uids: &[String]) -> Vec<PathBuf> {
    let mut path = pattern.trim().trim_end_matches(['\\', '/']).to_string();
    // %VAR%
    while let Some(start) = path.find('%') {
        let Some(len) = path[start + 1..].find('%') else { break };
        let name = &path[start + 1..start + 1 + len];
        let Some(value) = env(name) else { return Vec::new() };
        path = format!("{}{}{}", &path[..start], value, &path[start + 2 + len..]);
    }
    if path.contains("<install>") {
        let Some(dir) = install else { return Vec::new() };
        path = path.replace("<install>", dir);
    }
    if path.contains("<steam>") {
        let Some(root) = steam else { return Vec::new() };
        path = path.replace("<steam>", &root.to_string_lossy());
    }
    // قالب ما نعرفه (مثل `<user-id>`) أو نجمة (`*.sav`): ناخذ المجلد اللي قبله، بشرط ما يكون عام
    // زيادة (مثل Documents كله).
    let unknown = |seg: &str| seg.contains(['<', '>', '*', '?', '{']) && seg != "<uid>";
    let segments: Vec<&str> = path.split(['\\', '/']).collect();
    if let Some(cut) = segments.iter().position(|s| unknown(s)) {
        if cut < 5 {
            return Vec::new();
        }
        path = segments[..cut].join("\\");
    }
    if path.contains("<uid>") {
        return uids.iter().map(|u| PathBuf::from(path.replace("<uid>", u))).collect();
    }
    vec![PathBuf::from(path)]
}

/// أماكن ملفات الحفظ الموجودة فعلاً على الجهاز.
pub fn locations(game: &Game) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let steam_root = crate::steam::steam_root();
    let accounts: Vec<String> = crate::steam_owned::selected_accounts().into_iter().map(|a| a.to_string()).collect();
    if game.platform == "steam"
        && let Some(root) = &steam_root {
            for a in &accounts {
                let remote = root.join("userdata").join(a).join(&game.platform_id).join("remote");
                if remote.is_dir() {
                    out.push(remote);
                }
            }
        }
    if let Some(pattern) = crate::pcgw::cached(&game.id).and_then(|f| f.save_path) {
        let env = |name: &str| std::env::var(name).ok();
        for p in expand(&pattern, &env, game.install_path.as_deref(), steam_root.as_deref(), &accounts) {
            let (np, inside) = (util::norm(&p), |a: &str, b: &str| util::is_inside(a, b));
            if p.exists() && !out.iter().any(|o| inside(&np, &util::norm(o)) || inside(&util::norm(o), &np)) {
                out.push(p);
            }
        }
    }
    out
}

/// حجم وآخر تعديل لكل الملفات (عشان نعرف إذا تغيّر شي من آخر نسخة).
fn signature(paths: &[PathBuf]) -> (u64, u64, u64) {
    let (mut bytes, mut newest, mut count) = (0u64, 0u64, 0u64);
    fn walk(p: &Path, bytes: &mut u64, newest: &mut u64, count: &mut u64) {
        let Ok(meta) = std::fs::metadata(p) else { return };
        if meta.is_dir() {
            if let Ok(entries) = std::fs::read_dir(p) {
                for e in entries.flatten() {
                    walk(&e.path(), bytes, newest, count);
                }
            }
        } else {
            *bytes += meta.len();
            *count += 1;
            let modified = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            *newest = (*newest).max(modified);
        }
    }
    for p in paths {
        walk(p, &mut bytes, &mut newest, &mut count);
    }
    (bytes, newest, count)
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_file() {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from, to)?;
        return Ok(());
    }
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        copy_all(&e.path(), &to.join(e.file_name()))?;
    }
    Ok(())
}

pub fn list(game: &Game) -> Vec<Backup> {
    let Ok(root) = backups_root(game) else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(&root) else { return Vec::new() };
    let mut out: Vec<Backup> = entries
        .flatten()
        .filter_map(|e| {
            let when: u64 = e.file_name().to_string_lossy().parse().ok()?;
            let (bytes, _, _) = signature(&[e.path()]);
            Some(Backup { when, bytes })
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.when));
    out
}

pub fn info(game: &Game) -> SaveInfo {
    SaveInfo {
        locations: locations(game).iter().map(|p| p.to_string_lossy().into_owned()).collect(),
        backups: list(game),
        folder: backups_root(game).ok().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().into_owned()),
    }
}

/// ياخذ نسخة لو تغيّر شي من آخر نسخة. `force`: حتى لو ما تغير. يرجع النسخة الجديدة، أو None لو ما احتاج.
pub fn backup(game: &Game, force: bool) -> Result<Option<Backup>, String> {
    let paths = locations(game);
    if paths.is_empty() {
        return Err(util::tr("ما نعرف وين تحفظ هاللعبة على جهازك.", "We don't know where this game keeps its saves on your PC.").into());
    }
    let sig = signature(&paths);
    if sig.0 > MAX_BYTES {
        return Err(util::tr("ملفات الحفظ أكبر من 1 جيجا، فما نسختها.", "The saves are over 1 GB, so they weren't copied.").into());
    }
    let root = backups_root(game)?;
    let last_file = root.join("last.json");
    let last: Option<(u64, u64, u64)> = std::fs::read_to_string(&last_file).ok().and_then(|t| serde_json::from_str(&t).ok());
    if !force && last == Some(sig) {
        return Ok(None);
    }
    let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dest = root.join(when.to_string());
    for (i, p) in paths.iter().enumerate() {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "save".into());
        copy_all(p, &dest.join(format!("{}-{name}", i + 1))).map_err(|e| e.to_string())?;
    }
    // مكان كل نسخة عشان تعرف وين ترجّعها.
    let origins: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
    let _ = std::fs::write(dest.join("from.txt"), origins.join("\r\n"));
    let _ = std::fs::write(&last_file, serde_json::to_string(&sig).unwrap_or_default());
    // نبقي آخر 3 (نسخنا نحن، مو ملفات اللعبة).
    for old in list(game).into_iter().skip(KEEP) {
        let _ = std::fs::remove_dir_all(root.join(old.when.to_string()));
    }
    Ok(Some(Backup { when, bytes: sig.0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_save_paths() {
        let env = |name: &str| match name {
            "USERPROFILE" => Some(r"C:\Users\Me".to_string()),
            _ => None,
        };
        assert_eq!(
            expand(r"%USERPROFILE%\Documents\My Games\Game\", &env, None, None, &[]),
            vec![PathBuf::from(r"C:\Users\Me\Documents\My Games\Game")]
        );
        assert_eq!(
            expand(r"<steam>\userdata\<uid>\2767030\", &env, None, Some(Path::new(r"C:\Steam")), &["1".into(), "2".into()]),
            vec![PathBuf::from(r"C:\Steam\userdata\1\2767030"), PathBuf::from(r"C:\Steam\userdata\2\2767030")]
        );
        assert_eq!(expand(r"<install>\Saves", &env, Some(r"D:\Games\X"), None, &[]), vec![PathBuf::from(r"D:\Games\X\Saves")]);
        assert!(expand(r"%UNKNOWN%\x", &env, None, None, &[]).is_empty());
        assert!(expand(r"<install>\Saves", &env, None, None, &[]).is_empty());
        // قالب ما نعرفه: المجلد اللي قبله.
        let local = |name: &str| (name == "LOCALAPPDATA").then(|| r"C:\Users\Me\AppData\Local".to_string());
        assert_eq!(
            expand(r"%LOCALAPPDATA%\Hogwarts Legacy\Saved\SaveGames\<user-id>\", &local, None, None, &[]),
            vec![PathBuf::from(r"C:\Users\Me\AppData\Local\Hogwarts Legacy\Saved\SaveGames")]
        );
        // بس مو مجلد عام زيادة.
        assert!(expand(r"%USERPROFILE%\*.sav", &env, None, None, &[]).is_empty());
    }
}
