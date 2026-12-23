//! المراقبة اللحظية: بدل ما نفحص الجهاز كل شوي، ويندوز يبلّغنا أول ما يتغير ملف في مجلدات المتاجر.
//!
//! - **Steam:** ملفات `appmanifest_*.acf` في `steamapps` لكل مكتبة. Steam يكتبه لما يبدأ التنزيل،
//!   ويعدله لما يخلص (وأحياناً لما تشغّل لعبة).
//! - **Epic:** ملفات `.item` في مجلد Manifests.
//! - **Xbox:** `MicrosoftGame.config` داخل مجلدات `XboxGames`.
//! - **GOG و Ubisoft و EA:** يكتبون في الريجستري. نقرا قائمة مفاتيحهم كل 30 ثانية ونقارنها،
//!   وهذي قراءة خفيفة جداً (أسماء مفاتيح بس).
//!
//! - **برا المتاجر:** نفس النبضة تشوف إذا نزل مجلد جديد في أماكن الألعاب، أو انضاف برنامج مثبت، أو
//!   ويندوز سجّل لعبة اشتغلت: هذي تحتاج الفحص الكامل (`Change::Folders`).
//!
//! أي تغيير يستنى 5 ثواني هدوء (التنزيل يكتب الملف أكثر من مرة) وبعدها يبلّغ مرة وحدة.

use notify::{EventKind, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// وش تغيّر: ملفات متجر (يكفي فحص المتاجر السريع)، أو مجلدات وبرامج (يحتاج الفحص الكامل).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Stores,
    Folders,
}

const QUIET: Duration = Duration::from_secs(5);
const REGISTRY_EVERY: Duration = Duration::from_secs(30);

/// هل هالملف يخص اكتشاف الألعاب؟
pub fn relevant(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    (name.starts_with("appmanifest_") && name.ends_with(".acf"))
        || name.ends_with(".item")
        || name == "installations.jsonl"
        || name == "microsoftgame.config"
        || name == "product.db"
        || name.ends_with(".product_settings.yaml")
}

/// المجلدات اللي نراقبها: (المجلد، مع المجلدات اللي تحته؟).
fn folders() -> Vec<(PathBuf, RecursiveMode)> {
    let mut out = Vec::new();
    if let Some(root) = crate::steam::steam_root() {
        for library in crate::steam::libraries(&root) {
            out.push((library.join("steamapps"), RecursiveMode::NonRecursive));
        }
    }
    out.extend(crate::epic::watch_dirs().into_iter().map(|d| (d, RecursiveMode::NonRecursive)));
    for letter in 'C'..='Z' {
        let drive = PathBuf::from(format!("{letter}:\\"));
        let Ok(bytes) = std::fs::read(drive.join(".GamingRoot")) else { continue };
        let mut names = crate::stores::parse_gaming_root(&bytes);
        if names.is_empty() {
            names.push("XboxGames".into());
        }
        out.extend(names.into_iter().map(|n| (drive.join(n), RecursiveMode::Recursive)));
    }
    let pd = std::env::var("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\ProgramData"));
    out.push((pd.join("Battle.net").join("Agent"), RecursiveMode::NonRecursive));
    out.push((pd.join("Riot Games").join("Metadata"), RecursiveMode::Recursive));
    out.retain(|(dir, _)| dir.is_dir());
    out
}

/// بصمة خفيفة لمفاتيح المتاجر اللي تكتب في الريجستري.
fn registry_signature() -> Vec<String> {
    let mut out = Vec::new();
    for (hive, key) in [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\GOG.com\Games"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\GOG.com\Games"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Ubisoft\Launcher\Installs"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Rockstar Games"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Rockstar Games"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        // الألعاب اللي ويندوز عرفها لما اشتغلت
        (HKEY_CURRENT_USER, r"System\GameConfigStore\Children"),
    ] {
        if let Ok(k) = RegKey::predef(hive).open_subkey(key) {
            out.push(key.to_string());
            out.extend(k.enum_keys().flatten());
        }
    }
    out
}

/// يبدأ المراقبة في خيط بالخلفية، ويرسل إشارة في `changed` بعد كل مجموعة تغييرات.
/// يرجع عدد المجلدات اللي انراقبت.
pub fn start(changed: mpsc::Sender<Change>) -> usize {
    let (events_tx, events_rx) = mpsc::channel::<PathBuf>();
    let watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        let Ok(event) = result else { return };
        if matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)) {
            for path in event.paths.into_iter().filter(|p| relevant(p)) {
                let _ = events_tx.send(path);
            }
        }
    });
    let Ok(mut watcher) = watcher else { return 0 };
    let mut watched = 0;
    for (dir, mode) in folders() {
        if watcher.watch(&dir, mode).is_ok() {
            watched += 1;
        }
    }
    std::thread::spawn(move || {
        // المراقب لازم يعيش طول ما الخيط شغال.
        let _watcher = watcher;
        let mut registry = registry_signature();
        let mut last_registry = Instant::now();
        let mut pending: Option<Instant> = None;
        let mut what = Change::Stores;
        let mut seen = crate::folders::Seen::new();
        crate::folders::changed(&mut seen);
        loop {
            match events_rx.recv_timeout(Duration::from_secs(1)) {
                Ok(_) => pending = Some(Instant::now()),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
            if last_registry.elapsed() >= REGISTRY_EVERY {
                last_registry = Instant::now();
                let now = registry_signature();
                if now != registry || crate::folders::changed(&mut seen) {
                    registry = now;
                    pending = Some(Instant::now());
                    what = Change::Folders;
                }
            }
            if pending.is_some_and(|at| at.elapsed() >= QUIET) {
                pending = None;
                if changed.send(std::mem::replace(&mut what, Change::Stores)).is_err() {
                    return;
                }
            }
        }
    });
    watched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_store_files_count() {
        assert!(relevant(Path::new(r"D:\SteamLibrary\steamapps\appmanifest_1091500.acf")));
        assert!(relevant(Path::new(r"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\ABC.item")));
        assert!(relevant(Path::new(r"C:\XboxGames\Starfield\Content\MicrosoftGame.config")));
        assert!(!relevant(Path::new(r"D:\SteamLibrary\steamapps\downloading\1091500\file.pak")));
        assert!(!relevant(Path::new(r"D:\SteamLibrary\steamapps\libraryfolders.vdf")));
    }

    #[test]
    fn windows_reports_a_new_manifest_and_ignores_other_files() {
        let dir = std::env::temp_dir().join(format!("mesh-live-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (events_tx, events_rx) = mpsc::channel::<PathBuf>();
        let mut watcher = notify::recommended_watcher(move |r: notify::Result<notify::Event>| {
            if let Ok(e) = r {
                for p in e.paths.into_iter().filter(|p| relevant(p)) {
                    let _ = events_tx.send(p);
                }
            }
        })
        .unwrap();
        watcher.watch(&dir, RecursiveMode::NonRecursive).unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        std::fs::write(dir.join("appmanifest_1.acf"), "a").unwrap();
        let first = events_rx.recv_timeout(Duration::from_secs(5)).expect("Windows reported the new file");
        assert_eq!(first.file_name().unwrap(), "appmanifest_1.acf", "notes.txt was filtered out");
        let _ = std::fs::remove_dir_all(dir);
    }
}
