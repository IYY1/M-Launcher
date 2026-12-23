//! يجيب معلومات PCGamingWiki الحقيقية لكل ألعاب المكتبة ويطبعها. يكتب الكاش في مجلد مؤقت، مو في بيانات البرنامج.
//! `cargo run -p mesh-launcher-core --example pcgw`

use mesh_launcher_core::{igdb::Net, library, pcgw};
use std::time::Instant;

fn main() {
    let games = library::collect(None);
    let temp = std::env::temp_dir().join("mesh-pcgw-example");
    // SAFETY: قبل أي خيوط ثانية.
    unsafe { std::env::set_var("APPDATA", &temp) };
    let refs: Vec<_> = games.iter().collect();
    let start = Instant::now();
    let asked = pcgw::refresh(&Net, &refs);
    println!("asked: {asked:?} in {:.1?}", start.elapsed());
    let mut found = 0;
    for g in &games {
        match pcgw::cached(&g.id) {
            Some(f) => {
                found += 1;
                println!("{:34} | {:20} | up={:?} fg={} rt={:?} cap={:?} | cfg={} | issues={:?}", g.name, f.engine.unwrap_or_default(), f.upscaling, f.frame_gen, f.ray_tracing, f.frame_cap, f.config_path.is_some(), f.issues);
            }
            None => println!("{:34} | -- no page", g.name),
        }
    }
    println!("--- {found} of {} have a page", games.len());
}
