//! يجرب مصادر الأغلفة والتفاصيل الحقيقية لألعاب برا Steam. شبكة بس، ما يكتب ولا ملف.
//! `cargo run -p mesh-launcher-core --example store_covers`
use mesh_launcher_core::{details, igdb::Net, store_meta};

fn main() {
    for name in ["VALORANT", "League of Legends", "World of Warcraft", "Hearthstone", "Overwatch 2", "Minecraft Launcher"] {
        let steam = details::steam_id_by_name(&Net, name);
        let wiki = store_meta::pcgw_details_for(&Net, name, "2026-01-01");
        println!("{name}: steam={steam:?} wiki={:?}", wiki.map(|d| (d.developers, d.genres, d.description.chars().take(60).collect::<String>())));
    }
    for (id, p) in store_meta::fetch_ms_products(&Net, &["9PP5G1F0C2B6".into(), "9PGW18NPBZV5".into()], true) {
        println!("{id}: poster={:?} hero={:?} shots={}", p.poster, p.hero, p.screenshots.len());
    }
}
