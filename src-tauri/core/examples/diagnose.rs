//! يشغل فحص «ليش لعبتي تقطّع؟» على لعبة من المكتبة ويطبع النتيجة. ما يفتح نوافذ ولا يغير شي.
//! `cargo run -p mesh-launcher-core --example diagnose -- "Marvel Rivals"`

use mesh_launcher_core::{diagnose, hardware, library, presets};

fn main() {
    let wanted = std::env::args().nth(1).unwrap_or_else(|| "Cyberpunk 2077".into());
    let games = library::collect(None);
    let Some(game) = games.iter().find(|g| g.name.eq_ignore_ascii_case(&wanted)) else {
        println!("no game named {wanted}");
        return;
    };
    let tier = presets::tier_for(&hardware::detect());
    let optimization = presets::for_game(game, &tier).and_then(|p| p.optimization);
    let report = diagnose::run(game, optimization);
    println!("game: {}  running: {}  took: {} ms", report.game, report.game_running, report.took_ms);
    for f in &report.findings {
        println!("[{}] {}", f.level, f.title);
    }
    println!("--- ok:");
    for line in &report.checked {
        println!("  {line}");
    }
}
