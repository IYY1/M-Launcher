//! اكتشاف ألعاب Epic. فيه لانشرين:
//! - **الجديد** (من ديسمبر 2026، `%LOCALAPPDATA%\com.epicgames.eglv2`): المثبتة في `installations.jsonl`،
//!   ومكتبتك كاملة مع أغلفتها في `cache\prod\catalog-cache.json`، وأحجامها في `cache\disk-size-cache.json`.
//! - **القديم** (`ProgramData\Epic\EpicGamesLauncher\Data`): ملفات `.item` في Manifests، والمكتبة في
//!   `Catalog\catcache.bin`. نخليه لأجهزة ما تحدثت.
//!
//! رقم اللعبة نفسه في الثنين (`artifactId` في الجديد = `AppName` في القديم)، فوقت لعبك وكؤوسك ما تضيع.

use crate::game::{Game, LaunchTarget, TimeToBeat};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    display_name: String,
    app_name: String,
    install_location: String,
    #[serde(default)]
    catalog_namespace: String,
    #[serde(default)]
    catalog_item_id: String,
    #[serde(default)]
    app_categories: Vec<String>,
    #[serde(default)]
    installation_guid: String,
    #[serde(default)]
    pending_manifest_path: String,
    #[serde(default, rename = "bIsIncompleteInstall")]
    incomplete: bool,
}

pub fn manifests_dir() -> PathBuf {
    let program_data = std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into());
    PathBuf::from(program_data).join(r"Epic\EpicGamesLauncher\Data\Manifests")
}

/// مجلد لانشر Epic الجديد (لو مثبت).
pub fn v2_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("com.epicgames.eglv2");
    dir.is_dir().then_some(dir)
}

/// لانشر Epic مثبت (القديم أو الجديد)؟
pub fn launcher_installed() -> bool {
    manifests_dir().parent().is_some_and(|p| p.is_dir()) || v2_dir().is_some()
}

/// المجلدات اللي تتغير لما تنزل أو تنشال لعبة (للمراقبة اللحظية).
pub fn watch_dirs() -> Vec<PathBuf> {
    let mut out = vec![manifests_dir()];
    out.extend(v2_dir());
    out
}

/// لعبة مثبتة في اللانشر الجديد (سطر من `installations.jsonl`).
#[derive(Deserialize, Default, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Install {
    pub complete: bool,
    pub dir: String,
    pub namespace: String,
    pub item_id: String,
    /// اسم التطبيق (AppName في اللانشر القديم).
    pub artifact_id: String,
}

/// `installations.jsonl`: أول سطر عنوان، وبعده سطر لكل لعبة مثبتة. دالة صافية.
pub fn parse_installations(text: &str) -> Vec<Install> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<Install>(l.trim()).ok())
        .filter(|i| !i.artifact_id.is_empty() && !i.dir.is_empty())
        .collect()
}

/// عناصر مكتبتك من `catalog-cache.json` الجديد (`{"items": {"<id>": {"item": {...}}}}`). دالة صافية.
fn v2_entries(json: &str) -> Vec<OwnedEntry> {
    let value: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    value["items"]
        .as_object()
        .map(|m| m.values().filter_map(|e| serde_json::from_value::<OwnedEntry>(e["item"].clone()).ok()).collect())
        .unwrap_or_default()
}

fn v2_catalog() -> Vec<OwnedEntry> {
    v2_dir()
        .and_then(|d| fs::read_to_string(d.join(r"cache\prod\catalog-cache.json")).ok())
        .map(|t| v2_entries(&t))
        .unwrap_or_default()
}

/// يستخرج `(namespace, item_id, app_name)` من رابط Epic مثل `com.epicgames.launcher://apps/ns%3Aitem%3Aapp?...`. دالة صافية.
pub fn uri_ids(uri: &str) -> Option<(String, String, String)> {
    let rest = uri.split("://apps/").nth(1)?;
    let raw = rest.split('?').next()?;
    let decoded = raw.replace("%3A", ":").replace("%3a", ":");
    let mut parts = decoded.split(':');
    let (ns, item, app) = (parts.next()?, parts.next()?, parts.next()?);
    if ns.is_empty() || item.is_empty() || app.is_empty() {
        return None;
    }
    Some((ns.to_string(), item.to_string(), app.to_string()))
}

/// يبحث عن `(namespace, item_id)` للعبة في كاش اللانشر الجديد (`catalog-cache.json`) بواسطة `app_name`.
pub fn v2_catalog_ids(app_name: &str) -> Option<(String, String)> {
    v2_catalog().into_iter().find_map(|e| {
        let matches = e.release_info.iter().any(|r| r.app_id.eq_ignore_ascii_case(app_name));
        (matches && !e.namespace.is_empty() && !e.id.is_empty()).then_some((e.namespace, e.id))
    })
}

/// ألعاب مثبتة في اللانشر الجديد، باسمها وغلافها من المكتبة. دالة صافية.
pub fn v2_games(installs: &[Install], catalog_json: &str) -> Vec<Game> {
    let catalog = v2_entries(catalog_json);
    installs
        .iter()
        .filter_map(|inst| {
            let entry = catalog.iter().find(|e| e.id == inst.item_id);
            // محرك Unreal والإضافات مو ألعاب
            if let Some(e) = entry {
                let paths: Vec<&str> = e.categories.iter().map(|c| c.path.as_str()).collect();
                if !paths.is_empty() && (!paths.contains(&"games") || paths.iter().any(|p| matches!(*p, "engines" | "plugins"))) {
                    return None;
                }
            }
            let folder = Path::new(&inst.dir).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let name = entry.map(|e| e.title.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or(folder);
            let image = |kind: &str| entry.and_then(|e| e.key_images.iter().find(|i| i.kind == kind)).map(|i| format!("{}?resize=1&w=400", i.url));
            let app = &inst.artifact_id;
            Some(Game {
                id: format!("epic:{app}"),
                name,
                platform: "epic".into(),
                platform_id: app.clone(),
                installed: inst.complete && Path::new(&inst.dir).is_dir(),
                install_path: Some(inst.dir.clone()),
                cover_path: image("DieselGameBoxTall").or_else(|| image("OfferImageTall")),
                cover_fallback: image("DieselGameBox").or_else(|| image("Thumbnail")),
                launch: Some(LaunchTarget::uri(format!(
                    "com.epicgames.launcher://apps/{}%3A{}%3A{app}?action=launch&silent=true",
                    inst.namespace, inst.item_id
                ))),
                time_to_beat: TimeToBeat::default(),
                alternatives: Vec::new(),
                last_played: None,
                ownership: None,
                owner: None,
            })
        })
        .collect()
}

/// الألعاب المثبتة في اللانشر الجديد (فاضي لو مو مثبت).
pub fn v2_installs() -> Vec<Install> {
    v2_dir().and_then(|d| fs::read_to_string(d.join("installations.jsonl")).ok()).map(|t| parse_installations(&t)).unwrap_or_default()
}

/// أحجام الألعاب من اللانشر الجديد: AppName -> بايت. دالة صافية.
pub fn parse_disk_sizes(json: &str) -> std::collections::BTreeMap<String, u64> {
    let value: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    value["entries"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|e| Some((e["app_id"]["appName"].as_str()?.to_string(), e["bytes"].as_f64()? as u64)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn v2_disk_sizes() -> std::collections::BTreeMap<String, u64> {
    v2_dir().and_then(|d| fs::read_to_string(d.join(r"cache\disk-size-cache.json")).ok()).map(|t| parse_disk_sizes(&t)).unwrap_or_default()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogEntry {
    id: String,
    #[serde(default)]
    key_images: Vec<KeyImage>,
}

#[derive(Deserialize)]
struct KeyImage {
    #[serde(rename = "type")]
    kind: String,
    url: String,
}

/// روابط الأغلفة العمودية من كاش لانشر Epic: (CatalogItemId، الرابط).
/// الملف `catcache.bin` هو JSON مشفر base64.
pub fn parse_catalog(base64_text: &str) -> Vec<(String, String)> {
    use base64::Engine;
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(base64_text.trim()) else {
        return Vec::new();
    };
    let entries: Vec<CatalogEntry> = serde_json::from_slice(&bytes).unwrap_or_default();
    entries
        .into_iter()
        .filter_map(|entry| {
            let tall = entry.key_images.into_iter().find(|i| i.kind == "DieselGameBoxTall")?;
            // الصورة الأصلية كبيرة، نطلب نسخة مصغرة.
            Some((entry.id, format!("{}?resize=1&w=400", tall.url)))
        })
        .collect()
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct OwnedEntry {
    id: String,
    namespace: String,
    title: String,
    categories: Vec<Category>,
    main_game_item: Option<IdOnly>,
    release_info: Vec<Release>,
    key_images: Vec<KeyImage>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Category {
    path: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct IdOnly {
    id: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Release {
    app_id: String,
}

/// ألعاب مكتبتك في Epic (مثبتة ولا لا) من كاش اللانشر `catcache.bin`: Epic يحفظ فيه بيانات العناصر
/// اللي تملكها. بدون تسجيل دخول ولا مفاتيح. نبقي الألعاب الأساسية بس: الإضافات (DLC، موسيقى، خلفيات)
/// لها «اللعبة الأم» (`mainGameItem`). دالة صافية.
pub fn parse_owned(base64_text: &str) -> Vec<Game> {
    use base64::Engine;
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(base64_text.trim()) else {
        return Vec::new();
    };
    owned_from(serde_json::from_slice(&bytes).unwrap_or_default())
}

/// نفس `parse_owned` من مكتبة اللانشر الجديد (`catalog-cache.json`). دالة صافية.
pub fn parse_owned_v2(json: &str) -> Vec<Game> {
    owned_from(v2_entries(json))
}

fn owned_from(entries: Vec<OwnedEntry>) -> Vec<Game> {
    let key = |name: &str| -> String { name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() };
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for e in entries {
        let paths: Vec<&str> = e.categories.iter().map(|c| c.path.as_str()).collect();
        let is_game = paths.contains(&"games") && !paths.iter().any(|p| matches!(*p, "addons" | "digitalextras" | "engines" | "plugins"));
        let is_addon = e.main_game_item.as_ref().is_some_and(|m| !m.id.is_empty() && m.id != e.id);
        let Some(app) = e.release_info.iter().map(|r| r.app_id.clone()).find(|a| !a.is_empty()) else { continue };
        if !is_game || is_addon || e.title.trim().is_empty() || seen.contains(&key(&e.title)) {
            continue;
        }
        seen.push(key(&e.title));
        let image = |kind: &str| e.key_images.iter().find(|i| i.kind == kind).map(|i| format!("{}?resize=1&w=400", i.url));
        out.push(Game {
            id: format!("epic:{app}"),
            name: e.title.clone(),
            platform: "epic".into(),
            platform_id: app.clone(),
            installed: false,
            install_path: None,
            cover_path: image("DieselGameBoxTall").or_else(|| image("OfferImageTall")),
            cover_fallback: image("DieselGameBox").or_else(|| image("Thumbnail")),
            launch: Some(LaunchTarget::uri(format!(
                "com.epicgames.launcher://apps/{}%3A{}%3A{app}?action=install",
                e.namespace, e.id
            ))),
            time_to_beat: TimeToBeat::default(),
            alternatives: Vec::new(),
            last_played: None,
            ownership: None,
            owner: None,
        });
    }
    out
}

/// ألعاب مكتبتك في Epic اللي مو مثبتة. `installed`: أسماء التطبيقات (AppName) المثبتة.
pub fn not_installed(installed: &[String]) -> Vec<Game> {
    // اللانشر الجديد أول (أحدث)، وإلا القديم
    let owned = match v2_catalog() {
        list if !list.is_empty() => owned_from(list),
        _ => match fs::read_to_string(manifests_dir().join(r"..\Catalog\catcache.bin")) {
            Ok(text) => parse_owned(&text),
            Err(_) => return Vec::new(),
        },
    };
    owned.into_iter().filter(|g| !installed.contains(&g.platform_id)).collect()
}

pub fn parse_item(text: &str) -> Option<Game> {
    parse(text).map(|(game, _)| game)
}

/// يرجع اللعبة ومعها CatalogItemId عشان نلقى غلافها.
fn parse(text: &str) -> Option<(Game, String)> {
    let item: Item = serde_json::from_str(text).ok()?;
    // Unreal Engine والإضافات تطلع هنا بعد، وهي مو ألعاب.
    if !item.app_categories.iter().any(|c| c == "games") {
        return None;
    }
    let uri = if item.catalog_namespace.is_empty() || item.catalog_item_id.is_empty() {
        format!(
            "com.epicgames.launcher://apps/{}?action=launch&silent=true",
            item.app_name
        )
    } else {
        format!(
            "com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true",
            item.catalog_namespace, item.catalog_item_id, item.app_name
        )
    };
    let catalog_item_id = item.catalog_item_id.clone();
    let game = Game {
        id: format!("epic:{}", item.app_name),
        name: item.display_name,
        platform: "epic".into(),
        platform_id: item.app_name,
        installed: Path::new(&item.install_location).is_dir(),
        install_path: Some(item.install_location),
        cover_path: None,
        launch: Some(LaunchTarget::uri(uri)),
        time_to_beat: TimeToBeat::default(),
        cover_fallback: None,
        alternatives: Vec::new(),
        last_played: None,
        ownership: None,
        owner: None,
    };
    Some((game, catalog_item_id))
}

/// سجل لانشر Epic الحالي (`EpicGamesLauncher.log`). فاضي لو ما فيه.
fn launcher_log() -> String {
    let Some(local) = std::env::var_os("LOCALAPPDATA") else { return String::new() };
    let path = PathBuf::from(local).join(r"EpicGamesLauncher\Saved\Logs\EpicGamesLauncher.log");
    std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// اللانشر يكتب في سجله حالة كل لعبة مثبتة (`get-installed-apps-response`): فيها تحديث، في الطابور،
/// تتحدث الحين، وكم وصلت. ناخذ آخر سطر. دالة صافية.
pub fn log_states(log: &str) -> std::collections::BTreeMap<String, crate::game::Download> {
    let mut out = std::collections::BTreeMap::new();
    let Some(line) = log.lines().rev().find(|l| l.contains("\"get-installed-apps-response\"")) else { return out };
    let Some(start) = line.find('{') else { return out };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&line[start..]) else { return out };
    let Some(products) = value.pointer("/payload/products").and_then(|p| p.as_array()) else { return out };
    for p in products {
        let flag = |k: &str| p.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        let Some(app) = p.get("appName").and_then(|v| v.as_str()) else { continue };
        let updating = flag("isUpdating");
        if !(updating || flag("hasUpdate") || flag("isInUpdateQueue") || flag("isWaitingInLine")) {
            continue;
        }
        // «progress» ممكن يجي 0–1 أو 0–100.
        let percent = p.get("progress").and_then(|v| v.as_f64()).filter(|n| *n > 0.0).map(|n| if n <= 1.0 { n * 100.0 } else { n }).map(|n| n.round().min(100.0) as u32);
        out.insert(
            format!("epic:{app}"),
            crate::game::Download { percent: if updating { percent } else { None }, running: updating, update: flag("isInstalled") || !flag("isPartiallyInstalled") },
        );
    }
    out
}

/// ألعاب Epic اللي تتحدث أو تتنزل الحين. Epic ما يحفظ «فيه تحديث» على الجهاز (يجيبه من سيرفراته)،
/// بس وقت التحديث يكتب ملف في `Pending` (جنب ملف اللعبة وفي مجلد Manifests)، فنعرف إنها تتحدث.
pub fn downloads() -> std::collections::BTreeMap<String, crate::game::Download> {
    // من سجل اللانشر: «فيه تحديث» و«ينتظر» و«يتحدث» لكل لعبة مثبتة (آخر مرة شيّك فيها اللانشر).
    let mut out = log_states(&launcher_log());
    // اللانشر الجديد: اللعبة اللي تنزيلها ما كمل
    for inst in v2_installs().into_iter().filter(|i| !i.complete) {
        out.insert(format!("epic:{}", inst.artifact_id), crate::game::Download { percent: None, running: true, update: false });
    }
    let Ok(entries) = fs::read_dir(manifests_dir()) else { return out };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("item")) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let Ok(item) = serde_json::from_str::<Item>(&text) else { continue };
        let pending = (!item.pending_manifest_path.is_empty() && Path::new(&item.pending_manifest_path).is_file())
            || (!item.installation_guid.is_empty()
                && manifests_dir().join("Pending").join(format!("{}.item", item.installation_guid)).is_file());
        if pending || item.incomplete {
            let installed = !item.incomplete && Path::new(&item.install_location).is_dir();
            out.insert(format!("epic:{}", item.app_name), crate::game::Download { percent: None, running: true, update: installed });
        }
    }
    out
}

pub fn detect() -> Vec<Game> {
    // اللانشر الجديد
    let mut games: Vec<Game> = match v2_dir() {
        Some(dir) => {
            let installs = v2_installs();
            let catalog = fs::read_to_string(dir.join(r"cache\prod\catalog-cache.json")).unwrap_or_default();
            v2_games(&installs, &catalog)
        }
        None => Vec::new(),
    };
    // اللانشر القديم
    let Ok(entries) = fs::read_dir(manifests_dir()) else {
        return games;
    };
    let catalog = fs::read_to_string(manifests_dir().join(r"..\Catalog\catcache.bin"))
        .map(|text| parse_catalog(&text))
        .unwrap_or_default();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("item")) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some((mut game, catalog_item_id)) = parse(&text) {
            game.cover_path = catalog
                .iter()
                .find(|(id, _)| *id == catalog_item_id)
                .map(|(_, url)| url.clone());
            if !games.iter().any(|g| g.id == game.id) {
                games.push(game);
            }
        }
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_new_launcher() {
        let installs = parse_installations(concat!(
            r#"{"version":1,"writtenAt":"2026-12-11T17:25:34Z","entries":2}"#, "\n",
            r#"{"installationId":"A","complete":true,"dir":"C:\\Games\\DeadIsland2","namespace":"ns1","itemId":"item1","artifactId":"Crow","version":"1"}"#, "\n",
            r#"{"installationId":"B","complete":false,"dir":"D:\\Epic Games\\UE","namespace":"ns2","itemId":"engine","artifactId":"UE_5","version":"1"}"#, "\n",
        ));
        assert_eq!(installs.len(), 2);
        assert_eq!(installs[0].artifact_id, "Crow");
        let catalog = r#"{"items":{
            "item1":{"item":{"id":"item1","namespace":"ns1","title":"Dead Island 2","categories":[{"path":"games"}],"releaseInfo":[{"appId":"Crow"}],"keyImages":[{"type":"DieselGameBoxTall","url":"https://x/tall"},{"type":"DieselGameBox","url":"https://x/wide"}]},"expiresAt":1},
            "engine":{"item":{"id":"engine","namespace":"ns2","title":"Unreal Engine","categories":[{"path":"engines"}],"releaseInfo":[{"appId":"UE_5"}]},"expiresAt":1},
            "dlc":{"item":{"id":"dlc","namespace":"ns1","title":"Dead Island 2 DLC","categories":[{"path":"games"}],"mainGameItem":{"id":"item1"},"releaseInfo":[{"appId":"CrowDLC"}]},"expiresAt":1},
            "owned":{"item":{"id":"owned","namespace":"ns3","title":"Hades","categories":[{"path":"games"}],"releaseInfo":[{"appId":"Min"}],"keyImages":[{"type":"DieselGameBoxTall","url":"https://x/hades"}]},"expiresAt":1}}}"#;
        let games = v2_games(&installs, catalog);
        assert_eq!(games.len(), 1, "the engine is not a game");
        assert_eq!(games[0].id, "epic:Crow");
        assert_eq!(games[0].name, "Dead Island 2");
        assert_eq!(games[0].cover_path.as_deref(), Some("https://x/tall?resize=1&w=400"));
        assert!(games[0].launch.as_ref().unwrap().target.contains("ns1%3Aitem1%3ACrow?action=launch"));
        let owned = parse_owned_v2(catalog);
        let names: Vec<&str> = owned.iter().map(|g| g.name.as_str()).collect();
        assert!(names.contains(&"Hades") && names.contains(&"Dead Island 2") && !names.contains(&"Dead Island 2 DLC") && !names.contains(&"Unreal Engine"));
        let sizes = parse_disk_sizes(r#"{"entries":[{"app_id":{"namespaceId":"ns1","itemId":"item1","appName":"Crow"},"bytes":33284941186.0}]}"#);
        assert_eq!(sizes.get("Crow"), Some(&33_284_941_186));
    }

    #[test]
    fn reads_a_game_and_skips_engine() {
        let json = r#"{
            "DisplayName": "Hades", "AppName": "Min",
            "InstallLocation": "D:\\Epic\\Hades",
            "CatalogNamespace": "min", "CatalogItemId": "abc",
            "AppCategories": ["public", "games", "applications"],
            "LaunchExecutable": "Hades.exe"
        }"#;
        let g = parse_item(json).unwrap();
        assert_eq!(g.id, "epic:Min");
        assert_eq!(g.name, "Hades");
        assert_eq!(
            g.launch.unwrap().target,
            "com.epicgames.launcher://apps/min%3Aabc%3AMin?action=launch&silent=true"
        );

        let engine = json.replace("\"games\", ", "\"engines\", ");
        assert!(parse_item(&engine).is_none());
        assert!(parse_item("{}").is_none());
    }

    #[test]
    fn reads_cover_urls_from_catalog() {
        use base64::Engine;
        let json = r#"[
            {"id": "abc", "keyImages": [
                {"type": "DieselGameBox", "url": "https://x/wide"},
                {"type": "DieselGameBoxTall", "url": "https://x/tall"}]},
            {"id": "no-images"}
        ]"#;
        let encoded = base64::engine::general_purpose::STANDARD.encode(json);
        assert_eq!(
            parse_catalog(&encoded),
            vec![("abc".to_string(), "https://x/tall?resize=1&w=400".to_string())]
        );
        assert!(parse_catalog("not base64 !!").is_empty());
    }

    #[test]
    fn reads_owned_games_without_addons() {
        use base64::Engine;
        let json = r#"[
          {"id":"g1","namespace":"ns1","title":"Death Stranding","categories":[{"path":"games"},{"path":"applications"}],"releaseInfo":[{"appId":"App1"}],"keyImages":[{"type":"DieselGameBoxTall","url":"https://x/tall.jpg"}]},
          {"id":"s1","namespace":"ns1","title":"DEATH STRANDING SOUNDTRACK","categories":[{"path":"games"}],"mainGameItem":{"id":"g1"},"releaseInfo":[{"appId":"App2"}]},
          {"id":"d1","namespace":"ns1","title":"Death Stranding Content","categories":[{"path":"digitalextras"},{"path":"games"}],"releaseInfo":[{"appId":"App3"}]},
          {"id":"e1","namespace":"ue","title":"Unreal Engine","categories":[{"path":"engines"}],"releaseInfo":[{"appId":"UE"}]},
          {"id":"g2","namespace":"ns2","title":"Hogwarts Legacy","categories":[{"path":"games"}],"mainGameItem":{"id":""},"releaseInfo":[{"appId":"Hog"}]},
          {"id":"g3","namespace":"ns3","title":"Hogwarts Legacy","categories":[{"path":"games"}],"releaseInfo":[{"appId":"Hog2"}]}
        ]"#;
        let text = base64::engine::general_purpose::STANDARD.encode(json);
        let games = parse_owned(&text);
        let names: Vec<&str> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, vec!["Death Stranding", "Hogwarts Legacy"]);
        assert_eq!(games[0].id, "epic:App1");
        assert!(!games[0].installed);
        assert_eq!(games[0].cover_path.as_deref(), Some("https://x/tall.jpg?resize=1&w=400"));
        assert!(games[0].launch.as_ref().unwrap().target.contains("ns1%3Ag1%3AApp1?action=install"));
    }

    #[test]
    fn reads_update_state_from_the_launcher_log() {
        let log = concat!(
            "[2026.11.19-16.44.44:967][ 77]LogEOSNotificationBridge: Sending response: {\"feature\":\"productinfo\",\"name\":\"get-installed-apps-response\",\"payload\":{\"products\":[",
            "{\"appName\":\"Crow\",\"isInstalled\":true,\"hasUpdate\":false,\"isInUpdateQueue\":false,\"isUpdating\":false},",
            "{\"appName\":\"Hog\",\"isInstalled\":true,\"hasUpdate\":true,\"isInUpdateQueue\":false,\"isUpdating\":false},",
            "{\"appName\":\"Loop\",\"isInstalled\":true,\"hasUpdate\":true,\"isUpdating\":true,\"progress\":0.42}",
            "]}}\n",
            "[2026.11.19-16.45.00:000][ 80]LogSomething: unrelated line\n",
        );
        let states = log_states(log);
        assert!(!states.contains_key("epic:Crow"));
        assert_eq!(states["epic:Hog"], crate::game::Download { percent: None, running: false, update: true });
        assert_eq!(states["epic:Loop"], crate::game::Download { percent: Some(42), running: true, update: true });
        assert!(log_states("no response here").is_empty());
    }
}

