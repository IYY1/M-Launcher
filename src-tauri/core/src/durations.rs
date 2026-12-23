//! مدة كل لعبة، محفوظة محلياً في `durations.json` عشان تشتغل بدون إنترنت.
//!
//! المصادر بالترتيب:
//! 1. IGDB، فقط إذا المستخدم حط مفاتيحه (اختياري).
//! 2. HowLongToBeat، بدون أي إعداد. يكمل اللي ما لقاه الأول.

use crate::game::{Game, TimeToBeat};
use crate::igdb::{Credentials, Http};
use crate::{igdb, util};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "durations.json";
const DAY: u64 = 86_400;
/// لعبة عندها بيانات: نحدّثها كل شهر.
const REFRESH_FOUND: u64 = 30 * DAY;
/// لعبة ما لقينا لها بيانات: نجرب مرة كل أسبوع.
const REFRESH_MISSING: u64 = 7 * DAY;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
struct Entry {
    #[serde(default)]
    time: TimeToBeat,
    cover: Option<String>,
    /// ثواني يونكس.
    fetched_at: u64,
    /// المستخدم كتب المدة بيده. ما نغيرها مع التحديث.
    #[serde(default)]
    manual: bool,
    /// من وين جت: "igdb" أو "hltb".
    #[serde(default)]
    source: Option<String>,
    /// نسخة المصادر وقت السؤال. اللي ما لها جواب وانسألت قبل ما تنضاف SteamSpy ننسألها مرة ثانية.
    #[serde(default)]
    sources_version: u32,
}

/// 3: قواعد IGDB الجديدة (25 نوفمبر)، 4: تنظيف الأسماء ([...] و Standard Edition). اللي ما لها جواب تنسأل مرة ثانية.
/// البناء مع HowLongToBeat رقمه غير، فاللي ما لقينا لها مدة قبل تنسأل HowLongToBeat على طول.
const SOURCES_VERSION: u32 = if cfg!(feature = "hltb") { 14 } else { 4 };

/// معرّف اللعبة عندنا -> بياناتها.
type Store = BTreeMap<String, Entry>;

#[derive(Clone)]
pub struct Found {
    pub time: TimeToBeat,
    pub cover: Option<String>,
}

fn has_answer(time: &TimeToBeat) -> bool {
    time.story.is_some() || time.endless
}

/// مصدر للمدد. يرجع نتيجة لكل لعبة بنفس الترتيب، و None للي ما لقاها.
pub trait Source {
    fn name(&self) -> &'static str;
    fn lookup(&self, games: &[&Game]) -> Result<Vec<Option<Found>>, String>;
}

/// خادم مدة الألعاب (Cloudflare Worker فيه مفتاح IGDB حق صاحب البرنامج، مخفي). للناس اللي ما عندهم مفاتيح.
/// فاضي = ما فيه خادم.
pub const LENGTHS_SERVER: &str = "https://mesh-lengths.mesh-lengths.workers.dev";

pub type ServerLengths = (BTreeMap<String, TimeToBeat>, BTreeMap<String, TimeToBeat>);

/// يسأل الخادم: أرقام Steam والأسماء (بعد التنظيف)، ويرجع المدد. دالة على الشبكة.
pub fn ask_server(http: &dyn Http, steam: &[String], names: &[String]) -> Result<ServerLengths, String> {
    if LENGTHS_SERVER.is_empty() {
        return Err("no server".into());
    }
    let mut by_steam = BTreeMap::new();
    let mut by_name = BTreeMap::new();
    // الخادم ياخذ 50 رقم و 10 أسماء بكل طلب
    let mut steam_chunks = steam.chunks(50);
    let mut name_chunks = names.chunks(10);
    loop {
        let (a, b) = (steam_chunks.next().unwrap_or(&[]), name_chunks.next().unwrap_or(&[]));
        if a.is_empty() && b.is_empty() {
            break;
        }
        let body = serde_json::json!({ "steam": a, "names": b }).to_string();
        let reply = http.post(&format!("{LENGTHS_SERVER}/v1/lengths"), &[("Content-Type", "application/json"), ("User-Agent", "MESH-Launcher")], &body)?;
        let (s, n) = parse_server(&reply);
        by_steam.extend(s);
        by_name.extend(n);
    }
    Ok((by_steam, by_name))
}

/// رد الخادم إلى مدد. دالة صافية.
pub fn parse_server(body: &str) -> (BTreeMap<String, TimeToBeat>, BTreeMap<String, TimeToBeat>) {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let read = |v: &serde_json::Value| -> BTreeMap<String, TimeToBeat> {
        v.as_object()
            .map(|m| {
                m.iter()
                    .filter_map(|(k, t)| {
                        let h = |f: &str| t.get(f).and_then(|x| x.as_f64()).map(|x| x as f32);
                        let endless = t.get("endless").and_then(|x| x.as_bool()).unwrap_or(false);
                        let time = TimeToBeat { story: h("story"), extras: h("extras"), complete: h("complete"), endless };
                        (time.story.is_some() || time.extras.is_some() || time.complete.is_some() || endless).then(|| (k.clone(), time))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    (read(&value["steam"]), read(&value["names"]))
}

pub struct ServerSource<'a>(pub &'a dyn Http);

impl Source for ServerSource<'_> {
    fn name(&self) -> &'static str {
        "server"
    }

    fn lookup(&self, games: &[&Game]) -> Result<Vec<Option<Found>>, String> {
        let steam: Vec<String> = games.iter().filter(|g| g.platform == "steam").map(|g| g.platform_id.clone()).collect();
        let names: Vec<String> = games.iter().filter(|g| g.platform != "steam").map(|g| igdb::clean_name(&g.name)).collect();
        let (by_steam, by_name) = ask_server(self.0, &steam, &names)?;
        Ok(games
            .iter()
            .map(|g| {
                let time = if g.platform == "steam" { by_steam.get(&g.platform_id) } else { by_name.get(&igdb::clean_name(&g.name)) };
                time.map(|t| Found { time: t.clone(), cover: None })
            })
            .collect())
    }
}

/// HowLongToBeat (شوف ميزة «hltb» في Cargo.toml). أدق من IGDB لأن وراه لاعبين أكثر،
/// فيجي أول، و IGDB يكمل اللي ما لقاه. شروط الموقع تمنع السحب الآلي، فما يدخل في النسخة العامة.
#[cfg(feature = "hltb")]
pub struct HltbSource<'a>(pub crate::hltb::Client<'a>);

#[cfg(feature = "hltb")]
impl Source for HltbSource<'_> {
    fn name(&self) -> &'static str {
        "hltb"
    }

    fn lookup(&self, games: &[&Game]) -> Result<Vec<Option<Found>>, String> {
        let mut out = Vec::new();
        for game in games {
            match self.0.lookup(game) {
                Ok(found) => out.push(found.map(|f| Found { time: f.time, cover: f.cover })),
                // الموقع طايح أو غيّر طريقته: اللي باقي يكمله IGDB، ونجرب المرة الجاية
                Err(_) if !out.is_empty() => out.push(None),
                Err(error) => return Err(error),
            }
        }
        Ok(out)
    }
}

/// النسخة فيها HowLongToBeat؟
pub const HAS_HLTB: bool = cfg!(feature = "hltb");

pub struct IgdbSource<'a>(pub igdb::Client<'a>);

impl Source for IgdbSource<'_> {
    fn name(&self) -> &'static str {
        "igdb"
    }

    fn lookup(&self, games: &[&Game]) -> Result<Vec<Option<Found>>, String> {
        // ألعاب Steam برقمها، والباقي (واللي ما انلقى برقمه) بالاسم.
        let steam_ids: Vec<String> = games
            .iter()
            .filter(|g| g.platform == "steam")
            .map(|g| g.platform_id.clone())
            .collect();
        let by_steam = if steam_ids.is_empty() {
            Default::default()
        } else {
            self.0.by_steam_ids(&steam_ids)?
        };
        // لكل لعبة: المرشحين (رقم Steam، وإلا كل الألعاب اللي اسمها مطابق).
        let mut candidates: Vec<Vec<u64>> = Vec::new();
        for game in games {
            candidates.push(match by_steam.get(&game.platform_id).filter(|_| game.platform == "steam") {
                Some(id) => vec![*id],
                None => self.0.by_name(&game.name)?,
            });
        }
        let mut known: Vec<u64> = candidates.iter().flatten().copied().collect();
        known.sort_unstable();
        known.dedup();
        if known.is_empty() {
            return Ok(vec![None; games.len()]);
        }
        let times = self.0.times(&known)?;
        let has_time = |id: &u64| times.get(id).is_some_and(|t| t.story.is_some() || t.extras.is_some() || t.complete.is_some() || t.endless);
        // أول مرشح له مدة، وإلا الأول.
        let ids: Vec<Option<u64>> = candidates.iter().map(|c| c.iter().find(|id| has_time(id)).or(c.first()).copied()).collect();
        // جماعية بس (أو Battle Royale / MMO) = بدون نهاية، حتى لو فيه أوقات (لاعبين يسجلون ساعاتهم فيها).
        let chosen: Vec<u64> = ids.iter().flatten().copied().collect();
        let kinds = self.0.kinds(&chosen).unwrap_or_default();
        let need_cover: Vec<u64> = games
            .iter()
            .zip(&ids)
            .filter(|(game, _)| game.cover_path.is_none())
            .filter_map(|(_, id)| *id)
            .collect();
        let covers = if need_cover.is_empty() { Default::default() } else { self.0.covers(&need_cover)? };
        Ok(ids
            .iter()
            .map(|id| {
                let id = (*id)?;
                let mut time = times.get(&id).cloned().unwrap_or_default();
                if kinds.get(&id).is_some_and(|k| igdb::endless_from(k, &time)) {
                    time = TimeToBeat { endless: true, ..Default::default() };
                }
                Some(Found { time, cover: covers.get(&id).cloned() })
            })
            .collect())
    }
}

/// آخر مصدر، للألعاب اللي ما لها مدة في IGDB ولا HowLongToBeat: تاقات اللعبة من SteamSpy (مجاني بدون
/// مفتاح). لو اللعبة قتال أو أونلاين بس أو رياضة أو سباق، فهي «بدون نهاية» (ما لها قصة تخلصها).
/// ما نخمّن ساعات: متوسط اللعب في SteamSpy مو مدة القصة.
pub struct SteamTagsSource<'a>(pub &'a dyn Http);

/// تاقات تعني إن اللعبة ما لها نهاية، إلا لو فيها قصة. دالة صافية.
pub fn endless_from_tags(tags: &[String]) -> bool {
    const ENDLESS: [&str; 10] = [
        "Fighting", "PvP", "Massively Multiplayer", "MMORPG", "Battle Royale", "MOBA", "Sports", "Racing", "Arena Shooter", "Hero Shooter",
    ];
    const STORY: [&str; 3] = ["Story Rich", "Visual Novel", "Narration"];
    !tags.iter().any(|t| STORY.contains(&t.as_str())) && tags.iter().any(|t| ENDLESS.contains(&t.as_str()))
}

impl Source for SteamTagsSource<'_> {
    fn name(&self) -> &'static str {
        "steamspy"
    }

    fn lookup(&self, games: &[&Game]) -> Result<Vec<Option<Found>>, String> {
        let mut first = true;
        Ok(games
            .iter()
            .map(|game| {
                if game.platform != "steam" {
                    return None;
                }
                // SteamSpy يسمح بطلب كل ثانية.
                if !first {
                    std::thread::sleep(std::time::Duration::from_millis(1100));
                }
                first = false;
                let url = format!("https://steamspy.com/api.php?request=appdetails&appid={}", game.platform_id);
                let body = self.0.get(&url, &[("User-Agent", "MESH-Launcher/0.1")]).ok()?;
                let value: serde_json::Value = serde_json::from_str(&body).ok()?;
                let tags: Vec<String> = value.get("tags")?.as_object()?.keys().cloned().collect();
                endless_from_tags(&tags).then(|| Found { time: TimeToBeat { endless: true, ..Default::default() }, cover: None })
            })
            .collect())
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn apply_store(games: &mut [Game], store: &Store) {
    for game in games {
        let Some(entry) = store.get(&game.id) else {
            game.time_to_beat = TimeToBeat::default();
            continue;
        };
        game.time_to_beat = entry.time.clone();
        if game.cover_path.is_none() {
            game.cover_path = entry.cover.clone();
        }
    }
}

/// يحط المدد المحفوظة على الألعاب. ما يلمس الشبكة.
pub fn apply(games: &mut [Game]) {
    let store: Store = util::read_json(FILE).unwrap_or_default();
    apply_store(games, &store);
}

fn is_stale(entry: Option<&Entry>, now: u64) -> bool {
    match entry {
        None => true,
        Some(e) if e.manual => false,
        // مدد HowLongToBeat القديمة (قبل ما نشيله) أدق من IGDB لأن وراها لاعبين أكثر، فنخليها.
        // و «fixed» = صححناها بعد فحص المكتبة كاملة.
        Some(e) if has_answer(&e.time) && matches!(e.source.as_deref(), Some("hltb") | Some("fixed")) => false,
        // تاقات Steam قالت «بدون نهاية»: أقوى من أوقات IGDB (لاعبين يسجلون ساعاتهم في Marvel Rivals مثلاً).
        Some(e) if e.time.endless && e.source.as_deref() == Some("steamspy") => false,
        Some(e) if !has_answer(&e.time) && e.sources_version < SOURCES_VERSION => true,
        Some(e) => {
            let max_age = if has_answer(&e.time) { REFRESH_FOUND } else { REFRESH_MISSING };
            now.saturating_sub(e.fetched_at) > max_age
        }
    }
}

/// يسأل المصادر بالترتيب عن الألعاب اللي ما عندها بيانات أو بياناتها قديمة.
/// كل مصدر يكمل اللي ما لقاه اللي قبله. يرجع عدد الألعاب اللي سأل عنها.
/// يفشل فقط إذا كل المصادر فشلت.
fn refresh_store(
    sources: &[&dyn Source],
    games: &[Game],
    store: &mut Store,
    now: u64,
) -> Result<usize, String> {
    let stale: Vec<&Game> = games.iter().filter(|g| is_stale(store.get(&g.id), now)).collect();
    if stale.is_empty() {
        return Ok(0);
    }

    let mut results: Vec<Option<(Found, &'static str)>> = vec![None; stale.len()];
    let mut last_error = None;
    let mut any_worked = false;
    for source in sources {
        // بس اللي ما عندها جواب لين الحين.
        let pending: Vec<usize> = (0..stale.len())
            .filter(|&i| !results[i].as_ref().is_some_and(|(found, _)| has_answer(&found.time)))
            .collect();
        if pending.is_empty() {
            break;
        }
        let asking: Vec<&Game> = pending.iter().map(|&i| stale[i]).collect();
        match source.lookup(&asking) {
            Ok(found) => {
                any_worked = true;
                for (i, item) in pending.into_iter().zip(found) {
                    let Some(mut item) = item else { continue };
                    // نحتفظ بغلاف المصدر الأول لو الثاني ما عنده.
                    if let Some((previous, _)) = &results[i] {
                        item.cover = item.cover.or_else(|| previous.cover.clone());
                    }
                    results[i] = Some((item, source.name()));
                }
            }
            Err(error) => last_error = Some(error),
        }
    }
    if !any_worked {
        return Err(last_error.unwrap_or_else(|| crate::util::tr("ما فيه مصدر للمدد", "No source for game lengths").into()));
    }

    for (game, result) in stale.iter().zip(results) {
        let (found, source) = match result {
            Some((found, source)) => (Some(found), Some(source.to_string())),
            None => (None, None),
        };
        store.insert(
            game.id.clone(),
            Entry {
                time: found.as_ref().map(|f| f.time.clone()).unwrap_or_default(),
                cover: found.and_then(|f| f.cover),
                fetched_at: now,
                manual: false,
                source,
                sources_version: SOURCES_VERSION,
            },
        );
    }
    Ok(stale.len())
}

/// `creds`: مفاتيح IGDB إذا المستخدم حطها. بدونها نعتمد على HowLongToBeat بس.
pub fn refresh(http: &dyn Http, creds: Option<&Credentials>, games: &[Game]) -> Result<usize, String> {
    refresh_with(http, creds, games, &|| {})
}

/// كم لعبة نسأل عنها بكل دفعة. بعد كل دفعة نحفظ، عشان جهاز جديد فيه 600 لعبة يشوف المدد تطلع شوي شوي
/// (HowLongToBeat طلب كل ثانية ونص)، ولو انقفل البرنامج بالنص ما يضيع اللي انجاب.
const BATCH: usize = 25;

/// نفس `refresh`، و `on_batch` تنادى بعد كل دفعة انحفظت (البرنامج يحدّث الواجهة).
pub fn refresh_with(http: &dyn Http, creds: Option<&Credentials>, games: &[Game], on_batch: &dyn Fn()) -> Result<usize, String> {
    let mut store: Store = util::read_json(FILE)?;
    let now = now();
    if !games.iter().any(|g| is_stale(store.get(&g.id), now)) {
        return Ok(0);
    }

    // مصدر ما قدر يتصل ما يوقف الثاني.
    let mut connect_error = None;
    let igdb_source = creds.and_then(|c| match igdb::Client::connect(http, c) {
        Ok(client) => Some(IgdbSource(client)),
        Err(error) => {
            connect_error = Some(error);
            None
        }
    });
    // بدون مفاتيح: خادم البرنامج (لو موجود)
    let server_source = (creds.is_none() && !LENGTHS_SERVER.is_empty()).then_some(ServerSource(http));
    let mut sources: Vec<&dyn Source> = Vec::new();
    // مع ميزة hltb: HowLongToBeat أول (طلب كل ثانية ونص، عشان ما نثقل على الموقع)
    #[cfg(feature = "hltb")]
    let hltb_source = crate::hltb::Client::connect_with_delay(http, std::time::Duration::from_millis(1500)).ok().map(HltbSource);
    #[cfg(feature = "hltb")]
    if let Some(source) = &hltb_source {
        sources.push(source);
    }
    if let Some(source) = &igdb_source {
        sources.push(source);
    }
    if let Some(source) = &server_source {
        sources.push(source);
    }
    let tags_source = SteamTagsSource(http);
    if !sources.is_empty() {
        sources.push(&tags_source);
    }
    if sources.is_empty() {
        return Err(connect_error.unwrap_or_else(|| crate::util::tr("ما فيه مصدر للمدد", "No source for game lengths").into()));
    }

    let stale: Vec<Game> = games.iter().filter(|g| is_stale(store.get(&g.id), now)).cloned().collect();
    let mut count = 0;
    for batch in stale.chunks(BATCH) {
        match refresh_store(&sources, batch, &mut store, now) {
            Ok(n) => {
                count += n;
                util::write_json(FILE, &store)?;
                on_batch();
            }
            // كل المصادر طايحة: نوقف ونجرب المرة الجاية
            Err(error) if count == 0 => return Err(error),
            Err(_) => break,
        }
    }
    Ok(count)
}

/// المستخدم يصحح مدة القصة بيده. `None` يلغي التصحيح ويرجعها للجلب التلقائي.
/// ينسى مدة لعبة (بعد ما تغيّر اسمها) عشان تنجاب من جديد.
pub fn forget(id: &str) {
    if let Ok(mut store) = util::read_json::<Store>(FILE)
        && store.remove(id).is_some() {
            let _ = util::write_json(FILE, &store);
        }
}

pub fn set_manual(id: &str, story: Option<f32>) -> Result<(), String> {
    let mut store: Store = util::read_json(FILE)?;
    match story {
        Some(hours) if hours > 0.0 => {
            let entry = store.entry(id.to_string()).or_default();
            entry.time.story = Some(hours);
            entry.time.endless = false;
            entry.manual = true;
        }
        _ => {
            store.remove(id);
        }
    }
    util::write_json(FILE, &store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::LaunchTarget;
    use std::cell::RefCell;

    fn game(id: &str, cover: Option<&str>) -> Game {
        Game {
            id: id.into(),
            name: id.into(),
            platform: "steam".into(),
            platform_id: id.into(),
            install_path: None,
            installed: true,
            cover_path: cover.map(String::from),
            cover_fallback: None,
            alternatives: Vec::new(),
            launch: Some(LaunchTarget::uri("x")),
            time_to_beat: TimeToBeat::default(),
            last_played: None,
            ownership: None,
            owner: None,
        }
    }

    fn story(hours: f32) -> TimeToBeat {
        TimeToBeat {
            story: Some(hours),
            ..Default::default()
        }
    }

    /// مصدر وهمي: يعرف ألعاب معينة ويسجل وش انسأل عنه.
    struct Fake {
        name: &'static str,
        knows: Vec<(&'static str, Found)>,
        fails: bool,
        asked: RefCell<Vec<Vec<String>>>,
    }

    impl Fake {
        fn new(name: &'static str, knows: Vec<(&'static str, Found)>) -> Self {
            Self {
                name,
                knows,
                fails: false,
                asked: RefCell::new(Vec::new()),
            }
        }
    }

    impl Source for Fake {
        fn name(&self) -> &'static str {
            self.name
        }

        fn lookup(&self, games: &[&Game]) -> Result<Vec<Option<Found>>, String> {
            self.asked.borrow_mut().push(games.iter().map(|g| g.id.clone()).collect());
            if self.fails {
                return Err("down".into());
            }
            Ok(games
                .iter()
                .map(|g| self.knows.iter().find(|(id, _)| *id == g.id).map(|(_, f)| f.clone()))
                .collect())
        }
    }

    fn found(time: TimeToBeat, cover: Option<&str>) -> Found {
        Found {
            time,
            cover: cover.map(String::from),
        }
    }

    #[test]
    fn reads_the_server_reply() {
        let (s, n) = parse_server(r#"{"steam":{"620":{"story":4.5,"extras":10.5,"complete":27},"999":null},"names":{"Hades":{"story":22,"extras":null,"complete":null}}}"#);
        assert_eq!(s["620"].story, Some(4.5));
        assert_eq!(s["620"].complete, Some(27.0));
        assert!(!s.contains_key("999"));
        assert_eq!(n["Hades"].story, Some(22.0));
        assert_eq!(n["Hades"].extras, None);
        assert!(parse_server("not json").0.is_empty());
        assert!(parse_server(r#"{"steam":{"359550":{"story":null,"extras":null,"complete":null,"endless":true}}}"#).0["359550"].endless);
    }

    #[test]
    fn second_source_fills_what_the_first_missed() {
        let first = Fake::new(
            "igdb",
            vec![
                ("portal", found(story(8.5), None)),
                // لقاها بس بدون مدة، ومعها غلاف.
                ("hogwarts", found(TimeToBeat::default(), Some("igdb-cover"))),
            ],
        );
        let second = Fake::new(
            "hltb",
            vec![
                ("hogwarts", found(story(26.5), None)),
                ("rivals", found(TimeToBeat { endless: true, ..Default::default() }, Some("hltb-cover"))),
            ],
        );
        let mut games = vec![game("portal", Some("local")), game("hogwarts", None), game("rivals", None), game("unknown", None)];
        let mut store = Store::new();
        let now = 1_800_000_000;

        assert_eq!(refresh_store(&[&first, &second], &games, &mut store, now).unwrap(), 4);
        // الثاني ما انسأل عن اللي الأول جاوب عليها.
        assert_eq!(second.asked.borrow()[0], ["hogwarts", "rivals", "unknown"]);

        apply_store(&mut games, &store);
        assert_eq!(games[0].time_to_beat.story, Some(8.5));
        assert_eq!(games[0].cover_path.as_deref(), Some("local"));
        assert_eq!(games[1].time_to_beat.story, Some(26.5));
        assert_eq!(games[1].cover_path.as_deref(), Some("igdb-cover"));
        assert!(games[2].time_to_beat.endless);
        assert_eq!(games[2].cover_path.as_deref(), Some("hltb-cover"));
        assert_eq!(games[3].time_to_beat.story, None);
        assert_eq!(store["portal"].source.as_deref(), Some("igdb"));
        assert_eq!(store["hogwarts"].source.as_deref(), Some("hltb"));
        assert_eq!(store["unknown"].source, None);
    }

    #[test]
    fn refresh_schedule_and_manual_entries() {
        let source = Fake::new("igdb", vec![("found", found(story(5.0), None))]);
        let games = vec![game("found", None), game("missing", None), game("typed", None)];
        let now = 1_800_000_000;
        let mut store = Store::new();
        store.insert(
            "typed".into(),
            Entry { time: story(9.0), manual: true, ..Default::default() },
        );

        assert_eq!(refresh_store(&[&source], &games, &mut store, now).unwrap(), 2);
        // مرة ثانية على طول: ولا سؤال.
        assert_eq!(refresh_store(&[&source], &games, &mut store, now).unwrap(), 0);
        // بعد 8 أيام: بس اللي ما لها بيانات.
        assert_eq!(refresh_store(&[&source], &games, &mut store, now + 8 * DAY).unwrap(), 1);
        // بعد 40 يوم: الكل ما عدا المكتوبة باليد.
        assert_eq!(refresh_store(&[&source], &games, &mut store, now + 40 * DAY).unwrap(), 2);
        assert_eq!(store["typed"].time.story, Some(9.0));
        // مدد HowLongToBeat القديمة تظل (ما ننسأل عنها)
        store.insert("old".into(), Entry { time: story(20.0), source: Some("hltb".into()), sources_version: SOURCES_VERSION, ..Default::default() });
        let games = vec![game("old", None)];
        assert_eq!(refresh_store(&[&source], &games, &mut store, now + 400 * DAY).unwrap(), 0);
    }

    #[test]
    fn one_failing_source_does_not_stop_the_other() {
        let mut broken = Fake::new("igdb", vec![]);
        broken.fails = true;
        let working = Fake::new("hltb", vec![("portal", found(story(8.5), None))]);
        let games = vec![game("portal", None)];
        let mut store = Store::new();

        assert_eq!(refresh_store(&[&broken, &working], &games, &mut store, 5).unwrap(), 1);
        assert_eq!(store["portal"].time.story, Some(8.5));

        // لو الكل فشل: خطأ، وما ننكتب «ما لها بيانات» على الألعاب.
        let mut empty = Store::new();
        assert!(refresh_store(&[&broken], &games, &mut empty, 5).is_err());
        assert!(empty.is_empty());
    }

    #[test]
    fn fighting_and_online_only_games_have_no_end() {
        let tags = |list: &[&str]| list.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        assert!(endless_from_tags(&tags(&["Early Access", "Fighting", "Swordplay", "Physics"])));
        assert!(!endless_from_tags(&tags(&["Metroidvania", "Bullet Hell", "Platformer"])));
        assert!(!endless_from_tags(&tags(&["Racing", "Story Rich"])));
        assert!(!endless_from_tags(&[]));
    }
}


#[cfg(test)]
mod real_server {
    /// يسأل خادم مدة الألعاب الحقيقي (يدوي).
    #[test]
    #[ignore]
    fn real_lengths_server() {
        let (steam, names) = super::ask_server(&crate::igdb::Net, &["620".into(), "1145360".into()], &["Hollow Knight".into()]).expect("server failed");
        println!("{:?}", steam.iter().map(|(k, t)| (k, t.story, t.extras, t.complete)).collect::<Vec<_>>());
        println!("{:?}", names.iter().map(|(k, t)| (k, t.story, t.extras, t.complete)).collect::<Vec<_>>());
        assert!(steam["620"].story.is_some_and(|h| (3.0..=15.0).contains(&h)));
    }
}
