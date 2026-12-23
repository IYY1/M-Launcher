// شاشات الترحيب: أول مرة بس ينفتح البرنامج على جهاز جديد (العلامة في welcome.rs).
// خمس خطوات قصيرة، وكلها تنتخطى. تشتغل بالماوس والكيبورد ويد التحكم (لأنها .dialog).

import { useEffect, useRef, useState } from "react";
import * as api from "./api";
import { glyphPreference, setGlyphPreference } from "./gamepad";
import { lang, tr } from "./i18n";
import Icon from "./Icon";
import type { Game } from "./types";

const STEP_KEY = "mesh-welcome-step";
const STEPS = 5;

interface Props {
  games: Game[];
  scanning: boolean;
  autostart: boolean;
  setAutostart: (on: boolean) => void;
  switchLang: (next: "ar" | "en") => void;
  onDone: () => void;
}

function savedStep(): number {
  try {
    const n = Number(sessionStorage.getItem(STEP_KEY));
    return Number.isInteger(n) && n >= 0 && n < STEPS ? n : 0;
  } catch {
    return 0;
  }
}

export default function Welcome({ games, scanning, autostart, setAutostart, switchLang, onDone }: Props) {
  // الخطوة تنحفظ: تغيير اللغة يعيد تحميل الواجهة، فنرجع لنفس الخطوة.
  const [step, setStep] = useState(savedStep);
  const [glyphs, setGlyphs] = useState(glyphPreference());
  const [steamAsked, setSteamAsked] = useState(false);
  const next = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    try {
      sessionStorage.setItem(STEP_KEY, String(step));
    } catch {
      // بدون تخزين: لو غيّر اللغة يرجع لأول خطوة، عادي.
    }
    next.current?.focus();
  }, [step]);

  const finish = () => {
    try {
      sessionStorage.removeItem(STEP_KEY);
    } catch {
      // ما فيه شي نمسحه
    }
    api.welcomeDone().catch(() => {});
    onDone();
  };

  const steam = games.filter((g) => g.platform === "steam").length;
  const epic = games.filter((g) => g.platform === "epic").length;
  const other = games.length - steam - epic;
  const installed = games.filter((g) => g.installed).length;

  const body = [
    // 1) أهلاً + اللغة
    <>
      <img className="wc-logo" src="/app-icon.png" alt="" />
      <h2>{tr("أهلاً في M Launcher", "Welcome to M Launcher")}</h2>
      <p className="dialog-text">
        {tr(
          "كل ألعابك من Steam و Epic في مكان واحد: تشغّلها من هنا، وتعرف كم تاخذ كل لعبة، وتلقى تخفيضات تناسب ذوقك، وتشوف كم لعبت.",
          "All your Steam and Epic games in one place: launch them here, see how long each one takes, find deals that match your taste, and see how much you played.",
        )}
      </p>
      <div className="lang-cards wc-langs">
        <button type="button" className={lang === "en" ? "lang-card active" : "lang-card"} onClick={() => switchLang("en")} dir="ltr">
          <span className="lang-glyph">Aa</span>
          <span>
            <strong>English</strong>
          </span>
        </button>
        <button type="button" className={lang === "ar" ? "lang-card active" : "lang-card"} onClick={() => switchLang("ar")} dir="rtl">
          <span className="lang-glyph">ع</span>
          <span>
            <strong>العربية</strong>
          </span>
        </button>
      </div>
    </>,

    // 2) ألعابك
    <>
      <span className="wc-icon">
        <Icon name="library" />
      </span>
      <h2>{tr("ألعابك", "Your games")}</h2>
      {games.length === 0 ? (
        <p className="dialog-text">
          {scanning
            ? tr("أدوّر على ألعابك في الجهاز…", "Looking for your games…")
            : tr(
                "ما لقيت ألعاب. تأكد إن Steam أو Epic Games مثبّت وداخل فيه حسابك، أو أضف أي لعبة بيدك من زر «أضف لعبة» فوق.",
                "No games found. Make sure Steam or the Epic Games Launcher is installed and signed in, or add any game yourself with «Add game» at the top.",
              )}
        </p>
      ) : (
        <>
          <div className="wc-stats">
            <span>
              <b>{games.length}</b>
              {tr("لعبة", "games")}
            </span>
            <span>
              <b>{installed}</b>
              {tr("مثبّتة", "installed")}
            </span>
          </div>
          <p className="dialog-text">
            {tr(`Steam: ${steam} · Epic: ${epic}`, `Steam: ${steam} · Epic: ${epic}`)}
            {other > 0 && tr(` · غيرها: ${other}`, ` · Other: ${other}`)}
          </p>
        </>
      )}
      <p className="dialog-text wc-note">
        {tr(
          "مدة كل لعبة تطلع شوي شوي بالخلفية. وأي لعبة تنزّلها بعدين تطلع هنا لحالها.",
          "Game lengths fill in bit by bit in the background. Any game you install later shows up here by itself.",
        )}
      </p>
    </>,

    // 3) يشتغل مع ويندوز + يد التحكم
    <>
      <span className="wc-icon">
        <Icon name="settings" />
      </span>
      <h2>{tr("خلّه على كيفك", "Make it yours")}</h2>
      <label className="setting-row wc-row">
        <span>
          <strong>{tr("يشتغل مع ويندوز", "Start with Windows")}</strong>
          <small>
            {tr(
              "يفتح مخفي جنب الساعة، ويحسب وقت لعبك لحاله حتى لو شغّلت اللعبة من Steam. ما يثقل الجهاز.",
              "Starts hidden next to the clock and tracks your play time even when you launch from Steam. It stays light.",
            )}
          </small>
        </span>
        <input type="checkbox" className="switch" checked={autostart} disabled={!api.inApp} onChange={(e) => setAutostart(e.target.checked)} />
      </label>
      <div className="setting-row wc-row">
        <span>
          <strong>{tr("يد التحكم", "Controller")}</strong>
          <small>{tr("تقدر تستخدم البرنامج كله باليد. اختر شكل الأزرار اللي متعود عليه.", "You can use the whole launcher with a controller. Pick the button style you're used to.")}</small>
        </span>
        <div className="seg" role="tablist">
          {(
            [
              ["auto", tr("تلقائي", "Auto")],
              ["xbox", "Xbox"],
              ["ps", "PlayStation"],
            ] as ["auto" | "xbox" | "ps", string][]
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={glyphs === id}
              className={glyphs === id ? "on" : ""}
              onClick={() => {
                setGlyphs(id);
                setGlyphPreference(id);
              }}
            >
              {label}
            </button>
          ))}
        </div>
      </div>
    </>,

    // 4) قائمة الرغبات (اختياري)
    <>
      <span className="wc-icon">
        <Icon name="heart" />
      </span>
      <h2>{tr("قائمة رغباتك (اختياري)", "Your wishlist (optional)")}</h2>
      <p className="dialog-text">
        {tr(
          "لو دخلت حساب Steam هنا، قائمة رغباتك تجي لحالها، والبرنامج ينبهك لما تنزل لعبة منها لأقل سعر، ويقارن الأسعار بين المتاجر.",
          "Sign in to Steam here and your wishlist comes in by itself. The launcher tells you when a game hits its lowest price and compares stores.",
        )}
      </p>
      <p className="dialog-text wc-note">
        {tr(
          "الباسورد تكتبه في صفحة Steam نفسها، والبرنامج ما يشوفه ولا يحفظه. تقدر تسويها بعدين من «قائمة الرغبات».",
          "You type your password on Steam's own page; the launcher never sees or stores it. You can do this later from «Wishlist».",
        )}
      </p>
      <button
        type="button"
        className="btn"
        disabled={!api.inApp || steamAsked}
        onClick={() => {
          setSteamAsked(true);
          api.steamWebLogin().catch(() => setSteamAsked(false));
        }}
      >
        {steamAsked ? tr("كمّل الدخول في نافذة Steam ✓", "Finish signing in in the Steam window ✓") : tr("دخول Steam", "Sign in to Steam")}
      </button>
    </>,

    // 5) جاهز
    <>
      <span className="wc-icon done">
        <Icon name="check" />
      </span>
      <h2>{tr("جاهز!", "All set!")}</h2>
      <ul className="wc-tips">
        <li>{tr("ضغطتين على أي لعبة مثبّتة تشغّلها.", "Double-click any installed game to play it.")}</li>
        <li>{tr("«عندي ساعتين؟» فوق يقترح لك لعبة تخلصها بالوقت اللي عندك.", "«Got two hours?» at the top suggests a game you can finish in the time you have.")}</li>
        <li>{tr("قفل النافذة يخليه جنب الساعة. والخروج الكامل من أيقونته هناك.", "Closing the window keeps it next to the clock. Quit fully from its icon there.")}</li>
        <li>{tr("كل الخيارات في الإعدادات (الترس فوق).", "Everything else is in Settings (the gear at the top).")}</li>
      </ul>
    </>,
  ][step];

  return (
    <div className="overlay wc-overlay">
      <div className="dialog wide welcome" role="dialog" aria-modal="true" aria-label={tr("أهلاً", "Welcome")}>
        <div className="wc-dots" aria-hidden="true">
          {Array.from({ length: STEPS }, (_, i) => (
            <span key={i} className={i === step ? "on" : i < step ? "seen" : ""} />
          ))}
        </div>
        <div className="wc-body" key={step}>
          {body}
        </div>
        <div className="dialog-actions wc-actions">
          {step < STEPS - 1 && (
            <button type="button" className="link-btn wc-skip" onClick={finish}>
              {tr("تخطّى", "Skip")}
            </button>
          )}
          {step > 0 && (
            <button type="button" className="btn" onClick={() => setStep(step - 1)}>
              {tr("رجوع", "Back")}
            </button>
          )}
          <button ref={next} type="button" className="btn primary" onClick={() => (step < STEPS - 1 ? setStep(step + 1) : finish())}>
            {step === 0 ? tr("يلا نبدأ", "Let's start") : step < STEPS - 1 ? tr("التالي", "Next") : tr("افتح مكتبتي", "Open my library")}
          </button>
        </div>
      </div>
    </div>
  );
}
