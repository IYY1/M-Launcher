import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { mountTrophyOverlay } from "./TrophyOverlay";
import "./themes.css";
import * as api from "./api";
import { applyDirection, lang } from "./i18n";

applyDirection();
// خيار «الشكل القديم» انشال: نمسح اختياره المحفوظ من أيام التجربة.
try {
  localStorage.removeItem("mesh-new-look");
} catch {
  // بدون تخزين: ما فيه شي نمسحه.
}
// البرنامج يتذكر اللغة بعد ما يفتح، عشان الرسائل اللي تطلع من الخلفية تكون بنفس اللغة.
// (مو نافذة الكأس: متصفحها لحاله وما يعرف لغتك، فكان يرجّع لغة الإشعارات عربي)
if (api.inApp && location.hash !== "#trophy") void api.setLanguage(lang).catch(() => {});

// نوقف الحركات والمؤقتات فقط لما النافذة تكون مخفية أو متصغّرة (`document.hidden`).
// أما إذا النافذة ظاهرة قدّامك (على شاشة ثانية أو جنب تطبيق ثاني) تبقى حيّة وتتحرك باستمرار بدون ما تحتاج تضغط عليها.
const setIdle = () => document.documentElement.classList.toggle("mesh-idle", document.hidden);
document.addEventListener("visibilitychange", setIdle);
setIdle();

if (location.hash === "#trophy") {
  // نافذة الكأس فوق اللعبة (نافذة لحالها، شفافة)
  mountTrophyOverlay();
} else {
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );
}

// أخطاء الواجهة نفسها تنكتب في سجل الأخطاء
window.addEventListener("error", (e) => {
  void api.logError("ui", `${e.message} @ ${e.filename?.split("/").pop() ?? ""}:${e.lineno ?? ""}`);
});
window.addEventListener("unhandledrejection", (e) => {
  void api.logError("ui-promise", String(e.reason));
});
