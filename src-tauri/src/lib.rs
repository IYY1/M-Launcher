//! طبقة رفيعة توصل الواجهة بالمنطق اللي في `core/`.

mod discord;
mod notify;
mod trophy;
mod steam_web;
mod epic_web;
mod rescue;
mod theme_icon;

use mesh_launcher_core::hardware::{self, Hardware};
use mesh_launcher_core::igdb::{self, Credentials};
use mesh_launcher_core::presets::{self, PresetView};
use mesh_launcher_core::{apply, diagnose, durations, estimate, measure, pcgw, external, game::Game, library, secrets};

/// يغيّر أيقونة البرنامج في شريط المهام وصينية النظام واختصارات ويندوز حسب الثيم المختار.
#[tauri::command]
fn set_app_icon(app: tauri::AppHandle, theme: String, accent: String) {
    theme_icon::set(&app, &theme, &accent);
}

/// آخر نتيجة فحص محفوظة، عشان الشبكة تطلع فوراً لما يفتح البرنامج.
#[tauri::command]
fn cached_library() -> Vec<Game> {
    library::cached()
}

/// يفحص الجهاز من جديد. async عشان ما يوقف الواجهة.
#[tauri::command(async)]
fn scan_library() -> Vec<Game> {
    library::scan()
}

/// يشغّل اللعبة، وبعدها يقيسها في الخلفية بـ PresentMon (إذا موجود) ويبلغ الواجهة لما يخلص.
#[tauri::command]
fn launch_game(app: tauri::AppHandle, id: String, platform: Option<String>) -> Result<(), String> {
    // القياس يصير من المراقب في الخلفية، لأي لعبة تنشغل من أي مكان.
    library::launch(&id, platform.as_deref())?;
    // لو Steam رفض يشغّلها (مثلاً مشاركة العائلة): نشغّلها من متجر ثاني هي مثبتة فيه
    // ونتذكر هالشي للمرة الجاية، وإذا ما فيه متجر ثاني، نسأل المستخدم يبدّل لحساب صاحبها.
    if platform.is_none() && library::preferred(&id).is_none()
        && let Some(game) = library::cached().into_iter().find(|g| g.id == id && g.installed) {
            std::thread::spawn(move || {
                use mesh_launcher_core::account_switch;
                if !account_switch::launch_refused(&game) {
                    return;
                }
                if let Some(alt) = game.alternatives.first() {
                    let result = mesh_launcher_core::launch::run(&alt.launch);
                    if result.is_ok() {
                        library::prefer(&game.id, &alt.platform);
                    }
                    let _ = app.emit("launched-instead", (game.name.clone(), alt.platform.clone(), result.err()));
                } else if let Some(target) = account_switch::owner_target(&game) {
                    let _ = app.emit("needs-switch", (game.id.clone(), target));
                }
            });
        }
    Ok(())
}

/// حسابات Steam اللي عندها هاللعبة، عشان المستخدم يختار قبل التشغيل. فاضي لغير Steam.
#[tauri::command(async)]
fn game_accounts(id: String) -> Vec<mesh_launcher_core::account_switch::Choice> {
    let Some(game) = library::cached().into_iter().find(|g| g.id == id && g.platform == "steam") else {
        return Vec::new();
    };
    mesh_launcher_core::account_switch::accounts_for(&game.platform_id)
}

/// قبل «ثبّت» للعبة Steam مو مثبتة: هل هي على حساب ثاني في السويتشر؟
#[tauri::command(async)]
fn switch_needed(id: String) -> Option<mesh_launcher_core::account_switch::Target> {
    let game = library::cached().into_iter().find(|g| g.id == id)?;
    mesh_launcher_core::account_switch::needed_before(&game)
}

/// يبدّل حساب Steam، وبعدها يشغّل اللعبة (أو يفتح تثبيتها).
/// لألعاب Steam المثبتة يمرّر `-applaunch <app_id>` مباشرة مع تشغيل Steam بدون تأخير ولا سباق توقيت.
#[tauri::command(async)]
fn switch_and_launch(id: String, account: u32) -> Result<(), String> {
    if let Some(game) = library::cached().into_iter().find(|g| g.id == id && g.platform == "steam" && g.installed) {
        if mesh_launcher_core::account_switch::switch_and_launch_steam(account, &game.platform_id)? {
            return Ok(());
        }
        return library::launch(&id, None);
    }
    mesh_launcher_core::account_switch::switch_to_and_wait(account)?;
    library::launch(&id, None)
}

/// قياسات اللعبة على هالجهاز، الأحدث آخر.
#[tauri::command]
fn game_measurements(id: String) -> Vec<measure::Session> {
    measure::sessions(&id)
}

#[tauri::command]
fn remove_game(id: String) -> Result<(), String> {
    library::remove(&id)
}

#[tauri::command]
fn suggest_game_name(path: String) -> String {
    external::suggest_game_name(path)
}

#[tauri::command]
fn add_external_game(path: String, name: String) -> Result<Game, String> {
    external::add_external_game(path, name)
}

/// هل مفاتيح IGDB محفوظة؟
#[tauri::command]
fn igdb_ready() -> bool {
    secrets::load().is_some()
}

/// يتأكد إن المفاتيح شغالة (يطلب توكن) قبل ما يحفظها في خزنة ويندوز.
#[tauri::command(async)]
fn save_igdb_keys(client_id: String, client_secret: String) -> Result<(), String> {
    let creds = Credentials {
        client_id,
        client_secret,
    };
    if creds.client_id.trim().is_empty() || creds.client_secret.trim().is_empty() {
        return Err(mesh_launcher_core::util::tr("اكتب الاثنين: Client ID و Client Secret", "Enter both: Client ID and Client Secret").into());
    }
    igdb::Client::connect(&igdb::Net, &creds)?;
    secrets::save(&creds)
}

#[tauri::command]
fn clear_igdb_keys() -> Result<(), String> {
    secrets::clear()
}

/// يكتب خطأ من الواجهة في السجل (أي أمر رجع خطأ).
#[tauri::command]
fn log_error(place: String, message: String) {
    mesh_launcher_core::errlog::log(&place, &message);
}

/// سجل الأخطاء كله.
#[tauri::command]
fn error_log() -> String {
    mesh_launcher_core::errlog::read()
}

#[tauri::command]
fn clear_error_log() -> Result<(), String> {
    mesh_launcher_core::errlog::clear()
}

/// يحفظ السجل في الملف اللي اخترته (مع نسخة البرنامج وويندوز). يرجع كم سطر.
#[tauri::command(async)]
fn export_error_log(app: tauri::AppHandle, path: String) -> Result<usize, String> {
    mesh_launcher_core::errlog::export(std::path::Path::new(&path), &app.package_info().version.to_string())
}

/// وين وصل تحديث أسعار قائمة الرغبات (null = ما فيه تحديث).
#[tauri::command]
fn wishlist_progress() -> Option<mesh_launcher_core::wishlist::Progress> {
    mesh_launcher_core::wishlist::progress()
}

/// يحفظ نسخة من بيانات البرنامج في الملف اللي اخترته. يرجع كم ملف دخل.
#[tauri::command(async)]
fn export_data_backup(path: String) -> Result<usize, String> {
    mesh_launcher_core::databackup::export(std::path::Path::new(&path))
}

/// يرجّع نسخة (ويحفظ الحالية قبلها). البرنامج لازم يعيد التشغيل بعدها.
#[tauri::command(async)]
fn import_data_backup(path: String) -> Result<usize, String> {
    mesh_launcher_core::databackup::import(std::path::Path::new(&path))
}

/// يعيد تشغيل البرنامج (بعد ما ترجع نسخة).
#[tauri::command]
fn restart_app(app: tauri::AppHandle) {
    app.restart();
}

/// ملفات خربت ورجعت من آخر نسخة سليمة (من آخر مرة سألنا).
#[tauri::command]
fn recovered_files() -> Vec<String> {
    mesh_launcher_core::util::take_recovered()
}

/// يجيب مدد الألعاب الناقصة أو القديمة ويرجع المكتبة محدثة (ويرسل تحديث فوري للواجهة مع كل دفعة).
/// HowLongToBeat وخادم المدد يشتغلون بدون أي إعداد، و IGDB ينضاف قبلهم إذا المستخدم حط مفاتيحه.
#[tauri::command(async)]
fn refresh_durations(app: tauri::AppHandle) -> Result<Vec<Game>, String> {
    let snapshot = library::cached();
    let app_covers = app.clone();
    let games_covers = snapshot.clone();
    std::thread::spawn(move || {
        mesh_launcher_core::store_meta::refresh_covers(&igdb::Net, &games_covers, &|| {
            library::reapply_durations();
            let _ = app_covers.emit("library-changed", 0usize);
        });
    });
    let creds = secrets::load();
    durations::refresh_with(&igdb::Net, creds.as_ref(), &snapshot, &|| {
        library::reapply_durations();
        let _ = app.emit("library-changed", 0usize);
    })?;
    Ok(library::reapply_durations())
}

/// المستخدم يصحح مدة القصة بيده. بدون قيمة يرجعها للجلب التلقائي.
#[tauri::command]
fn set_manual_duration(id: String, story: Option<f32>) -> Result<Vec<Game>, String> {
    durations::set_manual(&id, story)?;
    Ok(library::reapply_durations())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Device {
    hardware: Hardware,
    /// "low" | "mid" | "high"
    tier: String,
}

/// مواصفات الجهاز وفئته.
#[tauri::command]
fn device_info() -> Device {
    let hardware = hardware::detect();
    let tier = presets::tier_for(&hardware);
    Device { hardware, tier }
}

/// فهم اللعبة وإعداداتها المقترحة. للعبة بدون ملف يبني فهم تلقائي من ملفاتها،
/// فهو async لأنه ممكن يقرا مجلد كبير.
#[tauri::command(async)]
fn game_preset(id: String) -> Option<PresetView> {
    let game = library::cached().into_iter().find(|g| g.id == id)?;
    presets::for_game_or_auto(&game, &hardware::detect())
}

/// لغة رسائل البرنامج ("ar" أو "en"). الواجهة ترسلها كل ما تفتح وكل ما تتغير.
#[tauri::command]
fn set_language(lang: String) -> Result<(), String> {
    mesh_launcher_core::util::set_lang(&lang)
}

fn find_game(id: &str) -> Result<Game, String> {
    library::cached()
        .into_iter()
        .find(|g| g.id == id)
        .ok_or_else(|| mesh_launcher_core::util::tr("ما لقيت هاللعبة. جرب تحدّث القائمة.", "Couldn't find this game. Try refreshing the list.").to_string())
}

/// وش بيتغير في ملف اللعبة لو طبقنا (بدون ما يتغير شي). `mode`: quality أو performance.
#[tauri::command(async)]
fn settings_plan(id: String, mode: String) -> Result<apply::Plan, String> {
    Ok(apply::plan(&find_game(&id)?, &mode, hardware::detect().refresh.max(60)))
}

/// يطبق الإعدادات على ملف اللعبة، بعد نسخة احتياطية من الأصل.
#[tauri::command(async)]
fn apply_settings(id: String, mode: String) -> Result<apply::Plan, String> {
    apply::apply(&find_game(&id)?, &mode, hardware::detect().refresh.max(60))
}

/// يرجع ملف إعدادات اللعبة الأصلي.
#[tauri::command(async)]
fn restore_settings(id: String) -> Result<(), String> {
    apply::restore(&find_game(&id)?)
}

/// «ليش لعبتي تقطّع؟»: يفحص الجهاز للعبة معينة. async لأنه ياخذ قريب ثانية.
#[tauri::command(async)]
fn diagnose_game(id: String) -> Result<diagnose::Report, String> {
    let game = library::cached()
        .into_iter()
        .find(|g| g.id == id)
        .ok_or(mesh_launcher_core::util::tr("ما لقيت هاللعبة. جرب تحدّث القائمة.", "Couldn't find this game. Try refreshing the list."))?;
    let tier = presets::tier_for(&hardware::detect());
    let optimization = presets::for_game(&game, &tier).and_then(|p| p.optimization);
    Ok(diagnose::run(&game, optimization))
}

/// يجيب معلومات PCGamingWiki للألعاب اللي ما عندها (أول مرة كلها، بعدها الجديدة بس).
#[tauri::command(async)]
fn refresh_game_info() -> Result<usize, String> {
    let games = library::cached();
    let refs: Vec<&Game> = games.iter().collect();
    pcgw::refresh(&igdb::Net, &refs)
}

/// التوقع قبل التشغيل من متطلبات Steam وجدول قوة الكروت. None للعبة مو من Steam.
#[tauri::command(async)]
fn estimate_game(id: String) -> Result<Option<estimate::Estimate>, String> {
    let Some(game) = library::cached().into_iter().find(|g| g.id == id) else {
        return Ok(None);
    };
    if game.platform != "steam" {
        return Ok(None);
    }
    let hw = hardware::detect();
    let calibration = estimate::learned(&igdb::Net, &library::cached(), &hw.gpu, hw.height);
    estimate::for_steam_game(&igdb::Net, &game.platform_id, &hw.gpu, calibration)
}

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Emitter;

/// المراقب: يشتغل طول ما البرنامج مفتوح.
/// - **لحظي:** ويندوز يبلّغ أول ما يتغير ملف في مجلدات المتاجر (`live`)، فنعيد فحص المتاجر بس (سريع).
/// - **كل 5 ثواني:** أي لعبة من المكتبة انفتحت (من البرنامج أو Steam أو أي مكان) تنقاس مرة لكل تشغيل.
/// - **مجلد لعبة جديد برا المتاجر:** ينلقط خلال نص دقيقة، ونعيد الفحص كم مرة لين يكتمل نسخه.
/// - **كل ساعة:** فحص كامل احتياطي (يشمل الألعاب اللي برا المتاجر)، ويجيب المدد والمعلومات.
fn watcher(app: tauri::AppHandle) {
    use std::collections::HashSet;
    use std::time::{Duration, Instant};
    const FULL_SCAN: Duration = Duration::from_secs(3600);

    // البرنامج يسوي فحص كامل لما تفتح الواجهة، فالمراقب يبدأ عدّه من الحين.
    let mut last_full = Instant::now();
    let mut seen: HashSet<u32> = HashSet::new();
    let mut played: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    // آخر مرة شفنا كل لعبة شغالة، ينحفظ مع وقت اللعب.
    let mut seen_at: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    let mut idle_ticks = 0u32;
    let mut ticks: u64 = 0;
    // الألعاب اللي كانت شغالة لما فتح البرنامج: ننقيسها، بس ما نقفل النافذة عشانها (المستخدم فتحه قاصد).
    let mut first_pass = true;
    // جلسة لعب: من أول لعبة لين ما يبقى ولا لعبة (قبل اللعب وبعده، ونسخ ملفات الحفظ).
    let mut session_active = false;
    // اللعبة اللي معروضة في حالتك في Discord.
    let mut discord_game: Option<String> = None;
    let mut session_idle = 0u32;
    let mut session_games: Vec<Game> = Vec::new();
    // الجلسة: كم ثانية لعبت كل لعبة، وكم قياس كان لها قبل (عشان نعرف لو انقاست هالمرة).
    let mut session_secs: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    let mut session_measures: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    // التنزيلات والتحديثات آخر مرة، عشان نعرف اللي خلص.
    let mut last_downloads: Option<std::collections::BTreeMap<String, mesh_launcher_core::game::Download>> = None;
    // تنزيلات خلصت بس المكتبة للحين ما شافت اللعبة مثبتة: ننتظرها شوي (رقم اللعبة -> (تحديث؟، كم مرة شيكنا)).
    let mut finishing: std::collections::BTreeMap<String, (bool, u32)> = std::collections::BTreeMap::new();
    // أسعار قائمة الرغبات في الخلفية (لو صار لها أكثر من 6 ساعات) + تجهيز رادار التخفيضات بعد دقيقتين لما ما فيه لعبة شغالة.
    {
        let app = app.clone();
        std::thread::spawn(move || {
            // ننتظر 20 ثانية عشان ما تزاحم فتح البرنامج أو فحص المكتبة الأولي.
            std::thread::sleep(Duration::from_secs(20));
            let web = steam_web::lists(&app, true);
            let synced = mesh_launcher_core::wishlist::sync(&igdb::Net, &web, &|| {
                let _ = app.emit("wishlist-updated", 0);
            });
            let state = synced.unwrap_or_else(|| {
                mesh_launcher_core::wishlist::refresh_with(&igdb::Net, false, &web, &|| {
                    let _ = app.emit("wishlist-updated", 0);
                })
            });
            notify_wishlist(&app, &state);
            notify_steam_free(&app);
            let _ = app.emit("wishlist-updated", state.fetched_at);
            // رادار التخفيضات المناسب لذوقك: ينجهّز تلقائياً بعد دقيقتين فقط لما ما فيه لعبة شغالة.
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(120));
                if !steam_web::GAME_ON.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = refresh_radar(false);
                }
            });
            let mut minutes = 0u32;
            loop {
                std::thread::sleep(Duration::from_secs(60));
                minutes += 1;
                // كل دقيقة (لما ما فيه لعبة شغالة): الحسابات الداخلة تنفحص بطلب صغير من نافذتها المخفية.
                // أي لعبة تضيفها في Steam تطلع خلال دقيقة. والفحص الكامل (كل الحسابات) كل 10 دقايق.
                if minutes % 60 == 1 {
                    notify_steam_sale(&app);
                    notify_steam_free(&app);
                    // صورة من وقت Steam (لـ «سنتك في الألعاب» شهر بشهر)
                    mesh_launcher_core::recap::snapshot_steam();
                }
                // وقت اللعب: ولا مزامنة (كانت تفتح نافذة Steam مخفية ثانية وسط اللعب). تكمل بعد ما تقفل اللعبة.
                if steam_web::GAME_ON.load(std::sync::atomic::Ordering::Relaxed) {
                    continue;
                }
                let quick = steam_web::quick_changed(&app);
                // جنب الساعة: كل 15 دقيقة. والنافذة مفتوحة: كل 5 دقايق، والسريع كل دقيقة.
                let every = if steam_web::in_background() { 15 } else { 5 };
                if !quick && !minutes.is_multiple_of(every) {
                    continue;
                }
                let web = steam_web::lists(&app, !quick);
                let changed = mesh_launcher_core::wishlist::sync(&igdb::Net, &web, &|| {
                    let _ = app.emit("wishlist-updated", 0);
                });
                let state = changed.unwrap_or_else(|| {
                    mesh_launcher_core::wishlist::refresh_with(&igdb::Net, false, &web, &|| {
                        let _ = app.emit("wishlist-updated", 0);
                    })
                });
                notify_wishlist(&app, &state);
                let _ = app.emit("wishlist-updated", state.fetched_at);
            }
        });
    }
    // البرنامج انقفل فجأة وقت لعب: نرجّع خطة الطاقة والبرامج.
    if measure::detect_running(&library::cached()).is_empty() {
        mesh_launcher_core::session::on_all_closed();
    }
    // قائمة الأيقونة: المكتبة تكون جاهزة بعد ثواني من التشغيل.
    {
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(30));
            refresh_tray(&app);
        });
    }
    let (changed_tx, changed_rx) = std::sync::mpsc::channel();
    mesh_launcher_core::live::start(changed_tx);
    let ids = |games: &[Game]| -> HashSet<(String, bool)> { games.iter().map(|g| (g.id.clone(), g.installed)).collect() };
    // أسماء ألعاب مكتبة Steam اللي مو مثبتة: من المتجر شوي شوي، أول ما يفتح البرنامج.
    {
        let app = app.clone();
        std::thread::spawn(move || {
            let lists = mesh_launcher_core::steam_api::refresh(&igdb::Net, false);
            if mesh_launcher_core::steam_owned::refresh(&igdb::Net) > 0 || lists {
                enrich(&app, &library::rescan_stores());
            }
        });
    }

    let mut rechecks: Vec<Instant> = Vec::new();
    // الكؤوس: آخر ألعاب شغالة حسبناها، ومتى (نعيد بس لما تتغير، أو كل دقيقة)
    let mut trophy_games: Vec<String> = Vec::new();
    let mut trophy_checked = std::time::Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let changes: Vec<mesh_launcher_core::live::Change> = changed_rx.try_iter().collect();
        let store_changed = !changes.is_empty();
        if changes.contains(&mesh_launcher_core::live::Change::Folders) {
            // مجلد جديد ممكن لسا يتنسخ أو ينفك ضغطه: نفحص الحين، ونعيد بعدين لين يكتمل.
            rechecks = [60, 240, 900].iter().map(|s| Instant::now() + Duration::from_secs(*s)).collect();
        }
        let recheck = rechecks.first().is_some_and(|at| Instant::now() >= *at);
        if recheck {
            rechecks.remove(0);
        }
        let hourly = last_full.elapsed() >= FULL_SCAN;
        let full = hourly || recheck || changes.contains(&mesh_launcher_core::live::Change::Folders);
        if store_changed || full {
            let before = library::cached();
            if hourly {
                last_full = Instant::now();
            }
            let games = if full {
                library::scan()
            } else {
                library::rescan_stores()
            };
            let old_ids: HashSet<&str> = before.iter().map(|g| g.id.as_str()).collect();
            let added = games.iter().filter(|g| !old_ids.contains(g.id.as_str())).count();
            // تغيّر ملف متجر (تنزيل أو تحديث بدأ أو خلص): الواجهة تتحدث حتى لو الألعاب نفسها ما تغيرت.
            if ids(&before) != ids(&games) || store_changed {
                refresh_tray(&app);
                let _ = app.emit("library-changed", added);
            }
            if added > 0 || hourly {
                // المدد ومعلومات PCGamingWiki من الإنترنت: في خيط ثاني عشان ما يتأخر قياس لعبة شغالة.
                let app = app.clone();
                std::thread::spawn(move || {
                    let lists = mesh_launcher_core::steam_api::refresh(&igdb::Net, false);
                    if mesh_launcher_core::steam_owned::refresh(&igdb::Net) > 0 || lists {
                        library::rescan_stores();
                    }
                    let creds = secrets::load();
                    let _ = mesh_launcher_core::store_meta::refresh_covers(&igdb::Net, &games, &|| {
                        library::reapply_durations();
                        let _ = app.emit("library-changed", 0usize);
                    });
                    let _ = durations::refresh_with(&igdb::Net, creds.as_ref(), &games, &|| {
                        library::reapply_durations();
                        let _ = app.emit("library-changed", 0usize);
                    });
                    let refs: Vec<&Game> = games.iter().collect();
                    let _ = pcgw::refresh(&igdb::Net, &refs);
                    library::reapply_durations();
                    let _ = app.emit("library-changed", 0usize);
                });
            }
        }
        // وقت اللعب: كل لعبة شغالة تاخذ 5 ثواني، وينحفظ كل دقيقة.
        let running = measure::detect_running(&library::cached());
        // الكؤوس: الألعاب الشغالة اللي لها إنجازات (المراقب حقها يشيك كل ثانيتين). ألعاب Steam من Steam،
        // ومع ميزة local-ach أي لعبة ثانية لها رقم Steam في مجلدها تنقرا من ملفاتها ("local:<رقم>").
        // نحسبها بس لما تبدأ لعبة أو تنقفل، أو كل دقيقة (لعبة ملف إنجازاتها ينسوى أول مرة وسط اللعب
        // تنلقط خلال دقيقة). قبل كانت كل 5 ثواني، وتقرا ملفات Steam من الهارد كل مرة.
        {
            let ids: Vec<String> = running.iter().map(|(g, _, _)| g.id.clone()).collect();
            if ids != trophy_games || (!ids.is_empty() && trophy_checked.elapsed() >= Duration::from_secs(60)) {
                trophy_games = ids;
                trophy_checked = std::time::Instant::now();
                let watched: Vec<(&Game, String)> = running.iter().map(|(g, _, _)| g).filter_map(|g| Some((g, trophy_id(g)?))).collect();
                let minutes = if watched.is_empty() { Default::default() } else { mesh_launcher_core::playtime::minutes_for(&watched.iter().map(|(g, _)| (*g).clone()).collect::<Vec<_>>()) };
                trophy::set_running(watched.iter().map(|(g, id)| (id.clone(), g.name.clone(), minutes.get(&g.id).map(|m| (*m as f64 / 60.0).round()))).collect());
            }
        }
        // النافذة انقفلت عشان لعبة: ترجع بعد 15 ثانية ما فيها ولا لعبة شغالة
        // (بين قفل لانشر اللعبة وبداية اللعبة نفسها ممكن ثواني فاضية).
        if HIDDEN_FOR_GAME.load(Ordering::SeqCst) {
            idle_ticks = if running.is_empty() { idle_ticks + 1 } else { 0 };
            if idle_ticks >= 3 {
                idle_ticks = 0;
                HIDDEN_FOR_GAME.store(false, Ordering::SeqCst);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || show_main(&handle));
            }
        }
        // قبل اللعب وبعده: أول لعبة تبدأ الجلسة، ولما ما يبقى ولا لعبة 15 ثانية تخلص.
        // Discord: أول لعبة شغالة تطلع في حالتك، وتنشال لما تقفل كل الألعاب.
        match running.first() {
            Some((game, _, _)) if discord_game.as_deref() != Some(game.id.as_str()) => {
                discord_game = Some(game.id.clone());
                let name = game.name.clone();
                let image = (game.platform == "steam")
                    .then(|| mesh_launcher_core::steam_art::cached().get(&game.platform_id).and_then(|a| a.header.clone()))
                    .flatten();
                let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
                std::thread::spawn(move || discord::playing(&name, image, started));
            }
            None if discord_game.is_some() => {
                discord_game = None;
                std::thread::spawn(discord::stop);
            }
            _ => {}
        }
        if !running.is_empty() {
            session_idle = 0;
            for (game, _, _) in &running {
                if !session_games.iter().any(|g| g.id == game.id) {
                    session_games.push(game.clone());
                    session_measures.insert(game.id.clone(), measure::sessions(&game.id).len());
                }
                *session_secs.entry(game.id.clone()).or_default() += 5;
            }
            if !session_active {
                session_active = true;
                // وقت اللعب: نسكر نوافذ Steam المخفية (ذاكرة أكثر للعبة)، والفحص يرجع كل 10 دقايق.
                steam_web::GAME_ON.store(true, std::sync::atomic::Ordering::Relaxed);
                std::thread::spawn(steam_web::stop_watch);
                std::thread::spawn(mesh_launcher_core::session::on_game_start);
            }
        } else if session_active {
            session_idle += 1;
            if session_idle >= 3 {
                session_active = false;
                steam_web::GAME_ON.store(false, std::sync::atomic::Ordering::Relaxed);
                session_idle = 0;
                let games = std::mem::take(&mut session_games);
                let secs = std::mem::take(&mut session_secs);
                let before = std::mem::take(&mut session_measures);
                refresh_tray(&app);
                for (id, played) in &secs {
                    mesh_launcher_core::recap::log_session(id, *played);
                }
                let app = app.clone();
                std::thread::spawn(move || {
                    mesh_launcher_core::session::on_all_closed();
                    let mut backed_up = std::collections::BTreeSet::new();
                    if mesh_launcher_core::session::settings().backup_saves {
                        for game in &games {
                            if let Ok(Some(_)) = mesh_launcher_core::saves::backup(game, false) {
                                backed_up.insert(game.id.clone());
                                let _ = app.emit("saves-backed-up", game.id.clone());
                            }
                        }
                    }
                    if mesh_launcher_core::session::settings().summary {
                        notify_summary(&app, &games, &secs, &before, &backed_up);
                    }
                });
            }
        }
        // تنزيل أو تحديث خلص: نشيّك كل دقيقة، أو لما يتغير ملف متجر.
        if store_changed || ticks.is_multiple_of(12) {
            let mut now_downloads = mesh_launcher_core::steam::downloads();
            now_downloads.extend(mesh_launcher_core::epic::downloads());
            if let Some(before) = &last_downloads {
                for (id, was) in before {
                    if !now_downloads.contains_key(id) {
                        finishing.insert(id.clone(), (was.update, 0));
                    }
                }
            }
            // المكتبة ممكن تتأخر شوي قبل ما تشوف اللعبة مثبتة: نشيك كل مرة لين 10 مرات (~10 دقايق).
            // لو ما صارت مثبتة أبد (مثلاً لغيت التنزيل) ما يطلع إشعار.
            if !finishing.is_empty() {
                let games = library::cached();
                finishing.retain(|id, (update, tries)| {
                    if now_downloads.contains_key(id) {
                        return false; // رجع يتنزل
                    }
                    if let Some(game) = games.iter().find(|g| &g.id == id && g.installed) {
                        notify_ready(&app, game, *update);
                        let _ = app.emit("store-finished", id.clone());
                        return false;
                    }
                    *tries += 1;
                    *tries < 10
                });
            }
            last_downloads = Some(now_downloads);
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        for (game, pid, _) in &running {
            *played.entry(game.id.clone()).or_default() += 5;
            // أول ما تبدأ لعبة ننحفظ فوراً عشان تطلع أول «كمّل لعبها»، وبعدها مع الحفظ كل دقيقة.
            let first = !seen.contains(pid);
            seen_at.insert(game.id.clone(), now);
            if first {
                mesh_launcher_core::playtime::mark_seen(&seen_at);
            }
        }
        ticks += 1;
        if ticks.is_multiple_of(12) && !played.is_empty() {
            mesh_launcher_core::playtime::add(&played);
            played.clear();
            mesh_launcher_core::playtime::mark_seen(&seen_at);
            seen_at.clear();
        }
        for (game, pid, exe) in running {
            if !seen.insert(pid) {
                continue;
            }
            // اللعبة بدأت: لو نافذة البرنامج مفتوحة نقفلها (تفضي ذاكرتها للعبة)، وترجع لما ما يبقى ولا لعبة.
            if !first_pass && hide_while_playing(&app) {
                HIDDEN_FOR_GAME.store(true, Ordering::SeqCst);
            }
            let app = app.clone();
            std::thread::spawn(move || {
                let refresh = hardware::detect().refresh;
                // «مرة وحدة لكل لعبة»: اللعبة المقاسة ما تنقاس، إلا لو انطلب أو فيه تغيير نتأكد منه.
                // القياس مو مفعّل (PresentMon ما تحمّل) أو اللعبة ما تحتاج قياس
                if !measure::measuring_enabled() || !measure::should_measure(&game.id) {
                    return;
                }
                let result = measure::measure_running(&game, pid, &exe, refresh);
                if let Err(err) = &result {
                    mesh_launcher_core::errlog::log("measure", &format!("{} ({}): {err}", game.name, game.id));
                }
                let measured = result.is_ok();
                // لو النافذة مقفولة عشان اللعبة، ننتظرها ترجع عشان الإشعار ينشاف.
                let began = Instant::now();
                while HIDDEN_FOR_GAME.load(Ordering::SeqCst) && began.elapsed() < Duration::from_secs(60) {
                    std::thread::sleep(Duration::from_secs(1));
                }
                std::thread::sleep(Duration::from_secs(4));
                let _ = app.emit("measurement-done", (game.id.clone(), result.err()));
                // التطبيق التلقائي: اللعبة انقفلت (القياس يخلص لما تنقفل)، فنقدر نعدل ملفها.
                if measured {
                    let changes = mesh_launcher_core::apply::apply_after_measurement(&game, refresh.max(60));
                    if !changes.is_empty() {
                        let _ = app.emit("auto-applied", (game.id.clone(), game.name.clone(), changes));
                    }
                }
            });
        }
        first_pass = false;
    }
}

/// إشعار ويندوز بعد ما تخلص لعب (مع صورة اللعبة وزر «العب»): كم لعبت، الفريمات، الكؤوس المفتوحة بالجلسة، ونسخ الحفظ.
fn notify_summary(
    app: &tauri::AppHandle,
    games: &[Game],
    secs: &std::collections::BTreeMap<String, u64>,
    before: &std::collections::BTreeMap<String, usize>,
    backed_up: &std::collections::BTreeSet<String>,
) {
    let tr = mesh_launcher_core::util::tr;
    // أقل من 5 دقايق ما نعتبرها جلسة (مثلاً فتحتها وقفلتها).
    let played: Vec<&Game> = games.iter().filter(|g| secs.get(&g.id).copied().unwrap_or(0) >= 300).collect();
    if played.is_empty() {
        return;
    }
    // القياس يخلص بعد ما تنقفل اللعبة بثواني: ننتظره شوي لو القياس مفعّل.
    if measure::measuring_enabled() {
        std::thread::sleep(std::time::Duration::from_secs(20));
    }
    for game in played {
        let played_secs = secs.get(&game.id).copied().unwrap_or(0);
        let time = mesh_launcher_core::recap::played_text(played_secs);
        let list = measure::sessions(&game.id);
        let fresh = list.len() > before.get(&game.id).copied().unwrap_or(usize::MAX);
        let meas = list.last().filter(|_| fresh);
        // الكؤوس تطلع داخل اللعبة (فوق يسار) بس: إشعار «خلصت» فيه وقت اللعب بس، عشان ما يصير زحمة
        let _ = trophy::take_session_trophies(&game.name);
        let saves_ok = backed_up.contains(&game.id);
        // الملخص كله في إشعار ويندوز (بطاقة الملخص داخل البرنامج انشالت)
        let body = summary_text(&time, meas.map(|m| (m.fps_avg, m.fps_low1)), saves_ok);
        notify::show_rich(app, &format!("{} {}", tr("خلصت", "Done with"), game.name), &body, notify::Open::Game(game.id.clone()), notify::Rich::game(game));
    }
}

/// نص ملخص الجلسة: كم لعبت، الفريمات، ونسخ الحفظ. (الكؤوس ما تنكتب هنا: تطلع داخل اللعبة بس.)
fn summary_text(time: &str, fps: Option<(f64, f64)>, saves_ok: bool) -> String {
    let tr = mesh_launcher_core::util::tr;
    let mut parts = vec![mesh_launcher_core::trf!("لعبت {time}", "You played {time}")];
    if let Some((avg, low)) = fps {
        let (avg, low) = (avg.round(), low.round());
        parts.push(mesh_launcher_core::trf!("{avg} فريم (أقل 1%: {low})", "{avg} fps (1% low: {low})"));
    }
    if saves_ok {
        parts.push(tr("الحفظ انحفظ نسخة ✓", "Saves backed up ✓").to_string());
    }
    parts.join(" · ")
}

/// تجربة بطاقة ملخص ما بعد الجلسة من الإعدادات بلعبة حقيقية من مكتبتك.
#[tauri::command]
fn test_session_summary(app: tauri::AppHandle) -> Result<(), String> {
    let games = library::cached();
    let pick = games
        .iter()
        .find(|g| g.installed && g.last_played.is_some())
        .or_else(|| games.iter().find(|g| g.installed))
        .or_else(|| games.first());
    // تجربة: نفس إشعار «خلصت» بأرقام مثال، على لعبة حقيقية من مكتبتك
    let tr = mesh_launcher_core::util::tr;
    let time = mesh_launcher_core::recap::played_text(5040);
    let body = summary_text(&time, Some((138.0, 96.0)), true);
    match pick {
        Some(g) => notify::show_rich(&app, &format!("{} {}", tr("خلصت", "Done with"), g.name), &body, notify::Open::Game(g.id.clone()), notify::Rich::game(g)),
        None => notify::show(&app, tr("خلصت لعبتك", "Done playing"), &body, notify::Open::Home),
    }
    Ok(())
}

/// إشعار تجربة من الإعدادات (عشان تتأكد إن ويندوز يعرض إشعارات البرنامج).
#[tauri::command]
fn test_notification(app: tauri::AppHandle) -> Result<(), String> {
    let tr = mesh_launcher_core::util::tr;
    // نفس إشعارات «X جاهزة»: ينضغط ويفتح صفحة لعبة (آخر لعبة لعبتها)، عشان تشوف إن الضغطة توديك للعبة
    let games = library::cached();
    let last = mesh_launcher_core::playtime::last_played_for(&games)
        .into_iter()
        .filter(|(id, _)| !measure::always_on(id))
        .max_by_key(|(_, at)| *at)
        .and_then(|(id, _)| games.into_iter().find(|g| g.id == id));
    match last {
        Some(game) => {
            let rich = notify::Rich::game(&game);
            notify::show_rich(
                &app,
                &format!("{}: {}", tr("تجربة", "Test"), game.name),
                tr("نفس إشعار «X جاهزة»: «العب» يشغّلها على طول، والضغط على الإشعار يفتح صفحتها.", "Like the \"X is ready\" notification: Play starts it right away, clicking opens its page."),
                notify::Open::Game(game.id),
                rich,
            )
        }
        None => notify::show(
            &app,
            tr("M Launcher: تجربة", "M Launcher: test"),
            tr("لو شفت هالرسالة، الإشعارات بتوصلك. اضغطها وتفتح لك البرنامج.", "If you can see this, notifications will reach you. Click it to open the launcher."),
            notify::Open::Home,
        ),
    }
    Ok(())
}

/// إشعارات قائمة الرغبات: لعبة صار عليها تخفيض، أو لعبة نزلت. أكثر من 3 بنفس الوقت = إشعار واحد يجمعها.
pub(crate) fn notify_wishlist(app: &tauri::AppHandle, state: &mesh_launcher_core::wishlist::State) {
    let tr = mesh_launcher_core::util::tr;
    let price = |a: &mesh_launcher_core::wishlist::Alert| match a.best_sar {
        Some(sar) => format!("{} ≈ {} ({})", tr("أرخص سعر", "Cheapest"), mesh_launcher_core::wishlist::show_money(sar, &state.settings.currency, &state.rates), a.best_where),
        None => String::new(),
    };
    let show_for = |title: String, body: String, app_id: Option<String>| {
        let rich = app_id.as_deref().map(notify::Rich::steam_app).unwrap_or_default();
        notify::show_rich(app, &title, &body, notify::Open::Wishlist(app_id), rich);
    };
    if state.alerts.len() > 3 {
        let names: Vec<&str> = state.alerts.iter().map(|a| a.name.as_str()).collect();
        show_for(tr("قائمة الرغبات: تخفيضات جديدة", "Wishlist: new deals").to_string(), names.join("، "), None);
        return;
    }
    for a in &state.alerts {
        let show = |title: String, body: String| show_for(title, body, Some(a.app_id.clone()));
        if a.kind == "epic_soon" {
            show(
                format!("{} {}", a.name, tr("بتصير مجانية على Epic 🎁", "will be free on Epic 🎁")),
                format!("{} {}", tr("من", "From"), short_date(&a.best_where)),
            );
        } else if a.kind == "epic_free" {
            show(
                format!("{} {}", a.name, tr("مجانية على Epic الحين! 🎁", "is free on Epic now! 🎁")),
                format!("{} {}", tr("خذها قبل", "Claim it before"), short_date(&a.best_where)),
            );
        } else if a.kind == "released" {
            show(format!("{} {}", a.name, tr("نزلت!", "is out!")), price(a));
        } else if a.kind == "target" {
            show(format!("{} {}", a.name, tr("وصلت السعر اللي تبيه 🎯", "hit your target price 🎯")), price(a));
        } else {
            show(format!("{} {} -{}%", a.name, tr("عليها تخفيض", "is on sale"), a.discount), price(a));
        }
    }
}

/// «2026-12-03» -> «3 ديسمبر» (أو «3 Dec»).
fn short_date(iso: &str) -> String {
    const AR: [&str; 12] = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
    const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let parts: Vec<&str> = iso.split('-').collect();
    let (Some(m), Some(d)) = (parts.get(1).and_then(|m| m.parse::<usize>().ok()), parts.get(2).and_then(|d| d.get(..2)).and_then(|d| d.parse::<u32>().ok())) else {
        return iso.to_string();
    };
    let month = if mesh_launcher_core::util::is_en() { EN.get(m - 1) } else { AR.get(m - 1) };
    month.map(|month| format!("{d} {month}")).unwrap_or_else(|| iso.to_string())
}

/// إشعار ويندوز: تنزيل أو تحديث خلص.
fn notify_ready(app: &tauri::AppHandle, game: &Game, update: bool) {
    let tr = mesh_launcher_core::util::tr;
    let (title, body) = if update {
        (format!("{} {}", game.name, tr("تحدّثت", "is updated")), tr("التحديث خلص. العبها لما تبي.", "The update finished. Play whenever you like.").to_string())
    } else {
        (format!("{} {}", game.name, tr("جاهزة", "is ready")), tr("التنزيل خلص. العبها!", "The download finished. Go play it!").to_string())
    };
    notify::show_rich(app, &title, &body, notify::Open::Game(game.id.clone()), notify::Rich::game(game));
}

/// آخر أخبار اللعبة وتحديثاتها من Steam (إعلانات المطوّر). ألعاب المتاجر الثانية برقمها في Steam لو لقيناه.
#[tauri::command(async)]
fn game_news(id: String) -> Vec<mesh_launcher_core::news::NewsItem> {
    let Some(game) = library::cached().into_iter().find(|g| g.id == id) else { return Vec::new() };
    let steam_id = if game.platform == "steam" {
        Some(game.platform_id.clone())
    } else {
        mesh_launcher_core::details::for_game(&igdb::Net, &game).map(|d| d.steam_id).filter(|s| !s.is_empty())
    };
    steam_id.map(|s| mesh_launcher_core::news::for_app(&igdb::Net, &s)).unwrap_or_default()
}

/// الألعاب المجانية هالفترة: عروض Steam الـ 100% أولاً (لأنها مؤقتة وقصيرة) ثم ألعاب Epic المجانية.
#[tauri::command(async)]
fn epic_free_games() -> Vec<mesh_launcher_core::epic_free::FreeGame> {
    let mut all = mesh_launcher_core::steam_free::current(&igdb::Net);
    all.extend(mesh_launcher_core::epic_free::current(&igdb::Net));
    all
}

/// قائمة الرغبات المحفوظة (بدون نت).
#[tauri::command]
fn wishlist_state() -> mesh_launcher_core::wishlist::State {
    mesh_launcher_core::wishlist::cached()
}

/// يجيب أسعار قائمة الرغبات من جديد (ويزامن الألعاب الجديدة من حسابات Steam تلقائياً حتى لو الكاش جديد).
#[tauri::command(async)]
fn refresh_wishlist(app: tauri::AppHandle, force: bool) -> mesh_launcher_core::wishlist::State {
    let web = steam_web::lists(&app, true);
    let state = if force {
        mesh_launcher_core::wishlist::refresh_with(&igdb::Net, true, &web, &|| {
            let _ = app.emit("wishlist-updated", 0);
        })
    } else {
        mesh_launcher_core::wishlist::sync(&igdb::Net, &web, &|| {
            let _ = app.emit("wishlist-updated", 0);
        })
        .unwrap_or_else(|| {
            mesh_launcher_core::wishlist::refresh_with(&igdb::Net, false, &web, &|| {
                let _ = app.emit("wishlist-updated", 0);
            })
        })
    };
    notify_wishlist(&app, &state);
    let _ = app.emit("wishlist-updated", state.fetched_at);
    state
}

/// روابط صور ألعاب Steam المحفوظة محلياً (ترجع فوراً بدون نت لأول فريم).
#[tauri::command]
fn steam_art_cached() -> std::collections::BTreeMap<String, mesh_launcher_core::steam_art::Art> {
    mesh_launcher_core::steam_art::cached()
}

/// روابط صور ألعاب Steam الصحيحة (الألعاب الجديدة صورها بمكان ثاني).
#[tauri::command(async)]
fn steam_art(ids: Vec<String>) -> std::collections::BTreeMap<String, mesh_launcher_core::steam_art::Art> {
    mesh_launcher_core::steam_art::resolve(&igdb::Net, &ids)
}

/// يشيك قوائم رغبات حسابات Steam الحين (لما تفتح الصفحة)، ولو تغيرت يحدّث.
#[tauri::command(async)]
fn sync_wishlist(app: tauri::AppHandle) -> Option<mesh_launcher_core::wishlist::State> {
    // لما تفتح الصفحة: نسأل Steam الحين، عشان اللعبة اللي أضفتها قبل شوي تطلع.
    let web = steam_web::lists(&app, true);
    let state = mesh_launcher_core::wishlist::sync(&igdb::Net, &web, &|| {
        let _ = app.emit("wishlist-updated", 0);
    });
    if let Some(state) = &state {
        notify_wishlist(&app, state);
    }
    state
}

/// رادار التخفيضات المحفوظ (بدون نت).
#[tauri::command]
fn radar_state() -> mesh_launcher_core::radar::Radar {
    mesh_launcher_core::radar::cached()
}

/// يبني رادار التخفيضات من ذوقك (أول مرة حوالي دقيقة، وبعدها 15 ثانية: SteamSpy يسمح بطلب كل ثانية).
#[tauri::command(async)]
fn refresh_radar(force: bool) -> mesh_launcher_core::radar::Radar {
    let games = library::cached();
    let minutes = mesh_launcher_core::playtime::minutes_for(&games);
    let played: Vec<(String, f64)> = games
        .iter()
        .filter(|g| g.platform == "steam")
        .filter_map(|g| minutes.get(&g.id).map(|m| (g.platform_id.clone(), *m as f64 / 60.0)))
        .collect();
    let mut skip: std::collections::BTreeSet<String> = games.iter().filter(|g| g.platform == "steam").map(|g| g.platform_id.clone()).collect();
    skip.extend(mesh_launcher_core::wishlist::cached().items.into_iter().map(|i| i.app_id));
    let radar = mesh_launcher_core::radar::refresh(&igdb::Net, force, &played, &skip);
    // باقي الألعاب تتدقق أنواعها في الخلفية (طلب كل ثانية)، والترتيب الأدق يطلع المرة الجاية
    std::thread::spawn(move || mesh_launcher_core::radar::refine_cached_picks(&igdb::Net, &played, &skip));
    radar
}

#[tauri::command]
fn set_radar_loves(loves: mesh_launcher_core::radar::Loves) -> Result<(), String> {
    mesh_launcher_core::radar::set_loves(&loves)?;
    // نجهّز أنواع الألعاب اللي أضفتها من الحين، عشان التحديث الجاي يكون أسرع
    let ids: Vec<String> = loves.loves.iter().map(|(id, _)| id.clone()).collect();
    std::thread::spawn(move || mesh_launcher_core::radar::prefetch_tags(&igdb::Net, &ids));
    Ok(())
}

/// تخفيضات Steam الكبيرة: الشغالة الحين أو الجاية.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SaleInfo {
    season: String,
    starts: i64,
    ends: i64,
    active: bool,
}

#[tauri::command(async)]
fn steam_sale() -> Option<SaleInfo> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let sales = mesh_launcher_core::steam_sales::sales(&igdb::Net);
    mesh_launcher_core::steam_sales::next(&sales, now).map(|(s, active)| SaleInfo { season: s.season, starts: s.starts, ends: s.ends, active })
}

/// اسم التخفيض («تخفيضات الشتاء»).
fn sale_name(season: &str) -> &'static str {
    let tr = mesh_launcher_core::util::tr;
    match season {
        "winter" => tr("تخفيضات الشتاء", "Winter Sale"),
        "spring" => tr("تخفيضات الربيع", "Spring Sale"),
        "summer" => tr("تخفيضات الصيف", "Summer Sale"),
        _ => tr("تخفيضات الخريف", "Autumn Sale"),
    }
}

/// إشعار لما تبدأ تخفيضات Steam الكبيرة، وفي آخر يوم. مرة وحدة لكل وحدة.
fn notify_steam_sale(app: &tauri::AppHandle) {
    #[derive(serde::Serialize, serde::Deserialize, Default)]
    #[serde(default)]
    struct Told {
        started: i64,
        last_day: i64,
    }
    let tr = mesh_launcher_core::util::tr;
    let Some(sale) = mesh_launcher_core::steam_sales::active_now(&igdb::Net) else { return };
    let mut told: Told = mesh_launcher_core::util::read_json("sale-notified.json").unwrap_or_default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let end_date = short_date(&iso_day(sale.ends));
    let show = |title: String, body: String| notify::show(app, &title, &body, notify::Open::Wishlist(None));
    if told.started != sale.starts {
        told.started = sale.starts;
        show(format!("{} {}", sale_name(&sale.season), tr("بدأت في Steam! 🔥", "started on Steam! 🔥")), format!("{} {end_date}. {}", tr("لين", "Until"), tr("شوف قائمة رغباتك.", "Check your wishlist.")));
    } else if sale.ends - now < 24 * 3600 && told.last_day != sale.starts {
        told.last_day = sale.starts;
        show(format!("{}: {}", sale_name(&sale.season), tr("آخر يوم ⏳", "last day ⏳")), tr("تخلص بكرة الصبح.", "It ends tomorrow morning.").to_string());
    } else {
        return;
    }
    let _ = mesh_launcher_core::util::write_json("sale-notified.json", &told);
}

/// إشعار ويندوز فوري لما تصير لعبة مدفوعة على Steam مجانية 100% لفترة محدودة (مرة وحدة لكل عرض).
fn notify_steam_free(app: &tauri::AppHandle) {
    let fresh = mesh_launcher_core::steam_free::newly_free_for_notification(&igdb::Net);
    if fresh.is_empty() {
        return;
    }
    let tr = mesh_launcher_core::util::tr;
    let (title, body) = if fresh.len() == 1 {
        let g = &fresh[0];
        (
            format!("🎁 {}: {}", tr("مجانية 100% على Steam", "100% Free on Steam"), g.title),
            tr(
                "صارت مجانية لفترة محدودة وتبقى بحسابك للأبد — خذها قبل ما ينتهي العرض!",
                "Free to keep for a limited time — claim it before the offer ends!",
            )
            .to_string(),
        )
    } else {
        let names = fresh
            .iter()
            .take(3)
            .map(|g| g.title.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        (
            format!("🎁 {} ({})", tr("ألعاب مجانية 100% على Steam!", "100% Free games on Steam!"), fresh.len()),
            format!(
                "{names} — {}",
                tr("تبقى بحسابك للأبد، خذها قبل ما تنتهي!", "Free to keep forever, claim before they expire!")
            ),
        )
    };
    notify::show(app, &title, &body, notify::Open::Home);
    let _ = app.emit("free-games-updated", fresh.len());
}

/// ثواني -> «2027-01-04».
fn iso_day(secs: i64) -> String {
    let days = secs.div_euclid(86400);
    // من أيام 1970 لتاريخ (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}

/// يفتح بوابة مطوّري Discord داخل البرنامج (مرة وحدة: ياخذ رقم التطبيق بروحه).
#[tauri::command(async)]
fn discord_setup(app: tauri::AppHandle) -> Result<(), String> {
    discord::open_setup(&app)
}

/// Discord جاهز (فيه رقم تطبيق)؟
#[tauri::command]
fn discord_ready() -> bool {
    !discord::app_id().is_empty()
}

/// «غيّر الاسم»: يرجع المكتبة بالاسم الجديد (المدة والغلاف ينجابون بعدها).
#[tauri::command(async)]
fn rename_game(id: String, name: String) -> Result<Vec<Game>, String> {
    library::rename(&id, &name)
}

/// يفتح نافذة دخول Epic (للكؤوس): الباسورد تكتبه في صفحة Epic نفسها.
#[tauri::command(async)]
fn epic_login(app: tauri::AppHandle) -> Result<(), String> {
    epic_web::open_login(&app)
}

/// تطلع من Epic في البرنامج.
#[tauri::command]
fn epic_logout() {
    mesh_launcher_core::epic_ach::logout();
}

/// اسمك في Epic لو داخل.
#[tauri::command]
fn epic_account() -> Option<String> {
    mesh_launcher_core::epic_ach::account_name()
}

/// حالة لعبة Steam بعد «العب»: اشتغلت؟ ولا Steam يحدّثها؟ (يُسأل كل ثانيتين بس وقت ما الشريط ظاهر).
#[tauri::command(async)]
fn steam_launch_state(app_id: String) -> mesh_launcher_core::steam::LaunchState {
    mesh_launcher_core::steam::launch_state(&app_id)
}

/// حالة التحميل السريع لألعاب Epic (Legendary).
#[tauri::command(async)]
fn legendary_status() -> mesh_launcher_core::legendary::LegendaryStatus {
    mesh_launcher_core::legendary::status()
}

/// حفظ مجلد التثبيت المفضّل لألعاب Epic (مثل `D:\Epic Games`).
#[tauri::command]
fn legendary_set_dir(dir: String) -> Result<String, String> {
    mesh_launcher_core::legendary::set_preferred_base_dir(&dir)
}

/// فتح نافذة دخول Epic لربط التحميل السريع (Legendary).
#[tauri::command(async)]
fn legendary_login(app: tauri::AppHandle) -> Result<(), String> {
    epic_web::open_legendary_login(&app)
}

/// تسجيل خروج Legendary من حساب Epic.
#[tauri::command]
fn legendary_logout() -> Result<(), String> {
    mesh_launcher_core::legendary::logout()
}

/// حالة التحميل النشط حالياً إن وجد.
#[tauri::command]
fn legendary_active() -> Option<mesh_launcher_core::legendary::DownloadProgress> {
    mesh_launcher_core::legendary::active_progress()
}

/// إلغاء التحميل النشط فوراً (يستأنف من نفس النقطة لاحقاً).
#[tauri::command(async)]
fn legendary_cancel() -> Result<bool, String> {
    mesh_launcher_core::legendary::cancel_active()
}

/// تحميل وتثبيت لعبة Epic مباشرة داخل M Launcher عبر Legendary، ثم تسجيلها في لانشر Epic الرسمي تلقائياً.
#[tauri::command(async)]
fn legendary_install(app: tauri::AppHandle, game_id: String, base_dir: String) -> Result<String, String> {
    let game = find_game(&game_id)?;
    if game.platform != "epic" {
        return Err(mesh_launcher_core::util::tr("التحميل السريع مخصص لألعاب Epic فقط.", "Fast download is for Epic games only.").into());
    }
    let (ns, item_id) = game
        .launch
        .as_ref()
        .and_then(|l| mesh_launcher_core::epic::uri_ids(&l.target))
        .map(|(n, i, _)| (n, i))
        .or_else(|| mesh_launcher_core::epic::v2_catalog_ids(&game.platform_id))
        .unwrap_or_default();
    let app_for_emit = app.clone();
    let res = mesh_launcher_core::legendary::install_game(
        game.id.clone(),
        game.platform_id.clone(),
        game.name.clone(),
        ns,
        item_id,
        base_dir,
        move |p| {
            let _ = app_for_emit.emit("epic-dl-progress", p);
        },
    );
    if res.is_ok() {
        let _ = library::rescan_stores();
        refresh_tray(&app);
        let _ = app.emit("library-changed", 1usize);
    }
    res
}

/// يفتح نافذة دخول Steam: تدخل بأي حساب (الباسورد تكتبه في صفحة Steam نفسها).
#[tauri::command(async)]
fn steam_web_login(app: tauri::AppHandle) -> Result<(), String> {
    steam_web::open_login(&app)
}

/// يطلع الحساب من Steam في البرنامج.
#[tauri::command(async)]
fn steam_web_logout(account: u32) -> Result<(), String> {
    steam_web::logout(account)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoveWishlistResult {
    state: mesh_launcher_core::wishlist::State,
    removed_from_steam: usize,
}

/// يحذف أي لعبة من قائمة الرغبات فوراً محلياً (مع حفظها في `hidden` قبل أي طلب شبكة
/// عشان ما ترجع أبداً لو قفلت البرنامج بسرعة)، ثم يحذفها فعلياً من Steam لكل الحسابات المسجّلة دخولها.
#[tauri::command(async)]
fn remove_wishlist_item(app: tauri::AppHandle, app_id: String, accounts: Vec<u32>) -> Result<RemoveWishlistResult, String> {
    // 1. نثبّت الحذف محلياً أولاً (أقل من 1ms) عشان ما ترجع اللعبة أبداً لو تقفّل اللانشر أو كان فيه تحديث بالخلفية.
    let state = mesh_launcher_core::wishlist::remove_item(&app_id, true)?;
    // 2. نحذف اللعبة من Steam نفسه لكل الحسابات المسجّلة دخولها داخل البرنامج.
    let removed_accounts = steam_web::remove_from_wishlist(&app, &app_id, &accounts);
    Ok(RemoveWishlistResult {
        state,
        removed_from_steam: removed_accounts.len(),
    })
}

/// يسترجع الألعاب المخفية من قوائم رغبات Steam العامة.
#[tauri::command(async)]
fn restore_hidden_wishlist() -> Result<mesh_launcher_core::wishlist::State, String> {
    mesh_launcher_core::wishlist::restore_hidden()
}

#[tauri::command]
fn set_wishlist_settings(settings: mesh_launcher_core::wishlist::Settings) -> Result<(), String> {
    mesh_launcher_core::wishlist::set_settings(&settings)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchHit {
    app_id: String,
    name: String,
    price: String,
}

/// بحث في متجر Steam عشان تضيف لعبة لقائمة الرغبات.
#[tauri::command(async)]
fn wishlist_search(term: String) -> Vec<SearchHit> {
    mesh_launcher_core::wishlist::search(&igdb::Net, &term)
        .into_iter()
        .map(|(app_id, name, price)| SearchHit { app_id, name, price })
        .collect()
}

/// مجلدات مكتبات Steam (لنافذة «وين تثبتها؟»).
#[tauri::command]
fn steam_libraries() -> Vec<String> {
    let Some(root) = mesh_launcher_core::steam::steam_root() else { return Vec::new() };
    mesh_launcher_core::steam::libraries(&root).iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

/// أكثر 50 لعبة تنلعب في Steam الحين.
#[tauri::command(async)]
fn steam_top_games() -> Vec<mesh_launcher_core::steam_top::TopGame> {
    mesh_launcher_core::steam_top::top(&igdb::Net)
}

/// يفتح صفحة حزمة في متجر Steam داخل تطبيق Steam.
#[tauri::command]
fn open_steam_bundle(bundle_id: u64) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(format!("steam://openurl/https://store.steampowered.com/bundle/{bundle_id}/"))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// سجل أسعار لعبة من قائمة الرغبات (نقطة لكل يوم).
#[tauri::command(async)]
fn price_history(app_id: String) -> Vec<mesh_launcher_core::price_history::PricePoint> {
    mesh_launcher_core::price_history::of(&app_id)
}

fn is_allowed_steam_url(url: &tauri::Url) -> bool {
    if !matches!(url.scheme(), "https" | "http") {
        return false;
    }
    matches!(
        url.host_str(),
        Some("store.steampowered.com" | "steamcommunity.com" | "steamstore-a.akamaihd.net")
    )
}

/// يفتح رابط (مثل أخبار وتحديثات لعبة) داخل تطبيق Steam مباشرة بدل المتصفح.
/// يقبل روابط Steam الرسمية فقط، ويفك رابط تحويل الأخبار (`externalpost`) عشان يفتح الإعلان الفعلي فوراً بدون تعليق على Loading.
#[tauri::command(async)]
fn open_steam_url(url: String) -> Result<(), String> {
    let parsed = tauri::Url::parse(&url).map_err(|_| "bad url".to_string())?;
    if !is_allowed_steam_url(&parsed) {
        return Err("unsupported host".into());
    }
    if mesh_launcher_core::steam::steam_root().is_none() {
        return Err("Steam is not installed".into());
    }
    let resolved = mesh_launcher_core::news::resolve_post_url(parsed.as_str());
    let resolved_parsed = tauri::Url::parse(&resolved).map_err(|_| "bad resolved url".to_string())?;
    if !is_allowed_steam_url(&resolved_parsed) {
        return Err("unsupported resolved host".into());
    }
    std::process::Command::new("explorer.exe")
        .arg(format!("steam://openurl/{}", resolved_parsed.as_str()))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// يفتح صفحة لعبة في متجر Steam داخل تطبيق Steam.
#[tauri::command]
fn open_steam_store(app_id: String) -> Result<(), String> {
    if app_id.is_empty() || !app_id.chars().all(|c| c.is_ascii_digit()) {
        return Err("bad app id".into());
    }
    std::process::Command::new("explorer.exe").arg(format!("steam://store/{app_id}")).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// يفتح إعدادات Steam (عشان تطفي إشعارات الإنجازات حقته).
#[tauri::command]
fn open_steam_settings() -> Result<(), String> {
    std::process::Command::new("explorer.exe").arg("steam://open/settings").spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// هل إشعارات Steam داخل الألعاب مطفية (`DisableToastsInGame`)؟ None لو Steam مو مثبّت.
#[tauri::command]
fn steam_toasts_muted() -> Option<bool> {
    mesh_launcher_core::trophies::steam_toasts_muted()
}

/// يطفي أو يشغّل إشعارات Steam داخل الألعاب تلقائياً (يقفل Steam بهدوء ويحدّث localconfig.vdf ثم يرجّع يشغّله).
#[tauri::command(async)]
fn set_steam_toasts_muted(disable: bool) -> Result<(), String> {
    mesh_launcher_core::trophies::set_steam_toasts_muted(disable)
}

/// مستوى ونقاط الكؤوس (بأسلوب بلايستيشن 1–999) وعدد البرونز/الفضة/الذهب/البلاتينيوم من الملفات المحلية.
#[tauri::command(async)]
fn trophy_profile() -> mesh_launcher_core::trophies::TrophyProfile {
    let games = library::cached();
    mesh_launcher_core::trophies::profile_summary(&games)
}

/// يفتح صفحة لعبة في تطبيق Epic نفسه. يفشل لو Epic مو مثبت (والواجهة تفتح المتصفح بدال).
#[tauri::command]
fn open_epic_page(url: String) -> Result<(), String> {
    let uri = mesh_launcher_core::epic_free::store_uri(&url).ok_or("not an Epic store page")?;
    if !mesh_launcher_core::epic::launcher_installed() {
        return Err("Epic Games Launcher is not installed".into());
    }
    std::process::Command::new("explorer.exe").arg(uri).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// وين تحفظ اللعبة، ونسخها الاحتياطية.
#[tauri::command(async)]
fn save_info(id: String) -> Option<mesh_launcher_core::saves::SaveInfo> {
    let game = library::cached().into_iter().find(|g| g.id == id)?;
    Some(mesh_launcher_core::saves::info(&game))
}

/// نسخة من ملفات الحفظ الحين.
#[tauri::command(async)]
fn backup_saves(id: String) -> Result<Option<mesh_launcher_core::saves::Backup>, String> {
    let game = find_game(&id)?;
    mesh_launcher_core::saves::backup(&game, true)
}

/// يفتح مجلد نسخ الحفظ في مستكشف الملفات.
#[tauri::command]
fn open_save_backups(id: String) -> Result<(), String> {
    let game = find_game(&id)?;
    let folder = mesh_launcher_core::saves::info(&game).folder.ok_or("no backups yet")?;
    std::process::Command::new("explorer.exe").arg(folder).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// يفتح مجلد تثبيت اللعبة في مستكشف ويندوز (من قائمة الزر اليمين).
#[tauri::command]
fn open_game_folder(id: String) -> Result<(), String> {
    let game = find_game(&id)?;
    let path = game
        .install_path
        .as_deref()
        .filter(|p| !p.trim().is_empty())
        .or_else(|| {
            game.launch
                .as_ref()
                .filter(|l| l.kind == "exe" && !l.target.trim().is_empty())
                .map(|l| l.target.as_str())
        })
        .ok_or_else(|| mesh_launcher_core::util::tr("مجلد اللعبة غير متوفر.", "Game folder not available.").to_string())?;
    let p = std::path::Path::new(path);
    let target = if p.is_file() { p.parent().unwrap_or(p) } else { p };
    if !target.exists() {
        return Err(mesh_launcher_core::util::tr("المجلد مو موجود على الجهاز.", "Folder not found on disk.").into());
    }
    std::process::Command::new("explorer.exe").arg(target).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// نظام التحديث التلقائي عبر GitHub Releases.
#[tauri::command(async)]
fn check_app_update() -> Result<mesh_launcher_core::updater::UpdateInfo, String> {
    mesh_launcher_core::updater::check(&mesh_launcher_core::igdb::Net, env!("CARGO_PKG_VERSION"))
}

#[tauri::command(async)]
fn install_app_update(app: tauri::AppHandle) -> Result<(), String> {
    let setup = mesh_launcher_core::updater::download_latest(&mesh_launcher_core::igdb::Net, env!("CARGO_PKG_VERSION"))?;
    std::process::Command::new(&setup)
        .spawn()
        .map_err(|e| format!("failed to start updater: {e}"))?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn updater_repo() -> String {
    mesh_launcher_core::updater::repo()
}

#[tauri::command]
fn set_updater_repo(repo: String) -> Result<String, String> {
    mesh_launcher_core::updater::set_repo(&repo)
}

/// قبل اللعب وبعده، ونسخ الحفظ.
#[tauri::command]
fn get_session_settings() -> mesh_launcher_core::session::Settings {
    mesh_launcher_core::session::settings()
}

/// برامج تختار منها عشان تنقفل قبل اللعبة (المفتوحة الحين واختصارات سطح المكتب).
#[tauri::command(async)]
fn app_choices() -> Vec<mesh_launcher_core::session::AppChoice> {
    mesh_launcher_core::session::app_choices()
}

#[tauri::command]
fn set_session_settings(app: tauri::AppHandle, settings: mesh_launcher_core::session::Settings) -> Result<(), String> {
    mesh_launcher_core::session::set_settings(&settings)?;
    set_shortcut(&app, settings.shortcut);
    Ok(())
}

/// الاختصار اللي يفتح البرنامج من أي مكان.
const SHORTCUT: &str = "ctrl+alt+m";

/// يسجّل (أو يشيل) Ctrl+Alt+M. لو برنامج ثاني ماخذه، ما يصير شي.
fn set_shortcut(app: &tauri::AppHandle, on: bool) {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let shortcuts = app.global_shortcut();
    let registered = shortcuts.is_registered(SHORTCUT);
    if on && !registered {
        let _ = shortcuts.register(SHORTCUT);
    } else if !on && registered {
        let _ = shortcuts.unregister(SHORTCUT);
    }
}

/// الاختصار: النافذة قدامك؟ تنقفل (البرنامج يكمل جنب الساعة). وإلا تطلع.
fn toggle_main(app: &tauri::AppHandle) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window("main")
        && window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) && !window.is_minimized().unwrap_or(false) {
            let _ = window.destroy();
            return;
        }
    show_main(app);
}

/// هل حساب المستخدم يقدر يقيس (عضو في Performance Log Users)؟
#[tauri::command(async)]
fn measuring_enabled() -> bool {
    measure::measuring_enabled()
}

/// يفعّل القياس: يحمّل PresentMon من صفحة Intel الرسمية ويتأكد من بصمته.
#[tauri::command(async)]
fn enable_measuring() -> Result<(), String> {
    measure::set_measuring(true)
}

/// يوقف القياس: يشيل PresentMon اللي تحمّل.
#[tauri::command(async)]
fn disable_measuring() -> Result<(), String> {
    measure::set_measuring(false)
}

#[tauri::command]
fn measure_permission() -> bool {
    measure::has_permission()
}

/// يضيف الحساب للمجموعة بموافقة المدير (UAC). تشتغل بعد تسجيل خروج ودخول.
#[tauri::command(async)]
fn fix_measure_permission() -> Result<(), String> {
    measure::fix_permission()
}

/// كل حسابات Steam في MESH Account Switcher (واللي ينضاف له بعدين).
#[tauri::command]
fn use_switcher_accounts(app: tauri::AppHandle) -> Result<(), String> {
    mesh_launcher_core::steam_owned::use_switcher()?;
    refresh_owned(app);
    Ok(())
}

/// يحدّث المكتبة، ويجيب أسماء ألعاب الحسابات المختارة في الخلفية.
fn refresh_owned(app: tauri::AppHandle) {
    library::rescan_stores();
    let _ = app.emit("library-changed", 0usize);
    std::thread::spawn(move || {
        if mesh_launcher_core::steam_owned::refresh(&igdb::Net) > 0 {
            enrich(&app, &library::rescan_stores());
        }
    });
}

/// بعد ما تنضاف ألعاب للمكتبة: نبلّغ الواجهة، ونجيب مددها ومعلومات PCGamingWiki على طول
/// (بدل ما تنتظر الفحص الكامل كل ساعة)، ونبلّغ مرة ثانية. ياخذ دقايق، فينادى من خيط بالخلفية.
fn enrich(app: &tauri::AppHandle, games: &[Game]) {
    let _ = app.emit("library-changed", 0usize);
    let creds = secrets::load();
    let _ = mesh_launcher_core::store_meta::refresh_covers(&igdb::Net, games, &|| {
        library::reapply_durations();
        let _ = app.emit("library-changed", 0usize);
    });
    let _ = durations::refresh_with(&igdb::Net, creds.as_ref(), games, &|| {
        library::reapply_durations();
        let _ = app.emit("library-changed", 0usize);
    });
    let refs: Vec<&Game> = games.iter().collect();
    let _ = pcgw::refresh(&igdb::Net, &refs);
    library::reapply_durations();
    let _ = app.emit("library-changed", 0usize);
}

/// هل الاختيار الحالي «كل حسابات السويتشر»؟
#[tauri::command]
fn switcher_mode() -> bool {
    matches!(mesh_launcher_core::steam_owned::choice(), Some(mesh_launcher_core::steam_owned::Choice::Mode(m)) if m == "switcher")
}

/// حساباتك في الإعدادات (الداخل الحين أول، مع التبديل المدمج المباشر).
#[tauri::command(async)]
fn steam_badges() -> Vec<mesh_launcher_core::account_switch::Badge> {
    mesh_launcher_core::account_switch::badges()
}

/// يبدّل حساب Steam بالسويتشر (بدون تشغيل لعبة). ياخذ لين دقيقتين.
#[tauri::command(async)]
fn switch_account(account: u32) -> Result<(), String> {
    mesh_launcher_core::account_switch::switch_to(account)
}

/// الحساب اللي اتعلمناه للعبة (أو null).
#[tauri::command]
fn learned_account(id: String) -> Option<u32> {
    mesh_launcher_core::account_switch::learned(id.strip_prefix("steam:")?)
}

/// الحساب الافتراضي اللي اخترته للعبة (لو في أكثر من حساب).
#[tauri::command]
fn default_account(id: String) -> Option<u32> {
    mesh_launcher_core::account_switch::default_for(id.strip_prefix("steam:")?)
}

#[tauri::command]
fn set_default_account(id: String, account: Option<u32>) -> Result<(), String> {
    let app_id = id.strip_prefix("steam:").ok_or("not a Steam game")?;
    mesh_launcher_core::account_switch::set_default(app_id, account)
}

/// يحفظ إن هاللعبة على هالحساب (بعد ما بدّلت له مرة).
#[tauri::command]
fn learn_account(id: String, account: u32) -> Result<(), String> {
    let app_id = id.strip_prefix("steam:").ok_or("not a Steam game")?;
    mesh_launcher_core::account_switch::learn(app_id, account)
}

/// المساحة الفاضية في الأقراص.
#[tauri::command(async)]
fn disk_space() -> Vec<mesh_launcher_core::hardware::DiskSpace> {
    mesh_launcher_core::hardware::disks()
}

/// حسابات Steam اللي على هالجهاز ولها مكتبة.
#[tauri::command(async)]
fn steam_accounts() -> Vec<mesh_launcher_core::steam_owned::Account> {
    mesh_launcher_core::steam_owned::accounts()
}

/// يحفظ الحسابات المختارة، ويجيب أسماء ألعابها في الخلفية ويحدّث المكتبة.
#[tauri::command]
fn set_steam_accounts(app: tauri::AppHandle, ids: Vec<u32>) -> Result<(), String> {
    mesh_launcher_core::steam_owned::set_accounts(&ids)?;
    refresh_owned(app);
    Ok(())
}

/// كم مفتاح Steam Web API محفوظ.
#[tauri::command]
fn steam_keys_count() -> usize {
    mesh_launcher_core::steam_api::keys().len()
}

/// يتأكد من المفتاح ويحفظه، وبعدها يجيب قوائم الحسابات ويحدّث المكتبة في الخلفية.
#[tauri::command(async)]
fn add_steam_key(app: tauri::AppHandle, key: String) -> Result<(), String> {
    mesh_launcher_core::steam_api::add_key(&igdb::Net, &key)?;
    std::thread::spawn(move || {
        mesh_launcher_core::steam_api::refresh(&igdb::Net, true);
        enrich(&app, &library::rescan_stores());
    });
    Ok(())
}

#[tauri::command]
fn clear_steam_keys(app: tauri::AppHandle) -> Result<(), String> {
    mesh_launcher_core::steam_api::clear_keys()?;
    library::rescan_stores();
    let _ = app.emit("library-changed", 0usize);
    Ok(())
}

/// لعبة مسترجعة وملفاتها لسا على الجهاز، مع حجمها.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LeftoverView {
    app_id: String,
    name: String,
    path: Option<String>,
    size_gb: f64,
}

fn folder_size(dir: &std::path::Path) -> u64 {
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => stack.push(e.path()),
                Ok(m) => total += m.len(),
                Err(_) => {}
            }
        }
    }
    total
}

#[tauri::command(async)]
fn steam_leftovers() -> Vec<LeftoverView> {
    library::leftovers()
        .into_iter()
        .map(|l| {
            let bytes = l.path.as_deref().map(|p| folder_size(std::path::Path::new(p))).unwrap_or(0);
            LeftoverView { app_id: l.app_id, name: l.name, path: l.path, size_gb: (bytes as f64 / 1e9 * 10.0).round() / 10.0 }
        })
        .collect()
}

/// يفتح نافذة الحذف حقت Steam للعبة (Steam يطلب تأكيد ويحذف بطريقته).
#[tauri::command]
fn uninstall_steam_game(app_id: String) -> Result<(), String> {
    if !app_id.chars().all(|c| c.is_ascii_digit()) {
        return Err("bad id".into());
    }
    mesh_launcher_core::launch::open_uri(&format!("steam://uninstall/{app_id}"))
}

/// دقايق اللعب لكل لعبة (Steam من ملفاته، والباقي من حساب البرنامج).
#[tauri::command(async)]
fn playtimes() -> std::collections::BTreeMap<String, u64> {
    mesh_launcher_core::playtime::minutes_for(&library::cached())
}

/// تفاصيل اللعبة لصفحتها (وصف، أنواع، صور، تريلر) من متجر Steam. null لو ما لقيناها.
#[tauri::command(async)]
fn game_details(id: String) -> Option<mesh_launcher_core::details::Details> {
    let game = library::cached().into_iter().find(|g| g.id == id)?;
    mesh_launcher_core::details::for_game(&igdb::Net, &game)
}

/// تفاصيل لعبة من متجر Steam برقمها (لصفحة لعبة في قائمة الرغبات).
#[tauri::command(async)]
fn store_details(app_id: String) -> Option<mesh_launcher_core::details::Details> {
    mesh_launcher_core::details::for_steam_app(&igdb::Net, &app_id)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct FreeGameInfo {
    details: Option<mesh_launcher_core::details::Details>,
    time_to_beat: mesh_launcher_core::game::TimeToBeat,
    hero: Option<String>,
}

/// تطبيع اسم اللعبة للمقارنة بين Epic و Steam (يعامل «and» مثل «&» ويشيل الرموز مثل ™ و –).
fn norm_free_title(s: &str) -> String {
    let lower = s.to_lowercase().replace('&', " and ");
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// يبحث عن رقم اللعبة في Steam بالاسم (يحل حالات مثل «Bread and Fred» <-> «Bread & Fred»).
fn find_steam_for_free(title: &str) -> Option<(String, String)> {
    let wanted = norm_free_title(title);
    if wanted.is_empty() {
        return None;
    }
    let hits = mesh_launcher_core::wishlist::search(&igdb::Net, title);
    // مطابقة تامة بعد التطبيع (and == &)
    if let Some((id, name, _)) = hits.iter().find(|(_, name, _)| norm_free_title(name) == wanted) {
        return Some((id.clone(), name.clone()));
    }
    // احتياطاً: لو الاسم في Epic أطول بشرطة (مثل Firestone – Idle Clicker...)
    if let Some((head, _)) = title.split_once(['–', '—', '-', ':']) {
        let head = head.trim();
        if head.len() >= 4 {
            let head_norm = norm_free_title(head);
            let more = mesh_launcher_core::wishlist::search(&igdb::Net, head);
            if let Some((id, name, _)) = more.iter().find(|(_, name, _)| {
                let n = norm_free_title(name);
                n == wanted || n == head_norm || n.starts_with(&format!("{head_norm} "))
            }) {
                return Some((id.clone(), name.clone()));
            }
        }
    }
    None
}

/// تفاصيل لعبة مجانية (Steam أو Epic) + مدة إنهائها (قصة / إضافات / 100%) + بانر Steam العريض.
#[tauri::command(async)]
fn free_game_details(title: String, app_id: Option<String>) -> FreeGameInfo {
    let matched = app_id
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        .map(|id| (id, title.clone()))
        .or_else(|| find_steam_for_free(&title));
    let (details, hero, mut lookup_game) = if let Some((app_id, steam_name)) = matched {
        let details = mesh_launcher_core::details::for_steam_app(&igdb::Net, &app_id);
        let art = mesh_launcher_core::steam_art::resolve(&igdb::Net, std::slice::from_ref(&app_id));
        let hero = art.get(&app_id).and_then(|a| a.hero.clone().or_else(|| a.header.clone()));
        let game = Game {
            id: format!("steam:{app_id}"),
            name: steam_name,
            platform: "steam".into(),
            platform_id: app_id,
            install_path: None,
            installed: false,
            cover_path: None,
            cover_fallback: None,
            alternatives: Vec::new(),
            launch: None,
            time_to_beat: Default::default(),
            last_played: None,
            ownership: None,
            owner: None,
        };
        (details, hero, game)
    } else {
        let slug: String = title.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
        let mut game = Game {
            id: format!("epic-free:{slug}"),
            name: title,
            platform: "epic".into(),
            platform_id: slug,
            install_path: None,
            installed: false,
            cover_path: None,
            cover_fallback: None,
            alternatives: Vec::new(),
            launch: None,
            time_to_beat: Default::default(),
            last_played: None,
            ownership: None,
            owner: None,
        };
        let details = mesh_launcher_core::details::for_game(&igdb::Net, &game);
        let hero = if let Some(sid) = details.as_ref().map(|d| d.steam_id.as_str()).filter(|s| !s.is_empty()) {
            let sid = sid.to_string();
            game.id = format!("steam:{sid}");
            game.platform = "steam".into();
            game.platform_id = sid.clone();
            mesh_launcher_core::steam_art::resolve(&igdb::Net, std::slice::from_ref(&sid))
                .get(&sid)
                .and_then(|a| a.hero.clone().or_else(|| a.header.clone()))
        } else {
            None
        };
        (details, hero, game)
    };
    let creds = secrets::load();
    let _ = durations::refresh(&igdb::Net, creds.as_ref(), std::slice::from_ref(&lookup_game));
    durations::apply(std::slice::from_mut(&mut lookup_game));
    FreeGameInfo {
        details,
        time_to_beat: lookup_game.time_to_beat,
        hero,
    }
}

/// الألعاب المخفية وقوائمك.
#[tauri::command]
fn get_collections() -> mesh_launcher_core::collections::Collections {
    mesh_launcher_core::collections::load()
}

/// وين نقرا كؤوس اللعبة: رقمها في Steam، أو "local:<رقم>" لو من ملفاتها على الجهاز (ميزة local-ach).
fn trophy_id(game: &Game) -> Option<String> {
    if game.platform == "steam" {
        return Some(game.platform_id.clone());
    }
    // Epic: إنجازاتها الرسمية من Epic (لو داخل حسابك)
    if game.platform == "epic"
        && let Some(ns) = game.launch.as_ref().and_then(|l| mesh_launcher_core::epic_ach::namespace_from_uri(&l.target)) {
            return Some(format!("epic:{ns}"));
        }
    #[cfg(feature = "local-ach")]
    if let Some(app_id) = mesh_launcher_core::local_ach::app_id_for_game(&igdb::Net, game) {
        return Some(format!("local:{app_id}"));
    }
    None
}

/// إنجازات اللعبة: من Steam، أو (ميزة local-ach) من ملفات اللعبة على الجهاز. null = ما لقينا لها إنجازات.
#[tauri::command(async)]
fn game_achievements(id: String) -> Option<mesh_launcher_core::achievements::Achievements> {
    let game = library::cached().into_iter().find(|g| g.id == id)?;
    let tid = trophy_id(&game)?;
    if let Some(ns) = tid.strip_prefix("epic:") {
        return mesh_launcher_core::epic_ach::for_namespace(&igdb::Net, ns, !mesh_launcher_core::util::is_en());
    }
    #[cfg(feature = "local-ach")]
    if let Some(app_id) = tid.strip_prefix("local:") {
        return mesh_launcher_core::local_ach::for_app(&igdb::Net, app_id, !mesh_launcher_core::util::is_en());
    }
    mesh_launcher_core::achievements::for_app(&igdb::Net, &tid)
}

/// النسخة تقرا الإنجازات من ملفات الجهاز؟ (الواجهة والسياسة)
#[tauri::command]
fn has_local_achievements() -> bool {
    mesh_launcher_core::achievements::HAS_LOCAL
}

/// الواجهة أول ما تفتح: إشعار انضغط وهي مقفولة؟ (وين تروح)
#[tauri::command]
fn take_notification_open() -> Option<notify::Open> {
    notify::take_pending()
}

/// متى نزلت كل لعبة مثبتة (لقائمة «جديد»).
#[tauri::command(async)]
fn installed_times() -> std::collections::BTreeMap<String, u64> {
    library::installed_times(&library::cached())
}

/// شاشات الترحيب: أول مرة بس على جهاز جديد.
#[tauri::command]
fn welcome_needed() -> bool {
    mesh_launcher_core::welcome::needed()
}

#[tauri::command]
fn welcome_done() -> Result<(), String> {
    mesh_launcher_core::welcome::done()
}

/// «السياسة» ← «شكر»: يفتح ملف رخص المشاريع المفتوحة اللي داخل البرنامج.
#[tauri::command]
fn open_notices(app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    use tauri_plugin_opener::OpenerExt;
    let file = app.path().resource_dir().map_err(|e| e.to_string())?.join("THIRD-PARTY-NOTICES.txt");
    if !file.is_file() {
        return Err("THIRD-PARTY-NOTICES.txt not found".into());
    }
    app.opener().open_path(file.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

/// يفتح MESH Ranks اللي ينزل مع M Launcher (`mesh-ranks\MeshRanks.exe`). ويندوز يسأل «نعم/لا»
/// لأن MESH Ranks يشتغل كمسؤول (عشان يقدر يقرا شاشة اللعبة وزر F9 وهي شغالة كمسؤول).
/// لو فيه MESH Ranks شغال أصلاً (أي نسخة) ما يفتح ثاني: MESH Ranks يقفل النسخة القديمة لما تفتح نسخة جديدة،
/// فكان بيبدّل نسخة الشخص بالنسخة اللي مع M Launcher. يرجع `false` لما يكون شغال.
#[tauri::command(async)]
fn open_mesh_ranks(app: tauri::AppHandle) -> Result<bool, String> {
    use tauri::Manager;
    use tauri_plugin_opener::OpenerExt;
    if mesh_launcher_core::account_switch::any_process_running(&["MeshRanks.exe"]) {
        return Ok(false);
    }
    let exe = app.path().resource_dir().map_err(|e| e.to_string())?.join("mesh-ranks").join("MeshRanks.exe");
    if !exe.is_file() {
        return Err("MESH Ranks not found".into());
    }
    app.opener().open_path(exe.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())?;
    Ok(true)
}

/// MESH Ranks انثبت مع البرنامج؟ (اختياري في المثبّت)
#[tauri::command]
fn has_mesh_ranks(app: tauri::AppHandle) -> bool {
    use tauri::Manager;
    app.path().resource_dir().is_ok_and(|d| d.join("mesh-ranks").join("MeshRanks.exe").is_file())
}

/// النسخة فيها HowLongToBeat؟ (عشان صفحة المصادر تذكره)
#[tauri::command]
fn has_hltb() -> bool {
    mesh_launcher_core::durations::HAS_HLTB
}

/// «التخزين»: كم ماخذ البرنامج، وكم منه كاش ينمسح.
#[tauri::command(async)]
fn storage_info() -> mesh_launcher_core::storage::Info {
    mesh_launcher_core::storage::info()
}

/// يمسح الكاش وملفات تنجاب من جديد. يرجع كم ميجا.
#[tauri::command(async)]
fn storage_clean() -> f64 {
    mesh_launcher_core::storage::clean()
}

/// كل الألعاب المثبتة على الجهاز مع قرصها (C: / D: / ...) وحجمها إن توفّر.
#[tauri::command(async)]
fn installed_games_storage() -> Vec<mesh_launcher_core::storage::InstalledGame> {
    mesh_launcher_core::storage::installed(&library::cached())
}

/// الألعاب المثبتة اللي ما لعبتها من `days` يوم، الأكبر أول.
#[tauri::command(async)]
fn unused_games(days: u64) -> Vec<mesh_launcher_core::storage::Unused> {
    mesh_launcher_core::storage::unused(&library::cached(), days)
}

/// حذف اللعبة مباشرة (بأسلوب Revo Uninstaller): Steam يفتح حذفه المباشر، Epic و Xbox يحذفون فوراً،
/// وباقي المتاجر تشغّل مزيل البرامج الرسمي من سجل ويندوز أو تحذف المجلد الآمن وتحدّث المكتبة.
#[tauri::command(async)]
fn uninstall_game(app: tauri::AppHandle, id: String) -> Result<mesh_launcher_core::uninstall::UninstallOutcome, String> {
    let game = find_game(&id)?;
    let outcome = mesh_launcher_core::uninstall::run(&game)?;
    if outcome.rescan {
        let _ = library::rescan_stores();
        refresh_tray(&app);
        let _ = app.emit("library-changed", 0usize);
    }
    Ok(outcome)
}

/// يفتح نافذة تسجيل دخول حساب Steam جديد لإضافته للتبديل السريع ومكتبات Steam (بدون نسيان الحسابات الحالية).
#[tauri::command(async)]
fn add_steam_account() -> Result<(), String> {
    mesh_launcher_core::account_switch::open_add_account()
}

/// ملاحظتك على اللعبة.
#[tauri::command]
fn game_note(id: String) -> mesh_launcher_core::collections::Note {
    mesh_launcher_core::collections::note(&id)
}

#[tauri::command]
fn set_game_note(id: String, text: String) -> Result<(), String> {
    mesh_launcher_core::collections::set_note(&id, &text)
}

#[tauri::command]
fn save_collections(collections: mesh_launcher_core::collections::Collections) -> Result<(), String> {
    mesh_launcher_core::collections::save(&collections)
}

/// للإحصائيات: وقت اللعب يوم بيوم (ثواني، من البرنامج) ودقايق آخر أسبوعين لكل لعبة.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PlayStats {
    daily: std::collections::BTreeMap<String, std::collections::BTreeMap<String, u64>>,
    two_weeks: std::collections::BTreeMap<String, u64>,
}

/// «سنتك في الألعاب»: ملخص السنة.
#[tauri::command(async)]
fn year_recap(year: i32) -> mesh_launcher_core::recap::Recap {
    mesh_launcher_core::recap::year(&library::cached(), year)
}

#[tauri::command(async)]
fn play_stats() -> PlayStats {
    PlayStats {
        daily: mesh_launcher_core::playtime::daily(),
        two_weeks: mesh_launcher_core::playtime::two_weeks_for(&library::cached()),
    }
}

/// التنزيلات والتحديثات في Steam و Epic (كم بالمية، وشغالة ولا واقفة).
#[tauri::command(async)]
fn store_downloads() -> std::collections::BTreeMap<String, mesh_launcher_core::game::Download> {
    let mut all = mesh_launcher_core::steam::downloads();
    all.extend(mesh_launcher_core::epic::downloads());
    all.extend(mesh_launcher_core::legendary::active_store_download());
    all
}

/// آخر مرة لعبت كل لعبة بالضبط (ثواني يونكس).
#[tauri::command(async)]
fn last_played() -> std::collections::BTreeMap<String, u64> {
    mesh_launcher_core::playtime::last_played_for(&library::cached())
}

/// إعداد التطبيق التلقائي بعد كل قياس.
#[tauri::command]
fn get_auto_apply() -> mesh_launcher_core::apply::AutoApply {
    mesh_launcher_core::apply::auto_apply()
}

#[tauri::command]
fn set_auto_apply(setting: mesh_launcher_core::apply::AutoApply) -> Result<(), String> {
    mesh_launcher_core::apply::set_auto_apply(&setting)
}

/// متى نقيس: كل مرة أو مرة وحدة لكل لعبة.
#[tauri::command]
fn get_measure_mode() -> measure::MeasureMode {
    measure::mode()
}

#[tauri::command]
fn set_measure_mode(mode: measure::MeasureMode) -> Result<(), String> {
    measure::set_mode(&mode)
}

/// «قِس المرة الجاية» لهاللعبة (أو إلغاؤه).
#[tauri::command]
fn request_measure(id: String, on: bool) -> Result<(), String> {
    measure::request(&id, on)
}

/// الألعاب اللي بتنقاس جلستها الجاية بطلب المستخدم.
#[tauri::command]
fn measure_requests() -> Vec<String> {
    measure::requested()
}

/// هل البرنامج يشتغل مع ويندوز؟
#[tauri::command]
fn get_autostart() -> bool {
    mesh_launcher_core::autostart::is_enabled()
}

#[tauri::command]
fn set_autostart(on: bool) -> Result<(), String> {
    mesh_launcher_core::autostart::set_enabled(on)
}

/// يضبط حواف نافذة ويندوز 11 بدون خط أبيض خارجي (إطار داكن + زوايا ناعمة + بدون حد خارجي).
#[cfg(windows)]
fn style_main_window(window: &tauri::WebviewWindow) {
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            attr: u32,
            value: *const core::ffi::c_void,
            size: u32,
        ) -> i32;
    }
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWCP_ROUND: u32 = 2;
    const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;

    let Ok(hwnd) = window.hwnd() else { return };
    let hwnd = hwnd.0 as isize;
    let dark: u32 = 1;
    let round: u32 = DWMWCP_ROUND;
    let no_border: u32 = DWMWA_COLOR_NONE;
    unsafe {
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark as *const u32).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&round as *const u32).cast(), 4);
        DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, (&no_border as *const u32).cast(), 4);
    }
}

/// يرجّع النافذة من جنب الساعة. لو كانت مقفولة (عشان تفضي الذاكرة) نسويها من جديد.
pub(crate) fn show_main(app: &tauri::AppHandle) {
    use tauri::Manager;
    let window = match app.get_webview_window("main") {
        Some(window) => window,
        None => {
            let Some(config) = app.config().app.windows.first() else { return };
            match tauri::WebviewWindowBuilder::from_config(app, config).and_then(|b| b.build()) {
                Ok(window) => window,
                Err(_) => return,
            }
        }
    };
    #[cfg(windows)]
    style_main_window(&window);
    theme_icon::apply_to_window(&window);
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

/// النافذة انقفلت عشان لعبة شغالة، وترجع لما تنقفل.
static HIDDEN_FOR_GAME: AtomicBool = AtomicBool::new(false);

/// يقفل نافذة البرنامج لو كانت ظاهرة (وقت اللعب). يرجع true لو قفلها، عشان نرجّعها بعد اللعبة.
fn hide_while_playing(app: &tauri::AppHandle) -> bool {
    use tauri::Manager;
    let Some(window) = app.get_webview_window("main") else { return false };
    if !window.is_visible().unwrap_or(false) {
        return false;
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window("main") {
            let _ = window.destroy();
        }
    });
    true
}

/// آخر 5 ألعاب مثبتة لعبتها (الأحدث أول): لقائمة الأيقونة جنب الساعة.
fn recent_games() -> Vec<Game> {
    // برامج تشتغل طول الوقت (مثل Wallpaper Engine) مو ألعاب
    let games: Vec<Game> = library::cached().into_iter().filter(|g| g.installed && !measure::always_on(&g.id)).collect();
    let last = mesh_launcher_core::playtime::last_played_for(&games);
    let mut played: Vec<(u64, Game)> = games.into_iter().filter_map(|g| last.get(&g.id).copied().filter(|t| *t > 0).map(|t| (t, g))).collect();
    played.sort_by_key(|a| std::cmp::Reverse(a.0));
    played.into_iter().take(5).map(|(_, g)| g).collect()
}

/// قائمة الأيقونة: آخر ألعابك (ضغطة تشغّلها على طول)، وبعدها «افتح» و«اقفل البرنامج».
fn tray_menu<R: tauri::Runtime, M: tauri::Manager<R>>(app: &M) -> tauri::Result<tauri::menu::Menu<R>> {
    use mesh_launcher_core::util::tr;
    use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
    let mut items: Vec<Box<dyn IsMenuItem<R>>> = Vec::new();
    let recent = recent_games();
    if !recent.is_empty() {
        items.push(Box::new(MenuItem::with_id(app, "recent-title", tr("آخر ألعابك", "Recent games"), false, None::<&str>)?));
        for game in &recent {
            let name: String = if game.name.chars().count() > 40 { game.name.chars().take(38).chain("…".chars()).collect() } else { game.name.clone() };
            items.push(Box::new(MenuItem::with_id(app, format!("play:{}", game.id), format!("▶  {name}"), true, None::<&str>)?));
        }
        items.push(Box::new(PredefinedMenuItem::separator(app)?));
    }
    items.push(Box::new(MenuItem::with_id(app, "open", tr("افتح M Launcher", "Open M Launcher"), true, None::<&str>)?));
    items.push(Box::new(MenuItem::with_id(app, "policy", tr("السياسة ومصادر البيانات", "Policy & data sources"), true, None::<&str>)?));
    items.push(Box::new(MenuItem::with_id(app, "quit", tr("اقفل البرنامج", "Quit"), true, None::<&str>)?));
    let refs: Vec<&dyn IsMenuItem<R>> = items.iter().map(|b| b.as_ref()).collect();
    Menu::with_items(app, &refs)
}

/// يحدّث قائمة الأيقونة (بعد ما تلعب، أو لما المكتبة تتغير).
fn refresh_tray(app: &tauri::AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let (Some(tray), Ok(menu)) = (handle.tray_by_id("main"), tray_menu(&handle)) {
            let _ = tray.set_menu(Some(menu));
        }
    });
}

/// تشغيل من قائمة الأيقونة: على حساب Steam الحالي. لو Steam رفض (اللعبة على حساب ثاني)
/// نجرب متجر ثاني هي مثبتة فيه، وإلا نفتح النافذة ونسألك تبدّل الحساب.
fn launch_from_tray(app: &tauri::AppHandle, id: String) {
    use tauri_plugin_notification::NotificationExt;
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(err) = library::launch(&id, None) {
            mesh_launcher_core::errlog::log("tray-launch", &format!("{id}: {err}"));
            let _ = app.notification().builder().title("M Launcher").body(err).show();
            return;
        }
        if library::preferred(&id).is_some() {
            return;
        }
        let Some(game) = library::cached().into_iter().find(|g| g.id == id && g.installed) else { return };
        use mesh_launcher_core::account_switch;
        if !account_switch::launch_refused(&game) {
            return;
        }
        if let Some(alt) = game.alternatives.first() {
            if mesh_launcher_core::launch::run(&alt.launch).is_ok() {
                library::prefer(&game.id, &alt.platform);
            }
        } else if let Some(target) = account_switch::owner_target(&game) {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || show_main(&handle));
            // ننتظر الواجهة تفتح وتسمع، وبعدين نسألها تبدّل الحساب.
            std::thread::sleep(std::time::Duration::from_secs(4));
            let _ = app.emit("needs-switch", (game.id.clone(), target));
        }
    });
}

/// الأيقونة جنب الساعة: ضغطة تفتح النافذة، وزر يمين فيه آخر ألعابك و«افتح» و«اقفل البرنامج».
fn tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let menu = tray_menu(app)?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("M Launcher")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "policy" => notify::clicked(app, notify::Open::Policy),
            "quit" => app.exit(0),
            id => {
                if let Some(game_id) = id.strip_prefix("play:") {
                    launch_from_tray(app, game_id.to_string());
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = theme_icon::startup_icon().or_else(|| app.default_window_icon().cloned()) {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

/// النافذة متصغّرة: نقول للمتصفح الداخلي (WebView2) إنه مخفي، فيوقف الرسم والحركات والمؤقتات.
/// بدون هذا، النافذة المتصغّرة كانت تاكل نواة كاملة من المعالج (قسناها: 7.5% من الجهاز كله و 700 ميقا).
#[cfg(windows)]
fn sleep_when_minimized(window: &tauri::Window) {
    use tauri::Manager;
    let Some(webview) = window.app_handle().get_webview_window(window.label()) else { return };
    let visible = !window.is_minimized().unwrap_or(false) && window.is_visible().unwrap_or(true);
    webview_awake(&webview, visible);
}

/// المتصفح الداخلي لنافذة: صاحي (عادي)، أو نايم (ما يرسم، وذاكرته قليلة). نوافذ Steam المخفية نايمة دايم.
#[cfg(windows)]
pub(crate) fn webview_awake(webview: &tauri::WebviewWindow, visible: bool) {
    let _ = webview.with_webview(move |w| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
        };
        use windows_core::Interface;
        let controller = w.controller();
        let _ = controller.SetIsVisible(visible);
        // ذاكرة أقل وهي متصغّرة (WebView2 يرمي الكاش اللي يقدر يرجّعه)
        if let Ok(core) = controller.CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
            let level = if visible { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW };
            let _ = core.SetMemoryUsageTargetLevel(level);
        }
    });
}

pub fn run() {
    // نسخة قديمة معلّقة؟ نقفلها عشان الضغط على الأيقونة يفتح البرنامج دايماً
    rescue::replace_hung_copy();
    tauri::Builder::default()
        .on_window_event(|window, event| {
            // نافذة البرنامج انقفلت (جنب الساعة أو وقت لعب): نسكر نوافذ Steam المخفية بعد
            if window.label() == "main" {
                let gone = matches!(event, tauri::WindowEvent::Destroyed);
                let was = steam_web::UI_OPEN.swap(!gone, std::sync::atomic::Ordering::Relaxed);
                if gone && was {
                    std::thread::spawn(steam_web::stop_watch);
                }
            }
            #[cfg(windows)]
            if matches!(event, tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Focused(true)) {
                sleep_when_minimized(window);
            }
        })
        // نسخة وحدة بس: لو انفتح مرة ثانية (مثلاً شغّال من ويندوز وفتحته بيدك) نرجّع النافذة
        // بدل ما يشتغل مراقب ثاني ويقيس اللعبة مرتين.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        toggle_main(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            rescue::watchdog(app.handle().clone());
            rescue::phase("autostart");
            mesh_launcher_core::autostart::on_launch();
            measure::remove_downloaded_copy();
            // كاش نوافذ Steam و Discord المخفية: ينظّف لو كبر (قبل ما تنفتح، الدخول ما ينلمس)
            std::thread::spawn(mesh_launcher_core::webcache::run);
            rescue::phase("tray");
            tray(app)?;
            std::thread::spawn(theme_icon::ensure_startup_shortcuts);
            trophy::start(app.handle().clone());
            rescue::phase("shortcut");
            set_shortcut(app.handle(), mesh_launcher_core::session::settings().shortcut);
            rescue::phase("window");
            // من التشغيل التلقائي يفتح مخفي جنب الساعة بدون نافذة أصلاً (ما تاخذ ذاكرة)، وإلا تطلع النافذة.
            if std::env::args().any(|a| a == mesh_launcher_core::autostart::HIDDEN_ARG) {
                use tauri::Manager;
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.destroy();
                }
            } else {
                show_main(app.handle());
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || watcher(handle));
            rescue::phase("running");
            Ok(())
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            cached_library,
            scan_library,
            launch_game,
            remove_game,
            suggest_game_name,
            add_external_game,
            igdb_ready,
            save_igdb_keys,
            clear_igdb_keys,
            export_data_backup,
            wishlist_progress,
            log_error,
            error_log,
            clear_error_log,
            export_error_log,
            import_data_backup,
            restart_app,
            recovered_files,
            refresh_durations,
            set_manual_duration,
            device_info,
            game_preset,
            diagnose_game,
            refresh_game_info,
            estimate_game,
            game_measurements,
            set_language,
            settings_plan,
            apply_settings,
            restore_settings,
            get_autostart,
            set_autostart,
            get_auto_apply,
            set_auto_apply,
            get_measure_mode,
            set_measure_mode,
            request_measure,
            measure_requests,
            measure_permission,
            measuring_enabled,
            enable_measuring,
            disable_measuring,
            fix_measure_permission,
            steam_accounts,
            steam_badges,
            switch_account,
            add_steam_account,
            disk_space,
            learn_account,
            learned_account,
            set_steam_accounts,
            use_switcher_accounts,
            switcher_mode,
            switch_needed,
            switch_and_launch,
            game_accounts,
            steam_keys_count,
            add_steam_key,
            clear_steam_keys,
            steam_leftovers,
            uninstall_steam_game,
            playtimes,
            last_played,
            store_downloads,
            game_news,
            epic_free_games,
            open_epic_page,
            steam_top_games,
            steam_libraries,
            wishlist_state,
            refresh_wishlist,
            set_wishlist_settings,
            remove_wishlist_item,
            restore_hidden_wishlist,
            wishlist_search,
            steam_web_login,
            default_account,
            set_default_account,
            steam_sale,
            radar_state,
            refresh_radar,
            set_radar_loves,
            discord_setup,
            discord_ready,
            store_details,
            free_game_details,
            test_notification,
            sync_wishlist,
            steam_art_cached,
            steam_art,
            steam_web_logout,
            open_steam_store,
            open_steam_url,
            open_steam_bundle,
            price_history,
            save_info,
            backup_saves,
            open_save_backups,
            open_game_folder,
            test_session_summary,
            check_app_update,
            install_app_update,
            updater_repo,
            set_updater_repo,
            get_session_settings,
            set_session_settings,
            app_choices,
            game_details,
            get_collections,
            save_collections,
            game_note,
            storage_info,
            has_hltb,
            open_notices,
            open_mesh_ranks,
            has_mesh_ranks,
            has_local_achievements,
            epic_login,
            rename_game,
            epic_logout,
            epic_account,
            legendary_status,
            set_app_icon,
            steam_launch_state,
            legendary_set_dir,
            legendary_login,
            legendary_logout,
            legendary_active,
            legendary_cancel,
            legendary_install,
            welcome_needed,
            installed_times,
            take_notification_open,
            trophy::trophy_next,
            trophy::trophy_close,
            trophy::trophy_settings,
            trophy::set_trophy_settings,
            trophy::trophy_test,
            open_steam_settings,
            steam_toasts_muted,
            set_steam_toasts_muted,
            trophy_profile,
            welcome_done,
            storage_clean,
            installed_games_storage,
            unused_games,
            uninstall_game,
            game_achievements,
            set_game_note,
            play_stats,
            year_recap,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        // إغلاق النافذة يقفلها فعلاً (الواجهة تفضي قريب 350 ميجا)، بس البرنامج نفسه يكمل جنب الساعة
        // ويراقب ويقيس. الخروج الكامل من قائمة الأيقونة («اقفل البرنامج»).
        .run(|_app, event| {
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}

#[cfg(test)]
mod tray_real {
    /// قائمة أيقونة الساعة من بياناتك الحقيقية (يدوي: cargo test -p m-launcher --lib -- --ignored tray_recent --nocapture).
    #[test]
    #[ignore]
    fn tray_recent() {
        for g in super::recent_games() {
            println!("  ▶ {} [{}] installed={}", g.name, g.platform, g.installed);
        }
    }

    #[test]
    fn epic_free_title_normalization_matches_steam_names() {
        assert_eq!(super::norm_free_title("Bread and Fred"), super::norm_free_title("Bread & Fred"));
        assert_eq!(super::norm_free_title("Firestone – Idle Clicker!"), "firestone idle clicker");
    }
}
