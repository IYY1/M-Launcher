//! يحلل ملف CSV محفوظ من PresentMon:
//! `cargo run -p mesh-launcher-core --example analyze -- file.csv game.exe`
use mesh_launcher_core::measure;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let session = measure::analyze_file(std::path::Path::new(&args[1]), &args[2], 240, "now");
    println!("{session:#?}");
}
