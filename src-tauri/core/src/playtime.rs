//! كم لعبت في كل لعبة.
//!
//! - **Steam:** يحفظ الدقايق لكل لعبة في `userdata\<الحساب>\config\localconfig.vdf`
//!   (`UserLocalConfigStore > Software > Valve > Steam > Apps > <appid> > Playtime`). نجمعها من كل
//!   الحسابات المختارة، فلو لعبت نفس اللعبة على أكثر من حساب ينجمع الوقت.
//! - **الباقي (Epic و GOG والخارجية):** ما يحفظون الوقت على الجهاز، فالبرنامج يحسبه بنفسه: المراقب
//!   يشوف الألعاب الشغالة كل 5 ثواني ويزيد وقتها (`playtime.json`). يبدأ العد من يوم ما انضافت الميزة.

use crate::game::Game;
use crate::util;
use std::collections::BTreeMap;

const FILE: &str = "playtime.json";
/// وقت اللعب يوم بيوم (للإحصائيات): يوم -> لعبة -> ثواني. يبدأ من يوم ما انضافت الميزة.
const DAILY_FILE: &str = "playtime-daily.json";
/// آخر مرة شاف فيها البرنامج كل لعبة شغالة (ثواني يونكس).
const SEEN_FILE: &str = "last-seen.json";

/// دقايق كل لعبة من ملف `localconfig.vdf` واحد. دالة صافية.
pub fn steam_minutes(localconfig: &str) -> BTreeMap<String, u64> {
    let parsed = crate::vdf::parse(localconfig);
    let apps = parsed
        .get("UserLocalConfigStore")
        .and_then(|v| v.get("Software"))
        .and_then(|v| v.get("Valve"))
        .and_then(|v| v.get("Steam"))
        .and_then(|v| v.get("Apps"));
    let Some(apps) = apps else { return BTreeMap::new() };
    apps.entries()
        .iter()
        .filter_map(|(id, app)| {
            let minutes: u64 = app.str("Playtime")?.parse().ok()?;
            (minutes > 0).then(|| (id.clone(), minutes))
        })
        .collect()
}

/// وقت آخر لعب لكل لعبة من ملف `localconfig.vdf` واحد (ثواني يونكس، بالساعة والدقيقة). دالة صافية.
/// لعبة ما لها وقت لعب على الحساب ما تنحسب: Steam يكتب `LastPlayed` حتى لو الضغط على «العب» ما شغّلها
/// (مثل «تنتظر في العائلة» لما أحد ثاني في العائلة يلعبها).
pub fn steam_last_played(localconfig: &str) -> BTreeMap<String, u64> {
    let parsed = crate::vdf::parse(localconfig);
    let apps = parsed
        .get("UserLocalConfigStore")
        .and_then(|v| v.get("Software"))
        .and_then(|v| v.get("Valve"))
        .and_then(|v| v.get("Steam"))
        .and_then(|v| v.get("Apps"));
    let Some(apps) = apps else { return BTreeMap::new() };
    apps.entries()
        .iter()
        .filter_map(|(id, app)| {
            let secs: u64 = app.str("LastPlayed")?.parse().ok()?;
            let minutes: u64 = app.str("Playtime").and_then(|m| m.parse().ok()).unwrap_or(0);
            (secs > 0 && minutes > 0).then(|| (id.clone(), secs))
        })
        .collect()
}

/// وقت اللعب يوم بيوم (ثواني) من حساب البرنامج.
pub fn daily() -> BTreeMap<String, BTreeMap<String, u64>> {
    util::read_json(DAILY_FILE).unwrap_or_default()
}

/// دقايق آخر أسبوعين لكل لعبة من ملف `localconfig.vdf` واحد (`Playtime2wks`). دالة صافية.
pub fn steam_two_weeks(localconfig: &str) -> BTreeMap<String, u64> {
    let parsed = crate::vdf::parse(localconfig);
    let apps = parsed
        .get("UserLocalConfigStore")
        .and_then(|v| v.get("Software"))
        .and_then(|v| v.get("Valve"))
        .and_then(|v| v.get("Steam"))
        .and_then(|v| v.get("Apps"));
    let Some(apps) = apps else { return BTreeMap::new() };
    apps.entries()
        .iter()
        .filter_map(|(id, app)| {
            let minutes: u64 = app.str("Playtime2wks")?.parse().ok()?;
            (minutes > 0).then(|| (id.clone(), minutes))
        })
        .collect()
}

/// دقايق آخر أسبوعين لكل لعبة في المكتبة: Steam (كل الحسابات المختارة) أو حساب البرنامج، الأكبر.
pub fn two_weeks_for(games: &[Game]) -> BTreeMap<String, u64> {
    let mut steam: BTreeMap<String, u64> = BTreeMap::new();
    if let Some(root) = crate::steam::steam_root() {
        for account in crate::steam_owned::selected_accounts() {
            let path = root.join("userdata").join(account.to_string()).join("config").join("localconfig.vdf");
            let Ok(text) = std::fs::read_to_string(path) else { continue };
            for (id, minutes) in steam_two_weeks(&text) {
                *steam.entry(id).or_default() += minutes;
            }
        }
    }
    let today = util::today();
    let mut ours: BTreeMap<String, u64> = BTreeMap::new();
    for (day, games) in daily() {
        if days_ago(&day, &today) < 14 {
            for (id, secs) in games {
                *ours.entry(id).or_default() += secs / 60;
            }
        }
    }
    games
        .iter()
        .filter_map(|g| {
            let from_steam = if g.platform == "steam" { steam.get(&g.platform_id).copied().unwrap_or(0) } else { 0 };
            let minutes = from_steam.max(ours.get(&g.id).copied().unwrap_or(0));
            (minutes > 0).then(|| (g.id.clone(), minutes))
        })
        .collect()
}

/// كم يوم بين تاريخين (YYYY-MM-DD). دالة صافية.
pub fn days_ago(day: &str, today: &str) -> i64 {
    let n = |d: &str| -> Option<i64> {
        let mut p = d.split('-').map(|x| x.parse::<i64>().ok());
        let (y, m, dd) = (p.next()??, p.next()??, p.next()??);
        // أيام من سنة 0 بالتقويم الميلادي (دقيقة بما يكفي للمقارنة).
        let (y, m) = if m <= 2 { (y - 1, m + 12) } else { (y, m) };
        Some(365 * y + y / 4 - y / 100 + y / 400 + (153 * (m - 3) + 2) / 5 + dd)
    };
    match (n(day), n(today)) {
        (Some(a), Some(b)) => b - a,
        _ => i64::MAX,
    }
}

/// يحفظ إن هالألعاب كانت شغالة في هالوقت (ينحفظ مع وقت اللعب كل دقيقة، مو كل 5 ثواني).
pub fn mark_seen(seen: &BTreeMap<String, u64>) {
    if seen.is_empty() {
        return;
    }
    let mut all: BTreeMap<String, u64> = util::read_json(SEEN_FILE).unwrap_or_default();
    for (id, secs) in seen {
        let entry = all.entry(id.clone()).or_default();
        *entry = (*entry).max(*secs);
    }
    let _ = util::write_json(SEEN_FILE, &all);
}

/// آخر مرة لعبت كل لعبة (ثواني يونكس): الأحدث من Steam (كل الحسابات المختارة) ومن مراقبة البرنامج.
pub fn last_played_for(games: &[Game]) -> BTreeMap<String, u64> {
    let mut steam: BTreeMap<String, u64> = BTreeMap::new();
    if let Some(root) = crate::steam::steam_root() {
        for account in crate::steam_owned::selected_accounts() {
            let path = root.join("userdata").join(account.to_string()).join("config").join("localconfig.vdf");
            let Ok(text) = std::fs::read_to_string(path) else { continue };
            for (id, secs) in steam_last_played(&text) {
                let entry = steam.entry(id).or_default();
                *entry = (*entry).max(secs);
            }
        }
    }
    let seen: BTreeMap<String, u64> = util::read_json(SEEN_FILE).unwrap_or_default();
    games
        .iter()
        .filter_map(|g| {
            let from_steam = if g.platform == "steam" { steam.get(&g.platform_id).copied().unwrap_or(0) } else { 0 };
            let latest = from_steam.max(seen.get(&g.id).copied().unwrap_or(0));
            (latest > 0).then(|| (g.id.clone(), latest))
        })
        .collect()
}

/// دقايق كل لعبة Steam، مجموعة من كل الحسابات المختارة.
pub fn steam_all() -> BTreeMap<String, u64> {
    let Some(root) = crate::steam::steam_root() else { return BTreeMap::new() };
    let mut total: BTreeMap<String, u64> = BTreeMap::new();
    for account in crate::steam_owned::selected_accounts() {
        let path = root.join("userdata").join(account.to_string()).join("config").join("localconfig.vdf");
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        for (id, minutes) in steam_minutes(&text) {
            *total.entry(id).or_default() += minutes;
        }
    }
    total
}

/// الثواني اللي حسبها البرنامج بنفسه لكل لعبة.
pub fn tracked() -> BTreeMap<String, u64> {
    util::read_json(FILE).unwrap_or_default()
}

/// يضيف وقت لعب حسبه المراقب. `seconds`: لعبة -> ثواني من آخر حفظ.
pub fn add(seconds: &BTreeMap<String, u64>) {
    if seconds.is_empty() {
        return;
    }
    let mut all = tracked();
    for (id, s) in seconds {
        *all.entry(id.clone()).or_default() += s;
    }
    let _ = util::write_json(FILE, &all);
    let mut daily: BTreeMap<String, BTreeMap<String, u64>> = util::read_json(DAILY_FILE).unwrap_or_default();
    let day = daily.entry(util::today()).or_default();
    for (id, s) in seconds {
        *day.entry(id.clone()).or_default() += s;
    }
    let _ = util::write_json(DAILY_FILE, &daily);
}

/// دقايق اللعب لكل لعبة في المكتبة. لألعاب Steam رقم Steam (لأنه يشمل اللعب من قبل البرنامج)،
/// إلا لو حساب البرنامج أكبر. للباقي حساب البرنامج.
pub fn minutes_for(games: &[Game]) -> BTreeMap<String, u64> {
    let steam = steam_all();
    let ours = tracked();
    games
        .iter()
        .filter_map(|g| {
            let own = ours.get(&g.id).copied().unwrap_or(0) / 60;
            let steam_minutes = if g.platform == "steam" { steam.get(&g.platform_id).copied().unwrap_or(0) } else { 0 };
            let minutes = own.max(steam_minutes);
            (minutes > 0).then(|| (g.id.clone(), minutes))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_minutes_from_steam_local_config() {
        let text = r#""UserLocalConfigStore"
{
	"Software"
	{
		"Valve"
		{
			"Steam"
			{
				"Apps"
				{
					"1030300"
					{
						"LastPlayed"		"1793050960"
						"Playtime"		"1259"
						"PlaytimeDisconnected"		"8"
					}
					"934700"
					{
						"LastPlayed"		"1791370130"
					}
					"21690"
					{
						"Playtime"		"0"
					}
				}
			}
		}
	}
}"#;
        let minutes = steam_minutes(text);
        assert_eq!(minutes.get("1030300"), Some(&1259));
        assert_eq!(minutes.len(), 1, "games without playtime are left out");
        assert!(steam_minutes("nothing").is_empty());
    }

    #[test]
    fn reads_exact_last_played_times() {
        let text = "\"UserLocalConfigStore\"
{
\"Software\"
{
\"Valve\"
{
\"Steam\"
{
\"Apps\"
{
\"2767030\"
{
\"LastPlayed\"	\"1794961711\"
\"Playtime\"	\"120\"
}
\"2379780\"
{
\"Playtime\"	\"5\"
}
\"1989270\"
{
\"LastPlayed\"	\"1794934221\"
}
}
}
}
}
}
";
        let times = steam_last_played(text);
        assert_eq!(times.get("2767030"), Some(&1_794_961_711));
        assert_eq!(times.get("2379780"), None);
        assert_eq!(times.get("1989270"), None, "waiting in family: never ran");
    }

    #[test]
    fn counts_days_between_dates() {
        assert_eq!(days_ago("2026-11-18", "2026-11-18"), 0);
        assert_eq!(days_ago("2026-10-31", "2026-11-01"), 1);
        assert_eq!(days_ago("2025-12-31", "2026-01-01"), 1);
        assert_eq!(days_ago("2026-02-28", "2026-03-01"), 1);
    }
}

