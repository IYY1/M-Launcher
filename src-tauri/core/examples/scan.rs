//! يفحص الجهاز ويطبع الألعاب اللي لقاها، بدون ما يفتح أي نافذة.
//! ما يلمس بيانات البرنامج الحقيقية: الأغلفة تنكتب في مجلد مؤقت.
//!
//! `cargo run -p mesh-launcher-core --example scan`          كل المصادر
//! `cargo run -p mesh-launcher-core --example scan -- D:\Games`  الفحص العام لمجلد واحد

use mesh_launcher_core::{folders, library};
use std::path::Path;
use std::time::Instant;

fn main() {
    if let Some(dir) = std::env::args().nth(1) {
        let found = folders::detect_in(Path::new(&dir));
        for g in &found {
            println!("{:40} {}", g.name, g.platform_id);
        }
        println!("--- {} games", found.len());
        return;
    }

    let covers = std::env::temp_dir().join("mesh-launcher-scan-covers");
    let start = Instant::now();
    let games = library::collect(Some(&covers));
    let took = start.elapsed();

    let mut without_cover = 0;
    for g in &games {
        let cover = match g.cover_path.as_deref() {
            Some(c) if c.starts_with("http") => "رابط",
            Some(_) => "محلي",
            None => {
                without_cover += 1;
                "بدون"
            }
        };
        let also: Vec<&str> = g.alternatives.iter().map(|a| a.platform.as_str()).collect();
        println!(
            "{:9} {:5} {:40} {}",
            g.platform,
            cover,
            g.name,
            if also.is_empty() { String::new() } else { format!("+ {}", also.join(", ")) }
        );
    }
    println!("--- {} games, {} without cover, in {:.2?}", games.len(), without_cover, took);
}
