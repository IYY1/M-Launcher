//! حالتك في Discord: «يلعب Marvel Rivals · عن طريق MESH Launcher» مع صورة اللعبة ومدة اللعب.
//!
//! يكلّم تطبيق Discord اللي على جهازك مباشرة (نفس الطريقة اللي تستخدمها الألعاب)، بدون نت ولا حساب.
//! لو Discord مقفل ما يصير شي، ويحاول مرة ثانية مع اللعبة الجاية.
//!
//! رقم التطبيق (Application ID) ينحط مرة وحدة: صاحب البرنامج يسوي تطبيق «MESH Launcher» في
//! Discord Developer Portal من نافذة داخل البرنامج (مقفلة على discord.com)، والبرنامج ياخذ الرقم
//! من عنوان الصفحة بروحه. بعدها ينكتب في `APP_ID` فيطلع لكل اللي يستخدمون البرنامج بدون أي خطوة.

use discord_rich_presence::activity::{Activity, ActivityType, Assets, StatusDisplayType, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use mesh_launcher_core::util::{self, tr};
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

/// رقم تطبيق «MESH Launcher» في Discord Developer Portal (مكتوب داخل البرنامج للكل).
/// فاضي = ناخذه من `discord.json` (اللي تحفظه نافذة التجهيز).
pub const APP_ID: &str = "1573358576888582295";
const SAVED: &str = "discord.json";
const SETUP_WINDOW: &str = "discord-setup";
const PORTAL: &str = "https://discord.com/developers/applications";

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct Saved {
    app_id: String,
}

/// رقم التطبيق: المكتوب في البرنامج، أو المحفوظ من نافذة التجهيز.
pub fn app_id() -> String {
    if !APP_ID.is_empty() {
        return APP_ID.to_string();
    }
    util::read_json::<Saved>(SAVED).map(|s| s.app_id).unwrap_or_default()
}

/// صفحة من Discord نفسه (https). أي رابط ثاني ينفتح في متصفحك.
fn is_discord(url: &Url) -> bool {
    let Some(host) = url.host_str() else { return false };
    url.scheme() == "https" && (host == "discord.com" || host.ends_with(".discord.com"))
}

/// رقم التطبيق من عنوان صفحته في البوابة (`/developers/applications/<رقم>/...`). دالة صافية.
pub fn id_from_url(url: &str) -> Option<String> {
    let rest = url.split("/developers/applications/").nth(1)?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    (id.len() >= 17).then_some(id)
}

/// يفتح بوابة مطوّري Discord في نافذة داخل البرنامج. تدخل بحسابك في صفحة Discord نفسها،
/// تسوي تطبيق، والبرنامج ياخذ رقمه من عنوان الصفحة بس (ما يقرا شي ثاني). من خارج الخيط الرئيسي.
pub fn open_setup(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(SETUP_WINDOW) {
        let _ = w.set_focus();
        return Ok(());
    }
    let (tx, rx) = mpsc::channel::<String>();
    let nav_tx = tx.clone();
    let (nav_app, popup_app) = (app.clone(), app.clone());
    let mut builder = WebviewWindowBuilder::new(app, SETUP_WINDOW, WebviewUrl::External(Url::parse(PORTAL).map_err(|e| e.to_string())?))
        .title(tr("M Launcher · تجهيز Discord", "M Launcher · Discord setup"));
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone()).map_err(|e| e.to_string())?;
    }
    builder
        .inner_size(1100.0, 800.0)
        .data_directory(util::data_dir()?.join("discord-web"))
        .on_navigation(move |url| {
            let ok = is_discord(url);
            if ok {
                let _ = nav_tx.send(url.to_string());
            } else if matches!(url.scheme(), "http" | "https") {
                let _ = nav_app.opener().open_url(url.as_str(), None::<&str>);
            }
            ok
        })
        .on_new_window(move |url, _| {
            if matches!(url.scheme(), "http" | "https") {
                let _ = popup_app.opener().open_url(url.as_str(), None::<&str>);
            }
            NewWindowResponse::Deny
        })
        .on_page_load(move |window, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                if let Some(host) = payload.url().host_str() {
                    let _ = window.set_title(&format!("{} · 🔒 {host}", tr("جهّز Discord لـ M Launcher", "Set up Discord for M Launcher")));
                }
                let _ = tx.send(payload.url().to_string());
            }
        })
        .build()
        .map_err(|e| e.to_string())?;
    let app = app.clone();
    std::thread::spawn(move || loop {
        match rx.recv_timeout(Duration::from_secs(1)) {
            Ok(url) => {
                // البوابة تغيّر العنوان بدون تحميل صفحة جديدة أحياناً: نشيك العنوان الحالي بعد.
                let current = app.get_webview_window(SETUP_WINDOW).and_then(|w| w.url().ok()).map(|u| u.to_string()).unwrap_or_default();
                if let Some(id) = id_from_url(&url).or_else(|| id_from_url(&current))
                    && app_id() != id {
                        let _ = util::write_json(SAVED, &Saved { app_id: id.clone() });
                        let _ = app.emit("discord-ready", id);
                    }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                let Some(w) = app.get_webview_window(SETUP_WINDOW) else { break };
                if let Some(id) = w.url().ok().and_then(|u| id_from_url(u.as_str()))
                    && app_id() != id {
                        let _ = util::write_json(SAVED, &Saved { app_id: id.clone() });
                        let _ = app.emit("discord-ready", id);
                    }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    });
    Ok(())
}
/// اسم صورة الشعار المرفوعة في التطبيق (Rich Presence → Art Assets).
const LOGO: &str = "mesh";

static CLIENT: Mutex<Option<DiscordIpcClient>> = Mutex::new(None);

/// يعرض اللعبة في حالتك. `image`: رابط صورة اللعبة (أو None = شعار البرنامج). `started`: ثواني يونكس.
pub fn playing(name: &str, image: Option<String>, started: i64) {
    let id = app_id();
    if id.is_empty() || !mesh_launcher_core::session::settings().discord {
        return;
    }
    let Ok(mut slot) = CLIENT.lock() else { return };
    if slot.is_none() {
        let mut client = DiscordIpcClient::new(&id);
        if client.connect().is_err() {
            return; // Discord مو شغال
        }
        *slot = Some(client);
    }
    let large = image.unwrap_or_else(|| LOGO.to_string());
    let activity = Activity::new()
        .name(name)
        .details(name)
        .state(tr("عن طريق M Launcher", "via M Launcher"))
        .activity_type(ActivityType::Playing)
        .status_display_type(StatusDisplayType::Name)
        .timestamps(Timestamps::new().start(started))
        .assets(Assets::new().large_image(large.as_str()).large_text(name).small_image(LOGO).small_text("M Launcher"));
    let failed = slot.as_mut().is_some_and(|c| c.set_activity(activity).is_err());
    if failed {
        *slot = None; // Discord انقفل: نتصل من جديد المرة الجاية
    }
}

/// يشيل الحالة (خلصت اللعبة، أو طفيت الميزة).
pub fn stop() {
    if let Ok(mut slot) = CLIENT.lock() {
        if let Some(client) = slot.as_mut() {
            let _ = client.clear_activity();
            let _ = client.close();
        }
        *slot = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_app_id_from_the_portal_address() {
        assert_eq!(id_from_url("https://discord.com/developers/applications/1309876543210987654/information").as_deref(), Some("1309876543210987654"));
        assert_eq!(id_from_url("https://discord.com/developers/applications"), None);
        assert_eq!(id_from_url("https://discord.com/developers/applications/12/information"), None);
        assert!(is_discord(&Url::parse("https://discord.com/login").unwrap()));
        assert!(!is_discord(&Url::parse("https://discord.com.evil.example/").unwrap()));
        assert!(!is_discord(&Url::parse("http://discord.com/").unwrap()));
    }
}
