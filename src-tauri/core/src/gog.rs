//! اكتشاف ألعاب GOG من الريجستري. تشتغل مباشرة بدون لانشر GOG.

use crate::game::{Game, LaunchTarget, TimeToBeat};
use std::path::Path;
use winreg::RegKey;
use winreg::enums::HKEY_LOCAL_MACHINE;

pub fn detect() -> Vec<Game> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let mut games: Vec<Game> = Vec::new();
    for root in [r"SOFTWARE\WOW6432Node\GOG.com\Games", r"SOFTWARE\GOG.com\Games"] {
        let Ok(key) = hklm.open_subkey(root) else {
            continue;
        };
        for id in key.enum_keys().flatten() {
            let Ok(entry) = key.open_subkey(&id) else {
                continue;
            };
            let get = |name: &str| entry.get_value::<String, _>(name).ok().filter(|s| !s.is_empty());
            // الإضافات (DLC) لها dependsOn وما تنعرض كلعبة مستقلة.
            if get("dependsOn").is_some() || games.iter().any(|g| g.platform_id == id) {
                continue;
            }
            let (Some(name), Some(exe)) = (get("gameName"), get("exe")) else {
                continue;
            };
            let exe = Path::new(&exe);
            games.push(Game {
                id: format!("gog:{id}"),
                name,
                platform: "gog".into(),
                platform_id: id,
                install_path: get("path")
                    .or_else(|| exe.parent().map(|p| p.to_string_lossy().into_owned())),
                installed: exe.is_file(),
                cover_path: None,
                launch: Some(LaunchTarget::exe(exe)),
                time_to_beat: TimeToBeat::default(),
        cover_fallback: None,
        alternatives: Vec::new(),
                last_played: None,
                ownership: None,
                owner: None,
            });
        }
    }
    games
}
