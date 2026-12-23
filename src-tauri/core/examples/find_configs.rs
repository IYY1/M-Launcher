//! قراءة بس: لكل لعبة في المكتبة، وين ملف إعداداتها وكم إعداد رسم فهمنا فيه.
//! `cargo run -p mesh-launcher-core --example find_configs`
use mesh_launcher_core::{apply, library};
fn main() {
    for g in library::cached().iter().filter(|g| g.installed) {
        match apply::find_config(g) {
            Some(p) => println!("{:32} {} ({} settings)", g.name.chars().take(32).collect::<String>(), p.display(), apply::understood(&p)),
            None => println!("{:32} --", g.name.chars().take(32).collect::<String>()),
        }
    }
}
