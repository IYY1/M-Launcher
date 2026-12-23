//! «التخزين» في الإعدادات: كم ماخذ البرنامج وتنظيف ملفاته المؤقتة، والألعاب المثبتة اللي ما لعبتها من فترة
//! وكم تاخذ (الحجم من ملفات Steam و Epic نفسها: SizeOnDisk و InstallSize، بدون ما نمشي على القرص).
//! البرنامج ما يحذف ولا لعبة: «إلغاء التثبيت» يفتح نافذة Steam (هو يسألك)، و Epic يفتح اللانشر.

use crate::game::Game;
use crate::util;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;

/// ملفات تنجاب من النت من جديد لما تنحتاج: آمن نمسحها.
const CACHE_FILES: &[&str] = &[
    "game-news.json",
    "game-details.json",
    "requirements.json",
    "steam-top.json",
    "steam-sales.json",
    "epic-free.json",
    "itad-history.json",
    "achievement-percent.json",
];

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    /// كل مجلد البرنامج.
    pub total_mb: f64,
    /// اللي ينمسح بـ «نظّف»: كاش النوافذ المخفية وملفات تنجاب من جديد.
    pub cache_mb: f64,
    /// بياناتك (اللي في النسخة الاحتياطية) وصور الألعاب.
    pub data_mb: f64,
}

fn mb(bytes: u64) -> f64 {
    (bytes as f64 / 1_048_576.0 * 10.0).round() / 10.0
}

fn cache_bytes(data: &std::path::Path) -> u64 {
    let mut total = 0;
    for dir in ["steam-web", "discord-web"] {
        total += webcache_size(&data.join(dir));
    }
    total + CACHE_FILES.iter().filter_map(|f| fs::metadata(data.join(f)).ok()).map(|m| m.len()).sum::<u64>()
}

/// حجم مجلدات الكاش بس داخل مجلد متصفح (مو الكوكيز).
fn webcache_size(dir: &std::path::Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| if crate::webcache::is_cache_dir(&e.file_name().to_string_lossy()) { crate::webcache::size(&e.path()) } else { webcache_size(&e.path()) })
        .sum()
}

pub fn info() -> Info {
    let Ok(data) = util::data_dir() else { return Info::default() };
    let total = crate::webcache::size(&data);
    let cache = cache_bytes(&data);
    Info { total_mb: mb(total), cache_mb: mb(cache), data_mb: mb(total.saturating_sub(cache)) }
}

/// يمسح الكاش (حتى لو صغير) وملفات تنجاب من جديد. الدخول والبيانات ما تنلمس. يرجع كم ميجا انمسح.
pub fn clean() -> f64 {
    let Ok(data) = util::data_dir() else { return 0.0 };
    let mut freed = 0;
    for dir in ["steam-web", "discord-web"] {
        freed += crate::webcache::trim(&data.join(dir));
    }
    for f in CACHE_FILES {
        let path = data.join(f);
        if let Ok(m) = fs::metadata(&path)
            && fs::remove_file(&path).is_ok() {
                freed += m.len();
            }
    }
    crate::errlog::log("cleanup", &format!("cleared {} MB from Settings → Storage", mb(freed)));
    mb(freed)
}

/// حجم كل لعبة مثبتة (بايت) من ملفات المتاجر. دالة صافية على النص.
pub fn steam_size(manifest: &str) -> Option<(String, u64)> {
    let parsed = crate::vdf::parse(manifest);
    let state = parsed.get("AppState")?;
    let app = state.str("appid")?.to_string();
    let size: u64 = state.str("SizeOnDisk")?.parse().ok()?;
    Some((format!("steam:{app}"), size))
}

pub fn epic_size(item: &str) -> Option<(String, u64)> {
    let game = crate::epic::parse_item(item)?;
    let value: serde_json::Value = serde_json::from_str(item).ok()?;
    Some((game.id, value.get("InstallSize")?.as_u64()?))
}

/// يستخرج حرف القرص بصيغة موحّدة مثل `"C:"` أو `"D:"` من أي مسار ويندوز (بما فيها `\\?\D:\...`). دالة صافية.
pub fn drive_letter(path: &str) -> Option<String> {
    let trimmed = path.trim();
    let stripped = trimmed
        .strip_prefix(r"\\?\")
        .or_else(|| trimmed.strip_prefix("//?/"))
        .unwrap_or(trimmed);
    let mut chars = stripped.chars();
    let letter = chars.next()?;
    if letter.is_ascii_alphabetic() && chars.next() == Some(':') {
        return Some(format!("{}:", letter.to_ascii_uppercase()));
    }
    None
}

fn round_gb(bytes: u64) -> f64 {
    (bytes as f64 / 1_073_741_824.0 * 10.0).round() / 10.0
}

/// بيانات مجمّعة من ملفات المتاجر (Steam و Epic): الحجم + حرف القرص + المسار.
struct StoreMeta {
    sizes: BTreeMap<String, u64>,
    drives: BTreeMap<String, String>,
    paths: BTreeMap<String, String>,
}

fn store_meta() -> StoreMeta {
    let mut sizes = BTreeMap::new();
    let mut drives = BTreeMap::new();
    let mut paths = BTreeMap::new();
    if let Some(root) = crate::steam::steam_root() {
        for lib in crate::steam::libraries(&root) {
            let lib_str = lib.to_string_lossy().to_string();
            let lib_drive = drive_letter(&lib_str);
            let Ok(entries) = fs::read_dir(lib.join("steamapps")) else { continue };
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with("appmanifest_") && name.ends_with(".acf")
                    && let Ok(text) = fs::read_to_string(e.path()) {
                        let parsed = crate::vdf::parse(&text);
                        if let Some(state) = parsed.get("AppState")
                            && let Some(app) = state.str("appid") {
                                let id = format!("steam:{app}");
                                if let Some(size) = state.str("SizeOnDisk").and_then(|s| s.parse::<u64>().ok()) {
                                    sizes.insert(id.clone(), size);
                                }
                                if let Some(d) = &lib_drive {
                                    drives.insert(id.clone(), d.clone());
                                }
                                if let Some(dir) = state.str("installdir").filter(|s| !s.is_empty()) {
                                    let full = lib.join("steamapps").join("common").join(dir);
                                    paths.insert(id, full.to_string_lossy().to_string());
                                }
                            }
                    }
            }
        }
    }
    if let Ok(entries) = fs::read_dir(crate::epic::manifests_dir()) {
        for e in entries.flatten() {
            if e.path().extension().is_some_and(|x| x == "item")
                && let Ok(text) = fs::read_to_string(e.path())
                    && let Some(game) = crate::epic::parse_item(&text)
                        && let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                            if let Some(size) = value.get("InstallSize").and_then(|v| v.as_u64()) {
                                sizes.insert(game.id.clone(), size);
                            }
                            if let Some(loc) = value.get("InstallLocation").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                                if let Some(d) = drive_letter(loc) {
                                    drives.insert(game.id.clone(), d);
                                }
                                paths.insert(game.id, loc.to_string());
                            }
                        }
        }
    }
    // لانشر Epic الجديد: المجلد من installations.jsonl والحجم من disk-size-cache.json
    let epic_sizes = crate::epic::v2_disk_sizes();
    for inst in crate::epic::v2_installs() {
        let id = format!("epic:{}", inst.artifact_id);
        if let Some(size) = epic_sizes.get(&inst.artifact_id) {
            sizes.insert(id.clone(), *size);
        }
        if let Some(d) = drive_letter(&inst.dir) {
            drives.insert(id.clone(), d);
        }
        paths.insert(id, inst.dir);
    }
    StoreMeta { sizes, drives, paths }
}

fn game_drive(g: &Game, manifest_drives: &BTreeMap<String, String>) -> String {
    g.install_path
        .as_deref()
        .and_then(drive_letter)
        .or_else(|| g.launch.as_ref().filter(|l| l.kind == "exe").and_then(|l| drive_letter(&l.target)))
        .or_else(|| manifest_drives.get(&g.id).cloned())
        .unwrap_or_default()
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct InstalledGame {
    pub id: String,
    pub name: String,
    pub platform: String,
    /// حرف القرص (مثل "C:" أو "D:") أو فارغ لو ما فيه مسار.
    pub drive: String,
    /// المسار الكامل للمجلد (للتلميح وفتح المجلد).
    pub path: Option<String>,
    /// الحجم بالجيجابايت من ملف المتجر (None للألعاب اللي ما لها حجم مسجّل في المتجر).
    pub gb: Option<f64>,
}

/// كل الألعاب المثبتة على الجهاز مع قرصها (C: / D: / ...) وحجمها إن توفّر، الأكبر ثم الأبجدي. دالة صافية.
pub fn pick_installed(
    games: &[Game],
    sizes: &BTreeMap<String, u64>,
    manifest_drives: &BTreeMap<String, String>,
    manifest_paths: &BTreeMap<String, String>,
) -> Vec<InstalledGame> {
    let mut out: Vec<InstalledGame> = games
        .iter()
        .filter(|g| g.installed)
        .map(|g| {
            let drive = game_drive(g, manifest_drives);
            let path = g
                .install_path
                .clone()
                .filter(|p| !p.trim().is_empty())
                .or_else(|| manifest_paths.get(&g.id).cloned())
                .or_else(|| {
                    g.launch
                        .as_ref()
                        .filter(|l| l.kind == "exe" && !l.target.trim().is_empty())
                        .map(|l| l.target.clone())
                });
            let gb = sizes.get(&g.id).copied().map(round_gb);
            InstalledGame {
                id: g.id.clone(),
                name: g.name.clone(),
                platform: g.platform.clone(),
                drive,
                path,
                gb,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        let sa = a.gb.unwrap_or(-1.0);
        let sb = b.gb.unwrap_or(-1.0);
        sb.total_cmp(&sa)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

pub fn installed(games: &[Game]) -> Vec<InstalledGame> {
    let meta = store_meta();
    pick_installed(games, &meta.sizes, &meta.drives, &meta.paths)
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Unused {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub drive: String,
    pub gb: f64,
    /// آخر مرة لعبتها (ثواني يونكس)، 0 = ما لعبتها أبد.
    pub last_played: u64,
}

/// الألعاب المثبتة اللي ما لعبتها من `days` يوم (أو أبد)، الأكبر أول. دالة صافية.
pub fn pick_unused(games: &[Game], sizes: &BTreeMap<String, u64>, last: &BTreeMap<String, u64>, days: u64, now: u64) -> Vec<Unused> {
    pick_unused_with_drives(games, sizes, &BTreeMap::new(), last, days, now)
}

pub fn pick_unused_with_drives(
    games: &[Game],
    sizes: &BTreeMap<String, u64>,
    manifest_drives: &BTreeMap<String, String>,
    last: &BTreeMap<String, u64>,
    days: u64,
    now: u64,
) -> Vec<Unused> {
    let cutoff = now.saturating_sub(days * 86_400);
    let mut out: Vec<Unused> = games
        .iter()
        .filter(|g| g.installed && !crate::measure::always_on(&g.id))
        .filter_map(|g| {
            let played = last.get(&g.id).copied().unwrap_or(0);
            if played >= cutoff {
                return None;
            }
            let bytes = *sizes.get(&g.id)?;
            Some(Unused {
                id: g.id.clone(),
                name: g.name.clone(),
                platform: g.platform.clone(),
                drive: game_drive(g, manifest_drives),
                gb: round_gb(bytes),
                last_played: played,
            })
        })
        .collect();
    out.sort_by(|a, b| b.gb.total_cmp(&a.gb));
    out
}

pub fn unused(games: &[Game], days: u64) -> Vec<Unused> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let meta = store_meta();
    pick_unused_with_drives(games, &meta.sizes, &meta.drives, &crate::playtime::last_played_for(games), days, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sizes_from_store_files() {
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n\t\"name\"\t\t\"Portal 2\"\n\t\"SizeOnDisk\"\t\t\"13421772800\"\n}\n";
        assert_eq!(steam_size(acf), Some(("steam:620".into(), 13_421_772_800)));
        assert_eq!(steam_size("\"AppState\"\n{\n\t\"appid\"\t\t\"620\"\n}\n"), None);
    }

    #[test]
    fn picks_old_big_games() {
        let game = |id: &str, installed: bool| Game {
            id: id.into(),
            name: id.into(),
            platform: "steam".into(),
            platform_id: id.trim_start_matches("steam:").into(),
            install_path: None,
            installed,
            cover_path: None,
            cover_fallback: None,
            alternatives: Vec::new(),
            launch: None,
            time_to_beat: Default::default(),
            last_played: None,
            ownership: None,
            owner: None,
        };
        let games = vec![game("steam:1", true), game("steam:2", true), game("steam:3", true), game("steam:4", false), game("steam:431960", true)];
        let gb = 1_073_741_824u64;
        let sizes: BTreeMap<String, u64> = [("steam:1", 50 * gb), ("steam:2", 100 * gb), ("steam:3", 20 * gb), ("steam:4", 9 * gb), ("steam:431960", 2 * gb)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let now = 1_000 * 86_400;
        let last: BTreeMap<String, u64> = [("steam:1", now - 200 * 86_400), ("steam:2", now - 5 * 86_400)].into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        let list = pick_unused(&games, &sizes, &last, 90, now);
        let ids: Vec<&str> = list.iter().map(|u| u.id.as_str()).collect();
        assert_eq!(ids, vec!["steam:1", "steam:3"], "played recently, not installed and always-on apps stay out; biggest first");
        assert_eq!(list[0].gb, 50.0);
        assert_eq!(list[1].last_played, 0, "never played");
    }

    #[test]
    fn extracts_drive_letters_and_lists_all_installed_games() {
        assert_eq!(drive_letter(r"C:\Program Files (x86)\Steam\steamapps\common\Portal 2"), Some("C:".into()));
        assert_eq!(drive_letter(r"d:/SteamLibrary/steamapps/common/Marvel Rivals"), Some("D:".into()));
        assert_eq!(drive_letter(r"\\?\E:\Games\Bloodborne"), Some("E:".into()));
        assert_eq!(drive_letter("/usr/local/games"), None);

        let mk = |id: &str, name: &str, platform: &str, installed: bool, path: Option<&str>, launch: Option<&str>| Game {
            id: id.into(),
            name: name.into(),
            platform: platform.into(),
            platform_id: id.into(),
            install_path: path.map(String::from),
            installed,
            cover_path: None,
            cover_fallback: None,
            alternatives: Vec::new(),
            launch: launch.map(|t| crate::game::LaunchTarget::exe(std::path::Path::new(t))),
            time_to_beat: Default::default(),
            last_played: None,
            ownership: None,
            owner: None,
        };
        let games = vec![
            mk("steam:1", "Marvel Rivals", "steam", true, Some(r"D:\SteamLibrary\steamapps\common\Marvel Rivals"), None),
            mk("epic:2", "Hades", "epic", true, None, None),
            mk("folder:3", "Bloodborne", "folder", true, None, Some(r"C:\Games\Bloodborne\Play.exe")),
            mk("steam:4", "Not Installed", "steam", false, None, None),
        ];
        let gb = 1_073_741_824u64;
        let sizes = [("steam:1".into(), 60 * gb), ("epic:2".into(), 15 * gb)].into_iter().collect();
        let drives = [("epic:2".into(), "C:".into())].into_iter().collect();
        let paths = [("epic:2".into(), r"C:\Epic\Hades".into())].into_iter().collect();

        let list = pick_installed(&games, &sizes, &drives, &paths);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].name, "Marvel Rivals");
        assert_eq!(list[0].drive, "D:");
        assert_eq!(list[0].gb, Some(60.0));
        assert_eq!(list[1].name, "Hades");
        assert_eq!(list[1].drive, "C:");
        assert_eq!(list[1].gb, Some(15.0));
        assert_eq!(list[2].name, "Bloodborne");
        assert_eq!(list[2].drive, "C:");
        assert_eq!(list[2].gb, None);
    }
}

#[cfg(test)]
mod real {
    /// يدوي: cargo test -p mesh-launcher-core -- --ignored real_storage --nocapture
    #[test]
    #[ignore]
    fn real_storage() {
        let i = super::info();
        println!("app: total {} MB, cache {} MB, data {} MB", i.total_mb, i.cache_mb, i.data_mb);
        let games = crate::library::cached();
        let list = super::unused(&games, 90);
        let total: f64 = list.iter().map(|u| u.gb).sum();
        println!("not played in 90 days: {} games, {:.0} GB", list.len(), total);
        for u in list.iter().take(6) {
            println!("  {} [{}] {} GB last={}", u.name, u.platform, u.gb, u.last_played);
        }
    }
}
