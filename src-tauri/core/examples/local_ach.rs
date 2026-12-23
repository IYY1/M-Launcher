//! يجرب قارئ إنجازات الملفات: الأسماء من Steam على الجهاز + إنجاز مفتوح وهمي. ما يكتب أي ملف.
//! `cargo run -p mesh-launcher-core --features local-ach --example local_ach -- <رقم اللعبة>`

use mesh_launcher_core::{achievements, local_ach};

fn main() {
    let app_id = std::env::args().nth(1).unwrap_or_else(|| "1030300".into());
    let names = achievements::schema_only(&app_id, false);
    println!("names from Steam on this PC: {}", names.len());
    let Some(first) = names.first().map(|a| a.api.clone()) else { return };
    let mut open = local_ach::Unlocked::new();
    open.insert(first.clone(), Some(1_700_000_000));
    open.insert("ACH_NOT_IN_LIST".into(), None);
    let list = local_ach::merge(names, &open);
    let done: Vec<_> = list.iter().filter(|a| a.unlocked).map(|a| format!("{} ({})", a.name, a.api)).collect();
    println!("total {}, unlocked {}: {:?}", list.len(), done.len(), done);
    println!("files on this PC for {app_id}: {:?}", local_ach::marker(&app_id).map(|m| m.0));
}
