//! يشغل الفهم التلقائي على كل ألعاب المكتبة كأنها ما لها ملفات، عشان نقارن تخمينه باللي نعرفه.
//! `cargo run -p mesh-launcher-core --example auto`

use mesh_launcher_core::{auto_preset, hardware, library};
use std::path::Path;
use std::time::Instant;

fn main() {
    let hw = hardware::detect();
    for game in library::collect(None) {
        let Some(dir) = game.install_path.as_deref() else { continue };
        let start = Instant::now();
        let s = auto_preset::scan(Path::new(dir));
        println!(
            "{:40} {:16} {:>5.0}GB {:?} dlss={} fg={} fsr={} xess={} {}ms",
            game.name,
            s.engine.unwrap_or("?"),
            s.size_gb,
            auto_preset::weight(&s),
            s.dlss as u8,
            s.frame_gen as u8,
            s.fsr as u8,
            s.xess as u8,
            start.elapsed().as_millis()
        );
    }
    let _ = hw;
}
