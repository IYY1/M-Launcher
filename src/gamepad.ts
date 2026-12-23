// يد التحكم (Xbox أو PlayStation أو GameSir): تتنقل وتشغّل بدون كيبورد ولا ماوس.
// تقرا اليد كل إطار (Gamepad API) لما نافذة البرنامج قدامك، وتحوّل الأزرار لنفس حركات الكيبورد:
//   العصا أو الأسهم ← تتنقل (لعبة لعبة، والمسك يكرر بهدوء)   A/✕ ← اختيار   B/○ ← رجوع
//   X/□ ← العب   Y/△ ← بحث   LB/RB أو L1/R1 ← الصفحات   ☰ ← الإعدادات   ⧉ ← «عندي ساعتين؟»
// داخل النوافذ (الإعدادات وغيرها) الأسهم تمشي بين أزرارها.

import { navMove, type Dir } from "./keyboardNav";

export type Glyphs = "xbox" | "ps";
const GLYPH_KEY = "mesh-pad-glyphs";

/** شكل الأزرار: اللي اخترته، أو حسب اليد (Sony = بلايستيشن). */
export function glyphPreference(): Glyphs | "auto" {
  try {
    const v = localStorage.getItem(GLYPH_KEY);
    return v === "xbox" || v === "ps" ? v : "auto";
  } catch {
    return "auto";
  }
}

export function setGlyphPreference(v: Glyphs | "auto") {
  try {
    if (v === "auto") localStorage.removeItem(GLYPH_KEY);
    else localStorage.setItem(GLYPH_KEY, v);
  } catch {
    /* ما يهم */
  }
  window.dispatchEvent(new CustomEvent("mesh-pad", { detail: { glyphs: v } }));
}

// أزرار الخريطة القياسية (standard mapping)
const A = 0, B = 1, X = 2, Y = 3, LB = 4, RB = 5, VIEW = 8, MENU = 9, UP = 12, DOWN = 13, LEFT = 14, RIGHT = 15;
const FIRST_REPEAT = 320;
const REPEAT = 115;
const DEAD = 0.5;

function key(name: string) {
  const target = document.activeElement ?? document.body;
  target.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true }));
}

/** داخل نافذة مفتوحة: الأسهم تمشي بين الأزرار والخانات اللي فيها. */
function moveInDialog(dialog: Element, forward: boolean) {
  const items = [...dialog.querySelectorAll<HTMLElement>("button:not([disabled]), input:not([disabled]), select, textarea, [tabindex]:not([tabindex='-1'])")].filter(
    (el) => el.getBoundingClientRect().width > 0,
  );
  if (items.length === 0) return;
  const i = items.indexOf(document.activeElement as HTMLElement);
  const next = items[(i + (forward ? 1 : -1) + items.length) % items.length];
  next.focus();
  next.scrollIntoView({ block: "nearest" });
}

function click(selector: string) {
  document.querySelector<HTMLElement>(selector)?.click();
}

function press(button: number) {
  const dialog = document.querySelector(".dialog");
  const wrapped = document.querySelector(".wr");
  if (button === A) {
    const el = document.activeElement as HTMLElement | null;
    if (el && el !== document.body) el.click();
    else navMove("down");
    return;
  }
  if (button === B) {
    key("Escape");
    // نوافذ تسكر بالضغط برا (مثل اختيار الحساب): نضغط الخلفية
    requestAnimationFrame(() => {
      const overlay = document.querySelector<HTMLElement>(".overlay");
      if (overlay && document.querySelector(".dialog") === dialog && dialog) overlay.click();
    });
    return;
  }
  if (dialog || wrapped) {
    // «سنتك في الألعاب»: يمين ويسار بين الشرائح (الأسهم تمشي من handle تحت)
    return;
  }
  const focused = document.activeElement as HTMLElement | null;
  if (button === X) {
    // على لعبة في الرئيسية: تشغيل (مثل الضغطتين). في صفحة اللعبة: زر «العب».
    if (focused?.matches(".nh-tile")) focused.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
    else if (document.querySelector(".gp-play")) click(".gp-play");
    else click(".nh-play");
    return;
  }
  if (button === Y) {
    const search = document.querySelector<HTMLInputElement>(".search input");
    search?.focus();
    search?.select();
    return;
  }
  if (button === LB || button === RB) {
    window.dispatchEvent(new CustomEvent("mesh-page", { detail: button === RB ? 1 : -1 }));
    return;
  }
  if (button === MENU) {
    click('.topbar [aria-label="الإعدادات"], .topbar [aria-label="Settings"]');
    return;
  }
  if (button === VIEW) {
    click(".topbar .btn.glow");
  }
}

function direction(dir: Dir) {
  const dialog = document.querySelector(".dialog");
  if (dialog) {
    moveInDialog(dialog, dir === "down" || dir === (document.dir === "rtl" ? "left" : "right"));
    return;
  }
  if (document.querySelector(".wr")) {
    key(dir === "left" ? "ArrowLeft" : dir === "right" ? "ArrowRight" : dir === "up" ? "ArrowUp" : "ArrowDown");
    return;
  }
  navMove(dir);
}

/** يبدأ يقرا يد التحكم. يرجع دالة توقفه. */
export function installGamepad(): () => void {
  let frame = 0;
  let prev: boolean[] = [];
  let held: Dir | null = null;
  let nextRepeat = 0;
  let lastInput = 0;
  let active = false;

  const setActive = (on: boolean, glyphs?: Glyphs) => {
    if (on === active && !glyphs) return;
    active = on;
    document.documentElement.classList.toggle("pad-mode", on);
    window.dispatchEvent(new CustomEvent("mesh-pad", { detail: { active: on, glyphs } }));
  };

  // نقرا اليد 60 مرة بالثانية بمؤقت عادي، مو requestAnimationFrame: هذاك يخلي الصفحة ترسم نفسها
  // مع كل تحديث للشاشة (240 مرة بالثانية على شاشة 240 هرتز) حتى وهي واقفة. وبس لما فيه يد موصولة.
  const POLL_MS = 16;
  const loop = () => {
    const pad = [...(navigator.getGamepads?.() ?? [])].find((p) => p && p.connected);
    if (!pad) {
      frame = 0; // ما فيه يد: نوقف لين توصل وحدة (gamepadconnected)
      return;
    }
    frame = window.setTimeout(loop, POLL_MS);
    if (document.hidden || !document.hasFocus()) return;
    const now = performance.now();
    const down = pad.buttons.map((b) => b.pressed);
    const ax = pad.axes[0] ?? 0;
    const ay = pad.axes[1] ?? 0;
    // الاتجاه: الأسهم أو العصا اليسار
    const dir: Dir | null = down[UP] || ay < -DEAD ? "up" : down[DOWN] || ay > DEAD ? "down" : down[LEFT] || ax < -DEAD ? "left" : down[RIGHT] || ax > DEAD ? "right" : null;
    const any = dir !== null || down.some((d, i) => d && !prev[i]);
    if (any) {
      lastInput = now;
      const sony = /054c|sony|dualsense|dualshock|wireless controller/i.test(pad.id);
      if (!active) setActive(true, sony ? "ps" : "xbox");
    }
    if (dir) {
      if (dir !== held) {
        held = dir;
        nextRepeat = now + FIRST_REPEAT;
        direction(dir);
      } else if (now >= nextRepeat) {
        nextRepeat = now + REPEAT;
        direction(dir);
      }
    } else held = null;
    for (const b of [A, B, X, Y, LB, RB, VIEW, MENU]) {
      if (down[b] && !prev[b]) press(b);
    }
    prev = down;
  };

  const start = () => {
    if (!frame) frame = window.setTimeout(loop, POLL_MS);
  };
  const onConnect = (e: GamepadEvent) => {
    const sony = /054c|sony|dualsense|dualshock|wireless controller/i.test(e.gamepad.id);
    setActive(true, sony ? "ps" : "xbox");
    start();
  };
  // الماوس رجع: نخفي أزرار اليد بعد شوي
  const onMouse = () => {
    if (active && performance.now() - lastInput > 1500) setActive(false);
  };
  window.addEventListener("gamepadconnected", onConnect);
  window.addEventListener("mousemove", onMouse, { passive: true });
  // يد موصولة من قبل (ويندوز يعطيها بعد أول ضغطة)
  start();
  return () => {
    clearTimeout(frame);
    frame = 0;
    window.removeEventListener("gamepadconnected", onConnect);
    window.removeEventListener("mousemove", onMouse);
    document.documentElement.classList.remove("pad-mode");
  };
}
