//! تجربة القياس في الذاكرة (بدون ملفات) على عملية شغالة: `-- claude.exe 15 [pid]`
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
fn main() {
    let exe = std::env::args().nth(1).unwrap_or_else(|| "claude.exe".into());
    let secs: u32 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(15);
    let mut sys = System::new().unwrap();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory());
    let given: Option<u32> = std::env::args().nth(3).and_then(|s| s.parse().ok());
    let pid = given.unwrap_or_else(|| sys.processes().iter().filter(|(_, p)| p.name().eq_ignore_ascii_case(&exe)).max_by_key(|(_, p)| p.memory()).map(|(pid, _)| pid.as_u32()).expect("process"));
    println!("{:?}", mesh_launcher_core::measure::measure_for(&exe, pid, secs, 240));
}
