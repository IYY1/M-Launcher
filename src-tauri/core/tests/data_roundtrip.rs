//! بيانات البرنامج من أولها لآخرها، في مجلد مؤقت (APPDATA وهمي): النسخة الاحتياطية تصدير ورجوع،
//! الملف الخربان يرجع لآخر نسخة سليمة، الملاحظات، وسجل الأخطاء. ما يلمس بياناتك الحقيقية.

use mesh_launcher_core::{collections, databackup, errlog, util};
use std::fs;

#[test]
fn data_round_trip() {
    let root = std::env::temp_dir().join(format!("mesh-data-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    // كل الاختبار في دالة وحدة: APPDATA للعملية كلها
    unsafe { std::env::set_var("APPDATA", &root) };
    let data = util::data_dir().unwrap();
    assert!(data.starts_with(&root));

    // ── ملف خربان يرجع لآخر نسخة سليمة (آخر تعديل، مو اللي قبله)
    util::write_json("prices-test.json", &vec![1, 2, 3]).unwrap();
    util::write_json("prices-test.json", &vec![1, 2, 3, 4]).unwrap();
    fs::write(data.join("prices-test.json"), "{ broken").unwrap();
    let back: Vec<i32> = util::read_json("prices-test.json").unwrap();
    assert_eq!(back, vec![1, 2, 3, 4], "the latest good copy comes back");
    assert_eq!(util::take_recovered(), vec!["prices-test.json".to_string()]);
    assert!(data.join("prices-test.json.damaged").exists(), "the damaged file is kept aside");
    let again: Vec<i32> = util::read_json("prices-test.json").unwrap();
    assert_eq!(again, vec![1, 2, 3, 4], "and it's restored in place");
    // ملف خربان بدون نسخة: خطأ واضح
    fs::write(data.join("lonely.json"), "nope").unwrap();
    assert!(util::read_json::<Vec<i32>>("lonely.json").is_err());

    // ── الملاحظات
    collections::set_note("steam:620", "وقفت عند الزعيم الثالث").unwrap();
    assert_eq!(collections::note("steam:620").text, "وقفت عند الزعيم الثالث");
    collections::set_note("steam:620", "   ").unwrap();
    assert_eq!(collections::note("steam:620").text, "", "an empty note is removed");

    // ── النسخة الاحتياطية: تصدير، مسح، رجوع
    util::write_json("collections.json", &serde_json::json!({"hidden": ["steam:1"], "lists": []})).unwrap();
    util::write_json("price-history.json", &serde_json::json!({"620": [{"day": 1, "steam": {}, "store": 9.5}]})).unwrap();
    util::write_json("library-cache.json", &serde_json::json!(["cache only"])).unwrap();
    fs::create_dir_all(data.join("backups").join("steam-620")).unwrap();
    fs::write(data.join("backups").join("steam-620").join("GameUserSettings.ini"), "[Scalability]\nsg.ShadowQuality=3\n").unwrap();
    let file = root.join("backup.json");
    let count = databackup::export(&file).unwrap();
    assert!(count >= 3, "{count}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(!text.contains("cache only"), "caches stay out of the backup");
    assert!(!text.contains(".prev") && !text.contains(".damaged"));
    // «جهاز جديد»: نمسح البيانات ونرجّع
    fs::remove_dir_all(&data).unwrap();
    let restored = databackup::import(&file).unwrap();
    assert!(restored >= 3);
    let c: serde_json::Value = util::read_json("collections.json").unwrap();
    assert_eq!(c["hidden"][0], "steam:1");
    assert_eq!(fs::read_to_string(data.join("backups").join("steam-620").join("GameUserSettings.ini")).unwrap(), "[Scalability]\nsg.ShadowQuality=3\n");
    assert!(data.join(databackup::SAFETY).exists(), "the data before restoring is kept");
    // ملف مو نسخة: يرفضه
    fs::write(root.join("other.json"), r#"{"kind":"other","version":1,"created":"","files":{}}"#).unwrap();
    assert!(databackup::import(&root.join("other.json")).is_err());

    // ── سجل الأخطاء: مسار المستخدم ينشال
    errlog::clear().unwrap();
    errlog::log("test", &format!("couldn't open {}", root.join("x.json").display()));
    let log = errlog::read();
    assert!(log.contains("[test]"), "{log}");
    errlog::clear().unwrap();
    assert!(errlog::read().is_empty());

    let _ = fs::remove_dir_all(&root);
}
