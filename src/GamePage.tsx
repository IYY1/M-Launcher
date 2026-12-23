// صفحة اللعبة: بانر كبير فوق، وتحته تبويبات: «نظرة عامة» (وصف، صور، تريلر)، و«الكؤوس» (إنجازاتك)، و«الأداء والإعدادات».
// الأجزاء اللي تعتمد على حالة البرنامج (وقتك، المدة، الأداء) تجي جاهزة من App.

import { useEffect, useRef, useState } from "react";
import * as api from "./api";
import AchievementsSection from "./Achievements";
import { lang, tr } from "./i18n";
import { steamArt, storeStateText } from "./NewHome";
import { PLATFORM_LABEL, type Download, type Game, type GameDetails, type NewsItem, type Platform, type UserList } from "./types";
import "./GamePage.css";

export type GameTab = "overview" | "trophies" | "performance";

/** تفاصيل تجريبية لمعاينة التصميم في المتصفح. */
const MOCK_DETAILS: GameDetails = {
  steamId: "870780",
  description: tr(
    "بعد ما سيطر كيان غامض على مقر وكالة حكومية سرية في نيويورك، تصير جيسي فادن المديرة الجديدة وتحاول تسترجع السيطرة.",
    "After a secretive agency in New York is invaded by an otherworldly threat, you become the new Director struggling to regain Control.",
  ),
  genres: [tr("أكشن", "Action"), tr("مغامرة", "Adventure")],
  developers: ["Remedy Entertainment"],
  publishers: ["Remedy Entertainment"],
  release: "27 Aug, 2020",
  metacritic: 85,
  screenshots: [
    "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/870780/ss_8376498631b089e52fb5c75ffe119e0de5e6aed1.1920x1080.jpg",
  ],
  trailers: [],
};

interface Props {
  game: Game;
  /** آخر مرة لعبتها (ثواني يونكس)، لـ «وش الجديد من آخر مرة لعبتها». */
  lastPlayedAt?: number | null;
  minutes: number;
  download?: Download;
  hidden: boolean;
  lists: UserList[];
  tab: GameTab;
  onTab: (tab: GameTab) => void;
  onBack: () => void;
  onPlay: (from?: Platform) => void;
  onToggleHidden: () => void;
  onToggleList: (listId: string) => void;
  onNewList: (name: string) => void;
  /** بطاقات الجنب في «نظرة عامة» (وقتك، المدة، الملكية) */
  aside: React.ReactNode;
  /** محتوى تبويب «الأداء والإعدادات» */
  performance: React.ReactNode;
}

export default function GamePage(props: Props) {
  const { game } = props;
  const [details, setDetails] = useState<GameDetails | null | "loading">("loading");
  useEffect(() => {
    setDetails("loading");
    if (!api.inApp) {
      setDetails(game.platform === "steam" ? { ...MOCK_DETAILS, steamId: game.platformId } : null);
      return;
    }
    let current = true;
    api.gameDetails(game.id).then(
      (d) => current && setDetails(d),
      () => current && setDetails(null),
    );
    return () => {
      current = false;
    };
  }, [game.id]);
  const info = details === "loading" ? null : details;
  const scroller = useRef<HTMLDivElement>(null);
  useEffect(() => {
    scroller.current?.scrollTo({ top: 0 });
  }, [game.id]);

  return (
    <div className="gp" ref={scroller}>
      <GameHero {...props} steamId={info?.steamId} shot={info?.screenshots[0]} />

      <div className="gp-tabs" role="tablist">
        {(["overview", "trophies", "performance"] as GameTab[]).map((t) => (
          <button key={t} type="button" role="tab" aria-selected={props.tab === t} className={props.tab === t ? "active" : ""} onClick={() => props.onTab(t)}>
            {t === "overview" ? tr("نظرة عامة", "Overview") : t === "trophies" ? tr("الكؤوس", "Trophies") : tr("الأداء والإعدادات", "Performance & settings")}
          </button>
        ))}
      </div>

      {props.tab === "overview" ? (
        <div className="gp-overview">
          <div className="gp-main">
            <WhatsNew game={game} since={props.lastPlayedAt ?? null} />
            <GameNote game={game} />
            <section className="gp-card">
              <h3>{tr("عن اللعبة", "About")}</h3>
              {details === "loading" ? (
                <div className="gp-skeleton">
                  <span />
                  <span />
                  <span className="short" />
                </div>
              ) : info ? (
                <>
                  {info.description && (
                    <p className="gp-desc" dir="auto">
                      {info.description}
                    </p>
                  )}
                  {info.genres.length > 0 && (
                    <div className="gp-genres">
                      {info.genres.map((g) => (
                        <span key={g}>{g}</span>
                      ))}
                    </div>
                  )}
                  <dl className="gp-facts">
                    {info.developers.length > 0 && (
                      <div>
                        <dt>{tr("المطوّر", "Developer")}</dt>
                        <dd dir="auto">{info.developers.join("، ")}</dd>
                      </div>
                    )}
                    {info.publishers.length > 0 && info.publishers.join() !== info.developers.join() && (
                      <div>
                        <dt>{tr("الناشر", "Publisher")}</dt>
                        <dd dir="auto">{info.publishers.join("، ")}</dd>
                      </div>
                    )}
                    {info.release && (
                      <div>
                        <dt>{tr("نزلت", "Released")}</dt>
                        <dd dir="auto">{info.release}</dd>
                      </div>
                    )}
                    {info.metacritic !== null && (
                      <div>
                        <dt>Metacritic</dt>
                        <dd>
                          <span className={info.metacritic >= 75 ? "gp-score good" : info.metacritic >= 50 ? "gp-score mid" : "gp-score low"}>{info.metacritic}</span>
                        </dd>
                      </div>
                    )}
                  </dl>
                </>
              ) : (
                <p className="gp-muted">{tr("ما لقيت تفاصيل لهاللعبة في متجر Steam.", "No details for this game on the Steam store.")}</p>
              )}
            </section>
            {info && (info.trailers.length > 0 || info.screenshots.length > 0) && <Media details={info} />}
            <News game={game} />
          </div>
          <aside className="gp-aside">{props.aside}</aside>
        </div>
      ) : props.tab === "trophies" ? (
        <div className="gp-trophies">
          <AchievementsSection game={game} />
        </div>
      ) : (
        <div className="gp-perf-wrap">{props.performance}</div>
      )}
    </div>
  );
}

function GameHero(props: Props & { steamId?: string; shot?: string }) {
  const { game, minutes } = props;
  const art = steamArt(game, props.steamId);
  const cover = api.coverSources(game)[0] ?? null;
  const [wideFailed, setWideFailed] = useState(false);
  const [logoFailed, setLogoFailed] = useState(false);
  const [listsOpen, setListsOpen] = useState(false);
  const [newList, setNewList] = useState("");
  useEffect(() => {
    setWideFailed(false);
    setLogoFailed(false);
    setListsOpen(false);
  }, [game.id, props.steamId]);
  // بدون صورة Steam العريضة: أول صورة من المتجر.
  const wide = art && !wideFailed ? art.hero : (props.shot ?? null);
  const inLists = props.lists.filter((l) => l.games.includes(game.id)).length;

  return (
    <section className="gp-hero">
      {(wide || cover) && (
        <div className="gp-ambient" aria-hidden="true">
          <img src={wide ?? cover!} alt="" />
        </div>
      )}
      {wide ? (
        <img className="gp-hero-art" src={wide} alt="" onError={() => (wide === props.shot ? undefined : setWideFailed(true))} />
      ) : (
        cover && (
          <>
            <img className="gp-hero-art blurred" src={cover} alt="" />
            <img className="gp-hero-poster" src={cover} alt="" />
          </>
        )
      )}
      <div className="gp-hero-fade" />
      <button type="button" className="gp-back" onClick={props.onBack}>
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M15 5l-7 7 7 7" />
        </svg>
        {tr("رجوع", "Back")}
      </button>
      <div className="gp-hero-text">
        {art && !logoFailed ? (
          <img className="gp-logo" src={art.logo} alt={game.name} onError={() => setLogoFailed(true)} />
        ) : (
          <h1 dir="auto">{game.name}</h1>
        )}
        <div className="gp-meta">
          {[game.platform, ...game.alternatives.map((a) => a.platform)].map((p) => (
            <span key={p} className="gp-pill">
              {PLATFORM_LABEL[p]}
            </span>
          ))}
          {props.download ? (
            <span className={props.download.update ? "gp-pill update" : "gp-pill downloading"}>{storeStateText(props.download)}</span>
          ) : (
            <span className="gp-pill soft">{game.installed ? tr("مثبّتة", "Installed") : tr("في المكتبة، مو مثبتة", "In library, not installed")}</span>
          )}
          {props.hidden && <span className="gp-pill soft">{tr("مخفية", "Hidden")}</span>}
          {minutes > 0 && <span className="gp-meta-text">{tr(`لعبت ${playedHours(minutes)}`, `Played ${playedHours(minutes)}`)}</span>}
        </div>
        <div className="gp-actions">
          {!(game.platform === "external" && !game.installed) && (
            <button type="button" className="gp-play" onClick={() => props.onPlay()}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M8 5v14l11-7z" />
              </svg>
              {!game.installed ? tr("ثبّت", "Install") : props.download?.update ? tr("حدّث", "Update") : tr("العب", "Play")}
            </button>
          )}
          {game.alternatives.map((alt) => (
            <button key={alt.platform} type="button" className="gp-glass" onClick={() => props.onPlay(alt.platform)}>
              {tr("من", "From")} {PLATFORM_LABEL[alt.platform]}
            </button>
          ))}
          <button type="button" className={props.hidden ? "gp-glass on" : "gp-glass"} onClick={props.onToggleHidden} title={props.hidden ? tr("ترجع تطلع في الرئيسية", "Show it on the home page again") : tr("ما تطلع في الرئيسية. تلقاها من فلتر «المخفية»", "Hide it from the home page. Find it with the Hidden filter")}>
            <svg viewBox="0 0 24 24" aria-hidden="true">
              {props.hidden ? (
                <>
                  <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z" />
                  <circle cx="12" cy="12" r="3" />
                </>
              ) : (
                <>
                  <path d="M3 3l18 18M10.6 5.1A10 10 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.2 4.2M6.6 6.6C3.8 8.4 2 12 2 12s3.5 7 10 7a9.7 9.7 0 0 0 5.4-1.6" />
                  <path d="M9.9 9.9a3 3 0 0 0 4.2 4.2" />
                </>
              )}
            </svg>
            {props.hidden ? tr("أظهرها", "Unhide") : tr("أخفها", "Hide")}
          </button>
          <div className="gp-lists">
            <button type="button" className={inLists ? "gp-glass on" : "gp-glass"} aria-expanded={listsOpen} onClick={() => setListsOpen(!listsOpen)}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M6 3h12v18l-6-4-6 4z" />
              </svg>
              {inLists ? tr(`في ${inLists} قائمة`, `In ${inLists} list${inLists > 1 ? "s" : ""}`) : tr("أضف لقائمة", "Add to list")}
            </button>
            {listsOpen && (
              <div className="gp-lists-menu">
                {props.lists.length === 0 && <p className="gp-muted">{tr("ما عندك قوائم بعد. سوّ أول وحدة:", "No lists yet. Make your first one:")}</p>}
                {props.lists.map((l) => (
                  <label key={l.id} className="gp-list-row">
                    <input type="checkbox" checked={l.games.includes(game.id)} onChange={() => props.onToggleList(l.id)} />
                    <span dir="auto">{l.name}</span>
                    <small>{l.games.length}</small>
                  </label>
                ))}
                <form
                  className="gp-new-list"
                  onSubmit={(e) => {
                    e.preventDefault();
                    if (!newList.trim()) return;
                    props.onNewList(newList.trim());
                    setNewList("");
                  }}
                >
                  <input dir="auto" placeholder={tr("قائمة جديدة، مثلاً: مع الشباب", "New list, e.g. With friends")} value={newList} onChange={(e) => setNewList(e.target.value)} />
                  <button type="submit" className="btn primary" disabled={!newList.trim()}>
                    {tr("أضف", "Add")}
                  </button>
                </form>
              </div>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}

const playedHours = (minutes: number) =>
  minutes < 60 ? tr(`${minutes} دقيقة`, `${minutes} min`) : tr(`${Math.round(minutes / 6) / 10} ساعة`, `${Math.round(minutes / 6) / 10} h`);

/** آخر أخبار اللعبة وتحديثاتها (إعلانات المطوّر في Steam). */
/** ملاحظتك على اللعبة: «وقفت عند الزعيم الثالث». تنحفظ لحالها وانت تكتب. فاضية = زر صغير بس. */
function GameNote({ game }: { game: Game }) {
  const [text, setText] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [saved, setSaved] = useState(true);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    setText(null);
    setOpen(false);
    let current = true;
    api.gameNote(game.id).then(
      (n) => current && setText(n.text),
      () => current && setText(""),
    );
    return () => {
      current = false;
    };
  }, [game.id]);
  // يحفظ بعد ما توقف كتابة ثانية، وقبل ما تطلع من الصفحة
  const save = (value: string) => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => {
      api.setGameNote(game.id, value).then(() => setSaved(true), () => {});
    }, 800);
  };
  useEffect(
    () => () => {
      if (timer.current) clearTimeout(timer.current);
    },
    [],
  );
  if (text === null) return null;
  if (!text && !open) {
    return (
      <button type="button" className="gp-note-add" onClick={() => setOpen(true)}>
        {tr("＋ اكتب ملاحظة لهاللعبة (وين وقفت، وش ناوي تسوي…)", "+ Write a note for this game (where you stopped, what you plan to do…)")}
      </button>
    );
  }
  return (
    <section className="gp-card gp-note">
      <h3>
        {tr("ملاحظتك", "Your note")}
        <small>{saved ? tr("محفوظة ✓", "Saved ✓") : tr("أحفظ…", "Saving…")}</small>
      </h3>
      <textarea
        dir="auto"
        value={text}
        autoFocus={open && !text}
        placeholder={tr("مثلاً: وقفت قبل زعيم القلعة، لازم أرفع اللفل.", "e.g. Stopped before the castle boss, need to level up.")}
        rows={Math.min(8, Math.max(2, text.split("\n").length + 1))}
        onChange={(e) => {
          setText(e.target.value);
          setSaved(false);
          save(e.target.value);
        }}
        onBlur={() => {
          if (timer.current) clearTimeout(timer.current);
          api.setGameNote(game.id, text).then(() => setSaved(true), () => {});
        }}
      />
    </section>
  );
}

/** «من آخر مرة لعبتها (قبل 3 أسابيع) نزل: ...»: الأخبار والتحديثات اللي نزلت بعد آخر مرة لعبت. */
function WhatsNew({ game, since }: { game: Game; since: number | null }) {
  const [news, setNews] = useState<NewsItem[] | null>(null);
  useEffect(() => {
    setNews(null);
    if (!since) return;
    if (!api.inApp) {
      setNews([
        { title: "Patch Notes: Version 1.4", url: "https://store.steampowered.com", date: Date.now() / 1000 - 86400 * 2, summary: "", isUpdate: true },
        { title: "Halloween event is live", url: "https://store.steampowered.com", date: Date.now() / 1000 - 86400 * 9, summary: "", isUpdate: false },
      ]);
      return;
    }
    let current = true;
    api.gameNews(game.id).then(
      (n) => current && setNews(n),
      () => current && setNews([]),
    );
    return () => {
      current = false;
    };
  }, [game.id, since]);
  if (!since || !news) return null;
  const fresh = news.filter((n) => n.date > since).sort((a, b) => b.date - a.date);
  if (fresh.length === 0) return null;
  const days = Math.max(0, Math.floor((Date.now() / 1000 - since) / 86400));
  // العدد بالعربي: «أسبوع، أسبوعين، 3 أسابيع، 11 أسبوع»
  const count = (n: number, one: string, two: string, few: string, many: string) => (n === 1 ? one : n === 2 ? two : n <= 10 ? `${n} ${few}` : `${n} ${many}`);
  const weeks = Math.round(days / 7);
  const months = Math.round(days / 30);
  const ago =
    days === 0
      ? tr("اليوم", "today")
      : days === 1
        ? tr("أمس", "yesterday")
        : days < 14
          ? tr(`قبل ${count(days, "يوم", "يومين", "أيام", "يوم")}`, `${days} days ago`)
          : days < 60
            ? tr(`قبل ${count(weeks, "أسبوع", "أسبوعين", "أسابيع", "أسبوع")}`, `${weeks} weeks ago`)
            : tr(`قبل ${count(months, "شهر", "شهرين", "شهور", "شهر")}`, `${months} months ago`);
  const updates = fresh.filter((n) => n.isUpdate).length;
  const posts = fresh.length - updates;
  const arUpdates = updates > 0 ? count(updates, "تحديث", "تحديثين", "تحديثات", "تحديث") : "";
  const arPosts = posts > 0 ? count(posts, "خبر", "خبرين", "أخبار", "خبر") : "";
  const enUpdates = updates > 0 ? `${updates} update${updates === 1 ? "" : "s"}` : "";
  const enPosts = posts > 0 ? `${posts} news post${posts === 1 ? "" : "s"}` : "";
  const what = tr(`نزل ${[arUpdates, arPosts].filter(Boolean).join(" و")}`, [enUpdates, enPosts].filter(Boolean).join(" and "));
  return (
    <section className="gp-card gp-whatsnew">
      <h3>
        {tr("وش الجديد من آخر مرة لعبتها", "What's new since you last played")}
        <small>{tr(`آخر مرة لعبت ${ago}، ومن وقتها ${what}`, `You last played ${ago}; since then: ${what}`)}</small>
      </h3>
      <ul>
        {fresh.slice(0, 4).map((n, i) => (
          <li key={`${n.date}-${i}`}>
            <button type="button" className="link-btn" onClick={() => api.openSteamUrl(n.url)} title={tr("افتحه في تطبيق Steam", "Open in Steam")}>
              {n.isUpdate && <span className="gp-news-tag">{tr("تحديث", "Update")}</span>}
              <bdi dir="auto">{n.title}</bdi>
            </button>
            <small>{new Date(n.date * 1000).toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "short" })}</small>
          </li>
        ))}
      </ul>
    </section>
  );
}

function News({ game }: { game: Game }) {
  const [news, setNews] = useState<NewsItem[] | null>(null);
  useEffect(() => {
    setNews(null);
    if (!api.inApp) {
      setNews([
        { title: "Patch Notes: Version 1.4", url: "https://store.steampowered.com", date: Date.now() / 1000 - 86400 * 2, summary: tr("إصلاحات للأداء، وتحسين التحميل، وتعديلات على الأسلحة.", "Performance fixes, faster loading and weapon tweaks."), isUpdate: true },
        { title: "Halloween event is live", url: "https://store.steampowered.com", date: Date.now() / 1000 - 86400 * 20, summary: tr("حدث جديد لين نهاية الشهر.", "A new event until the end of the month."), isUpdate: false },
      ]);
      return;
    }
    let current = true;
    api.gameNews(game.id).then(
      (n) => current && setNews(n),
      () => current && setNews([]),
    );
    return () => {
      current = false;
    };
  }, [game.id]);
  if (news !== null && news.length === 0) return null;
  const when = (secs: number) =>
    new Date(secs * 1000).toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "short", year: "numeric" });
  return (
    <section className="gp-card">
      <h3>
        {tr("آخر الأخبار والتحديثات", "Latest news and updates")}
        <small>{tr("من المطوّر في Steam", "From the developer on Steam")}</small>
      </h3>
      {news === null ? (
        <div className="gp-skeleton">
          <span />
          <span className="short" />
        </div>
      ) : (
        <div className="gp-news">
          {news.slice(0, 5).map((n, i) => (
            <button key={`${n.date}-${i}`} type="button" className="gp-news-item" onClick={() => api.openSteamUrl(n.url)} title={tr("افتحه في تطبيق Steam", "Open in Steam")}>
              <span className="gp-news-top">
                {n.isUpdate && <span className="gp-news-tag">{tr("تحديث", "Update")}</span>}
                <strong dir="auto">{n.title}</strong>
              </span>
              {n.summary && (
                <span className="gp-news-summary" dir="auto">
                  {n.summary}
                </span>
              )}
              <small>{when(n.date)}</small>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

/** التريلرات والصور: عارض كبير، وتحته الصور المصغرة. */
export function Media({ details }: { details: GameDetails }) {
  type Item = { kind: "video"; hls: string; thumb: string; name: string } | { kind: "image"; src: string };
  const items: Item[] = [
    ...details.trailers.map((t) => ({ kind: "video" as const, hls: t.hls, thumb: t.thumbnail, name: t.name })),
    ...details.screenshots.map((src) => ({ kind: "image" as const, src })),
  ];
  const [index, setIndex] = useState(0);
  useEffect(() => {
    setIndex(0);
  }, [details.steamId]);
  const item = items[Math.min(index, items.length - 1)];
  const poster = details.screenshots[0];
  // المستخدم اختار بنفسه (مو أول ما تنفتح الصفحة): التريلر اللي يختاره يشتغل على طول.
  const [picked, setPicked] = useState(false);
  const move = (dir: number) => {
    setPicked(true);
    setIndex((i) => (i + dir + items.length) % items.length);
  };

  return (
    <section className="gp-card gp-media">
      <div className="gp-viewer">
        {item.kind === "video" ? <Trailer key={item.hls} src={item.hls} poster={item.thumb || poster} autoStart={picked} /> : <img key={item.src} src={item.src} alt="" />}
        {items.length > 1 && (
          <>
            <button type="button" className="gp-nav prev" aria-label={tr("السابق", "Previous")} onClick={() => move(-1)}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M15 5l-7 7 7 7" />
              </svg>
            </button>
            <button type="button" className="gp-nav next" aria-label={tr("التالي", "Next")} onClick={() => move(1)}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M9 5l7 7-7 7" />
              </svg>
            </button>
          </>
        )}
      </div>
      {items.length > 1 && (
        <div className="gp-thumbs">
          {items.map((it, i) => (
            <button key={i} type="button" className={i === index ? "current" : ""} onClick={() => {
                setPicked(true);
                setIndex(i);
              }}>
              <img src={it.kind === "video" ? it.thumb || poster : it.src} alt="" loading="lazy" />
              {it.kind === "video" && (
                <span className="gp-thumb-play" aria-hidden="true">
                  <svg viewBox="0 0 24 24">
                    <path d="M8 5v14l11-7z" />
                  </svg>
                </span>
              )}
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

/** تريلر Steam (HLS). hls.js ينحمل بس لما تضغط تشغيل. */
function Trailer({ src, poster, autoStart }: { src: string; poster?: string; autoStart?: boolean }) {
  const video = useRef<HTMLVideoElement>(null);
  const [started, setStarted] = useState(!!autoStart);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (!started || !video.current) return;
    const el = video.current;
    let destroy: (() => void) | null = null;
    (async () => {
      if (el.canPlayType("application/vnd.apple.mpegurl")) {
        el.src = src;
      } else {
        const { default: Hls } = await import("hls.js");
        if (!Hls.isSupported()) {
          setFailed(true);
          return;
        }
        const hls = new Hls({ capLevelToPlayerSize: true });
        hls.loadSource(src);
        hls.attachMedia(el);
        hls.on(Hls.Events.ERROR, (_e, data) => data.fatal && setFailed(true));
        destroy = () => hls.destroy();
      }
      el.play().catch(() => {});
    })();
    return () => destroy?.();
  }, [started, src]);

  if (!started) {
    return (
      <button type="button" className="gp-trailer-cover" onClick={() => setStarted(true)}>
        {poster && <img src={poster} alt="" />}
        <span className="gp-big-play" aria-hidden="true">
          <svg viewBox="0 0 24 24">
            <path d="M8 5v14l11-7z" />
          </svg>
        </span>
        <span className="gp-trailer-label">{tr("شغّل التريلر", "Play trailer")}</span>
      </button>
    );
  }
  if (failed) return <p className="gp-muted gp-center">{tr("ما قدرت أشغل التريلر.", "Couldn't play the trailer.")}</p>;
  return <video ref={video} controls playsInline poster={poster} />;
}
