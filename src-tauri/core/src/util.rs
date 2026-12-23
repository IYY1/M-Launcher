//! أدوات صغيرة مشتركة: مجلد البيانات، ملفات JSON، التواريخ، والمعرّفات.

use serde::{Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

// ---------------------------------------------------------------- اللغة

/// لغة رسائل البرنامج: None = لسا ما انقرت، Some(true) = إنجليزي.
static ENGLISH: std::sync::RwLock<Option<bool>> = std::sync::RwLock::new(None);
const LANGUAGE_FILE: &str = "language.json";

/// اللغة إنجليزي؟ (الأساسي، إلا لو اختار المستخدم العربي.) يقرا الملف مرة وحدة بس. الاختبارات دايم عربي.
pub fn is_en() -> bool {
    if cfg!(test) {
        return false;
    }
    if let Some(en) = *ENGLISH.read().unwrap_or_else(|e| e.into_inner()) {
        return en;
    }
    // بدون read_json: رسائل أخطائه نفسها تسأل عن اللغة.
    let en = !data_dir()
        .ok()
        .and_then(|d| fs::read_to_string(d.join(LANGUAGE_FILE)).ok())
        .is_some_and(|t| t.contains("ar"));
    *ENGLISH.write().unwrap_or_else(|e| e.into_inner()) = Some(en);
    en
}

/// يحفظ لغة الرسائل ("ar" أو "en").
pub fn set_lang(lang: &str) -> Result<(), String> {
    let en = lang == "en";
    *ENGLISH.write().unwrap_or_else(|e| e.into_inner()) = Some(en);
    write_json(LANGUAGE_FILE, if en { "en" } else { "ar" })
}

/// النص باللغة المختارة.
pub fn tr<T>(ar: T, en: T) -> T {
    if is_en() { en } else { ar }
}

/// مثل `format!` بس بنصين: العربي ثم الإنجليزي، بنفس المتغيرات.
#[macro_export]
macro_rules! trf {
    ($ar:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::util::is_en() { format!($en $(, $arg)*) } else { format!($ar $(, $arg)*) }
    };
}

/// `%APPDATA%\M-Launcher`
pub fn data_dir() -> Result<PathBuf, String> {
    let appdata = std::env::var_os("APPDATA").ok_or_else(|| tr("ما لقيت مجلد AppData", "AppData folder not found"))?;
    Ok(PathBuf::from(appdata).join("M-Launcher"))
}

/// ملفات خربت ورجّعناها من آخر نسخة سليمة (الواجهة تقول للمستخدم مرة وحدة).
static RECOVERED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// الملفات اللي رجعت من آخر نسخة سليمة من آخر مرة سألنا، وتنمسح من القائمة.
pub fn take_recovered() -> Vec<String> {
    std::mem::take(&mut *RECOVERED.lock().unwrap_or_else(|e| e.into_inner()))
}

/// آخر نسخة سليمة من الملف (تنحفظ قبل كل كتابة).
fn previous_copy(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".prev");
    PathBuf::from(name)
}

/// يقرا ملف JSON من مجلد البيانات. إذا الملف مو موجود يرجع القيمة الافتراضية.
/// لو الملف خربان: يرجع لآخر نسخة سليمة منه (لو فيه) ويرجّعها مكانه.
pub fn read_json<T: DeserializeOwned + Default>(file: &str) -> Result<T, String> {
    let path = data_dir()?.join(file);
    match fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(value) => Ok(value),
            Err(e) => {
                let previous = previous_copy(&path);
                let restored = fs::read_to_string(&previous).ok().and_then(|t| serde_json::from_str::<T>(&t).ok());
                match restored {
                    Some(value) => {
                        // الخربان ينحفظ جنبه (لو احتجناه)، والسليم يرجع مكانه
                        let mut damaged = path.as_os_str().to_owned();
                        damaged.push(".damaged");
                        let _ = fs::copy(&path, PathBuf::from(damaged));
                        let _ = fs::copy(&previous, &path);
                        RECOVERED.lock().unwrap_or_else(|e| e.into_inner()).push(file.to_string());
                        crate::errlog::log("files", &format!("{file} was damaged ({e}); restored the last good copy"));
                        Ok(value)
                    }
                    None => Err(crate::trf!("الملف {file} خربان: {e}", "The file {file} is damaged: {e}")),
                }
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(crate::trf!("ما قدرت أقرا {file}: {e}", "Couldn't read {file}: {e}")),
    }
}

/// يكتب في ملف مؤقت ثم يبدله، عشان ما يخرب الملف لو انقطع البرنامج في النص.
pub fn write_json<T: Serialize + ?Sized>(file: &str, value: &T) -> Result<(), String> {
    let err = |e: io::Error| crate::trf!("ما قدرت أحفظ {file}: {e}", "Couldn't save {file}: {e}");
    let dir = data_dir()?;
    fs::create_dir_all(&dir).map_err(err)?;
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{file}.tmp"));
    fs::write(&tmp, text).map_err(err)?;
    let path = dir.join(file);
    fs::rename(&tmp, &path).map_err(err)?;
    // آخر نسخة سليمة = اللي انكتب الحين (لو الملف خرب بعدين، يرجع لآخر تعديل مو اللي قبله)
    let _ = fs::copy(&path, previous_copy(&path));
    Ok(())
}

/// تاريخ بصيغة YYYY-MM-DD (UTC) من ثواني يونكس، بدون مكتبة تواريخ.
pub fn iso_date(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// فرق توقيت الجهاز عن غرينتش بالثواني (السعودية: +10800). من إعداد ويندوز نفسه
/// (`ActiveTimeBias` بالدقايق، وفيه التوقيت الصيفي)، ولو ما انقرا نرجع صفر.
pub fn local_offset() -> i64 {
    use winreg::RegKey;
    use winreg::enums::HKEY_LOCAL_MACHINE;
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey("SYSTEM\\CurrentControlSet\\Control\\TimeZoneInformation")
        .and_then(|k| k.get_value::<u32, _>("ActiveTimeBias"))
        // الرقم ينحفظ بدون إشارة: -180 تجي 4294967116
        .map(|bias| -(bias as i32 as i64) * 60)
        .unwrap_or(0)
}

/// بداية اليوم (بتوقيت الجهاز) اللي فيه هاللحظة، بثواني يونكس. دالة صافية.
pub fn day_start(at: u64, offset: i64) -> u64 {
    let local = at as i64 + offset;
    (local - local.rem_euclid(86_400) - offset).max(0) as u64
}

/// تاريخ اليوم بتوقيت الجهاز (YYYY-MM-DD). قبل كان بتوقيت غرينتش، فاللي يصير بين 12 و3 الفجر ينحسب على أمس.
pub fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    iso_date((secs as i64 + local_offset()).max(0) as u64)
}

/// مسار موحد للمقارنة: أحرف صغيرة، `\` فقط، بدون `\` في الآخر.
pub fn norm(path: &Path) -> String {
    path.to_string_lossy()
        .to_lowercase()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_string()
}

/// هل `path` هو `base` نفسه أو داخله؟ (الاثنين لازم يكونون من `norm`)
pub fn is_inside(path: &str, base: &str) -> bool {
    path == base || (path.starts_with(base) && path[base.len()..].starts_with('\\'))
}

/// معرّف ثابت من مسار (FNV-1a). ما نستخدم hasher المكتبة لأنه ممكن يتغير بين النسخ،
/// والمعرّف ينحفظ في ملفات (الألعاب المخفية).
pub fn path_id(path: &Path) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in norm(path).bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("external:{h:016x}")
}

/// بصمة SHA-256 لملف (بأداة ويندوز نفسها، بدون مكتبات إضافية).
pub fn sha256_of(path: &std::path::Path) -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let out = std::process::Command::new("certutil")
            .arg("-hashfile")
            .arg(path)
            .arg("SHA256")
            .stdin(std::process::Stdio::null())
            .creation_flags(0x0800_0000)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        text
            .lines()
            .map(|l| l.trim().replace(' ', "").to_ascii_lowercase())
            .find(|l| l.len() == 64 && l.chars().all(|c| c.is_ascii_hexdigit()))
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(iso_date(0), "1970-01-01");
        assert_eq!(iso_date(1_794_528_000), "2026-11-13");
        // 1 الفجر بتوقيت السعودية (22:00 غرينتش اليوم اللي قبل) ينحسب على يومه هو
        let one_am_riyadh = 1_794_528_000 + 22 * 3600;
        assert_eq!(iso_date((one_am_riyadh as i64 + 10_800) as u64), "2026-11-14");
        assert_eq!(day_start(one_am_riyadh, 10_800), 1_794_528_000 + 21 * 3600);
        assert_eq!(day_start(one_am_riyadh, 0), 1_794_528_000);
        assert_eq!(day_start(1_794_528_000 + 5, -3600), 1_794_528_000 - 23 * 3600);
        assert!(today().as_str() >= "2026-01-01");
    }

    #[test]
    fn paths() {
        let a = norm(Path::new("D:/Games/Foo/"));
        assert_eq!(a, r"d:\games\foo");
        assert!(is_inside(r"d:\games\foo\bin", &a));
        assert!(is_inside(&a, &a));
        assert!(!is_inside(r"d:\games\foobar", &a));
        assert_eq!(path_id(Path::new(r"D:\X\a.exe")), path_id(Path::new("d:/x/A.EXE")));
    }
}
