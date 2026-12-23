//! «جهاز جديد» (يدوي): شغّله مع APPDATA على مجلد فاضي، مثل:
//!   APPDATA=<مجلد فاضي> cargo test --release --test fresh_profile -- --ignored --nocapture
//! يفحص الألعاب، ويجيب المدد بدون مفاتيح (الخادم في العامة، HowLongToBeat في الخاصة مع --features hltb)،
//! ويقرا كل ملفات أول مرة. `FRESH_LIMIT` = كم لعبة نسأل عن مدتها (الافتراضي الكل).

use mesh_launcher_core::{durations, igdb, library, radar, util, wishlist};
use std::time::Instant;

#[test]
#[ignore]
fn fresh_profile() {
    let dir = util::data_dir().unwrap();
    assert!(!dir.join("library-cache.json").exists(), "APPDATA is not empty: {}", dir.display());

    let t = Instant::now();
    let games = library::scan();
    let steam = games.iter().filter(|g| g.platform == "steam").count();
    println!("scan: {} games ({} Steam, {} Epic) in {:?}", games.len(), steam, games.len() - steam, t.elapsed());
    assert!(!games.is_empty(), "no games found");

    let limit: usize = std::env::var("FRESH_LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(games.len());
    let subset = &games[..limit.min(games.len())];
    let t = Instant::now();
    let batches = std::cell::Cell::new(0);
    let asked = durations::refresh_with(&igdb::Net, None, subset, &|| {
        batches.set(batches.get() + 1);
        println!("  batch {} saved at {:?}", batches.get(), t.elapsed());
    })
    .expect("lengths failed");
    let after = library::reapply_durations();
    let ids: std::collections::HashSet<&str> = subset.iter().map(|g| g.id.as_str()).collect();
    let mine: Vec<_> = after.iter().filter(|g| ids.contains(g.id.as_str())).collect();
    let story = mine.iter().filter(|g| g.time_to_beat.story.is_some()).count();
    let endless = mine.iter().filter(|g| g.time_to_beat.endless).count();
    println!(
        "lengths ({}): asked {asked} in {:?}: {story} with hours, {endless} endless, {} unknown",
        if durations::HAS_HLTB { "HowLongToBeat + server" } else { "server" },
        t.elapsed(),
        mine.len() - story - endless
    );
    for g in mine.iter().take(12) {
        println!("  {:40} {:?}", g.name, (g.time_to_beat.story, g.time_to_beat.endless));
    }

    // باقي ملفات أول مرة: لازم تنقرا بدون أخطاء وهي مو موجودة
    let w = wishlist::cached();
    let r = radar::cached();
    println!("first-run reads ok: wishlist {} items, radar {} picks", w.items.len(), r.picks.len());
    let files: Vec<String> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    println!("files written: {files:?}");
}
