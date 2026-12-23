//! يخلي Cargo يعيد البناء لما يتغير أي ملف في `presets/`، لأن الملفات مدموجة في البرنامج
//! بـ `include_dir!` وهو ما يلاحظ الملفات الجديدة لحاله.

fn main() {
    println!("cargo:rerun-if-changed=../../presets");
    println!("cargo:rerun-if-changed=../../data");
}
