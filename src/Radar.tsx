// رادار التخفيضات حسب ذوقك: ألعاب عليها تخفيض قوي مو عندك ولا في قائمتك، بس تشبه اللي تحبه.
// الذوق من أكثر الألعاب اللي لعبتها، ومن «ألعاب أحبها» (تبويب لحاله، وزنها أكبر).

import { useEffect, useState } from "react";
import Icon from "./Icon";
import * as api from "./api";
import { tr } from "./i18n";
import { currencyCode, money } from "./money";
import type { Radar as RadarState } from "./types";

const MOCK: RadarState = {
  fetchedAt: Date.now() / 1000,
  taste: ["RPG", "Hero Shooter", "Turn-Based Combat", "Fantasy", "Story Rich"],
  loves: { loves: [["1903340", "Clair Obscur: Expedition 33"]], ignore: [] },
  picks: [
    { appId: "1145360", name: "Hades", savings: 60, price: 9.99, normal: 24.99, dealId: "x", score: 82, why: ["Roguelike", "Action RPG", "Fantasy"] },
    { appId: "1091500", name: "Cyberpunk 2077", savings: 65, price: 20.99, normal: 59.99, dealId: "y", score: 64, why: ["RPG", "Story Rich"] },
  ],
};

interface Props {
  /** كم دولار = ريال (من أسعار الصرف في قائمة الرغبات). */
  usdToSar: (usd: number) => number | null;
  /** يضيف لعبة لقائمة رغباتك. */
  onAdd: (appId: string, name: string) => void;
  /** ألعاب قائمتك (عشان زر «أضف» يصير «بقائمتك»). */
  inList: string[];
}

export default function Radar({ usdToSar, onAdd, inList }: Props) {
  const [radar, setRadar] = useState<RadarState | null>(api.inApp ? null : MOCK);
  const [busy, setBusy] = useState(false);

  function load(force: boolean) {
    if (!api.inApp) return;
    setBusy(true);
    api
      .refreshRadar(force)
      .then(setRadar, () => {})
      .finally(() => setBusy(false));
  }

  useEffect(() => {
    if (!api.inApp) return;
    api.radarState().then((r) => {
      setRadar(r);
      // أول مرة، أو صار له أكثر من يوم
      load(false);
    });
  }, []);

  return (
    <div className="rd">
      <section className="st-card rd-taste">
        <h3>
          <Icon name="target" />{tr("ذوقك", "Your taste")}
          <small>{tr("من أكثر الألعاب اللي لعبتها، ومن اللي تحبها", "From the games you play most, and the ones you love")}</small>
        </h3>
        <div className="rd-chips">
          {(radar?.taste ?? []).map((t) => (
            <span key={t} className="rd-chip">
              {t}
            </span>
          ))}
          {radar && radar.taste.length === 0 && <small className="st-note">{tr("للحين ما عرفت ذوقك. أضف ألعاب تحبها من تبويب «❤ ألعاب أحبها».", "No taste yet. Add games in the \"❤ Games I love\" tab.")}</small>}
        </div>

      </section>

      <div className="wl-bar">
        <span className="wl-count">{tr("ألعاب عليها تخفيض قوي تشبه ذوقك", "Big discounts that match your taste")}</span>
        <button type="button" className="btn small" disabled={busy || !api.inApp} onClick={() => load(true)}>
          {busy ? tr("أدوّر…", "Searching…") : tr("حدّث", "Refresh")}
        </button>
      </div>

      {!radar || (busy && radar.picks.length === 0) ? (
        <p className="st-note">{tr("أدوّر على ألعاب تشبه ذوقك… أول مرة حوالي دقيقة، وبعدها ثواني.", "Finding games that match your taste… about a minute the first time, seconds after that.")}</p>
      ) : radar.picks.length === 0 ? (
        <p className="st-note">{tr("ما لقيت تخفيضات تناسب ذوقك الحين. جرّب «حدّث» بكرة.", "No matching deals right now. Try again tomorrow.")}</p>
      ) : (
        <div className="wl-grid">
          {radar.picks.map((p) => {
            const sar = usdToSar(p.price);
            const added = inList.includes(p.appId);
            return (
              <article key={p.appId} className="wl-card">
                <div className="wl-art">
                  <img
                    className="wl-open"
                    src={api.artOf(p.appId)?.header ?? `https://cdn.cloudflare.steamstatic.com/steam/apps/${p.appId}/header.jpg`}
                    alt=""
                    loading="lazy"
                    onClick={() => (api.inApp ? api.openSteamStore(p.appId) : api.openLink(`https://store.steampowered.com/app/${p.appId}`))}
                  />
                  <span className="wl-off">-{p.savings}%</span>
                  <span className="wl-twice rd-score" title={tr("كم تشبه ذوقك", "How well it matches your taste")}>
                    {p.score}%
                  </span>
                </div>
                <div className="wl-body">
                  <strong className="wl-name" dir="auto" title={p.name}>
                    {p.name}
                  </strong>
                  <small className="wl-from">{tr(`يشبه ذوقك: ${p.why.join("، ")}`, `Matches: ${p.why.join(", ")}`)}</small>
                  <div className="rd-price">
                    <s dir="ltr">${p.normal.toFixed(2)}</s>
                    <b dir="ltr">${p.price.toFixed(2)}</b>
                    {sar != null && currencyCode() !== "USD" && <small dir="ltr">≈ {money(sar)}</small>}
                  </div>
                  <div className="rd-actions">
                    <button type="button" className="btn small" onClick={() => (api.inApp ? api.openSteamStore(p.appId) : api.openLink(`https://store.steampowered.com/app/${p.appId}`))}>
                      {tr("افتحها في Steam", "Open in Steam")}
                    </button>
                    <button type="button" className={added ? "btn small" : "btn small primary"} disabled={added} onClick={() => onAdd(p.appId, p.name)}>
                      {added ? tr("بقائمتك ✓", "In your list ✓") : <><Icon name="heart" />{tr("أضف لقائمتي", "Add to my list")}</>}
                    </button>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
}
