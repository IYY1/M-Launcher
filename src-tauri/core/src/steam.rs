//! اكتشاف ألعاب Steam المثبتة من `libraryfolders.vdf` وملفات `appmanifest_*.acf`.

use crate::game::{Game, LaunchTarget, TimeToBeat};
use crate::{util, vdf};
use std::fs;
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// أشياء Steam ينزلها وهي مو ألعاب.
const NOT_GAMES: [&str; 5] = [
    "228980",  // Steamworks Common Redistributables
    "250820",  // SteamVR
    "1070560", // Steam Linux Runtime
    "1391110", // Steam Linux Runtime - Soldier
    "1628350", // Steam Linux Runtime - Sniper
];

pub fn steam_root() -> Option<PathBuf> {
    let from = |hive, key: &str, value: &str| -> Option<PathBuf> {
        let path: String = RegKey::predef(hive).open_subkey(key).ok()?.get_value(value).ok()?;
        // الريجستري يكتب المسار بـ `/`، نوحده.
        let path = PathBuf::from(path.replace('/', "\\"));
        path.is_dir().then_some(path)
    };
    from(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")
        .or_else(|| from(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath"))
        .or_else(|| from(HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"))
}

/// كل مجلدات المكتبة على كل الأقراص، ومنها مجلد Steam نفسه.
pub fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![root.to_path_buf()];
    if let Ok(text) = fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf")) {
        let parsed = vdf::parse(&text);
        if let Some(folders) = parsed.get("libraryfolders") {
            for (_, entry) in folders.entries() {
                if let Some(path) = entry.str("path") {
                    libs.push(PathBuf::from(path));
                }
            }
        }
    }
    let mut seen = Vec::new();
    libs.retain(|lib| {
        let key = util::norm(lib);
        let fresh = !seen.contains(&key);
        seen.push(key);
        fresh
    });
    libs
}

/// يحول ملف appmanifest واحد إلى لعبة. `library` هو مجلد المكتبة اللي فيه `steamapps`.
pub fn parse_manifest(text: &str, library: &Path) -> Option<Game> {
    let parsed = vdf::parse(text);
    let app = parsed.get("AppState")?;
    let app_id = app.str("appid")?.to_string();
    let name = app.str("name")?.to_string();
    if NOT_GAMES.contains(&app_id.as_str())
        || name.starts_with("Proton ")
        || name.starts_with("Steam Linux Runtime")
        || name.starts_with("Steamworks Common")
        || ["Soundtrack", "Bonus Content", "Dedicated Server"]
            .iter()
            .any(|extra| name.ends_with(extra))
    {
        return None;
    }
    let install = app
        .str("installdir")
        .map(|d| library.join("steamapps").join("common").join(d));
    let last_played = app
        .str("LastPlayed")
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&s| s > 0)
        .map(util::iso_date);
    // Steam يسوي مجلد اللعبة أول ما يبدأ التنزيل، فالمجلد لحاله ما يكفي. StateFlags فيه بت 4
    // (FullyInstalled) لما اللعبة خلصت مرة وحدة على الأقل؛ تحديث للعبة مثبتة يخليه موجود.
    let fully_installed = app
        .str("StateFlags")
        .and_then(|s| s.parse::<u32>().ok())
        .is_none_or(|flags| flags & 4 != 0);
    Some(Game {
        id: format!("steam:{app_id}"),
        name,
        platform: "steam".into(),
        installed: fully_installed && install.as_deref().is_some_and(Path::is_dir),
        install_path: install.map(|p| p.to_string_lossy().into_owned()),
        // مؤقت: الغلاف من سيرفرات Steam. الحفظ المحلي يجي مع قاعدة البيانات.
        cover_path: Some(format!(
            "https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/library_600x900.jpg"
        )),
        launch: Some(LaunchTarget::uri(format!("steam://rungameid/{app_id}"))),
        platform_id: app_id,
        time_to_beat: TimeToBeat::default(),
        cover_fallback: None,
        alternatives: Vec::new(),
        last_played,
        ownership: None,
        owner: None,
    })
}

pub use crate::game::Download;

/// من ملف appmanifest: حالة التنزيل لو اللعبة مو مكتملة، أو التحديث لو مثبتة وعندها تحديث. دالة صافية.
/// (الضغط على «ثبّت» يسوي اختصار على سطح المكتب على طول، حتى لو التنزيل وقف، مثل «تنتظر في العائلة».)
pub fn download_state(text: &str) -> Option<(String, Download)> {
    let parsed = vdf::parse(text);
    let app = parsed.get("AppState")?;
    let id = app.str("appid")?;
    let flags: u32 = app.str("StateFlags")?.parse().ok()?;
    // بت 4 = مثبتة كاملة (لو فيها تحديث تظل تنلعب). بت 2 = تحتاج تحديث، 256 = يتحدث الحين، 1024 = بدأ.
    let installed = flags & 4 != 0;
    if installed && flags & (2 | 256 | 1024) == 0 {
        return None;
    }
    let number = |key: &str| app.str(key).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let (total, done) = (number("BytesToDownload"), number("BytesDownloaded"));
    let percent = (done.min(total) * 100).checked_div(total).unwrap_or(0) as u32;
    // بت 256 = التحديث/التنزيل شغال الحين.
    Some((format!("steam:{id}"), Download { percent: Some(percent), running: flags & 256 != 0, update: installed }))
}

/// حالة لعبة Steam بعد ما ضغطت «العب»: شغالة؟ ولا Steam يحدّثها أول؟ (للشريط اللي فوق).
#[derive(serde::Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchState {
    /// اللعبة اشتغلت.
    pub running: bool,
    /// Steam يحمّل تحديث لها الحين.
    pub updating: bool,
    /// نسبة التحديث (من ملف اللعبة في Steam).
    pub percent: Option<u32>,
    /// كم جيجا نزل وكم الكل.
    pub done_gb: f64,
    pub total_gb: f64,
}

/// يقرا حالة اللعبة من ريجستري Steam (`Apps\<id>`) وملفها `appmanifest`. خفيف: ريجستري + ملف صغير.
pub fn launch_state(app_id: &str) -> LaunchState {
    let mut state = LaunchState::default();
    if !app_id.chars().all(|c| c.is_ascii_digit()) || app_id.is_empty() {
        return state;
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(steam) = hkcu.open_subkey(r"Software\Valve\Steam") {
        let running_id: u32 = steam.get_value("RunningAppID").unwrap_or(0);
        state.running = running_id.to_string() == app_id;
    }
    if let Ok(app) = hkcu.open_subkey(format!(r"Software\Valve\Steam\Apps\{app_id}")) {
        state.running |= app.get_value::<u32, _>("Running").unwrap_or(0) == 1;
        state.updating = app.get_value::<u32, _>("Updating").unwrap_or(0) == 1;
    }
    if let Some(root) = steam_root() {
        for library in libraries(&root) {
            let Ok(text) = fs::read_to_string(library.join("steamapps").join(format!("appmanifest_{app_id}.acf"))) else { continue };
            let parsed = vdf::parse(&text);
            if let Some(app) = parsed.get("AppState") {
                let number = |key: &str| app.str(key).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                let flags = number("StateFlags");
                // 256 = التحديث شغال الحين
                state.updating |= flags & 256 != 0;
                let (total, done) = (number("BytesToDownload"), number("BytesDownloaded"));
                if state.updating && total > 0 {
                    state.percent = Some((done.min(total) * 100 / total) as u32);
                    state.done_gb = done as f64 / 1e9;
                    state.total_gb = total as f64 / 1e9;
                }
            }
            break;
        }
    }
    if state.running {
        state.updating = false;
    }
    state
}

/// كل ألعاب Steam اللي تنزيلها ما اكتمل.
pub fn downloads() -> std::collections::BTreeMap<String, Download> {
    let Some(root) = steam_root() else { return Default::default() };
    let mut out = std::collections::BTreeMap::new();
    for library in libraries(&root) {
        let Ok(entries) = fs::read_dir(library.join("steamapps")) else { continue };
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().to_lowercase();
            if !file.starts_with("appmanifest_") || !file.ends_with(".acf") {
                continue;
            }
            let Ok(text) = fs::read_to_string(entry.path()) else { continue };
            if let Some((id, state)) = download_state(&text) {
                out.insert(id, state);
            }
        }
    }
    out
}

pub fn detect() -> Vec<Game> {
    let Some(root) = steam_root() else {
        return Vec::new();
    };
    let mut games: Vec<Game> = Vec::new();
    for library in libraries(&root) {
        let Ok(entries) = fs::read_dir(library.join("steamapps")) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().to_lowercase();
            if !file.starts_with("appmanifest_") || !file.ends_with(".acf") {
                continue;
            }
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            if let Some(game) = parse_manifest(&text, &library)
                && !games.iter().any(|g| g.id == game.id) {
                    games.push(game);
                }
        }
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORTAL: &str = r#""AppState"
{
	"appid"		"620"
	"name"		"Portal 2"
	"StateFlags"		"4"
	"installdir"		"Portal 2"
	"LastPlayed"		"1794528000"
}"#;

    #[test]
    fn a_game_still_downloading_is_not_installed() {
        // مثل SILENT HILL 2 وهو يتنزل (StateFlags 1042: بدأ التحديث وما خلص ولا مرة)، والمجلد موجود.
        let root = std::env::temp_dir().join(format!("mesh-steam-state-{}", std::process::id()));
        std::fs::create_dir_all(root.join("steamapps").join("common").join("Portal 2")).unwrap();
        let downloading = PORTAL.replace("\"StateFlags\"\t\t\"4\"", "\"StateFlags\"\t\t\"1042\"");
        assert!(!parse_manifest(&downloading, &root).unwrap().installed);
        let updating = PORTAL.replace("\"StateFlags\"\t\t\"4\"", "\"StateFlags\"\t\t\"1030\"");
        assert!(parse_manifest(&updating, &root).unwrap().installed, "an update of an installed game");
        assert!(parse_manifest(PORTAL, &root).unwrap().installed);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn reads_a_game() {
        let g = parse_manifest(PORTAL, Path::new(r"D:\SteamLibrary")).unwrap();
        assert_eq!(g.id, "steam:620");
        assert_eq!(g.name, "Portal 2");
        assert_eq!(
            g.install_path.as_deref(),
            Some(r"D:\SteamLibrary\steamapps\common\Portal 2")
        );
        assert_eq!(g.launch.unwrap().target, "steam://rungameid/620");
        assert_eq!(g.last_played.as_deref(), Some("2026-11-13"));
    }

    #[test]
    fn skips_tools() {
        let redist = PORTAL.replace("620", "228980");
        assert!(parse_manifest(&redist, Path::new("D:\\")).is_none());
        let proton = PORTAL.replace("Portal 2", "Proton Experimental");
        assert!(parse_manifest(&proton, Path::new("D:\\")).is_none());
        assert!(parse_manifest("garbage", Path::new("D:\\")).is_none());
    }

    #[test]
    fn reads_unfinished_downloads() {
        let stuck = "\"AppState\"
{
\"appid\"	\"2124490\"
\"StateFlags\"	\"1042\"
\"BytesToDownload\"	\"35524056736\"
\"BytesDownloaded\"	\"4963170112\"
}
";
        assert_eq!(download_state(stuck), Some(("steam:2124490".into(), Download { percent: Some(13), running: false, update: false })));
        let queued = "\"AppState\"
{
\"appid\"	\"1989270\"
\"StateFlags\"	\"1026\"
\"BytesToDownload\"	\"0\"
}
";
        assert_eq!(download_state(queued), Some(("steam:1989270".into(), Download { percent: Some(0), running: false, update: false })));
        let running = "\"AppState\"
{
\"appid\"	\"1\"
\"StateFlags\"	\"1282\"
\"BytesToDownload\"	\"100\"
\"BytesDownloaded\"	\"50\"
}
";
        assert_eq!(download_state(running).map(|d| d.1), Some(Download { percent: Some(50), running: true, update: false }));
        let installed = "\"AppState\"
{
\"appid\"	\"2379780\"
\"StateFlags\"	\"4\"
}
";
        assert_eq!(download_state(installed), None);
        let update_waiting = "\"AppState\"
{
\"appid\"	\"2868840\"
\"StateFlags\"	\"6\"
}
";
        assert_eq!(download_state(update_waiting).map(|d| d.1), Some(Download { percent: Some(0), running: false, update: true }));
        let updating = "\"AppState\"
{
\"appid\"	\"2868840\"
\"StateFlags\"	\"1286\"
\"BytesToDownload\"	\"200\"
\"BytesDownloaded\"	\"50\"
}
";
        assert_eq!(download_state(updating).map(|d| d.1), Some(Download { percent: Some(25), running: true, update: true }));
    }
}

