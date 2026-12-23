// «ألعاب أحبها»: قائمة لحالها. تكتب اسم اللعبة وتطلع بصورتها، تضغطها ويطلع حولها قلب بحركة، وتنحفظ على طول.
// نفس الملف اللي يستخدمه رادار التخفيضات (radar-loves.json)، فكل لعبة هنا تخلي الرادار يعرف ذوقك أكثر.

import { useEffect, useRef, useState, type CSSProperties } from "react";
import Icon from "./Icon";
import * as api from "./api";
import { tr } from "./i18n";
import type { RadarLoves } from "./types";

const MOCK: RadarLoves = {
  loves: [
    ["1903340", "Clair Obscur: Expedition 33"],
    ["2767030", "Marvel Rivals"],
    ["1145360", "Hades"],
  ],
  ignore: [],
};

type Hit = { appId: string; name: string };

/** صورة اللعبة: من Steam لو جبنا رابطها، وإلا الرابط القديم، ولو ما فيه صورة نعرض اسمها. */
function Art({ appId, name }: Hit) {
  const [failed, setFailed] = useState(false);
  const src = api.artOf(appId)?.header ?? `https://cdn.cloudflare.steamstatic.com/steam/apps/${appId}/header.jpg`;
  if (failed) {
    return (
      <span className="lv-noart" dir="auto">
        {name}
      </span>
    );
  }
  return <img src={src} alt="" loading="lazy" onError={() => setFailed(true)} />;
}

/** قلب كبير ينبض وقلوب صغيرة تطير حوله. */
function HeartBurst() {
  return (
    <span className="lv-burst" aria-hidden="true">
      <span className="lv-burst-ring" />
      <span className="lv-burst-heart">
        <Icon name="heart" filled />
      </span>
      {Array.from({ length: 8 }, (_, i) => (
        <span key={i} className="lv-burst-mini" style={{ "--a": `${i * 45}deg` } as CSSProperties}>
          <Icon name="heart" filled />
        </span>
      ))}
    </span>
  );
}

export default function Loves() {
  const [loves, setLoves] = useState<RadarLoves | null>(api.inApp ? null : MOCK);
  const [term, setTerm] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  const [searching, setSearching] = useState(false);
  // اللعبة اللي انضافت توها (عشان حركة القلب)
  const [burst, setBurst] = useState<string | null>(null);
  const [, redraw] = useState(0);
  const asked = useRef(0);

  useEffect(() => {
    if (!api.inApp) return;
    api.radarState().then((r) => setLoves(r.loves), () => setLoves({ loves: [], ignore: [] }));
  }, []);

  // صور الألعاب (اللي في القائمة واللي في النتايج)
  const ids = [...(loves?.loves.map(([id]) => id) ?? []), ...hits.map((h) => h.appId)].join(",");
  useEffect(() => {
    if (!ids) return;
    api.loadSteamArt(ids.split(",")).then((got) => got && redraw((n) => n + 1));
  }, [ids]);

  // تدوير وانت تكتب
  useEffect(() => {
    const q = term.trim();
    if (q.length < 2) {
      setHits([]);
      setSearching(false);
      return;
    }
    const mine = ++asked.current;
    setSearching(true);
    const t = setTimeout(async () => {
      const found: Hit[] = api.inApp
        ? (await api.wishlistSearch(q).catch(() => [])).slice(0, 8).map(({ appId, name }) => ({ appId, name }))
        : [
            { appId: "1903340", name: "Clair Obscur: Expedition 33" },
            { appId: "1086940", name: "Baldur's Gate 3" },
            { appId: "1245620", name: "ELDEN RING" },
          ];
      if (mine !== asked.current) return;
      setHits(found);
      setSearching(false);
    }, 350);
    return () => clearTimeout(t);
  }, [term]);

  const list = loves?.loves ?? [];
  const loved = new Set(list.map(([id]) => id));

  function save(next: RadarLoves) {
    setLoves(next);
    if (api.inApp) api.setRadarLoves(next).catch(() => {});
  }

  function love(h: Hit) {
    if (!loves || loved.has(h.appId)) return;
    setBurst(h.appId);
    setTimeout(() => setBurst((b) => (b === h.appId ? null : b)), 1100);
    save({ ...loves, loves: [[h.appId, h.name], ...loves.loves] });
  }

  function unlove(appId: string) {
    if (!loves) return;
    save({ ...loves, loves: loves.loves.filter(([id]) => id !== appId) });
  }

  const openSteam = (appId: string) => (api.inApp ? api.openSteamStore(appId) : api.openLink(`https://store.steampowered.com/app/${appId}`));

  return (
    <div className="lv">
      <section className="st-card lv-head">
        <h3>
          <Icon name="heart" filled />{tr("ألعاب أحبها", "Games I love")}
          <small>{tr("حتى لو ما تلعبها كثير. الرادار يعتمد عليها أكثر من الساعات.", "Even if you don't play them much. The radar counts them more than hours.")}</small>
        </h3>
        <label className="lv-search">
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="11" cy="11" r="7" />
            <path d="M20 20l-3.5-3.5" />
          </svg>
          <input dir="auto" placeholder={tr("اكتب اسم لعبة تحبها…", "Type a game you love…")} value={term} onChange={(e) => setTerm(e.target.value)} />
          {searching && <span className="lv-spin" />}
        </label>

        {hits.length > 0 && (
          <div className="lv-hits">
            {hits.map((h) => {
              const on = loved.has(h.appId);
              return (
                <button key={h.appId} type="button" className={on ? "lv-hit on" : "lv-hit"} onClick={() => (on ? unlove(h.appId) : love(h))} title={on ? tr("بقائمتك (اضغط تشيلها)", "Loved (press to remove)") : tr("اضغط تحبها", "Press to love it")}>
                  <span className="lv-art">
                    <Art {...h} />
                    <span className="lv-heart">
                      <Icon name="heart" filled={on} />
                    </span>
                    {burst === h.appId && <HeartBurst />}
                  </span>
                  <span className="lv-name" dir="auto">
                    {h.name}
                  </span>
                </button>
              );
            })}
          </div>
        )}
        {!searching && term.trim().length >= 2 && hits.length === 0 && <p className="st-note">{tr("ما لقيت شي بهالاسم.", "Nothing found with that name.")}</p>}
      </section>

      {!loves ? (
        <p className="st-note">{tr("أجيب ألعابك…", "Loading your games…")}</p>
      ) : list.length === 0 ? (
        <div className="lv-empty">
          <span>
            <Icon name="heart" />
          </span>
          <p>{tr("للحين ما اخترت ألعاب. اكتب اسم لعبة فوق واضغطها.", "No games yet. Type a name above and press it.")}</p>
        </div>
      ) : (
        <>
          <div className="wl-bar">
            <span className="wl-count">{tr(`${list.length} ${list.length === 1 ? "لعبة" : "ألعاب"} تحبها`, `${list.length} loved ${list.length === 1 ? "game" : "games"}`)}</span>
          </div>
          <div className="lv-grid">
            {list.map(([appId, name]) => (
              <article key={appId} className={burst === appId ? "lv-card fresh" : "lv-card"}>
                <span className="lv-art" onClick={() => openSteam(appId)} title={tr("افتحها في Steam", "Open in Steam")}>
                  <Art appId={appId} name={name} />
                  <span className="lv-heart on">
                    <Icon name="heart" filled />
                  </span>
                  {burst === appId && <HeartBurst />}
                </span>
                <span className="lv-name" dir="auto" title={name}>
                  {name}
                </span>
                <button type="button" className="wl-x lv-remove" title={tr("شيلها من ألعاب أحبها", "Remove from loved games")} onClick={() => unlove(appId)}>
                  ×
                </button>
              </article>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
