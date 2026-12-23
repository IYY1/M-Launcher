// «الكؤوس»: إنجازاتك في اللعبة بنظامنا. كل إنجاز كأس حسب ندرته (كم % من لاعبين Steam عندهم):
// ذهب أقل من 10%، فضة 10–30%، برونز أكثر. والبلاتينيوم لما تكمل كل إنجازات اللعبة.
// نفس الدرجات اللي تطلع في إشعار الكأس فوق اللعبة. المخفية وصفها مغبّش لين تكشفه (عشان ما تنحرق).

import { useEffect, useMemo, useState, type CSSProperties } from "react";
import * as api from "./api";
import { lang, tr } from "./i18n";
import type { Achievement, Achievements, Game } from "./types";
import { Crest, Cup } from "./TrophyOverlay";
import "./Achievements.css";

/** درجة الكأس من الندرة (نفس إشعار الكأس). اللون مع اسم مكتوب دايماً. ما نعرف النسبة = برونز. */
const TIERS = [
  { id: "gold", max: 10, color: "#ffcf4a", ar: "ذهب", en: "Gold" },
  { id: "silver", max: 30, color: "#d3dbe6", ar: "فضة", en: "Silver" },
  { id: "bronze", max: 1000, color: "#d08a4e", ar: "برونز", en: "Bronze" },
] as const;
type Tier = (typeof TIERS)[number];

function tierOf(a: Achievement): Tier {
  return TIERS.find((t) => (a.percent ?? 100) < t.max) ?? TIERS[2];
}

function mock(): Achievements {
  const rows: [string, string, number, boolean, boolean][] = [
    ["First Steps", "Complete the tutorial.", 92.4, true, false],
    ["Keys to the Kingdom", "Own the deed to the store.", 41.2, true, false],
    ["Eagle Eye", "Spot 50 forgeries.", 3.1, true, false],
    ["Night Shift", "Work 10 nights in a row.", 63.5, false, false],
    ["Snitch", "Report 5 criminals.", 55.0, false, false],
    ["Perfect Appraisal", "Appraise 20 items perfectly.", 18.3, false, false],
    ["The Big Score", "Sell an item for over 1,000,000.", 9.4, false, false],
    ["Who's Behind It All", "Find out who's really behind the shop.", 6.2, false, true],
    ["Collector", "Own every rare item.", 1.2, false, false],
  ];
  const day = 86400;
  const list: Achievement[] = rows.map(([name, desc, percent, unlocked, hidden], i) => ({
    api: `ACH_${i}`,
    name,
    desc,
    icon: null,
    iconGray: null,
    hidden,
    unlocked,
    at: unlocked ? Date.now() / 1000 - day * (i * 3 + 1) : null,
    percent,
  }));
  // للتجربة في المتصفح: ?plat = لعبة خلّصتها كلها
  if (location.search.includes("plat")) list.forEach((a, i) => Object.assign(a, { unlocked: true, at: Date.now() / 1000 - day * (40 - i * 4) }));
  return { total: list.length, unlocked: list.filter((a) => a.unlocked).length, account: "PlayerOne", list };
}

const when = (secs: number) =>
  new Date(secs * 1000).toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "short", year: "numeric" });

/** حلقة التقدّم: تتعبّى من صفر لما تطلع. */
function Ring({ done, total }: { done: number; total: number }) {
  const pct = total > 0 ? done / total : 0;
  const r = 44;
  const c = 2 * Math.PI * r;
  const [shown, setShown] = useState(0);
  useEffect(() => {
    const t = requestAnimationFrame(() => setShown(pct));
    return () => cancelAnimationFrame(t);
  }, [pct]);
  return (
    <div className="ach-ring" role="img" aria-label={tr(`فتحت ${done} من ${total}`, `${done} of ${total} unlocked`)}>
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <defs>
          <linearGradient id="ach-ring-grad" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="var(--accent)" />
            <stop offset="100%" stopColor="#a78bfa" />
          </linearGradient>
        </defs>
        <circle cx="50" cy="50" r={r} className="ach-ring-track" />
        <circle cx="50" cy="50" r={r} className="ach-ring-fill" stroke="url(#ach-ring-grad)" strokeDasharray={c} strokeDashoffset={c * (1 - shown)} />
      </svg>
      <span>
        <b>{Math.round(pct * 100)}%</b>
        <small>
          {done}/{total}
        </small>
      </span>
    </div>
  );
}

function Icon({ a, size = 56 }: { a: Achievement; size?: number }) {
  const tier = tierOf(a);
  const src = a.unlocked ? a.icon : (a.icon ?? a.iconGray);
  const style = { width: size, height: size, "--tier": tier.color } as CSSProperties;
  return (
    <span className={a.unlocked ? "ach-icon on" : "ach-icon"} style={style}>
      {src ? <img src={src} alt="" loading="lazy" /> : <span className="ach-icon-blank">{a.name.slice(0, 1)}</span>}
      {a.unlocked && (
        <span className="ach-cup" aria-hidden="true">
          <Cup kind={tier.id} />
        </span>
      )}
      {!a.unlocked && (
        <svg className="ach-lock" viewBox="0 0 24 24" aria-hidden="true">
          <rect x="5" y="11" width="14" height="9.5" rx="2" />
          <path d="M8 11V8a4 4 0 0 1 8 0v3" />
        </svg>
      )}
    </span>
  );
}

function TierBadge({ a }: { a: Achievement }) {
  const tier = tierOf(a);
  return (
    <span className="ach-tier" style={{ "--tier": tier.color } as CSSProperties}>
      <span className="ach-tier-cup" aria-hidden="true">
        <Cup kind={tier.id} />
      </span>
      {tr(tier.ar, tier.en)}
    </span>
  );
}

/** النسبة: «3% من اللاعبين» مع شريط رفيع. */
function Rarity({ a }: { a: Achievement }) {
  if (a.percent == null) return null;
  const tier = tierOf(a);
  const p = a.percent < 10 ? a.percent.toFixed(1) : Math.round(a.percent).toString();
  return (
    <span className="ach-rarity" style={{ "--tier": tier.color } as CSSProperties}>
      <span className="ach-rarity-bar" aria-hidden="true">
        <i style={{ width: `${Math.max(2, a.percent)}%` }} />
      </span>
      <bdi dir="ltr">{p}%</bdi> {tr("من اللاعبين", "of players")}
    </span>
  );
}

function Desc({ a }: { a: Achievement }) {
  const [shown, setShown] = useState(false);
  if (a.hidden && !a.unlocked && !shown) {
    return (
      <button type="button" className="ach-secret" onClick={() => setShown(true)} title={tr("اضغط عشان تشوفه (ممكن يحرق عليك شي)", "Click to reveal (may spoil something)")}>
        <span className="ach-secret-blur" aria-hidden="true">
          {a.desc || "••••••••••••"}
        </span>
        <span className="ach-secret-label">{tr("إنجاز مخفي · اكشفه", "Hidden · reveal")}</span>
      </button>
    );
  }
  return (
    <p className="ach-desc">
      <bdi>{a.desc}</bdi>
    </p>
  );
}

function Tile({ a, delay }: { a: Achievement; delay: number }) {
  const tier = tierOf(a);
  return (
    <li className={a.unlocked ? `ach-tile on t-${tier.id}` : "ach-tile"} style={{ "--tier": tier.color, animationDelay: `${delay}s` } as CSSProperties}>
      <Icon a={a} />
      <div className="ach-body">
        <strong className="ach-name">
          <bdi>{a.name}</bdi>
        </strong>
        <Desc a={a} />
        <div className="ach-meta">
          <TierBadge a={a} />
          {a.unlocked && a.at ? <span className="ach-date">{tr(`فتحته ${when(a.at)}`, `Unlocked ${when(a.at)}`)}</span> : <Rarity a={a} />}
        </div>
      </div>
    </li>
  );
}

type Filter = "all" | "done" | "left";
/** الترتيب: الأحدث (فتحتها: الأحدث أول، والباقية: الأسهل أول)، الأندر، الأسهل. */
type Sort = "newest" | "rarest" | "easiest";

/** «3 شهور»، «12 يوم»، «ساعة»: الوقت بين أول كأس وآخر كأس. */
function span(secs: number) {
  const days = secs / 86400;
  if (days < 1) {
    const h = Math.max(1, Math.round(secs / 3600));
    return tr(h === 1 ? "ساعة" : `${h} ساعة`, h === 1 ? "1 hour" : `${h} hours`);
  }
  if (days < 45) {
    const d = Math.round(days);
    return tr(d === 1 ? "يوم" : `${d} يوم`, d === 1 ? "1 day" : `${d} days`);
  }
  if (days < 365 * 1.5) {
    const m = Math.round(days / 30.4);
    return tr(`${m} شهر`, m === 1 ? "1 month" : `${m} months`);
  }
  const y = Math.round((days / 365) * 10) / 10;
  return tr(`${y} سنة`, `${y} years`);
}
type TierFilter = "any" | Tier["id"];

export default function AchievementsSection({ game }: { game: Game }) {
  const [data, setData] = useState<Achievements | null | undefined>(undefined);
  // ميزة local-ach تقرا كؤوس أي لعبة من ملفاتها على الجهاز
  const [local, setLocal] = useState(false);
  const [epic, setEpic] = useState<string | null>(null);
  const [epicWaiting, setEpicWaiting] = useState(false);
  const [reload, setReload] = useState(0);
  useEffect(() => {
    api.hasLocalAchievements().then(setLocal).catch(() => {});
    api.epicAccount().then(setEpic).catch(() => {});
    return api.onEpicLogin((name) => {
      setEpicWaiting(false);
      if (name !== null) {
        setEpic(name || "Epic");
        setReload((n) => n + 1);
      }
    });
  }, []);
  const [filter, setFilter] = useState<Filter>("all");
  const [tierFilter, setTierFilter] = useState<TierFilter>("any");
  const [sort, setSort] = useState<Sort>("newest");

  useEffect(() => {
    setData(undefined);
    setFilter("all");
    setTierFilter("any");
    if (!api.inApp) {
      if (game.platform !== "steam") {
        setData(null);
        return;
      }
      setData(mock());
      return;
    }
    let current = true;
    api.gameAchievements(game.id).then(
      (a) => current && setData(a),
      () => current && setData(null),
    );
    return () => {
      current = false;
    };
  }, [game.id, game.platform, reload]);

  const sorted = useMemo(() => {
    if (!data) return [];
    const rare = (a: Achievement, b: Achievement) => (a.percent ?? 101) - (b.percent ?? 101);
    let list: Achievement[];
    if (sort === "newest") {
      // فتحتها: الأحدث أول. باقية: الأسهل أول (أكثر اللاعبين فتحوها)
      const done = data.list.filter((a) => a.unlocked).sort((a, b) => (b.at ?? 0) - (a.at ?? 0));
      const left = data.list.filter((a) => !a.unlocked).sort((a, b) => (b.percent ?? -1) - (a.percent ?? -1));
      list = [...done, ...left];
    } else {
      list = [...data.list].sort(sort === "rarest" ? rare : (a, b) => rare(b, a));
    }
    list = filter === "done" ? list.filter((a) => a.unlocked) : filter === "left" ? list.filter((a) => !a.unlocked) : list;
    return tierFilter === "any" ? list : list.filter((a) => tierOf(a).id === tierFilter);
  }, [data, filter, tierFilter, sort]);

  if (data === undefined) return <p className="ach-empty">{tr("أجيب كؤوسك…", "Loading your trophies…")}</p>;
  if (data === null)
    return (
      <section className="gp-card ach">
        <p className="ach-empty">
          {game.platform === "epic" && !epic ? (
            <>
              {tr("كؤوس ألعاب Epic تجي من حسابك في Epic. ادخل مرة وحدة (في صفحة Epic نفسها) وتطلع كؤوسك هنا.", "Trophies for Epic games come from your Epic account. Sign in once (on Epic's own page) and your trophies show up here.")}{" "}
              <button
                type="button"
                className="btn small"
                disabled={epicWaiting}
                onClick={() => {
                  setEpicWaiting(true);
                  api.epicLogin().catch(() => setEpicWaiting(false));
                }}
              >
                {epicWaiting ? tr("أستناك تدخل…", "Waiting for you to sign in…") : tr("ادخل حساب Epic", "Sign in to Epic")}
              </button>
            </>
          ) : game.platform === "epic" ? (
            tr("هاللعبة ما لها إنجازات في Epic.", "This game has no Epic achievements.")
          ) : game.platform === "steam"
            ? tr("ما لقينا إنجازات لهاللعبة (أو Steam لسا ما حمّلها، شغّلها مرة).", "No achievements found for this game (or Steam hasn't loaded them yet; play it once).")
            : local
              ? tr(
                  "ما لقينا إنجازات لهاللعبة. الكؤوس تجي من Steam، أو من ملف الإنجازات اللي تحفظه اللعبة على جهازك (يطلع أول ما تفتح أول إنجاز).",
                  "No achievements found for this game. Trophies come from Steam, or from the achievements file the game saves on your PC (it shows up after your first unlock).",
                )
              : tr("الكؤوس للحين لألعاب Steam بس.", "Trophies are for Steam games for now.")}
        </p>
      </section>
    );
  const unlockedList = data.list.filter((a) => a.unlocked);
  const rarest = unlockedList.filter((a) => a.percent != null).sort((a, b) => (a.percent ?? 0) - (b.percent ?? 0))[0];
  const next = data.list.filter((a) => !a.unlocked && a.percent != null && !a.hidden).sort((a, b) => (b.percent ?? 0) - (a.percent ?? 0))[0];
  // كم كأس من كل درجة: عندك / الكل
  const byTier = TIERS.map((t) => ({ t, n: unlockedList.filter((a) => tierOf(a).id === t.id).length, of: data.list.filter((a) => tierOf(a).id === t.id).length })).filter((x) => x.of > 0);
  const shown = sorted;
  const all = data.unlocked === data.total;

  return (
    <section className="gp-card ach">
      <div className="ach-head">
        <div className={all ? "ach-plat on" : "ach-plat"} title={all ? tr("بلاتينيوم: كل الإنجازات", "Platinum: every achievement") : tr("البلاتينيوم لما تكمل كل الإنجازات", "Platinum when you earn every achievement")}>
          <Crest />
          <span>{all ? tr("بلاتينيوم", "Platinum") : tr(`باقي ${data.total - data.unlocked} للبلاتينيوم`, `${data.total - data.unlocked} to Platinum`)}</span>
        </div>
        <Ring done={data.unlocked} total={data.total} />
        <div className="ach-head-text">
          <h3>
            {tr("كؤوسك", "Your trophies")}
            {data.account && (
              <small>
                {tr("على حساب", "on")} <bdi>{data.account}</bdi>
              </small>
            )}
          </h3>
          <p className="ach-sub">
            {all
              ? tr("خلّصتها 100% 🏆", "100% complete 🏆")
              : data.unlocked === 0
                ? tr(`${data.total} إنجاز تنتظرك.`, `${data.total} achievements waiting for you.`)
                : tr(`فتحت ${data.unlocked} من ${data.total}، باقي ${data.total - data.unlocked}.`, `${data.unlocked} of ${data.total} unlocked, ${data.total - data.unlocked} to go.`)}
          </p>
          {byTier.length > 0 && (
            <div className="ach-tiers">
              {byTier.map(({ t, n, of }) => (
                <button
                  key={t.id}
                  type="button"
                  className={tierFilter === t.id ? "ach-tier big on" : "ach-tier big"}
                  style={{ "--tier": t.color } as CSSProperties}
                  onClick={() => setTierFilter(tierFilter === t.id ? "any" : t.id)}
                  title={tr("اضغط عشان تشوف هالدرجة بس", "Click to show only this tier")}
                >
                  <span className="ach-tier-cup" aria-hidden="true">
                    <Cup kind={t.id} />
                  </span>
                  {tr(t.ar, t.en)} <b>{n}</b>
                  <small>/ {of}</small>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>

      {(rarest || next) && (
        <div className="ach-spot">
          {rarest && (
            <div className="ach-spot-card" style={{ "--tier": tierOf(rarest)?.color ?? "var(--accent)" } as CSSProperties}>
              <p className="ach-spot-label">{tr("أندر إنجاز عندك", "Your rarest")}</p>
              <div className="ach-spot-row">
                <Icon a={rarest} size={64} />
                <div>
                  <strong className="ach-name">
                    <bdi>{rarest.name}</bdi>
                  </strong>
                  <p className="ach-spot-note">
                    {tr("بس", "Only")} <bdi dir="ltr">{rarest.percent! < 10 ? rarest.percent!.toFixed(1) : Math.round(rarest.percent!)}%</bdi> {tr("من اللاعبين عندهم هذا", "of players have this")}
                  </p>
                  <TierBadge a={rarest} />
                </div>
              </div>
            </div>
          )}
          {next && (
            <div className="ach-spot-card next" style={{ "--tier": tierOf(next)?.color ?? "var(--accent)" } as CSSProperties}>
              <p className="ach-spot-label">{tr("أقرب إنجاز لك", "Next easiest")}</p>
              <div className="ach-spot-row">
                <Icon a={next} size={64} />
                <div>
                  <strong className="ach-name">
                    <bdi>{next.name}</bdi>
                  </strong>
                  <p className="ach-spot-note">
                    <bdi>{next.desc}</bdi>
                  </p>
                  <Rarity a={next} />
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {all && (() => {
        const times = data.list.map((a) => a.at ?? 0).filter((t) => t > 0);
        const last = times.length ? Math.max(...times) : 0;
        const first = times.length ? Math.min(...times) : 0;
        return (
          <div className="ach-plat-card">
            <Crest />
            <div>
              <p className="ach-plat-label">{tr("بلاتينيوم", "Platinum")}</p>
              <strong>{tr("جبت كل إنجازات اللعبة", "You earned every achievement")}</strong>
              <ul>
                {last > 0 && <li>{tr(`ختمتها ${when(last)}`, `Completed ${when(last)}`)}</li>}
                {last > first && <li>{tr(`أخذت ${span(last - first)} من أول كأس لآخر كأس`, `${span(last - first)} from first trophy to last`)}</li>}
                {rarest && rarest.percent != null && (
                  <li>
                    {tr("أندر كأس:", "Rarest:")} <bdi>{rarest.name}</bdi> (<bdi dir="ltr">{rarest.percent < 10 ? rarest.percent.toFixed(1) : Math.round(rarest.percent)}%</bdi>)
                  </li>
                )}
              </ul>
            </div>
          </div>
        );
      })()}

      <div className="ach-bar">
      <div className="ach-filters" role="tablist">
        {(
          [
            ["all", tr("الكل", "All"), data.total],
            ["done", tr("فتحتها", "Unlocked"), data.unlocked],
            ["left", tr("باقية", "Locked"), data.total - data.unlocked],
          ] as [Filter, string, number][]
        ).map(([id, label, n]) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={filter === id}
            className={filter === id ? "on" : ""}
            onClick={() => setFilter(id)}
          >
            {label} <span>{n}</span>
          </button>
        ))}
      </div>
      <label className="ach-sort">
        {tr("الترتيب", "Sort")}
        <select value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
          <option value="newest">{tr("الأحدث", "Newest")}</option>
          <option value="rarest">{tr("الأندر", "Rarest")}</option>
          <option value="easiest">{tr("الأسهل", "Easiest")}</option>
        </select>
      </label>
      </div>

      {shown.length === 0 ? (
        <p className="ach-empty">{filter === "done" ? tr("للحين ما فتحت شي هنا. يلا!", "Nothing unlocked here yet. Go get one!") : filter === "left" ? tr("فتحت كل شي هنا 🏆", "You've unlocked everything here 🏆") : tr("ما فيه كؤوس بهالدرجة.", "No trophies of this tier.")}</p>
      ) : (
        // مقسّمة حسب الدرجة: ذهب، فضة، برونز (لو ما اخترت درجة وحدة)
        <div className="ach-groups" key={filter + tierFilter + sort}>
          {TIERS.map((t) => {
            const items = shown.filter((a) => tierOf(a).id === t.id);
            if (items.length === 0) return null;
            const have = data.list.filter((a) => tierOf(a).id === t.id);
            return (
              <section key={t.id} className="ach-group" style={{ "--tier": t.color } as CSSProperties}>
                <h4>
                  <span className="ach-tier-cup" aria-hidden="true">
                    <Cup kind={t.id} />
                  </span>
                  {tr(t.ar, t.en)}
                  <small>
                    {have.filter((a) => a.unlocked).length} / {have.length}
                  </small>
                </h4>
                <ul className="ach-grid">
                  {items.map((a, i) => (
                    <Tile key={a.api} a={a} delay={Math.min(i, 12) * 0.035} />
                  ))}
                </ul>
              </section>
            );
          })}
        </div>
      )}
    </section>
  );
}
