// النوافذ الصغيرة في الواجهة الرئيسية: وين تثبّت اللعبة، أضف لعبة، اختيار الحساب، تبديل الحساب، و«ليش لعبتي تقطّع؟».

import { useEffect, useMemo, useRef, useState } from "react";
import * as api from "./api";
import { tr } from "./i18n";
import { playedText } from "./appHelpers";
import { formatRankRoles, formatRankTooltip } from "./ranks";
import { LEVEL_LABEL, type AccountChoice, type DiagnoseReport, type DiskSpace, type EpicDownloadProgress, type Game, type LegendaryStatus, type SwitchTarget } from "./types";

/** نافذة التثبيت السريع لألعاب Epic (عبر Legendary مع اختيار القرص والتسجيل التلقائي في لانشر Epic الرسمي). */
export function EpicInstallDialog({
  game,
  disks,
  status,
  onStatusChange,
  onClose,
  onStartFast,
  onOpenOfficial,
  setNotice,
}: {
  game: Game;
  disks: DiskSpace[];
  status: LegendaryStatus | null;
  onStatusChange: (next: LegendaryStatus) => void;
  onClose: () => void;
  onStartFast: (game: Game, baseDir: string) => void;
  onOpenOfficial: (game: Game) => void;
  setNotice: (msg: string) => void;
}) {
  const defaultMount = (() => {
    const saved = status?.baseDir?.slice(0, 2).toUpperCase();
    if (saved && disks.some((d) => d.mount.toUpperCase() === saved)) return saved;
    const nonC = [...disks].filter((d) => !d.mount.toUpperCase().startsWith("C:")).sort((a, b) => b.freeGb - a.freeGb)[0];
    return (nonC ?? disks[0])?.mount ?? "D:";
  })();

  const [mount, setMount] = useState<string>(defaultMount);
  const [waitingLogin, setWaitingLogin] = useState(false);

  useEffect(() => {
    if (status?.baseDir) {
      const m = status.baseDir.slice(0, 2).toUpperCase();
      if (disks.some((d) => d.mount.toUpperCase() === m)) setMount(m);
    }
  }, [status?.baseDir, disks]);

  useEffect(() => {
    return api.onLegendaryLogin((name, err) => {
      setWaitingLogin(false);
      if (name !== null) {
        api.legendaryStatus().then(onStatusChange, () => {});
        setNotice(tr(`تم ربط حساب Epic (${name || "Epic"}) للتحميل السريع ✓`, `Linked Epic (${name || "Epic"}) for fast downloads ✓`));
      } else if (err) {
        setNotice(err);
      }
    });
  }, [onStatusChange, setNotice]);

  const targetDir = `${mount.replace(/[\\/]+$/, "")}\\Epic Games`;
  const loggedIn = Boolean(status?.loggedIn);

  return (
    <div className="overlay" onClick={onClose}>
      <div className="dialog install-dialog epic-dl-dialog" onClick={(e) => e.stopPropagation()}>
        <div className="epic-dl-head">
          <span className="epic-dl-badge">⚡ Epic · Legendary</span>
          <h2 dir="auto">{tr(`تثبيت ${game.name}`, `Install ${game.name}`)}</h2>
        </div>
        <p className="dialog-text">
          {tr(
            "حمّل اللعبة مباشرة على القرص اللي تختاره بدون انتظار لانشر Epic، ونسجّلها تلقائياً في لانشر Epic الرسمي عشان تشتغل منه بأمان.",
            "Download directly to your chosen drive without waiting on Epic Launcher, then auto-register it in official Epic for safe launching.",
          )}
        </p>

        <div className="install-drives">
          {disks.map((d) => {
            const used = d.totalGb > 0 ? 1 - d.freeGb / d.totalGb : 0;
            const chosen = mount.toUpperCase() === d.mount.toUpperCase();
            return (
              <button
                key={d.mount}
                type="button"
                className={chosen ? "install-drive on" : "install-drive"}
                onClick={() => setMount(d.mount)}
              >
                <strong>{d.mount}</strong>
                <span className="disk-bar">
                  <span style={{ width: `${Math.round(used * 100)}%` }} />
                </span>
                <span className="install-free">
                  <bdi>{Math.round(d.freeGb)} GB</bdi> {tr("فاضية", "free")}
                </span>
                <small dir="ltr">{`${d.mount.replace(/[\\/]+$/, "")}\\Epic Games`}</small>
              </button>
            );
          })}
        </div>

        <div className={`epic-dl-account ${loggedIn ? "ok" : ""}`}>
          {loggedIn ? (
            <>
              <span className="epic-dl-dot" />
              <span>
                {tr("حساب التحميل السريع جاهز:", "Fast download account ready:")}{" "}
                <strong dir="ltr">{status?.account || "Epic"}</strong>
                {!status?.binaryInstalled && (
                  <small className="epic-dl-sub">
                    {" · "}
                    {tr("سيُجهّز محرك Legendary (~17 MB) مرة واحدة فقط", "Downloads Legendary engine (~17 MB) once")}
                  </small>
                )}
              </span>
            </>
          ) : (
            <>
              <span className="epic-dl-dot warn" />
              <span>
                {tr(
                  "أول مرة بس: سجّل دخولك في Epic داخل البرنامج عشان يبدأ التحميل السريع مباشرة.",
                  "First time only: sign in to Epic once to enable direct fast downloads.",
                )}
              </span>
            </>
          )}
        </div>

        <div className="dialog-actions epic-dl-actions">
          {loggedIn ? (
            <button
              type="button"
              className="btn primary"
              onClick={() => {
                onClose();
                onStartFast(game, targetDir);
              }}
            >
              {tr("⚡ تحميل سريع داخل M Launcher", "⚡ Fast download in M Launcher")}
            </button>
          ) : (
            <button
              type="button"
              className="btn primary"
              disabled={waitingLogin || !api.inApp}
              onClick={() => {
                setWaitingLogin(true);
                api.legendaryLogin().catch((err) => {
                  setWaitingLogin(false);
                  setNotice(String(err));
                });
              }}
            >
              {waitingLogin
                ? tr("أستناك تسجّل دخول في نافذة Epic…", "Waiting for Epic sign-in…")
                : tr("⚡ سجّل دخول Epic للتحميل السريع", "⚡ Sign in to Epic for fast download")}
            </button>
          )}
          <button
            type="button"
            className="btn"
            onClick={() => {
              onClose();
              onOpenOfficial(game);
            }}
          >
            {tr("فتح في لانشر Epic", "Open in Epic Launcher")}
          </button>
          <button type="button" className="btn" onClick={onClose}>
            {tr("إلغاء", "Cancel")}
          </button>
        </div>
      </div>
    </div>
  );
}

/** شريط عائم يتابع تقدّم تحميل لعبة Epic عبر Legendary لحظياً (السرعة، النسبة، الحجم، وزر الإلغاء). */
export function EpicDownloadBar({
  progress,
  onCancel,
  onDismiss,
}: {
  progress: EpicDownloadProgress;
  onCancel: () => void;
  onDismiss: () => void;
}) {
  const active =
    progress.phase === "tool" ||
    progress.phase === "preparing" ||
    progress.phase === "downloading" ||
    progress.phase === "verifying" ||
    progress.phase === "registering";
  const pct = Math.max(0, Math.min(100, progress.percent));
  const dlGb = progress.downloadedMib / 1024;
  const totalGb = progress.totalMib / 1024;
  const speedMb = progress.speedMibS * 1.048576;

  const phaseLabel = (() => {
    switch (progress.phase) {
      case "tool":
        return tr("تجهيز Legendary", "Getting Legendary");
      case "preparing":
        return tr("تجهيز الملفات…", "Preparing…");
      case "downloading":
        return tr("جاري التحميل", "Downloading");
      case "verifying":
        return tr("التحقق من الملفات", "Verifying");
      case "registering":
        return tr("التسجيل في Epic", "Registering in Epic");
      case "done":
        return tr("اكتمل ✓", "Done ✓");
      case "cancelled":
        return tr("تم الإلغاء", "Cancelled");
      default:
        return tr("تعذّر التحميل", "Failed");
    }
  })();

  return (
    <div className={`epic-dl-bar ${progress.phase}`} role="status" aria-live="polite">
      <div className="epic-dl-bar-top">
        <div className="epic-dl-bar-title">
          <span className="epic-dl-bar-bolt">⚡</span>
          <strong dir="auto">{progress.gameName}</strong>
          <span className="epic-dl-bar-phase">{phaseLabel}</span>
        </div>
        <div className="epic-dl-bar-right">
          <span className="epic-dl-bar-pct" dir="ltr">
            {progress.phase === "preparing" ? "…" : `${pct.toFixed(pct >= 10 || pct === 0 ? 0 : 1)}%`}
          </span>
          {active ? (
            <button type="button" className="epic-dl-bar-btn danger" onClick={onCancel}>
              {tr("إلغاء", "Cancel")}
            </button>
          ) : (
            <button type="button" className="epic-dl-bar-btn" onClick={onDismiss} aria-label={tr("إغلاق", "Dismiss")}>
              ×
            </button>
          )}
        </div>
      </div>

      <div className="epic-dl-track">
        <div
          className={`epic-dl-fill ${progress.phase === "preparing" ? "indeterminate" : ""}`}
          style={{ width: progress.phase === "preparing" ? "35%" : `${pct}%` }}
        />
      </div>

      <div className="epic-dl-bar-meta">
        {progress.message ? (
          <span className="epic-dl-bar-msg">{progress.message}</span>
        ) : (
          <>
            {progress.totalMib > 0 && (
              <span dir="ltr">
                {dlGb.toFixed(dlGb >= 10 ? 1 : 2)} / {totalGb.toFixed(totalGb >= 10 ? 1 : 2)} GB
              </span>
            )}
            {progress.speedMibS > 0.05 && (
              <span dir="ltr">· {speedMb.toFixed(1)} MB/s</span>
            )}
            {progress.eta && (
              <span>
                · {tr("المتبقي", "ETA")} <bdi dir="ltr">{progress.eta}</bdi>
              </span>
            )}
            <span className="epic-dl-bar-path" dir="ltr">
              {progress.baseDir}
            </span>
          </>
        )}
      </div>
    </div>
  );
}

/** أضف لعبة: الاسم (والمسار تحت). */
export function AddGameDialog({ pending, setPending, confirmAdd }: {
  pending: { path: string; name: string };
  setPending: (p: { path: string; name: string } | null) => void;
  confirmAdd: () => void;
}) {
  return (
    <div className="overlay" onClick={() => setPending(null)}>
      <form
        className="dialog"
        onClick={(e) => e.stopPropagation()}
        onSubmit={(e) => {
          e.preventDefault();
          confirmAdd();
        }}
      >
        <h2>{tr("أضف لعبة", "Add a game")}</h2>
        <label htmlFor="game-name">{tr("اسم اللعبة", "Game name")}</label>
        <input
          id="game-name"
          autoFocus
          value={pending.name}
          onChange={(e) => setPending({ ...pending, name: e.target.value })}
        />
        <p dir="ltr">{pending.path}</p>
        <div className="dialog-actions">
          <button type="button" className="btn" onClick={() => setPending(null)}>
            {tr("إلغاء", "Cancel")}
          </button>
          <button type="submit" className="btn primary">
            {tr("أضف", "Add")}
          </button>
        </div>
      </form>
    </div>
  );
}

type Pick = { game: Game; choices: AccountChoice[]; busy: string | null };

type RankTierKey = "apex" | "gm" | "cel" | "dia" | "plat" | "gold" | "low" | "none";

/** يصنّف اسم الرانك إلى فئة لونية ونقاط للفرز (يدعم Marvel Rivals و Overwatch و Valorant وغيرها). */
function classifyRank(rankText?: string | null): { tier: RankTierKey; score: number } {
  if (!rankText) return { tier: "none", score: -1 };
  const s = rankText.toLowerCase();
  let base = 10;
  let tier: RankTierKey = "low";
  if (/one above all|radiant|challenger|supersonic|predator|top\s*500/.test(s)) {
    tier = "apex";
    base = 100;
  } else if (/eternity|grandmaster|grand master|\bgm\b|immortal|champion/.test(s)) {
    tier = "gm";
    base = 90;
  } else if (/celestial|master|ascendant/.test(s)) {
    tier = "cel";
    base = 82;
  } else if (/diamond/.test(s)) {
    tier = "dia";
    base = 70;
  } else if (/platinum|emerald/.test(s)) {
    tier = "plat";
    base = 55;
  } else if (/gold/.test(s)) {
    tier = "gold";
    base = 40;
  } else if (/silver/.test(s)) {
    tier = "low";
    base = 25;
  } else if (/bronze|iron/.test(s)) {
    tier = "low";
    base = 12;
  }
  // تقسيم الدرجة داخل الرانك: I أعلى من II أعلى من III (أو 1 أعلى من 5)
  let sub = 0;
  if (/\biii\b|\b3\b/.test(s)) sub = 3;
  else if (/\bii\b|\b2\b/.test(s)) sub = 6;
  else if (/\bi\b|\b1\b/.test(s)) sub = 9;
  else if (/\biv\b|\b4\b/.test(s)) sub = 2;
  else if (/\bv\b|\b5\b/.test(s)) sub = 1;
  return { tier, score: base * 10 + sub };
}

/** «تشغّل اللعبة بأي حساب؟» — تصميم A: شبكة بطاقات فخمة بعمودين مع بانر اللعبة وألوان الرانك وبحث وفرز سريع. */
export function AccountPickDialog({ pick, setPick, pickOffset, setPickOffset, rememberPick, setRememberPick, choose }: {
  pick: Pick;
  setPick: (p: Pick | null) => void;
  pickOffset: { x: number; y: number };
  setPickOffset: (o: { x: number; y: number }) => void;
  rememberPick: boolean;
  setRememberPick: (v: boolean) => void;
  choose: (c: AccountChoice) => void;
}) {
  const dragFrom = useRef<{ x: number; y: number; ox: number; oy: number } | null>(null);
  const [query, setQuery] = useState("");
  const [sortBy, setSortBy] = useState<"hours" | "rank">("hours");

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !pick.busy) {
        e.preventDefault();
        setPick(null);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pick.busy, setPick]);

  const hasAnyRank = useMemo(() => pick.choices.some((c) => Boolean(c.rank?.rank)), [pick.choices]);
  const coverSrc = useMemo(() => {
    const art = pick.game.platform === "steam" ? api.artOf(pick.game.platformId) : undefined;
    const sources = api.coverSources(pick.game);
    return {
      thumb: sources[0] ?? art?.capsule ?? art?.header ?? null,
      hero: art?.hero ?? art?.header ?? sources[0] ?? null,
    };
  }, [pick.game]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = pick.choices.filter((c) => {
      if (!q) return true;
      return (
        c.name.toLowerCase().includes(q) ||
        (c.rank?.rank?.toLowerCase().includes(q) ?? false) ||
        (formatRankRoles(c.rank?.roles).toLowerCase().includes(q))
      );
    });
    if (sortBy === "rank" && hasAnyRank) {
      return [...list].sort(
        (a, b) =>
          classifyRank(b.rank?.rank).score - classifyRank(a.rank?.rank).score ||
          b.minutes - a.minutes,
      );
    }
    return [...list].sort((a, b) => b.minutes - a.minutes);
  }, [pick.choices, query, sortBy, hasAnyRank]);

  const countText = tr(
    `اختر الحساب اللي تبي تلعب فيه · ${pick.choices.length} حساب`,
    `Pick an account to play on · ${pick.choices.length} accounts`,
  );

  return (
    <div className="overlay" onClick={() => !pick.busy && setPick(null)}>
      <div
        className="dialog ap-dialog"
        style={{ transform: `translate(${pickOffset.x}px, ${pickOffset.y}px)` }}
        onClick={(e) => e.stopPropagation()}
      >
        <header
          className="ap-hero drag-handle"
          title={tr("اسحب النافذة من هنا", "Drag window from here")}
          onPointerDown={(e) => {
            if ((e.target as HTMLElement).closest("button, input")) return;
            e.currentTarget.setPointerCapture(e.pointerId);
            dragFrom.current = { x: e.clientX, y: e.clientY, ox: pickOffset.x, oy: pickOffset.y };
          }}
          onPointerMove={(e) => {
            const from = dragFrom.current;
            if (from) setPickOffset({ x: from.ox + e.clientX - from.x, y: from.oy + e.clientY - from.y });
          }}
          onPointerUp={() => {
            dragFrom.current = null;
          }}
        >
          {coverSrc.hero && <img className="ap-hero-bg" src={coverSrc.hero} alt="" aria-hidden="true" />}
          <div className="ap-hero-shade" aria-hidden="true" />
          <div className="ap-hero-content">
            <div className="ap-game">
              {coverSrc.thumb ? (
                <img className="ap-thumb" src={coverSrc.thumb} alt="" />
              ) : (
                <span className="ap-thumb ap-thumb-fb">{pick.game.name.slice(0, 2).toUpperCase()}</span>
              )}
              <div className="ap-game-text">
                <h2 dir="auto">{pick.game.name}</h2>
                <p>{countText}</p>
              </div>
            </div>

            <div className="ap-hero-right">
              {!pick.busy && (pick.choices.length > 4 || hasAnyRank) && (
                <div className="ap-tools">
                  {pick.choices.length > 4 && (
                    <input
                      type="search"
                      className="ap-search"
                      value={query}
                      onChange={(e) => setQuery(e.target.value)}
                      placeholder={tr("ابحث باسم أو رانك…", "Search name or rank…")}
                      aria-label={tr("ابحث عن حساب", "Search accounts")}
                    />
                  )}
                  {hasAnyRank && (
                    <div className="ap-sort" role="group" aria-label={tr("الترتيب", "Sort")}>
                      <button
                        type="button"
                        className={sortBy === "hours" ? "ap-sort-btn on" : "ap-sort-btn"}
                        onClick={() => setSortBy("hours")}
                      >
                        {tr("الساعات", "Hours")}
                      </button>
                      <button
                        type="button"
                        className={sortBy === "rank" ? "ap-sort-btn on" : "ap-sort-btn"}
                        onClick={() => setSortBy("rank")}
                      >
                        {tr("الرانك", "Rank")}
                      </button>
                    </div>
                  )}
                </div>
              )}
              {!pick.busy && (
                <button
                  type="button"
                  className="ap-close"
                  aria-label={tr("إغلاق", "Close")}
                  onClick={() => setPick(null)}
                >
                  ×
                </button>
              )}
            </div>
          </div>
        </header>

        {pick.busy ? (
          <div className="ap-busy">
            <span className="ap-spinner" aria-hidden="true" />
            <strong>{tr(`جاري التبديل إلى ${pick.busy}…`, `Switching to ${pick.busy}…`)}</strong>
            <p>
              {tr(
                "أبدّل الحساب عبر MESH Account Switcher وأنتظر Steam يدخل وبعدها أشغّل اللعبة لحالي. لو السويتشر سألك سؤال، جاوبه.",
                "Switching with MESH Account Switcher and waiting for Steam to sign in before launching. If the Switcher prompts you, answer it.",
              )}
            </p>
          </div>
        ) : filtered.length === 0 ? (
          <div className="ap-empty">
            {tr("ما فيه حساب يطابق بحثك.", "No account matches your search.")}
          </div>
        ) : (
          <div className={`ap-grid${filtered.length === 1 ? " single" : filtered.length <= 4 ? " few" : ""}`}>
            {filtered.map((c) => {
              const { tier } = classifyRank(c.rank?.rank);
              const roles = c.rank ? formatRankRoles(c.rank.roles) : "";
              return (
                <button
                  key={c.account}
                  type="button"
                  className={[
                    "ap-card",
                    c.active ? "is-active" : "",
                    tier !== "none" ? `tier-${tier}` : "",
                  ]
                    .filter(Boolean)
                    .join(" ")}
                  title={
                    c.active
                      ? tr("الحساب المتصل في Steam الحين — تشغيل فوري بدون إعادة تشغيل Steam", "Signed in to Steam now — instant launch")
                      : tr("اضغط للتبديل إلى هذا الحساب وتشغيل اللعبة", "Click to switch to this account and play")
                  }
                  onClick={() => choose(c)}
                >
                  {api.localImage(c.avatar) ? (
                    <img className={`ap-av ring-${c.active ? "active" : tier}`} src={api.localImage(c.avatar)!} alt="" />
                  ) : (
                    <span className={`ap-av placeholder ring-${c.active ? "active" : tier}`}>
                      {c.name.slice(0, 1).toUpperCase()}
                    </span>
                  )}
                  <div className="ap-card-body">
                    <div className="ap-card-top">
                      <span className="ap-card-name" dir="ltr">
                        {c.name}
                      </span>
                      <span className="ap-card-hrs">
                        {c.minutes > 0 ? playedText(c.minutes) : tr("جديد", "0h")}
                      </span>
                    </div>
                    <div className="ap-card-sub">
                      {c.active && <span className="ap-active-chip">{tr("متصل · فوري", "Active · Instant")}</span>}
                      {c.rank && (
                        <span className={`ap-rank-pill tier-${tier}`} title={formatRankTooltip(c.rank)}>
                          {api.localImage(c.rank.icon) && <img src={api.localImage(c.rank.icon)!} alt="" />}
                          <span>{c.rank.rank}</span>
                          {c.rank.change === "up" && <b className="up">▲</b>}
                          {c.rank.change === "down" && <b className="down">▼</b>}
                        </span>
                      )}
                      {c.rank?.level ? (
                        <span className="ap-lv" dir="ltr">
                          Lv {c.rank.level}
                        </span>
                      ) : null}
                      {roles && <span className="ap-roles">{roles}</span>}
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        )}

        {!pick.busy && (
          <footer className="ap-footer">
            {pick.choices.length > 1 ? (
              <label className="ap-toggle">
                <input type="checkbox" checked={rememberPick} onChange={(e) => setRememberPick(e.target.checked)} />
                <span className="ap-toggle-track" aria-hidden="true" />
                <span>{tr("خلّه الافتراضي لهذي اللعبة", "Make default for this game")}</span>
              </label>
            ) : (
              <span />
            )}
            <span className="ap-hint">
              {tr(
                "الحساب المتصل يشتغل فوراً · الباقي يتبدّل تلقائياً",
                "Active account starts instantly · Others switch automatically",
              )}
            </span>
          </footer>
        )}
      </div>
    </div>
  );
}

type SwitchAsk = { game: Game; target: SwitchTarget; busy: boolean };

/** «اللعبة على حساب ثاني، أبدّل؟» */
export function SwitchAskDialog({ switchAsk, setSwitchAsk, confirmSwitch }: {
  switchAsk: SwitchAsk;
  setSwitchAsk: (s: SwitchAsk | null) => void;
  confirmSwitch: () => void;
}) {
  return (
    <div className="overlay" onClick={() => !switchAsk.busy && setSwitchAsk(null)}>
      <div className="dialog" onClick={(e) => e.stopPropagation()}>
        <h2 dir="auto">
          {tr(
            `${switchAsk.game.name} على حساب ${switchAsk.target.name}`,
            `${switchAsk.game.name} is on the ${switchAsk.target.name} account`,
          )}
        </h2>
        <p className="dialog-text">
          {switchAsk.busy
            ? tr(
                "أبدّل الحساب بـ MESH Account Switcher وأنتظر Steam يدخل… لو السويتشر سألك سؤال، جاوبه.",
                "Switching the account with MESH Account Switcher and waiting for Steam to sign in… If the Switcher asks you something, answer it.",
              )
            : tr(
                "أبدّل لهالحساب بـ MESH Account Switcher؟ Steam بيعيد التشغيل، وبعدها أشغّل اللعبة لحالي.",
                "Switch to this account with MESH Account Switcher? Steam will restart, then I'll start the game.",
              )}
        </p>
        <div className="dialog-actions">
          <button className="btn" disabled={switchAsk.busy} onClick={() => setSwitchAsk(null)}>
            {tr("لا", "No")}
          </button>
          <button className="btn primary" disabled={switchAsk.busy} onClick={confirmSwitch}>
            {tr("بدّل وشغّل", "Switch and play")}
          </button>
        </div>
      </div>
    </div>
  );
}

/** «ليش لعبتي تقطّع؟»: اللي لقاه الفحص وكيف تصلحه. */
export function DiagnosisDialog({ diagnosis, setDiagnosis, selected, runDiagnosis }: {
  diagnosis: DiagnoseReport | "loading";
  setDiagnosis: (d: DiagnoseReport | "loading" | null) => void;
  selected: Game | null;
  runDiagnosis: (g: Game) => void;
}) {
  return (
    <div className="overlay" onClick={() => setDiagnosis(null)}>
      <div className="dialog wide diagnosis" onClick={(e) => e.stopPropagation()}>
        {diagnosis === "loading" ? (
          <>
            <h2>{tr("ليش لعبتي تقطّع؟", "Why does my game stutter?")}</h2>
            <p className="dialog-text">{tr("أفحص جهازك، ثانية…", "Checking your PC, one second…")}</p>
          </>
        ) : (
          <>
            <h2 dir="auto">{tr(`ليش ${diagnosis.game} تقطّع؟`, `Why does ${diagnosis.game} stutter?`)}</h2>
            {!diagnosis.gameRunning && (
              <p className="dialog-text">
                {tr("اللعبة مو شغالة الحين. الفحص أدق لو شغّلتها وفحصت وهي مفتوحة، عشان نشوف الرام والمعالج وقت اللعب.", "The game isn't running now. The check is more accurate with the game open, so RAM and CPU can be seen during play.")}
              </p>
            )}
            {diagnosis.findings.length === 0 ? (
              <p className="dialog-text">{tr("ما لقيت شي في جهازك يسبب تقطيع.", "Found nothing on your PC that causes stutter.")}</p>
            ) : (
              <ol className="findings">
                {diagnosis.findings.map((f) => (
                  <li key={f.title} className={f.level}>
                    <div className="finding-head">
                      <strong dir="rtl">{f.title}</strong>
                      <span className={`impact level-${f.level}`}>{LEVEL_LABEL[f.level]}</span>
                    </div>
                    <p>{f.why}</p>
                    {f.fix.length > 0 && (
                      <ul>
                        {f.fix.map((step) => (
                          <li key={step} dir="rtl">
                            {step}
                          </li>
                        ))}
                      </ul>
                    )}
                  </li>
                ))}
              </ol>
            )}
            {diagnosis.checked.length > 0 && (
              <details className="checked">
                <summary>{tr("اللي فحصته وطلع سليم", "Checked and fine")} ({diagnosis.checked.length})</summary>
                <ul>
                  {diagnosis.checked.map((line) => (
                    <li key={line} dir="rtl">
                      {line}
                    </li>
                  ))}
                </ul>
              </details>
            )}
            <div className="dialog-actions">
              <button className="btn" onClick={() => selected && runDiagnosis(selected)}>
                {tr("افحص مرة ثانية", "Check again")}
              </button>
              <button className="btn primary" onClick={() => setDiagnosis(null)}>
                {tr("تمام", "OK")}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
