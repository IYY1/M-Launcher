//! مواصفات الجهاز: كرت الشاشة وذاكرته، المعالج، الرام، ودقة الشاشة.
//! كلها قراءة فقط وبدون صلاحيات مسؤول.

use serde::Serialize;
use winreg::RegKey;
use winreg::enums::HKEY_LOCAL_MACHINE;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub gpu: String,
    pub vram_gb: f32,
    pub cpu: String,
    pub threads: u32,
    pub ram_gb: f32,
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    /// أعلى معدل تحديث تدعمه الشاشة بنفس الدقة الحالية.
    pub max_refresh: u32,
    /// تاريخ تعريف كرت الشاشة مثل ما يكتبه ويندوز: M-D-YYYY.
    pub gpu_driver_date: String,
}

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

/// كرت الشاشة الأقوى (الأكبر ذاكرة)، عشان نتجاهل الكرت المدمج في المعالج:
/// (الاسم، الذاكرة بالجيجا، تاريخ التعريف).
fn gpu() -> (String, f32, String) {
    const ADAPTERS: &str =
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let Ok(class) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(ADAPTERS) else {
        return (String::new(), 0.0, String::new());
    };
    class
        .enum_keys()
        .flatten()
        .filter(|name| name.len() == 4 && name.chars().all(|c| c.is_ascii_digit()))
        .filter_map(|name| {
            let key = class.open_subkey(name).ok()?;
            let model: String = key.get_value("DriverDesc").ok()?;
            // القيمة 64-بت. القيمة القديمة (MemorySize) 32-بت وتغلط فوق 4 جيجا.
            let bytes: u64 = key.get_value("HardwareInformation.qwMemorySize").unwrap_or(0);
            let date: String = key.get_value("DriverDate").unwrap_or_default();
            Some((model, (bytes as f64 / GB) as f32, date))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or_default()
}

fn cpu() -> (String, u32) {
    const CPUS: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor";
    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(CPUS) else {
        return (String::new(), 0);
    };
    let threads = key.enum_keys().count() as u32;
    let name: String = key
        .open_subkey("0")
        .and_then(|first| first.get_value("ProcessorNameString"))
        .unwrap_or_default();
    (name.trim().to_string(), threads)
}

#[repr(C)]
struct MemoryStatus {
    length: u32,
    memory_load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended_virtual: u64,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn EnumDisplaySettingsW(device: *const u16, mode: u32, devmode: *mut DevMode) -> i32;
}

/// (المجموع، المتاح) بالجيجا.
pub fn memory() -> (f32, f32) {
    let mut status = MemoryStatus {
        length: size_of::<MemoryStatus>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    // SAFETY: البنية بالحجم الصحيح و `length` معبّى مثل ما تطلب الدالة.
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return (0.0, 0.0);
    }
    (
        (status.total_phys as f64 / GB) as f32,
        (status.avail_phys as f64 / GB) as f32,
    )
}

/// DEVMODEW كبايتات خام (220 بايت). نحتاج منها ثلاث حقول بس.
#[repr(C, align(4))]
struct DevMode([u8; 220]);

const DM_SIZE: usize = 68;
const DM_WIDTH: usize = 172;
const DM_HEIGHT: usize = 176;
const DM_FREQUENCY: usize = 184;
const ENUM_CURRENT_SETTINGS: u32 = 0xFFFF_FFFF;

/// وضع عرض واحد: (العرض، الارتفاع، معدل التحديث). `index` رقم الوضع أو `ENUM_CURRENT_SETTINGS`.
fn display_mode(index: u32) -> Option<(u32, u32, u32)> {
    let mut mode = DevMode([0; 220]);
    mode.0[DM_SIZE..DM_SIZE + 2].copy_from_slice(&220u16.to_le_bytes());
    // SAFETY: المؤشر على بنية بحجم DEVMODEW وحقل الحجم فيها معبّى.
    if unsafe { EnumDisplaySettingsW(std::ptr::null(), index, &mut mode) } == 0 {
        return None;
    }
    let field = |at: usize| u32::from_le_bytes([mode.0[at], mode.0[at + 1], mode.0[at + 2], mode.0[at + 3]]);
    Some((field(DM_WIDTH), field(DM_HEIGHT), field(DM_FREQUENCY)))
}

/// (العرض، الارتفاع، معدل التحديث) للشاشة الرئيسية بالوضع الحالي.
pub fn display() -> (u32, u32, u32) {
    display_mode(ENUM_CURRENT_SETTINGS).unwrap_or((0, 0, 0))
}

/// أعلى معدل تحديث تدعمه الشاشة الرئيسية بهالدقة.
pub fn max_refresh(width: u32, height: u32) -> u32 {
    (0..)
        .map_while(display_mode)
        .filter(|&(w, h, _)| w == width && h == height)
        .map(|(_, _, hz)| hz)
        .max()
        .unwrap_or(0)
}

#[repr(C)]
#[derive(Default)]
struct PowerStatus {
    ac_line: u8,
    battery_flag: u8,
    battery_percent: u8,
    system_status: u8,
    battery_life: u32,
    battery_full_life: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemPowerStatus(status: *mut PowerStatus) -> i32;
}

/// `Some(true)` إذا الجهاز لابتوب شغال على البطارية. `None` إذا ما فيه بطارية أو ما عرفنا.
pub fn on_battery() -> Option<bool> {
    let mut status = PowerStatus::default();
    // SAFETY: البنية بنفس شكل SYSTEM_POWER_STATUS.
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return None;
    }
    // 128 = ما فيه بطارية. 255 = ما نعرف.
    if status.battery_flag == 128 || status.battery_flag == 255 {
        return None;
    }
    match status.ac_line {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// القطع (الكرت والمعالج والرام) ما تتغير وانت شغال، فنقراها مرة كل 10 دقايق بس (تعريف كرت جديد يبان بعدها).
/// الشاشة (الدقة والهيرتز) تنقرا كل مرة، لأنها ممكن تتغير في أي وقت.
type Parts = (String, f32, String, String, u32, f32);
static PARTS: std::sync::Mutex<Option<(std::time::Instant, Parts)>> = std::sync::Mutex::new(None);

fn parts() -> Parts {
    if let Some((at, p)) = PARTS.lock().ok().and_then(|g| g.clone())
        && at.elapsed() < std::time::Duration::from_secs(600) {
            return p;
        }
    let (gpu, vram_gb, gpu_driver_date) = gpu();
    let (cpu, threads) = cpu();
    let (ram_gb, _) = memory();
    let p = (gpu, vram_gb, gpu_driver_date, cpu, threads, ram_gb);
    if let Ok(mut g) = PARTS.lock() {
        *g = Some((std::time::Instant::now(), p.clone()));
    }
    p
}

pub fn detect() -> Hardware {
    let (gpu, vram_gb, gpu_driver_date, cpu, threads, ram_gb) = parts();
    let (width, height, refresh) = display();
    Hardware {
        gpu,
        vram_gb,
        cpu,
        threads,
        ram_gb,
        width,
        height,
        refresh,
        max_refresh: max_refresh(width, height).max(refresh),
        gpu_driver_date,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// اختبار على الجهاز الحقيقي: القيم لازم تكون معقولة.
    #[test]
    fn reads_plausible_values() {
        let hw = detect();
        assert!(!hw.gpu.is_empty(), "{hw:?}");
        assert!(!hw.cpu.is_empty(), "{hw:?}");
        assert!(hw.threads >= 1 && hw.threads <= 512, "{hw:?}");
        assert!(hw.ram_gb > 1.0 && hw.ram_gb < 4096.0, "{hw:?}");
        assert!(hw.width >= 640 && hw.height >= 480, "{hw:?}");
        assert!(hw.refresh >= 24 && hw.refresh <= 1000, "{hw:?}");
        assert!(hw.max_refresh >= hw.refresh, "{hw:?}");
        assert_eq!(hw.gpu_driver_date.split('-').count(), 3, "{hw:?}");
    }
}

/// المساحة الفاضية في قرص.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DiskSpace {
    /// حرف القرص مثل "C:".
    pub mount: String,
    pub free_gb: f64,
    pub total_gb: f64,
}

/// الأقراص الثابتة (بدون الفلاشات) ومساحتها الفاضية.
pub fn disks() -> Vec<DiskSpace> {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else { return Vec::new() };
    let mut out: Vec<DiskSpace> = disks
        .iter()
        .filter(|d| !d.is_removable() && d.total_space() > 0)
        .map(|d| DiskSpace {
            mount: d.mount_point().to_string_lossy().trim_end_matches(['\\', '/']).to_string(),
            free_gb: (d.available_space() as f64 / GB * 10.0).round() / 10.0,
            total_gb: (d.total_space() as f64 / GB).round(),
        })
        .collect();
    out.sort_by(|a, b| a.mount.cmp(&b.mount));
    out.dedup_by(|a, b| a.mount == b.mount);
    out
}
