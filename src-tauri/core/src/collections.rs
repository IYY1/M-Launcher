//! الألعاب المخفية وقوائمك الخاصة (مثل «مع الشباب» أو «ألعاب قصة»). تنحفظ في `collections.json`.

use crate::util;
use serde::{Deserialize, Serialize};

const FILE: &str = "collections.json";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserList {
    pub id: String,
    pub name: String,
    /// معرّفات الألعاب بالترتيب اللي انضافت فيه.
    pub games: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Collections {
    pub hidden: Vec<String>,
    pub lists: Vec<UserList>,
}

pub fn load() -> Collections {
    util::read_json(FILE).unwrap_or_default()
}

pub fn save(collections: &Collections) -> Result<(), String> {
    util::write_json(FILE, collections)
}

// ───── ملاحظة لكل لعبة ─────

const NOTES: &str = "game-notes.json";
/// أطول ملاحظة نحفظها (حروف).
const MAX_NOTE: usize = 4000;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub text: String,
    /// آخر تعديل (ثواني يونكس).
    pub updated: u64,
}

/// ملاحظتك على لعبة (فاضية لو ما كتبت شي).
pub fn note(game_id: &str) -> Note {
    let all: std::collections::BTreeMap<String, Note> = crate::util::read_json(NOTES).unwrap_or_default();
    all.get(game_id).cloned().unwrap_or_default()
}

/// يحفظ الملاحظة (فاضية = تنمسح).
pub fn set_note(game_id: &str, text: &str) -> Result<(), String> {
    let mut all: std::collections::BTreeMap<String, Note> = crate::util::read_json(NOTES).unwrap_or_default();
    let text: String = text.trim_end().chars().take(MAX_NOTE).collect();
    if text.trim().is_empty() {
        all.remove(game_id);
    } else {
        let updated = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        all.insert(game_id.to_string(), Note { text, updated });
    }
    crate::util::write_json(NOTES, &all)
}
