//! يطبع ألعاب Epic اللي يلقاها البرنامج (المثبتة، وكم لعبة في مكتبتك). قراءة بس.
//! `cargo run -p mesh-launcher-core --example epic_check`
fn main() {
    let installed = mesh_launcher_core::epic::detect();
    for g in &installed {
        println!("installed: {} | {} | cover: {}", g.name, g.id, g.cover_path.is_some());
    }
    let ids: Vec<String> = installed.iter().map(|g| g.platform_id.clone()).collect();
    let owned = mesh_launcher_core::epic::not_installed(&ids);
    let with_cover = owned.iter().filter(|g| g.cover_path.is_some()).count();
    println!("library (not installed): {} games, {} with cover", owned.len(), with_cover);
}
