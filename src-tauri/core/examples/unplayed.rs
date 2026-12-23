//! قراءة بس: الألعاب اللي برا المتاجر ومن وين لقيناها، وكم ياخذ الفحص.
//! `cargo run -p mesh-launcher-core --example unplayed`
use mesh_launcher_core::folders;
use std::time::Instant;

fn main() {
    let start = Instant::now();
    let games = folders::detect(&[]);
    println!("{} games in {:.2?}", games.len(), start.elapsed());
    for g in &games {
        if !g.platform_id.to_lowercase().contains("steamapps") {
            println!("{:35} {}", g.name, g.platform_id);
        }
    }
    let mut seen = folders::Seen::new();
    folders::changed(&mut seen);
    let start = Instant::now();
    let changed = folders::changed(&mut seen);
    println!("folder check: {} folders, changed={changed}, {:.2?}", seen.len(), start.elapsed());
}
