//! شكل بيانات اللعبة اللي يروح للواجهة. لازم يطابق `src/types.ts`.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchTarget {
    /// "uri" أو "exe" أو "shell"
    pub kind: String,
    pub target: String,
    /// معاملات اختيارية لتشغيل ملف exe (مثل أوامر Riot Client و Battle.net و Rockstar).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
}

impl LaunchTarget {
    pub fn uri(target: impl Into<String>) -> Self {
        Self {
            kind: "uri".into(),
            target: target.into(),
            args: Vec::new(),
        }
    }

    /// يفتحه مستكشف ويندوز، مثل `shell:AppsFolder\...` لألعاب Xbox.
    pub fn shell(target: impl Into<String>) -> Self {
        Self {
            kind: "shell".into(),
            target: target.into(),
            args: Vec::new(),
        }
    }

    pub fn exe(path: &Path) -> Self {
        Self {
            kind: "exe".into(),
            target: path.to_string_lossy().into_owned(),
            args: Vec::new(),
        }
    }

    pub fn exe_args(path: &Path, args: Vec<String>) -> Self {
        Self {
            kind: "exe".into(),
            target: path.to_string_lossy().into_owned(),
            args,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Alternative {
    pub platform: String,
    pub launch: LaunchTarget,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimeToBeat {
    pub story: Option<f32>,
    pub extras: Option<f32>,
    pub complete: Option<f32>,
    /// لعبة أونلاين أو بدون نهاية: ما لها مدة إنهاء.
    #[serde(default)]
    pub endless: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    pub name: String,
    /// "steam" | "epic" | "gog" | "ea" | "ubisoft" | "xbox" | "battlenet" | "riot" | "rockstar" | "amazon" | "itch" | "external"
    pub platform: String,
    pub platform_id: String,
    pub install_path: Option<String>,
    pub installed: bool,
    /// مسار ملف محلي أو رابط.
    pub cover_path: Option<String>,
    /// رابط بديل لو `cover_path` ما اشتغل.
    #[serde(default)]
    pub cover_fallback: Option<String>,
    /// نفس اللعبة في متاجر ثانية (لما تكون مثبتة من أكثر من متجر).
    #[serde(default)]
    pub alternatives: Vec<Alternative>,
    pub launch: Option<LaunchTarget>,
    pub time_to_beat: TimeToBeat,
    pub last_played: Option<String>,
    /// لألعاب Steam لما فيه مفاتيح: "mine" (مؤكدة من Steam)، "family" (مثبتة ورخصتها من حساب برا حساباتك)،
    /// "unsure" (يا عائلة يا مسترجعة، ما نقدر نفرق). None = ما نعرف (بدون مفاتيح أو مو Steam).
    #[serde(default)]
    pub ownership: Option<String>,
    /// اسم الحساب اللي يملكها (لما نعرف).
    #[serde(default)]
    pub owner: Option<String>,
}

/// تنزيل أو تحديث شغال أو منتظر في متجر اللعبة (Steam أو Epic).
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    /// كم بالمية نزل. None لما المتجر ما يقول (Epic).
    pub percent: Option<u32>,
    /// شغال الحين (مو واقف أو منتظر).
    pub running: bool,
    /// true = تحديث للعبة مثبتة (تقدر تلعبها)، false = تنزيل لعبة مو مثبتة.
    pub update: bool,
}

