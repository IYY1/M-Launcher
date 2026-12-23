//! روابط صور ألعاب Steam الصحيحة.
//!
//! Steam غيّر مكان صور الألعاب الجديدة: صارت داخل مجلد باسم عشوائي
//! (`store_item_assets/steam/apps/<id>/<hash>/header.jpg`)، فالرابط القديم
//! (`steam/apps/<id>/header.jpg`) يطلع 404 لها (مثل Phantom Blade Zero).
//! نسأل Steam نفسه (`IStoreBrowseService/GetItems` مع `include_assets`) عن روابط كل لعبة،
//! ونحفظها أسبوعين في `steam-art.json`.

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FILE: &str = "steam-art.json";
const MAX_AGE_SECS: u64 = 14 * 24 * 3600;
const BASE: &str = "https://shared.akamai.steamstatic.com/store_item_assets/";
const AGENT: (&str, &str) = ("User-Agent", "MESH-Launcher/0.1");

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Art {
    /// الغلاف العمودي (600×900).
    pub capsule: Option<String>,
    /// الصورة العريضة الصغيرة (460×215).
    pub header: Option<String>,
    /// خلفية صفحة اللعبة العريضة.
    pub hero: Option<String>,
    /// شعار اللعبة (ممكن ما يكون موجود للألعاب الجديدة).
    pub logo: Option<String>,
    pub fetched_at: u64,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn cached() -> BTreeMap<String, Art> {
    util::read_json(FILE).unwrap_or_default()
}

/// روابط الصور للألعاب المطلوبة: من الحفظ، والناقص أو القديم من Steam (50 لعبة بكل طلب).
pub fn resolve(http: &dyn Http, ids: &[String]) -> BTreeMap<String, Art> {
    let mut all = cached();
    let wanted: Vec<&String> = ids.iter().filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit())).collect();
    let missing: Vec<&String> =
        wanted.iter().copied().filter(|id| all.get(*id).is_none_or(|a| now().saturating_sub(a.fetched_at) > MAX_AGE_SECS)).collect();
    let mut changed = false;
    for chunk in missing.chunks(50) {
        let list: Vec<String> = chunk.iter().map(|id| format!("{{\"appid\":{id}}}")).collect();
        let input = format!(
            "{{\"ids\":[{}],\"context\":{{\"language\":\"english\",\"country_code\":\"US\"}},\"data_request\":{{\"include_assets\":true}}}}",
            list.join(",")
        );
        let url = format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}", encode(&input));
        let Ok(body) = http.get(&url, &[AGENT]) else { continue };
        for (id, art) in parse_assets(&body, now()) {
            all.insert(id, art);
            changed = true;
        }
    }
    if changed {
        let _ = util::write_json(FILE, &all);
    }
    wanted.into_iter().filter_map(|id| all.get(id).map(|a| (id.clone(), a.clone()))).collect()
}

/// من رد `GetItems`: رقم اللعبة -> روابط صورها. دالة صافية.
pub fn parse_assets(body: &str, fetched_at: u64) -> BTreeMap<String, Art> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let Some(items) = value.pointer("/response/store_items").and_then(|i| i.as_array()) else { return BTreeMap::new() };
    items
        .iter()
        .filter_map(|item| {
            let id = item.get("appid")?.as_u64()?.to_string();
            let assets = item.get("assets")?;
            let format = assets.get("asset_url_format")?.as_str()?;
            let url = |key: &str| assets.get(key).and_then(|f| f.as_str()).map(|file| format!("{BASE}{}", format.replace("${FILENAME}", file)));
            Some((
                id,
                Art {
                    capsule: url("library_capsule").or_else(|| url("main_capsule")),
                    header: url("header"),
                    hero: url("library_hero"),
                    // الشعار ما يجي في الرد: نجرب اسمه المعروف بنفس المجلد.
                    logo: Some(format!("{BASE}{}", format.replace("${FILENAME}", "logo.png"))),
                    fetched_at,
                },
            ))
        })
        .collect()
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_new_style_image_links() {
        let body = r#"{"response":{"store_items":[{"appid":4115450,"assets":{"asset_url_format":"steam/apps/4115450/${FILENAME}?t=1793261976","header":"7f88/header.jpg","library_capsule":"471e/library_capsule.jpg","library_hero":"1cd5/library_hero.jpg"}},{"appid":10,"assets":{"asset_url_format":"steam/apps/10/${FILENAME}?t=1","header":"header.jpg","library_capsule":"library_600x900.jpg"}},{"appid":99}]}}"#;
        let art = parse_assets(body, 5);
        let pbz = &art["4115450"];
        assert_eq!(pbz.header.as_deref(), Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/4115450/7f88/header.jpg?t=1793261976"));
        assert_eq!(pbz.capsule.as_deref(), Some("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/4115450/471e/library_capsule.jpg?t=1793261976"));
        assert_eq!(art["10"].hero, None);
        assert!(!art.contains_key("99"));
    }
}
