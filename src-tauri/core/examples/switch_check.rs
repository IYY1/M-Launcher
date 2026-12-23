//! قراءة بس: وين السويتشر، ومين صاحب Dead Island 2، وهل سجل Steam فيه فشل تشغيلها الصبح. ما يبدّل شي.
use mesh_launcher_core::{account_switch, steam, steam_owned};
fn main() {
    println!("local accounts: {:?}", account_switch::local_accounts());
    let root = steam::steam_root().unwrap();
    println!("active account: {:?}", steam_owned::active_account(&root));
    for lib in steam::libraries(&root) {
        if let Ok(t) = std::fs::read_to_string(lib.join("steamapps").join("appmanifest_934700.acf")) {
            let owner = account_switch::last_owner(&t);
            let name = steam_owned::switcher_accounts().into_iter().find(|(id, _)| Some(*id) == owner);
            println!("Dead Island 2 owner: {owner:?} -> switcher: {name:?}");
        }
    }
    let log = std::fs::read_to_string(root.join("logs").join("console_log.txt")).unwrap_or_default();
    println!("failed launch in log: {}", account_switch::launch_failed(&log, "934700"));
}
