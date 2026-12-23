//! المكتبة كلها: يجمع الألعاب من كل المصادر، يشيل المكرر والمخفي، ويحفظ النتيجة.

use crate::game::{Alternative, Game};
use crate::{account_switch, covers, durations, epic, external, folders, gog, launch, steam, steam_api, steam_owned, store_meta, stores, util};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::RwLock;

/// آخر نسخة من المكتبة في الذاكرة: المراقب (كل 5 ثواني) والأوامر ما يقرون ويفكون الملف من الهارد كل مرة.
/// كل كتابة للملف تمر من `save_cache` فتتحدث معها. (الاختبارات تقرا من الملف، لأنها تغيّر مجلد البيانات.)
static MEMORY: RwLock<Option<Vec<Game>>> = RwLock::new(None);

fn save_cache(games: &[Game]) -> Result<(), String> {
    let result = util::write_json(CACHE, games);
    if !cfg!(test)
        && let Ok(mut m) = MEMORY.write() {
            *m = Some(games.to_vec());
        }
    result
}

/// اسم مبسط للمقارنة بين المتاجر (حروف وأرقام بس).
fn name_key(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// آخر نتيجة فحص، عشان البرنامج يعرضها فوراً لما يفتح.
const CACHE: &str = "library-cache.json";
/// معرّفات الألعاب اللي المستخدم شالها من القائمة.
const HIDDEN: &str = "hidden.json";

fn install_norm(game: &Game) -> Option<String> {
    game.install_path.as_deref().map(|p| util::norm(Path::new(p)))
}

/// نفس اللعبة مثبتة من أكثر من متجر تطلع مرة وحدة. الأولى تبقى (Steam قبل Epic قبل GOG)،
/// والباقي ينحطون في `alternatives` عشان المستخدم يختار منين يشغلها.
fn merge_duplicates(games: Vec<Game>) -> Vec<Game> {
    let mut merged: Vec<Game> = Vec::with_capacity(games.len());
    // الاسم -> كل الألعاب اللي بنفس الاسم في القائمة (بترتيبها)، عشان ما ندور القائمة كلها لكل لعبة
    let mut by_key: HashMap<String, Vec<usize>> = HashMap::new();
    for game in games {
        let k = name_key(&game.name);
        let same = if k.is_empty() {
            None
        } else {
            by_key.get(&k).and_then(|list| list.iter().copied().find(|&i| merged[i].platform != game.platform))
        };
        match (same, game.launch.clone()) {
            (Some(i), Some(launch)) => {
                let first = &mut merged[i];
                first.alternatives.push(Alternative {
                    platform: game.platform.clone(),
                    launch,
                });
                if first.cover_path.is_none() {
                    first.cover_path = game.cover_path;
                }
            }
            _ => {
                if !k.is_empty() {
                    by_key.entry(k).or_default().push(merged.len());
                }
                merged.push(game);
            }
        }
    }
    merged
}

/// يفحص الجهاز ويرجع كل الألعاب. ياخذ ثانية أو ثانيتين، فلا تناديه من الخيط الرئيسي.
/// الأسماء اللي غيّرتها بيدك: رقم اللعبة -> اسمها.
const NAMES: &str = "game-names.json";

fn apply_names(games: &mut [Game]) {
    let names: std::collections::BTreeMap<String, String> = util::read_json(NAMES).unwrap_or_default();
    if names.is_empty() {
        return;
    }
    for g in games.iter_mut() {
        if let Some(name) = names.get(&g.id) {
            g.name = name.clone();
        }
    }
}

/// «غيّر الاسم»: ينحفظ ويغلب الاسم المكتشف. مدتها وغلافها وصورها تنجاب من جديد بالاسم الجديد.
pub fn rename(id: &str, name: &str) -> Result<Vec<Game>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(util::tr("اكتب اسم اللعبة", "Type the game's name").into());
    }
    let mut games = cached();
    let game = games.iter_mut().find(|g| g.id == id).ok_or_else(|| util::tr("ما لقيت اللعبة", "Game not found").to_string())?;
    let mut names: std::collections::BTreeMap<String, String> = util::read_json(NAMES).unwrap_or_default();
    names.insert(id.to_string(), name.to_string());
    util::write_json(NAMES, &names)?;
    game.name = name.to_string();
    // الغلاف والمدة كانت من الاسم القديم (للألعاب اللي مو من متجر)
    if game.platform == "external" {
        game.cover_path = None;
        game.time_to_beat = Default::default();
    }
    durations::forget(id);
    crate::details::forget(id);
    store_meta::forget(id);
    save_cache(&games)?;
    Ok(games)
}

pub fn scan() -> Vec<Game> {
    let covers_dir = util::data_dir().map(|d| d.join("covers")).ok();
    let mut games = collect(covers_dir.as_deref());

    let hidden: Vec<String> = util::read_json(HIDDEN).unwrap_or_default();
    games.retain(|g| !hidden.contains(&g.id));
    apply_names(&mut games);

    durations::apply(&mut games);
    store_meta::apply_covers(&mut games);
    let _ = save_cache(&games);
    games
}

/// يعيد تطبيق المدد والأغلفة المحفوظة على آخر نتيجة فحص، بدون ما يفحص الجهاز من جديد.
pub fn reapply_durations() -> Vec<Game> {
    let mut games = cached();
    durations::apply(&mut games);
    store_meta::apply_covers(&mut games);
    let _ = save_cache(&games);
    games
}

/// ألعاب المتاجر بس (بدون الفحص العام للأقراص). سريع.
/// لعبة Steam مسترجعة وملفاتها لسا على الجهاز.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Leftover {
    pub app_id: String,
    pub name: String,
    pub path: Option<String>,
}

const LEFTOVERS: &str = "steam-leftovers.json";

pub fn leftovers() -> Vec<Leftover> {
    util::read_json(LEFTOVERS).unwrap_or_default()
}

/// يصنّف ألعاب Steam المثبتة بقوائم المفاتيح، ويشيل المسترجعة من القائمة ويحفظها كبقايا.
fn classify_steam(games: &mut Vec<Game>) {
    let lists = steam_api::cached();
    if !lists.values().any(|l| l.readable) {
        return;
    }
    let own = steam_owned::selected_accounts();
    let mut left = Vec::new();
    games.retain_mut(|g| {
        let owner = account_switch::installed_owner(&g.platform_id);
        match steam_api::classify(&g.platform_id, owner, &lists, &own) {
            Some(steam_api::Class::Refunded) => {
                left.push(Leftover { app_id: g.platform_id.clone(), name: g.name.clone(), path: g.install_path.clone() });
                false
            }
            Some(steam_api::Class::Mine(account)) => {
                g.ownership = Some("mine".into());
                g.owner = steam_owned::account_name(account);
                true
            }
            Some(steam_api::Class::Family) => {
                g.ownership = Some("family".into());
                true
            }
            Some(steam_api::Class::Unsure) => {
                g.ownership = Some("unsure".into());
                true
            }
            None => true,
        }
    });
    let _ = util::write_json(LEFTOVERS, &left);
}

fn store_games(covers_dir: Option<&Path>) -> Vec<Game> {
    let mut games = steam::detect();
    if let (Some(root), Some(dir)) = (steam::steam_root(), covers_dir) {
        covers::cache_steam(&mut games, &root, dir);
    }
    classify_steam(&mut games);
    games.extend(epic::detect());
    games.extend(gog::detect());
    games.extend(stores::ea());
    games.extend(stores::ubisoft());
    let mut xbox = stores::xbox();
    if let Some(dir) = covers_dir {
        covers::cache_fallbacks(&mut xbox, dir);
    }
    games.extend(xbox);
    for store in [stores::battlenet(), stores::riot(), stores::rockstar(), stores::amazon(), stores::itch()] {
        // نفس المجلد من متجر قبله (مثل GTA V من Epic، مسجلة عند Rockstar بعد): نسخة وحدة، مو نسختين.
        let known: HashSet<String> = games.iter().filter_map(install_norm).collect();
        games.extend(store.into_iter().filter(|g| install_norm(g).is_none_or(|p| !known.contains(&p))));
    }
    // ألعاب مكتبة Steam اللي مو مثبتة: آخر شي، وبس اللي ما لها نسخة مثبتة من متجر ثاني.
    let installed: Vec<String> = games.iter().filter(|g| g.platform == "steam").map(|g| g.platform_id.clone()).collect();
    let names: HashSet<String> = games.iter().map(|g| name_key(&g.name)).collect();
    games.extend(steam_owned::not_installed(&installed).into_iter().filter(|g| !names.contains(&name_key(&g.name))));
    // ألعاب مكتبة Epic اللي مو مثبتة: بس اللي ما لها نسخة (مثبتة أو في مكتبة Steam) بنفس الاسم.
    let epic_installed: Vec<String> = games.iter().filter(|g| g.platform == "epic").map(|g| g.platform_id.clone()).collect();
    let names: HashSet<String> = games.iter().map(|g| name_key(&g.name)).collect();
    games.extend(epic::not_installed(&epic_installed).into_iter().filter(|g| !names.contains(&name_key(&g.name))));
    games
}

/// فحص سريع للمراقبة اللحظية: المتاجر من جديد، والألعاب الخارجية من آخر فحص كامل
/// (إلا اللي صارت لعبة متجر في نفس المجلد).
pub fn rescan_stores() -> Vec<Game> {
    let covers_dir = util::data_dir().map(|d| d.join("covers")).ok();
    let stores = store_games(covers_dir.as_deref());
    let known: Vec<String> = stores.iter().filter_map(install_norm).collect();
    let mut games = merge_duplicates(stores);
    games.extend(
        cached()
            .into_iter()
            .filter(|g| g.platform == "external" && install_norm(g).is_none_or(|p| !known.contains(&p))),
    );
    let hidden: Vec<String> = util::read_json(HIDDEN).unwrap_or_default();
    games.retain(|g| !hidden.contains(&g.id));
    apply_names(&mut games);
    durations::apply(&mut games);
    store_meta::apply_covers(&mut games);
    let _ = save_cache(&games);
    games
}

/// يجمع الألعاب من كل المصادر بدون ما يكتب شي غير الأغلفة في `covers_dir`.
pub fn collect(covers_dir: Option<&Path>) -> Vec<Game> {
    let games = store_games(covers_dir);

    // لازم قبل الدمج، عشان مجلد النسخة المدموجة ما ينلقط كلعبة خارجية.
    let known: Vec<String> = games.iter().filter_map(install_norm).collect();
    let mut games = merge_duplicates(games);

    // المضافة باليد أول، عشان اسمها اللي كتبه المستخدم يغلب على المكتشف.
    let mut externals = external::list_external_games().unwrap_or_default();
    for found in folders::detect(&known) {
        let duplicate = externals.iter().any(|g| {
            g.id == found.id || (install_norm(g).is_some() && install_norm(g) == install_norm(&found))
        });
        if !duplicate {
            externals.push(found);
        }
    }
    games.extend(externals);
    games
}

pub fn cached() -> Vec<Game> {
    if cfg!(test) {
        return util::read_json(CACHE).unwrap_or_default();
    }
    if let Some(games) = MEMORY.read().ok().and_then(|m| m.clone()) {
        return games;
    }
    let loaded: Vec<Game> = util::read_json(CACHE).unwrap_or_default();
    if let Ok(mut m) = MEMORY.write() {
        *m = Some(loaded.clone());
    }
    loaded
}

/// متى نزلت كل لعبة مثبتة (ثواني يونكس): وقت ما انسوى مجلدها. Steam و Epic يسوونه وقت التنزيل،
/// والتحديثات ما تغيره، فينفع لقائمة «جديد».
pub fn installed_times(games: &[Game]) -> std::collections::BTreeMap<String, u64> {
    games
        .iter()
        .filter(|g| g.installed)
        .filter_map(|g| {
            let created = std::fs::metadata(g.install_path.as_ref()?).ok()?.created().ok()?;
            Some((g.id.clone(), created.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()))
        })
        .collect()
}

/// يشيل اللعبة من القائمة. ملفاتها ما تنلمس.
/// المضافة باليد تنحذف من ملفها، والمكتشفة تنحط في قائمة المخفية عشان ما ترجع مع الفحص الجاي.
pub fn remove(id: &str) -> Result<(), String> {
    if !external::remove_external_game(id)? {
        let mut hidden: Vec<String> = util::read_json(HIDDEN)?;
        if !hidden.iter().any(|h| h == id) {
            hidden.push(id.to_string());
            util::write_json(HIDDEN, &hidden)?;
        }
    }
    let mut games = cached();
    games.retain(|g| g.id != id);
    save_cache(&games)
}

/// `platform`: لتشغيل اللعبة من متجر ثاني هي مثبتة فيه. None يشغلها من متجرها الأساسي.
/// المتجر اللي نشغّل منه اللعبة لما المستخدم ما يحدد (لما المتجر الأول رفض وشغّلناها من متجر ثاني).
const PREFERRED: &str = "preferred-store.json";

/// يتذكر إن هاللعبة تنشغل من هالمتجر.
pub fn prefer(id: &str, platform: &str) {
    let mut prefs: std::collections::BTreeMap<String, String> = util::read_json(PREFERRED).unwrap_or_default();
    prefs.insert(id.to_string(), platform.to_string());
    let _ = util::write_json(PREFERRED, &prefs);
}

/// المتجر المفضل لهاللعبة، إذا فيه.
pub fn preferred(id: &str) -> Option<String> {
    util::read_json::<std::collections::BTreeMap<String, String>>(PREFERRED).ok()?.remove(id)
}

pub fn launch(id: &str, platform: Option<&str>) -> Result<(), String> {
    let remembered = platform.is_none().then(|| preferred(id)).flatten();
    let platform = platform.or(remembered.as_deref());
    let game = cached()
        .into_iter()
        .chain(external::list_external_games().unwrap_or_default())
        .find(|g| g.id == id)
        .ok_or(crate::util::tr("ما لقيت هاللعبة. جرب تحدّث القائمة.", "Couldn't find this game. Try refreshing the list."))?;
    let alternative = platform
        .filter(|p| *p != game.platform)
        .and_then(|p| game.alternatives.iter().find(|a| a.platform == p).map(|a| a.launch.clone()));
    // المتجر المحفوظ ممكن انشالت منه اللعبة بعدين: نرجع للمتجر الأصلي. بس لو المستخدم اختار متجر بنفسه ومو موجود، نقول له.
    let target = if remembered.is_some() {
        alternative.or(game.launch)
    } else if platform.is_some_and(|p| p != game.platform) {
        alternative
    } else {
        game.launch
    }
    .ok_or(crate::util::tr("ما أعرف كيف أشغل هاللعبة", "I don't know how to launch this game"))?;
    launch::run(&target)?;
    external::mark_played(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// دورة كاملة في مجلد مؤقت بدل AppData الحقيقي: إضافة باليد، إخفاء، وحذف.
    #[test]
    fn manual_games_and_hidden_list() {
        let dir = std::env::temp_dir().join(format!("mesh-library-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // SAFETY: هذا الاختبار الوحيد اللي يغير متغيرات البيئة.
        unsafe { std::env::set_var("APPDATA", &dir) };

        let exe = dir.join("Fake Game.exe");
        fs::write(&exe, b"MZ").unwrap();
        let path = exe.to_string_lossy().into_owned();

        assert!(external::add_external_game(path.clone(), "  ".into()).is_err());
        let missing = dir.join("nope.exe").to_string_lossy().into_owned();
        assert!(external::add_external_game(missing, "x".into()).is_err());

        let game = external::add_external_game(path.clone(), " Fake Game ".into()).unwrap();
        assert_eq!(game.name, "Fake Game");
        assert_eq!(game.platform, "external");
        assert!(external::add_external_game(path.to_uppercase(), "dup".into()).is_err());
        assert_eq!(external::list_external_games().unwrap().len(), 1);

        // المضافة باليد تنحذف من ملفها وما تنحط في المخفية.
        remove(&game.id).unwrap();
        assert!(external::list_external_games().unwrap().is_empty());
        assert!(util::read_json::<Vec<String>>(HIDDEN).unwrap().is_empty());

        // المكتشفة تنحط في المخفية، ومرة وحدة بس.
        remove("steam:620").unwrap();
        remove("steam:620").unwrap();
        assert_eq!(util::read_json::<Vec<String>>(HIDDEN).unwrap(), vec!["steam:620"]);

        assert!(launch("steam:does-not-exist", None).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn same_game_in_two_stores_shows_once() {
        let game = |platform: &str, name: &str, cover: Option<&str>| Game {
            id: format!("{platform}:{name}"),
            name: name.into(),
            platform: platform.into(),
            platform_id: name.into(),
            install_path: None,
            installed: true,
            cover_path: cover.map(String::from),
            cover_fallback: None,
            alternatives: Vec::new(),
            launch: Some(crate::game::LaunchTarget::uri(format!("{platform}://{name}"))),
            time_to_beat: Default::default(),
            last_played: None,
            ownership: None,
            owner: None,
        };
        let merged = merge_duplicates(vec![
            game("steam", "Dead Island 2", None),
            game("steam", "Portal 2", None),
            game("epic", "DEAD ISLAND 2", Some("https://cover")),
            game("epic", "Hades", None),
        ]);
        let names: Vec<&str> = merged.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Dead Island 2", "Portal 2", "Hades"]);
        assert_eq!(merged[0].alternatives.len(), 1);
        assert_eq!(merged[0].alternatives[0].platform, "epic");
        assert_eq!(merged[0].alternatives[0].launch.target, "epic://DEAD ISLAND 2");
        assert_eq!(merged[0].cover_path.as_deref(), Some("https://cover"));
    }
}
