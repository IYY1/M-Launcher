//! لو البرنامج علّق، الضغط على أيقونته يرجّعه.
//!
//! السبب: بعد إعادة تشغيل الجهاز، النسخة اللي تفتح مع ويندوز ممكن تعلّق (مخفية جنب الساعة). الضغط على
//! الأيقونة يشغّل نسخة ثانية، وهذي تسلّم للأولى وتقفل، والأولى معلّقة، فما يصير شي.
//! - `replace_hung_copy`: قبل ما نبدأ، لو فيه نسخة ثانية من البرنامج وما ترد 3 ثواني، نقفلها ونكمل احنا.
//! - `watchdog` و `phase`: نسجل وين وصل التشغيل، ولو الواجهة الأساسية وقفت 15 ثانية نكتب في سجل
//!   الأخطاء عند أي خطوة، عشان نعرف السبب لو تكرر.

use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;

static PHASE: Mutex<&'static str> = Mutex::new("start");

/// وين وصل التشغيل (يطلع في السجل لو علّق).
pub fn phase(name: &'static str) {
    if let Ok(mut p) = PHASE.lock() {
        *p = name;
    }
}

fn current() -> &'static str {
    PHASE.lock().map(|p| *p).unwrap_or("?")
}

/// كل 30 ثانية يتأكد إن الواجهة الأساسية ترد. لو ما ردت 15 ثانية يكتب في السجل مرة، ومرة ثانية لما ترجع.
pub fn watchdog(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(30));
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        if app.run_on_main_thread(move || {
            let _ = tx.send(());
        })
        .is_err()
        {
            continue;
        }
        if rx.recv_timeout(Duration::from_secs(15)).is_err() {
            mesh_launcher_core::errlog::log("hang", &format!("main thread not responding (last step: {})", current()));
            let started = std::time::Instant::now();
            let _ = rx.recv();
            mesh_launcher_core::errlog::log("hang", &format!("main thread back after {} s", started.elapsed().as_secs() + 15));
        }
    });
}

/// لو فيه نسخة ثانية من البرنامج معلّقة (ما ترد 3 ثواني)، نقفلها عشان هالنسخة تفتح بدالها.
#[cfg(windows)]
pub fn replace_hung_copy() {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(cb: unsafe extern "system" fn(isize, isize) -> i32, param: isize) -> i32;
        fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        fn SendMessageTimeoutW(hwnd: isize, msg: u32, w: usize, l: isize, flags: u32, timeout: u32, result: *mut usize) -> isize;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn QueryFullProcessImageNameW(process: isize, flags: u32, name: *mut u16, size: *mut u32) -> i32;
        fn TerminateProcess(process: isize, code: u32) -> i32;
        fn WaitForSingleObject(handle: isize, ms: u32) -> u32;
        fn CloseHandle(handle: isize) -> i32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const PROCESS_TERMINATE: u32 = 0x0001;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const SMTO_BLOCK_ABORTIFHUNG: u32 = 0x0001 | 0x0002;

    // كل النوافذ وأصحابها
    unsafe extern "system" fn collect(hwnd: isize, param: isize) -> i32 {
        let list = unsafe { &mut *(param as *mut Vec<(isize, u32)>) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        list.push((hwnd, pid));
        1
    }
    let mut windows: Vec<(isize, u32)> = Vec::new();
    unsafe { EnumWindows(collect, &mut windows as *mut _ as isize) };

    let me = std::process::id();
    let my_name = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    let Some(my_name) = my_name else { return };
    let mut checked: Vec<u32> = Vec::new();
    for (hwnd, pid) in windows {
        if pid == me || pid == 0 || checked.contains(&pid) {
            continue;
        }
        // نفس البرنامج؟
        let same = unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h == 0 {
                false
            } else {
                let mut buf = [0u16; 520];
                let mut len = buf.len() as u32;
                let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0;
                CloseHandle(h);
                ok && String::from_utf16_lossy(&buf[..len as usize]).to_lowercase().ends_with(&format!("\\{my_name}"))
            }
        };
        if !same {
            continue;
        }
        checked.push(pid);
        let mut result = 0usize;
        let answered = unsafe { SendMessageTimeoutW(hwnd, 0, 0, 0, SMTO_BLOCK_ABORTIFHUNG, 3000, &mut result) } != 0;
        if answered {
            continue;
        }
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE | SYNCHRONIZE, 0, pid);
            if h != 0 {
                TerminateProcess(h, 1);
                WaitForSingleObject(h, 5000);
                CloseHandle(h);
                mesh_launcher_core::errlog::log("hang", &format!("replaced a copy that stopped responding (pid {pid})"));
            }
        }
    }
}

#[cfg(not(windows))]
pub fn replace_hung_copy() {}
