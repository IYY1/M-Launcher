// التنقل بالكيبورد: الأسهم تتحرك بين الألعاب (حسب مكانها على الشاشة، فتشتغل في الشبكة والصفوف
// والعربي والإنجليزي)، Enter يفتح، Esc يرجع، و / يروح للبحث.

/** العناصر اللي الأسهم تتنقل بينها. */
const NAV = ".nh-tile, [data-nav]";

export type Dir = "left" | "right" | "up" | "down";
const KEYS: Record<string, Dir> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };

/** انت تكتب في مربع؟ (الأسهم و / لازم تشتغل عادي فيه) */
function typing(el: Element | null): boolean {
  if (!el) return false;
  const tag = el.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || (el as HTMLElement).isContentEditable;
}

/** أقرب عنصر في الاتجاه: الأقرب في نفس الخط أول، وبعدين الأقرب بشكل عام. دالة صافية (على المستطيلات). */
export function nearest(from: DOMRect, list: DOMRect[], dir: Dir): number {
  const cx = from.left + from.width / 2;
  const cy = from.top + from.height / 2;
  let best = -1;
  let bestScore = Infinity;
  list.forEach((r, i) => {
    const x = r.left + r.width / 2;
    const y = r.top + r.height / 2;
    const dx = x - cx;
    const dy = y - cy;
    const along = dir === "left" ? -dx : dir === "right" ? dx : dir === "up" ? -dy : dy;
    const across = dir === "left" || dir === "right" ? Math.abs(dy) : Math.abs(dx);
    if (along <= 4) return;
    const score = along + across * 2.5;
    if (score < bestScore) {
      bestScore = score;
      best = i;
    }
  });
  return best;
}

// ───── التمرير الناعم: انزلاق واحد مستمر ─────
// كل مجلد يتمرر (الصفحة، والصفوف اللي تتمرر يمين ويسار) له «وجهة». كل إطار يقرب منها شوي (يتباطأ لما يقرب).
// لو جات ضغطة جديدة وهو يتحرك، تتغير الوجهة بس، بدون ما تبدأ حركة جديدة: فما فيه تقطيع ولا قفزات.

const targets = new Map<HTMLElement, { x: number; y: number }>();
let glideFrame = 0;

function scrollParents(el: HTMLElement): { el: HTMLElement; x: boolean; y: boolean }[] {
  const out: { el: HTMLElement; x: boolean; y: boolean }[] = [];
  for (let p = el.parentElement; p; p = p.parentElement) {
    const cs = getComputedStyle(p);
    const y = /(auto|scroll)/.test(cs.overflowY) && p.scrollHeight > p.clientHeight + 1;
    const x = /(auto|scroll)/.test(cs.overflowX) && p.scrollWidth > p.clientWidth + 1;
    if (x || y) out.push({ el: p, x, y });
  }
  return out;
}

function glideStep() {
  glideFrame = 0;
  let moving = false;
  for (const [c, t] of targets) {
    const dx = t.x - c.scrollLeft;
    const dy = t.y - c.scrollTop;
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) {
      c.scrollLeft = t.x;
      c.scrollTop = t.y;
      targets.delete(c);
      continue;
    }
    const beforeX = c.scrollLeft;
    const beforeY = c.scrollTop;
    // 22% من الباقي كل إطار: سريع بالبداية وناعم بالنهاية
    c.scrollLeft = beforeX + dx * 0.22;
    c.scrollTop = beforeY + dy * 0.22;
    // وصل لطرف المجلد (المتصفح وقفه): خلاص
    if (Math.abs(c.scrollLeft - beforeX) < 0.1 && Math.abs(c.scrollTop - beforeY) < 0.1) {
      targets.delete(c);
      continue;
    }
    moving = true;
  }
  if (moving) glideFrame = requestAnimationFrame(glideStep);
}

/** يخلي العنصر ظاهر مع مسافة حوله، بانزلاق ناعم يتغير هدفه بدل ما يبدأ من جديد. */
function glideTo(el: HTMLElement) {
  const r = el.getBoundingClientRect();
  for (const { el: c, x, y } of scrollParents(el)) {
    const cr = c.getBoundingClientRect();
    const t = targets.get(c) ?? { x: c.scrollLeft, y: c.scrollTop };
    // مكان العنصر لما يوصل المجلد لوجهته الحالية
    if (y) {
      const margin = Math.min(110, cr.height / 4);
      const top = r.top - (t.y - c.scrollTop);
      const bottom = top + r.height;
      if (top < cr.top + margin) t.y += top - (cr.top + margin);
      else if (bottom > cr.bottom - margin) t.y += bottom - (cr.bottom - margin);
      t.y = Math.max(0, Math.min(t.y, c.scrollHeight - c.clientHeight));
    }
    if (x) {
      const margin = Math.min(80, cr.width / 6);
      const left = r.left - (t.x - c.scrollLeft);
      const right = left + r.width;
      if (left < cr.left + margin) t.x += left - (cr.left + margin);
      else if (right > cr.right - margin) t.x += right - (cr.right - margin);
    }
    targets.set(c, t);
  }
  if (!glideFrame) glideFrame = requestAnimationFrame(glideStep);
}

/** لو حركت عجلة الماوس أو سحبت: نوقف الانزلاق (ما نعاندك). */
function stopGlide() {
  targets.clear();
  if (glideFrame) cancelAnimationFrame(glideFrame);
  glideFrame = 0;
}

/** يركّب التنقل بالكيبورد. يرجع دالة تشيله.
 * لو مسكت السهم: لعبة وحدة كل 80ms تقريباً (تمر على كل الألعاب بالترتيب بدون قفزات)، والتمرير انزلاق واحد ناعم. */
export function installKeyboardNav(): () => void {
  let lastStep = 0;

  const move = (dir: Dir) => {
    const items: { el: HTMLElement; rect: DOMRect }[] = [];
    for (const el of document.querySelectorAll<HTMLElement>(NAV)) {
      const rect = el.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0 && !el.closest("[aria-hidden='true']")) items.push({ el, rect });
    }
    if (items.length === 0) return;
    const active = document.activeElement;
    const current = items.find((x) => x.el === active);
    if (!current) {
      // أول ضغطة: أول لعبة ظاهرة في الشاشة
      const onScreen = items.find((x) => x.rect.top >= 0 && x.rect.bottom <= window.innerHeight);
      (onScreen ?? items[0]).el.focus({ preventScroll: true });
      glideTo((onScreen ?? items[0]).el);
      return;
    }
    const others = items.filter((x) => x !== current);
    const i = nearest(current.rect, others.map((x) => x.rect), dir);
    if (i < 0) return;
    others[i].el.focus({ preventScroll: true });
    glideTo(others[i].el);
  };

  const onKey = (e: KeyboardEvent) => {
    if (e.ctrlKey || e.altKey || e.metaKey || e.defaultPrevented) return;
    // نافذة مفتوحة (إعدادات، اختيار حساب، «سنتك في الألعاب»): هي تتصرف
    if (document.querySelector(".dialog, .overlay, .wr")) return;
    const active = document.activeElement;
    if (e.key === "/" && !typing(active)) {
      const search = document.querySelector<HTMLInputElement>(".search input");
      if (search) {
        e.preventDefault();
        search.focus();
        search.select();
      }
      return;
    }
    const dir = KEYS[e.key];
    if (!dir || typing(active)) return;
    e.preventDefault();
    const now = performance.now();
    // ماسك السهم: خطوة ثابتة (ما تتراكم الضغطات وتقفز)
    if (e.repeat && now - lastStep < 80) return;
    lastStep = now;
    move(dir);
  };
  window.addEventListener("keydown", onKey);
  window.addEventListener("wheel", stopGlide, { passive: true });
  window.addEventListener("pointerdown", stopGlide, { passive: true });
  return () => {
    window.removeEventListener("keydown", onKey);
    window.removeEventListener("wheel", stopGlide);
    window.removeEventListener("pointerdown", stopGlide);
    stopGlide();
  };
}

/** للتحكم بيد التحكم: نفس حركة الأسهم (keyboardNav يتحكم بالمسافة والتمرير). */
export const navMove = (dir: Dir) => {
  const e = new KeyboardEvent("keydown", { key: Object.keys(KEYS).find((k) => KEYS[k] === dir)!, bubbles: true, cancelable: true });
  window.dispatchEvent(e);
};
