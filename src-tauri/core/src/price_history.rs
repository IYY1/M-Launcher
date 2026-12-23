//! سجل أسعار ألعاب قائمة الرغبات: نقطة لكل يوم (آخر سعر شفناه في اليوم)، بالريال.
//! ما فيه مصدر مجاني بدون مفتاح يعطي أسعار قديمة، فالسجل يبدأ من أول ما البرنامج يتابع اللعبة.

use crate::util;
use crate::wishlist::{best_deal, usd_to_sar, WishItem};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FILE: &str = "price-history.json";
/// كم نقطة نخلي لكل لعبة (أكثر من سنة).
const MAX_POINTS: usize = 400;
#[cfg(test)]
const DAY: u64 = 24 * 3600;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PricePoint {
    /// بداية اليوم (ثواني).
    pub day: u64,
    /// سعر Steam بالريال في كل دولة تتابعها (SA، UA...).
    pub steam: BTreeMap<String, f64>,
    /// أرخص متجر من المتاجر اللي اخترتها، بالريال.
    pub store: Option<f64>,
}

fn round(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// أسعار اللعبة الحين كنقطة (بدون اليوم). None لو ما فيه ولا سعر. دالة صافية.
pub fn point_of(item: &WishItem, stores: &[String], rates: &BTreeMap<String, f64>) -> Option<PricePoint> {
    if item.coming.is_some() {
        return None;
    }
    let mut steam: BTreeMap<String, f64> = item.regions.iter().filter_map(|r| Some((r.country.clone(), round(r.sar?)))).collect();
    if let Some(s) = &item.steam {
        if s.free {
            steam.insert("SA".into(), 0.0);
        } else if s.cents > 0 {
            steam.entry("SA".into()).or_insert(round(s.cents as f64 / 100.0));
        }
    }
    let store = best_deal(item, stores).and_then(|d| usd_to_sar(d.price, rates)).map(round);
    (!steam.is_empty() || store.is_some()).then_some(PricePoint { day: 0, steam, store })
}

/// يضيف أسعار اليوم للسجل: لو فيه نقطة لنفس اليوم تتبدّل. دالة صافية.
pub fn add(
    mut history: BTreeMap<String, Vec<PricePoint>>,
    items: &[WishItem],
    stores: &[String],
    rates: &BTreeMap<String, f64>,
    at: u64,
    offset: i64,
) -> BTreeMap<String, Vec<PricePoint>> {
    // اليوم بتوقيت الجهاز (مو غرينتش)
    let day = crate::util::day_start(at, offset);
    for item in items {
        let Some(mut p) = point_of(item, stores, rates) else { continue };
        p.day = day;
        let list = history.entry(item.app_id.clone()).or_default();
        if list.last().is_some_and(|l| l.day == day) {
            list.pop();
        }
        list.push(p);
        if list.len() > MAX_POINTS {
            let extra = list.len() - MAX_POINTS;
            list.drain(..extra);
        }
    }
    history
}

/// يسجّل أسعار اليوم.
pub fn record(items: &[WishItem], stores: &[String], rates: &BTreeMap<String, f64>, at: u64) {
    let history = add(util::read_json(FILE).unwrap_or_default(), items, stores, rates, at, util::local_offset());
    let _ = util::write_json(FILE, &history);
}

/// سجل لعبة وحدة، الأقدم أول.
pub fn of(app_id: &str) -> Vec<PricePoint> {
    let mut all: BTreeMap<String, Vec<PricePoint>> = util::read_json(FILE).unwrap_or_default();
    all.remove(app_id).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wishlist::{Deal, RegionPrice, SteamPrice};

    #[test]
    fn keeps_one_point_a_day() {
        let rates: BTreeMap<String, f64> = [("USD".to_string(), 0.25)].into();
        let stores = vec!["15".to_string()];
        let item = |sa: u64, ua: f64| WishItem {
            app_id: "1".into(),
            steam: Some(SteamPrice { cents: sa, ..Default::default() }),
            regions: vec![RegionPrice { country: "UA".into(), currency: "UAH".into(), price: "x".into(), discount: 0, sar: Some(ua), ends: None }],
            deals: vec![Deal { store_id: "15".into(), price: 10.0, normal: 20.0, savings: 50.0, deal_id: "d".into() }],
            ..Default::default()
        };
        let h = add(BTreeMap::new(), &[item(10000, 60.0)], &stores, &rates, 5 * DAY + 100, 0);
        let h = add(h, &[item(9000, 55.0)], &stores, &rates, 5 * DAY + 5000, 0);
        assert_eq!(h["1"].len(), 1, "same day replaces");
        assert_eq!(h["1"][0].steam["SA"], 90.0);
        assert_eq!(h["1"][0].steam["UA"], 55.0);
        assert_eq!(h["1"][0].store, Some(40.0));
        let h = add(h, &[item(8000, 50.0)], &stores, &rates, 6 * DAY + 10, 0);
        assert_eq!(h["1"].len(), 2);
        assert_eq!(h["1"][1].day, 6 * DAY);
        // اللي ما نزلت ما تنسجل
        let coming = WishItem { app_id: "2".into(), coming: Some(Default::default()), ..item(100, 1.0) };
        assert!(!add(BTreeMap::new(), &[coming], &stores, &rates, DAY, 0).contains_key("2"));
    }
}
