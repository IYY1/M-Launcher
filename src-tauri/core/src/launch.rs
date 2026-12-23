//! تشغيل الألعاب: ملف exe مباشر أو رابط يفتحه المتجر.

use crate::game::LaunchTarget;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn run(target: &LaunchTarget) -> Result<(), String> {
    match target.kind.as_str() {
        "exe" => run_exe_with_args(Path::new(&target.target), &target.args),
        "shell" if !is_app_id(&target.target) => Err(crate::util::tr("رابط تشغيل غريب، ما شغلته", "Odd launch link, not started").into()),
        "shell" => Command::new("explorer.exe")
            .arg(&target.target)
            .spawn()
            .map(drop)
            .map_err(|e| crate::trf!("ما قدرت أشغل اللعبة: {e}", "Couldn't start the game: {e}")),
        _ => open_uri(&target.target),
    }
}

pub fn run_exe(exe: &Path) -> Result<(), String> {
    run_exe_with_args(exe, &[])
}

pub fn run_exe_with_args(exe: &Path, args: &[String]) -> Result<(), String> {
    if !exe.is_file() {
        return Err(crate::trf!("ملف اللعبة مو موجود: {}", "The game's file is missing: {}", exe.display()));
    }
    let dir = exe.parent().unwrap_or(Path::new("."));
    match Command::new(exe).args(args).current_dir(dir).spawn() {
        Ok(_) => Ok(()),
        // 740 = اللعبة تطلب صلاحيات مسؤول. نخلي ويندوز يشغلها عشان يطلع طلب الصلاحية.
        Err(e) if e.raw_os_error() == Some(740) => run_as_admin(exe, args, dir),
        Err(e) => Err(crate::trf!("ما قدرت أشغل اللعبة: {e}", "Couldn't start the game: {e}")),
    }
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(hwnd: isize, verb: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
}

/// وسيط واحد بعلامات تنصيص بقواعد ويندوز (CommandLineToArgvW). دالة صافية.
fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        if c == '\\' {
            slashes += 1;
            continue;
        }
        out.push_str(&"\\".repeat(if c == '"' { slashes * 2 + 1 } else { slashes }));
        slashes = 0;
        out.push(c);
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

/// يطلب من ويندوز مباشرة (بدون cmd، عشان رموز مثل & في اسم مجلد ما تنقرا كأنها أوامر).
fn run_as_admin(exe: &Path, args: &[String], dir: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let verb = wide("runas".as_ref());
    let file = wide(exe.as_os_str());
    let params = wide(args.iter().map(|a| quote_arg(a)).collect::<Vec<_>>().join(" ").as_ref());
    let folder = wide(dir.as_os_str());
    // SAFETY: كل النصوص منتهية بصفر وعايشة لين ترجع الدالة.
    let code = unsafe { ShellExecuteW(0, verb.as_ptr(), file.as_ptr(), params.as_ptr(), folder.as_ptr(), 1) };
    if code > 32 {
        Ok(())
    } else {
        Err(crate::trf!("ما قدرت أشغل اللعبة: {code}", "Couldn't start the game: {code}"))
    }
}

/// رابط متجر مثل `steam://...` أو `com.epicgames.launcher://...`. نرفض الملفات ومسارات ويندوز
/// والروابط اللي تشغّل أدوات النظام، عشان لو انكتب رابط غريب في ملفات البرنامج ما يشغل شي ثاني. دالة صافية.
pub fn is_store_link(uri: &str) -> bool {
    let Some((scheme, rest)) = uri.split_once("://") else { return false };
    let scheme = scheme.to_ascii_lowercase();
    const BLOCKED: [&str; 8] = ["file", "ms-msdt", "search-ms", "ms-officecmd", "ms-appinstaller", "javascript", "vbscript", "shell"];
    !rest.is_empty()
        && scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
        && !BLOCKED.contains(&scheme.as_str())
        && !uri.contains('\\')
}

/// تطبيق Xbox/Store: `shell:AppsFolder\<family>!<app>` بس. دالة صافية.
pub fn is_app_id(target: &str) -> bool {
    target
        .strip_prefix(r"shell:AppsFolder\")
        .is_some_and(|id| id.contains('!') && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '!')))
}

/// يفتح رابط مثل `steam://rungameid/620`. نستخدم rundll32 بدل cmd
/// لأن روابط Epic فيها `&` و cmd يفسرها غلط.
pub fn open_uri(uri: &str) -> Result<(), String> {
    if !is_store_link(uri) {
        return Err(crate::util::tr("رابط تشغيل غريب، ما فتحته", "Odd launch link, not opened").into());
    }
    Command::new("rundll32")
        .arg("url.dll,FileProtocolHandler")
        .arg(uri)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(drop)
        .map_err(|e| crate::trf!("ما قدرت أفتح المتجر: {e}", "Couldn't open the store: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_arguments_like_windows() {
        assert_eq!(quote_arg("-windowed"), "-windowed");
        assert_eq!(quote_arg("a b"), "\"a b\"");
        assert_eq!(quote_arg(""), "\"\"");
        assert_eq!(quote_arg(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(quote_arg(r"C:\my dir\"), r#""C:\my dir\\""#);
    }

    #[test]
    fn only_store_links_open() {
        assert!(is_store_link("steam://rungameid/620"));
        assert!(is_store_link("com.epicgames.launcher://apps/abc%3Adef?action=launch&silent=true"));
        assert!(is_store_link("uplay://launch/635"));
        assert!(!is_store_link(r"C:\Windows\System32\calc.exe"));
        assert!(!is_store_link("file:///C:/Windows/System32/calc.exe"));
        assert!(!is_store_link("ms-msdt://whatever"));
        assert!(!is_store_link(r"steam://..\..\x"));
        assert!(is_app_id(r"shell:AppsFolder\Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App"));
        assert!(!is_app_id(r"shell:AppsFolder\..\..\cmd.exe"));
        assert!(!is_app_id("C:/evil.exe"));
    }
}
