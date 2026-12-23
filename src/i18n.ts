// لغة الواجهة: الإنجليزي (الأساسي أول ما تثبّت) أو العربي.
// كل نص يمر من `tr("عربي", "English")`. تغيير اللغة يعيد تحميل الصفحة، فما نحتاج نتابع اللغة في React.

export type Lang = "ar" | "en";

const KEY = "mesh-lang";

function stored(): Lang {
  try {
    return localStorage.getItem(KEY) === "ar" ? "ar" : "en";
  } catch {
    return "en";
  }
}

export const lang: Lang = stored();

/** النص باللغة المختارة. */
export function tr<T>(ar: T, en: T): T {
  return lang === "en" ? en : ar;
}

/** اتجاه الصفحة ولغتها حسب اللغة المختارة. */
export function applyDirection() {
  document.documentElement.lang = lang;
  document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
}

/** يحفظ اللغة ويعيد تحميل الواجهة. */
export function saveLang(next: Lang) {
  try {
    localStorage.setItem(KEY, next);
  } catch {
    // بدون تخزين: اللغة ترجع للإنجليزي بعد إعادة التحميل.
  }
  window.location.reload();
}
