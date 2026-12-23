//! تجربة حقيقية: يقيس برنامج شغال الحين بـ PresentMon (افتراضياً claude.exe) لعشر ثواني.
//! `cargo run -p mesh-launcher-core --example measure -- claude.exe`
use mesh_launcher_core::measure;
fn main() {
    let exe = std::env::args().nth(1).unwrap_or_else(|| "claude.exe".into());
    let pm = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\..\tools\presentmon\PresentMon-2.6.0-x64.exe");
    let pm = pm.as_path();
    let out = std::env::temp_dir().join("mesh-measure-example.csv");
    match measure::capture(pm, &exe, None, 10, &out) {
        Ok(()) => println!("{:?}", measure::analyze_file(&out, &exe, 240, "now")),
        Err(e) => println!("ERR {e}"),
    }
}
