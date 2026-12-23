//! أكثر 50 لعبة تنلعب في Steam الحين (`ISteamChartsService/GetMostPlayedGames`، مجاني بدون مفتاح)،
//! وأسماؤها بطلب واحد من `IStoreBrowseService/GetItems`. تنحفظ 12 ساعة في `steam-top.json`.

use crate::igdb::Http;
use crate::util;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FILE: &str = "steam-top.json";
const MAX_AGE_SECS: u64 = 12 * 3600;
const AGENT: (&str, &str) = ("User-Agent", "MESH-Launcher/0.1");

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TopGame {
    pub rank: u32,
    pub app_id: String,
    pub name: String,
    /// أكثر عدد لاعبين في نفس الوقت آخر يوم.
    pub peak: u64,
    /// ترتيبها الأسبوع اللي فات (0 = جديدة).
    pub last_week_rank: u32,
}

#[derive(Serialize, Deserialize, Default)]
struct Cache {
    fetched_at: u64,
    games: Vec<TopGame>,
}

/// من رد `GetMostPlayedGames`: (الترتيب، رقم اللعبة، أعلى لاعبين، ترتيب الأسبوع اللي فات). دالة صافية.
pub fn parse_ranks(body: &str, limit: usize) -> Vec<(u32, String, u64, u32)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else { return Vec::new() };
    let Some(ranks) = value.pointer("/response/ranks").and_then(|r| r.as_array()) else { return Vec::new() };
    ranks
        .iter()
        .filter_map(|r| {
            Some((
                r.get("rank")?.as_u64()? as u32,
                r.get("appid")?.as_u64()?.to_string(),
                r.get("peak_in_game").and_then(|p| p.as_u64()).unwrap_or(0),
                r.get("last_week_rank").and_then(|p| p.as_u64()).unwrap_or(0) as u32,
            ))
        })
        .take(limit)
        .collect()
}

/// من رد `GetItems`: رقم اللعبة -> اسمها. دالة صافية.
pub fn parse_names(body: &str) -> BTreeMap<String, String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(body) else { return BTreeMap::new() };
    value
        .pointer("/response/store_items")
        .and_then(|i| i.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|i| Some((i.get("appid")?.as_u64()?.to_string(), i.get("name")?.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// أكثر 50 لعبة. من الحفظ لو جديدة، وإلا من Steam.
pub fn top(http: &dyn Http) -> Vec<TopGame> {
    let cache: Cache = util::read_json(FILE).unwrap_or_default();
    if cache.fetched_at > 0 && now().saturating_sub(cache.fetched_at) < MAX_AGE_SECS {
        return cache.games;
    }
    let Ok(body) = http.get("https://api.steampowered.com/ISteamChartsService/GetMostPlayedGames/v1/", &[AGENT]) else {
        return cache.games;
    };
    let ranks = parse_ranks(&body, 50);
    if ranks.is_empty() {
        return cache.games;
    }
    let ids: Vec<String> = ranks.iter().map(|(_, id, _, _)| format!("{{\"appid\":{id}}}")).collect();
    let input = format!(
        "{{\"ids\":[{}],\"context\":{{\"language\":\"english\",\"country_code\":\"SA\"}},\"data_request\":{{\"include_basic_info\":false}}}}",
        ids.join(",")
    );
    let names = http
        .get(&format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}", encode(&input)), &[AGENT])
        .map(|b| parse_names(&b))
        .unwrap_or_default();
    let games: Vec<TopGame> = ranks
        .into_iter()
        .filter_map(|(rank, app_id, peak, last_week_rank)| {
            let name = names.get(&app_id)?.clone();
            Some(TopGame { rank, app_id, name, peak, last_week_rank })
        })
        .collect();
    let _ = util::write_json(FILE, &Cache { fetched_at: now(), games: games.clone() });
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_most_played_and_names() {
        let ranks = r#"{"response":{"rollup_date":1,"ranks":[{"rank":1,"appid":730,"last_week_rank":1,"peak_in_game":1221105},{"rank":2,"appid":570,"last_week_rank":3,"peak_in_game":728011},{"rank":3,"appid":1,"peak_in_game":5}]}}"#;
        let r = parse_ranks(ranks, 2);
        assert_eq!(r, vec![(1, "730".into(), 1221105, 1), (2, "570".into(), 728011, 3)]);
        let names = parse_names(r#"{"response":{"store_items":[{"appid":730,"name":"Counter-Strike 2"},{"appid":570,"name":"Dota 2"}]}}"#);
        assert_eq!(names.get("570").map(String::as_str), Some("Dota 2"));
        assert!(parse_ranks("bad", 5).is_empty());
    }
}
