//! الكلام مع IGDB: مطابقة الألعاب وجلب مدة إنهائها وأغلفتها.
//!
//! التوثيق: https://api-docs.igdb.com (انقرا في 2026-11-13).
//! - الدخول بحساب Twitch: Client ID و Client Secret يطلعون توكن.
//! - الحد 4 طلبات في الثانية، و500 نتيجة للطلب الواحد.
//! - المدد في `game_time_to_beats` بالثواني: hastily (القصة بس)، normally (مع الجانبي)،
//!   completely (كل شي).

use crate::game::TimeToBeat;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";
const API: &str = "https://api.igdb.com/v4";
/// رقم Steam في جدول مصادر IGDB (`external_game_sources`).
const STEAM_SOURCE: u64 = 1;

#[derive(Clone)]
pub struct Credentials {
    pub client_id: String,
    pub client_secret: String,
}

/// طبقة الشبكة مفصولة عشان الاختبارات تشتغل بدون إنترنت.
/// خطأ الحالة يرجع بصيغة `HTTP <الرقم>`، وكل مصدر يشرحه بطريقته.
pub trait Http {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, String>;
    fn post(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<String, String>;
    /// الرابط النهائي بعد التحويلات (redirects).
    fn final_url(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, String>;
}

pub const OFFLINE: &str = "ما قدرت أوصل للإنترنت";
pub const OFFLINE_EN: &str = "Couldn't reach the internet";

/// الشبكة الحقيقية.
pub struct Net;

impl Net {
    // رسائل الخطأ عامة عن قصد: ما نبي أي مفتاح أو رابط يطلع في رسالة أو لوق.
    fn read(result: Result<ureq::Response, ureq::Error>) -> Result<String, String> {
        match result {
            Ok(response) => response.into_string().map_err(|_| crate::util::tr("الرد ما انقرا", "Couldn't read the reply").to_string()),
            Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
            Err(ureq::Error::Transport(_)) => Err(crate::util::tr(OFFLINE, OFFLINE_EN).into()),
        }
    }
}

impl Http for Net {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
        let mut request = ureq::get(url).timeout(Duration::from_secs(20));
        for (name, value) in headers {
            request = request.set(name, value);
        }
        Self::read(request.call())
    }

    fn post(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<String, String> {
        let mut request = ureq::post(url).timeout(Duration::from_secs(20));
        for (name, value) in headers {
            request = request.set(name, value);
        }
        Self::read(request.send_string(body))
    }

    fn final_url(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
        let mut request = ureq::get(url).timeout(Duration::from_secs(20));
        for (name, value) in headers {
            request = request.set(name, value);
        }
        match request.call() {
            Ok(response) => Ok(response.get_url().to_string()),
            Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
            Err(ureq::Error::Transport(_)) => Err(crate::util::tr(OFFLINE, OFFLINE_EN).into()),
        }
    }
}

/// يحول خطأ الشبكة لرسالة مفهومة تخص IGDB.
fn explain(error: String) -> String {
    match error.as_str() {
        "HTTP 400" => crate::util::tr("المفاتيح مو صحيحة", "The keys are not valid").into(),
        "HTTP 401" | "HTTP 403" => crate::util::tr("المفاتيح مو صحيحة أو انتهت", "The keys are invalid or expired").into(),
        "HTTP 429" => crate::util::tr("IGDB يقول الطلبات كثيرة، جرب بعد شوي", "IGDB says too many requests, try again shortly").into(),
        e if e.starts_with("HTTP ") => crate::trf!("IGDB رد بخطأ {}", "IGDB returned error {}", &e[5..]),
        _ => error,
    }
}

pub struct Client<'a> {
    http: &'a dyn Http,
    client_id: String,
    token: String,
    /// الانتظار قبل كل طلب عشان ما نتعدى 4 في الثانية.
    delay: Duration,
}

/// قائمة أرقام أو نصوص بصيغة Apicalypse: `(1,2,3)`.
fn list<T: std::fmt::Display>(items: &[T]) -> String {
    let parts: Vec<String> = items.iter().map(T::to_string).collect();
    format!("({})", parts.join(","))
}

/// الاسم بدون رموز وإصدارات، للبحث.
pub fn clean_name(name: &str) -> String {
    const EDITIONS: [&str; 8] = [
        " standard edition",
        " enhanced",
        " game of the year edition",
        " goty edition",
        " definitive edition",
        " complete edition",
        " deluxe edition",
        " ultimate edition",
    ];
    let mut cleaned: String = name.chars().filter(|c| !"™®©".contains(*c)).collect();
    // "Dead Space (2023)" -> "Dead Space"، و "NINJA GAIDEN Σ2 [NINJA GAIDEN: Master Collection]" -> "NINJA GAIDEN Σ2"
    for (open, close) in [('(', ')'), ('[', ']')] {
        if let (Some(at), true) = (cleaned.rfind(open), cleaned.trim_end().ends_with(close))
            && at > 0 {
                cleaned.truncate(at);
            }
    }
    let mut cleaned = cleaned.trim().to_string();
    for edition in EDITIONS {
        if cleaned.to_lowercase().ends_with(edition) {
            cleaned.truncate(cleaned.len() - edition.len());
        }
    }
    // "Mechanicus - Standard Edition" -> "Mechanicus -" -> "Mechanicus"
    cleaned.trim().trim_end_matches(['-', ':', '–']).trim().to_string()
}

/// مفتاح مقارنة الأسماء: أحرف وأرقام صغيرة فقط.
pub fn key(name: &str) -> String {
    clean_name(name)
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// ثواني إلى ساعات مقربة لأقرب نص ساعة. صفر أو ناقص يعني ما فيه بيانات.
pub fn hours(value: Option<&Value>) -> Option<f32> {
    let secs = value?.as_f64()?;
    (secs > 0.0).then(|| ((secs / 3600.0 * 2.0).round() / 2.0).max(0.5) as f32)
}

/// أطول «قصة» نصدّقها. أكثر من كذا = لعبة أونلاين أو أرقام مزح (مثل 999 و 9999).
const MAX_STORY: f32 = 300.0;

/// أوقات IGDB (سريع، عادي، كامل، بالساعات) إلى مدة نعرضها. دالة صافية.
/// - IGDB يجمع أوقات من لاعبين قليلين، فأحياناً تجي مقلوبة (السريع أطول من العادي): نرتبها.
/// - «القصة» = المتوسط الهندسي للسريع والعادي. قارناها بـ 300 لعبة عندنا: الأقرب لمدة القصة المعروفة
///   (السريع لحاله أقصر، والعادي لحاله أطول بحوالي الثلث). لو ما فيه إلا العادي: ثلاثة أرباعه.
/// - قصة أطول من 300 ساعة = لعبة بدون نهاية.
pub fn to_time(hastily: Option<f32>, normally: Option<f32>, completely: Option<f32>) -> TimeToBeat {
    let mut slots = [hastily, normally, completely];
    let mut values: Vec<f32> = slots.iter().flatten().copied().collect();
    values.sort_by(|a, b| a.total_cmp(b));
    let mut sorted = values.into_iter();
    for slot in slots.iter_mut().filter(|s| s.is_some()) {
        *slot = sorted.next();
    }
    let [fast, normal, mut complete] = slots;
    // «كامل» أكثر من 10 أضعاف العادي = رقم مزح (Baldur's Gate 3: عادي 132، كامل 5650)
    if let (Some(c), Some(n)) = (complete, normal.or(fast))
        && c > n * 10.0 {
            complete = None;
        }
    let story = match (fast, normal) {
        (Some(a), Some(b)) => Some(((a * b).sqrt() * 2.0).round() / 2.0),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(((b * 0.75 * 2.0).round() / 2.0).max(0.5)),
        (None, None) => None,
    };
    if story.is_some_and(|s| s > MAX_STORY) {
        return TimeToBeat { endless: true, ..Default::default() };
    }
    TimeToBeat { story, extras: normal, complete, endless: false }
}

/// لعبة جماعية بس (ما تنلعب لحالك) وما هي تعاونية بقصة، أو MMO أو Battle Royale بدون لعب فردي = بدون نهاية.
/// «Split Fiction» تعاونية بس ولها قصة، فما تنحسب. دالة صافية.
pub fn endless_from_modes(modes: &[u64]) -> bool {
    !modes.is_empty() && !modes.contains(&1) && (!modes.contains(&3) || modes.contains(&5) || modes.contains(&6))
}

/// نوع اللعبة في IGDB: طرق اللعب (1 لحالك، 2 جماعي، 3 تعاوني، 5 MMO، 6 Battle Royale) والتصنيفات.
#[derive(Clone, Debug, Default)]
pub struct Kind {
    pub modes: Vec<u64>,
    pub genres: Vec<u64>,
}

/// تصنيفات IGDB اللي ألعابها الأونلاين تنلعب بدون نهاية: قتال 4، شوتر 5، سباق 10، رياضة 14، MOBA 36.
const ENDLESS_GENRES: [u64; 5] = [4, 5, 10, 14, 36];

/// بدون نهاية: جماعية بس (شوف endless_from_modes)، أو أونلاين من نوع رياضة/سباق/قتال/شوتر وقصتها أطول
/// من 100 ساعة (Rocket League: 119، يعني لاعبين يسجلون ساعات لعبهم). Baldur's Gate 3 (RPG، 130) تظل. دالة صافية.
pub fn endless_from(kind: &Kind, time: &TimeToBeat) -> bool {
    let endless_genre = kind.genres.iter().any(|g| ENDLESS_GENRES.contains(g));
    endless_from_modes(&kind.modes)
        // جماعية بس ونوعها شوتر/قتال/رياضة... (Marvel Rivals، ARC Raiders)، حتى لو تعاونية
        || (!kind.modes.is_empty() && !kind.modes.contains(&1) && endless_genre)
        || (kind.modes.contains(&2) && time.story.is_some_and(|s| s > 100.0) && endless_genre)
}

impl<'a> Client<'a> {
    /// يجيب توكن من Twitch. يفشل إذا المفاتيح غلط، فنستخدمه بعد للتحقق منها.
    pub fn connect(http: &'a dyn Http, creds: &Credentials) -> Result<Self, String> {
        Self::connect_with_delay(http, creds, Duration::from_millis(260))
    }

    pub fn connect_with_delay(
        http: &'a dyn Http,
        creds: &Credentials,
        delay: Duration,
    ) -> Result<Self, String> {
        // المفاتيح في جسم الطلب مو في الرابط، عشان ما تطلع في أي رسالة خطأ.
        let body = format!(
            "client_id={}&client_secret={}&grant_type=client_credentials",
            creds.client_id.trim(),
            creds.client_secret.trim()
        );
        let response = http
            .post(
                TOKEN_URL,
                &[("Content-Type", "application/x-www-form-urlencoded")],
                &body,
            )
            .map_err(explain)?;
        let token = serde_json::from_str::<Value>(&response)
            .ok()
            .and_then(|v| v["access_token"].as_str().map(String::from))
            .ok_or(crate::util::tr("Twitch ما رجّع توكن", "Twitch didn't return a token"))?;
        Ok(Self {
            http,
            client_id: creds.client_id.trim().to_string(),
            token,
            delay,
        })
    }

    fn query(&self, endpoint: &str, body: &str) -> Result<Vec<Value>, String> {
        std::thread::sleep(self.delay);
        let auth = format!("Bearer {}", self.token);
        let response = self
            .http
            .post(
                &format!("{API}/{endpoint}"),
                &[
                    ("Client-ID", &self.client_id),
                    ("Authorization", &auth),
                    ("Accept", "application/json"),
                ],
                body,
            )
            .map_err(explain)?;
        serde_json::from_str(&response).map_err(|_| crate::util::tr("رد IGDB مو مفهوم", "Unreadable reply from IGDB").to_string())
    }

    /// رقم Steam -> رقم اللعبة في IGDB. أدق من البحث بالاسم.
    pub fn by_steam_ids(&self, app_ids: &[String]) -> Result<HashMap<String, u64>, String> {
        let mut found = HashMap::new();
        for chunk in app_ids.chunks(200) {
            let quoted: Vec<String> = chunk.iter().map(|id| format!("\"{id}\"")).collect();
            let rows = self.query(
                "external_games",
                &format!(
                    "fields game,uid,url,external_game_source; where uid = {}; limit 500;",
                    list(&quoted)
                ),
            )?;
            for row in rows {
                // نفس الرقم ممكن يكون لعبة ثانية في متجر ثاني، فنتأكد إنه Steam.
                let is_steam = row["external_game_source"].as_u64() == Some(STEAM_SOURCE)
                    || row["url"].as_str().is_some_and(|u| u.contains("steampowered.com"));
                if let (true, Some(uid), Some(game)) = (is_steam, row["uid"].as_str(), row["game"].as_u64()) {
                    found.entry(uid.to_string()).or_insert(game);
                }
            }
        }
        Ok(found)
    }

    /// يبحث بالاسم ويرجع أرقام الألعاب اللي اسمها مطابق تماماً (بعد التنظيف)، بترتيب IGDB.
    /// ممكن أكثر من وحدة (مثل «Hades» 2020 و «Hades» قديمة)، فاللي يستخدمها ياخذ أول وحدة لها مدة.
    /// مطابقة مو أكيدة = ما نرجع شي، عشان ما نعرض مدة لعبة ثانية.
    pub fn by_name(&self, name: &str) -> Result<Vec<u64>, String> {
        let search: String = clean_name(name).chars().filter(|c| *c != '"' && *c != '\\').collect();
        if search.is_empty() {
            return Ok(Vec::new());
        }
        let rows = self.query(
            "games",
            &format!("search \"{search}\"; fields name; where version_parent = null; limit 10;"),
        )?;
        // «Dead Space (2023)» لازم يطابق «Dead Space»، فنقارن الاسم بعد التنظيف.
        let wanted = key(&clean_name(name));
        Ok(rows
            .iter()
            .filter(|row| row["name"].as_str().is_some_and(|n| key(n) == wanted || key(&clean_name(n)) == wanted))
            .filter_map(|row| row["id"].as_u64())
            .collect())
    }

    /// طرق اللعب لكل لعبة (1 لحالك، 2 جماعي، 3 تعاوني، 5 MMO، 6 Battle Royale).
    pub fn kinds(&self, game_ids: &[u64]) -> Result<HashMap<u64, Kind>, String> {
        let mut found = HashMap::new();
        let ids = |v: &Value| -> Vec<u64> { v.as_array().map(|a| a.iter().filter_map(|m| m.as_u64()).collect()).unwrap_or_default() };
        for chunk in game_ids.chunks(400) {
            let rows = self.query("games", &format!("fields game_modes,genres; where id = {}; limit 500;", list(chunk)))?;
            for row in rows {
                let Some(id) = row["id"].as_u64() else { continue };
                found.insert(id, Kind { modes: ids(&row["game_modes"]), genres: ids(&row["genres"]) });
            }
        }
        Ok(found)
    }

    pub fn times(&self, game_ids: &[u64]) -> Result<HashMap<u64, TimeToBeat>, String> {
        let mut found = HashMap::new();
        for chunk in game_ids.chunks(400) {
            let rows = self.query(
                "game_time_to_beats",
                &format!(
                    "fields game_id,hastily,normally,completely; where game_id = {}; limit 500;",
                    list(chunk)
                ),
            )?;
            for row in rows {
                let Some(id) = row["game_id"].as_u64() else {
                    continue;
                };
                found.insert(id, to_time(hours(row.get("hastily")), hours(row.get("normally")), hours(row.get("completely"))));
            }
        }
        Ok(found)
    }

    /// صور عريضة للعبة (للبانر): الرسومات (artworks) أول، بعدها لقطات اللعب. بجودة 1080p.
    pub fn wide_images(&self, game_id: u64) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        for endpoint in ["artworks", "screenshots"] {
            let rows = self.query(endpoint, &format!("fields image_id; where game = {game_id}; limit 6;"))?;
            out.extend(parse_images(&rows));
        }
        out.truncate(6);
        Ok(out)
    }

    /// روابط الأغلفة العمودية.
    pub fn covers(&self, game_ids: &[u64]) -> Result<HashMap<u64, String>, String> {
        let mut found = HashMap::new();
        for chunk in game_ids.chunks(400) {
            let rows = self.query(
                "covers",
                &format!("fields game,image_id; where game = {}; limit 500;", list(chunk)),
            )?;
            for row in rows {
                if let (Some(game), Some(image)) = (row["game"].as_u64(), row["image_id"].as_str()) {
                    found.insert(
                        game,
                        format!("https://images.igdb.com/igdb/image/upload/t_cover_big/{image}.jpg"),
                    );
                }
            }
        }
        Ok(found)
    }
}

/// روابط الصور من صفوف IGDB (`image_id`). دالة صافية.
pub fn parse_images(rows: &[serde_json::Value]) -> Vec<String> {
    rows.iter()
        .filter_map(|r| r["image_id"].as_str())
        .map(|id| format!("https://images.igdb.com/igdb/image/upload/t_1080p/{id}.jpg"))
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::cell::RefCell;

    /// شبكة وهمية: ترد حسب نهاية الرابط وتسجل كل طلب.
    pub struct Fake {
        pub replies: Vec<(&'static str, String)>,
        pub log: RefCell<Vec<(String, String)>>,
    }

    impl Fake {
        pub fn new(replies: &[(&'static str, &str)]) -> Self {
            let mut all = vec![("oauth2/token", r#"{"access_token":"tok","expires_in":99}"#.to_string())];
            all.extend(replies.iter().map(|(k, v)| (*k, v.to_string())));
            Self {
                replies: all,
                log: RefCell::new(Vec::new()),
            }
        }
    }

    impl Http for Fake {
        fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
            self.post(url, headers, "")
        }

        /// الرد الوهمي هو الرابط النهائي.
        fn final_url(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
            self.post(url, headers, "")
        }

        fn post(&self, url: &str, _headers: &[(&str, &str)], body: &str) -> Result<String, String> {
            self.log.borrow_mut().push((url.to_string(), body.to_string()));
            // آخر رد مطابق يغلب، عشان الاختبار يقدر يبدل رد افتراضي.
            self.replies
                .iter()
                .rev()
                .find(|(part, _)| url.contains(part))
                .map(|(_, reply)| reply.clone())
                .ok_or_else(|| format!("no fake reply for {url}"))
        }
    }

    pub fn creds() -> Credentials {
        Credentials {
            client_id: " id ".into(),
            client_secret: "secret".into(),
        }
    }

    fn client(fake: &Fake) -> Client<'_> {
        Client::connect_with_delay(fake, &creds(), Duration::ZERO).unwrap()
    }

    #[test]
    fn cleans_names() {
        assert_eq!(clean_name("NINJA GAIDEN Σ2 [NINJA GAIDEN: Master Collection]"), "NINJA GAIDEN Σ2");
        assert_eq!(clean_name("Warhammer 40,000: Mechanicus - Standard Edition"), "Warhammer 40,000: Mechanicus");
        assert_eq!(clean_name("[PROTOTYPE]"), "[PROTOTYPE]");
        assert_eq!(clean_name("Crimson Desert Enhanced"), "Crimson Desert");
        assert_eq!(clean_name("Dead Space (2023)"), "Dead Space");
        assert_eq!(clean_name("Control™ Ultimate Edition"), "Control");
        assert_eq!(key("Marvel's Guardians of the Galaxy"), "marvelsguardiansofthegalaxy");
    }

    #[test]
    fn token_request_keeps_secret_out_of_the_url() {
        let fake = Fake::new(&[]);
        client(&fake);
        let log = fake.log.borrow();
        assert_eq!(log[0].0, TOKEN_URL);
        assert_eq!(log[0].1, "client_id=id&client_secret=secret&grant_type=client_credentials");
    }

    #[test]
    fn bad_token_reply_fails() {
        let fake = Fake {
            replies: vec![("oauth2/token", r#"{"status":400}"#.into())],
            log: RefCell::new(Vec::new()),
        };
        assert!(Client::connect_with_delay(&fake, &creds(), Duration::ZERO).is_err());
    }

    #[test]
    fn matches_steam_ids_and_ignores_other_stores() {
        let fake = Fake::new(&[(
            "external_games",
            r#"[
                {"id": 1, "game": 72, "uid": "620", "external_game_source": 1},
                {"id": 2, "game": 999, "uid": "620", "external_game_source": 5},
                {"id": 3, "game": 55, "uid": "870780", "url": "https://store.steampowered.com/app/870780"}
            ]"#,
        )]);
        let found = client(&fake).by_steam_ids(&["620".into(), "870780".into()]).unwrap();
        assert_eq!(found.get("620"), Some(&72));
        assert_eq!(found.get("870780"), Some(&55));
        assert!(fake.log.borrow()[1].1.contains(r#"where uid = ("620","870780")"#));
    }

    #[test]
    fn name_search_needs_an_exact_match() {
        let fake = Fake::new(&[(
            "games",
            r#"[{"id": 7, "name": "Hogwarts Legacy: Deluxe"}, {"id": 8, "name": "Hogwarts Legacy"}]"#,
        )]);
        let c = client(&fake);
        assert_eq!(c.by_name("Hogwarts Legacy").unwrap(), vec![8]);
        assert!(c.by_name("Hogwarts").unwrap().is_empty());
        assert!(fake.log.borrow()[1].1.starts_with(r#"search "Hogwarts Legacy";"#));
    }

    #[test]
    fn converts_seconds_to_half_hours() {
        let fake = Fake::new(&[(
            "game_time_to_beats",
            r#"[{"game_id": 72, "hastily": 30600, "normally": 46800, "completely": 79200},
                {"game_id": 8, "hastily": 0, "normally": 900}]"#,
        )]);
        let times = client(&fake).times(&[72, 8]).unwrap();
        let portal = &times[&72];
        // القصة = جذر (8.5 × 13) = 10.5
        assert_eq!((portal.story, portal.extras, portal.complete), (Some(10.5), Some(13.0), Some(22.0)));
        let short = &times[&8];
        assert_eq!((short.story, short.extras, short.complete), (Some(0.5), Some(0.5), None));
    }

    #[test]
    fn fixes_bad_igdb_times() {
        // مقلوبة (Fallout 2: سريع 2، عادي 39، كامل 15) -> مرتبة
        let t = to_time(Some(2.0), Some(39.0), Some(15.0));
        assert_eq!((t.extras, t.complete), (Some(15.0), Some(39.0)));
        // أرقام مزح أو لعبة أونلاين -> بدون نهاية
        assert!(to_time(Some(999.0), Some(9999.0), Some(99999.0)).endless);
        assert!(to_time(Some(3839.5), Some(298.0), Some(12524.5)).endless);
        assert_eq!(to_time(Some(128.0), Some(132.0), Some(5650.0)).complete, None);
        // العادي بس
        assert_eq!(to_time(None, Some(30.0), None).story, Some(22.5));
        assert_eq!(to_time(None, None, Some(24.0)).story, None);
    }

    #[test]
    fn multiplayer_only_games_are_endless() {
        assert!(endless_from_modes(&[2]));
        assert!(endless_from_modes(&[2, 3, 6]));
        assert!(endless_from_modes(&[2, 5]));
        assert!(!endless_from_modes(&[2, 3, 4])); // Split Fiction
        assert!(!endless_from_modes(&[1, 2]));
        assert!(!endless_from_modes(&[]));
        let kind = |modes: &[u64], genres: &[u64]| Kind { modes: modes.to_vec(), genres: genres.to_vec() };
        let long = to_time(Some(117.0), Some(122.0), Some(1231.0));
        assert!(endless_from(&kind(&[1, 2, 3, 4], &[10, 14]), &long)); // Rocket League
        assert!(!endless_from(&kind(&[1], &[14]), &long)); // فردية طويلة: نصدقها
        assert!(!endless_from(&kind(&[1, 2, 3, 4], &[12, 15, 16, 31]), &to_time(Some(128.0), Some(132.0), Some(5650.0)))); // Baldur's Gate 3
        assert!(endless_from(&kind(&[2], &[12]), &to_time(Some(5.0), None, None)));
        assert!(endless_from(&kind(&[2, 3], &[5, 12]), &to_time(Some(3.0), Some(4.5), None))); // Marvel Rivals
        assert!(!endless_from(&kind(&[2, 3, 4], &[8, 9, 31]), &to_time(Some(14.0), Some(15.5), None))); // Split Fiction
    }

    #[test]
    fn name_search_takes_every_exact_match_and_cleans_years() {
        let fake = Fake::new(&[("games", r#"[{"id": 1, "name": "Hades"}, {"id": 2, "name": "Hades II"}, {"id": 3, "name": "Hades"}]"#)]);
        assert_eq!(client(&fake).by_name("Hades").unwrap(), vec![1, 3]);
        let fake = Fake::new(&[("games", r#"[{"id": 9, "name": "Dead Space"}]"#)]);
        assert_eq!(client(&fake).by_name("Dead Space (2023)").unwrap(), vec![9]);
    }
}

#[cfg(test)]
mod real_key {
    /// يجرّب مفتاح IGDB المحفوظ في خزنة ويندوز (يدوي). ما يطبع المفتاح.
    #[test]
    #[ignore]
    fn real_igdb_key() {
        let Some(creds) = crate::secrets::load() else {
            println!("NO KEY SAVED");
            return;
        };
        println!("key saved: client id {} chars, secret {} chars", creds.client_id.len(), creds.client_secret.len());
        let client = super::Client::connect(&super::Net, &creds).expect("connect failed");
        let ids = client.by_steam_ids(&["620".to_string(), "1145360".to_string(), "2767030".to_string()]).expect("lookup failed");
        let game_ids: Vec<u64> = ids.values().copied().collect();
        let times = client.times(&game_ids).expect("times failed");
        for (app, g) in &ids {
            println!("steam {app} -> igdb {g}: {:?}", times.get(g).map(|t| (t.story, t.extras, t.complete)));
        }
    }
    /// فحص كل ألعاب المكتبة (يدوي): رقم Steam والبحث بالاسم والمدة، مع المحفوظ عندنا. يكتب تقرير JSON.
    #[test]
    #[ignore]
    fn audit_library_lengths() {
        use serde_json::json;
        let Some(creds) = crate::secrets::load() else { panic!("NO KEY") };
        let client = super::Client::connect(&super::Net, &creds).expect("connect");
        let games: Vec<crate::game::Game> = crate::library::cached().into_iter().filter(|g| !crate::measure::always_on(&g.id)).collect();
        let stored: serde_json::Value = crate::util::read_json("durations.json").unwrap_or_default();
        let steam_ids: Vec<String> = games.iter().filter(|g| g.platform == "steam").map(|g| g.platform_id.clone()).collect();
        let by_steam = client.by_steam_ids(&steam_ids).expect("steam ids");
        let mut cands: Vec<Vec<(u64, String)>> = Vec::new();
        for g in &games {
            let search: String = super::clean_name(&g.name).chars().filter(|c| *c != '"' && *c != '\\').collect();
            let rows = if search.is_empty() { vec![] } else {
                client.query("games", &format!("search \"{search}\"; fields name; where version_parent = null; limit 10;")).unwrap_or_default()
            };
            let wanted = super::key(&super::clean_name(&g.name));
            cands.push(rows.iter().filter_map(|r| {
                let n = r["name"].as_str()?;
                (super::key(n) == wanted).then(|| (r["id"].as_u64().unwrap(), n.to_string()))
            }).collect());
        }
        let mut all: Vec<u64> = by_steam.values().copied().collect();
        all.extend(cands.iter().flatten().map(|c| c.0));
        all.sort();
        all.dedup();
        let times = client.times(&all).expect("times");
        let mut info = std::collections::HashMap::new();
        for chunk in all.chunks(400) {
            let rows = client.query("games", &format!("fields name,first_release_date; where id = {}; limit 500;", super::list(chunk))).unwrap_or_default();
            for r in rows {
                info.insert(r["id"].as_u64().unwrap(), (r["name"].as_str().unwrap_or("").to_string(), r["first_release_date"].as_i64().map(|t| 1970 + t / 31_556_952)));
            }
        }
        let t = |id: u64| times.get(&id).map(|t| json!([t.story, t.extras, t.complete]));
        let out: Vec<serde_json::Value> = games.iter().zip(&cands).map(|(g, c)| {
            let sm = by_steam.get(&g.platform_id).filter(|_| g.platform == "steam").copied();
            json!({
                "id": g.id, "name": g.name, "installed": g.installed,
                "stored": stored.get(&g.id),
                "steam_match": sm.map(|id| json!({"id": id, "name": info.get(&id).map(|i| &i.0), "year": info.get(&id).and_then(|i| i.1), "time": t(id)})),
                "name_matches": c.iter().map(|(id, n)| json!({"id": id, "name": n, "year": info.get(id).and_then(|i| i.1), "time": t(*id)})).collect::<Vec<_>>(),
            })
        }).collect();
        let path = std::env::var("AUDIT_OUT").unwrap();
        std::fs::write(&path, serde_json::to_string_pretty(&out).unwrap()).unwrap();
        println!("wrote {} games", out.len());
    }
    /// عدد اللي أرسلوا مدة لكل لعبة (يدوي).
    #[test]
    #[ignore]
    fn audit_counts() {
        let creds = crate::secrets::load().expect("NO KEY");
        let client = super::Client::connect(&super::Net, &creds).expect("connect");
        let ids: Vec<u64> = std::fs::read_to_string(std::env::var("IDS").unwrap()).unwrap().split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let mut out = Vec::new();
        for chunk in ids.chunks(400) {
            out.extend(client.query("game_time_to_beats", &format!("fields game_id,hastily,normally,completely,count; where game_id = {}; limit 500;", super::list(chunk))).unwrap());
        }
        let mut modes = Vec::new();
        for chunk in ids.chunks(400) {
            modes.extend(client.query("games", &format!("fields game_modes,genres,themes; where id = {}; limit 500;", super::list(chunk))).unwrap());
        }
        std::fs::write(std::env::var("AUDIT_OUT").unwrap(), serde_json::to_string(&serde_json::json!({"times": out, "modes": modes})).unwrap()).unwrap();
        println!("wrote {}", out.len());
    }
}
