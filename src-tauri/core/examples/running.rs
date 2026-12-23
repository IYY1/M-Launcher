//! يطبع ألعاب المكتبة الشغالة الحين، مثل ما يشوفها المراقب.
use mesh_launcher_core::{library, measure};
fn main() {
    let start = std::time::Instant::now();
    let running = measure::detect_running(&library::collect(None));
    for (g, pid, exe) in &running { println!("{} | pid {pid} | {exe}", g.name); }
    println!("--- {} running, checked in {:?}", running.len(), start.elapsed());
}
