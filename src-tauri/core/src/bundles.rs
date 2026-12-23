//! حزم Steam («كمّل مجموعتك»): لو عندك جزء من حزمة، Steam يبيعك الباقي بخصم الحزمة.
//!
//! سعرك = (سعر اللي ما عندك) × (100% − تخفيض الحزمة). مثال: اللعبة لحالها 430₴، وحزمتها مع
//! لعبة عندك تطلع لك 387₴ (430 × 90%). كل شي من `IStoreBrowseService/GetItems` بدون مفاتيح:
//! حزم كل لعبة (`include_all_purchase_options`)، وألعاب كل حزمة (`included_appids`).
//! واللي عندك من ملفات Steam على الجهاز (وقائمة Steam الرسمية لو تنقرا).

use crate::igdb::Http;
use crate::util;
use crate::wishlist::{encode, parse_items, to_sar, WishItem, REGIONS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const AGENT: (&str, &str) = ("User-Agent", "MESH-Launcher/0.1");
/// ألعاب كل حزمة (ما تتغير كثير): تنحفظ أسبوع.
const CONTENTS: &str = "steam-bundles.json";
const CONTENTS_AGE: u64 = 7 * 24 * 3600;

/// حزمة أرخص لك من اللعبة لحالها (لأن عندك باقيها أو جزء منه).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct BundleDeal {
    pub bundle_id: u64,
    pub name: String,
    /// الدولة (SA، UA...).
    pub country: String,
    /// سعرك أنت بعملة الدولة (مثل «387₴»).
    pub price: String,
    /// تقريباً بالريال.
    pub sar: Option<f64>,
    /// سعر اللعبة لحالها في نفس الدولة.
    pub alone: String,
    /// تخفيض الحزمة.
    pub discount: u32,
    /// الحساب اللي عنده باقي الحزمة (السعر هذا يطلع له هو).
    pub account: u32,
    pub account_name: String,
    /// ألعاب الحزمة اللي عندك.
    pub owned: Vec<String>,
    /// ألعاب زيادة تجيك معها (ما عندك).
    pub extra: Vec<String>,
}

/// حزمة فيها اللعبة، كما يرجعها Steam في خيارات الشراء.
#[derive(Clone, Debug, PartialEq)]
pub struct BundleOption {
    pub bundle_id: u64,
    pub name: String,
    pub pct: u32,
    /// «لازم تشتريها كاملة»: ما ينشال منها اللي عندك.
    pub as_set: bool,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// من رد `GetItems` (مع `include_all_purchase_options`): حزم كل لعبة. دالة صافية.
pub fn parse_options(body: &str) -> BTreeMap<String, Vec<BundleOption>> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let Some(items) = value.pointer("/response/store_items").and_then(|i| i.as_array()) else { return BTreeMap::new() };
    items
        .iter()
        .filter_map(|i| {
            let id = i.get("appid")?.as_u64()?.to_string();
            let options: Vec<BundleOption> = i
                .get("purchase_options")?
                .as_array()?
                .iter()
                .filter_map(|o| {
                    Some(BundleOption {
                        bundle_id: o.get("bundleid")?.as_u64()?,
                        name: o.get("purchase_option_name").and_then(|n| n.as_str()).unwrap_or_default().to_string(),
                        pct: o.get("bundle_discount_pct").and_then(|p| p.as_u64()).unwrap_or(0) as u32,
                        as_set: o.get("must_purchase_as_set").and_then(|m| m.as_bool()).unwrap_or(false),
                    })
                })
                .collect();
            (!options.is_empty()).then_some((id, options))
        })
        .collect()
}

/// من رد `GetItems` على حزم: ألعاب كل حزمة. دالة صافية.
pub fn parse_contents(body: &str) -> BTreeMap<u64, Vec<String>> {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let Some(items) = value.pointer("/response/store_items").and_then(|i| i.as_array()) else { return BTreeMap::new() };
    items
        .iter()
        .filter_map(|i| {
            let id = i.get("id")?.as_u64()?;
            let apps: Vec<String> = i.get("included_appids")?.as_array()?.iter().filter_map(|a| a.as_u64().map(|n| n.to_string())).collect();
            (!apps.is_empty()).then_some((id, apps))
        })
        .collect()
}

/// سعرك للحزمة: (اللعبة + اللي ما عندك) × (100 − التخفيض)%. دالة صافية.
pub fn complete_price(alone: u64, others: &[u64], pct: u32) -> u64 {
    let before: u64 = alone + others.iter().sum::<u64>();
    (before * (100 - pct.min(100)) as u64 + 50) / 100
}

/// السعر بعملته (مثل «387₴» أو «$12.99»). دالة صافية.
pub fn money(cents: u64, currency: &str) -> String {
    let n = if cents.is_multiple_of(100) { (cents / 100).to_string() } else { format!("{}.{:02}", cents / 100, cents % 100) };
    match currency {
        "UAH" => format!("{n}₴"),
        "USD" => format!("${n}"),
        "EUR" => format!("{n}€"),
        "GBP" => format!("£{n}"),
        "KZT" => format!("{n}₸"),
        "INR" => format!("₹{n}"),
        "BRL" => format!("R$ {n}"),
        "SAR" => format!("{n} SR"),
        "CNY" => format!("¥{n}"),
        "RUB" => format!("{n} ₽"),
        other => format!("{n} {other}"),
    }
}

/// أفضل حزمة للعبة لحساب واحد: (الحزمة، سعرك، ألعاب الحزمة اللي عندك، الزيادة اللي تجيك).
/// `prices`: سعر كل لعبة في نفس الدولة (اللي ما لها سعر ما تنباع، فالحزمة تنشال). دالة صافية.
pub fn best_for(
    game: &str,
    alone: u64,
    options: &[BundleOption],
    contents: &BTreeMap<u64, Vec<String>>,
    owned: &BTreeSet<String>,
    prices: &BTreeMap<String, u64>,
) -> Option<(BundleOption, u64, Vec<String>, Vec<String>)> {
    let mut best: Option<(BundleOption, u64, Vec<String>, Vec<String>)> = None;
    for o in options.iter().filter(|o| !o.as_set && o.pct > 0) {
        let Some(apps) = contents.get(&o.bundle_id) else { continue };
        if !apps.iter().any(|a| a == game) {
            continue;
        }
        let others: Vec<&String> = apps.iter().filter(|a| *a != game).collect();
        let mine: Vec<String> = others.iter().filter(|a| owned.contains(**a)).map(|a| a.to_string()).collect();
        if mine.is_empty() {
            continue;
        }
        let rest: Vec<String> = others.iter().filter(|a| !owned.contains(**a)).map(|a| a.to_string()).collect();
        let Some(rest_cents) = rest.iter().map(|a| prices.get(a).copied()).collect::<Option<Vec<u64>>>() else { continue };
        let yours = complete_price(alone, &rest_cents, o.pct);
        if yours >= alone {
            continue;
        }
        let better = best.as_ref().is_none_or(|(_, p, _, r)| yours < *p || (yours == *p && rest.len() < r.len()));
        if better {
            best = Some((o.clone(), yours, mine, rest));
        }
    }
    best
}

/// ألعاب كل حساب اللي يملكها فعلاً، من صفحة Steam بعد ما سجّلت دخولك (`have=1,2,3`).
const OWNED_WEB: &str = "steam-owned-web.json";

/// من نتيجة صفحة Steam (`account=..&have=1,2,3`): (الحساب، ألعابه). دالة صافية.
pub fn parse_owned(query: &str) -> Option<(u32, Vec<String>)> {
    let mut account = 0u32;
    let mut have = Vec::new();
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "account" => account = value.parse().unwrap_or(0),
            "have" => {
                have = value.replace("%2C", ",").replace("%2c", ",").split(',').filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit())).map(String::from).collect()
            }
            _ => {}
        }
    }
    (account > 0 && !have.is_empty()).then_some((account, have))
}

/// يحفظ ألعاب الحساب من نتيجة صفحة Steam (لو فيها).
pub fn remember_owned(query: &str) {
    let Some((account, have)) = parse_owned(query) else { return };
    let mut all: BTreeMap<String, Vec<String>> = util::read_json(OWNED_WEB).unwrap_or_default();
    if all.get(&account.to_string()) != Some(&have) {
        all.insert(account.to_string(), have);
        let _ = util::write_json(OWNED_WEB, &all);
    }
}

/// كل أرقام ألعاب Steam المملوكة فعلاً عبر كل الحسابات المسجّلة دخولها في البرنامج (من `rgOwnedApps`).
pub fn all_web_owned() -> BTreeSet<String> {
    let all: BTreeMap<String, Vec<String>> = util::read_json(OWNED_WEB).unwrap_or_default();
    all.into_values().flatten().collect()
}

/// اللي يملكه كل حساب. الأدق أول: صفحة Steam بعد ما سجّلت دخولك، وبعدها قائمته الرسمية (لو تنقرا)،
/// وآخر شي ملفات Steam على الجهاز (ممكن فيها ألعاب مشاركة عائلية، وهذي Steam ما يحسبها في الحزم).
fn owned_by(accounts: &[u32]) -> BTreeMap<u32, BTreeSet<String>> {
    let root = crate::steam::steam_root();
    let lists = crate::steam_api::cached();
    let web: BTreeMap<String, Vec<String>> = util::read_json(OWNED_WEB).unwrap_or_default();
    accounts
        .iter()
        .filter_map(|a| {
            let set: BTreeSet<String> = if let Some(have) = web.get(&a.to_string()) {
                have.iter().cloned().collect()
            } else if let Some(list) = lists.get(a).filter(|l| l.readable && !l.games.is_empty()) {
                list.games.keys().cloned().collect()
            } else {
                root.as_ref().map(|r| crate::steam_owned::library_ids(r, *a)).unwrap_or_default().into_iter().collect()
            };
            (!set.is_empty()).then_some((*a, set))
        })
        .collect()
}

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    at: u64,
    apps: Vec<String>,
}

/// ألعاب كل حزمة (المحفوظة، والناقصة من Steam).
fn contents(http: &dyn Http, ids: &BTreeSet<u64>) -> BTreeMap<u64, Vec<String>> {
    let mut saved: BTreeMap<String, Saved> = util::read_json(CONTENTS).unwrap_or_default();
    let t = now();
    let need: Vec<u64> = ids.iter().copied().filter(|id| saved.get(&id.to_string()).is_none_or(|s| t.saturating_sub(s.at) > CONTENTS_AGE)).collect();
    for chunk in need.chunks(40) {
        let list: Vec<String> = chunk.iter().map(|id| format!("{{\"bundleid\":{id}}}")).collect();
        let input = format!("{{\"ids\":[{}],\"context\":{{\"language\":\"english\",\"country_code\":\"SA\"}},\"data_request\":{{}}}}", list.join(","));
        if let Ok(body) = http.get(&format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}", encode(&input)), &[AGENT]) {
            for (id, apps) in parse_contents(&body) {
                saved.insert(id.to_string(), Saved { at: t, apps });
            }
        }
    }
    if !need.is_empty() {
        let _ = util::write_json(CONTENTS, &saved);
    }
    ids.iter().filter_map(|id| Some((*id, saved.get(&id.to_string())?.apps.clone()))).collect()
}

/// أسعار ألعاب في دولة: رقم اللعبة -> (اسمها، سعرها بأصغر وحدة). المجانية 0، واللي ما تنباع ما تطلع.
fn prices_in(http: &dyn Http, ids: &[String], country: &str) -> BTreeMap<String, (String, Option<u64>)> {
    let mut out = BTreeMap::new();
    for chunk in ids.chunks(40) {
        let list: Vec<String> = chunk.iter().map(|id| format!("{{\"appid\":{id}}}")).collect();
        let input = format!("{{\"ids\":[{}],\"context\":{{\"language\":\"english\",\"country_code\":\"{country}\"}},\"data_request\":{{}}}}", list.join(","));
        if let Ok(body) = http.get(&format!("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}", encode(&input)), &[AGENT]) {
            for (id, (name, price)) in parse_items(&body) {
                let cents = price.map(|p| if p.free { 0 } else { p.cents });
                out.insert(id, (name, cents));
            }
        }
    }
    out
}

/// الحسابات اللي يهمها سعر اللعبة: اللي هي في قائمة رغباتهم (أو كلهم لو أضفتها بنفسك)، وما عندهم اللعبة.
fn accounts_for<'a>(item: &WishItem, accounts: &'a [(u32, String)], owned: &BTreeMap<u32, BTreeSet<String>>) -> Vec<&'a (u32, String)> {
    let named: Vec<&(u32, String)> = accounts.iter().filter(|(_, n)| item.from.iter().any(|f| f.trim().eq_ignore_ascii_case(n.trim()))).collect();
    let pool = if named.is_empty() || item.from.iter().any(|f| f == "mesh") { accounts.iter().collect() } else { named };
    pool.into_iter().filter(|(a, _)| owned.get(a).is_some_and(|set| !set.contains(&item.app_id))).collect()
}

/// أفضل حزمة لكل لعبة في كل دولة. `options`: الدولة -> اللعبة -> حزمها (من نفس طلب الأسعار).
/// `accounts`: (رقم الحساب، اسمه كما يطلع في «منين جت»).
pub fn find(
    http: &dyn Http,
    items: &[WishItem],
    options: &BTreeMap<String, BTreeMap<String, Vec<BundleOption>>>,
    accounts: &[(u32, String)],
    rates: &BTreeMap<String, f64>,
) -> BTreeMap<String, Vec<BundleDeal>> {
    let wanted: BTreeSet<u64> = options.values().flat_map(|m| m.values().flatten()).filter(|o| !o.as_set && o.pct > 0).map(|o| o.bundle_id).collect();
    if wanted.is_empty() {
        return BTreeMap::new();
    }
    let owned = owned_by(&accounts.iter().map(|(a, _)| *a).collect::<Vec<_>>());
    if owned.is_empty() {
        return BTreeMap::new();
    }
    let contents = contents(http, &wanted);
    let priced = |i: &&WishItem| i.coming.is_none() && i.steam.as_ref().is_some_and(|s| !s.free);
    // الألعاب اللي نحتاج أسعارها: ألعاب الحزم اللي عندك منها شي.
    let mut need: BTreeSet<String> = BTreeSet::new();
    for item in items.iter().filter(priced) {
        let accs = accounts_for(item, accounts, &owned);
        for per_app in options.values() {
            for o in per_app.get(&item.app_id).into_iter().flatten() {
                let Some(apps) = contents.get(&o.bundle_id) else { continue };
                if accs.iter().any(|(a, _)| apps.iter().any(|x| x != &item.app_id && owned[a].contains(x))) {
                    need.extend(apps.iter().cloned());
                }
            }
        }
    }
    if need.is_empty() {
        return BTreeMap::new();
    }
    let need: Vec<String> = need.into_iter().collect();
    let mut out: BTreeMap<String, Vec<BundleDeal>> = BTreeMap::new();
    for (country, per_app) in options {
        let currency = REGIONS.iter().find(|(c, _)| c == country).map(|(_, cur)| *cur).unwrap_or("SAR");
        let info = prices_in(http, &need, country);
        let prices: BTreeMap<String, u64> = info.iter().filter_map(|(id, (_, c))| Some((id.clone(), (*c)?))).collect();
        let name_of = |id: &String| info.get(id).map(|(n, _)| n.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
        for item in items.iter().filter(priced) {
            let Some(opts) = per_app.get(&item.app_id) else { continue };
            let Some(&alone) = prices.get(&item.app_id).filter(|c| **c > 0) else { continue };
            let mut best: Option<BundleDeal> = None;
            let mut best_cents = u64::MAX;
            for (account, account_name) in accounts_for(item, accounts, &owned) {
                let Some((o, yours, mine, rest)) = best_for(&item.app_id, alone, opts, &contents, &owned[account], &prices) else { continue };
                if yours < best_cents {
                    best_cents = yours;
                    best = Some(BundleDeal {
                        bundle_id: o.bundle_id,
                        name: o.name.clone(),
                        country: country.clone(),
                        price: money(yours, currency),
                        sar: to_sar(yours, currency, rates).map(|s| (s * 100.0).round() / 100.0),
                        alone: money(alone, currency),
                        discount: o.pct,
                        account: *account,
                        account_name: account_name.clone(),
                        owned: mine.iter().map(name_of).collect(),
                        extra: rest.iter().map(name_of).collect(),
                    });
                }
            }
            if let Some(deal) = best {
                out.entry(item.app_id.clone()).or_default().push(deal);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_bundles_of_a_game() {
        let body = r#"{"response":{"store_items":[{"appid":2881370,"purchase_options":[
            {"packageid":1,"purchase_option_name":"Alone","final_price_in_cents":"43000"},
            {"bundleid":78737,"purchase_option_name":"Thank You, I'm Not A Human","bundle_discount_pct":10,"must_purchase_as_set":false},
            {"bundleid":5,"purchase_option_name":"Set","bundle_discount_pct":20,"must_purchase_as_set":true}]}]}}"#;
        let o = parse_options(body);
        assert_eq!(o["2881370"].len(), 2);
        assert_eq!(o["2881370"][0], BundleOption { bundle_id: 78737, name: "Thank You, I'm Not A Human".into(), pct: 10, as_set: false });
        assert!(o["2881370"][1].as_set);
        let c = parse_contents(r#"{"response":{"store_items":[{"item_type":2,"id":78737,"included_appids":[2881370,3180070]}]}}"#);
        assert_eq!(c[&78737], vec!["2881370".to_string(), "3180070".to_string()]);
    }

    #[test]
    fn reads_owned_games_from_the_steam_page() {
        assert_eq!(parse_owned("account=7&owned=2&ids=1&have=10,20"), Some((7, vec!["10".into(), "20".into()])));
        assert_eq!(parse_owned("account=7&owned=2&ids=1&have=10%2C20"), Some((7, vec!["10".into(), "20".into()])));
        assert_eq!(parse_owned("account=7&owned=0&ids=1&have="), None);
        assert_eq!(parse_owned("account=7&owned=0&ids=1"), None);
    }

    #[test]
    fn prices_the_rest_of_a_bundle_you_half_own() {
        // مثالك: اللعبة 430₴، وعندك الثانية في الحزمة، وتخفيض الحزمة 10% → 387₴.
        assert_eq!(complete_price(43000, &[], 10), 38700);
        assert_eq!(money(38700, "UAH"), "387₴");
        assert_eq!(money(1299, "USD"), "$12.99");
        let options = vec![
            BundleOption { bundle_id: 1, name: "Not A Human".into(), pct: 10, as_set: false },
            BundleOption { bundle_id: 2, name: "Not Tonight".into(), pct: 10, as_set: false },
            BundleOption { bundle_id: 3, name: "As set".into(), pct: 50, as_set: true },
        ];
        let contents: BTreeMap<u64, Vec<String>> = [(1, vec!["g".into(), "human".into()]), (2, vec!["g".into(), "tonight".into()]), (3, vec!["g".into(), "human".into()])].into();
        let prices: BTreeMap<String, u64> = [("g".into(), 43000), ("human".into(), 32500), ("tonight".into(), 27900)].into();
        let owned: BTreeSet<String> = ["human".to_string()].into();
        let (o, yours, mine, rest) = best_for("g", 43000, &options, &contents, &owned, &prices).unwrap();
        assert_eq!((o.bundle_id, yours), (1, 38700));
        assert_eq!(mine, vec!["human".to_string()]);
        assert!(rest.is_empty());
        // ما عندك شي من الحزم: ما فيه عرض.
        assert!(best_for("g", 43000, &options, &contents, &BTreeSet::new(), &prices).is_none());
        // الحزمة تطلع أغلى من اللعبة لحالها (فيها لعبة ما عندك): ما تنعرض.
        let big: BTreeMap<u64, Vec<String>> = [(1, vec!["g".into(), "human".into(), "tonight".into()])].into();
        assert!(best_for("g", 43000, &options[..1], &big, &owned, &prices).is_none());
    }
}
