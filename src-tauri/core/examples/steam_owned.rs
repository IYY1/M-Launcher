//! قراءة بس: الحساب الداخل وكم لعبة في مكتبته، واسم أول لعبتين من المتجر (بدون حفظ).
use mesh_launcher_core::{igdb::{Http, Net}, steam, steam_owned};
fn main() {
    let root = steam::steam_root().expect("steam");
    let account = steam_owned::active_account(&root);
    let ids = account.map(|a| steam_owned::library_ids(&root, a)).unwrap_or_default();
    println!("account {account:?}, {} library entries", ids.len());
    for id in ids.iter().take(2) {
        let url = format!("https://store.steampowered.com/api/appdetails?appids={id}&filters=basic&l=english");
        let info = Net.get(&url, &[]).ok().and_then(|b| steam_owned::parse_details(&b, id));
        println!("{id}: {info:?}");
    }
}
