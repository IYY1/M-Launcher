//! دخول Steam داخل البرنامج، عشان نقرا قوائم الرغبات حتى لو الحساب خاص.
//! تقدر تضيف كم حساب تبي، وأي حساب جديد تضيفه بكرة يدخل معهم.
//!
//! الباسورد ورمز Steam Guard تكتبهم أنت في صفحة Steam نفسها: البرنامج ما يشوفهم ولا يحفظهم.
//! كل حساب له مجلد متصفح لحاله (`%APPDATA%\MESH-Launcher\steam-web\<slot>`) يحفظ فيه Steam دخولك
//! مثل أي متصفح.
//!
//! **البرنامج ما يلمس كوكي الدخول أبداً.** صفحة Steam نفسها (داخل نافذة مخفية) تقرا قائمتك من
//! Steam، وترجع لنا أرقام الألعاب بس عن طريق رابط وهمي (`mesh-launcher.invalid`) نوقفه قبل ما يطلع.
//! (برامج الحماية تعتبر أي برنامج يقرا كوكيز المتصفح «سارق حسابات»، وهذا صحيح، فما نسويه.)

use mesh_launcher_core::{igdb, util, wishlist};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

const STORE: &str = "https://store.steampowered.com/";
const LOGIN: &str = "https://store.steampowered.com/login/?redir=account%2F";
const LOGIN_WINDOW: &str = "steam-login";
/// الرابط الوهمي اللي ترجع فيه الصفحة النتيجة. `.invalid` ما يوصل لأي مكان أصلاً، ونوقفه قبل.
const RESULT_HOST: &str = "mesh-launcher.invalid";
/// نستخدم نفس القائمة 5 دقايق قبل ما نقراها من جديد.
const LIST_AGE: Duration = Duration::from_secs(300);

/// نتيجة صفحة Steam: قائمة الرغبات، ونحفظ ألعابك اللي تملكها فعلاً (عشان أسعار الحزم).
fn read_result(query: &str) -> Option<(u32, Vec<String>)> {
    mesh_launcher_core::bundles::remember_owned(query);
    wishlist::parse_page_result(query)
}

/// يشتغل داخل صفحة Steam: يطلب قائمتك من Steam نفسه (مثل ما يسوي موقع Steam)،
/// ويرجع رقم الحساب وأرقام ألعاب القائمة بس.
const READ_LIST: &str = r#"(async () => {
  const done = (q) => { location.href = 'https://mesh-launcher.invalid/r?' + q; };
  try {
    const r = await fetch('/dynamicstore/userdata/?t=' + Date.now() + '&r=' + Math.random(), {
      credentials: 'include',
      cache: 'no-store',
    });
    const j = await r.json();
    let account = 0;
    try { account = Number(window.g_AccountID) || 0; } catch (e) {}
    if (!account) {
      const m = document.documentElement.innerHTML.match(/g_AccountID\s*=\s*(\d+)/);
      account = m ? Number(m[1]) : 0;
    }
    if (!account) {
      const el = document.querySelector('[data-miniprofile]');
      account = el ? Number(el.getAttribute('data-miniprofile')) || 0 : 0;
    }
    done('account=' + account + '&owned=' + (j.rgOwnedApps || []).length + '&ids=' + (j.rgWishlist || []).join(',') + '&have=' + (j.rgOwnedApps || []).join(','));
  } catch (e) { done('error=1'); }
})();"#;

static CACHE: Mutex<BTreeMap<u32, (Vec<String>, Instant)>> = Mutex::new(BTreeMap::new());
/// فيه لعبة شغالة: ما نخلي نوافذ مخفية مفتوحة (نفضي الذاكرة للعبة)، ونرجع للفحص كل 10 دقايق.
pub static GAME_ON: AtomicBool = AtomicBool::new(false);
/// نافذة البرنامج موجودة (مفتوحة أو متصغّرة). لما تكون مقفولة (جنب الساعة) ما نخلي نوافذ Steam
/// مخفية مفتوحة: Task Manager يعرضها برا البرنامج («Microsoft Edge WebView2») فتحسبها شي ثاني.
pub static UI_OPEN: AtomicBool = AtomicBool::new(false);

/// وقت لعب أو البرنامج جنب الساعة: نقرا القائمة بنافذة تنفتح وتتسكر، بدون نافذة تظل مفتوحة.
pub fn in_background() -> bool {
    GAME_ON.load(Ordering::Relaxed) || !UI_OPEN.load(Ordering::Relaxed)
}

/// نافذة Steam مخفية تظل مفتوحة لكل حساب داخل، عشان الفحص كل دقيقة يكون طلب صغير بس
/// (بدل ما نفتح متصفح جديد كل مرة).
struct Watch {
    window: WebviewWindow,
    rx: mpsc::Receiver<Msg>,
}
static WATCH: Mutex<BTreeMap<u32, Watch>> = Mutex::new(BTreeMap::new());
/// ما نفتح نافذتين مخفيتين بنفس الوقت.
static BUSY: Mutex<()> = Mutex::new(());

/// النافذة ما تفتح إلا مواقع Steam الرسمية (https). أي رابط ثاني ينفتح في متصفحك بدالها.
pub fn is_steam_site(url: &Url) -> bool {
    let Some(host) = url.host_str() else { return false };
    url.scheme() == "https"
        && ["steampowered.com", "steamcommunity.com"].iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

fn folder(slot: &str) -> Result<PathBuf, String> {
    Ok(util::data_dir()?.join("steam-web").join(slot))
}

/// يمسح مجلد دخول (WebView2 ممكن يمسك الملفات شوي بعد ما تتسكر النافذة).
fn remove_folder(slot: String) {
    let Ok(dir) = folder(&slot) else { return };
    std::thread::spawn(move || {
        for _ in 0..15 {
            if !dir.exists() || std::fs::remove_dir_all(&dir).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

enum Msg {
    /// خلصت الصفحة تحميل (الرابط).
    Loaded(String),
    /// الصفحة رجعت النتيجة (`account=..&owned=..&ids=..`).
    Result(String),
}

/// نافذة Steam: مواقع Steam بس، بدون نوافذ منبثقة، والنتيجة ترجع عن طريق الرابط الوهمي.
fn steam_window(app: &AppHandle, label: &str, url: &str, slot: &str, visible: bool) -> Result<(WebviewWindow, mpsc::Receiver<Msg>), String> {
    let (tx, rx) = mpsc::channel::<Msg>();
    let nav_tx = tx.clone();
    let (nav_app, popup_app) = (app.clone(), app.clone());
    // الاسم في شريط المهام و Task Manager: اسم البرنامج دايم (المخفية «MESH Launcher» بس)
    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(Url::parse(url).map_err(|e| e.to_string())?))
        .title(if visible { login_title(None) } else { "M Launcher".to_string() });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone()).map_err(|e| e.to_string())?;
    }
    let window = builder
        .inner_size(560.0, 780.0)
        .visible(visible)
        .skip_taskbar(!visible)
        .data_directory(folder(slot)?)
        .on_navigation(move |url| {
            if url.host_str() == Some(RESULT_HOST) {
                let _ = nav_tx.send(Msg::Result(url.query().unwrap_or("").to_string()));
                return false;
            }
            let ok = is_steam_site(url);
            if !ok && visible && matches!(url.scheme(), "http" | "https") {
                // رابط برا Steam: ينفتح في متصفحك، والباسورد ما ينكتب إلا في Steam.
                let _ = nav_app.opener().open_url(url.as_str(), None::<&str>);
            }
            ok
        })
        .on_new_window(move |url, _| {
            if visible && matches!(url.scheme(), "http" | "https") {
                let _ = popup_app.opener().open_url(url.as_str(), None::<&str>);
            }
            NewWindowResponse::Deny
        })
        .on_page_load(move |window, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                // عنوان النافذة يوريك الموقع اللي أنت فيه (مثل شريط العنوان).
                if let Some(host) = payload.url().host_str()
                    && visible {
                        let _ = window.set_title(&login_title(Some(host)));
                    }
                let _ = tx.send(Msg::Loaded(payload.url().to_string()));
            }
        })
        .build()
        .map_err(|e| e.to_string())?;
    // مخفية: ذاكرة قليلة (كانت 200 ميقا لكل حساب وهي تنتظر)
    #[cfg(windows)]
    if !visible {
        crate::webview_awake(&window, false);
    }
    Ok((window, rx))
}

/// عنوان نافذة الدخول: اسم البرنامج أول، وبعده الموقع اللي أنت فيه (مثل شريط العنوان).
fn login_title(host: Option<&str>) -> String {
    let base = format!("M Launcher · {}", util::tr("دخول Steam", "Steam sign-in"));
    match host {
        Some(host) => format!("{base} · 🔒 {host}"),
        None => base,
    }
}

/// صفحة Steam بعد الدخول (مو صفحة الدخول نفسها).
fn signed_in_page(url: &str) -> bool {
    url.starts_with(STORE) && !url.contains("/login")
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LoginResult {
    account: u32,
    name: String,
}

/// يفتح نافذة دخول Steam: تدخل بأي حساب، ويعرف البرنامج أي حساب هو. لازم ينادى من خارج الخيط الرئيسي.
pub fn open_login(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(LOGIN_WINDOW) {
        let _ = w.set_focus();
        return Ok(());
    }
    // مجلد جديد لكل دخول، عشان كل حساب يظل داخل لحاله.
    let slot = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0).to_string();
    let (window, rx) = steam_window(app, LOGIN_WINDOW, LOGIN, &slot, true)?;
    let app = app.clone();
    std::thread::spawn(move || {
        let mut done = false;
        loop {
            match rx.recv_timeout(Duration::from_secs(1)) {
                // دخل: نخلي صفحة Steam تقرا قائمته.
                Ok(Msg::Loaded(url)) if signed_in_page(&url) => {
                    let _ = window.eval(READ_LIST);
                }
                Ok(Msg::Loaded(_)) => {}
                Ok(Msg::Result(query)) => {
                    let Some((account, ids)) = read_result(&query) else { continue };
                    let _ = window.destroy();
                    if let Ok(Some(old)) = wishlist::add_web_login(&igdb::Net, account, &slot) {
                        remove_folder(old);
                    }
                    if let Ok(mut cache) = CACHE.lock() {
                        cache.insert(account, (ids, Instant::now()));
                    }
                    let name = wishlist::web_logins().into_iter().find(|l| l.account == account).map(|l| l.name).unwrap_or_default();
                    let _ = app.emit("steam-web-login", LoginResult { account, name });
                    let state = wishlist::refresh_with(&igdb::Net, true, &lists(&app, false), &|| {
                        let _ = app.emit("wishlist-updated", 0);
                    });
                    crate::notify_wishlist(&app, &state);
                    let _ = app.emit("wishlist-updated", state.fetched_at);
                    done = true;
                    break;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if app.get_webview_window(LOGIN_WINDOW).is_none() {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        // سكّر النافذة بدون ما يدخل: ما نخلي مجلد فاضي.
        if !done {
            remove_folder(slot);
            // سكّرت النافذة بدون ما تدخل: الصفحة توقف «أستناك…» على طول.
            let _ = app.emit("steam-web-cancel", ());
        }
    });
    Ok(())
}

/// يطلع الحساب من Steam في البرنامج (يمسح مجلد دخوله).
pub fn logout(account: u32) -> Result<(), String> {
    if let Some(w) = WATCH.lock().ok().and_then(|mut all| all.remove(&account)) {
        let _ = w.window.destroy();
    }
    if let Ok(mut cache) = CACHE.lock() {
        cache.remove(&account);
    }
    if let Some(slot) = wishlist::remove_web_login(account)? {
        remove_folder(slot);
    }
    Ok(())
}

/// قوائم رغبات الحسابات اللي سجّلت دخولها (اللي دخوله منتهي ما يطلع). من خارج الخيط الرئيسي بس.
/// `fresh`: نسأل Steam الحين حتى لو عندنا نسخة جديدة (لما تفتح الصفحة أو تضغط «حدّث»).
pub fn lists(app: &AppHandle, fresh: bool) -> BTreeMap<u32, Vec<String>> {
    let _busy = BUSY.lock();
    let mut out = BTreeMap::new();
    for login in wishlist::web_logins() {
        let cached = if fresh {
            None
        } else {
            CACHE.lock().ok().and_then(|c| c.get(&login.account).filter(|(_, t)| t.elapsed() < LIST_AGE).map(|(ids, _)| ids.clone()))
        };
        if let Some(ids) = cached {
            out.insert(login.account, ids);
            continue;
        }
        let read = if in_background() { fresh_list(app, &login) } else { watch_read(app, &login) };
        match read {
            Some(ids) => {
                wishlist::set_web_expired(login.account, false);
                if let Ok(mut cache) = CACHE.lock() {
                    cache.insert(login.account, (ids.clone(), Instant::now()));
                }
                out.insert(login.account, ids);
            }
            None => wishlist::set_web_expired(login.account, true),
        }
    }
    out
}

/// يقرا قائمة الحساب من نافذته المخفية المفتوحة (يفتحها لو مو مفتوحة). None لو الدخول انتهى.
fn watch_read(app: &AppHandle, login: &wishlist::WebLogin) -> Option<Vec<String>> {
    let mut all = WATCH.lock().ok()?;
    if let std::collections::btree_map::Entry::Vacant(e) = all.entry(login.account) {
        let (window, rx) = steam_window(app, &format!("steam-watch-{}", login.account), &format!("{STORE}account/"), &login.slot, false).ok()?;
        // نستنى صفحة الحساب تفتح (Steam يجدد الدخول بروحه لو لازم).
        let deadline = Instant::now() + Duration::from_secs(40);
        let mut ready = false;
        while let Ok(msg) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            match msg {
                Msg::Loaded(url) if url.contains("/login") => break,
                Msg::Loaded(url) if signed_in_page(&url) => {
                    ready = true;
                    break;
                }
                _ => {}
            }
        }
        if !ready {
            let _ = window.destroy();
            return None;
        }
        e.insert(Watch { window, rx });
    }
    let watch = all.get(&login.account)?;
    #[cfg(windows)]
    crate::webview_awake(&watch.window, true);
    while watch.rx.try_recv().is_ok() {}
    let _ = watch.window.eval(READ_LIST);
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut result = None;
    while let Ok(msg) = watch.rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        if let Msg::Result(query) = msg {
            result = read_result(&query).filter(|(account, _)| *account == login.account).map(|(_, ids)| ids);
            break;
        }
    }
    #[cfg(windows)]
    crate::webview_awake(&watch.window, false);
    if result.is_none() {
        // الدخول القديم خلص (أو الصفحة علقت): نسكرها، والمرة الجاية تنفتح من جديد ويتجدد الدخول.
        if let Some(w) = all.remove(&login.account) {
            let _ = w.window.destroy();
        }
    }
    result
}

/// يحذف لعبة من قائمة رغبات Steam الفعلية لكل الحسابات المسجّلة دخولها داخل البرنامج.
/// يشتغل من داخل صفحة `store.steampowered.com` نفسها بدون لمس الكوكيز من Rust،
/// ويتحقق فعلياً من JSON الاستجابة ومن `dynamicstore/userdata` إن اللعبة انحذفت من Steam.
/// يرجع أرقام الحسابات اللي انحذفت منها اللعبة فعلياً من Steam.
pub fn remove_from_wishlist(app: &AppHandle, app_id: &str, accounts: &[u32]) -> Vec<u32> {
    if !app_id.chars().all(|c| c.is_ascii_digit()) || app_id.is_empty() {
        return Vec::new();
    }
    let _busy = BUSY.lock();
    let mut removed = Vec::new();
    let all_logins: Vec<wishlist::WebLogin> = wishlist::web_logins()
        .into_iter()
        .filter(|l| !l.expired)
        .collect();
    if all_logins.is_empty() {
        return removed;
    }
    // نعطي الأولوية للحسابات اللي في `accounts`، ونمر على بقية الحسابات المسجّلة دخولها بعد
    // عشان لو اللعبة كانت مضافة بأكثر من حساب أو `fromAccounts` كان قديماً تنحذف من كل الحسابات في Steam.
    let mut logins = all_logins;
    logins.sort_by_key(|l| if accounts.contains(&l.account) { 0u8 } else { 1u8 });
    let script = format!(
        r#"(async () => {{
  const done = (q) => {{ location.href = 'https://mesh-launcher.invalid/r?' + q; }};
  try {{
    const appId = Number('{app_id}');
    const readWishlist = async () => {{
      const r = await fetch('/dynamicstore/userdata/?t=' + Date.now(), {{ credentials: 'include' }});
      if (!r.ok) return null;
      const j = await r.json();
      return Array.isArray(j.rgWishlist) ? j.rgWishlist.map(Number) : null;
    }};
    const before = await readWishlist();
    if (before && !before.includes(appId)) {{
      done('ok=1&status=absent');
      return;
    }}
    let sid = '';
    try {{ sid = window.g_sessionID || ''; }} catch (e) {{}}
    if (!sid) {{
      const m = document.cookie.match(/(?:^|;\s*)sessionid=([^;]+)/);
      if (m) sid = decodeURIComponent(m[1]);
    }}
    if (!sid) {{
      const m = document.documentElement.innerHTML.match(/g_sessionID\s*=\s*"([^"]+)"/);
      if (m) sid = m[1];
    }}
    let storeHtml = '';
    if (!sid) {{
      try {{
        const home = await fetch('/?t=' + Date.now(), {{ credentials: 'include' }});
        storeHtml = await home.text();
        const m = storeHtml.match(/g_sessionID\s*=\s*"([^"]+)"/);
        if (m) sid = m[1];
      }} catch (e) {{}}
    }}
    if (!sid) {{
      const m = document.cookie.match(/(?:^|;\s*)sessionid=([^;]+)/);
      if (m) sid = decodeURIComponent(m[1]);
    }}
    if (!sid) {{ done('ok=0&status=no_sid'); return; }}

    const body = 'sessionid=' + encodeURIComponent(sid) + '&appid=' + encodeURIComponent(String(appId));
    const headers = {{
      'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8',
      'X-Requested-With': 'XMLHttpRequest'
    }};
    let apiOk = false;
    try {{
      const res = await fetch('/api/removefromwishlist', {{
        method: 'POST',
        credentials: 'include',
        headers,
        body
      }});
      const txt = await res.text();
      try {{
        const j = JSON.parse(txt);
        apiOk = Boolean(j && (j.success === true || j.success === 1));
      }} catch (e) {{}}
    }} catch (e) {{}}

    if (!apiOk) {{
      let steamId64 = '';
      try {{ steamId64 = String(window.g_steamID || ''); }} catch (e) {{}}
      if (!steamId64) {{
        const src = storeHtml || document.documentElement.innerHTML;
        const m = src.match(/g_steamID\s*=\s*"(\d+)"/);
        if (m) steamId64 = m[1];
      }}
      if (steamId64) {{
        try {{
          const res2 = await fetch('/wishlist/profiles/' + steamId64 + '/remove/', {{
            method: 'POST',
            credentials: 'include',
            headers,
            body
          }});
          const txt2 = await res2.text();
          try {{
            const j2 = JSON.parse(txt2);
            apiOk = Boolean(j2 && (j2.success === true || j2.success === 1));
          }} catch (e) {{}}
        }} catch (e) {{}}
      }}
    }}

    const after = await readWishlist();
    const gone = after ? !after.includes(appId) : apiOk;
    done(gone ? 'ok=1&status=removed' : 'ok=0&status=still_present');
  }} catch (e) {{ done('ok=0&status=err'); }}
}})();"#
    );
    let run_script = |win: &WebviewWindow, rx: &mpsc::Receiver<Msg>| -> Option<String> {
        while rx.try_recv().is_ok() {}
        let _ = win.eval(&script);
        let deadline = Instant::now() + Duration::from_secs(15);
        while let Ok(msg) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            if let Msg::Result(q) = msg {
                return Some(q);
            }
        }
        None
    };
    for login in logins {
        // نستخدم نافذة المراقبة المفتوحة إن وُجدت، وإلا نفتح نافذة مخفية مؤقتة لصفحة المتجر ثم نسكرها.
        let watched = WATCH
            .lock()
            .ok()
            .and_then(|all| all.get(&login.account).map(|w| run_script(&w.window, &w.rx)));
        let res = match watched {
            Some(v) => v,
            None => {
                if let Ok((w, rx)) = steam_window(app, &format!("steam-rm-{}", login.account), &format!("{STORE}account/"), &login.slot, false) {
                    let deadline = Instant::now() + Duration::from_secs(25);
                    let mut ready = false;
                    while let Ok(msg) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                        match msg {
                            Msg::Loaded(url) if url.contains("/login") => break,
                            Msg::Loaded(url) if signed_in_page(&url) => {
                                ready = true;
                                break;
                            }
                            _ => {}
                        }
                    }
                    let got = if ready { run_script(&w, &rx) } else { None };
                    let _ = w.destroy();
                    got
                } else {
                    None
                }
            }
        };
        if let Some(q) = res {
            if q.contains("ok=1") {
                if q.contains("status=removed") {
                    removed.push(login.account);
                }
                if let Ok(mut cache) = CACHE.lock()
                    && let Some((ids, _)) = cache.get_mut(&login.account) {
                        ids.retain(|id| id != app_id);
                    }
            } else {
                mesh_launcher_core::errlog::log("wishlist_remove", &format!("account {} app {}: {}", login.account, app_id, q));
            }
        } else {
            mesh_launcher_core::errlog::log("wishlist_remove", &format!("account {} app {}: timeout or not signed in", login.account, app_id));
        }
    }
    removed
}

/// يسكر النوافذ المخفية (وقت اللعب، أو لما تطلع حساب).
pub fn stop_watch() {
    if let Ok(mut all) = WATCH.lock() {
        for (_, w) in std::mem::take(&mut *all) {
            let _ = w.window.destroy();
        }
    }
}

/// فحص سريع كل دقيقة (لما ما فيه لعبة شغالة): هل تغيرت قائمة أي حساب داخل؟
/// يحدّث النسخة المحفوظة، فالتحديث الكامل بعده ما يحتاج يسأل Steam مرة ثانية.
pub fn quick_changed(app: &AppHandle) -> bool {
    if in_background() {
        return false;
    }
    let _busy = BUSY.lock();
    let mut changed = false;
    for login in wishlist::web_logins().into_iter().filter(|l| !l.expired) {
        let Some(mut ids) = watch_read(app, &login) else { continue };
        ids.sort();
        let mut cache = match CACHE.lock() {
            Ok(c) => c,
            Err(_) => continue,
        };
        let before = cache.get(&login.account).map(|(old, _)| {
            let mut old = old.clone();
            old.sort();
            old
        });
        if before.as_ref() != Some(&ids) {
            changed |= before.is_some();
        }
        cache.insert(login.account, (ids, Instant::now()));
    }
    changed
}

/// يفتح صفحة حسابك في Steam بنافذة مخفية (Steam يجدد الدخول بروحه)، والصفحة تقرا القائمة.
fn fresh_list(app: &AppHandle, login: &wishlist::WebLogin) -> Option<Vec<String>> {
    let (window, rx) = steam_window(app, &format!("steam-sync-{}", login.account), &format!("{STORE}account/"), &login.slot, false).ok()?;
    let deadline = Instant::now() + Duration::from_secs(40);
    let mut result = None;
    while let Ok(msg) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        match msg {
            // الدخول انتهى: لازم يدخل من جديد.
            Msg::Loaded(url) if url.contains("/login") => break,
            Msg::Loaded(url) if signed_in_page(&url) => {
                let _ = window.eval(READ_LIST);
            }
            Msg::Loaded(_) => {}
            Msg::Result(query) => {
                result = read_result(&query).filter(|(account, _)| *account == login.account).map(|(_, ids)| ids);
                break;
            }
        }
    }
    let _ = window.destroy();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_steam_sites_are_allowed() {
        let ok = |u: &str| is_steam_site(&Url::parse(u).unwrap());
        assert!(ok("https://store.steampowered.com/login/"));
        assert!(ok("https://login.steampowered.com/jwt/refresh"));
        assert!(ok("https://steamcommunity.com/login/home/"));
        assert!(!ok("http://store.steampowered.com/"));
        assert!(!ok("https://steampowered.com.evil.example/"));
        assert!(!ok("https://evilsteampowered.com/"));
        assert!(!ok("https://example.com/?u=store.steampowered.com"));
    }
}
