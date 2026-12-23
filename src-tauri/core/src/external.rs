//! الألعاب اللي يضيفها المستخدم بيده باختيار ملف exe. هذا الحل الأخير
//! للعبة اللي ما لقطها الفحص التلقائي.
//! تنحفظ في `%APPDATA%\MESH-Launcher\external-games.json`.

use crate::game::{Game, LaunchTarget, TimeToBeat};
use crate::util;
use serde::{Deserialize, Serialize};
use std::path::Path;

const FILE: &str = "external-games.json";

#[derive(Serialize, Deserialize, Clone)]
struct Stored {
    id: String,
    name: String,
    exe_path: String,
    #[serde(default)]
    last_played: Option<String>,
}

fn to_game(s: &Stored) -> Game {
    let exe = Path::new(&s.exe_path);
    Game {
        id: s.id.clone(),
        name: s.name.clone(),
        platform: "external".into(),
        platform_id: s.exe_path.clone(),
        install_path: exe.parent().map(|p| p.to_string_lossy().into_owned()),
        installed: exe.is_file(),
        cover_path: None,
        launch: Some(LaunchTarget::exe(exe)),
        time_to_beat: TimeToBeat::default(),
        cover_fallback: None,
        alternatives: Vec::new(),
        last_played: s.last_played.clone(),
        ownership: None,
        owner: None,
    }
}

/// يقترح اسم للعبة من اسم الملف، وإذا الاسم عام (game.exe) ياخذ اسم المجلد.
pub fn suggest_game_name(path: String) -> String {
    const GENERIC: [&str; 8] = [
        "game", "launcher", "start", "play", "run", "main", "client", "app",
    ];
    let p = Path::new(&path);
    let stem = p
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = if GENERIC.contains(&stem.to_lowercase().as_str()) {
        p.parent()
            .and_then(|d| d.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or(stem)
    } else {
        stem
    };
    let lower = base.to_lowercase();
    let cut = ["-win64-shipping", "-win64", "_x64", "-x64", "_win64"]
        .iter()
        .find_map(|suffix| lower.strip_suffix(suffix).map(str::len))
        .unwrap_or(base.len());
    base[..cut]
        .replace(['_', '-', '.'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn list_external_games() -> Result<Vec<Game>, String> {
    let stored: Vec<Stored> = util::read_json(FILE)?;
    Ok(stored.iter().map(to_game).collect())
}

pub fn add_external_game(path: String, name: String) -> Result<Game, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(crate::util::tr("اكتب اسم اللعبة", "Enter the game's name").into());
    }
    let exe = Path::new(&path);
    if !exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) || !exe.is_file() {
        return Err(crate::util::tr("اختر ملف exe موجود", "Choose an existing exe file").into());
    }
    let mut games: Vec<Stored> = util::read_json(FILE)?;
    let id = util::path_id(exe);
    if games.iter().any(|g| g.id == id) {
        return Err(crate::util::tr("هاللعبة مضافة من قبل", "This game is already added").into());
    }
    let stored = Stored {
        id,
        name: name.to_string(),
        exe_path: path,
        last_played: None,
    };
    games.push(stored.clone());
    util::write_json(FILE, &games)?;
    Ok(to_game(&stored))
}

/// يشيل اللعبة من قائمتنا فقط. ملفات اللعبة نفسها ما تنلمس.
/// يرجع true إذا كانت مضافة بيد المستخدم.
pub fn remove_external_game(id: &str) -> Result<bool, String> {
    let mut games: Vec<Stored> = util::read_json(FILE)?;
    let before = games.len();
    games.retain(|g| g.id != id);
    if games.len() == before {
        return Ok(false);
    }
    util::write_json(FILE, &games)?;
    Ok(true)
}

/// يسجل إن اللعبة انلعبت اليوم (للألعاب المضافة باليد فقط).
pub fn mark_played(id: &str) -> Result<(), String> {
    let mut games: Vec<Stored> = util::read_json(FILE)?;
    let Some(game) = games.iter_mut().find(|g| g.id == id) else {
        return Ok(());
    };
    game.last_played = Some(util::today());
    util::write_json(FILE, &games)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_readable_names() {
        let name = |p: &str| suggest_game_name(p.to_string());
        assert_eq!(name(r"D:\Games\Garden Galaxy\GardenGalaxy.exe"), "GardenGalaxy");
        assert_eq!(name(r"D:\Games\Hollow Knight\game.exe"), "Hollow Knight");
        assert_eq!(name(r"D:\X\My_Cool-Game-Win64-Shipping.exe"), "My Cool Game");
        assert_eq!(name(r"D:\X\Tunic_x64.exe"), "Tunic");
    }
}
