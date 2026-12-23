//! حذف الألعاب مباشرة من صفحة التخزين (بأسلوب Revo Uninstaller):
//! - **Steam:** يفتح نافذة الحذف الرسمية (`steam://uninstall/<id>`) لتنظيف الملفات والـ manifest.
//! - **Epic (v2 / v1 / Legendary):** يحذف مجلد اللعبة الآمن مباشرة ويشيل تسجيلها من `installations.jsonl` و `Manifests` و `installed.json`.
//! - **Xbox / Microsoft Store:** يزيل حزمة AppX مباشرة عبر `Remove-AppxPackage` (مع بديل إعدادات التطبيقات لو محمية).
//! - **باقي المتاجر والألعاب المثبتة (GOG / Battle.net / Riot / Rockstar / EA / Ubisoft / خارجية):**
//!   يبحث عن `UninstallString` الرسمي في سجل ويندوز (مثل Revo) ويشغّل برنامج الإزالة مباشرة،
//!   ولو اللعبة محمولة بدون برنامج إزالة يحذف مجلدها مباشرة بعد فحص الأمان الصارم.

use crate::epic;
use crate::game::Game;
use crate::legendary;
use crate::library;
use crate::util;
use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UninstallOutcome {
    /// "deleted" (انحذفت الملفات فوراً) | "launched" (انفتح مزيل اللعبة/المتجر المباشر)
    pub mode: String,
    pub message: String,
    /// هل نعيد فحص المكتبة فوراً؟
    pub rescan: bool,
}

/// فحص أمان صارم قبل حذف أي مجلد: يمنع حذف جذر القرص أو مجلدات النظام أو جذر مكتبة ألعاب كامل. دالة صافية.
pub fn is_safe_game_dir(path: &Path) -> bool {
    let raw = path.to_string_lossy().trim().to_string();
    if raw.len() < 6 {
        return false;
    }
    // لازم يكون مسار مطلق على قرص ويندوز مع مجلدين على الأقل (مثل D:\Epic Games\GameName أو D:\Games\Foo)
    let mut normal_parts: Vec<String> = Vec::new();
    let mut has_prefix = false;
    for c in path.components() {
        match c {
            Component::Prefix(_) => has_prefix = true,
            Component::Normal(p) => normal_parts.push(p.to_string_lossy().to_ascii_lowercase()),
            Component::ParentDir => return false,
            _ => {}
        }
    }
    if !has_prefix || normal_parts.len() < 2 {
        return false;
    }
    let first = normal_parts[0].as_str();
    let last = normal_parts.last().map(String::as_str).unwrap_or("");
    // ممنوع حذف مجلدات النظام أو مجلد المستخدم نفسه
    if matches!(first, "windows" | "system32" | "syswow64" | "$recycle.bin" | "recovery" | "programdata") {
        return false;
    }
    if first == "users" && normal_parts.len() <= 3 {
        return false;
    }
    // ممنوع أي مجلد عام داخل مجلد المستخدم (AppData\Local مثلاً فيه برامج كثيرة غير اللعبة)
    if normal_parts.iter().skip(1).any(|p| {
        matches!(
            p.as_str(),
            "appdata" | "onedrive" | "documents" | "desktop" | "downloads" | "pictures" | "videos" | "music"
        )
    }) && normal_parts.len() <= 5
    {
        return false;
    }
    // ممنوع حذف جذر مكتبات المتاجر
    if matches!(
        last,
        "program files"
            | "program files (x86)"
            | "steam"
            | "steamlibrary"
            | "steamapps"
            | "common"
            | "epic games"
            | "xboxgames"
            | "games"
            | "ubisoft game launcher"
            | "ea games"
            | "gog galaxy"
            | "riot games"
            | "battle.net"
            | "desktop"
            | "documents"
            | "downloads"
            | "appdata"
            | "local"
            | "roaming"
            | "locallow"
            | "programs"
            | "packages"
            | "temp"
            | "onedrive"
            | "pictures"
            | "videos"
            | "music"
            | "saved games"
            | "windowsapps"
            | "modifiablewindowsapps"
    ) {
        return false;
    }
    true
}

/// هل المجلد هو نفسه مجلد لعبة ثانية بالمكتبة أو يحتويها؟ (حذفه يمسح اللعبة الثانية معه). دالة صافية.
pub fn holds_other_games(dir: &Path, game_id: &str, library: &[Game]) -> bool {
    let d = norm_path(&dir.to_string_lossy());
    if d.is_empty() {
        return true;
    }
    library
        .iter()
        .filter(|g| g.installed && g.id != game_id)
        .filter_map(|g| g.install_path.as_deref())
        .any(|p| {
            let o = norm_path(p);
            !o.is_empty() && (o == d || o.starts_with(&format!("{d}\\")))
        })
}

/// فحص كامل قبل الحذف: مسار آمن، وما فيه لعبة ثانية داخله.
fn safe_to_delete(dir: &Path, game: &Game) -> bool {
    is_safe_game_dir(dir) && !holds_other_games(dir, &game.id, &library::cached())
}

/// يزيل سطر لعبة محددة من `installations.jsonl` (للانشر Epic الجديد `eglv2`) ويحدّث العداد `entries`. دالة صافية.
pub fn remove_eglv2_installation(existing_jsonl: &str, app_name: &str) -> Option<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut version: u64 = 1;
    let mut removed = false;

    for (idx, raw) in existing_jsonl.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) else {
            continue;
        };
        if idx == 0 && v.get("entries").is_some() && v.get("artifactId").is_none() {
            if let Some(ver) = v.get("version").and_then(|x| x.as_u64()) {
                version = ver;
            }
            continue;
        }
        if v.get("artifactId")
            .and_then(|x| x.as_str())
            .is_some_and(|a| a.eq_ignore_ascii_case(app_name))
        {
            removed = true;
            continue;
        }
        kept.push(trimmed.to_string());
    }

    if !removed {
        return None;
    }

    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let header = serde_json::json!({
        "version": version,
        "writtenAt": legendary::format_utc_iso(now_secs),
        "entries": kept.len(),
    });
    let mut out = String::new();
    out.push_str(&header.to_string());
    out.push('\n');
    for line in kept {
        out.push_str(&line);
        out.push('\n');
    }
    Some(out)
}

fn unregister_epic_everywhere(app_name: &str) {
    // 1. Epic v2 (`installations.jsonl`)
    if let Some(v2_dir) = epic::v2_dir() {
        let path = v2_dir.join("installations.jsonl");
        if let Ok(text) = fs::read_to_string(&path)
            && let Some(updated) = remove_eglv2_installation(&text, app_name) {
                let _ = fs::write(v2_dir.join("installations.jsonl.m-launcher.bak"), &text);
                let tmp = v2_dir.join("installations.jsonl.tmp");
                if fs::write(&tmp, updated.as_bytes()).is_ok() {
                    let _ = fs::remove_file(&path);
                    let _ = fs::rename(&tmp, &path);
                }
            }
    }

    // 2. Epic v1 (`Manifests\*.item`)
    let v1_dir = epic::manifests_dir();
    if let Ok(entries) = fs::read_dir(&v1_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("item") {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&p)
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text)
                    && v.get("AppName")
                        .and_then(|x| x.as_str())
                        .is_some_and(|a| a.eq_ignore_ascii_case(app_name))
                    {
                        let _ = fs::remove_file(&p);
                    }
        }
    }

    // 3. Legendary (`installed.json`)
    if let Ok(cfg) = legendary::config_dir() {
        let inst_path = cfg.join("installed.json");
        if let Ok(text) = fs::read_to_string(&inst_path)
            && let Ok(mut map) = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&text) {
                let before = map.len();
                map.retain(|k, v| {
                    let v_app = v.get("app_name").and_then(|x| x.as_str()).unwrap_or("");
                    !k.eq_ignore_ascii_case(app_name) && !v_app.eq_ignore_ascii_case(app_name)
                });
                if map.len() != before
                    && let Ok(out) = serde_json::to_string_pretty(&map) {
                        let _ = fs::write(&inst_path, out);
                    }
            }
    }
}

/// يفصل أمر `UninstallString` إلى (الملف التنفيذي، باقي المعاملات) مع احترام علامات التنصيص. دالة صافية.
pub fn split_uninstall_command(cmd: &str) -> Option<(String, String)> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let exe = rest[..end].trim().to_string();
        let args = rest[end + 1..].trim().to_string();
        return (!exe.is_empty()).then_some((exe, args));
    }
    // بدون علامات تنصيص: نبحث عن .exe لو المسار فيه مسافات
    let lower = trimmed.to_ascii_lowercase();
    if let Some(idx) = lower.find(".exe") {
        let split_at = idx + 4;
        let exe = trimmed[..split_at].trim().to_string();
        let args = trimmed[split_at..].trim().to_string();
        return Some((exe, args));
    }
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let exe = parts.next()?.trim().to_string();
    let args = parts.next().unwrap_or("").trim().to_string();
    (!exe.is_empty()).then_some((exe, args))
}

fn norm_path(p: &str) -> String {
    p.trim()
        .trim_matches('"')
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn norm_name(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// يبحث في سجل إزالة البرامج في ويندوز (نفس قاعدة بيانات Revo Uninstaller) عن `UninstallString` مطابق للعبة.
#[cfg(windows)]
fn find_registry_uninstaller(game: &Game) -> Option<String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;

    let want_path = game.install_path.as_deref().map(norm_path).filter(|s| !s.is_empty());
    let want_name = norm_name(&game.name);
    let roots: &[(winreg::HKEY, &str)] = &[
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];

    let mut name_match: Option<String> = None;
    for (hive, sub) in roots {
        let Ok(key) = RegKey::predef(*hive).open_subkey_with_flags(sub, KEY_READ) else {
            continue;
        };
        for subname in key.enum_keys().flatten() {
            let Ok(item) = key.open_subkey_with_flags(&subname, KEY_READ) else {
                continue;
            };
            let uninstall: String = item.get_value("UninstallString").unwrap_or_default();
            if uninstall.trim().is_empty() {
                continue;
            }
            if let Some(ref wp) = want_path {
                let loc: String = item.get_value("InstallLocation").unwrap_or_default();
                let loc_n = norm_path(&loc);
                if !loc_n.is_empty() && (loc_n == *wp || wp.starts_with(&format!("{loc_n}\\")) || loc_n.starts_with(&format!("{wp}\\"))) {
                    return Some(uninstall);
                }
            }
            if name_match.is_none() && !want_name.is_empty() {
                let disp: String = item.get_value("DisplayName").unwrap_or_default();
                let dn = norm_name(&disp);
                if !dn.is_empty() && dn == want_name {
                    name_match = Some(uninstall);
                }
            }
        }
    }
    name_match
}

#[cfg(not(windows))]
fn find_registry_uninstaller(_game: &Game) -> Option<String> {
    None
}

#[cfg(windows)]
fn spawn_uninstall_string(cmd_str: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let (exe, args) = split_uninstall_command(cmd_str).ok_or_else(|| "invalid UninstallString".to_string())?;
    let mut c = Command::new(&exe);
    if !args.is_empty() {
        c.raw_arg(&args);
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn spawn_uninstall_string(_cmd_str: &str) -> Result<(), String> {
    Err("Windows only".into())
}

fn uninstall_xbox_package(game: &Game) -> Result<bool, String> {
    let target = game.launch.as_ref().map(|l| l.target.as_str()).unwrap_or("");
    let rest = target
        .strip_prefix("shell:AppsFolder\\")
        .or_else(|| target.strip_prefix("shell:AppsFolder/"))
        .unwrap_or("");
    let pfn = rest.split('!').next().unwrap_or("").trim();
    if pfn.is_empty() || !pfn.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
        return Ok(false);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let script = format!(
            "$pkgs = Get-AppxPackage | Where-Object {{ $_.PackageFamilyName -eq '{pfn}' }}; if ($pkgs) {{ $pkgs | Remove-AppxPackage -ErrorAction Stop; Write-Output 'REMOVED' }}"
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .stdin(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        if out.status.success() && stdout.contains("REMOVED") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// ينفّذ الحذف المباشر للعبة حسب متجرها (Steam / Epic / Xbox / سجل ويندوز / حذف مجلد آمن).
pub fn run(game: &Game) -> Result<UninstallOutcome, String> {
    // 1. Steam: نافذة الحذف الرسمية المباشرة
    if game.platform == "steam" {
        if !game.platform_id.chars().all(|c| c.is_ascii_digit()) {
            return Err(util::tr("رقم لعبة Steam غير صالح.", "Invalid Steam app ID.").into());
        }
        Command::new("explorer.exe")
            .arg(format!("steam://uninstall/{}", game.platform_id))
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(UninstallOutcome {
            mode: "launched".into(),
            message: util::tr(
                "تم فتح نافذة حذف اللعبة في Steam مباشرة.",
                "Opened Steam's direct uninstall dialog.",
            )
            .into(),
            rescan: false,
        });
    }

    // 2. Xbox / Microsoft Store: إزالة حزمة AppX مباشرة
    if game.platform == "xbox" {
        if uninstall_xbox_package(game).unwrap_or(false) {
            return Ok(UninstallOutcome {
                mode: "deleted".into(),
                message: format!("{} {}", game.name, util::tr("انحذفت من الجهاز ✓", "uninstalled ✓")),
                rescan: true,
            });
        }
        let _ = Command::new("explorer.exe").arg("ms-settings:appsfeatures").spawn();
        return Ok(UninstallOutcome {
            mode: "launched".into(),
            message: util::tr(
                "تم فتح صفحة التطبيقات المثبتة في ويندوز لحذف اللعبة.",
                "Opened Windows Installed Apps to remove this Xbox game.",
            )
            .into(),
            rescan: false,
        });
    }

    // 3. Epic (v2 / v1 / Legendary): حذف مجلد اللعبة الآمن + إزالة تسجيلها من Epic و Legendary
    if game.platform == "epic" {
        if let Some(ref p) = game.install_path {
            let path = PathBuf::from(p);
            if path.is_dir() {
                if !safe_to_delete(&path, game) {
                    return Err(util::tr(
                        "مسار المجلد غير آمن للحذف التلقائي.",
                        "Folder path failed safety check for automatic deletion.",
                    )
                    .into());
                }
                fs::remove_dir_all(&path).map_err(|e| {
                    format!(
                        "{}: {e}",
                        util::tr("تعذّر حذف ملفات اللعبة (تأكد إنها مغلقة)", "Couldn't delete game files (make sure it's closed)")
                    )
                })?;
            }
        }
        unregister_epic_everywhere(&game.platform_id);
        return Ok(UninstallOutcome {
            mode: "deleted".into(),
            message: format!("{} {}", game.name, util::tr("انحذفت بالكامل من الجهاز ولانشر Epic ✓", "completely uninstalled from PC & Epic ✓")),
            rescan: true,
        });
    }

    // 4. باقي المتاجر والألعاب: نبحث عن مزيل البرامج الرسمي في سجل ويندوز (مثل Revo Uninstaller)
    if let Some(cmd) = find_registry_uninstaller(game)
        && spawn_uninstall_string(&cmd).is_ok() {
            return Ok(UninstallOutcome {
                mode: "launched".into(),
                message: format!(
                    "{} {}",
                    util::tr("تم تشغيل مزيل اللعبة المباشر لـ", "Started direct uninstaller for"),
                    game.name
                ),
                rescan: false,
            });
        }

    // 5. ألعاب محمولة / خارجية بدون مزيل في السجل: نحذف مجلدها الآمن مباشرة ونشيلها من القائمة
    if let Some(ref p) = game.install_path {
        let path = PathBuf::from(p);
        if path.is_dir() {
            if !safe_to_delete(&path, game) {
                return Err(util::tr(
                    "مسار اللعبة عام ولا يمكن حذفه تلقائياً لحماية ملفاتك.",
                    "Game path is a shared folder and cannot be auto-deleted safely.",
                )
                .into());
            }
            fs::remove_dir_all(&path).map_err(|e| {
                format!(
                    "{}: {e}",
                    util::tr("تعذّر حذف مجلد اللعبة (تأكد إنها مغلقة)", "Couldn't delete game folder (make sure it's closed)")
                )
            })?;
            if game.platform == "external" {
                let _ = library::remove(&game.id);
            }
            return Ok(UninstallOutcome {
                mode: "deleted".into(),
                message: format!("{} {}", game.name, util::tr("انحذفت ملفاتها بالكامل ✓", "files deleted completely ✓")),
                rescan: true,
            });
        }
    }

    Err(util::tr("ما لقيت مزيل أو مجلد آمن لهذي اللعبة.", "No uninstaller or safe folder found for this game.").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safety_guard_allows_only_dedicated_game_subfolders() {
        assert!(is_safe_game_dir(Path::new(r"D:\Epic Games\HogwartsLegacy")));
        assert!(is_safe_game_dir(Path::new(r"D:\Games\Cyberpunk 2077")));
        assert!(is_safe_game_dir(Path::new(r"C:\Program Files\GOG Galaxy\Games\Witcher 3")));

        assert!(!is_safe_game_dir(Path::new(r"D:\")));
        assert!(!is_safe_game_dir(Path::new(r"D:\Epic Games")));
        assert!(!is_safe_game_dir(Path::new(r"D:\SteamLibrary\steamapps\common")));
        assert!(!is_safe_game_dir(Path::new(r"C:\Windows\System32")));
        assert!(!is_safe_game_dir(Path::new(r"C:\Users\Player\Desktop")));
        assert!(!is_safe_game_dir(Path::new(r"D:\Games\..\Windows")));
        assert!(!is_safe_game_dir(Path::new(r"C:\Users\Player\AppData\Local")));
        assert!(!is_safe_game_dir(Path::new(r"C:\Users\Player\AppData\Local\Programs")));
        assert!(!is_safe_game_dir(Path::new(r"C:\Users\Player\Documents\My Games")));
        assert!(!is_safe_game_dir(Path::new(r"C:\Users\Player\OneDrive\Desktop")));
        assert!(is_safe_game_dir(Path::new(r"C:\Users\Player\AppData\Roaming\itch\apps\celeste")));
    }

    #[test]
    fn refuses_folders_that_hold_another_game() {
        let mk = |id: &str, path: &str| Game {
            id: id.into(),
            name: id.into(),
            platform: "external".into(),
            platform_id: id.into(),
            install_path: Some(path.into()),
            installed: true,
            cover_path: None,
            cover_fallback: None,
            alternatives: Vec::new(),
            launch: None,
            time_to_beat: Default::default(),
            last_played: None,
            ownership: None,
            owner: None,
        };
        let mut ghost = mk("external:ghost", r"D:\Games\Solo");
        ghost.installed = false;
        let lib = vec![
            mk("external:a", r"D:\Games\Pack"),
            mk("external:b", r"D:\Games\Pack\Second"),
            mk("external:solo", r"D:\Games\Solo"),
            ghost,
        ];
        assert!(holds_other_games(Path::new(r"D:\Games\Pack"), "external:a", &lib));
        assert!(!holds_other_games(Path::new(r"D:\Games\Pack\Second"), "external:b", &lib));
        assert!(!holds_other_games(Path::new(r"D:\Games\Solo"), "external:solo", &lib));
    }

    #[test]
    fn removes_epic_v2_entry_and_updates_count() {
        let jsonl = concat!(
            "{\"version\":1,\"writtenAt\":\"2026-12-16T23:59:13Z\",\"entries\":2}\n",
            "{\"installationId\":\"A1\",\"complete\":true,\"dir\":\"D:\\\\Epic Games\\\\G1\",\"artifactId\":\"app1\"}\n",
            "{\"installationId\":\"A2\",\"complete\":true,\"dir\":\"D:\\\\Epic Games\\\\G2\",\"artifactId\":\"app2\"}\n"
        );
        let updated = remove_eglv2_installation(jsonl, "app1").expect("removed app1");
        let lines: Vec<&str> = updated.lines().collect();
        assert_eq!(lines.len(), 2);
        let header: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(header["entries"], 1);
        assert!(lines[1].contains("app2"));
        assert!(remove_eglv2_installation(&updated, "missing").is_none());
    }

    #[test]
    fn splits_quoted_and_unquoted_registry_uninstall_strings() {
        assert_eq!(
            split_uninstall_command(r#""C:\Program Files\Game\unins000.exe" /SILENT"#),
            Some((r"C:\Program Files\Game\unins000.exe".into(), "/SILENT".into()))
        );
        assert_eq!(
            split_uninstall_command(r"C:\Riot Games\Riot Client\RiotClientServices.exe --uninstall-product=valorant"),
            Some((r"C:\Riot Games\Riot Client\RiotClientServices.exe".into(), "--uninstall-product=valorant".into()))
        );
        assert_eq!(
            split_uninstall_command("MsiExec.exe /X{1234-5678}"),
            Some(("MsiExec.exe".into(), "/X{1234-5678}".into()))
        );
    }
}
