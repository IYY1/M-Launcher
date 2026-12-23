//! يفحص مجلد واحد ويطبع الألعاب اللي يلقاها (قراءة بس، ما يكتب شي).
//! `cargo run -p mesh-launcher-core --example detect_folder -- "D:\Games"`
fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    for g in mesh_launcher_core::folders::detect_in(std::path::Path::new(&dir)) {
        println!("{} -> {}", g.name, g.platform_id);
    }
}
