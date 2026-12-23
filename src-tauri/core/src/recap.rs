//! «سنتك في الألعاب»: ملخص سنة من وقت اللعب اللي يسجّله البرنامج يوم بيوم، وجلسات اللعب، والقياسات.
//! الأرقام تبدأ من يوم ما بدأ البرنامج يسجّل (مو من أول السنة لو ثبّته في نصها)، والواجهة تقول هالشي.

use crate::game::Game;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// كل جلسة لعب: أي لعبة، أي يوم، وكم ثانية.
const SESSIONS: &str = "play-sessions.json";
const MAX_SESSIONS: usize = 5000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PlaySession {
    pub game: String,
    pub day: String,
    pub secs: u64,
}

/// وقت Steam لكل لعبة (دقايق، كل الحسابات) أول ما يبدأ كل شهر: «2026-11» -> رقم اللعبة -> دقايق.
/// Steam يحفظ المجموع بس، فالفرق بين شهر والشهر اللي بعده = كم لعبت فيه (حتى لو من برا البرنامج).
const STEAM_MONTHS: &str = "steam-playtime-months.json";
/// آخر قراءة (لحساب الشهر الحالي).
const LATEST: &str = "latest";

/// ياخذ صورة من وقت Steam: أول مرة في الشهر تنحفظ للشهر، وكل مرة تتحدث «آخر قراءة».
pub fn snapshot_steam() {
    let now = crate::playtime::steam_all();
    if now.is_empty() {
        return;
    }
    let mut all: BTreeMap<String, BTreeMap<String, u64>> = util::read_json(STEAM_MONTHS).unwrap_or_default();
    let month = util::today().chars().take(7).collect::<String>();
    all.entry(month).or_insert_with(|| now.clone());
    all.insert(LATEST.into(), now);
    let _ = util::write_json(STEAM_MONTHS, &all);
}

/// كم دقيقة لعبت كل لعبة Steam في كل شهر من السنة (من الصور الشهرية). دالة صافية.
/// الشهر = الفرق بين صورته وصورة الشهر اللي بعده (أو آخر قراءة للشهر الحالي).
pub fn steam_by_month(year: i32, snaps: &BTreeMap<String, BTreeMap<String, u64>>) -> BTreeMap<usize, BTreeMap<String, u64>> {
    let prefix = format!("{year}-");
    let months: Vec<&String> = snaps.keys().filter(|k| k.as_str() != LATEST).collect();
    let mut out = BTreeMap::new();
    for (i, key) in months.iter().enumerate() {
        if !key.starts_with(&prefix) {
            continue;
        }
        let Some(m) = key.get(5..7).and_then(|m| m.parse::<usize>().ok()).filter(|m| (1..=12).contains(m)) else { continue };
        let start = &snaps[*key];
        let end = months.get(i + 1).map(|k| &snaps[*k]).or_else(|| snaps.get(LATEST));
        let Some(end) = end else { continue };
        let played: BTreeMap<String, u64> = end
            .iter()
            .filter_map(|(app, after)| {
                let before = start.get(app).copied().unwrap_or(0);
                (*after > before).then(|| (app.clone(), after - before))
            })
            .collect();
        if !played.is_empty() {
            out.insert(m - 1, played);
        }
    }
    out
}

/// لعبة رجعت لها هالسنة (من Steam أو البرنامج)، مع كل وقتك فيها.
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGame {
    pub id: String,
    pub name: String,
    pub platform: String,
    /// كل وقتك فيها (من أول ما لعبتها)، بالدقايق.
    pub minutes: u64,
    /// آخر مرة لعبتها (ثواني يونكس).
    pub last_played: u64,
}

/// يحفظ جلسة لعب خلصت (أقل من دقيقتين ما تنحسب).
pub fn log_session(game_id: &str, secs: u64) {
    if secs < 120 {
        return;
    }
    let mut all: Vec<PlaySession> = util::read_json(SESSIONS).unwrap_or_default();
    all.push(PlaySession { game: game_id.to_string(), day: util::today(), secs });
    if all.len() > MAX_SESSIONS {
        let extra = all.len() - MAX_SESSIONS;
        all.drain(..extra);
    }
    let _ = util::write_json(SESSIONS, &all);
}

/// «45 دقيقة»، «ساعتين»، «2 س و10 د» (لإشعار ما بعد اللعب). دالة صافية.
pub fn played_text(secs: u64) -> String {
    let minutes = (secs + 30) / 60;
    match (minutes / 60, minutes % 60) {
        (0, m) => crate::trf!("{m} دقيقة", "{m} min"),
        (1, 0) => util::tr("ساعة", "1 hour").to_string(),
        (2, 0) => util::tr("ساعتين", "2 hours").to_string(),
        (h, 0) => crate::trf!("{h} ساعات", "{h} hours"),
        (h, m) => crate::trf!("{h} س و{m} د", "{h} h {m} min"),
    }
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct GameTime {
    pub id: String,
    pub name: String,
    pub secs: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Longest {
    pub id: String,
    pub name: String,
    pub secs: u64,
    pub day: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Recap {
    pub year: i32,
    /// أول يوم سجّل فيه البرنامج وقت لعب في هالسنة.
    pub tracking_since: Option<String>,
    pub total_secs: u64,
    pub days_played: usize,
    pub games_played: usize,
    /// أكثر 5 ألعاب.
    pub top: Vec<GameTime>,
    /// ثواني كل شهر (يناير أول).
    pub months: Vec<u64>,
    pub busiest_day: Option<(String, u64)>,
    pub longest: Option<Longest>,
    /// متوسط الفريمات في كل القياسات هالسنة.
    pub fps_avg: Option<f64>,
    pub fps_sessions: usize,
    /// اللعبة اللي طلع فيها أعلى متوسط فريمات.
    pub best_fps: Option<(String, f64)>,
    /// كل وقت لعبك في كل المكتبة (Steam من أول ما لعبت + البرنامج)، بالدقايق.
    pub all_time_minutes: u64,
    /// الألعاب اللي لعبتها هالسنة (Steam و Epic وغيرها)، الأكثر وقت أول.
    pub library: Vec<LibraryGame>,
}

/// الملخص من البيانات. دالة صافية.
/// `daily`: يوم -> لعبة -> ثواني. `fps`: لعبة -> (يوم، متوسط فريمات) لكل قياس.
/// `steam`: شهر (0 = يناير) -> لعبة -> ثواني من صور Steam الشهرية: لكل لعبة في كل شهر ناخذ الأكبر
/// بين حساب البرنامج و Steam (Steam يشمل اللعب من برا البرنامج، والبرنامج يشمل Epic وغيره).
pub fn build(
    year: i32,
    daily: &BTreeMap<String, BTreeMap<String, u64>>,
    steam: &BTreeMap<usize, BTreeMap<String, u64>>,
    sessions: &[PlaySession],
    fps: &BTreeMap<String, Vec<(String, f64)>>,
    names: &BTreeMap<String, String>,
) -> Recap {
    let prefix = format!("{year}-");
    let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.split_once(':').map(|(_, rest)| rest.to_string()).unwrap_or_else(|| id.to_string()));
    // شهر -> لعبة -> ثواني (من البرنامج)
    let mut by_month: BTreeMap<usize, BTreeMap<String, u64>> = BTreeMap::new();
    let mut busiest: Option<(String, u64)> = None;
    let mut days_played = 0;
    let mut since: Option<String> = None;
    for (day, games) in daily.iter().filter(|(d, _)| d.starts_with(&prefix)) {
        let total: u64 = games.values().sum();
        if total == 0 {
            continue;
        }
        since.get_or_insert_with(|| day.clone());
        days_played += 1;
        if let Some(m) = day.get(5..7).and_then(|m| m.parse::<usize>().ok()).filter(|m| (1..=12).contains(m)) {
            let month = by_month.entry(m - 1).or_default();
            for (id, s) in games {
                *month.entry(id.clone()).or_default() += s;
            }
        }
        if busiest.as_ref().is_none_or(|(_, s)| total > *s) {
            busiest = Some((day.clone(), total));
        }
    }
    // Steam: الأكبر بين الاثنين لكل لعبة في كل شهر
    for (m, games) in steam {
        let month = by_month.entry(*m).or_default();
        for (id, s) in games {
            let v = month.entry(id.clone()).or_default();
            *v = (*v).max(*s);
        }
    }
    let mut per_game: BTreeMap<String, u64> = BTreeMap::new();
    let mut months = vec![0u64; 12];
    for (m, games) in &by_month {
        for (id, s) in games {
            *per_game.entry(id.clone()).or_default() += s;
            if *m < 12 {
                months[*m] += s;
            }
        }
    }
    let mut top: Vec<GameTime> = per_game.iter().filter(|(_, s)| **s > 0).map(|(id, s)| GameTime { id: id.clone(), name: name(id), secs: *s }).collect();
    top.sort_by(|a, b| b.secs.cmp(&a.secs).then(a.name.cmp(&b.name)));
    let games_played = top.len();
    top.truncate(5);
    let longest = sessions
        .iter()
        .filter(|s| s.day.starts_with(&prefix))
        .max_by_key(|s| s.secs)
        .map(|s| Longest { id: s.game.clone(), name: name(&s.game), secs: s.secs, day: s.day.clone() });
    let mut all_fps = Vec::new();
    let mut best_fps: Option<(String, f64)> = None;
    for (id, list) in fps {
        let this_year: Vec<f64> = list.iter().filter(|(d, _)| d.starts_with(&prefix)).map(|(_, f)| *f).collect();
        if this_year.is_empty() {
            continue;
        }
        let avg = this_year.iter().sum::<f64>() / this_year.len() as f64;
        if best_fps.as_ref().is_none_or(|(_, b)| avg > *b) {
            best_fps = Some((name(id), avg));
        }
        all_fps.extend(this_year);
    }
    Recap {
        year,
        tracking_since: since,
        total_secs: per_game.values().sum(),
        days_played,
        games_played,
        top,
        months,
        busiest_day: busiest,
        longest,
        fps_avg: (!all_fps.is_empty()).then(|| all_fps.iter().sum::<f64>() / all_fps.len() as f64),
        fps_sessions: all_fps.len(),
        best_fps,
        all_time_minutes: 0,
        library: Vec::new(),
    }
}

/// ملخص السنة من ملفات البرنامج.
pub fn year(games: &[Game], year: i32) -> Recap {
    // برامج تشتغل طول الوقت (مثل Wallpaper Engine) مو ألعاب: ما تدخل
    let games: Vec<Game> = games.iter().filter(|g| !crate::measure::always_on(&g.id)).cloned().collect();
    let games = &games[..];
    let names: BTreeMap<String, String> = games.iter().map(|g| (g.id.clone(), g.name.clone())).collect();
    let sessions: Vec<PlaySession> = util::read_json(SESSIONS).unwrap_or_default();
    let fps: BTreeMap<String, Vec<(String, f64)>> = games
        .iter()
        .filter_map(|g| {
            let list: Vec<(String, f64)> = crate::measure::sessions(&g.id).into_iter().map(|m| (m.date, m.fps_avg)).collect();
            (!list.is_empty()).then(|| (g.id.clone(), list))
        })
        .collect();
    // صور Steam الشهرية: رقم اللعبة في Steam -> معرّفنا (steam:رقم)
    let snaps: BTreeMap<String, BTreeMap<String, u64>> = util::read_json(STEAM_MONTHS).unwrap_or_default();
    let steam: BTreeMap<usize, BTreeMap<String, u64>> = steam_by_month(year, &snaps)
        .into_iter()
        .map(|(m, apps)| (m, apps.into_iter().map(|(app, minutes)| (format!("steam:{app}"), minutes * 60)).collect()))
        .collect();
    let mut recap = build(year, &crate::playtime::daily(), &steam, &sessions, &fps, &names);
    let minutes = crate::playtime::minutes_for(games);
    recap.all_time_minutes = minutes.values().sum();
    // مكتبتك هالسنة: كل لعبة آخر مرة لعبتها هالسنة (تاريخ Steam، أو البرنامج لـ Epic وغيره)
    let prefix = format!("{year}-");
    let offset = util::local_offset();
    let last = crate::playtime::last_played_for(games);
    let mut library: Vec<LibraryGame> = games
        .iter()
        .filter_map(|g| {
            let at = *last.get(&g.id)?;
            util::iso_date((at as i64 + offset).max(0) as u64).starts_with(&prefix).then(|| LibraryGame {
                id: g.id.clone(),
                name: g.name.clone(),
                platform: g.platform.clone(),
                minutes: minutes.get(&g.id).copied().unwrap_or(0),
                last_played: at,
            })
        })
        .collect();
    library.sort_by(|a, b| b.minutes.cmp(&a.minutes).then(b.last_played.cmp(&a.last_played)));
    recap.library = library;
    recap
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(entries: &[(&str, u64)]) -> BTreeMap<String, u64> {
        entries.iter().map(|(g, s)| (g.to_string(), *s)).collect()
    }

    #[test]
    fn sums_the_year() {
        let mut daily = BTreeMap::new();
        daily.insert("2025-12-31".to_string(), day(&[("steam:1", 99_999)]));
        daily.insert("2026-03-02".to_string(), day(&[("steam:1", 3600), ("epic:hades", 1800)]));
        daily.insert("2026-03-05".to_string(), day(&[("steam:1", 7200)]));
        daily.insert("2026-11-20".to_string(), day(&[("epic:hades", 600)]));
        daily.insert("2026-11-21".to_string(), day(&[]));
        let sessions = vec![
            PlaySession { game: "steam:1".into(), day: "2026-03-05".into(), secs: 7200 },
            PlaySession { game: "epic:hades".into(), day: "2026-03-02".into(), secs: 1800 },
            PlaySession { game: "steam:1".into(), day: "2025-01-01".into(), secs: 99_999 },
        ];
        let mut fps = BTreeMap::new();
        fps.insert("steam:1".to_string(), vec![("2026-03-05".to_string(), 140.0), ("2026-03-06".to_string(), 120.0), ("2025-05-01".to_string(), 10.0)]);
        fps.insert("epic:hades".to_string(), vec![("2026-03-02".to_string(), 200.0)]);
        let names: BTreeMap<String, String> = [("steam:1".to_string(), "Marvel Rivals".to_string())].into_iter().collect();
        let r = build(2026, &daily, &BTreeMap::new(), &sessions, &fps, &names);
        assert_eq!(r.total_secs, 3600 + 1800 + 7200 + 600, "last year's day is left out");
        assert_eq!(r.days_played, 3, "an empty day doesn't count");
        assert_eq!(r.games_played, 2);
        assert_eq!(r.top[0], GameTime { id: "steam:1".into(), name: "Marvel Rivals".into(), secs: 10_800 });
        assert_eq!(r.top[1].name, "hades", "a game not in the library falls back to its id");
        assert_eq!(r.months[2], 12_600);
        assert_eq!(r.months[10], 600);
        assert_eq!(r.busiest_day, Some(("2026-03-05".to_string(), 7200)));
        assert_eq!(r.tracking_since.as_deref(), Some("2026-03-02"));
        assert_eq!(r.longest.as_ref().map(|l| (l.name.as_str(), l.secs)), Some(("Marvel Rivals", 7200)));
        assert_eq!(r.fps_sessions, 3);
        assert!((r.fps_avg.unwrap() - 460.0 / 3.0).abs() < 0.01);
        assert_eq!(r.best_fps.as_ref().map(|b| b.0.as_str()), Some("hades"));
    }

    #[test]
    fn says_how_long_you_played() {
        let tr = util::tr;
        assert_eq!(played_text(45 * 60), tr("45 دقيقة", "45 min"));
        assert_eq!(played_text(2 * 3600), tr("ساعتين", "2 hours"));
        assert_eq!(played_text(2 * 3600 + 10 * 60), tr("2 س و10 د", "2 h 10 min"));
        assert_eq!(played_text(3 * 3600), tr("3 ساعات", "3 hours"));
    }

    #[test]
    fn steam_months_fill_in_play_outside_the_launcher() {
        let snap = |pairs: &[(&str, u64)]| pairs.iter().map(|(a, m)| (a.to_string(), *m)).collect::<BTreeMap<String, u64>>();
        let mut snaps = BTreeMap::new();
        snaps.insert("2026-10".to_string(), snap(&[("620", 100), ("730", 50)]));
        snaps.insert("2026-11".to_string(), snap(&[("620", 160), ("730", 50)]));
        snaps.insert(LATEST.to_string(), snap(&[("620", 200), ("730", 80), ("999", 30)]));
        let by = steam_by_month(2026, &snaps);
        assert_eq!(by[&9]["620"], 60, "October = Nov snapshot - Oct snapshot");
        assert!(!by[&9].contains_key("730"), "no play in October");
        assert_eq!(by[&10]["620"], 40, "November = latest - Nov snapshot");
        assert_eq!(by[&10]["999"], 30, "a new game counts from zero");
        assert!(steam_by_month(2025, &snaps).is_empty());

        // the launcher saw 50 min of 620 in November, Steam says 40: the bigger one wins; Epic stays
        let mut daily = BTreeMap::new();
        daily.insert("2026-11-20".to_string(), day(&[("steam:620", 50 * 60), ("epic:hades", 600)]));
        let steam: BTreeMap<usize, BTreeMap<String, u64>> = by.iter().map(|(m, a)| (*m, a.iter().map(|(k, v)| (format!("steam:{k}"), v * 60)).collect())).collect();
        let r = build(2026, &daily, &steam, &[], &BTreeMap::new(), &BTreeMap::new());
        assert_eq!(r.months[9], 60 * 60);
        // 620: max(50, 40) · hades 10 · 999: 30 · 730: 80 - 50 = 30
        assert_eq!(r.months[10], 50 * 60 + 600 + 30 * 60 + 30 * 60);
        assert_eq!(r.top[0].secs, 60 * 60 + 50 * 60, "620 across both months");
        assert_eq!(r.days_played, 1, "days come from the launcher only");
    }

    #[test]
    fn empty_year_is_empty() {
        let r = build(2026, &BTreeMap::new(), &BTreeMap::new(), &[], &BTreeMap::new(), &BTreeMap::new());
        assert_eq!((r.total_secs, r.days_played, r.top.len(), r.longest.is_none(), r.fps_avg.is_none()), (0, 0, 0, true, true));
    }
}

#[cfg(test)]
mod real_data {
    /// يقرا بياناتك الحقيقية (يدوي: cargo test -- --ignored real_year_library --nocapture).
    #[test]
    #[ignore]
    fn real_year_library() {
        let games = crate::library::cached();
        let r = super::year(&games, 2026);
        println!("tracked {} h, {} days; library this year: {} games", r.total_secs / 3600, r.days_played, r.library.len());
        for g in r.library.iter().take(5) {
            println!("  {} [{}] {} h", g.name, g.platform, g.minutes / 60);
        }
    }
}

#[cfg(test)]
mod dump_for_picks {
    /// يكتب الألعاب الحقيقية (مع الوقت وآخر لعب) لملف، عشان نجرب «عندي ساعتين؟» عليها (يدوي).
    #[test]
    #[ignore]
    fn dump_games_for_picks() {
        let out = std::env::var("DUMP_TO").unwrap();
        let games = crate::library::cached();
        let minutes = crate::playtime::minutes_for(&games);
        let last = crate::playtime::last_played_for(&games);
        let list: Vec<serde_json::Value> = games
            .iter()
            .filter(|g| g.installed)
            .map(|g| {
                let mut v = serde_json::to_value(g).unwrap();
                v["lastPlayed"] = last.get(&g.id).map(|s| serde_json::json!(crate::util::iso_date(*s))).unwrap_or(serde_json::Value::Null);
                v["_minutes"] = serde_json::json!(minutes.get(&g.id).copied().unwrap_or(0));
                v
            })
            .collect();
        std::fs::write(out, serde_json::to_string(&list).unwrap()).unwrap();
    }
}
