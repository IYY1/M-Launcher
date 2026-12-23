// صفحة الإحصائيات: كل وقت لعبك، آخر أسبوعين، يوم بيوم، الأكثر لعباً، وحسب المتجر.
// المجموع من Steam (كل حساباتك) ومن حساب البرنامج. «يوم بيوم» من البرنامج بس، ويبدأ من يوم ما انضافت الميزة.

import { useEffect, useMemo, useState } from "react";
import * as api from "./api";
import { lang, tr } from "./i18n";
import { Poster } from "./NewHome";
import { PLATFORM_LABEL, type Game, type PlayStats, type TopGame } from "./types";
import { Cup } from "./TrophyOverlay";
import Wrapped from "./Wrapped";
import "./Stats.css";



function hoursLabel(minutes: number): string {
  if (minutes < 60) return tr(`${Math.round(minutes)} د`, `${Math.round(minutes)} min`);
  const h = minutes / 60;
  const text = h >= 100 ? Math.round(h).toLocaleString("en-US") : (Math.round(h * 10) / 10).toString();
  return tr(`${text} س`, `${text} h`);
}

/** اليوم بصيغة YYYY-MM-DD بالتوقيت المحلي. */
function dayKey(date: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${p(date.getMonth() + 1)}-${p(date.getDate())}`;
}

function mockStats(games: Game[]): PlayStats {
  const daily: PlayStats["daily"] = {};
  const today = new Date();
  for (let i = 0; i < 14; i++) {
    const d = new Date(today);
    d.setDate(today.getDate() - i);
    if (i % 4 === 3) continue;
    daily[dayKey(d)] = { [games[i % games.length]?.id ?? "x"]: ((i * 37) % 180) * 60 + 1200 };
  }
  const twoWeeks: Record<string, number> = {};
  games.slice(0, 5).forEach((g, i) => (twoWeeks[g.id] = 600 - i * 110));
  return { daily, twoWeeks };
}

interface Props {
  games: Game[];
  /** كل مكتبتك (عشان «عندك» في الأكثر لعباً). */
  library: Game[];
  /** الأكثر لعباً في Steam الحين. */
  top: TopGame[];
  /** دقايق اللعب الكلية لكل لعبة */
  played: Record<string, number>;
  onOpen: (game: Game) => void;
  onBack: () => void;
}

export default function Stats({ games, library, top, played, onOpen, onBack }: Props) {
  const [wrapped, setWrapped] = useState(false);
  const [stats, setStats] = useState<PlayStats | null>(null);
  const [trophies, setTrophies] = useState<api.TrophyProfile | null>(null);
  useEffect(() => {
    if (!api.inApp) {
      setStats(mockStats(games));
      api.trophyProfile().then(setTrophies, () => {});
      return;
    }
    api.playStats().then(setStats, () => setStats({ daily: {}, twoWeeks: {} }));
    api.trophyProfile().then(setTrophies, () => {});
  }, []);

  const byId = useMemo(() => new Map(games.map((g) => [g.id, g])), [games]);
  const totalMinutes = Object.values(played).reduce((a, b) => a + b, 0);
  const twoWeeksMinutes = stats ? Object.values(stats.twoWeeks).reduce((a, b) => a + b, 0) : 0;
  const playedCount = Object.values(played).filter((m) => m > 0).length;
  const installed = games.filter((g) => g.installed).length;

  const recent = useMemo(
    () =>
      stats
        ? Object.entries(stats.twoWeeks)
            .map(([id, minutes]) => ({ game: byId.get(id), minutes }))
            .filter((r): r is { game: Game; minutes: number } => !!r.game)
            .sort((a, b) => b.minutes - a.minutes)
            .slice(0, 8)
        : [],
    [stats, byId],
  );
  const allTime = useMemo(
    () =>
      Object.entries(played)
        .map(([id, minutes]) => ({ game: byId.get(id), minutes }))
        .filter((r): r is { game: Game; minutes: number } => !!r.game && r.minutes > 0)
        .sort((a, b) => b.minutes - a.minutes)
        .slice(0, 10),
    [played, byId],
  );
  const byStore = useMemo(() => {
    const sums = new Map<string, number>();
    for (const [id, minutes] of Object.entries(played)) {
      const g = byId.get(id);
      if (g) sums.set(g.platform, (sums.get(g.platform) ?? 0) + minutes);
    }
    return [...sums.entries()].sort((a, b) => b[1] - a[1]);
  }, [played, byId]);

  // آخر 14 يوم (الأقدم أول).
  const days = useMemo(() => {
    const out: { key: string; label: string; minutes: number; games: { name: string; minutes: number }[] }[] = [];
    const today = new Date();
    for (let i = 13; i >= 0; i--) {
      const d = new Date(today);
      d.setDate(today.getDate() - i);
      const key = dayKey(d);
      const entry = stats?.daily[key] ?? {};
      const list = Object.entries(entry)
        .map(([id, secs]) => ({ name: byId.get(id)?.name ?? id, minutes: secs / 60 }))
        .sort((a, b) => b.minutes - a.minutes);
      out.push({
        key,
        label: d.toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { weekday: "short", day: "numeric" }),
        minutes: list.reduce((a, b) => a + b.minutes, 0),
        games: list,
      });
    }
    return out;
  }, [stats, byId]);
  const trackedDays = Object.keys(stats?.daily ?? {}).length;

  return (
    <div className="st">
      <header className="st-head">
        <button type="button" className="st-back" onClick={onBack}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M15 5l-7 7 7 7" />
          </svg>
          {tr("رجوع", "Back")}
        </button>
        <h1>{tr("الإحصائيات", "Stats")}</h1>
        <button type="button" className="st-wrapped" onClick={() => setWrapped(true)}>
          {tr(`سنتك في الألعاب ${new Date().getFullYear()}`, `Your ${new Date().getFullYear()} in games`)}
        </button>
      </header>
      {wrapped && <Wrapped games={library} onClose={() => setWrapped(false)} />}

      <div className="st-tiles">
        <Tile label={tr("كل وقت لعبك", "Total play time")} value={hoursLabel(totalMinutes)} note={tr("Steam (كل حساباتك) + البرنامج", "Steam (all accounts) + launcher")} />
        <Tile label={tr("آخر أسبوعين", "Last two weeks")} value={stats ? hoursLabel(twoWeeksMinutes) : "…"} note={tr(`${recent.length} لعبة`, `${recent.length} games`)} />
        <Tile label={tr("ألعاب لعبتها", "Games played")} value={String(playedCount)} note={tr(`من ${games.length} في مكتبتك`, `of ${games.length} in your library`)} />
        <Tile label={tr("مثبتة الحين", "Installed now")} value={String(installed)} note={tr(`${games.length - installed} في المكتبة بس`, `${games.length - installed} in library only`)} />
      </div>

      {trophies && trophies.total > 0 && (
        <section className={`st-card st-trophy-card rank-${trophies.rank}`}>
          <div className="st-trophy-left">
            <div className={`st-level-crest rank-${trophies.rank}`} aria-label={tr(`المستوى ${trophies.level}`, `Level ${trophies.level}`)}>
              <small>{tr("المستوى", "LV")}</small>
              <strong>{trophies.level}</strong>
            </div>
            <div className="st-trophy-info">
              <div className="st-trophy-title">
                <h3>{tr("مستوى الكؤوس", "Trophy level")}</h3>
                <span className={`st-rank-pill rank-${trophies.rank}`}>
                  {trophies.rank === "platinum"
                    ? tr("بلاتينيوم", "Platinum")
                    : trophies.rank === "gold"
                      ? tr("ذهب", "Gold")
                      : trophies.rank === "silver"
                        ? tr("فضة", "Silver")
                        : tr("برونز", "Bronze")}
                </span>
              </div>
              <div className="st-trophy-pts">
                <strong>{trophies.points.toLocaleString("en-US")}</strong> {tr("نقطة", "pts")}
                <span>·</span>
                <span>{tr(`${trophies.total.toLocaleString("en-US")} كأس في ${trophies.gamesWithTrophies} لعبة`, `${trophies.total.toLocaleString("en-US")} trophies across ${trophies.gamesWithTrophies} games`)}</span>
              </div>
              <div className="st-trophy-bar-wrap">
                <div className="st-trophy-bar">
                  <span style={{ width: `${trophies.progressPct}%` }} />
                </div>
                <small>
                  {trophies.level >= 999
                    ? tr("أعلى مستوى!", "Max level!")
                    : tr(`${trophies.progressPct}% · باقي ${trophies.pointsToNext.toLocaleString("en-US")} نقطة للمستوى ${trophies.level + 1}`, `${trophies.progressPct}% · ${trophies.pointsToNext.toLocaleString("en-US")} pts to Lv. ${trophies.level + 1}`)}
                </small>
              </div>
            </div>
          </div>

          <div className="st-trophy-counts">
            <div className="st-tc plat" title={tr("300 نقطة لكل بلاتينيوم", "300 pts each")}>
              <span className="st-tc-icon"><Cup kind="platinum" /></span>
              <b>{trophies.platinum}</b>
              <span>{tr("بلاتينيوم", "Platinum")}</span>
            </div>
            <div className="st-tc gold" title={tr("90 نقطة لكل ذهب", "90 pts each")}>
              <span className="st-tc-icon"><Cup kind="gold" /></span>
              <b>{trophies.gold}</b>
              <span>{tr("ذهب", "Gold")}</span>
            </div>
            <div className="st-tc silver" title={tr("30 نقطة لكل فضة", "30 pts each")}>
              <span className="st-tc-icon"><Cup kind="silver" /></span>
              <b>{trophies.silver}</b>
              <span>{tr("فضة", "Silver")}</span>
            </div>
            <div className="st-tc bronze" title={tr("15 نقطة لكل برونز", "15 pts each")}>
              <span className="st-tc-icon"><Cup kind="bronze" /></span>
              <b>{trophies.bronze}</b>
              <span>{tr("برونز", "Bronze")}</span>
            </div>
          </div>

          {trophies.platinumGames.length > 0 && (
            <div className="st-cabinet">
              <div className="st-cabinet-head">
                <span className="st-plat-label">
                  <span className="st-plat-mini"><Cup kind="platinum" /></span>
                  {tr("خزانة البلاتينيوم", "Platinum cabinet")}
                </span>
                <small>{tr(`${trophies.platinumGames.length} لعبة مكتملة 100%`, `${trophies.platinumGames.length} mastered 100%`)}</small>
              </div>
              <div className="st-cabinet-grid">
                {trophies.platinumGames.slice(0, 12).map((pg) => {
                  const mine = library.find((g) => g.id === pg.id);
                  const body = (
                    <>
                      <span className="st-cab-art">
                        {mine ? <Poster game={mine} /> : <span className="st-cab-blank">{pg.name.slice(0, 1).toUpperCase()}</span>}
                        <span className="st-cab-seal"><Cup kind="platinum" /></span>
                      </span>
                      <span className="st-cab-meta">
                        <strong className="st-cab-title" dir="auto">{pg.platinumTitle || pg.name}</strong>
                        <span className="st-cab-game" dir="auto">{pg.name}</span>
                        <small>
                          {pg.total}/{pg.total}
                          {pg.hours ? ` · ${pg.hours} ${tr("س", "h")}` : ""}
                        </small>
                      </span>
                    </>
                  );
                  return mine ? (
                    <button key={pg.id} type="button" className="st-cab-card" onClick={() => onOpen(mine)}>
                      {body}
                    </button>
                  ) : (
                    <div key={pg.id} className="st-cab-card static">
                      {body}
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {trophies.closestGames && trophies.closestGames.length > 0 && (
            <div className="st-closest">
              <div className="st-cabinet-head">
                <span className="st-closest-label">{tr("قريب تجيب البلاتينيوم", "Closest to Platinum")}</span>
                <small>{tr("كمّل آخر كم إنجاز وتدخل الخزانة", "Finish the last few to earn Platinum")}</small>
              </div>
              <div className="st-closest-grid">
                {trophies.closestGames.slice(0, 6).map((cg) => {
                  const mine = library.find((g) => g.id === cg.id);
                  const inner = (
                    <>
                      <span className="st-cl-art">
                        {mine ? <Poster game={mine} /> : <span className="st-cab-blank">{cg.name.slice(0, 1).toUpperCase()}</span>}
                      </span>
                      <span className="st-cl-body">
                        <span className="st-cl-top">
                          <strong dir="auto">{cg.name}</strong>
                          <span className="st-cl-left">
                            {tr(`باقي ${cg.remaining}`, `${cg.remaining} left`)}
                          </span>
                        </span>
                        <span className="st-cl-bar">
                          <i style={{ width: `${cg.pct}%` }} />
                        </span>
                        <small>
                          {cg.pct}% · {cg.unlocked} / {cg.total}
                        </small>
                      </span>
                    </>
                  );
                  return mine ? (
                    <button key={cg.id} type="button" className="st-cl-card" onClick={() => onOpen(mine)}>
                      {inner}
                    </button>
                  ) : (
                    <div key={cg.id} className="st-cl-card static">
                      {inner}
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </section>
      )}

      <div className="st-grid">
        <section className="st-card st-wide">
          <h3>
            {tr("يوم بيوم", "Day by day")}
            <small>{tr("آخر 14 يوم · ساعات", "Last 14 days · hours")}</small>
          </h3>
          <DayChart days={days} />
          {trackedDays < 7 && (
            <p className="st-note">
              {tr("البرنامج بدأ يسجل لعبك يوم بيوم من اليوم، والرسم يتعبى مع الأيام.", "The launcher started logging play day by day today; the chart fills in over time.")}
            </p>
          )}
        </section>

        <section className="st-card">
          <h3>
            {tr("آخر أسبوعين", "Last two weeks")}
            <small>{tr("الأكثر لعباً", "Most played")}</small>
          </h3>
          <BarList rows={recent} onOpen={onOpen} empty={tr("ما لعبت شي آخر أسبوعين.", "Nothing played in the last two weeks.")} />
        </section>

        <section className="st-card">
          <h3>
            {tr("من البداية", "All time")}
            <small>{tr("أكثر 10 ألعاب", "Top 10 games")}</small>
          </h3>
          <BarList rows={allTime} onOpen={onOpen} empty={tr("ما فيه وقت لعب مسجل بعد.", "No play time recorded yet.")} />
        </section>

        <section className="st-card">
          <h3>
            {tr("حسب المتجر", "By store")}
            <small>{tr("كل الوقت", "All time")}</small>
          </h3>
          <div className="st-bars">
            {byStore.map(([platform, minutes]) => (
              <div key={platform} className="st-bar-row plain" title={`${PLATFORM_LABEL[platform as keyof typeof PLATFORM_LABEL] ?? platform}: ${hoursLabel(minutes)}`}>
                <span className="st-bar-name">{PLATFORM_LABEL[platform as keyof typeof PLATFORM_LABEL] ?? platform}</span>
                <span className="st-bar-track">
                  <span style={{ width: `${(minutes / (byStore[0]?.[1] || 1)) * 100}%` }} />
                </span>
                <span className="st-bar-value">{hoursLabel(minutes)}</span>
              </div>
            ))}
          </div>
        </section>
        {/* الأكثر لعباً في Steam الحين: نفس شكل البطاقات اللي فوق */}
        {top.length > 0 && (
          <section className="st-card st-wide">
            <h3>
              {tr("الأكثر لعباً في Steam الحين", "Most played on Steam now")}
              <small>{tr("أعلى عدد لاعبين بنفس الوقت، آخر يوم", "Peak players at once, last day")}</small>
            </h3>
            <TopList top={top} library={library} onOpen={onOpen} />
          </section>
        )}
      </div>
    </div>
  );
}

/** «الأكثر لعباً في Steam» كقائمة: الترتيب، الصورة، الاسم، شريط اللاعبين، والتغيّر عن الأسبوع اللي فات. */
function TopList({ top, library, onOpen }: { top: TopGame[]; library: Game[]; onOpen: (g: Game) => void }) {
  const owned = new Map(library.filter((g) => g.platform === "steam").map((g) => [g.platformId, g]));
  const max = top[0]?.peak || 1;
  const players = (n: number) => (n >= 1_000_000 ? `${(n / 1_000_000).toFixed(1)}M` : n >= 1000 ? `${Math.round(n / 1000)}K` : String(n));
  return (
    <div className="st-bars st-top-list">
      {top.slice(0, 30).map((t) => {
        const mine = owned.get(t.appId);
        const moved = t.lastWeekRank > 0 ? t.lastWeekRank - t.rank : null;
        const art = api.artOf(t.appId);
        return (
          <button
            key={t.appId}
            type="button"
            className="st-bar-row"
            onClick={() => (mine ? onOpen(mine) : api.inApp ? api.openSteamStore(t.appId) : api.openLink(`https://store.steampowered.com/app/${t.appId}`))}
            title={mine ? tr("عندك: افتح صفحتها", "You have it: open its page") : tr("افتحها في Steam", "Open in Steam")}
          >
            <span className="st-rank">{t.rank}</span>
            <span className="st-thumb wide">
              <img src={art?.header ?? `https://cdn.cloudflare.steamstatic.com/steam/apps/${t.appId}/capsule_184x69.jpg`} alt="" loading="lazy" />
            </span>
            <span className="st-bar-main">
              <span className="st-bar-name" dir="auto">
                {t.name}
                {mine && <em className="st-mine">{tr("عندك", "Yours")}</em>}
              </span>
              <span className="st-bar-track">
                <span style={{ width: `${Math.max(2, (t.peak / max) * 100)}%` }} />
              </span>
            </span>
            <span className="st-bar-value">
              {players(t.peak)}
              {moved != null && moved !== 0 && <small className={moved > 0 ? "st-up" : "st-down"}>{moved > 0 ? `▲${moved}` : `▼${-moved}`}</small>}
              {t.lastWeekRank === 0 && <small className="st-up">{tr("جديد", "New")}</small>}
            </span>
          </button>
        );
      })}
    </div>
  );
}

function Tile({ label, value, note }: { label: string; value: string; note: string }) {
  return (
    <div className="st-tile">
      <span>{label}</span>
      <strong>{value}</strong>
      <small>{note}</small>
    </div>
  );
}

/** قائمة أشرطة أفقية: غلاف صغير، اسم، شريط، والساعات. لون واحد (المقياس واحد). */
function BarList({ rows, onOpen, empty }: { rows: { game: Game; minutes: number }[]; onOpen: (g: Game) => void; empty: string }) {
  if (rows.length === 0) return <p className="st-note">{empty}</p>;
  const max = rows[0].minutes || 1;
  return (
    <div className="st-bars">
      {rows.map(({ game, minutes }) => (
        <button key={game.id} type="button" className="st-bar-row" onClick={() => onOpen(game)} title={`${game.name}: ${hoursLabel(minutes)}`}>
          <span className="st-thumb">
            <Poster game={game} />
          </span>
          <span className="st-bar-main">
            <span className="st-bar-name" dir="auto">
              {game.name}
            </span>
            <span className="st-bar-track">
              <span style={{ width: `${Math.max(2, (minutes / max) * 100)}%` }} />
            </span>
          </span>
          <span className="st-bar-value">{hoursLabel(minutes)}</span>
        </button>
      ))}
    </div>
  );
}

/** أعمدة الأيام: عمود لكل يوم، والتفاصيل تطلع لما تمر عليه. */
function DayChart({ days }: { days: { key: string; label: string; minutes: number; games: { name: string; minutes: number }[] }[] }) {
  const [hover, setHover] = useState<string | null>(null);
  const max = Math.max(60, ...days.map((d) => d.minutes));
  // خطوط الشبكة كل ساعة أو ساعتين حسب الأعلى.
  const step = max > 360 ? 120 : 60;
  const lines = Array.from({ length: Math.floor(max / step) }, (_, i) => (i + 1) * step);
  const active = days.find((d) => d.key === hover);
  return (
    <div className="st-chart">
      <div className="st-tip" aria-live="polite">
        {active ? (
          <>
            <strong>{active.label}</strong> · {active.minutes > 0 ? hoursLabel(active.minutes) : tr("ما لعبت", "No play")}
            {active.games.slice(0, 3).map((g) => (
              <span key={g.name} dir="auto">
                {g.name} ({hoursLabel(g.minutes)})
              </span>
            ))}
          </>
        ) : (
          <span className="st-tip-hint">{tr("مرّ على أي يوم تشوف تفاصيله", "Hover a day to see its details")}</span>
        )}
      </div>
      <div className="st-plot">
        {lines.map((m) => (
          <span key={m} className="st-gridline" style={{ bottom: `${(m / max) * 100}%` }}>
            <i>{tr(`${m / 60}س`, `${m / 60}h`)}</i>
          </span>
        ))}
        {days.map((d) => (
          <button
            key={d.key}
            type="button"
            className={hover === d.key ? "st-col active" : "st-col"}
            onMouseEnter={() => setHover(d.key)}
            onMouseLeave={() => setHover(null)}
            onFocus={() => setHover(d.key)}
            onBlur={() => setHover(null)}
            aria-label={`${d.label}: ${hoursLabel(d.minutes)}`}
          >
            <span className="st-col-bar" style={{ height: d.minutes > 0 ? `max(4px, ${(d.minutes / max) * 100}%)` : "0" }} />
          </button>
        ))}
      </div>
      <div className="st-axis">
        {days.map((d, i) => (
          <span key={d.key}>{i % 2 === 1 || days.length <= 7 ? d.label : ""}</span>
        ))}
      </div>
    </div>
  );
}


