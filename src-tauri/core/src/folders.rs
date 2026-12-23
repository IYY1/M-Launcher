//! الفحص العام: يلقى الألعاب اللي مو من متجر (منزلة من أي مكان).
//!
//! ثلاث مصادر:
//! 1. فحص مجلدات الأقراص، ونعرف إن المجلد لعبة من ملفات محركها (Unity، Unreal، ...).
//! 2. مجلدات البرامج المثبتة (قائمة «إزالة البرامج»)، وين ما كانت.
//! 3. قائمة الألعاب اللي ويندوز نفسه تعرف عليها (GameConfigStore). هذي ما فيها إلا لعبة اشتغلت مرة،
//!    فهي آخر حل: اللعبة لازم تنلقط قبل ما يشغلها.

use crate::game::{Game, LaunchTarget, TimeToBeat};
use crate::util;
use std::fs;
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// كم مستوى ننزل تحت كل مجلد في جذر القرص. 2 يغطي `D:\Games\اللعبة` و `D:\اللعبة`.
const DEPTH: u32 = 2;

/// أصغر حجم لملف exe نفتحه عشان نشوف إذا هو لعبة في ملف واحد.
const SINGLE_FILE_MIN: u64 = 30 * 1024 * 1024;

/// مجلدات في جذر القرص ما فيها ألعاب، أو فحصها بطيء.
const SKIP_ROOT: [&str; 16] = [
    "windows",
    "programdata",
    "users",
    "recovery",
    "perflogs",
    "msocache",
    "system volume information",
    "documents and settings",
    "config.msi",
    "intel",
    "amd",
    "nvidia",
    "drivers",
    "onedrivetemp",
    "xboxgames",
    "windowsapps",
];

/// ملفات exe مو هي اللعبة نفسها.
const JUNK_EXE: [&str; 18] = [
    "unins",
    "crash",
    "setup",
    "install",
    "redist",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "dotnet",
    "prereq",
    "helper",
    "updater",
    "report",
    "easyanticheat",
    "beservice",
    "qtwebengine",
    "notification",
    "cefprocess",
];

/// مكتبات (بداية اسم ملف dll) وجودها جنب exe يدل إنها لعبة حتى لو ما عرفنا المحرك:
/// مكتبات المتاجر، الصوت والفيديو حق الألعاب، وتقنيات رفع الفريمات.
const GAME_LIBS: [&str; 16] = [
    "steam_api",
    "eossdk",
    "galaxy",
    "fmod",
    "bink",
    "oo2core",
    "physx",
    "gfsdk",
    "nvngx_dlss",
    "libxess",
    "ffx_",
    "amd_fidelityfx",
    "sl.interposer",
    "discord_game_sdk",
    "openvr_api",
    "love.dll",
];

/// مجلدات تقنية داخل مجلد اللعبة. ننزل فيها بدون ما تنحسب من العمق، وما ناخذ اسم اللعبة منها.
const TECHNICAL: [&str; 16] = [
    "bin",
    "bin64",
    "bin32",
    "binaries",
    "win64",
    "win32",
    "x64",
    "x86",
    "game",
    "retail",
    "live",
    "_retail_",
    "_classic_",
    "_classic_era_",
    "_ptr_",
    "_beta_",
];

/// مجلدات تجميع: ننزل فيها بدون ما تنحسب من العمق (مثل `HoYoPlay\games\اللعبة` و `D:\ملفاتي\Games\RPG\اللعبة`).
const COLLECTIONS: [&str; 6] = ["games", "my games", "pc games", "الألعاب", "العاب", "ألعاب"];

/// لانشرات المتاجر نفسها: فيها ملفات محرك ألعاب بس هي مو ألعاب.
const LAUNCHERS: [&str; 17] = [
    "epicgameslauncher.exe",
    "upc.exe",
    "ubisoftconnect.exe",
    "uplay.exe",
    "steam.exe",
    "galaxyclient.exe",
    "eadesktop.exe",
    "origin.exe",
    "battle.net.exe",
    "battle.net launcher.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "riotclientcrashhandler.exe",
    "rockstarservice.exe",
    "socialclubhelper.exe",
    "nwstreamsrv.exe",
    "playnite.desktopapp.exe",
];

fn is_launcher(exe: &Path) -> bool {
    exe.file_name()
        .is_some_and(|n| LAUNCHERS.contains(&n.to_string_lossy().to_lowercase().as_str()))
}

/// لعبة Godot في ملف exe واحد: بيانات اللعبة مدموجة داخل الملف في قسم اسمه `pck`.
/// كذا تجي ألعاب كثيرة من itch.io (مثل Buckshot Roulette) بدون أي ملف جنبها.
fn is_single_file_game(exe: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 4096];
    let Ok(read) = fs::File::open(exe).and_then(|mut f| f.read(&mut head)) else {
        return false;
    };
    let head = &head[..read];
    let u16_at = |at: usize| head.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let Some(pe) = head.get(0x3C..0x40).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    else {
        return false;
    };
    if head.get(pe..pe + 4) != Some(b"PE\0\0") {
        return false;
    }
    let (Some(sections), Some(optional)) = (u16_at(pe + 6), u16_at(pe + 20)) else {
        return false;
    };
    let table = pe + 24 + optional;
    (0..sections).any(|i| head.get(table + i * 40..table + i * 40 + 8) == Some(b"pck\0\0\0\0\0"))
}

struct Listing {
    /// (الاسم بأحرف صغيرة، الحجم، الاسم الأصلي)
    files: Vec<(String, u64, String)>,
    /// (الاسم بأحرف صغيرة، المسار)
    dirs: Vec<(String, PathBuf)>,
}

fn list(dir: &Path) -> Option<Listing> {
    let mut listing = Listing {
        files: Vec::new(),
        dirs: Vec::new(),
    };
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let original = entry.file_name().to_string_lossy().into_owned();
        let name = original.to_lowercase();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            listing.dirs.push((name, entry.path()));
        } else {
            listing.files.push((name, meta.len(), original));
        }
    }
    Some(listing)
}

impl Listing {
    fn has_file(&self, name: &str) -> bool {
        self.files.iter().any(|(f, _, _)| f == name)
    }

    fn has_dir(&self, name: &str) -> bool {
        self.dirs.iter().any(|(d, _)| d == name)
    }

    /// ملفات exe (بأسمائها الأصلية) بدون الأدوات المساعدة وأكبر من `min_size`، الأكبر أول.
    fn exes_over(&self, min_size: u64) -> Vec<&str> {
        let mut exes: Vec<(&str, u64)> = self
            .files
            .iter()
            .filter(|(f, size, _)| {
                *size >= min_size && f.ends_with(".exe") && !JUNK_EXE.iter().any(|j| f.contains(j))
            })
            .map(|(_, size, original)| (original.as_str(), *size))
            .collect();
        exes.sort_by_key(|a| std::cmp::Reverse(a.1));
        exes.into_iter().map(|(f, _)| f).collect()
    }

    fn exes(&self) -> Vec<&str> {
        self.exes_over(0)
    }
}

/// إذا المجلد لعبة، يرجع اسم ملف exe اللي يشغلها (نسبة للمجلد).
fn game_exe(dir: &Path, l: &Listing) -> Option<PathBuf> {
    let exes = l.exes();
    let stem = |exe: &str| exe.to_lowercase().trim_end_matches(".exe").to_string();

    // Unity: UnityPlayer.dll ومجلد <الاسم>_Data جنب <الاسم>.exe
    if l.has_file("unityplayer.dll") {
        let exe = exes
            .iter()
            .find(|e| l.has_dir(&format!("{}_data", stem(e))))
            .or(exes.first())?;
        return Some(dir.join(exe));
    }

    // Unreal: مجلد Engine ومجلد مشروع فيه Binaries\Win64
    if l.has_dir("engine") {
        for (name, path) in &l.dirs {
            if name == "engine" {
                continue;
            }
            let bin = path.join("Binaries").join("Win64");
            if !bin.is_dir() {
                continue;
            }
            if let Some(top) = exes.first() {
                return Some(dir.join(top));
            }
            let inner = list(&bin)?;
            let inner_exes = inner.exes();
            let exe = inner_exes
                .iter()
                .find(|e| e.to_lowercase().contains("shipping"))
                .or(inner_exes.first())?;
            return Some(bin.join(exe));
        }
    }

    // نفضل الملف اللي اسمه يشبه اسم مجلد اللعبة (deadlock.exe في Deadlock)، وإلا الأكبر.
    let alnum = |s: &str| -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() };
    let wanted = alnum(&folder_name(&game_root(&dir.join("x.exe"))));
    let first = exes
        .iter()
        .find(|e| {
            let s = alnum(&stem(e));
            s.len() >= 3 && !wanted.is_empty() && (wanted.contains(&s) || s.contains(&wanted))
        })
        .or(exes.first())?;

    // Godot: ملف pck بنفس اسم exe
    if let Some(exe) = exes.iter().find(|e| l.has_file(&format!("{}.pck", stem(e)))) {
        return Some(dir.join(exe));
    }

    // Ren'Py
    if l.has_dir("renpy") && l.has_dir("game") {
        return Some(dir.join(first));
    }

    // RPG Maker
    if let Some(game_exe) = exes.iter().find(|e| e.eq_ignore_ascii_case("game.exe"))
        && (l.has_dir("www")
            || (l.has_dir("js") && l.has_dir("data") && l.has_file("package.json"))
            || l.files.iter().any(|(f, _, _)| f.starts_with("rgss") || f.starts_with("game.rgss")))
    {
        return Some(dir.join(game_exe));
    }

    // GameMaker
    if l.has_file("data.win") {
        return Some(dir.join(first));
    }

    // محرك ما عرفناه، بس جنب exe مكتبة ما تجي إلا مع الألعاب.
    let has_game_lib = l
        .files
        .iter()
        .any(|(f, _, _)| f.ends_with(".dll") && GAME_LIBS.iter().any(|lib| f.starts_with(lib)));
    if has_game_lib {
        return Some(dir.join(first));
    }

    None
}

/// `root`: مجلد اللعبة، أو None للعبة اللي هي ملف exe واحد في مجلد مشترك مثل Downloads.
fn external_game(name: String, root: Option<&Path>, exe: &Path) -> Game {
    Game {
        id: util::path_id(exe),
        name,
        platform: "external".into(),
        platform_id: exe.to_string_lossy().into_owned(),
        install_path: root.map(|r| r.to_string_lossy().into_owned()),
        installed: true,
        cover_path: None,
        launch: Some(LaunchTarget::exe(exe)),
        time_to_beat: TimeToBeat::default(),
        cover_fallback: None,
        alternatives: Vec::new(),
        last_played: None,
        ownership: None,
        owner: None,
    }
}

/// مجلدات عامة فيها ألعاب كثير: مو اسم لعبة.
const SHARED_FOLDERS: [&str; 9] = ["games", "game", "downloads", "desktop", "documents", "program files", "program files (x86)", "steamlibrary", "epic games"];

/// اسم مجلد شكله تقني (نسخة ويندوز، أو بورت) مو اسم اللعبة. دالة صافية.
fn technical_name(name: &str) -> bool {
    let n = name.to_lowercase();
    ["-windows", "_windows", " windows", "-win64", "_win64", "-win32", "-x64", "_x64", "-pc", "-portable", "-release"].iter().any(|s| n.ends_with(s))
        || ["windows", "win64", "win32", "x64", "pc", "portable", "release"].contains(&n.as_str())
}

/// أسماء جروبات ونسخ تنحط في آخر اسم المجلد ("-RUNE") أو بين أقواس. مو جزء من اسم اللعبة.
const RELEASE_TAGS: [&str; 30] = [
    "rune", "codex", "skidrow", "plaza", "flt", "tenoke", "doge", "empress", "reloaded", "prophet", "darksiders", "tinyiso",
    "hoodlum", "cpy", "razor1911", "kaos", "chronos", "ali213", "3dm", "elamigos", "fitgirl", "dodi", "p2p", "gog", "insaneramzes",
    "simplex", "anomaly", "onlinefix", "repack", "portable",
];

/// كلمة رقم إصدار: v1.10، 1.2.3، v2 ... دالة صافية.
fn is_version(word: &str) -> bool {
    let w = word.to_lowercase();
    let body = w.strip_prefix('v').unwrap_or(&w);
    let body = body.trim_end_matches(|c: char| c.is_ascii_lowercase());
    if body.is_empty() || !body.chars().all(|c| c.is_ascii_digit() || c == '.') || !body.starts_with(|c: char| c.is_ascii_digit()) {
        return false;
    }
    w.starts_with('v') || body.contains('.')
}

/// اسم لعبة نظيف من اسم مجلد فوضوي: «Elden.Ring.v1.10-RUNE» -> «Elden Ring»،
/// «Cyberpunk 2077 [FitGirl Repack]» -> «Cyberpunk 2077». الأسماء العادية تظل مثل ما هي. دالة صافية.
pub fn clean_name(raw: &str) -> String {
    // الأقواس وما بداخلها
    let mut s = String::new();
    let mut depth = 0u32;
    for c in raw.chars() {
        match c {
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => s.push(c),
            _ => {}
        }
    }
    // اسم بأسلوب النسخ: كلمات بينها نقاط أو شرطات تحتية بدل مسافات
    let release_style = !s.trim().contains(' ') && s.split(['.', '_']).filter(|p| p.len() >= 3).count() >= 2;
    // جروب في الآخر بعد شرطة: "-RUNE"
    if let Some(i) = s.rfind('-') {
        let tail = s[i + 1..].trim().to_lowercase();
        let known = RELEASE_TAGS.contains(&tail.as_str());
        let caps = s[i + 1..].trim().chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && tail.len() >= 3;
        if !tail.is_empty() && !tail.contains(' ') && (known || (release_style && caps)) {
            s.truncate(i);
        }
    }
    if release_style {
        // النقطة بين رقمين تظل (رقم إصدار مثل 1.10، وينشال بعدين كله)
        let chars: Vec<char> = s.chars().collect();
        s = chars
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let between_digits = i > 0 && i + 1 < chars.len() && chars[i - 1].is_ascii_digit() && chars[i + 1].is_ascii_digit();
                if c == '_' || (c == '.' && !between_digits) { ' ' } else { c }
            })
            .collect();
    } else {
        s = s.replace('_', " ");
    }
    // كلمات الإصدار والنسخ: v1.10، Build 12345، Update 3، Repack، Portable، MULTi12
    let words: Vec<&str> = s.split_whitespace().collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut skip_number = false;
    for w in words {
        let lower = w.to_lowercase();
        if skip_number && lower.chars().all(|c| c.is_ascii_digit() || c == '.') {
            skip_number = false;
            continue;
        }
        skip_number = false;
        if lower == "build" || lower == "update" {
            skip_number = true;
            continue;
        }
        if is_version(w) || RELEASE_TAGS.contains(&lower.as_str()) || lower == "proper" || (lower.starts_with("multi") && lower[5..].chars().all(|c| c.is_ascii_digit())) {
            continue;
        }
        kept.push(w);
    }
    let out = kept.join(" ").trim_matches(|c: char| c == '-' || c == ' ').to_string();
    if out.is_empty() { raw.trim().to_string() } else { out }
}

/// اسم اللعبة من مجلدها. لو المجلد اسمه تقني (مثل «bbport-windows»)، أو المجلد اللي فوقه هو مجلد التثبيت
/// (فيه برنامج الإزالة unins000.exe)، ناخذ اسم اللي فوق (مثل «Bloodborne»).
fn game_name(root: &Path) -> String {
    let own = folder_name(root);
    let Some(parent) = root.parent().filter(|p| p.parent().is_some()) else { return clean_name(&own) };
    let parent_name = folder_name(parent);
    if parent_name.is_empty() || SHARED_FOLDERS.contains(&parent_name.to_lowercase().as_str()) {
        return clean_name(&own);
    }
    let installer_root = list(parent).is_some_and(|l| l.files.iter().any(|(f, _, _)| f.starts_with("unins") && f.ends_with(".exe")));
    clean_name(if installer_root || technical_name(&own) { &parent_name } else { &own })
}

/// ملف تشغيل في مجلد اللعبة نفسه اسمه اسم اللعبة: «Play <اللعبة>.exe» (يشغلها على طول) أول، بعده
/// «<اللعبة>.exe». عشان ما ناخذ أداة كبيرة من مجلد bin بالغلط.
fn named_exe(root: &Path, name: &str) -> Option<PathBuf> {
    let alnum = |s: &str| -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() };
    let wanted = alnum(name);
    if wanted.len() < 3 {
        return None;
    }
    let listing = list(root)?;
    let exes = listing.exes();
    let stem = |e: &str| alnum(e.to_lowercase().trim_end_matches(".exe"));
    let play = format!("play{wanted}");
    exes.iter()
        .find(|e| stem(e) == play)
        .or_else(|| exes.iter().find(|e| stem(e) == wanted))
        .map(|e| root.join(e))
}

fn folder_name(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `known`: مسارات (من `util::norm`) ألعاب عرفناها من المتاجر، عشان ما تتكرر.
fn scan_dir(dir: &Path, depth: u32, known: &[String], found: &mut Vec<Game>) {
    scan_level(dir, depth, 3, known, found);
}

/// `technical`: كم مجلد تقني باقي نقدر ننزل فيه بدون ما ينقص العمق.
fn scan_level(dir: &Path, depth: u32, technical: u32, known: &[String], found: &mut Vec<Game>) {
    let here = util::norm(dir);
    if known.iter().any(|k| util::is_inside(&here, k)) {
        return;
    }
    let Some(listing) = list(dir) else {
        return;
    };
    // مجلد لانشر متجر (Steam نفسه مثلاً): مو لعبة، وألعابه نعرفها من المتجر.
    if listing.files.iter().any(|(f, _, _)| LAUNCHERS.contains(&f.as_str())) {
        return;
    }
    if let Some(exe) = game_exe(dir, &listing).filter(|exe| !is_launcher(exe)) {
        let root = game_root(&exe);
        let name = game_name(&root);
        let exe = named_exe(&root, &name).unwrap_or(exe);
        found.push(external_game(name, Some(&root), &exe));
        return;
    }
    // ألعاب الملف الواحد المرمية في مجلد مشترك (Downloads، سطح المكتب).
    // محرك Godot لحاله فوق 30 ميجا، فما نفتح الملفات الصغيرة (فتح كل exe يبطّي الفحص).
    for exe in listing.exes_over(SINGLE_FILE_MIN) {
        let path = dir.join(exe);
        if is_single_file_game(&path) {
            let name = crate::external::suggest_game_name(path.to_string_lossy().into_owned());
            found.push(external_game(name, None, &path));
        }
    }
    for (name, path) in &listing.dirs {
        if name.starts_with('.') || name.starts_with('$') || name == "steamapps" || name == "node_modules" {
            continue;
        }
        if (TECHNICAL.contains(&name.as_str()) || COLLECTIONS.contains(&name.as_str())) && technical > 0 {
            scan_level(path, depth, technical - 1, known, found);
        } else if depth > 0 {
            scan_level(path, depth - 1, technical, known, found);
        }
    }
}

fn drives() -> Vec<PathBuf> {
    ('C'..='Z')
        .map(|letter| PathBuf::from(format!("{letter}:\\")))
        .filter(|root| root.is_dir())
        .collect()
}

/// المجلدات اللي نبدأ منها الفحص.
fn roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for drive in drives() {
        let Some(listing) = list(&drive) else {
            continue;
        };
        for (name, path) in listing.dirs {
            if !SKIP_ROOT.contains(&name.as_str()) && !name.starts_with('$') && !name.starts_with('.') {
                roots.push(path);
            }
        }
    }
    // الأماكن اللي ينزل فيها الواحد لعبة جاهزة.
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for sub in ["Desktop", "Downloads", "Documents", "Games"] {
            roots.push(home.join(sub));
        }
    }
    // ونفسها لو منقولة (سطح المكتب في OneDrive، أو التنزيلات في قرص ثاني).
    if let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders") {
        for value in ["Desktop", "{374DE290-123F-4565-9164-39C4925E467B}", "Personal"] {
            if let Ok(dir) = key.get_value::<String, _>(value) {
                roots.push(PathBuf::from(dir));
            }
        }
    }
    let mut seen = Vec::new();
    roots.retain(|r| {
        let key = util::norm(r);
        let fresh = key.len() > 3 && !seen.contains(&key);
        seen.push(key);
        fresh
    });
    roots
}

/// مجلدات البرامج المثبتة من قائمة «إزالة البرامج»: اللعبة اللي لها برنامج تثبيت تنلقط وين ما حطها.
fn installed_program_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (hive, root) in [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    ] {
        let Ok(key) = RegKey::predef(hive).open_subkey(root) else { continue };
        for sub in key.enum_keys().flatten() {
            let Ok(entry) = key.open_subkey(&sub) else { continue };
            let read = |name: &str| entry.get_value::<String, _>(name).ok();
            let dir = read("InstallLocation")
                .map(|d| PathBuf::from(d.trim().trim_matches('"').trim_end_matches('\\')))
                .filter(|d| !d.as_os_str().is_empty())
                .or_else(|| uninstaller_dir(&read("UninstallString")?));
            if let Some(dir) = dir.filter(|d| can_be_a_game_folder(d)) {
                out.push(dir);
            }
        }
    }
    out
}

/// `"D:\Stuff\Game\unins000.exe" /x` -> `D:\Stuff\Game` (برامج الإزالة اللي داخل مجلد اللعبة بس). دالة صافية.
fn uninstaller_dir(uninstall: &str) -> Option<PathBuf> {
    let end = uninstall.to_ascii_lowercase().find(".exe")? + 4;
    let exe = PathBuf::from(uninstall.get(..end)?.trim().trim_matches('"'));
    exe.file_name()?.to_string_lossy().to_ascii_lowercase().starts_with("unins").then(|| exe.parent().map(PathBuf::from))?
}

/// مو مجلد عام (مثل Program Files أو جذر قرص)، ولا من ويندوز، ولا برنامج في AppData (مثل Medal:
/// فيه ملفات شكلها شكل لعبة وهو مسجّل شاشة). دالة صافية.
fn can_be_a_game_folder(dir: &Path) -> bool {
    let norm = util::norm(dir);
    let name = folder_name(dir).to_lowercase();
    norm.len() > 3 && !SHARED_FOLDERS.contains(&name.as_str()) && !COLLECTIONS.contains(&name.as_str()) && !norm.contains(r"\windows\") && !norm.contains(r"\programdata\") && !norm.contains(r"\appdata\")
}

/// بصمة المجلدات اللي تنزل فيها الألعاب: المجلد -> (آخر تعديل، أسماء اللي فيه من مجلدات و exe).
pub type Seen = std::collections::HashMap<PathBuf, (std::time::SystemTime, Vec<String>)>;

/// هل نزل أو انشال مجلد (أو ملف exe) من آخر مرة؟ رخيص: ما نقرا المجلد إلا لو تغيّر وقته.
/// ما نستخدم مراقب ويندوز هنا، لأنه يمسك المجلد وما يخلي القرص الخارجي ينفصل.
pub fn changed(seen: &mut Seen) -> bool {
    let mut dirs = drives();
    dirs.extend(roots());
    changed_in(&dirs, seen)
}

fn changed_in(dirs: &[PathBuf], seen: &mut Seen) -> bool {
    let first = seen.is_empty();
    let mut changed = false;
    for dir in dirs {
        let Ok(at) = fs::metadata(dir).and_then(|m| m.modified()) else { continue };
        if seen.get(dir).is_some_and(|(old, _)| *old == at) {
            continue;
        }
        let Some(listing) = list(dir) else { continue };
        let mut names: Vec<String> = listing.dirs.into_iter().map(|(n, _)| n).collect();
        names.extend(listing.files.into_iter().map(|(n, _, _)| n).filter(|n| n.ends_with(".exe")));
        names.sort();
        if seen.get(dir).is_none_or(|(_, old)| *old != names) {
            changed = true;
        }
        seen.insert(dir.clone(), (at, names));
    }
    changed && !first
}

/// الألعاب اللي ويندوز تعرف عليها لما اشتغلت (Game Bar يسجلها هنا).
fn windows_known_exes() -> Vec<PathBuf> {
    let Ok(children) =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"System\GameConfigStore\Children")
    else {
        return Vec::new();
    };
    children
        .enum_keys()
        .flatten()
        .filter_map(|id| {
            let path: String = children.open_subkey(id).ok()?.get_value("MatchedExeFullPath").ok()?;
            Some(PathBuf::from(path))
        })
        .collect()
}

/// جذر اللعبة من مسار exe: نطلع فوق المجلدات التقنية مثل `Binaries\Win64`.
fn game_root(exe: &Path) -> PathBuf {
    let mut dir = exe.parent().unwrap_or(exe).to_path_buf();
    while TECHNICAL.contains(&folder_name(&dir).to_lowercase().as_str()) {
        match dir.parent() {
            Some(parent) if parent.parent().is_some() => dir = parent.to_path_buf(),
            _ => break,
        }
    }
    dir
}

/// يفحص مجلد واحد يختاره المستخدم (مثل `D:\Games`).
pub fn detect_in(root: &Path) -> Vec<Game> {
    let mut found = Vec::new();
    scan_dir(root, DEPTH, &[], &mut found);
    found
}

pub fn detect(known: &[String]) -> Vec<Game> {
    let mut found = Vec::new();
    for root in roots() {
        scan_dir(&root, DEPTH, known, &mut found);
    }
    for dir in installed_program_dirs() {
        let here = util::norm(&dir);
        let covered = found.iter().any(|g| {
            let exe = util::norm(Path::new(&g.platform_id));
            util::is_inside(&exe, &here) || g.install_path.as_deref().is_some_and(|p| util::is_inside(&here, &util::norm(Path::new(p))))
        });
        if !covered {
            scan_dir(&dir, 1, known, &mut found);
        }
    }

    let windows_dir = std::env::var_os("SystemRoot")
        .map(|p| util::norm(Path::new(&p)))
        .unwrap_or_else(|| r"c:\windows".into());
    for exe in windows_known_exes() {
        if !exe.is_file() {
            continue;
        }
        let exe_norm = util::norm(&exe);
        let root = game_root(&exe);
        let root_norm = util::norm(&root);
        let covered = is_launcher(&exe)
            || util::is_inside(&exe_norm, &windows_dir)
            || exe_norm.contains(r"\steamapps\")
            || exe_norm.contains(r"\windowsapps\")
            || known.iter().any(|k| util::is_inside(&exe_norm, k))
            || found.iter().any(|g: &Game| {
                g.install_path
                    .as_deref()
                    .is_some_and(|p| util::is_inside(&exe_norm, &util::norm(Path::new(p))))
            })
            // لازم يكون شكله لعبة بعد، لأن ويندوز أحياناً يسجل برامج عادية.
            || list(&root).is_none_or(|l| game_exe(&root, &l).is_none())
            || root_norm.len() <= 3;
        if !covered {
            found.push(external_game(folder_name(&root), Some(&root), &exe));
        }
    }

    let mut seen = Vec::new();
    found.retain(|g| {
        let fresh = !seen.contains(&g.id);
        seen.push(g.id.clone());
        fresh
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mesh-folders-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path, size: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0u8; size]).unwrap();
    }

    fn scan(root: &Path, known: &[String]) -> Vec<(String, String)> {
        let mut found = Vec::new();
        scan_dir(root, DEPTH, known, &mut found);
        let mut out: Vec<_> = found
            .into_iter()
            .map(|g| {
                let exe = Path::new(&g.platform_id).file_name().unwrap().to_string_lossy().to_lowercase();
                (g.name, exe)
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn cleans_messy_folder_names_but_keeps_real_ones() {
        for (raw, want) in [
            ("Elden.Ring.v1.10-RUNE", "Elden Ring"),
            ("Cyberpunk 2077 [FitGirl Repack]", "Cyberpunk 2077"),
            ("Game_Name_v1.2.3_Portable", "Game Name"),
            ("Baldurs.Gate.3.Build.12345-GOG", "Baldurs Gate 3"),
            ("Hades II (v1.0)", "Hades II"),
            ("Some Game v2 MULTi12-ElAmigos", "Some Game"),
            ("Hollow Knight", "Hollow Knight"),
            ("S.T.A.L.K.E.R.", "S.T.A.L.K.E.R."),
            ("Half-Life 2", "Half-Life 2"),
            ("Spider-Man Remastered", "Spider-Man Remastered"),
            ("DOOM-ETERNAL", "DOOM-ETERNAL"),
            ("Bloodborne", "Bloodborne"),
            ("2064 Read Only Memories", "2064 Read Only Memories"),
        ] {
            assert_eq!(clean_name(raw), want, "{raw}");
        }
    }

    #[test]
    fn port_inside_an_installer_folder_gets_the_real_name_and_exe() {
        let root = std::env::temp_dir().join(format!("mesh-port-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        // D:\Games\Bloodborne\unins000.exe و bbport-windows\{Bloodborne.exe, Play Bloodborne.exe, bin\bb-probe.exe}
        let game = root.join("Bloodborne");
        touch(&game.join("unins000.exe"), 500);
        let port = game.join("bbport-windows");
        touch(&port.join("Bloodborne.exe"), 3000);
        touch(&port.join("Play Bloodborne.exe"), 100);
        touch(&port.join("bin").join("bb-probe.exe"), 17000);
        touch(&port.join("bin").join("steam_api64.dll"), 100);
        assert_eq!(scan(&root, &[]), vec![("Bloodborne".to_string(), "play bloodborne.exe".to_string())]);
        assert!(technical_name("bbport-windows") && technical_name("Win64") && !technical_name("Hollow Knight"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn recognises_engines_and_ignores_normal_apps() {
        let root = temp("engines");

        let unity = root.join("Garden Galaxy");
        touch(&unity.join("UnityPlayer.dll"), 10);
        touch(&unity.join("UnityCrashHandler64.exe"), 900);
        touch(&unity.join("GardenGalaxy.exe"), 50);
        touch(&unity.join("GardenGalaxy_Data").join("app.info"), 1);

        let unreal = root.join("Stray");
        touch(&unreal.join("Engine").join("x"), 1);
        touch(&unreal.join("Hk_project").join("Binaries").join("Win64").join("Stray-Win64-Shipping.exe"), 99);
        touch(&unreal.join("Stray.exe"), 5);

        let godot = root.join("Games").join("Dome");
        touch(&godot.join("dome.exe"), 5);
        touch(&godot.join("dome.pck"), 5);

        let generic = root.join("Games").join("Some Game");
        touch(&generic.join("steam_api64.dll"), 5);
        touch(&generic.join("unins000.exe"), 500);
        touch(&generic.join("play.exe"), 20);

        let app = root.join("Notepad++");
        touch(&app.join("notepad++.exe"), 100);

        // لانشر متجر: فيه ملفات Unreal بس مو لعبة.
        let launcher = root.join("Launcher");
        touch(&launcher.join("Engine").join("x"), 1);
        touch(&launcher.join("Portal").join("Binaries").join("Win64").join("EpicGamesLauncher.exe"), 9);

        // لعبة Godot في ملف واحد مرمية في مجلد مشترك، وجنبها برنامج عادي.
        let downloads = root.join("Downloads");
        let mut pe = vec![0u8; SINGLE_FILE_MIN as usize];
        pe[0x3C] = 0x80;
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        pe[0x86] = 2; // قسمين
        pe[0x94] = 0xF0; // حجم الترويسة الاختيارية
        let table = 0x80 + 24 + 0xF0;
        pe[table..table + 5].copy_from_slice(b".text");
        pe[table + 40..table + 43].copy_from_slice(b"pck");
        fs::create_dir_all(&downloads).unwrap();
        fs::write(downloads.join("Buckshot Roulette.exe"), &pe).unwrap();
        pe[table + 40..table + 45].copy_from_slice(b".data");
        fs::write(downloads.join("SomeTool.exe"), &pe).unwrap();

        assert_eq!(
            scan(&root, &[]),
            vec![
                ("Buckshot Roulette".to_string(), "buckshot roulette.exe".to_string()),
                ("Dome".to_string(), "dome.exe".to_string()),
                ("Garden Galaxy".to_string(), "gardengalaxy.exe".to_string()),
                ("Some Game".to_string(), "play.exe".to_string()),
                ("Stray".to_string(), "stray.exe".to_string()),
            ]
        );

        // لعبة معروفة من متجر ما تتكرر.
        let known = vec![util::norm(&unity)];
        assert_eq!(scan(&root, &known).len(), 4);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn finds_games_before_they_ever_ran() {
        // مجلد تجميع ما ينحسب من العمق: `HoYoPlay\games\...` و `Stuff\Games\RPG\...`
        let root = temp("collections");
        let hoyo = root.join("HoYoPlay").join("games").join("Genshin Impact game");
        touch(&hoyo.join("UnityPlayer.dll"), 10);
        touch(&hoyo.join("GenshinImpact.exe"), 50);
        touch(&hoyo.join("GenshinImpact_Data").join("app.info"), 1);
        let deep = root.join("Games").join("RPG").join("Dome");
        touch(&deep.join("dome.exe"), 5);
        touch(&deep.join("dome.pck"), 5);
        assert_eq!(scan(&root, &[]).len(), 2);
        fs::remove_dir_all(&root).unwrap();

        assert_eq!(uninstaller_dir(r#""D:\A\B\C\Foo\unins000.exe" /SILENT"#), Some(PathBuf::from(r"D:\A\B\C\Foo")));
        assert_eq!(uninstaller_dir("MsiExec.exe /X{123}"), None);
        assert!(can_be_a_game_folder(Path::new(r"D:\A\Foo")));
        for general in [r"C:\Program Files", r"D:\", r"D:\Games", r"C:\Windows\Installer\x", r"C:\Users\x\AppData\Local\Medal"] {
            assert!(!can_be_a_game_folder(Path::new(general)), "{general}");
        }
    }

    #[test]
    fn notices_a_new_folder_but_not_a_new_document() {
        let root = temp("changed");
        fs::create_dir_all(root.join("Old Game")).unwrap();
        let dirs = [root.clone()];
        let mut seen = Seen::new();
        assert!(!changed_in(&dirs, &mut seen), "the first look is not a change");
        assert!(!changed_in(&dirs, &mut seen));
        std::thread::sleep(std::time::Duration::from_millis(20));
        touch(&root.join("notes.txt"), 1);
        assert!(!changed_in(&dirs, &mut seen));
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::create_dir_all(root.join("New Game")).unwrap();
        assert!(changed_in(&dirs, &mut seen));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn finds_game_root_above_technical_folders() {
        assert_eq!(
            game_root(Path::new(r"D:\Games\Foo\Binaries\Win64\Foo-Win64-Shipping.exe")),
            Path::new(r"D:\Games\Foo")
        );
        assert_eq!(game_root(Path::new(r"D:\Games\Foo\foo.exe")), Path::new(r"D:\Games\Foo"));
    }
}
