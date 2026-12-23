//! قراءة بس: كم مجلد متجر نراقب على هالجهاز. `cargo run -p mesh-launcher-core --example live`
fn main() {
    let (tx, _rx) = std::sync::mpsc::channel();
    println!("watching {} store folders", mesh_launcher_core::live::start(tx));
}
