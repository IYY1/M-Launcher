//! قراءة بس: خطة التطبيق التلقائي للعبة بالاسم. `-- "marvel" [quality|performance]`
use mesh_launcher_core::{apply, library};
fn main() {
    let name = std::env::args().nth(1).unwrap_or_default().to_lowercase();
    let mode = std::env::args().nth(2).unwrap_or_else(|| "quality".into());
    for g in library::cached().iter().filter(|g| g.installed && g.name.to_lowercase().contains(&name)) {
        let p = apply::plan(g, &mode, 240);
        println!("{} [{mode}] | note: {}", g.name, p.note);
        for c in &p.changes {
            println!("   {} ({}): {} -> {}", c.label, c.key, c.from, c.to);
        }
    }
}
