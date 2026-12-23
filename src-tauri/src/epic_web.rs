//! دخول Epic داخل البرنامج (للكؤوس وللتحميل السريع عبر Legendary):
//! تكتب الباسورد في صفحة Epic نفسها، والبرنامج ما يشوفه.
//!
//! بعد الدخول Epic يوديك لصفحة فيها «رمز دخول» (JSON). سكربت صغير في نفس الصفحة ياخذ الرمز ويرسله لنا
//! عن طريق رابط وهمي (`mesh-launcher.invalid`) نوقفه قبل ما يطلع. نبدّل الرمز بمفتاح ينحفظ محلياً،
//! ونمسح مجلد المتصفح (ما نخلي دخولك في كوكيز عندنا).

use mesh_launcher_core::{epic_ach, igdb, legendary, util};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

const WINDOW: &str = "epic-login";
const RESULT_HOST: &str = "mesh-launcher.invalid";
/// يقرا الرمز من صفحة Epic ويرسله للرابط الوهمي.
const READ_CODE: &str = r#"(function(){try{var j=JSON.parse(document.body.innerText);var c=j.authorizationCode||j.redirectUrl&&new URL(j.redirectUrl).searchParams.get('code');if(c){location.href='https://mesh-launcher.invalid/epic?code='+encodeURIComponent(c);}}catch(e){}})();"#;

#[derive(Clone, Copy)]
enum Mode {
    Achievements,
    Legendary,
}

fn folder() -> Result<PathBuf, String> {
    Ok(util::data_dir()?.join("epic-web"))
}

fn title(mode: Mode, host: Option<&str>) -> String {
    let label = match mode {
        Mode::Achievements => util::tr("دخول Epic", "Epic sign-in"),
        Mode::Legendary => util::tr("دخول Epic للتحميل السريع", "Epic sign-in (Fast download)"),
    };
    let base = format!("M Launcher · {label}");
    match host {
        Some(h) => format!("{base} · 🔒 {h}"),
        None => base,
    }
}

/// يفتح نافذة دخول Epic (للكؤوس). لازم ينادى من خارج الخيط الرئيسي.
pub fn open_login(app: &AppHandle) -> Result<(), String> {
    open_login_mode(app, Mode::Achievements)
}

/// يفتح نافذة دخول Epic (للتحميل السريع عبر Legendary). لازم ينادى من خارج الخيط الرئيسي.
pub fn open_legendary_login(app: &AppHandle) -> Result<(), String> {
    open_login_mode(app, Mode::Legendary)
}

fn open_login_mode(app: &AppHandle, mode: Mode) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(WINDOW) {
        let _ = w.set_focus();
        return Ok(());
    }
    let (tx, rx) = mpsc::channel::<Option<String>>();
    let nav_tx = tx.clone();
    let (nav_app, popup_app) = (app.clone(), app.clone());
    let url = Url::parse(&epic_ach::login_url()).map_err(|e| e.to_string())?;
    let mut builder = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::External(url)).title(title(mode, None));
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone()).map_err(|e| e.to_string())?;
    }
    let window = builder
        .inner_size(560.0, 780.0)
        .data_directory(folder()?)
        .on_navigation(move |url| {
            if url.host_str() == Some(RESULT_HOST) {
                let code = url.query_pairs().find(|(k, _)| k == "code").map(|(_, v)| v.to_string());
                let _ = nav_tx.send(code);
                return false;
            }
            // الدخول في صفحات https بس (Epic، والدخول بـ Google/Apple/Xbox... لو اخترته، والتحقق)
            if url.scheme() == "https" {
                return true;
            }
            if url.scheme() == "http" {
                let _ = nav_app.opener().open_url(url.as_str(), None::<&str>);
            }
            false
        })
        .on_new_window(move |url, _| {
            if matches!(url.scheme(), "http" | "https") {
                let _ = popup_app.opener().open_url(url.as_str(), None::<&str>);
            }
            NewWindowResponse::Deny
        })
        .on_page_load(move |window, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                let _ = window.set_title(&title(mode, payload.url().host_str()));
                if payload.url().as_str().starts_with(epic_ach::REDIRECT) {
                    let _ = window.eval(READ_CODE);
                }
            }
        })
        .build()
        .map_err(|e| e.to_string())?;
    let app = app.clone();
    std::thread::spawn(move || {
        let mut result: Option<Result<String, String>> = None;
        loop {
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(Some(code)) => {
                    // نقفل نافذة الدخول فوراً أول ما نستلم الرمز (لأن Legendary قد يحمّل أداته لثوانٍ).
                    let _ = window.destroy();
                    result = Some(match mode {
                        Mode::Achievements => epic_ach::finish_login(&igdb::Net, &code),
                        Mode::Legendary => legendary::auth_with_code(&code),
                    });
                    break;
                }
                Ok(None) => {}
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if app.get_webview_window(WINDOW).is_none() {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        let _ = window.destroy();
        // ما نخلي دخولك في كوكيز عندنا
        std::thread::sleep(Duration::from_secs(2));
        if let Ok(dir) = folder() {
            let _ = std::fs::remove_dir_all(dir);
        }
        let (ok_event, err_event, log_tag) = match mode {
            Mode::Achievements => ("epic-login", "epic-login-failed", "epic"),
            Mode::Legendary => ("legendary-login", "legendary-login-failed", "legendary"),
        };
        match result {
            Some(Ok(name)) => {
                let _ = app.emit(ok_event, name);
            }
            Some(Err(e)) => {
                mesh_launcher_core::errlog::log(log_tag, &format!("sign-in: {e}"));
                let _ = app.emit(err_event, e);
            }
            None => {
                let _ = app.emit(err_event, String::new());
            }
        }
    });
    Ok(())
}
