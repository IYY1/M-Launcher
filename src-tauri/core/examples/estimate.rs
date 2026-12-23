//! يحسب التوقع من متطلبات Steam لكل ألعاب المكتبة ويقارنه بأرقام الفهم. الكاش في مجلد مؤقت.
//! `cargo run -p mesh-launcher-core --example estimate`
use mesh_launcher_core::{estimate, hardware, igdb::Net, library, presets};
fn main() {
    let hw = hardware::detect();
    let tier = presets::tier_for(&hw);
    // نقرا قياسات الجهاز الحقيقية بس، وكل الكاش يروح للمجلد المؤقت.
    let real = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("MESH-Launcher");
    let temp = std::env::temp_dir().join("mesh-estimate-example");
    let _ = std::fs::create_dir_all(temp.join("MESH-Launcher"));
    let _ = std::fs::copy(real.join("measurements.json"), temp.join("MESH-Launcher").join("measurements.json"));
    unsafe { std::env::set_var("APPDATA", &temp) };
    let games = library::collect(None);
    let cal = estimate::learned(&Net, &games, &hw.gpu, hw.height);
    println!("calibration {cal:?}");
    for g in games.iter().filter(|g| g.platform == "steam") {
        let known = presets::for_game(g, &tier).and_then(|p| p.profiles.into_iter().next()).map(|p| format!("{} [{}]", p.fps.unwrap_or_default(), p.confidence.unwrap_or_default())).unwrap_or_default();
        match estimate::for_steam_game(&Net, &g.platform_id, &hw.gpu, cal) {
            Ok(Some(e)) => println!("{:30} est1440={:?} vs {:24} | {}", g.name.chars().take(30).collect::<String>(), e.fps1440, e.matched_gpu.replace("NVIDIA GeForce ", ""), known.chars().take(60).collect::<String>()),
            Ok(None) => println!("{:30} -- no estimate", g.name.chars().take(30).collect::<String>()),
            Err(e) => println!("{:30} ERR {e}", g.name),
        }
    }
}
