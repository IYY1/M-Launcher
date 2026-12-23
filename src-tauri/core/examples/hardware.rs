//! يطبع مواصفات الجهاز وفئته، وأي ألعاب في المكتبة عندها إعدادات مقترحة وبأي أوضاع.
//! `cargo run -p mesh-launcher-core --example hardware`

use mesh_launcher_core::{hardware, library, presets};

fn main() {
    let hw = hardware::detect();
    let tier = presets::tier_for(&hw);
    println!("{hw:#?}");
    println!("tier: {tier}");

    let games = library::collect(None);
    let mut covered = 0;
    for game in &games {
        match presets::for_game(game, &tier) {
            Some(preset) => {
                covered += 1;
                let profiles: Vec<String> = preset
                    .profiles
                    .iter()
                    .map(|p| format!("{}({})", p.id, p.settings.len()))
                    .collect();
                println!("{:42} {}", game.name, profiles.join(" "));
            }
            None => println!("{:42} -- no presets", game.name),
        }
    }
    println!("--- {covered} of {} games have presets", games.len());
}
