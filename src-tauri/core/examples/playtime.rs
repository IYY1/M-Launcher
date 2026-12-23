//! قراءة بس: أكثر الألعاب لعباً من ملفات Steam لكل الحسابات المختارة.
fn main() {
    let mut all: Vec<(String, u64)> = mesh_launcher_core::playtime::steam_all().into_iter().collect();
    all.sort_by_key(|a| std::cmp::Reverse(a.1));
    println!("{} games with playtime", all.len());
    for (id, m) in all.iter().take(6) {
        println!("{id}: {:.1} h", *m as f64 / 60.0);
    }
}
