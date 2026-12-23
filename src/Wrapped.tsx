// «سنتك في الألعاب»: شرائح تتبدّل بحركة (مثل Spotify Wrapped): كم لعبت، أكثر الألعاب، أكثر شهر،
// أطول جلسة، والفريمات. آخر شريحة ملخص تصوّره وترسله.
// الأرقام من البرنامج: تبدأ من يوم ما بدأ يسجّل، والشريحة الأولى تقول هالشي لو ما بدأ من أول السنة.

import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import * as api from "./api";
import { lang, tr } from "./i18n";
import { Poster } from "./NewHome";
import type { Game, Recap } from "./types";
import "./Wrapped.css";

const SLIDE_MS = 6500;
const MONTHS_AR = ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
const MONTHS_EN = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

function mock(year: number): Recap {
  return {
    year,
    trackingSince: `${year}-01-03`,
    totalSecs: 412 * 3600,
    daysPlayed: 187,
    gamesPlayed: 23,
    top: [
      { id: "steam:2767030", name: "Marvel Rivals", secs: 160 * 3600 },
      { id: "steam:1903340", name: "Clair Obscur: Expedition 33", secs: 72 * 3600 },
      { id: "epic:hades", name: "Hades", secs: 41 * 3600 },
      { id: "steam:620", name: "Portal 2", secs: 18 * 3600 },
      { id: "steam:504230", name: "Celeste", secs: 11 * 3600 },
    ],
    months: [28, 31, 64, 40, 22, 18, 35, 30, 26, 44, 52, 22].map((h) => h * 3600),
    busiestDay: [`${year}-03-14`, 9.5 * 3600],
    longest: { id: "steam:1903340", name: "Clair Obscur: Expedition 33", secs: 6.2 * 3600, day: `${year}-04-26` },
    fpsAvg: 138,
    fpsSessions: 41,
    bestFps: ["Hades", 240],
    allTimeMinutes: 2310 * 60,
    library: [
      ["steam:2767030", "Marvel Rivals", "steam", 1739],
      ["steam:3241660", "R.E.P.O.", "steam", 175],
      ["steam:381210", "Dead by Daylight", "steam", 111],
      ["steam:1623730", "Palworld", "steam", 71],
      ["epic:hades", "Hades", "epic", 41],
      ...Array.from({ length: 18 }, (_, i) => [`steam:${i}`, `Game ${i}`, "steam", 10 - (i % 9)] as [string, string, string, number]),
    ].map(([id, name, platform, h]) => ({ id: id as string, name: name as string, platform: platform as string, minutes: (h as number) * 60, lastPlayed: Date.now() / 1000 })),
  };
}

const hours = (secs: number) => Math.round(secs / 3600);

function hoursText(secs: number): string {
  const h = secs / 3600;
  if (h < 1) return tr(`${Math.round(secs / 60)} دقيقة`, `${Math.round(secs / 60)} minutes`);
  const r = h < 10 ? Math.round(h * 10) / 10 : Math.round(h);
  if (r === 1) return tr("ساعة", "1 hour");
  if (r === 2) return tr("ساعتين", "2 hours");
  if (r >= 3 && r <= 10 && Number.isInteger(r)) return tr(`${r} ساعات`, `${r} hours`);
  return tr(`${r} ساعة`, `${r} hours`);
}

function dayText(day: string): string {
  const d = new Date(`${day}T12:00:00`);
  return d.toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "long" });
}

/** رقم يعدّ من صفر لين يوصل (لما تطلع الشريحة). */
function CountUp({ to, run, decimals = 0 }: { to: number; run: boolean; decimals?: number }) {
  const [value, setValue] = useState(run ? 0 : to);
  useEffect(() => {
    if (!run) return;
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) {
      setValue(to);
      return;
    }
    let raf = 0;
    const start = performance.now();
    const tick = (now: number) => {
      const t = Math.min(1, (now - start) / 1300);
      setValue(to * (1 - Math.pow(1 - t, 3)));
      if (t < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [to, run]);
  return <>{value.toLocaleString("en-US", { maximumFractionDigits: decimals, minimumFractionDigits: decimals })}</>;
}

interface Props {
  games: Game[];
  onClose: () => void;
}

export default function Wrapped({ games, onClose }: Props) {
  const year = new Date().getFullYear();
  const [recap, setRecap] = useState<Recap | null>(api.inApp ? null : mock(year));
  const [index, setIndex] = useState(0);
  const [paused, setPaused] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const byId = useMemo(() => new Map(games.map((g) => [g.id, g])), [games]);
  const months = lang === "ar" ? MONTHS_AR : MONTHS_EN;
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (api.inApp) api.yearRecap(year).then(setRecap, (e) => setError(String(e)));
    root.current?.focus();
  }, [year]);

  // الشرائح اللي عندها بيانات بس
  const slides = useMemo(() => {
    if (!recap) return [];
    const list = ["intro", "total"];
    if (recap.library.length > 0) list.push("library");
    if (recap.top.length > 0) list.push("top");
    if (recap.months.filter((m) => m > 0).length >= 2) list.push("months");
    if (recap.busiestDay || recap.longest) list.push("days");
    if (recap.fpsAvg != null) list.push("fps");
    list.push("outro");
    return list;
  }, [recap]);
  const last = slides.length - 1;

  const go = useCallback((to: number) => setIndex(Math.max(0, Math.min(last, to))), [last]);

  useEffect(() => {
    if (paused || index >= last || !recap) return;
    const t = setTimeout(() => go(index + 1), SLIDE_MS);
    return () => clearTimeout(t);
  }, [index, paused, last, go, recap]);

  const next = lang === "ar" ? "ArrowLeft" : "ArrowRight";
  const prev = lang === "ar" ? "ArrowRight" : "ArrowLeft";

  if (error) {
    return (
      <div className="wr" role="dialog" aria-modal="true">
        <div className="wr-slide wr-s-intro on">
          <p className="wr-small">{error}</p>
          <button type="button" className="btn" onClick={onClose}>
            {tr("سكّر", "Close")}
          </button>
        </div>
      </div>
    );
  }

  const topMonth = recap ? recap.months.indexOf(Math.max(...recap.months)) : 0;
  const maxMonth = recap ? Math.max(1, ...recap.months) : 1;
  const partYear = recap?.trackingSince && !recap.trackingSince.endsWith("-01-01") && recap.trackingSince > `${year}-01-07`;

  const slide = (name: string, body: React.ReactNode) => {
    const i = slides.indexOf(name);
    return (
      <section key={name} className={`wr-slide wr-s-${name}${i === index ? " on" : ""}${i < index ? " past" : ""}`} aria-hidden={i !== index}>
        {body}
      </section>
    );
  };
  const on = (name: string) => slides[index] === name;

  return (
    <div
      className="wr"
      role="dialog"
      aria-modal="true"
      aria-label={tr(`سنتك في الألعاب ${year}`, `Your ${year} in games`)}
      tabIndex={-1}
      ref={root}
      onKeyDown={(e) => {
        if (e.key === "Escape") onClose();
        else if (e.key === next || e.key === " ") go(index + 1);
        else if (e.key === prev) go(index - 1);
      }}
      onMouseDown={() => setPaused(true)}
      onMouseUp={() => setPaused(false)}
    >
      <div className="wr-bars" aria-hidden="true">
        {slides.map((s, i) => (
          <span key={s} className={i < index ? "done" : i === index ? (paused ? "now paused" : "now") : ""}>
            <i style={i === index ? ({ animationDuration: `${SLIDE_MS}ms` } as CSSProperties) : undefined} />
          </span>
        ))}
      </div>
      <button type="button" className="wr-close" aria-label={tr("سكّر", "Close")} onClick={onClose}>
        ×
      </button>
      {/* نص الشاشة الأيمن يرجع والأيسر يكمّل (بالعربي)، والعكس بالإنجليزي */}
      <button type="button" className="wr-tap prev" aria-label={tr("الشريحة اللي قبل", "Previous slide")} onClick={() => go(index - 1)} />
      <button type="button" className="wr-tap next" aria-label={tr("الشريحة الجاية", "Next slide")} onClick={() => go(index + 1)} />

      {!recap ? (
        <div className="wr-slide wr-s-intro on">
          <p className="wr-small">{tr("أجمع سنتك…", "Gathering your year…")}</p>
        </div>
      ) : (
        <>
          {slide(
            "intro",
            <>
              <p className="wr-kicker">M Launcher</p>
              <h1 className="wr-huge">
                {tr("سنتك في الألعاب", "Your year in games")}
                <span className="wr-year">{year}</span>
              </h1>
              {partYear && recap.trackingSince && (
                <p className="wr-small">{tr(`من يوم ما بدأ البرنامج يسجّل (${dayText(recap.trackingSince)})`, `Since the launcher started tracking (${dayText(recap.trackingSince)})`)}</p>
              )}
            </>,
          )}
          {slide(
            "total",
            <>
              <p className="wr-kicker">{tr("هالسنة لعبت", "This year you played")}</p>
              <p className="wr-number">
                <CountUp to={hours(recap.totalSecs)} run={on("total")} />
                <small>{tr("ساعة", "hours")}</small>
              </p>
              <p className="wr-line">
                {tr(`في ${recap.daysPlayed} يوم، و${recap.gamesPlayed} لعبة مختلفة.`, `Across ${recap.daysPlayed} days and ${recap.gamesPlayed} different games.`)}
              </p>
              {recap.totalSecs >= 3600 && (
                <p className="wr-small">
                  {tr(`يعني تقريباً ${Math.max(1, Math.round(recap.totalSecs / 86400))} يوم كامل بدون نوم.`, `That's about ${Math.max(1, Math.round(recap.totalSecs / 86400))} full days without sleep.`)}
                </p>
              )}
            </>,
          )}
          {recap.library.length > 0 &&
            slide(
              "library",
              <>
                <p className="wr-kicker">{tr("هالسنة رجعت لـ", "This year you went back to")}</p>
                <p className="wr-number">
                  <CountUp to={recap.library.length} run={on("library")} />
                  <small>{tr("لعبة", "games")}</small>
                </p>
                <p className="wr-line">
                  {(() => {
                    const steam = recap.library.filter((g) => g.platform === "steam").length;
                    const other = recap.library.length - steam;
                    return other > 0
                      ? tr(`${steam} في Steam، و${other} في Epic وغيره`, `${steam} on Steam, ${other} on Epic and others`)
                      : tr(`كلها في Steam`, `All on Steam`);
                  })()}
                </p>
                <div className="wr-shelf">
                  {recap.library.slice(0, 5).map((g, i) => (
                    <div key={g.id} className="wr-shelf-item" style={{ animationDelay: `${0.4 + i * 0.12}s` }}>
                      <div className="wr-shelf-poster">{byId.get(g.id) ? <Poster game={byId.get(g.id)!} /> : <span dir="auto">{g.name}</span>}</div>
                      <b dir="auto">{g.name}</b>
                      <small>{tr(`${Math.round(g.minutes / 60).toLocaleString("en-US")} ساعة`, `${Math.round(g.minutes / 60).toLocaleString("en-US")} h`)}</small>
                    </div>
                  ))}
                </div>
                <p className="wr-small">
                  {tr(
                    "الساعات هنا كل وقتك في اللعبة من أول ما لعبتها: Steam يحفظ المجموع بس. من الحين البرنامج يحفظ Steam شهر بشهر، فالسنة الجاية بتكون الأرقام للسنة بالضبط.",
                    "These hours are all your time in each game since you started: Steam only keeps the total. From now on the launcher records Steam month by month, so next year's numbers will be for the year exactly.",
                  )}
                </p>
              </>,
            )}
          {recap.top.length > 0 &&
            slide(
              "top",
              <>
                <p className="wr-kicker">{tr("لعبة سنتك", "Your game of the year")}</p>
                <div className="wr-top">
                  <div className="wr-poster">{byId.get(recap.top[0].id) ? <Poster game={byId.get(recap.top[0].id)!} /> : <span dir="auto">{recap.top[0].name}</span>}</div>
                  <div>
                    <h2 className="wr-title" dir="auto">
                      {recap.top[0].name}
                    </h2>
                    <p className="wr-line">{hoursText(recap.top[0].secs)}</p>
                    {recap.totalSecs > 0 && <p className="wr-small">{tr(`${Math.round((recap.top[0].secs / recap.totalSecs) * 100)}% من وقت لعبك`, `${Math.round((recap.top[0].secs / recap.totalSecs) * 100)}% of your play time`)}</p>}
                  </div>
                </div>
                {recap.top.length > 1 && (
                  <ol className="wr-list" start={2}>
                    {recap.top.slice(1).map((g, i) => (
                      <li key={g.id} style={{ animationDelay: `${0.5 + i * 0.15}s` }}>
                        <bdi>{g.name}</bdi>
                        <span>{hoursText(g.secs)}</span>
                      </li>
                    ))}
                  </ol>
                )}
              </>,
            )}
          {slides.includes("months") &&
            slide(
              "months",
              <>
                <p className="wr-kicker">{tr("أكثر شهر لعبت فيه", "Your biggest month")}</p>
                <h2 className="wr-title">{months[topMonth]}</h2>
                <p className="wr-line">{hoursText(recap.months[topMonth])}</p>
                <div className="wr-months" aria-hidden="true">
                  {recap.months.map((m, i) => (
                    <span key={i} className={i === topMonth ? "top" : ""}>
                      <i style={{ height: `${Math.max(3, (m / maxMonth) * 100)}%`, animationDelay: `${i * 0.05}s` }} />
                      <small>{lang === "ar" ? months[i] : months[i].slice(0, 3)}</small>
                    </span>
                  ))}
                </div>
              </>,
            )}
          {slides.includes("days") &&
            slide(
              "days",
              <>
                {recap.longest && (
                  <div className="wr-pair">
                    <p className="wr-kicker">{tr("أطول جلسة", "Longest session")}</p>
                    <p className="wr-number small">{hoursText(recap.longest.secs)}</p>
                    <p className="wr-line">
                      <bdi>{recap.longest.name}</bdi> · {dayText(recap.longest.day)}
                    </p>
                  </div>
                )}
                {recap.busiestDay && (
                  <div className="wr-pair">
                    <p className="wr-kicker">{tr("أكثر يوم لعبت فيه", "Your biggest day")}</p>
                    <p className="wr-number small">{hoursText(recap.busiestDay[1])}</p>
                    <p className="wr-line">{dayText(recap.busiestDay[0])}</p>
                  </div>
                )}
              </>,
            )}
          {recap.fpsAvg != null &&
            slide(
              "fps",
              <>
                <p className="wr-kicker">{tr("متوسط فريماتك", "Your average frame rate")}</p>
                <p className="wr-number">
                  <CountUp to={Math.round(recap.fpsAvg)} run={on("fps")} />
                  <small>{tr("فريم", "fps")}</small>
                </p>
                <p className="wr-line">{tr(`من ${recap.fpsSessions} جلسة انقاست.`, `From ${recap.fpsSessions} measured sessions.`)}</p>
                {recap.bestFps && (
                  <p className="wr-small">
                    {tr("أنعم لعبة:", "Smoothest game:")} <bdi>{recap.bestFps[0]}</bdi> ({Math.round(recap.bestFps[1])} {tr("فريم", "fps")})
                  </p>
                )}
              </>,
            )}
          {slide(
            "outro",
            <div className="wr-card">
              <p className="wr-kicker">
                {tr("سنتك في الألعاب", "Your year in games")} {year}
              </p>
              <div className="wr-card-grid">
                <div>
                  <b>{hours(recap.totalSecs).toLocaleString("en-US")}</b>
                  <small>{tr("ساعة لعب", "hours played")}</small>
                </div>
                <div>
                  <b>{recap.daysPlayed}</b>
                  <small>{tr("يوم لعبت فيه", "days played")}</small>
                </div>
                <div>
                  <b>{Math.max(recap.gamesPlayed, recap.library.length)}</b>
                  <small>{tr("لعبة لعبتها", "games played")}</small>
                </div>
                {recap.fpsAvg != null && (
                  <div>
                    <b>{Math.round(recap.fpsAvg)}</b>
                    <small>{tr("فريم بالمتوسط", "fps average")}</small>
                  </div>
                )}
              </div>
              {recap.top.length > 0 && (
                <ol className="wr-card-top">
                  {recap.top.slice(0, 3).map((g) => (
                    <li key={g.id}>
                      <bdi>{g.name}</bdi>
                      <span>{hoursText(g.secs)}</span>
                    </li>
                  ))}
                </ol>
              )}
              <p className="wr-small">
                {tr(`وكل وقت لعبك في مكتبتك من أول ما بدأت: ${Math.round(recap.allTimeMinutes / 60).toLocaleString("en-US")} ساعة.`, `And all your play time across your library, ever: ${Math.round(recap.allTimeMinutes / 60).toLocaleString("en-US")} hours.`)}
              </p>
              <p className="wr-hint">{tr("صوّرها (Win+Shift+S) وأرسلها لربعك.", "Screenshot it (Win+Shift+S) and send it to your friends.")}</p>
              <button type="button" className="btn" onClick={() => go(0)}>
                {tr("من البداية", "Replay")}
              </button>
            </div>,
          )}
        </>
      )}
    </div>
  );
}
