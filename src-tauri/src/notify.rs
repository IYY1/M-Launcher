//! إشعارات ويندوز اللي تفتح المكان الصح لما تضغطها: صفحة اللعبة، أو قائمة الرغبات.
//!
//! إضافة Tauri للإشعارات ما تبلّغنا لما تنضغط، فنرسلها بنفسنا (نفس المكتبة اللي تحتها) ومعها
//! «لما تنضغط». البرنامج دايم شغال جنب الساعة، فيستلم الضغطة: يفتح نافذته (أو يسويها من جديد)
//! ويقول للواجهة وين تروح. ولو الواجهة لسا ما جهزت، الطلب ينحفظ وتاخذه أول ما تفتح.

use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// وين يودّيك الإشعار لما تضغطه.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "camelCase")]
pub enum Open {
    /// صفحة لعبة من المكتبة (رقمها عندنا، مثل "steam:620").
    Game(String),
    /// قائمة الرغبات، ولعبة منها لو فيه (رقمها في Steam).
    Wishlist(Option<String>),
    /// الرئيسية بس.
    Home,
    /// صفحة «السياسة».
    Policy,
}

/// آخر ضغطة ما وصلت للواجهة (لأن النافذة كانت مقفولة وانسوت من جديد).
static PENDING: Mutex<Option<Open>> = Mutex::new(None);

/// الواجهة أول ما تفتح: فيه إشعار انضغط وتبيني أروح له؟
pub fn take_pending() -> Option<Open> {
    PENDING.lock().ok().and_then(|mut p| p.take())
}

pub(crate) fn clicked(app: &AppHandle, open: Open) {
    if let Ok(mut p) = PENDING.lock() {
        *p = Some(open.clone());
    }
    crate::show_main(app);
    // لو الواجهة شغالة تستلمه على طول وتمسح المحفوظ، ولو انسوت من جديد تاخذه بـ take_pending
    let _ = app.emit("notification-open", open);
}

/// شكل الإشعار الأجمل: صورة اللعبة العريضة فوق، وغلافها بدل أيقونة البرنامج، وأزرار «العب» و«افتح».
#[derive(Default, Clone)]
pub struct Rich {
    pub hero: Option<std::path::PathBuf>,
    pub cover: Option<std::path::PathBuf>,
    /// رقم اللعبة لزر «العب» (لعبة مثبتة بس).
    pub play: Option<String>,
    /// سطر ثاني تحت النص (مثل الكؤوس اللي فتحتها).
    pub extra: Option<String>,
}

impl Rich {
    /// صور لعبة من مكتبتك، وزر «العب» لو هي مثبتة.
    pub fn game(game: &mesh_launcher_core::game::Game) -> Self {
        let (hero, cover) = mesh_launcher_core::toast_art::for_game(game);
        Rich { hero, cover, play: game.installed.then(|| game.id.clone()), extra: None }
    }

    /// صور لعبة في متجر Steam برقمها (قائمة الرغبات)، بدون زر «العب».
    pub fn steam_app(app_id: &str) -> Self {
        let (hero, cover) = mesh_launcher_core::toast_art::for_steam_app(app_id);
        Rich { hero, cover, play: None, extra: None }
    }
}

/// يعرض إشعار، ولما ينضغط يفتح `open`.
pub fn show(app: &AppHandle, title: &str, body: &str, open: Open) {
    show_rich(app, title, body, open, Rich::default());
}

/// نفس `show` مع صورة اللعبة وغلافها وأزرارها (اللي موجود منها).
pub fn show_rich(app: &AppHandle, title: &str, body: &str, open: Open, rich: Rich) {
    #[cfg(windows)]
    if installed() {
        use mesh_launcher_core::util::tr;
        let app = app.clone();
        let mut toast = tauri_winrt_notification::Toast::new(&app.config().identifier.clone())
            .title(title)
            .text1(body)
            .sound(Some(tauri_winrt_notification::Sound::Default));
        if let Some(extra) = rich.extra.as_deref().filter(|e| !e.is_empty()) {
            toast = toast.text2(extra);
        }
        if let Some(hero) = &rich.hero {
            toast = toast.hero(hero, "");
        }
        if let Some(cover) = &rich.cover {
            toast = toast.icon(cover, tauri_winrt_notification::IconCrop::Square, "");
        }
        if rich.play.is_some() {
            toast = toast.add_button(tr("▶ العب", "▶ Play"), "play").add_button(tr("افتح", "Open"), "open");
        }
        let play = rich.play.clone();
        let result = toast
            .on_activated(move |action| {
                // زر «العب»: يشغّل اللعبة على طول بدون ما يفتح البرنامج
                if action.as_deref() == Some("play")
                    && let Some(id) = play.clone() {
                        std::thread::spawn(move || {
                            if let Err(e) = mesh_launcher_core::library::launch(&id, None) {
                                mesh_launcher_core::errlog::log("toast-play", &format!("{id}: {e}"));
                            }
                        });
                        return Ok(());
                    }
                let (app2, open) = (app.clone(), open.clone());
                let _ = app.run_on_main_thread(move || clicked(&app2, open));
                Ok(())
            })
            .show();
        if result.is_ok() {
            return;
        }
    }
    // نسخة التطوير (ما لها اسم مسجّل في ويندوز) أو فشل: الإشعار العادي بدون ضغطة
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title(title).body(body).show();
}

/// ويندوز يعرض إشعارات البرنامج باسمه بس لما يكون مثبّت (له اختصار في قائمة ابدأ). من مجلد البناء ما ينفع.
#[cfg(windows)]
fn installed() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let dir = exe.parent().map(|d| d.to_string_lossy().to_lowercase()).unwrap_or_default();
    !(dir.ends_with("\\target\\debug") || dir.ends_with("\\target\\release"))
}
