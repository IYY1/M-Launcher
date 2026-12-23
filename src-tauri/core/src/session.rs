//! قبل اللعب وبعده: خطة طاقة «أداء عالي» وقت اللعب، وبرامج تختارها تنقفل قبل اللعبة وترجع بعدها،
//! ونسخ ملفات الحفظ بعد كل جلسة. الإعدادات في `session-settings.json`.
//!
//! اللي غيّرناه ينحفظ في `session-state.json` أول ما نغيّره، فلو انقفل البرنامج فجأة نرجّعه أول ما يفتح.

use crate::util;
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::process::Command;

const SETTINGS: &str = "session-settings.json";
const STATE: &str = "session-state.json";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// خطة «أداء عالي» في ويندوز (موجودة في أغلب الأجهزة المكتبية).
const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// نسخ ملفات الحفظ بعد كل جلسة.
    pub backup_saves: bool,
    /// خطة طاقة «أداء عالي» وقت اللعب، وترجع اللي كانت بعدها.
    pub power_plan: bool,
    /// أسماء برامج تنقفل قبل اللعبة (مثل brave.exe) وترجع تفتح بعدها.
    pub close_apps: Vec<String>,
    /// حالتك في Discord: «يلعب X عن طريق MESH Launcher».
    pub discord: bool,
    /// إشعار ملخص بعد ما تخلص لعب (كم لعبت، والفريمات لو انقاست).
    pub summary: bool,
    /// Ctrl+Alt+M يفتح البرنامج (أو يخفيه) من أي مكان.
    pub shortcut: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { backup_saves: true, power_plan: false, close_apps: Vec::new(), discord: true, summary: true, shortcut: true }
    }
}

#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(default)]
struct State {
    /// خطة الطاقة اللي كانت قبل اللعب.
    previous_plan: Option<String>,
    /// البرامج اللي قفلناها (مسار الملف) عشان نرجّعها.
    closed: Vec<String>,
}

pub fn settings() -> Settings {
    util::read_json(SETTINGS).unwrap_or_default()
}

pub fn set_settings(settings: &Settings) -> Result<(), String> {
    util::write_json(SETTINGS, settings)
}

fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// رقم الخطة من سطر `powercfg /getactivescheme`. دالة صافية.
pub fn plan_guid(text: &str) -> Option<String> {
    text.split_whitespace()
        .find(|w| w.len() == 36 && w.chars().filter(|c| *c == '-').count() == 4)
        .map(|w| w.to_lowercase())
}

/// اسم ملف تشغيل البرنامج بدون مسار وبحروف صغيرة، وبـ .exe. دالة صافية.
pub fn exe_name(name: &str) -> String {
    let n = name.trim().to_lowercase();
    let n = n.rsplit(['\\', '/']).next().unwrap_or(&n).to_string();
    if n.ends_with(".exe") { n } else { format!("{n}.exe") }
}

/// اللعبة بدأت: نطبّق الإعدادات. نناديها مرة وحدة لكل جلسة (لو أكثر من لعبة، أول وحدة بس).
pub fn on_game_start() {
    let s = settings();
    let mut state: State = util::read_json(STATE).unwrap_or_default();
    if s.power_plan && state.previous_plan.is_none()
        && let Some(current) = run("powercfg", &["/getactivescheme"]).as_deref().and_then(plan_guid)
            && current != HIGH_PERFORMANCE && run("powercfg", &["/setactive", HIGH_PERFORMANCE]).is_some() {
                state.previous_plan = Some(current);
            }
    if !s.close_apps.is_empty() {
        let wanted: Vec<String> = s.close_apps.iter().map(|a| exe_name(a)).collect();
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
        let Ok(mut sys) = System::new() else { return };
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet));
        let mut paths: Vec<String> = Vec::new();
        for p in sys.processes().values() {
            let name = p.name().to_string_lossy().to_lowercase();
            if wanted.contains(&name)
                && let Some(path) = p.exe().map(|e| e.to_string_lossy().into_owned())
                    && !paths.contains(&path) {
                        paths.push(path);
                    }
        }
        for name in &wanted {
            // بدون /F: نطلب منه يقفل بهدوء مثل ما تضغط ×، عشان ما يضيع شي.
            let _ = run("taskkill", &["/IM", name]);
        }
        for p in paths {
            if !state.closed.contains(&p) {
                state.closed.push(p);
            }
        }
    }
    let _ = util::write_json(STATE, &state);
}

/// ما بقى ولا لعبة: نرجّع كل شي مثل ما كان. آمنة لو انطلبت أكثر من مرة.
pub fn on_all_closed() {
    let state: State = util::read_json(STATE).unwrap_or_default();
    if state.previous_plan.is_none() && state.closed.is_empty() {
        return;
    }
    if let Some(plan) = &state.previous_plan {
        let _ = run("powercfg", &["/setactive", plan]);
    }
    for path in &state.closed {
        // نفتحها عن طريق explorer عشان تشتغل مثل ما تفتحها انت.
        let _ = Command::new("explorer.exe").arg(path).creation_flags(CREATE_NO_WINDOW).spawn();
    }
    let _ = util::write_json(STATE, &State::default());
}

/// برنامج تقدر تختاره عشان ينقفل قبل اللعبة.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppChoice {
    /// الاسم اللي ينعرض (وصف البرنامج أو اسم الاختصار).
    pub name: String,
    /// اسم ملف التشغيل (مثل brave.exe).
    pub exe: String,
    /// "running" = مفتوح الحين، "desktop" = اختصار على سطح المكتب.
    pub source: String,
}

/// برامج ما نقترح قفلها: ويندوز نفسه، والبرنامج، وأدوات اللعب.
const NEVER_CLOSE: [&str; 13] = [
    "svchost.exe",
    "explorer.exe", "mesh-launcher.exe", "steam.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "presentmon.exe",
    "applicationframehost.exe", "systemsettings.exe", "textinputhost.exe", "claude.exe", "searchhost.exe", "shellexperiencehost.exe",
];

/// من مخرجات PowerShell (JSON)، بدون تكرار وبدون برامج ويندوز. دالة صافية.
pub fn parse_choices(json: &str) -> Vec<AppChoice> {
    let value: serde_json::Value = serde_json::from_str(json.trim()).unwrap_or_default();
    let items: Vec<serde_json::Value> = match value {
        serde_json::Value::Array(a) => a,
        v @ serde_json::Value::Object(_) => vec![v],
        _ => Vec::new(),
    };
    let mut out: Vec<AppChoice> = Vec::new();
    for item in items {
        let exe = exe_name(item.get("exe").and_then(|e| e.as_str()).unwrap_or_default());
        if exe == ".exe" || NEVER_CLOSE.contains(&exe.as_str()) || out.iter().any(|c| c.exe == exe) {
            continue;
        }
        let name = item.get("name").and_then(|n| n.as_str()).map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&exe).to_string();
        let source = item.get("source").and_then(|s| s.as_str()).unwrap_or("running").to_string();
        out.push(AppChoice { name, exe, source });
    }
    out.sort_by(|a, b| (a.source != "running").cmp(&(b.source != "running")).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

/// البرامج المفتوحة الحين (اللي لها نافذة) واختصارات سطح المكتب.
pub fn app_choices() -> Vec<AppChoice> {
    let script = r#"
$out = @()
Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Path } | ForEach-Object {
  $out += [pscustomobject]@{ name = $_.Description; exe = [IO.Path]::GetFileName($_.Path); source = 'running' }
}
$sh = New-Object -ComObject WScript.Shell
foreach ($d in [Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('CommonDesktopDirectory')) {
  Get-ChildItem $d -Filter *.lnk -ErrorAction SilentlyContinue | ForEach-Object {
    $t = $sh.CreateShortcut($_.FullName).TargetPath
    if ($t -like '*.exe') { $out += [pscustomobject]@{ name = $_.BaseName; exe = [IO.Path]::GetFileName($t); source = 'desktop' } }
  }
}
$out | ConvertTo-Json -Compress
"#;
    run("powershell", &["-NoProfile", "-NonInteractive", "-Command", script]).map(|o| parse_choices(&o)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_power_plan_guid() {
        assert_eq!(
            plan_guid("Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)").as_deref(),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e")
        );
        assert_eq!(plan_guid("nothing here"), None);
    }

    #[test]
    fn normalizes_app_names() {
        assert_eq!(exe_name("Brave"), "brave.exe");
        assert_eq!(exe_name(r"C:\Program Files\Discord\Discord.exe"), "discord.exe");
        assert_eq!(exe_name(" chrome.exe "), "chrome.exe");
    }

    #[test]
    fn lists_apps_without_windows_tools_or_duplicates() {
        let json = r#"[{"name":"Brave Browser","exe":"brave.exe","source":"running"},{"name":"","exe":"Discord.exe","source":"running"},{"name":"Windows Explorer","exe":"explorer.exe","source":"running"},{"name":"Brave","exe":"brave.exe","source":"desktop"},{"name":"OBS","exe":"obs64.exe","source":"desktop"}]"#;
        let apps = parse_choices(json);
        let exes: Vec<&str> = apps.iter().map(|a| a.exe.as_str()).collect();
        assert_eq!(exes, vec!["brave.exe", "discord.exe", "obs64.exe"]);
        assert_eq!(apps[1].name, "discord.exe");
        assert_eq!(parse_choices(r#"{"name":"OBS","exe":"obs64.exe","source":"desktop"}"#).len(), 1);
    }
}

