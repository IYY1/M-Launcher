//! قراءة بس: حسابات Steam على هالجهاز، وكم لعبة مختلفة في كل حسابات السويتشر مع بعض.
use mesh_launcher_core::{steam, steam_owned};
fn main() {
    let root = steam::steam_root().expect("steam");
    let switcher = steam_owned::switcher_accounts();
    let mut all: Vec<String> = switcher.iter().flat_map(|(id, _)| steam_owned::library_ids(&root, *id)).collect();
    all.sort();
    all.dedup();
    println!("{} switcher accounts, {} unique games", switcher.len(), all.len());
}
