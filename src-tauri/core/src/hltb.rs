//! مدة الألعاب من HowLongToBeat، بدون أي مفتاح أو تسجيل.
//!
//! الموقع ما عنده API رسمي، فهذا يقلد اللي تسويه صفحة البحث عندهم (انفحص 2026-11-13):
//! 1. `GET /api/search/site/init?t=<وقت>` يرجع `{"token": ...}`. الرمز مربوط بعنوان
//!    الجهاز وبالـ User-Agent، فلازم نرسل نفس الـ User-Agent في كل الطلبات.
//! 2. `POST /api/search/site` مع الرمز في ترويسة `x-auth-token` وكلمات البحث في JSON.
//!
//! **لو تغير الموقع وانكسر هذا**، افتح الموقع في المتصفح وابحث عن لعبة وشف طلبات
//! `/api/` في أدوات المطور، وعدّل الروابط والحقول هنا. الباقي ما يتأثر.

use crate::game::{Game, TimeToBeat};
use crate::igdb::{Http, clean_name, hours, key};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SITE: &str = "https://howlongtobeat.com";
/// لازم يكون شكله متصفح، ونفسه في كل الطلبات.
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

pub struct Found {
    pub time: TimeToBeat,
    pub cover: Option<String>,
}

pub struct Client<'a> {
    http: &'a dyn Http,
    token: RefCell<String>,
    /// الانتظار قبل كل بحث، عشان ما نثقل على الموقع.
    delay: Duration,
}

fn explain(error: String) -> String {
    if let Some(code) = error.strip_prefix("HTTP ") {
        crate::trf!("موقع HowLongToBeat رد بخطأ {} (ممكن غيّروا طريقتهم)", "HowLongToBeat returned error {} (they may have changed their site)", code)
    } else {
        error
    }
}

fn base_headers() -> [(&'static str, &'static str); 3] {
    [
        ("User-Agent", USER_AGENT),
        ("Referer", "https://howlongtobeat.com/"),
        ("Origin", SITE),
    ]
}

fn fetch_token(http: &dyn Http) -> Result<String, String> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let response = http
        .get(&format!("{SITE}/api/search/site/init?t={millis}"), &base_headers())
        .map_err(explain)?;
    serde_json::from_str::<Value>(&response)
        .ok()
        .and_then(|v| v["token"].as_str().map(String::from))
        .ok_or_else(|| crate::util::tr("موقع HowLongToBeat ما رجّع رمز البحث (ممكن غيّروا طريقتهم)", "HowLongToBeat didn't return a search token (they may have changed their site)").to_string())
}

/// يختار من نتائج البحث اللعبة اللي اسمها (أو اسمها البديل) مطابق تماماً بعد التنظيف.
/// لو أكثر من وحدة مطابقة، ياخذ اللي خلصها أكثر ناس.
///
/// لو ما فيه مطابقة تامة، نقبل نتيجة وحدة فقط يكون اسمها يبدأ أو ينتهي باسمنا
/// (Haste -> "HASTE: Broken Worlds"). لو أكثر من وحدة كذا، ما نخمّن.
fn pick<'v>(rows: &'v [Value], name: &str) -> Option<&'v Value> {
    let wanted = key(name);
    // أسماء اللعبة في الموقع: الاسم الأساسي والأسماء البديلة (مفصولة بفواصل).
    let names = |row: &Value| -> Vec<String> {
        ["game_name", "game_alias"]
            .iter()
            .filter_map(|field| row[*field].as_str())
            .flat_map(|text| text.split(','))
            .map(key)
            .filter(|k| !k.is_empty())
            .collect()
    };
    let candidates: Vec<&Value> = rows
        .iter()
        // الإضافات والمودات مو هي اللعبة نفسها.
        .filter(|row| !matches!(row["game_type"].as_str(), Some("dlc" | "mod" | "hack")))
        .collect();

    let exact = candidates
        .iter()
        .filter(|row| names(row).contains(&wanted))
        .max_by_key(|row| row["count_comp"].as_u64().unwrap_or(0));
    if let Some(row) = exact {
        return Some(row);
    }

    if wanted.chars().count() < 5 {
        return None;
    }
    let mut close = candidates.iter().filter(|row| {
        names(row).iter().any(|n| {
            n.chars().count() >= 5
                && (n.starts_with(&wanted) || wanted.starts_with(n.as_str()) || wanted.ends_with(n.as_str()))
        })
    });
    match (close.next(), close.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

/// كلمات البحث من اسم اللعبة. الموقع يبحث بالكلمات، والرموز تخربط البحث.
fn search_terms(name: &str, ascii_only: bool) -> Vec<String> {
    let words: String = clean_name(name)
        .chars()
        .filter_map(|c| match c {
            // R.E.P.O. -> REPO
            '.' => None,
            '\'' | '’' | '`' => Some('\''),
            c if c.is_alphanumeric() && (!ascii_only || c.is_ascii()) => Some(c),
            _ => Some(' '),
        })
        .collect();
    words.split_whitespace().map(String::from).collect()
}

impl<'a> Client<'a> {
    pub fn connect(http: &'a dyn Http) -> Result<Self, String> {
        Self::connect_with_delay(http, Duration::from_millis(350))
    }

    pub fn connect_with_delay(http: &'a dyn Http, delay: Duration) -> Result<Self, String> {
        Ok(Self {
            http,
            token: RefCell::new(fetch_token(http)?),
            delay,
        })
    }

    fn search(&self, terms: &[String]) -> Result<Vec<Value>, String> {
        let body = json!({
            "searchType": "games",
            "searchTerms": terms,
            "searchPage": 1,
            "size": 20,
            "searchOptions": {
                "games": {
                    "userId": 0,
                    "platform": "",
                    "sortCategory": "popular",
                    "rangeCategory": "main",
                    "rangeTime": { "min": null, "max": null },
                    "gameplay": { "perspective": "", "flow": "", "genre": "" },
                    "modifier": ""
                },
                "users": { "sortCategory": "postcount" },
                "filter": "",
                "sort": 0,
                "randomizer": 0
            },
            "useCache": true
        })
        .to_string();

        let send = || {
            let token = self.token.borrow().clone();
            let [agent, referer, origin] = base_headers();
            self.http.post(
                &format!("{SITE}/api/search/site"),
                &[
                    agent,
                    referer,
                    origin,
                    ("Content-Type", "application/json"),
                    ("x-auth-token", &token),
                ],
                &body,
            )
        };
        std::thread::sleep(self.delay);
        let response = match send() {
            // الرمز انتهى: نجيب واحد جديد ونعيد مرة وحدة.
            Err(e) if e == "HTTP 401" || e == "HTTP 403" => {
                *self.token.borrow_mut() = fetch_token(self.http)?;
                send()
            }
            other => other,
        }
        .map_err(explain)?;
        let parsed: Value =
            serde_json::from_str(&response).map_err(|_| crate::util::tr("رد HowLongToBeat مو مفهوم", "Unreadable reply from HowLongToBeat").to_string())?;
        Ok(parsed["data"].as_array().cloned().unwrap_or_default())
    }

    /// يبحث عن لعبة بالاسم. يرجع None إذا ما فيه مطابقة أكيدة.
    pub fn lookup(&self, game: &Game) -> Result<Option<Found>, String> {
        self.lookup_name(&game.name)
    }

    /// نفس `lookup` بالاسم بس (لألعاب قائمة الرغبات اللي مو في مكتبتك).
    pub fn lookup_name(&self, name: &str) -> Result<Option<Found>, String> {
        struct Named<'a> {
            name: &'a str,
        }
        let game = Named { name };
        let terms = search_terms(game.name, false);
        if terms.is_empty() {
            return Ok(None);
        }
        let mut rows = self.search(&terms)?;
        // اسم فيه أحرف غير إنجليزية (مثل اسم صيني قبل الاسم الإنجليزي): نعيد بالإنجليزي بس.
        let ascii = search_terms(game.name, true);
        if pick(&rows, game.name).is_none() && !ascii.is_empty() && ascii != terms {
            rows = self.search(&ascii)?;
        }
        Ok(pick(&rows, game.name).map(|row| Found {
            // ألعاب الأونلاين والألعاب اللي بدون نهاية: الرقم عندهم متوسط لعب الناس مو مدة
            // إنهاء، فما نعرضه كمدة.
            time: if matches!(row["game_type"].as_str(), Some("multi" | "endless")) {
                TimeToBeat {
                    endless: true,
                    ..Default::default()
                }
            } else {
                TimeToBeat {
                    story: hours(row.get("comp_main")),
                    extras: hours(row.get("comp_plus")),
                    complete: hours(row.get("comp_100")),
                    endless: false,
                }
            },
            cover: row["game_image"]
                .as_str()
                .filter(|image| !image.is_empty())
                .map(|image| format!("{SITE}/games/{image}")),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::igdb::tests::Fake;

    fn game(name: &str) -> Game {
        Game {
            id: format!("steam:{name}"),
            name: name.into(),
            platform: "steam".into(),
            platform_id: name.into(),
            install_path: None,
            installed: true,
            cover_path: None,
            cover_fallback: None,
            alternatives: Vec::new(),
            launch: None,
            time_to_beat: TimeToBeat::default(),
            last_played: None,
            ownership: None,
            owner: None,
        }
    }

    const RESULTS: &str = r#"{"data": [
        {"game_name": "Portal 2: Confinement", "game_type": "mod", "comp_main": 100, "count_comp": 9},
        {"game_name": "Portal 2", "game_alias": "", "game_type": "game", "game_image": "Portal2cover.jpg",
         "comp_main": 30888, "comp_plus": 49563, "comp_100": 82872, "count_comp": 40469},
        {"game_name": "Some Other Name", "game_alias": "Portal Two, Portal 2", "game_type": "game",
         "comp_main": 5, "count_comp": 3}
    ]}"#;

    #[test]
    fn picks_the_exact_most_played_match() {
        let fake = Fake::new(&[("api/search/site", RESULTS), ("search/site/init", r#"{"token":"abc"}"#)]);
        let client = Client::connect_with_delay(&fake, Duration::ZERO).unwrap();

        let found = client.lookup(&game("Portal 2™")).unwrap().unwrap();
        assert_eq!((found.time.story, found.time.extras, found.time.complete), (Some(8.5), Some(14.0), Some(23.0)));
        assert_eq!(found.cover.as_deref(), Some("https://howlongtobeat.com/games/Portal2cover.jpg"));
        // نتيجتين تبدأ بـ "Portal"، فما نخمّن.
        assert!(client.lookup(&game("Portal")).unwrap().is_none());

        let log = fake.log.borrow();
        assert!(log[0].0.contains("/api/search/site/init?t="));
        assert!(log[1].1.contains(r#""searchTerms":["Portal","2"]"#));
    }

    #[test]
    fn strips_punctuation_from_search_terms() {
        let fake = Fake::new(&[("api/search/site", r#"{"data": []}"#), ("search/site/init", r#"{"token":"abc"}"#)]);
        let client = Client::connect_with_delay(&fake, Duration::ZERO).unwrap();
        assert!(client.lookup(&game("Hollow Knight: Silksong")).unwrap().is_none());
        assert!(client.lookup(&game("How Many Dudes?")).unwrap().is_none());
        let log = fake.log.borrow();
        assert!(log[1].1.contains(r#""searchTerms":["Hollow","Knight","Silksong"]"#));
        assert!(log[2].1.contains(r#""searchTerms":["How","Many","Dudes"]"#));
    }

    #[test]
    fn loose_match_needs_a_single_candidate() {
        let rows: Vec<Value> = serde_json::from_str(
            r#"[{"game_name": "HASTE: Broken Worlds", "game_type": "game"},
                {"game_name": "Space Haste 2", "game_type": "game"},
                {"game_name": "R.E.P.O.", "game_alias": "Repo", "game_type": "endless"},
                {"game_name": "Touhou Blooming Soul", "game_type": "game"},
                {"game_name": "Hades DLC", "game_type": "dlc"}]"#,
        )
        .unwrap();
        assert_eq!(pick(&rows, "Haste").unwrap()["game_name"], "HASTE: Broken Worlds");
        assert_eq!(pick(&rows, "R.E.P.O.").unwrap()["game_type"], "endless");
        assert_eq!(pick(&rows, "东方华心传 - Touhou Blooming Soul").unwrap()["game_name"], "Touhou Blooming Soul");
        assert!(pick(&rows, "Hades DLC").is_none());
        assert!(pick(&rows, "Hast").is_none());
    }

    #[test]
    fn builds_search_terms() {
        let terms = |name: &str, ascii: bool| search_terms(name, ascii).join("|");
        assert_eq!(terms("R.E.P.O.", false), "REPO");
        assert_eq!(terms("No, I’m not a Human", false), "No|I'm|not|a|Human");
        assert_eq!(terms("东方华心传 - Touhou Blooming Soul", true), "Touhou|Blooming|Soul");
    }

    #[test]
    fn missing_token_is_a_clear_error() {
        let fake = Fake::new(&[("search/site/init", r#"{"nope":1}"#)]);
        assert!(Client::connect_with_delay(&fake, Duration::ZERO).is_err());
    }
}

#[cfg(test)]
mod real_site {
    /// يسأل HowLongToBeat الحقيقي عن كم لعبة (يدوي).
    #[test]
    #[ignore]
    fn real_hltb() {
        let client = super::Client::connect_with_delay(&crate::igdb::Net, std::time::Duration::from_millis(1500)).expect("connect");
        for name in ["Portal 2", "Hades", "Dead Space (2023)", "NINJA GAIDEN Σ2 [NINJA GAIDEN: Master Collection]", "Warhammer 40,000: Mechanicus - Standard Edition", "NINJA GAIDEN 3: Razor's Edge [NINJA GAIDEN: Master Collection]"] {
            let found = client.lookup_name(name).expect("lookup");
            println!("{name}: {:?}", found.map(|f| (f.time.story, f.time.extras, f.time.complete, f.time.endless)));
        }
    }
}
