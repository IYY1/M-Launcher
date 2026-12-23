//! رانكات الألعاب من برنامج MESH Ranks (الإصدار متعدد الألعاب — 10 ألعاب).
//!
//! MESH Ranks يحفظ كل حساب في `%APPDATA%\MeshRanks\data.json` مع حقل `Game` و `Roles` و `SelectedGame`.
//! نفس حساب Steam ممكن يظهر أكثر من مرة (مرة لكل لعبة: Marvel Rivals، Overwatch 2، CS2، Dota 2، ...).
//! صور الرانكات في مجلد `ranks` (ومجلداته الفرعية مثل `ranks/overwatch2/`) جنب MeshRanks.exe،
//! وننسخها لمجلد الأغلفة حق البرنامج بأسماء فريدة لكل لعبة عشان ما تتداخل الأيقونات المتشابهة.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// رقم Marvel Rivals في Steam.
pub const MARVEL_RIVALS: &str = "2767030";
const STEAM_ID64_BASE: u64 = 76_561_197_960_265_728;

/// يربط رقم لعبة Steam بمعرّفها في MESH Ranks (الألعاب اللي تشتغل على Steam).
pub fn game_id_for_steam_app(app_id: &str) -> Option<&'static str> {
    match app_id {
        "2767030" => Some("marvel_rivals"),
        "2357570" => Some("overwatch2"),
        "730" => Some("cs2"),
        "570" => Some("dota2"),
        "1172470" => Some("apex_legends"),
        "252950" => Some("rocket_league"),
        "359550" => Some("r6_siege"),
        _ => None,
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RankInfo {
    /// معرّف اللعبة في MESH Ranks (مثل `marvel_rivals`، `overwatch2`، `cs2`).
    pub game: String,
    pub rank: String,
    pub level: Option<u32>,
    /// "up" أو "down" أو null.
    pub change: Option<String>,
    pub prev_rank: Option<String>,
    /// وقت آخر قراءة في MESH Ranks.
    pub updated: Option<String>,
    /// الاسم داخل اللعبة.
    pub game_name: Option<String>,
    /// صورة الرانك على الجهاز.
    pub icon: Option<String>,
    /// أدوار متعددة (مثل Overwatch 2: Tank/Damage/Support/Open، أو Rocket League: 1v1/2v2/3v3).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roles: BTreeMap<String, String>,
}

/// نتيجة قراءة ملف `data.json` كامل (بدون الصور): اللعبة المختارة في MESH Ranks + كل الرانكات لكل حساب.
#[derive(Debug, Default)]
pub struct Snapshot {
    pub selected_game: String,
    /// `account_id32 -> (game_id -> RankInfo)`
    pub by_account: BTreeMap<u32, BTreeMap<String, RankInfo>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Data {
    #[serde(default)]
    accounts: Vec<Account>,
    #[serde(default)]
    enabled_games: Vec<String>,
    selected_game: Option<String>,
    /// مجلد صور الرانكات اللي يكتبه MESH Ranks (جنب MeshRanks.exe، في أي مكان على الجهاز).
    #[serde(default)]
    ranks_dir: Option<String>,
    /// MeshRanks.exe اللي شغّله الشخص (لما يشتغل مع ويندوز من نسخته المحمية).
    #[serde(default)]
    startup_task_exe: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Account {
    #[serde(default)]
    game: Option<String>,
    #[serde(default)]
    sid: Option<String>,
    rank: Option<String>,
    level: Option<u32>,
    change: Option<String>,
    prev_rank: Option<String>,
    updated: Option<String>,
    game_name: Option<String>,
    #[serde(default)]
    roles: Option<BTreeMap<String, String>>,
}

/// اسم صورة رانك Marvel Rivals (توافق مع الكود القديم): «Grandmaster III» -> «Grandmaster»، «One Above All» -> «OneAboveAll».
pub fn icon_name(rank: &str) -> String {
    let tier: Vec<&str> = rank.split_whitespace().filter(|w| !matches!(*w, "I" | "II" | "III")).collect();
    tier.concat()
}

/// يقرأ رقم Premier من نص رانك CS2 (مثل "Premier 18,450" أو "18,450").
fn parse_cs2_premier(rank: &str) -> Option<u32> {
    let lower = rank.to_ascii_lowercase();
    let trimmed = rank.trim();
    let looks_numeric = trimmed.chars().all(|c| c.is_ascii_digit() || c == ',');
    if !lower.contains("premier") && !looks_numeric {
        return None;
    }
    let digits: String = trimmed.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 3 || digits.len() > 6 {
        return None;
    }
    digits.parse::<u32>().ok()
}

fn cs2_premier_icon(rating: u32) -> &'static str {
    if rating >= 30_000 {
        "cs2/premier_07_gold.png"
    } else if rating >= 25_000 {
        "cs2/premier_06_red.png"
    } else if rating >= 20_000 {
        "cs2/premier_05_pink.png"
    } else if rating >= 15_000 {
        "cs2/premier_04_purple.png"
    } else if rating >= 10_000 {
        "cs2/premier_03_blue.png"
    } else if rating >= 5_000 {
        "cs2/premier_02_lightblue.png"
    } else {
        "cs2/premier_01_grey.png"
    }
}

fn starts_with_ci(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len()
        && text
            .get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn match_tier<'a>(rank: &str, tiers: &'a [(&'a str, &'a str)]) -> Option<&'a str> {
    // نطابق الأطول أول (مثلاً Grandmaster قبل Master، Grand Champion قبل Champion).
    let mut best: Option<(&str, &str)> = None;
    for &(name, file) in tiers {
        if starts_with_ci(rank, name)
            && best.is_none_or(|(b, _)| name.len() > b.len()) {
                best = Some((name, file));
            }
    }
    best.map(|(_, f)| f)
}

/// المسار النسبي لصورة الرانك داخل مجلد `MESH-Ranks/ranks/` — مطابق 1:1 لـ `Games.cs`.
pub fn icon_rel_path(game: &str, rank: &str) -> Option<String> {
    let rank = rank.trim();
    if rank.is_empty() {
        return None;
    }
    match game {
        "marvel_rivals" => Some(format!("{}.png", icon_name(rank))),
        "overwatch2" => match_tier(
            rank,
            &[
                ("Bronze", "overwatch2/01_Bronze.png"),
                ("Silver", "overwatch2/02_Silver.png"),
                ("Gold", "overwatch2/03_Gold.png"),
                ("Platinum", "overwatch2/04_Platinum.png"),
                ("Diamond", "overwatch2/05_Diamond.png"),
                ("Master", "overwatch2/06_Master.png"),
                ("Grandmaster", "overwatch2/07_Grandmaster.png"),
                ("Champion", "overwatch2/08_Champion.png"),
            ],
        )
        .map(String::from),
        "cs2" => {
            if let Some(rating) = parse_cs2_premier(rank) {
                return Some(cs2_premier_icon(rating).to_string());
            }
            const COMP: &[&str] = &[
                "Unranked",
                "Silver I",
                "Silver II",
                "Silver III",
                "Silver IV",
                "Silver Elite",
                "Silver Elite Master",
                "Gold Nova I",
                "Gold Nova II",
                "Gold Nova III",
                "Gold Nova Master",
                "Master Guardian I",
                "Master Guardian II",
                "Master Guardian Elite",
                "Distinguished Master Guardian",
                "Legendary Eagle",
                "Legendary Eagle Master",
                "Supreme Master First Class",
                "The Global Elite",
            ];
            for (i, &name) in COMP.iter().enumerate() {
                if rank.eq_ignore_ascii_case(name) {
                    return Some(format!("cs2/{i:02}_{}.png", name.replace(' ', "_")));
                }
            }
            if rank.to_ascii_lowercase().contains("premier") {
                return Some("cs2/premier_07_gold.png".to_string());
            }
            None
        }
        "dota2" => match_tier(
            rank,
            &[
                ("Unranked", "dota2/00_Unranked.png"),
                ("Herald", "dota2/01_Herald.png"),
                ("Guardian", "dota2/02_Guardian.png"),
                ("Crusader", "dota2/03_Crusader.png"),
                ("Archon", "dota2/04_Archon.png"),
                ("Legend", "dota2/05_Legend.png"),
                ("Ancient", "dota2/06_Ancient.png"),
                ("Divine", "dota2/07_Divine.png"),
                ("Immortal", "dota2/08_Immortal.png"),
            ],
        )
        .map(String::from),
        "apex_legends" => match_tier(
            rank,
            &[
                ("Rookie", "apex_legends/01_Rookie.png"),
                ("Bronze", "apex_legends/02_Bronze.png"),
                ("Silver", "apex_legends/03_Silver.png"),
                ("Gold", "apex_legends/04_Gold.png"),
                ("Platinum", "apex_legends/05_Platinum.png"),
                ("Diamond", "apex_legends/06_Diamond.png"),
                ("Master", "apex_legends/07_Master.png"),
                ("Apex Predator", "apex_legends/08_Apex_Predator.png"),
            ],
        )
        .map(String::from),
        "rocket_league" => {
            if rank.eq_ignore_ascii_case("Unranked") {
                return Some("rocket_league/00_Unranked.png".to_string());
            }
            if rank.eq_ignore_ascii_case("Supersonic Legend") {
                return Some("rocket_league/22_Supersonic_Legend.png".to_string());
            }
            const TIERS: &[&str] = &["Bronze", "Silver", "Gold", "Platinum", "Diamond", "Champion", "Grand Champion"];
            const ROMS: &[&str] = &["I", "II", "III"];
            let mut idx = 1usize;
            for &t in TIERS {
                for &r in ROMS {
                    let full = format!("{t} {r}");
                    if rank.eq_ignore_ascii_case(&full) {
                        return Some(format!("rocket_league/{idx:02}_{}_{r}.png", t.replace(' ', "_")));
                    }
                    idx += 1;
                }
            }
            match_tier(
                rank,
                &[
                    ("Bronze", "rocket_league/03_Bronze_III.png"),
                    ("Silver", "rocket_league/06_Silver_III.png"),
                    ("Gold", "rocket_league/09_Gold_III.png"),
                    ("Platinum", "rocket_league/12_Platinum_III.png"),
                    ("Diamond", "rocket_league/15_Diamond_III.png"),
                    ("Champion", "rocket_league/18_Champion_III.png"),
                    ("Grand Champion", "rocket_league/21_Grand_Champion_III.png"),
                    ("Supersonic Legend", "rocket_league/22_Supersonic_Legend.png"),
                ],
            )
            .map(String::from)
        }
        "r6_siege" => {
            if rank.eq_ignore_ascii_case("Unranked") {
                return Some("r6_siege/00_Unranked.png".to_string());
            }
            if rank.eq_ignore_ascii_case("Champion") {
                return Some("r6_siege/36_Champion.png".to_string());
            }
            const TIERS: &[&str] = &["Copper", "Bronze", "Silver", "Gold", "Platinum", "Emerald", "Diamond"];
            const ROMS: &[&str] = &["V", "IV", "III", "II", "I"];
            let mut idx = 1usize;
            for &t in TIERS {
                for &r in ROMS {
                    let full = format!("{t} {r}");
                    if rank.eq_ignore_ascii_case(&full) {
                        return Some(format!("r6_siege/{idx:02}_{t}_{r}.png"));
                    }
                    idx += 1;
                }
            }
            match_tier(
                rank,
                &[
                    ("Copper", "r6_siege/05_Copper_I.png"),
                    ("Bronze", "r6_siege/10_Bronze_I.png"),
                    ("Silver", "r6_siege/15_Silver_I.png"),
                    ("Gold", "r6_siege/20_Gold_I.png"),
                    ("Platinum", "r6_siege/25_Platinum_I.png"),
                    ("Emerald", "r6_siege/30_Emerald_I.png"),
                    ("Diamond", "r6_siege/35_Diamond_I.png"),
                    ("Champion", "r6_siege/36_Champion.png"),
                ],
            )
            .map(String::from)
        }
        "valorant" => {
            if rank.eq_ignore_ascii_case("Unranked") {
                return Some("valorant/00_UNRANKED.png".to_string());
            }
            if rank.eq_ignore_ascii_case("Radiant") {
                return Some("valorant/27_RADIANT.png".to_string());
            }
            const TIERS: &[&str] = &["Iron", "Bronze", "Silver", "Gold", "Platinum", "Diamond", "Ascendant", "Immortal"];
            let mut idx = 3usize;
            for &t in TIERS {
                for d in 1..=3 {
                    let full = format!("{t} {d}");
                    if rank.eq_ignore_ascii_case(&full) {
                        return Some(format!("valorant/{idx:02}_{}_{d}.png", t.to_ascii_uppercase()));
                    }
                    idx += 1;
                }
            }
            match_tier(
                rank,
                &[
                    ("Iron", "valorant/05_IRON_3.png"),
                    ("Bronze", "valorant/08_BRONZE_3.png"),
                    ("Silver", "valorant/11_SILVER_3.png"),
                    ("Gold", "valorant/14_GOLD_3.png"),
                    ("Platinum", "valorant/17_PLATINUM_3.png"),
                    ("Diamond", "valorant/20_DIAMOND_3.png"),
                    ("Ascendant", "valorant/23_ASCENDANT_3.png"),
                    ("Immortal", "valorant/26_IMMORTAL_3.png"),
                ],
            )
            .map(String::from)
        }
        "league_of_legends" => match_tier(
            rank,
            &[
                ("Iron", "league_of_legends/01_Iron.png"),
                ("Bronze", "league_of_legends/02_Bronze.png"),
                ("Silver", "league_of_legends/03_Silver.png"),
                ("Gold", "league_of_legends/04_Gold.png"),
                ("Platinum", "league_of_legends/05_Platinum.png"),
                ("Emerald", "league_of_legends/06_Emerald.png"),
                ("Diamond", "league_of_legends/07_Diamond.png"),
                ("Master", "league_of_legends/08_Master.png"),
                ("Grandmaster", "league_of_legends/09_Grandmaster.png"),
                ("Challenger", "league_of_legends/10_Challenger.png"),
            ],
        )
        .map(String::from),
        "fortnite" => {
            if rank.eq_ignore_ascii_case("Elite") {
                return Some("fortnite/16_Elite.png".to_string());
            }
            if rank.eq_ignore_ascii_case("Champion") {
                return Some("fortnite/17_Champion.png".to_string());
            }
            if rank.eq_ignore_ascii_case("Unreal") {
                return Some("fortnite/18_Unreal.png".to_string());
            }
            const TIERS: &[&str] = &["Bronze", "Silver", "Gold", "Platinum", "Diamond"];
            const ROMS: &[&str] = &["I", "II", "III"];
            let mut idx = 1usize;
            for &t in TIERS {
                for &r in ROMS {
                    let full = format!("{t} {r}");
                    if rank.eq_ignore_ascii_case(&full) {
                        return Some(format!("fortnite/{idx:02}_{t}_{r}.png"));
                    }
                    idx += 1;
                }
            }
            match_tier(
                rank,
                &[
                    ("Bronze", "fortnite/03_Bronze_III.png"),
                    ("Silver", "fortnite/06_Silver_III.png"),
                    ("Gold", "fortnite/09_Gold_III.png"),
                    ("Platinum", "fortnite/12_Platinum_III.png"),
                    ("Diamond", "fortnite/15_Diamond_III.png"),
                ],
            )
            .map(String::from)
        }
        _ => None,
    }
}

/// قراءة ملف `MESH-Ranks/data.json` كامل لكل الألعاب والحسابات (دالة صافية بدون الصور).
pub fn parse_snapshot(text: &str) -> Snapshot {
    let Ok(data) = serde_json::from_str::<Data>(text.trim_start_matches('\u{feff}')) else {
        return Snapshot::default();
    };
    let selected_game = data
        .selected_game
        .filter(|g| !g.is_empty())
        .or_else(|| data.enabled_games.into_iter().find(|g| !g.is_empty()))
        .unwrap_or_else(|| "marvel_rivals".to_string());

    let mut by_account: BTreeMap<u32, BTreeMap<String, RankInfo>> = BTreeMap::new();
    for a in data.accounts {
        let Some(sid) = a.sid.as_deref() else { continue };
        let Ok(id64) = sid.parse::<u64>() else { continue };
        let Some(account) = id64.checked_sub(STEAM_ID64_BASE).and_then(|v| u32::try_from(v).ok()) else {
            continue;
        };
        let Some(rank) = a.rank.filter(|r| !r.is_empty()) else { continue };
        let game = a
            .game
            .filter(|g| !g.is_empty())
            .unwrap_or_else(|| "marvel_rivals".to_string());
        let roles = a
            .roles
            .unwrap_or_default()
            .into_iter()
            .filter(|(k, v)| !k.trim().is_empty() && !v.trim().is_empty())
            .collect();
        by_account.entry(account).or_default().insert(
            game.clone(),
            RankInfo {
                game,
                rank,
                level: a.level,
                change: a.change,
                prev_rank: a.prev_rank,
                updated: a.updated,
                game_name: a.game_name,
                icon: None,
                roles,
            },
        );
    }
    Snapshot { selected_game, by_account }
}

/// كل الرانكات للعبة محددة (مثلاً `marvel_rivals` أو `overwatch2`). دالة صافية بدون صور.
pub fn parse_for_game(text: &str, game_id: &str) -> Vec<(u32, RankInfo)> {
    let snap = parse_snapshot(text);
    snap.by_account
        .into_iter()
        .filter_map(|(acc, mut map)| map.remove(game_id).map(|info| (acc, info)))
        .collect()
}

/// كل رانكات Marvel Rivals من ملف MESH Ranks (توافق خلفي). دالة صافية (بدون الصور).
pub fn parse(text: &str) -> Vec<(u32, RankInfo)> {
    parse_for_game(text, "marvel_rivals")
}

/// الأماكن الممكنة لـ MeshRanks.exe، بالترتيب: اللي كتبها MESH Ranks بنفسه في `data.json` (يعني أي مجلد
/// حطه فيه الشخص)، بعدين نسخته المحمية في Program Files. مسارات الشبكة ما ناخذها. دالة صافية.
fn exe_candidates(text: &str, program_files: Option<&Path>) -> Vec<PathBuf> {
    let data = serde_json::from_str::<Data>(text.trim_start_matches('\u{feff}')).ok();
    let (task, dir) = data.map(|d| (d.startup_task_exe, d.ranks_dir)).unwrap_or_default();
    task.map(PathBuf::from)
        .into_iter()
        .chain(dir.and_then(|d| Path::new(&d).parent().map(|p| p.join("MeshRanks.exe"))))
        .chain(program_files.map(|p| p.join("MESH Ranks").join("MeshRanks.exe")))
        .filter(|p| p.is_absolute() && !p.to_string_lossy().starts_with(r"\\"))
        .filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("MeshRanks.exe")))
        .collect()
}

/// برنامج MESH Ranks على الجهاز، لو موجود. ينربط لحاله: يكفي إن الشخص فتحه مرة وحدة، بأي مجلد.
pub fn app_exe() -> Option<PathBuf> {
    let appdata = PathBuf::from(std::env::var_os("APPDATA")?);
    let text = std::fs::read_to_string(appdata.join("MeshRanks").join("data.json")).unwrap_or_default();
    let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);
    exe_candidates(&text, program_files.as_deref()).into_iter().find(|p| p.is_file())
}

/// مجلد صور الرانكات: جنب MeshRanks.exe في مجلد البرامج.
/// بالترتيب: المجلد اللي كتبه MESH Ranks في `data.json` (`RanksDir`)، بعدين النسخة اللي
/// كانت تنزل مع M Launcher 0.1.1 و 0.1.2 (`mesh-ranks\ranks` جنب البرنامج)، بعدين المكان القديم في `Desktop\programs`.
fn icons_dir(text: &str) -> Option<PathBuf> {
    let from_data = serde_json::from_str::<Data>(text.trim_start_matches('\u{feff}'))
        .ok()
        .and_then(|d| d.ranks_dir)
        .map(PathBuf::from)
        .filter(|d| d.is_dir());
    if from_data.is_some() {
        return from_data;
    }
    let bundled = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.join("mesh-ranks").join("ranks")))
        .filter(|d| d.is_dir());
    if bundled.is_some() {
        return bundled;
    }
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    let dir = home.join("Desktop").join("programs").join("MESH-Ranks").join("ranks");
    dir.is_dir().then_some(dir)
}

fn copy_icon(dir: &Path, game: &str, rank: &str) -> Option<String> {
    let rel = icon_rel_path(game, rank)?;
    let source = dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
    if !source.is_file() {
        return None;
    }
    // اسم كاش فريد لكل لعبة عشان ما تتعارض أيقونات Bronze/Gold/Diamond بين الألعاب.
    let cache_name = if game == "marvel_rivals" {
        format!("rank-{rel}")
    } else {
        format!("rank-{}", rel.replace('/', "-"))
    };
    let target = crate::util::data_dir().ok()?.join("covers").join(cache_name);
    if !target.is_file() {
        std::fs::create_dir_all(target.parent()?).ok()?;
        std::fs::copy(&source, &target).ok()?;
    }
    Some(target.to_string_lossy().into_owned())
}

/// قراءة كل رانكات MESH Ranks مع صورها لجميع الألعاب. فاضي لو البرنامج مو موجود.
pub fn snapshot() -> Snapshot {
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else {
        return Snapshot::default();
    };
    let Ok(text) = std::fs::read_to_string(appdata.join("MeshRanks").join("data.json")) else {
        return Snapshot::default();
    };
    let icons = icons_dir(&text);
    let mut snap = parse_snapshot(&text);
    if let Some(dir) = icons.as_deref() {
        for games in snap.by_account.values_mut() {
            for (game_id, info) in games.iter_mut() {
                info.icon = copy_icon(dir, game_id, &info.rank);
            }
        }
    }
    snap
}

/// رانكات لعبة Steam محددة (مثل Marvel Rivals، Overwatch 2، CS2، Dota 2، ...). فاضي لو اللعبة غير مدعومة.
pub fn for_steam_app(app_id: &str) -> Vec<(u32, RankInfo)> {
    let Some(game_id) = game_id_for_steam_app(app_id) else {
        return Vec::new();
    };
    let snap = snapshot();
    snap.by_account
        .into_iter()
        .filter_map(|(acc, mut map)| map.remove(game_id).map(|info| (acc, info)))
        .collect()
}

/// رانكات Marvel Rivals مع صورها (توافق خلفي).
pub fn all() -> Vec<(u32, RankInfo)> {
    for_steam_app(MARVEL_RIVALS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_mesh_ranks_wherever_it_was_put() {
        let pf = Path::new(r"C:\Program Files");
        let protected = PathBuf::from(r"C:\Program Files\MESH Ranks\MeshRanks.exe");
        let text = "\u{feff}{\"RanksDir\":\"D:\\\\Tools\\\\My Ranks\\\\ranks\",\"Accounts\":[]}";
        assert_eq!(exe_candidates(text, Some(pf)), [PathBuf::from(r"D:\Tools\My Ranks\MeshRanks.exe"), protected.clone()]);
        // نسخة ويندوز المحمية شغالة: نفتح اللي حطها الشخص أول
        let task = r#"{"RanksDir":"C:\\Program Files\\MESH Ranks\\ranks","StartupTaskExe":"E:\\x\\MeshRanks.exe"}"#;
        assert_eq!(exe_candidates(task, None), [PathBuf::from(r"E:\x\MeshRanks.exe"), protected.clone()]);
        // ملف ثاني أو مجلد شبكة: لا
        assert!(exe_candidates(r#"{"RanksDir":"\\\\evil\\s\\ranks","StartupTaskExe":"C:\\Windows\\cmd.exe"}"#, None).is_empty());
        assert_eq!(exe_candidates("", Some(pf)), [protected]);
    }

    #[test]
    fn reads_mesh_ranks_data() {
        let text = "\u{feff}{\"Accounts\":[{\"Sid\":\"76561198000000001\",\"Login\":\"player_main\",\"GameName\":\"PlayerOne\",\"Rank\":\"Grandmaster III\",\"Change\":\"up\",\"PrevRank\":\"Diamond I\",\"Updated\":\"2026-11-17 17:09\",\"Level\":66},{\"Sid\":\"76561198000000002\",\"Rank\":null}],\"Lang\":\"ar\"}";
        let ranks = parse(text);
        assert_eq!(ranks.len(), 1, "accounts without a rank are left out");
        let (account, info) = &ranks[0];
        assert_eq!(*account, 39_734_273);
        assert_eq!(info.game, "marvel_rivals");
        assert_eq!(info.rank, "Grandmaster III");
        assert_eq!(info.level, Some(66));
        assert_eq!(info.change.as_deref(), Some("up"));
        assert!(parse("not json").is_empty());
    }

    #[test]
    fn reads_multi_game_snapshot_and_roles() {
        let text = r#"{
            "EnabledGames": ["marvel_rivals", "overwatch2", "cs2"],
            "SelectedGame": "overwatch2",
            "Accounts": [
                {"Game":"marvel_rivals","Sid":"76561198000000001","Rank":"Celestial II","Level":70},
                {"Game":"overwatch2","Sid":"76561198000000001","Rank":"Master 4","Roles":{"Tank":"Diamond 3","Damage":"Master 4","Support":"Platinum 1"}},
                {"Game":"cs2","Sid":"76561198000000001","Rank":"Premier 18,450"},
                {"Game":"valorant","Sid":null,"ExternalId":"Player#TAG","Rank":"Ascendant 2"}
            ]
        }"#;
        let snap = parse_snapshot(text);
        assert_eq!(snap.selected_game, "overwatch2");
        let acc = snap.by_account.get(&39_734_273).expect("steam account parsed");
        assert_eq!(acc.len(), 3, "non-steam null Sid entry skipped cleanly without failing parse");
        assert_eq!(acc["marvel_rivals"].rank, "Celestial II");
        assert_eq!(acc["overwatch2"].rank, "Master 4");
        assert_eq!(acc["overwatch2"].roles.get("Tank").map(String::as_str), Some("Diamond 3"));
        assert_eq!(acc["cs2"].rank, "Premier 18,450");
    }

    #[test]
    fn rank_icon_names_match_mesh_ranks_files() {
        assert_eq!(icon_name("Grandmaster III"), "Grandmaster");
        assert_eq!(icon_name("Diamond I"), "Diamond");
        assert_eq!(icon_name("One Above All"), "OneAboveAll");
        assert_eq!(icon_name("Eternity"), "Eternity");

        assert_eq!(icon_rel_path("marvel_rivals", "Grandmaster III").as_deref(), Some("Grandmaster.png"));
        assert_eq!(icon_rel_path("overwatch2", "Master 4").as_deref(), Some("overwatch2/06_Master.png"));
        assert_eq!(icon_rel_path("overwatch2", "Grandmaster 1").as_deref(), Some("overwatch2/07_Grandmaster.png"));
        assert_eq!(icon_rel_path("cs2", "Premier 18,450").as_deref(), Some("cs2/premier_04_purple.png"));
        assert_eq!(icon_rel_path("cs2", "Premier 31,200").as_deref(), Some("cs2/premier_07_gold.png"));
        assert_eq!(icon_rel_path("cs2", "The Global Elite").as_deref(), Some("cs2/18_The_Global_Elite.png"));
        assert_eq!(icon_rel_path("dota2", "Legend 3").as_deref(), Some("dota2/05_Legend.png"));
        assert_eq!(icon_rel_path("apex_legends", "Apex Predator").as_deref(), Some("apex_legends/08_Apex_Predator.png"));
        assert_eq!(icon_rel_path("rocket_league", "Grand Champion II").as_deref(), Some("rocket_league/20_Grand_Champion_II.png"));
        assert_eq!(icon_rel_path("r6_siege", "Emerald III").as_deref(), Some("r6_siege/28_Emerald_III.png"));
    }

    #[test]
    fn maps_steam_app_ids_to_mesh_ranks_games() {
        assert_eq!(game_id_for_steam_app("2767030"), Some("marvel_rivals"));
        assert_eq!(game_id_for_steam_app("2357570"), Some("overwatch2"));
        assert_eq!(game_id_for_steam_app("730"), Some("cs2"));
        assert_eq!(game_id_for_steam_app("570"), Some("dota2"));
        assert_eq!(game_id_for_steam_app("1172470"), Some("apex_legends"));
        assert_eq!(game_id_for_steam_app("252950"), Some("rocket_league"));
        assert_eq!(game_id_for_steam_app("359550"), Some("r6_siege"));
        assert_eq!(game_id_for_steam_app("999999"), None);
    }

    #[test]
    fn icons_dir_follows_ranks_dir_from_data() {
        let dir = std::env::temp_dir().join("mlauncher-ranks-dir-test");
        std::fs::create_dir_all(&dir).unwrap();
        let json = serde_json::json!({ "Accounts": [], "RanksDir": dir.to_string_lossy() }).to_string();
        assert_eq!(icons_dir(&format!("\u{feff}{json}")), Some(dir.clone()));
        let gone = serde_json::json!({ "Accounts": [], "RanksDir": dir.join("missing").to_string_lossy() }).to_string();
        assert_ne!(icons_dir(&gone), Some(dir.join("missing")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
