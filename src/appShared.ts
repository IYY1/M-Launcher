import { invoke } from "@tauri-apps/api/core";
import type { IconName } from "./Icon";
// ثوابت مشتركة بين App.tsx ونافذة الإعدادات.

import { tr } from "./i18n";

export type SettingsTab = "appearance" | "playing" | "trophies" | "accounts" | "storage" | "measure" | "security";

export const SETTINGS_TABS: { id: SettingsTab; label: string; icon: IconName; desc: string; kw: string }[] = [
  {
    id: "appearance",
    label: tr("عام والمظهر", "General & appearance"),
    icon: "contrast",
    desc: tr("اللغة، والثيم، وأزرار الشريط فوق، والتشغيل مع ويندوز.", "Language, theme, top bar buttons, and Start with Windows."),
    kw: "lang arabic english theme accent color toolbar autostart notification لغة عربي انجليزي ثيم الوان شريط ويندوز اشعارات",
  },
  {
    id: "playing",
    label: tr("وقت اللعب", "While playing"),
    icon: "play",
    desc: tr("يد التحكم، ووش يسوي البرنامج قبل اللعبة وبعدها.", "Controller, and what the app does before and after a game."),
    kw: "gamepad controller xbox ps playstation save backup power plan close apps shortcut summary يد تحكم حفظ طاقة برامج اختصار ملخص",
  },
  {
    id: "trophies",
    label: tr("الكؤوس", "Trophies"),
    icon: "trophy",
    desc: tr("إشعار فوق اللعبة لما تاخذ إنجاز: برونز وفضة وذهب وبلاتينيوم.", "A popup over your game when you earn an achievement: bronze, silver, gold and platinum."),
    kw: "trophy trophies achievement platinum gold silver bronze sound corner popup steam كأس كؤوس انجازات بلاتينيوم صوت زاوية تجربة",
  },
  {
    id: "accounts",
    label: tr("الحسابات والربط", "Accounts & connections"),
    icon: "link",
    desc: tr("حسابات ومكتبات Steam، وEpic، وDiscord في مكان واحد.", "Steam accounts and libraries, Epic, and Discord in one place."),
    kw: "steam epic discord account switcher library wishlist api key igdb refunded حساب ستيم ايبك ديسكورد سويتشر مكتبة رغبات مفتاح",
  },
  {
    id: "storage",
    label: tr("التخزين", "Storage"),
    icon: "package",
    desc: tr("مساحة الأقراص، وكاش البرنامج، والألعاب اللي ما تلعبها.", "Disk space, app cache, and games you haven't played in a while."),
    kw: "disk drive space storage cache clean unused uninstall gb قرص اقراص مساحة كاش تنظيف حذف تخزين",
  },
  {
    id: "measure",
    label: tr("القياس", "Measuring"),
    icon: "gauge",
    desc: tr("قياس الفريمات (PresentMon) وتحسين الإعدادات.", "Frame-rate measuring (PresentMon) and settings tuning."),
    kw: "measure fps presentmon quality performance tuning auto apply قياس فريمات اداء جودة تحسين تلقائي",
  },
  {
    id: "security",
    label: tr("البيانات والأمان", "Data & security"),
    icon: "shield",
    desc: tr("النسخة الاحتياطية، وسجل الأخطاء، وصفحة السياسة.", "Backups, error log, and the Policy page."),
    kw: "backup export import restore error log policy privacy security نسخة احتياطية استرجاع اخطاء سجل سياسة امان خصوصية",
  },
];

export type AccentId = "default" | "emerald" | "ember" | "violet";

export const ACCENTS: { id: AccentId; color: string; color2: string; label: string }[] = [
  { id: "default", color: "#4f8cff", color2: "#8b5cf6", label: tr("أزرق", "Blue") },
  { id: "emerald", color: "#10b981", color2: "#06b6d4", label: tr("زمردي", "Emerald") },
  { id: "ember", color: "#f97316", color2: "#ef4444", label: tr("جمري", "Ember") },
  { id: "violet", color: "#a855f7", color2: "#ec4899", label: tr("بنفسجي", "Violet") },
];

export function applyAccent(id: string) {
  const known = ACCENTS.some((a) => a.id === id) ? id : "violet";
  if (known === "default") delete document.documentElement.dataset.accent;
  else document.documentElement.dataset.accent = known;
  syncNativeIcon();
}

export type ToolId = "budget" | "surprise" | "stats" | "wishlist" | "add" | "rescan";
export const TOOL_IDS: ToolId[] = ["budget", "surprise", "stats", "wishlist", "add", "rescan"];
export const TOOL_NAMES: Record<ToolId, string> = {
  budget: tr("عندي ساعتين؟", "Got two hours?"),
  surprise: tr("فاجئني", "Surprise me"),
  stats: tr("الإحصائيات", "Stats"),
  wishlist: tr("قائمة الرغبات", "Wishlist"),
  add: tr("أضف لعبة", "Add game"),
  rescan: tr("افحص الجهاز", "Rescan"),
};

/** ثيمات بستايل كامل (الأسماء خاصة فينا؛ `id` ثابت عشان اختيار الناس ما يضيع) (الألوان والخطوط والحواف والخلفية في themes.css). `preview`: ألوان المعاينة. */
export const THEMES = [
  { id: "default", name: "M Launcher", note: tr("الشكل الأساسي العصري", "Modern default look"), preview: ["#090b10", "#a855f7", "#ec4899"] },
  { id: "midnight", name: tr("ليلي فاخر", "Midnight Nitro"), note: tr("بنفسجي عميق وتدرج ناعم", "Deep violet with smooth aura"), preview: ["#0b0916", "#8b5cf6", "#ec4899"] },
  { id: "oled", name: tr("OLED أسود", "Pure OLED"), note: tr("أسود حقيقي وتباين حاد", "True black & crisp contrast"), preview: ["#000000", "#38bdf8", "#6366f1"] },
  { id: "cyberpunk", name: tr("مدينة النيون", "Neon District"), note: tr("نيون أصفر وسماوي، حواف مقصوصة", "Yellow and cyan neon, cut corners"), preview: ["#07070b", "#fcee0a", "#00f0ff"] },
  { id: "clair", name: tr("الضوء والظل", "Gilded Shadow"), note: tr("ذهبي وعاجي، خط كلاسيكي", "Gold and ivory, classic type"), preview: ["#0c0a08", "#c9a24a", "#8a2c2c"] },
  { id: "horror", name: tr("الليل الأحمر", "Crimson Night"), note: tr("أحمر غامق وضباب هادي", "Dark red and soft fog"), preview: ["#070505", "#d91e2a", "#5c0a0e"] },
  { id: "synthwave", name: tr("غروب الثمانينات", "Retro Sunset"), note: tr("وردي وسماوي نيون", "80s pink and cyan neon"), preview: ["#0d0221", "#ff2a6d", "#05d9e8"] },
];

export function applyTheme(id: string) {
  const known = THEMES.some((t) => t.id === id) ? id : "default";
  if (known === "default") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = known;
  syncNativeIcon();
}

let lastNativeIconKey = "";
let iconSyncQueued = false;
function syncNativeIcon() {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window) || iconSyncQueued) return;
  iconSyncQueued = true;
  queueMicrotask(() => {
    iconSyncQueued = false;
    const theme = document.documentElement.dataset.theme ?? "default";
    const accent = document.documentElement.dataset.accent ?? "default";
    const key = `${theme}:${accent}`;
    if (key === lastNativeIconKey) return;
    lastNativeIconKey = key;
    void invoke("set_app_icon", { theme, accent }).catch(() => {});
  });
}

export const themePreview = (colors: string[]) => `linear-gradient(135deg, ${colors[0]} 0 40%, ${colors[1]} 40% 70%, ${colors[2]} 70%)`;

const THEME_ICONS: Record<string, string> = {
  midnight: "/icons/theme-midnight.png",
  oled: "/icons/theme-oled.png",
  cyberpunk: "/icons/theme-cyberpunk.png",
  clair: "/icons/theme-clair.png",
  horror: "/icons/theme-horror.png",
  synthwave: "/icons/theme-synthwave.png",
};

const ACCENT_ICONS: Record<string, string> = {
  emerald: "/icons/accent-emerald.png",
  ember: "/icons/accent-ember.png",
  violet: "/icons/accent-violet.png",
};

/** مسار أيقونة التطبيق داخل الواجهة حسب الثيم الحالي (أو لون الثيم الأساسي). */
export function appIconFor(theme: string, accent: string): string {
  if (theme !== "default" && THEME_ICONS[theme]) return THEME_ICONS[theme];
  if (accent !== "default" && ACCENT_ICONS[accent]) return ACCENT_ICONS[accent];
  return "/app-icon.png";
}

/** برامج من مكتبة Steam تشتغل طول الوقت (مو ألعاب): ما تطلع في «كمّل لعبها» ولا «الأكثر لعباً». لازم يطابق ALWAYS_ON في measure.rs. */
export const ALWAYS_ON = ["steam:431960", "steam:250820"]; // Wallpaper Engine, SteamVR
