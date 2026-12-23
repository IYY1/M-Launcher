// صفحة لعبة Epic المجانية داخل البرنامج: بانر كبير، مدة إنهاء اللعبة، وصف، صور وتريلر، وزر «خذها من Epic».

import { useEffect, useMemo, useState } from "react";
import * as api from "./api";
import { Media } from "./GamePage";
import { hoursText } from "./NewHome";
import { lang, tr } from "./i18n";
import type { FreeGame, Game } from "./types";
import "./GamePage.css";

interface Props {
  free: FreeGame;
  ownedGame: Game | null;
  onBack: () => void;
  onOpenOwned: (game: Game) => void;
}

export default function FreeGamePage({ free, ownedGame, onBack, onOpenOwned }: Props) {
  const [bundle, setBundle] = useState<api.FreeGameInfo | null | "loading">("loading");
  const [heroFail, setHeroFail] = useState(0);

  useEffect(() => {
    setBundle("loading");
    setHeroFail(0);
    if (!api.inApp) {
      setBundle(null);
      return;
    }
    let current = true;
    api.freeGameDetails(free.title, free.appId).then(
      (d) => current && setBundle(d),
      () => current && setBundle(null),
    );
    return () => {
      current = false;
    };
  }, [free.title, free.appId]);

  const data = bundle === "loading" ? null : bundle;
  const info = data?.details ?? null;
  const ttb = data?.timeToBeat ?? null;

  const heroSources = useMemo(() => {
    const list = [data?.hero, free.wideImage, info?.screenshots[0], free.image].filter((s): s is string => !!s);
    const out: string[] = [];
    for (const s of list) {
      if (!out.includes(s)) out.push(s);
    }
    return out;
  }, [data?.hero, free.wideImage, info?.screenshots, free.image]);

  useEffect(() => setHeroFail(0), [heroSources.join("\n")]);
  const heroArt = heroSources[heroFail] ?? null;

  const desc = info?.description || free.description || null;
  const fmtDate = (iso: string) =>
    iso ? new Date(iso).toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "long", year: "numeric" }) : "—";
  const shortDate = (iso: string) =>
    iso ? new Date(iso).toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "short" }) : "";

  const isSteam = free.store === "steam";
  const claimInStore = () => {
    if (isSteam && free.appId && api.inApp) {
      api.openSteamStore(free.appId).catch(() => api.openLink(free.url));
    } else if (!isSteam && api.inApp) {
      api.openEpicPage(free.url).catch(() => api.openLink(free.url));
    } else {
      api.openLink(free.url);
    }
  };

  return (
    <div className="gp">
      <section className="gp-hero">
        {heroArt && (
          <div className="gp-ambient" aria-hidden="true">
            <img src={heroArt} alt="" />
          </div>
        )}
        {heroArt && (
          <img
            key={heroArt}
            className="gp-hero-art"
            src={heroArt}
            alt=""
            onError={() => setHeroFail((f) => f + 1)}
          />
        )}
        <div className="gp-hero-fade" />
        <button type="button" className="gp-back" onClick={onBack}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M15 5l-7 7 7 7" />
          </svg>
          {tr("رجوع", "Back")}
        </button>
        <div className="gp-hero-text">
          <h1 dir="auto">{free.title}</h1>
          <div className="gp-meta">
            <span className="gp-pill">{isSteam ? "Steam" : "Epic Games"}</span>
            <span className={free.now ? "gp-pill free-now" : "gp-pill soft"}>
              {isSteam
                ? free.ends
                  ? tr(`خصم 100% لين ${shortDate(free.ends)}`, `100% off until ${shortDate(free.ends)}`)
                  : tr("مجانية الآن · خصم 100%", "Free now · 100% off")
                : free.now
                  ? tr(`مجانية لين ${shortDate(free.ends)}`, `Free until ${shortDate(free.ends)}`)
                  : tr(`مجانية من ${shortDate(free.starts)}`, `Free from ${shortDate(free.starts)}`)}
            </span>
            {ttb?.endless ? (
              <span className="gp-pill soft">{tr("بدون نهاية", "Endless")}</span>
            ) : ttb?.story !== null && ttb?.story !== undefined ? (
              <span className="gp-pill soft">{tr(`القصة ${hoursText(ttb.story)}`, `Story ${hoursText(ttb.story)}`)}</span>
            ) : null}
            {ownedGame && <span className="gp-pill soft">{tr("عندك في المكتبة", "Already in your library")}</span>}
          </div>
          <div className="gp-actions">
            <button type="button" className="gp-play" onClick={claimInStore}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 4v11M7 10.5 12 15.5l5-5M5 20h14" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
              </svg>
              {isSteam
                ? tr("خذها مجاناً من Steam", "Claim free on Steam")
                : free.now
                  ? tr("خذها مجاناً من Epic", "Claim free on Epic")
                  : tr("افتحها في Epic", "Open in Epic")}
            </button>
            <button type="button" className="gp-glass" onClick={() => api.openLink(free.url)}>
              {tr("افتح في المتصفح", "Open in browser")}
            </button>
            {ownedGame && (
              <button type="button" className="gp-glass" onClick={() => onOpenOwned(ownedGame)}>
                {tr("افتح نسختك بالمكتبة", "Open your library copy")}
              </button>
            )}
          </div>
        </div>
      </section>

      <div className="gp-overview">
        <div className="gp-main">
          <section className="gp-card">
            <h3>{tr("عن اللعبة", "About")}</h3>
            {bundle === "loading" && !desc ? (
              <div className="gp-skeleton">
                <span />
                <span />
                <span className="short" />
              </div>
            ) : desc || info ? (
              <>
                {desc && (
                  <p className="gp-desc" dir="auto">
                    {desc}
                  </p>
                )}
                {info && info.genres.length > 0 && (
                  <div className="gp-genres">
                    {info.genres.map((g) => (
                      <span key={g}>{g}</span>
                    ))}
                  </div>
                )}
                {info && (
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
                )}
              </>
            ) : (
              <p className="gp-muted">{tr("ما فيه وصف متاح حالياً. تقدر تفتح صفحتها في Epic للتفاصيل الكاملة.", "No description available yet. Open its Epic store page for full details.")}</p>
            )}
          </section>

          {info && (info.trailers.length > 0 || info.screenshots.length > 0) && <Media details={info} />}
        </div>

        <aside className="gp-aside">
          <section className="gp-card">
            <h3>{tr("مدة إنهاء اللعبة", "Time to beat")}</h3>
            {bundle === "loading" ? (
              <div className="gp-skeleton">
                <span />
                <span className="short" />
              </div>
            ) : ttb?.endless ? (
              <p className="gp-desc" style={{ margin: 0 }}>
                {tr("لعبة بدون نهاية (تقدر تلعبها قد ما تبي).", "Endless game (no main story finish).")}
              </p>
            ) : ttb && (ttb.story !== null || ttb.extras !== null || ttb.complete !== null) ? (
              <dl className="gp-facts">
                {ttb.story !== null && (
                  <div>
                    <dt>{tr("القصة الأساسية", "Main story")}</dt>
                    <dd>{hoursText(ttb.story)}</dd>
                  </div>
                )}
                {ttb.extras !== null && (
                  <div>
                    <dt>{tr("مع المهام الجانبية", "Main + extras")}</dt>
                    <dd>{hoursText(ttb.extras)}</dd>
                  </div>
                )}
                {ttb.complete !== null && (
                  <div>
                    <dt>{tr("تختيم 100%", "Completionist")}</dt>
                    <dd>{hoursText(ttb.complete)}</dd>
                  </div>
                )}
              </dl>
            ) : (
              <p className="gp-muted" style={{ margin: 0 }}>
                {tr("ما لقينا مدة مسجّلة لهاللعبة.", "No completion time recorded for this game.")}
              </p>
            )}
          </section>

          <section className="gp-card">
            <h3>{tr("تفاصيل العرض المجاني", "Free offer details")}</h3>
            <dl className="gp-facts">
              <div>
                <dt>{tr("الحالة", "Status")}</dt>
                <dd>{free.now ? tr("مجانية الآن — تبقى لك للأبد", "Free now — keep forever") : tr("قادمة قريباً", "Coming soon")}</dd>
              </div>
              <div>
                <dt>{tr("تبدأ", "Starts")}</dt>
                <dd>{fmtDate(free.starts)}</dd>
              </div>
              <div>
                <dt>{tr("تنتهي", "Ends")}</dt>
                <dd>{free.ends ? fmtDate(free.ends) : tr("لفترة محدودة (حسب Steam)", "Limited time (per Steam)")}</dd>
              </div>
              <div>
                <dt>{tr("المتجر", "Store")}</dt>
                <dd>{isSteam ? "Steam Store" : "Epic Games Store"}</dd>
              </div>
            </dl>
          </section>
        </aside>
      </div>
    </div>
  );
}
