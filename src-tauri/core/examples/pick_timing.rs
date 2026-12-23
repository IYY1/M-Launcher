//! قياس سرعة قائمة الحسابات قبل تشغيل لعبة Steam (قراءة فقط، ما يكتب شي).
//! cargo run --release --example pick_timing -- 2767030
use mesh_launcher_core::{playtime, steam, steam_owned};
use std::time::Instant;
fn main() {
    let app = std::env::args().nth(1).unwrap_or_else(|| "2767030".into());
    let t = Instant::now();
    let root = steam::steam_root().expect("steam");
    let accs = steam_owned::selected_accounts();
    println!("accounts: {} in {:?}", accs.len(), t.elapsed());
    for a in &accs {
        let t1 = Instant::now();
        let p = root.join("userdata").join(a.to_string()).join("config").join("localconfig.vdf");
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        let t2 = Instant::now();
        let m = playtime::steam_minutes(&text).get(&app).copied().unwrap_or(0);
        let name = steam_owned::account_name(*a);
        println!("{a} {:?}: {} KB read {:?} parse {:?} minutes {m} total {:?}", name, text.len() / 1024, t2 - t1, t2.elapsed(), t1.elapsed());
    }
    let t3 = Instant::now();
    let ranks = std::fs::read_to_string(std::path::PathBuf::from(std::env::var("APPDATA").unwrap()).join("MeshRanks").join("data.json")).unwrap_or_default();
    let snap = mesh_launcher_core::ranks::parse_snapshot(&ranks);
    println!("ranks file {} KB, accounts {} in {:?}", ranks.len() / 1024, snap.by_account.len(), t3.elapsed());
    let t4 = Instant::now();
    println!("owner {:?} in {:?}", mesh_launcher_core::account_switch::installed_owner(&app), t4.elapsed());
    println!("TOTAL {:?}", t.elapsed());
    println!("launch state {:?}", steam::launch_state(&app));
}
