// الواجهة الرئيسية: بانر كبير للعبة، خلفية من ألوان اللعبة، وصفوف حسب لعبك.

import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as api from "./api";
import { ALWAYS_ON } from "./appShared";
import { lang, tr } from "./i18n";
import { PLATFORM_LABEL, type Download, type FreeGame, type Game } from "./types";
import "./NewHome.css";

/** صور Steam العريضة: الخلفية الكبيرة وشعار اللعبة. للمتاجر الثانية نستخدم الغلاف. */
export function steamArt(game: Game, steamId?: string) {
  const id = game.platform === "steam" ? game.platformId : steamId;
  if (!id || !/^\d+$/.test(id)) return null;
  const base = `https://cdn.cloudflare.steamstatic.com/steam/apps/${id}`;
  const art = api.artOf(id);
  return { hero: art?.hero ?? `${base}/library_hero.jpg`, logo: art?.logo ?? `${base}/logo.png` };
}

/** خلط عشوائي ثابت بنفس البذرة عشان ما يرتج الصف مع كل إعادة رسم، ويتجدد فقط عند تغيير البذرة. */
function seededShuffle<T>(items: T[], seed: number): T[] {
  const out = [...items];
  let s = seed | 0;
  for (let i = out.length - 1; i > 0; i--) {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    const r = ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    const j = Math.floor(r * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** نص نسبي لآخر مرة لعبت فيها اللعبة (اليوم / أمس / قبل X أيام) بدون زحمة للتواريخ القديمة. */
function relativePlayedText(iso: string | null): string | null {
  if (!iso) return null;
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  let playedDay: number;
  if (m) {
    playedDay = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])).getTime();
  } else {
    const parsed = new Date(iso);
    if (Number.isNaN(parsed.getTime())) return null;
    playedDay = new Date(parsed.getFullYear(), parsed.getMonth(), parsed.getDate()).getTime();
  }
  const now = new Date();
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const diff = Math.round((today - playedDay) / 86_400_000);
  if (diff < 0 || diff > 30) return null;
  if (diff === 0) return tr("آخر لعب: اليوم", "Played today");
  if (diff === 1) return tr("آخر لعب: أمس", "Played yesterday");
  if (diff === 2) return tr("آخر لعب: قبل يومين", "Played 2d ago");
  if (diff < 7) return tr(`آخر لعب: قبل ${diff} أيام`, `Played ${diff}d ago`);
  const weeks = Math.floor(diff / 7);
  if (weeks === 1) return tr("آخر لعب: قبل أسبوع", "Played 1w ago");
  if (weeks === 2) return tr("آخر لعب: قبل أسبوعين", "Played 2w ago");
  return tr(`آخر لعب: قبل ${weeks} أسابيع`, `Played ${weeks}w ago`);
}

/** شعارات صغيرة لكل المتاجر (SVG خفيف جداً < 2KB، صفر استهلاك). */
export const STORE_ICON: Record<string, string> = {
  steam: "M11.979 0C5.678 0 .511 4.86.022 11.037l6.432 2.658c.545-.371 1.203-.59 1.912-.59.063 0 .125.004.188.006l2.861-4.142V8.91c0-2.495 2.028-4.524 4.524-4.524 2.494 0 4.524 2.031 4.524 4.527s-2.03 4.525-4.524 4.525h-.105l-4.076 2.911c0 .052.004.105.004.159 0 1.875-1.515 3.396-3.39 3.396-1.635 0-3.016-1.173-3.331-2.727L.436 15.27C1.862 20.307 6.486 24 11.979 24c6.627 0 11.999-5.373 11.999-12S18.605 0 11.979 0zM7.54 18.21l-1.473-.61c.262.543.714.999 1.314 1.25 1.297.539 2.793-.076 3.332-1.375.263-.63.264-1.319.005-1.949s-.75-1.121-1.377-1.383c-.624-.26-1.29-.249-1.878-.03l1.523.63c.956.4 1.409 1.5 1.009 2.455-.397.957-1.497 1.41-2.454 1.012H7.54zm11.415-9.303c0-1.662-1.353-3.015-3.015-3.015-1.665 0-3.015 1.353-3.015 3.015 0 1.665 1.35 3.015 3.015 3.015 1.663 0 3.015-1.35 3.015-3.015zm-5.273-.005c0-1.252 1.013-2.266 2.265-2.266 1.249 0 2.266 1.014 2.266 2.266 0 1.251-1.017 2.265-2.266 2.265-1.253 0-2.265-1.014-2.265-2.265z",
  epic: "M3.537 0C2.165 0 1.66.506 1.66 1.879V18.44a4.262 4.262 0 00.02.433c.031.3.037.59.316.92.027.033.311.245.311.245.153.075.258.13.43.2l8.335 3.491c.433.199.614.276.928.27h.002c.314.006.495-.071.928-.27l8.335-3.492c.172-.07.277-.124.43-.2 0 0 .284-.211.311-.243.28-.33.285-.621.316-.92a4.261 4.261 0 00.02-.434V1.879c0-1.373-.506-1.88-1.878-1.88zm13.366 3.11h.68c1.138 0 1.688.553 1.688 1.696v1.88h-1.374v-1.8c0-.369-.17-.54-.523-.54h-.235c-.367 0-.537.17-.537.539v5.81c0 .369.17.54.537.54h.262c.353 0 .523-.171.523-.54V8.619h1.373v2.143c0 1.144-.562 1.71-1.7 1.71h-.694c-1.138 0-1.7-.566-1.7-1.71V4.82c0-1.144.562-1.709 1.7-1.709zm-12.186.08h3.114v1.274H6.117v2.603h1.648v1.275H6.117v2.774h1.74v1.275h-3.14zm3.816 0h2.198c1.138 0 1.7.564 1.7 1.708v2.445c0 1.144-.562 1.71-1.7 1.71h-.799v3.338h-1.4zm4.53 0h1.4v9.201h-1.4zm-3.13 1.235v3.392h.575c.354 0 .523-.171.523-.54V4.965c0-.368-.17-.54-.523-.54zm-3.74 10.147a1.708 1.708 0 01.591.108 1.745 1.745 0 01.49.299l-.452.546a1.247 1.247 0 00-.308-.195.91.91 0 00-.363-.068.658.658 0 00-.28.06.703.703 0 00-.224.163.783.783 0 00-.151.243.799.799 0 00-.056.299v.008a.852.852 0 00.056.31.7.7 0 00.157.245.736.736 0 00.238.16.774.774 0 00.303.058.79.79 0 00.445-.116v-.339h-.548v-.565H7.37v1.255a2.019 2.019 0 01-.524.307 1.789 1.789 0 01-.683.123 1.642 1.642 0 01-.602-.107 1.46 1.46 0 01-.478-.3 1.371 1.371 0 01-.318-.455 1.438 1.438 0 01-.115-.58v-.008a1.426 1.426 0 01.113-.57 1.449 1.449 0 01.312-.46 1.418 1.418 0 01.474-.309 1.58 1.58 0 01.598-.111 1.708 1.708 0 01.045 0zm11.963.008a2.006 2.006 0 01.612.094 1.61 1.61 0 01.507.277l-.386.546a1.562 1.562 0 00-.39-.205 1.178 1.178 0 00-.388-.07.347.347 0 00-.208.052.154.154 0 00-.07.127v.008a.158.158 0 00.022.084.198.198 0 00.076.066.831.831 0 00.147.06c.062.02.14.04.236.061a3.389 3.389 0 01.43.122 1.292 1.292 0 01.328.17.678.678 0 01.207.24.739.739 0 01.071.337v.008a.865.865 0 01-.081.382.82.82 0 01-.229.285 1.032 1.032 0 01-.353.18 1.606 1.606 0 01-.46.061 2.16 2.16 0 01-.71-.116 1.718 1.718 0 01-.593-.346l.43-.514c.277.223.578.335.9.335a.457.457 0 00.236-.05.157.157 0 00.082-.142v-.008a.15.15 0 00-.02-.077.204.204 0 00-.073-.066.753.753 0 00-.143-.062 2.45 2.45 0 00-.233-.062 5.036 5.036 0 01-.413-.113 1.26 1.26 0 01-.331-.16.72.72 0 01-.222-.243.73.73 0 01-.082-.36v-.008a.863.863 0 01.074-.359.794.794 0 01.214-.283 1.007 1.007 0 01.34-.185 1.423 1.423 0 01.448-.066 2.006 2.006 0 01.025 0zm-9.358.025h.742l1.183 2.81h-.825l-.203-.499H8.623l-.198.498h-.81zm2.197.02h.814l.663 1.08.663-1.08h.814v2.79h-.766v-1.602l-.711 1.091h-.016l-.707-1.083v1.593h-.754zm3.469 0h2.235v.658h-1.473v.422h1.334v.61h-1.334v.442h1.493v.658h-2.255zm-5.3.897l-.315.793h.624zm-1.145 5.19h8.014l-4.09 1.348z",
  xbox: "M4.102 21.033C6.211 22.881 8.977 24 12 24c3.026 0 5.789-1.119 7.902-2.967 1.877-1.912-4.316-8.709-7.902-11.417-3.582 2.708-9.779 9.505-7.898 11.417zm11.16-14.406c2.5 2.961 7.484 10.313 6.076 12.912 1.66-2.043 2.662-4.642 2.662-7.539 0-4.124-2.08-7.764-5.252-9.927-.02-.01-.04-.014-.061-.014-.921 0-2.444 1.385-3.425 4.568zM12 0C9.756 0 7.656.64 5.875 1.74c1.384.075 3.53 1.078 6.125 3.437 2.596-2.359 4.742-3.362 6.126-3.437C16.345.64 14.244 0 12 0zM5.313 2.059C2.111 4.219 0 7.868 0 12c0 2.897 1.002 5.496 2.662 7.539-1.408-2.599 3.576-9.951 6.076-12.912-.981-3.183-2.504-4.568-3.425-4.568z",
  battlenet: "M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm0 3.2c3.75 0 6.8 3.05 6.8 6.8 0 1.44-.45 2.78-1.22 3.88-.56-2.66-2.45-4.7-5.58-5.15 2.02-1.12 3.38-2.8 3.65-4.5-.97-.65-2.14-1.03-3.65-1.03zm-6.8 6.8c0-1.44.45-2.78 1.22-3.88.56 2.66 2.45 4.7 5.58 5.15-2.02 1.12-3.38 2.8-3.65 4.5.97.65 2.14 1.03 3.65 1.03-3.75 0-6.8-3.05-6.8-6.8z",
  riot: "M12.534 21.77l-1.09-2.81 10.52.54-.451 4.5zM15.06 0L.307 6.969 2.59 17.471H5.6l-.52-7.512.461-.144 1.81 7.656h3.126l-.116-9.15.462-.144 1.582 9.294h3.31l.78-11.053.462-.144.82 11.197h4.376l1.54-15.37Z",
  rockstar: "M18.7 14.3c1.6-.6 2.7-1.9 2.7-3.9 0-2.9-2.2-4.4-5.7-4.4H6.1L3.3 18h4.1l1-4.3h2.8c1.4 0 2.1.6 2 2l-.3 2.3h4.1l.4-2.8c.1-1.3-.3-2.3-1.4-2.9h2.7zm-5.2-3.2H9.1l.6-2.5h4.1c1.3 0 2 .5 2 1.3 0 .8-.8 1.2-2.3 1.2zM19.8 17.2l1.2 2.4 2.6.4-1.9 1.8.4 2.6-2.3-1.2-2.3 1.2.4-2.6-1.9-1.8 2.6-.4z",
  gog: "M12 2a10 10 0 100 20 10 10 0 000-20zm-4.5 7.2h3.2v1.6H9v2.4h1.7v-1.1h1.5v2.7H7.5V9.2zm5.5 0h3.5v5.6H13V9.2zm1.5 1.5v2.6h.5v-2.6h-.5z",
  ea: "M13.7 5.5L9.8 11.8H16L13.7 5.5zM12 2L2 19h4.4l2.1-3.6h7l1.3 3.6H22L12 2z",
  ubisoft: "M12 2a10 10 0 100 20 10 10 0 000-20zm0 3.2a6.8 6.8 0 016.2 9.6c-.8 1.7-2.6 2.7-4.6 2.4a4.4 4.4 0 01-3.8-4.5 3.1 3.1 0 013.2-3.1 2.2 2.2 0 012.2 2.3c0 1-.8 1.8-1.8 1.8a1.2 1.2 0 01-1.2-1.2c0-.5.4-.9.9-.9.3 0 .5.2.5.4a.5.5 0 01-.5.5c.7.2 1.3-.3 1.3-1 0-.9-.8-1.6-1.7-1.6a2.3 2.3 0 00-2.3 2.4c0 1.9 1.5 3.4 3.4 3.5a3.7 3.7 0 003.7-3.7A5.5 5.5 0 0012 6.6 5.5 5.5 0 006.5 12c0 2.5 1.6 4.7 4 5.3A6.8 6.8 0 0112 5.2z",
  amazon: "M19.5 17.6c-2.2 1.7-5.4 2.6-8.1 2.6-3.8 0-7.2-1.4-9.8-3.7-.2-.2 0-.4.2-.3 2.8 1.6 6.3 2.6 9.8 2.6 2.4 0 5-.5 7.4-1.5.4-.2.7.2.5.3zm.9-1c-.3-.4-1.9-.2-2.6-.1-.2 0-.2-.2-.1-.3 1.3-.9 3.4-.6 3.6-.3.3.3-.1 2.5-1.3 3.5-.2.1-.3.1-.3-.1.3-.7.9-2.3.7-2.7zM15.4 13.7c-.2-.3-.5-.6-.5-1.2V8.8c0-1.6.1-3-1-4.1-.9-.9-2.4-1.2-3.6-1.2-2.2 0-4.3.8-4.8 3.2-.1.3.2.4.4.5l2.2.2c.2 0 .4-.2.4-.5.2-.9.9-1.3 1.7-1.3.4 0 .9.2 1.1.6.3.4.2 1 .2 1.5v.3c-1.1.1-2.5.2-3.6.7-1.2.5-2.1 1.5-2.1 3 0 1.9 1.2 2.9 2.8 2.9 1.3 0 2.1-.3 3.1-1.3.3.5.5.8 1.1 1.3.1.1.3.1.5 0l1.8-1.5c.2-.2.2-.4.3-.4zm-3.8-2.3c0 .9 0 1.6-.4 2.3-.4.6-.9 1-1.5 1-.8 0-1.3-.6-1.3-1.5 0-1.8 1.6-2.1 3.2-2.1v.3z",
  itch: "M4.1 3C2.7 3.8 1.5 5.9 1.5 7.1v1.4c0 1.5 1.4 2.8 2.7 2.8 1.5 0 2.8-1.3 2.8-2.7 0 1.4 1.2 2.7 2.7 2.7 1.5 0 2.3-1.3 2.3-2.7 0 1.4.8 2.7 2.3 2.7 1.5 0 2.7-1.3 2.7-2.7 0 1.4 1.3 2.7 2.8 2.7 1.3 0 2.7-1.3 2.7-2.8V7.1c0-1.2-1.2-3.3-2.6-4.1H4.1zm1 9.5c-.6 0-1.1-.1-1.6-.3v6.5c0 1.4 1 2.3 2.4 2.3h12.2c1.4 0 2.4-.9 2.4-2.3v-6.5c-.5.2-1 .3-1.6.3-.9 0-1.8-.4-2.4-1.1-.6.7-1.5 1.1-2.4 1.1-.9 0-1.7-.4-2.1-1-.4.6-1.2 1-2.1 1-.9 0-1.8-.4-2.4-1.1-.6.7-1.5 1.1-2.4 1.1zm3.4 2.3h1.8v1.8h3.4v-1.8h1.8v5.2h-1.8v-1.7h-3.4V20H8.5v-5.2z",
};

/** لون كل متجر (نقطة أو أيقونة صغيرة جنب اسمه تحت اللعبة). */
export const STORE_COLOR: Record<string, string> = {
  steam: "#66c0f4",
  epic: "#e5e7eb",
  xbox: "#3fd24c",
  battlenet: "#00aeff",
  riot: "#eb0029",
  rockstar: "#fcaf17",
  gog: "#b366ff",
  ea: "#ff4747",
  ubisoft: "#3b9cff",
  amazon: "#ff9900",
  itch: "#fa5c5c",
  external: "#9ca3af",
};

export function StoreLabel({ game }: { game: Game }) {
  const label = game.platform === "external" ? tr("خارجية", "Other") : PLATFORM_LABEL[game.platform] ?? game.platform;
  const more = game.alternatives.filter((a) => a.platform !== game.platform).map((a) => PLATFORM_LABEL[a.platform] ?? a.platform);
  const color = STORE_COLOR[game.platform] ?? "#9ca3af";
  return (
    <span className="nh-store" title={more.length ? tr(`موجودة كمان في ${more.join("، ")}`, `Also on ${more.join(", ")}`) : undefined}>
      {STORE_ICON[game.platform] ? (
        <svg className="nh-store-logo" viewBox="0 0 24 24" aria-hidden="true" style={{ color }}>
          <path d={STORE_ICON[game.platform]} />
        </svg>
      ) : (
        <i style={{ background: color }} />
      )}
      {label}
      {more.length > 0 && <b>+{more.length}</b>}
    </span>
  );
}

/** التحية فوق، مع رقمين عن مكتبتك. */
export function Greeting({ games }: { games: Game[] }) {
  const hour = new Date().getHours();
  const hello =
    hour >= 5 && hour < 12 ? tr("صباح الخير", "Good morning") : hour >= 12 && hour < 22 ? tr("مساء الخير", "Good evening") : tr("سهرة حلوة للعب", "A good night for gaming");
  const installed = games.filter((g) => g.installed).length;
  return (
    <div className="nh-greeting">
      <strong>{hello}</strong>
      <small>
        {tr(`${installed} لعبة مثبتة · ${games.length} في مكتبتك`, `${installed} installed · ${games.length} in your library`)}
      </small>
    </div>
  );
}

/** نص حالة اللعبة في متجرها: تتحدث، فيها تحديث، تتنزل، أو بس في المكتبة. */
export function storeStateText(download: Download | undefined): string {
  if (!download) return tr("في المكتبة", "In library");
  const p = download.percent;
  if (download.update) {
    if (download.running) return p === null ? tr("يتحدث", "Updating") : tr(`يتحدث ${p}%`, `Updating ${p}%`);
    if (p) return tr(`التحديث واقف ${p}%`, `Update paused ${p}%`);
    return tr("فيه تحديث", "Update available");
  }
  if (download.running) return p === null ? tr("يتنزل", "Downloading") : tr(`يتنزل ${p}%`, `Downloading ${p}%`);
  if (p) return tr(`التنزيل واقف ${p}%`, `Paused at ${p}%`);
  return tr("ينتظر التنزيل", "Waiting to download");
}

export const hoursText = (h: number) => (h < 1 ? tr(`${Math.round(h * 60)} د`, `${Math.round(h * 60)} min`) : tr(`${Math.round(h)} س`, `${Math.round(h)} h`));

/** يعيد رسم مكون الصورة فقط لو تغيّر رابط Steam Art لهاللعبة بالذات. */
function useSteamArt(appId?: string | null) {
  const valid = appId && /^\d+$/.test(appId) ? appId : undefined;
  const [, bump] = useState(0);
  useEffect(() => api.subscribeSteamArt(valid, () => bump((n) => n + 1)), [valid]);
  return valid ? api.artOf(valid) : undefined;
}

export function Poster({ game }: { game: Game }) {
  const art = useSteamArt(game.platform === "steam" ? game.platformId : undefined);
  const sources = useMemo(() => api.coverSources(game), [game, art]);
  const sourcesKey = sources.join("\n");
  const [failed, setFailed] = useState(0);
  useEffect(() => setFailed(0), [sourcesKey]);
  if (failed >= sources.length) {
    const initials = game.name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]?.toUpperCase() ?? "")
      .join("");
    const tone = STORE_COLOR[game.platform] ?? "#8b5cf6";
    return (
      <div className="nh-poster-fallback" dir="auto" style={{ "--fb-tone": tone } as React.CSSProperties}>
        {initials && <span className="nh-fb-mono" aria-hidden="true">{initials}</span>}
        <span className="nh-fb-title">{game.name}</span>
      </div>
    );
  }
  const src = sources[failed];
  return (
    <img
      key={src}
      src={src}
      alt=""
      loading="lazy"
      decoding="async"
      draggable={false}
      onError={() => setFailed((f) => f + 1)}
    />
  );
}

/** صورة عريضة (16:9) لكروت «كمّل لعبها» والعرض العريض: هيدر Steam أول، وإلا الغلاف. */
function WideArt({ game }: { game: Game }) {
  const art = useSteamArt(game.platform === "steam" ? game.platformId : undefined);
  const sources = useMemo(() => {
    const out: string[] = [];
    if (game.platform === "steam" && /^\d+$/.test(game.platformId)) {
      if (art?.header) out.push(art.header);
      if (art?.hero) out.push(art.hero);
      out.push(`https://cdn.cloudflare.steamstatic.com/steam/apps/${game.platformId}/header.jpg`);
    }
    for (const s of api.coverSources(game)) {
      if (!out.includes(s)) out.push(s);
    }
    return out;
  }, [game, art]);
  const sourcesKey = sources.join("\n");
  const [failed, setFailed] = useState(0);
  useEffect(() => setFailed(0), [sourcesKey]);
  if (failed >= sources.length) {
    const initials = game.name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]?.toUpperCase() ?? "")
      .join("");
    const tone = STORE_COLOR[game.platform] ?? "#8b5cf6";
    return (
      <div className="nh-poster-fallback" dir="auto" style={{ "--fb-tone": tone } as React.CSSProperties}>
        {initials && <span className="nh-fb-mono" aria-hidden="true">{initials}</span>}
        <span className="nh-fb-title">{game.name}</span>
      </div>
    );
  }
  const src = sources[failed];
  return (
    <img
      key={src}
      src={src}
      alt=""
      loading="lazy"
      decoding="async"
      draggable={false}
      onError={() => setFailed((f) => f + 1)}
    />
  );
}

interface Props {
  /** كل الألعاب (للصفوف) */
  games: Game[];
  /** الألعاب بعد البحث والفلاتر (لقسم «كل الألعاب») */
  visible: Game[];
  /** دقايق اللعب لكل لعبة */
  played: Record<string, number>;
  /** متى نزلت كل لعبة (ثواني يونكس)، لقائمة «جديد» */
  installedAt: Record<string, number>;
  /** ألعاب Steam اللي تنزيلها ما اكتمل */
  downloads: Record<string, Download>;
  /** فيه بحث أو فلتر شغال: نخفي الصفوف ونعرض النتايج بس */
  filtering: boolean;
  /** الفلاتر نفسها، تنعرض فوق «كل الألعاب» */
  filters: React.ReactNode;
  selectedId: string | null;
  onPlay: (game: Game) => void;
  onDetails: (game: Game) => void;
  onContextMenu?: (game: Game, x: number, y: number) => void;
  /** ألعاب Epic المجانية الحين والجاية */
  free: FreeGame[];
  /** فتح صفحة لعبة Epic المجانية داخل البرنامج */
  onOpenFree: (free: FreeGame) => void;
  /** قوائمك الخاصة، كل وحدة صف */
  lists: { id: string; name: string; games: Game[] }[];
  onDeleteList: (id: string) => void;
  /** «فاجئني»: لعبة تطلع في البانر */
  focus: { id: string; n: number } | null;
  /** النص لما «كل الألعاب» فاضية (لسا يفحص، أو الفلاتر ما طابقت شي) */
  emptyText: string;
}

/** كم يوم تظل اللعبة في «جديد» بعد ما تنزل. */
const NEW_DAYS = 14;
type GridMode = "poster" | "wide" | "list";
type CardSize = "sm" | "md" | "lg";

export default function NewHome({ free, onOpenFree, games, visible, played, installedAt, downloads, lists, onDeleteList, focus, filtering, filters, selectedId, onPlay, onDetails, onContextMenu, emptyText }: Props) {
  // وضع عرض «كل الألعاب» (بوستر / عريض / قائمة) وحجم البطاقات (صغير / وسط / كبير) — ينحفظون.
  const [gridMode, setGridModeState] = useState<GridMode>(() => {
    try {
      const v = localStorage.getItem("m-grid-mode");
      return v === "wide" || v === "list" ? v : "poster";
    } catch {
      return "poster";
    }
  });
  const [cardSize, setCardSizeState] = useState<CardSize>(() => {
    try {
      const v = localStorage.getItem("m-card-size");
      return v === "sm" || v === "lg" ? v : "md";
    } catch {
      return "md";
    }
  });
  const setGridMode = (m: GridMode) => {
    setGridModeState(m);
    try {
      localStorage.setItem("m-grid-mode", m);
    } catch {
      // بدون تخزين
    }
  };
  const setCardSize = (s: CardSize) => {
    setCardSizeState(s);
    try {
      localStorage.setItem("m-card-size", s);
    } catch {
      // بدون تخزين
    }
  };
  const [waitingSeed, setWaitingSeed] = useState<number>(() => Math.floor(Math.random() * 0x7fffffff));
  const [smartHover, setSmartHover] = useState(false);

  const { recent, smartTabs } = useMemo(() => {
    const installed = games.filter((g) => g.installed);
    const recentList = [...games]
      .filter((g) => g.lastPlayed && !ALWAYS_ON.includes(g.id))
      .sort((a, b) => (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? ""))
      .slice(0, 14);
    const shortList = installed
      .filter((g) => !g.timeToBeat.endless && g.timeToBeat.story !== null && g.timeToBeat.story <= 10)
      .sort((a, b) => (a.timeToBeat.story ?? 0) - (b.timeToBeat.story ?? 0))
      .slice(0, 14);
    const mostList = [...games]
      .filter((g) => (played[g.id] ?? 0) >= 30 && !ALWAYS_ON.includes(g.id))
      .sort((a, b) => (played[b.id] ?? 0) - (played[a.id] ?? 0))
      .slice(0, 14);
    const waitingPool = games.filter((g) => !g.installed && g.timeToBeat.story !== null && !g.timeToBeat.endless);
    const waitingSource = waitingPool.length >= 14 ? waitingPool : games.filter((g) => !g.installed);
    const waitingList = seededShuffle(waitingSource, waitingSeed).slice(0, 14);
    // نزلتها قريب (آخر أسبوعين) وما لعبتها بعد ما نزلت، الأجدد أول.
    const since = Date.now() / 1000 - NEW_DAYS * 86400;
    const playedSinceInstall = (g: Game) => !!g.lastPlayed && Date.parse(g.lastPlayed) / 1000 >= (installedAt[g.id] ?? 0) - 60;
    const freshList = installed
      .filter((g) => (installedAt[g.id] ?? 0) > since && !ALWAYS_ON.includes(g.id) && !playedSinceInstall(g))
      .sort((a, b) => (installedAt[b.id] ?? 0) - (installedAt[a.id] ?? 0))
      .slice(0, 14);

    type SmartTabItem = { id: string; label: string; hint: string; list: Game[]; customListId?: string };
    const tabs: SmartTabItem[] = [
      { id: "short", label: tr("تخلصها بسرعة", "Short story"), hint: tr("قصتها 10 ساعات أو أقل", "Story of 10 hours or less"), list: shortList },
      { id: "new", label: tr("جديد", "New"), hint: tr("نزلتها قريب", "Recently installed"), list: freshList },
      { id: "most", label: tr("الأكثر لعباً", "Most played"), hint: tr("حسب ساعاتك", "By your hours"), list: mostList },
      { id: "waiting", label: tr("تنتظرك بالمكتبة", "Waiting"), hint: tr("اختيار عشوائي يتجدد تلقائياً", "Random picks, refreshes automatically"), list: waitingList },
    ].filter((t) => t.list.length > 0);

    for (const l of lists) {
      tabs.push({
        id: `list:${l.id}`,
        label: l.name,
        hint: tr(`قائمتك · ${l.games.length}`, `Your list · ${l.games.length}`),
        list: l.games,
        customListId: l.id,
      });
    }
    return { recent: recentList, smartTabs: tabs };
  }, [games, played, installedAt, lists, waitingSeed]);

  const [smartTabId, setSmartTabIdState] = useState<string>(() => {
    try {
      return localStorage.getItem("m-smart-tab") ?? "short";
    } catch {
      return "short";
    }
  });
  const setSmartTabId = (id: string) => {
    setSmartTabIdState(id);
    setConfirmDelete(null);
    if (id === "waiting") {
      setWaitingSeed((s) => (s + 1) | 0);
    }
    try {
      localStorage.setItem("m-smart-tab", id);
    } catch {
      // بدون تخزين
    }
  };
  const activeSmart = smartTabs.find((t) => t.id === smartTabId) ?? smartTabs[0] ?? null;

  // قائمة «تنتظرك بالمكتبة» تتجدد عشوائياً كل 35 ثانية (وتوقف لما الماوس فوقها أو البرنامج بالخلفية).
  useEffect(() => {
    if (activeSmart?.id !== "waiting" || smartHover) return;
    const t = setInterval(() => {
      if (document.hidden || api.idle()) return;
      setWaitingSeed((s) => (s + 1) | 0);
    }, 35_000);
    return () => clearInterval(t);
  }, [activeSmart?.id, smartHover]);

  // اللعبة اللي في البانر: تبدأ من أول لعبة في «كمّل لعبها»، وتتبدّل تلقائياً بهدوء بين آخر 5 ألعاب
  // إذا ما ضغطت على لعبة محددة (وتوقف وقت التمرير على البانر أو لما تختار لعبة معينة).
  const [heroId, setHeroId] = useState<string | null>(null);
  const hero = games.find((g) => g.id === heroId) ?? recent[0] ?? games.find((g) => g.installed) ?? games[0] ?? null;
  const rotation = useMemo(() => recent.slice(0, 5), [recent]);
  const [pinned, setPinned] = useState(false);
  const [hovering, setHovering] = useState(false);
  const firstSelect = useRef(true);
  useEffect(() => {
    if (selectedId) setHeroId(selectedId);
    if (selectedId && !firstSelect.current) setPinned(true);
    firstSelect.current = false;
  }, [selectedId]);
  useEffect(() => {
    if (pinned || hovering || rotation.length < 2) return;
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return;
    const t = setInterval(() => {
      if (document.hidden || api.idle()) return;
      setHeroId((id) => {
        const i = rotation.findIndex((g) => g.id === (id ?? rotation[0].id));
        return rotation[(i + 1) % rotation.length].id;
      });
    }, 9000);
    return () => clearInterval(t);
  }, [pinned, hovering, rotation]);
  const heroIndex = hero ? rotation.findIndex((g) => g.id === hero.id) : -1;

  const scroller = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!focus) return;
    setHeroId(focus.id);
    setPinned(true);
    scroller.current?.scrollTo({ top: 0, behavior: "smooth" });
  }, [focus]);
  // حذف قائمة يحتاج ضغطتين (الأولى تسأل «متأكد؟»).
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);

  // مراجع ثابتة للدوال عشان البطاقات (Memoized Tile) ما تنرسم من جديد مع التبديل التلقائي.
  const onPlayRef = useRef(onPlay);
  onPlayRef.current = onPlay;
  const onDetailsRef = useRef(onDetails);
  onDetailsRef.current = onDetails;
  const onCtxRef = useRef(onContextMenu);
  onCtxRef.current = onContextMenu;

  const handleContextGame = useCallback((game: Game, x: number, y: number) => {
    onCtxRef.current?.(game, x, y);
  }, []);

  const handleSelectGame = useCallback((game: Game) => {
    if (!game.installed) {
      onDetailsRef.current(game);
      return;
    }
    setHeroId(game.id);
    setPinned(true);
    scroller.current?.scrollTo({ top: 0, behavior: "smooth" });
  }, []);

  const handlePlayGame = useCallback((game: Game) => {
    onPlayRef.current(game);
  }, []);

  // عرض تدريجي لقسم «كل الألعاب» (60 لعبة أولاً، ثم +60 تلقائياً عند التمرير) لتقليل استهلاك الرام والـ GPU على المكتبات الكبيرة.
  const PAGE_STEP = 60;
  const [renderCount, setRenderCount] = useState(PAGE_STEP);
  const sentinelRef = useRef<HTMLDivElement>(null);
  const firstVisibleId = visible[0]?.id ?? "";
  useEffect(() => {
    setRenderCount(PAGE_STEP);
  }, [visible.length, firstVisibleId, gridMode]);
  useEffect(() => {
    const el = sentinelRef.current;
    if (!el || renderCount >= visible.length) return;
    const obs = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setRenderCount((n) => Math.min(visible.length, n + PAGE_STEP));
        }
      },
      { root: scroller.current, rootMargin: "900px 0px" },
    );
    obs.observe(el);
    return () => obs.disconnect();
  }, [renderCount, visible.length]);
  const shown = useMemo(() => (visible.length > renderCount ? visible.slice(0, renderCount) : visible), [visible, renderCount]);

  // لعبة مو مثبتة: ضغطة تفتح صفحتها أول (تشوف وش هي)، والتثبيت من زر «ثبّت» فيها.
  const tile = (g: Game) => (
    <Tile
      key={g.id}
      game={g}
      current={g.id === hero?.id}
      download={downloads[g.id]}
      onSelectGame={handleSelectGame}
      onPlayGame={handlePlayGame}
      onContextGame={handleContextGame}
    />
  );

  const wideTile = (g: Game) => (
    <WideTile
      key={g.id}
      game={g}
      current={g.id === hero?.id}
      minutes={played[g.id] ?? 0}
      download={downloads[g.id]}
      onSelectGame={handleSelectGame}
      onPlayGame={handlePlayGame}
      onContextGame={handleContextGame}
    />
  );

  const listRow = (g: Game) => (
    <ListRow
      key={g.id}
      game={g}
      current={g.id === hero?.id}
      minutes={played[g.id] ?? 0}
      download={downloads[g.id]}
      onSelectGame={handleSelectGame}
      onPlayGame={handlePlayGame}
      onContextGame={handleContextGame}
    />
  );

  const stepHero = useCallback(
    (dir: number) => {
      if (rotation.length < 2) return;
      setPinned(false);
      setHeroId((id) => {
        const i = rotation.findIndex((g) => g.id === (id ?? rotation[0].id));
        const base = i < 0 ? 0 : i;
        return rotation[(base + dir + rotation.length) % rotation.length].id;
      });
    },
    [rotation],
  );

  return (
    <div className="nh" ref={scroller}>
      {hero && <Ambient game={hero} />}
      {hero && (
        <Hero
          game={hero}
          minutes={played[hero.id] ?? 0}
          download={downloads[hero.id]}
          onPlay={() => onPlay(hero)}
          onDetails={() => onDetails(hero)}
          onHover={setHovering}
          pinned={pinned && rotation.length > 1}
          onUnpin={() => setPinned(false)}
          onStep={rotation.length > 1 ? stepHero : undefined}
          autoRotating={!pinned && !hovering && rotation.length > 1}
          dots={
            !pinned && rotation.length > 1 && heroIndex >= 0
              ? { count: rotation.length, index: heroIndex, pick: (i: number) => setHeroId(rotation[i].id) }
              : undefined
          }
        />
      )}

      {/* التصور الثاني المعتمد: «كمّل لعبها» + شريط Epic المجانية المصغّر + صف واحد ذكي بتبويبات */}
      {!filtering && (
        <>
          {recent.length > 0 && (
            <section className="nh-row">
              <h2>
                {tr("كمّل لعبها", "Continue playing")}
                <small>{tr("كروت عريضة مع تقدّم القصة وتشغيل سريع", "Wide cards with story progress & quick play")}</small>
              </h2>
              <Shelf leadKey={recent[0]?.id}>{recent.map((g) => wideTile(g))}</Shelf>
            </section>
          )}

          {free.length > 0 && <FreeShelf free={free} games={games} onOpen={onOpenFree} />}

          {activeSmart && (
            <section
              className="nh-row nh-smart"
              onMouseEnter={() => setSmartHover(true)}
              onMouseLeave={() => setSmartHover(false)}
            >
              <div className="nh-smart-head">
                <h2>
                  {tr("اكتشف من مكتبتك", "Quick picks")}
                  <small>{activeSmart.hint}</small>
                </h2>
                <div className="nh-smart-actions">
                  {activeSmart.id === "waiting" && (
                    <button
                      type="button"
                      className="nh-smart-shuffle"
                      onClick={() => setWaitingSeed((s) => (s + 1) | 0)}
                      title={tr("ألعاب عشوائية جديدة", "Shuffle new picks")}
                    >
                      <svg viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                      <span>{tr("تبديل", "Shuffle")}</span>
                    </button>
                  )}
                  {activeSmart.customListId && (
                    <button
                      type="button"
                      className={confirmDelete === activeSmart.customListId ? "nh-list-delete sure visible" : "nh-list-delete visible"}
                      onClick={() =>
                        confirmDelete === activeSmart.customListId
                          ? onDeleteList(activeSmart.customListId!)
                          : setConfirmDelete(activeSmart.customListId!)
                      }
                      onBlur={() => setConfirmDelete(null)}
                    >
                      {confirmDelete === activeSmart.customListId ? tr("متأكد؟ احذفها", "Sure? Delete it") : tr("احذف القائمة", "Delete list")}
                    </button>
                  )}
                  <div className="nh-smart-tabs" role="tablist" aria-label={tr("اكتشف من مكتبتك", "Quick picks")}>
                    {smartTabs.map((t) => (
                      <button
                        key={t.id}
                        type="button"
                        role="tab"
                        aria-selected={activeSmart.id === t.id}
                        className={activeSmart.id === t.id ? "nh-smart-tab on" : "nh-smart-tab"}
                        onClick={() => setSmartTabId(t.id)}
                      >
                        <span dir="auto">{t.label}</span>
                      </button>
                    ))}
                  </div>
                </div>
              </div>
              {activeSmart.list.length > 0 ? (
                <Shelf
                  leadKey={`${activeSmart.id}:${activeSmart.list[0]?.id}`}
                  fadeKey={activeSmart.id === "waiting" ? waitingSeed : undefined}
                >
                  {activeSmart.list.map((g) => tile(g))}
                </Shelf>
              ) : (
                <p className="nh-empty-list">{tr("فاضية. افتح أي لعبة واضغط «أضف لقائمة».", "Empty. Open any game and press Add to list.")}</p>
              )}
            </section>
          )}
        </>
      )}

      <section className="nh-row nh-all">
        <div className="nh-all-head">
          <h2>
            {filtering ? tr("النتايج", "Results") : tr("كل الألعاب", "All games")}
            <small>{visible.length}</small>
          </h2>
          <div className="nh-view-controls">
            <div className="seg" role="tablist" aria-label={tr("طريقة العرض", "View mode")}>
              {(
                [
                  ["poster", tr("بوستر", "Poster")],
                  ["wide", tr("عريض", "Wide")],
                  ["list", tr("قائمة", "List")],
                ] as [GridMode, string][]
              ).map(([m, label]) => (
                <button key={m} type="button" role="tab" aria-selected={gridMode === m} className={gridMode === m ? "on" : ""} onClick={() => setGridMode(m)}>
                  {label}
                </button>
              ))}
            </div>
            {gridMode !== "list" && (
              <div className="seg" role="tablist" aria-label={tr("حجم البطاقات", "Card size")}>
                {(
                  [
                    ["sm", tr("صغير", "Small")],
                    ["md", tr("وسط", "Medium")],
                    ["lg", tr("كبير", "Large")],
                  ] as [CardSize, string][]
                ).map(([s, label]) => (
                  <button key={s} type="button" role="tab" aria-selected={cardSize === s} className={cardSize === s ? "on" : ""} onClick={() => setCardSize(s)}>
                    {label}
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>
        <div className="nh-filters">{filters}</div>
        {visible.length === 0 ? (
          <p className="nh-empty">{emptyText}</p>
        ) : (
          <>
            {gridMode === "list" ? (
              <div className="nh-list">{shown.map((g) => listRow(g))}</div>
            ) : gridMode === "wide" ? (
              <div className={`nh-grid wide size-${cardSize}`}>{shown.map((g) => wideTile(g))}</div>
            ) : (
              <div className={`nh-grid size-${cardSize}`}>{shown.map((g) => tile(g))}</div>
            )}
            {renderCount < visible.length && <div ref={sentinelRef} className="nh-sentinel" aria-hidden="true" />}
          </>
        )}
      </section>

      <footer className="home-footer">
        <button type="button" onClick={() => window.dispatchEvent(new Event("mesh-open-policy"))}>
          {tr("السياسة ومصادر البيانات", "Policy & data sources")}
        </button>
      </footer>
    </div>
  );
}

/** بطاقة لعبة: الغلاف كامل، واسمها ومتجرها مكتوبين عليه. ضغطتين تشغّلها لو مثبتة. */
export interface TileProps {
  game: Game;
  current: boolean;
  download?: Download;
  onClick?: () => void;
  onPlay?: () => void;
  onSelectGame?: (game: Game) => void;
  onPlayGame?: (game: Game) => void;
  onContextGame?: (game: Game, x: number, y: number) => void;
}

export const Tile = memo(function Tile({ game: g, current, download, onClick, onPlay, onSelectGame, onPlayGame, onContextGame }: TileProps) {
  return (
    <button
      type="button"
      className={["nh-tile", g.installed ? "" : "dim", current ? "current" : ""].join(" ")}
      onClick={() => (onSelectGame ? onSelectGame(g) : onClick?.())}
      onContextMenu={(e) => {
        if (!onContextGame) return;
        e.preventDefault();
        onContextGame(g, e.clientX, e.clientY);
      }}
      onDoubleClick={() => {
        if (!g.installed) return;
        if (onPlayGame) onPlayGame(g);
        else onPlay?.();
      }}
      title={g.installed ? tr("ضغطتين: شغّلها", "Double-click: play") : undefined}
    >
      <div className="nh-poster">
        <Poster game={g} />
        <span className="nh-shade" />
        {download ? (
          // تحديث أو تنزيل: علامة صغيرة بأيقونة ونسبة، والتفاصيل لما توقف عليها
          <span
            className={"nh-state " + (download.update ? "update" : "downloading") + (download.running ? " running" : "")}
            title={storeStateText(download)}
          >
            {download.update ? (
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M20 12a8 8 0 0 1-14.3 4.9M4 12a8 8 0 0 1 14.3-4.9M18.5 3v4.2h-4.2M5.5 21v-4.2h4.2" />
              </svg>
            ) : (
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 4v11M7 10.5 12 15.5l5-5M5 20h14" />
              </svg>
            )}
            {download.percent !== null && download.percent > 0 ? <b>{download.percent}%</b> : !download.running && download.update ? <b>{tr("تحديث", "Update")}</b> : null}
          </span>
        ) : (
          !g.installed && (
            <span className="nh-cloud" title={tr("في المكتبة، مو مثبّتة", "In library, not installed")} aria-label={tr("في المكتبة", "In library")}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 4v10m0 0-3.5-3.5M12 14l3.5-3.5M5 19h14" />
              </svg>
            </span>
          )
        )}
        {download && download.percent !== null && download.percent > 0 && (
          <span className={download.update ? "nh-progress update" : "nh-progress"}>
            <span style={{ width: `${download.percent}%` }} />
          </span>
        )}
        <span className="nh-len">{g.timeToBeat.endless ? "∞" : g.timeToBeat.story === null ? "" : hoursText(g.timeToBeat.story)}</span>
        <span className="nh-caption">
          <span className="nh-name" dir="auto">
            {g.name}
          </span>
          <StoreLabel game={g} />
        </span>
      </div>
    </button>
  );
});

/** كرت عريض (16:9) مع شريط تقدّم القصة وزر تشغيل سريع على التمرير. */
const WideTile = memo(function WideTile({
  game: g,
  current,
  minutes,
  download,
  onSelectGame,
  onPlayGame,
  onContextGame,
}: {
  game: Game;
  current: boolean;
  minutes: number;
  download?: Download;
  onSelectGame: (game: Game) => void;
  onPlayGame: (game: Game) => void;
  onContextGame?: (game: Game, x: number, y: number) => void;
}) {
  const story = g.timeToBeat.story;
  const pct = !g.timeToBeat.endless && story !== null && story > 0 && minutes > 0 ? Math.min(100, Math.round((minutes / 60 / story) * 100)) : null;
  const left = !g.timeToBeat.endless && story !== null && story > 0 && minutes > 0 ? Math.max(0, story - minutes / 60) : null;
  return (
    <div
      role="button"
      tabIndex={0}
      className={["nh-tile", "wide", g.installed ? "" : "dim", current ? "current" : ""].filter(Boolean).join(" ")}
      onClick={() => onSelectGame(g)}
      onDoubleClick={() => g.installed && onPlayGame(g)}
      onContextMenu={(e) => {
        if (!onContextGame) return;
        e.preventDefault();
        onContextGame(g, e.clientX, e.clientY);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onSelectGame(g);
        }
      }}
      title={g.installed ? tr("ضغطتين: شغّلها", "Double-click: play") : undefined}
    >
      <div className="nh-poster wide">
        <WideArt game={g} />
        <span className="nh-shade" />
        {!download && left !== null && left >= 0.5 && (
          <span className="nh-left-pill">{tr(`باقي ${hoursText(left)}`, `${hoursText(left)} left`)}</span>
        )}
        {g.installed && (
          <button
            type="button"
            className="nh-quick-play"
            aria-label={tr(`تشغيل ${g.name}`, `Play ${g.name}`)}
            title={tr("تشغيل مباشر", "Quick play")}
            onClick={(e) => {
              e.stopPropagation();
              onPlayGame(g);
            }}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M8 5v14l11-7z" />
            </svg>
          </button>
        )}
        {download ? (
          <span
            className={"nh-state wide-dl " + (download.update ? "update" : "downloading") + (download.running ? " running" : "")}
            title={storeStateText(download)}
          >
            {download.update ? tr("تحديث", "Update") : tr("تنزيل", "DL")}
            {download.percent !== null && download.percent > 0 ? <b>{download.percent}%</b> : null}
          </span>
        ) : (
          !g.installed && (
            <span className="nh-cloud" title={tr("في المكتبة، مو مثبّتة", "In library, not installed")} aria-label={tr("في المكتبة", "In library")}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 4v10m0 0-3.5-3.5M12 14l3.5-3.5M5 19h14" />
              </svg>
            </span>
          )
        )}
        <span className="nh-caption">
          <span className="nh-name" dir="auto">
            {g.name}
          </span>
          <span className="nh-wide-meta">
            <StoreLabel game={g} />
            {minutes > 0 && <span>· {hoursText(minutes / 60)}</span>}
            {pct !== null && <span>· {tr(`${pct}% من القصة`, `${pct}% of story`)}</span>}
          </span>
        </span>
        {pct !== null && !download && (
          <span className="nh-story-bar" aria-hidden="true">
            <span style={{ width: `${pct}%` }} />
          </span>
        )}
        {download && download.percent !== null && download.percent > 0 && (
          <span className={download.update ? "nh-progress update" : "nh-progress"}>
            <span style={{ width: `${download.percent}%` }} />
          </span>
        )}
      </div>
    </div>
  );
});

/** صف قائمة مضغوط في وضع «قائمة» داخل كل الألعاب. */
const ListRow = memo(function ListRow({
  game: g,
  current,
  minutes,
  download,
  onSelectGame,
  onPlayGame,
  onContextGame,
}: {
  game: Game;
  current: boolean;
  minutes: number;
  download?: Download;
  onSelectGame: (game: Game) => void;
  onPlayGame: (game: Game) => void;
  onContextGame?: (game: Game, x: number, y: number) => void;
}) {
  return (
    <div
      role="button"
      tabIndex={0}
      className={["nh-tile", "nh-list-row", g.installed ? "" : "dim", current ? "current" : ""].filter(Boolean).join(" ")}
      onClick={() => onSelectGame(g)}
      onDoubleClick={() => g.installed && onPlayGame(g)}
      onContextMenu={(e) => {
        if (!onContextGame) return;
        e.preventDefault();
        onContextGame(g, e.clientX, e.clientY);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onSelectGame(g);
        }
      }}
    >
      <span className="nh-list-art">
        <Poster game={g} />
      </span>
      <span className="nh-list-main">
        <strong dir="auto">{g.name}</strong>
        <StoreLabel game={g} />
      </span>
      <span className="nh-list-col" title={tr("مدة القصة", "Story length")}>
        {g.timeToBeat.endless ? "∞" : g.timeToBeat.story !== null ? hoursText(g.timeToBeat.story) : "—"}
      </span>
      <span className="nh-list-col" title={tr("وقت لعبك", "Time played")}>
        {minutes > 0 ? hoursText(minutes / 60) : "—"}
      </span>
      <span>
        <button
          type="button"
          className={g.installed ? "btn small primary" : "btn small"}
          onClick={(e) => {
            e.stopPropagation();
            onPlayGame(g);
          }}
        >
          {!g.installed ? tr("ثبّت", "Install") : download?.update ? tr("حدّث", "Update") : tr("العب", "Play")}
        </button>
      </span>
    </div>
  );
});

/** ألعاب Epic و Steam المجانية: شريط بطاقات أنيقة والضغط يفتح صفحتها داخل البرنامج. */
const FreeShelf = memo(function FreeShelf({ free, games, onOpen }: { free: FreeGame[]; games: Game[]; onOpen: (f: FreeGame) => void }) {
  const key = (name: string) => name.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
  const owned = new Set(games.map((g) => key(g.name)));
  const day = (iso: string) =>
    iso ? new Date(iso).toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "short" }) : "";
  const leftTime = (iso: string): string | null => {
    if (!iso) return null;
    const ms = Date.parse(iso) - Date.now();
    if (!Number.isFinite(ms) || ms <= 0) return null;
    const hours = Math.ceil(ms / 3_600_000);
    if (hours < 24) return tr(`باقي ${hours} س`, `${hours}h left`);
    const days = Math.ceil(ms / 86_400_000);
    if (days === 1) return tr("باقي يوم", "1d left");
    if (days === 2) return tr("باقي يومين", "2d left");
    if (days <= 10) return tr(`باقي ${days} أيام`, `${days}d left`);
    return tr(`باقي ${days} يوم`, `${days}d left`);
  };
  const hasSteam = free.some((f) => f.store === "steam");
  const hasEpic = free.some((f) => (f.store ?? "epic") === "epic");
  return (
    <section className="nh-row nh-epic-strip" aria-label={tr("ألعاب مجانية هالفترة", "Free games right now")}>
      <div className="nh-epic-head">
        <div className="nh-epic-title">
          <strong>
            <i className="nh-free-dot" aria-hidden="true" />
            {hasSteam && (
              <svg className="nh-store-logo nh-steam-mark" viewBox="0 0 24 24" aria-hidden="true">
                <path d={STORE_ICON.steam} />
              </svg>
            )}
            {hasEpic && (
              <svg className="nh-store-logo nh-epic-mark" viewBox="0 0 24 24" aria-hidden="true">
                <path d={STORE_ICON.epic} />
              </svg>
            )}
            {tr("ألعاب مجانية هالفترة", "Free games right now")}
          </strong>
          <small>{tr("خذها وتبقى لك للأبد (Epic + Steam)", "Claim & keep forever (Epic + Steam)")}</small>
        </div>
        <span className="nh-epic-cadence">
          {hasSteam
            ? tr("🔥 عرض 100% على Steam + مجانيات Epic", "🔥 100% Steam promo + Epic freebies")
            : tr("Epic كل خميس · نراقب Steam 100% تلقائياً", "Epic every Thu · Auto-watching Steam 100%")}
        </span>
      </div>
      <div className="nh-epic-grid">
        {free.map((f) => {
          const isSteam = f.store === "steam";
          const have =
            (isSteam && f.appId ? games.some((g) => g.platform === "steam" && g.platformId === f.appId) : false) ||
            owned.has(key(f.title));
          const thumb = f.wideImage ?? f.image;
          const fallback = f.image && f.image !== thumb ? f.image : null;
          const rem = f.now && f.ends ? leftTime(f.ends) : null;
          const dateLine = isSteam
            ? f.ends
              ? tr(`خصم 100% على Steam لين ${day(f.ends)}`, `100% off on Steam until ${day(f.ends)}`)
              : tr("خصم 100% لفترة محدودة · تبقى لك للأبد", "100% off for a limited time · Keep forever")
            : f.now
              ? tr(`مجانية لين ${day(f.ends)}`, `Free until ${day(f.ends)}`)
              : tr(`تفتح يوم ${day(f.starts)}`, `Unlocks ${day(f.starts)}`);
          return (
            <button
              key={(f.store ?? "epic") + ":" + (f.appId ?? f.title) + ":" + f.starts}
              type="button"
              className={`nh-tile nh-epic-card${isSteam ? " is-steam" : ""}${f.now ? " is-now" : " is-soon"}${have ? " is-owned" : ""}`}
              onClick={() => onOpen(f)}
              title={tr("افتح صفحة اللعبة", "Open game page")}
            >
              <span className="nh-epic-art" aria-hidden="true">
                {thumb ? (
                  <img
                    src={thumb}
                    alt=""
                    loading="lazy"
                    decoding="async"
                    draggable={false}
                    onError={(e) => {
                      if (fallback && e.currentTarget.src !== fallback) e.currentTarget.src = fallback;
                    }}
                  />
                ) : (
                  <span className="nh-poster-fallback">{f.title}</span>
                )}
              </span>
              <span className="nh-epic-fade" aria-hidden="true" />
              <span className="nh-epic-body">
                <span className="nh-epic-top">
                  <span className="nh-epic-badges">
                    <span className={isSteam ? "nh-epic-store steam" : "nh-epic-store epic"}>
                      <svg className="nh-store-logo" viewBox="0 0 24 24" aria-hidden="true">
                        <path d={isSteam ? STORE_ICON.steam : STORE_ICON.epic} />
                      </svg>
                      {isSteam ? "Steam" : "Epic"}
                    </span>
                    <span className={f.now ? "nh-epic-badge now" : "nh-epic-badge soon"}>
                      {f.now && <i className="nh-free-dot" aria-hidden="true" />}
                      {isSteam
                        ? tr("مجانية الآن · -100%", "Free now · -100%")
                        : f.now
                          ? rem
                            ? `${tr("مجانية الآن", "Free now")} · ${rem}`
                            : tr("مجانية الآن", "Free now")
                          : tr(`قادمة · ${day(f.starts)}`, `Upcoming · ${day(f.starts)}`)}
                    </span>
                  </span>
                  {have && <span className="nh-epic-badge owned">✓ {tr("عندك", "Owned")}</span>}
                </span>
                <span className="nh-epic-bot">
                  <span className="nh-epic-text">
                    <strong dir="auto">{f.title}</strong>
                    <small>{dateLine}</small>
                  </span>
                  <span className={f.now && !have ? "nh-epic-cta now" : "nh-epic-cta"}>
                    {f.now && !have ? tr("خذها ↗", "Claim ↗") : tr("التفاصيل", "Details")}
                  </span>
                </span>
              </span>
            </button>
          );
        })}
      </div>
    </section>
  );
});

/** صف يتمرر بالعرض، مع أسهم وتلاشي ناعم للأطراف وحركة fade عند التبديل العشوائي. */
function Shelf({ children, leadKey, fadeKey }: { children: React.ReactNode; leadKey?: string; fadeKey?: number }) {
  const track = useRef<HTMLDivElement>(null);
  const [edges, setEdges] = useState({ start: false, end: false });
  const [fading, setFading] = useState(false);
  const prevFade = useRef(fadeKey);

  const updateEdges = useCallback(() => {
    const el = track.current;
    if (!el) return;
    const max = el.scrollWidth - el.clientWidth;
    const pos = Math.abs(el.scrollLeft);
    const start = max > 8 && pos > 8;
    const end = max > 8 && pos < max - 8;
    setEdges((cur) => (cur.start === start && cur.end === end ? cur : { start, end }));
  }, []);

  // لما تتغير أول لعبة في الصف (أو يفتح الصف من جديد)، نرجّع التمرير لأول لعبة بالضبط.
  useEffect(() => {
    if (track.current) track.current.scrollLeft = 0;
    updateEdges();
  }, [leadKey, fadeKey, updateEdges]);

  useEffect(() => {
    const el = track.current;
    if (!el) return;
    updateEdges();
    const ro = new ResizeObserver(updateEdges);
    ro.observe(el);
    return () => ro.disconnect();
  }, [updateEdges]);

  // حركة تلاشي ناعمة لما تتبدل الألعاب العشوائية (تتوقف تلقائياً مع تقليل الحركة).
  useEffect(() => {
    if (fadeKey === undefined || prevFade.current === fadeKey) {
      prevFade.current = fadeKey;
      return;
    }
    prevFade.current = fadeKey;
    setFading(true);
    const t = setTimeout(() => setFading(false), 280);
    return () => clearTimeout(t);
  }, [fadeKey]);

  const move = (dir: number) => {
    const el = track.current;
    if (!el) return;
    // في العربي الاتجاه معكوس: التمرير للأمام يعني يسار.
    const rtl = getComputedStyle(el).direction === "rtl";
    const step = el.clientWidth * 0.8;
    // لو راجع للبداية وقريب من أول لعبة: نروح مباشرة لـ 0 عشان ما يوقف على ثاني لعبة.
    if (dir < 0 && Math.abs(el.scrollLeft) <= el.clientWidth * 1.05) {
      el.scrollTo({ left: 0, behavior: "smooth" });
      return;
    }
    el.scrollBy({ left: dir * (rtl ? -1 : 1) * step, behavior: "smooth" });
  };
  const trackClass = ["nh-track", edges.start ? "fade-start" : "", edges.end ? "fade-end" : "", fading ? "nh-shuffling" : ""].filter(Boolean).join(" ");
  return (
    <div className="nh-shelf">
      <button type="button" className="nh-arrow back" aria-label={tr("السابق", "Previous")} onClick={() => move(-1)}>
        ‹
      </button>
      <div className={trackClass} ref={track} onScroll={updateEdges}>
        {children}
      </div>
      <button type="button" className="nh-arrow next" aria-label={tr("التالي", "Next")} onClick={() => move(1)}>
        ›
      </button>
    </div>
  );
}

/** خلفية البرنامج كله: صورة اللعبة مغبّشة وغامقة (نستخدم الصورة الأصغر + تصغير طبقة التمويه لتوفير الـ GPU). */
function Ambient({ game }: { game: Game }) {
  const art = useSteamArt(game.platform === "steam" ? game.platformId : undefined);
  const steamHeader =
    game.platform === "steam" && /^\d+$/.test(game.platformId)
      ? art?.header ?? `https://cdn.cloudflare.steamstatic.com/steam/apps/${game.platformId}/header.jpg`
      : null;
  const src = steamHeader ?? api.coverSources(game)[0] ?? steamArt(game)?.hero;
  if (!src) return null;
  return (
    <div className="nh-ambient" aria-hidden="true">
      <img key={src} src={src} alt="" decoding="async" onError={(e) => (e.currentTarget.style.display = "none")} />
    </div>
  );
}

function Hero(props: {
  game: Game;
  minutes: number;
  download?: Download;
  onPlay: () => void;
  onDetails: () => void;
  onHover?: (on: boolean) => void;
  pinned?: boolean;
  onUnpin?: () => void;
  onStep?: (dir: number) => void;
  autoRotating?: boolean;
  /** نقاط تحت: أي لعبة من آخر ألعابك ظاهرة الحين. */
  dots?: { count: number; index: number; pick: (i: number) => void };
}) {
  const { game, minutes } = props;
  useSteamArt(game.platform === "steam" ? game.platformId : undefined);
  const art = steamArt(game);
  const cover = api.coverSources(game)[0] ?? null;
  // صورة Steam العريضة ممكن ما تكون موجودة (ألعاب قديمة): نرجع للغلاف.
  const [wideFailed, setWideFailed] = useState(false);
  const [logoFailed, setLogoFailed] = useState(false);
  useEffect(() => {
    setWideFailed(false);
    setLogoFailed(false);
  }, [game.id]);
  // صور اللعبة من المتجر (تفاصيلها محفوظة بعد أول مرة): البانر يتنقل بينها بحركة هادية،
  // وتغطي الألعاب اللي ما لها صورة Steam العريضة.
  const [shots, setShots] = useState<string[]>([]);
  useEffect(() => {
    setShots([]);
    if (!api.inApp) return;
    let current = true;
    api.gameDetails(game.id).then(
      (d) => current && setShots((d?.screenshots ?? []).slice(0, 5)),
      () => {},
    );
    return () => {
      current = false;
    };
  }, [game.id]);
  const slides = [...(art && !wideFailed ? [art.hero] : []), ...shots];
  const [slide, setSlide] = useState(0);
  useEffect(() => setSlide(0), [game.id]);
  useEffect(() => {
    if (slides.length < 2) return;
    const t = setInterval(() => !api.idle() && setSlide((s) => (s + 1) % slides.length), 7000);
    return () => clearInterval(t);
  }, [slides.length, game.id]);
  const wide = slides[slide % Math.max(1, slides.length)] ?? null;
  const story = game.timeToBeat.story;
  const left = story !== null && minutes > 0 ? Math.max(0, story - minutes / 60) : null;
  const lastText = relativePlayedText(game.lastPlayed);

  return (
    <section className="nh-hero" key={game.id} onMouseEnter={() => props.onHover?.(true)} onMouseLeave={() => props.onHover?.(false)}>
      {(props.dots || props.pinned || props.onStep) && (
        <div className="nh-hero-controls">
          {props.pinned && props.onUnpin && (
            <button type="button" className="nh-hero-resume" onClick={props.onUnpin} title={tr("رجّع التبديل التلقائي بين آخر ألعابك", "Resume auto-rotating your latest games")}>
              {tr("تبديل تلقائي", "Auto-rotate")}
            </button>
          )}
          {props.onStep && (
            <div className="nh-hero-nav">
              <button type="button" aria-label={tr("اللعبة اللي قبل", "Previous game")} onClick={() => props.onStep!(-1)}>
                ‹
              </button>
              <button type="button" aria-label={tr("اللعبة الجاية", "Next game")} onClick={() => props.onStep!(1)}>
                ›
              </button>
            </div>
          )}
          {props.dots && (
            <div className={props.autoRotating ? "nh-hero-dots auto" : "nh-hero-dots"} role="tablist" aria-label={tr("آخر ألعابك", "Your latest games")}>
              {Array.from({ length: props.dots.count }, (_, i) => (
                <button key={i} type="button" role="tab" aria-selected={i === props.dots!.index} className={i === props.dots!.index ? "on" : ""} onClick={() => props.dots!.pick(i)} />
              ))}
            </div>
          )}
        </div>
      )}
      {wide ? (
        (() => {
          // نرسم الصورة الحالية والسابقة بس (حد أقصى صورتين بدل 6 صور عالية الدقة بنفس الوقت في ذاكرة كرت الشاشة).
          const curIdx = slide % slides.length;
          const prevIdx = slides.length > 1 ? (curIdx - 1 + slides.length) % slides.length : -1;
          return slides.map((src, i) =>
            i === curIdx || i === prevIdx ? (
              <img
                key={src}
                className={i === curIdx ? "nh-hero-art slide on" : "nh-hero-art slide"}
                src={src}
                alt=""
                decoding="async"
                onError={() => (art && src === art.hero ? setWideFailed(true) : setShots((list) => list.filter((s) => s !== src)))}
              />
            ) : null,
          );
        })()
      ) : (
        cover && (
          <>
            <img className="nh-hero-art blurred" src={cover} alt="" decoding="async" />
            <img className="nh-hero-poster" src={cover} alt="" decoding="async" />
          </>
        )
      )}
      <div className="nh-hero-fade" />
      <span className="nh-hero-atmosphere" aria-hidden="true" />
      {props.autoRotating && props.dots && <span className="nh-hero-bar" aria-hidden="true" />}
      <div className="nh-hero-text">
        {art && !logoFailed ? (
          <img className="nh-logo" src={art.logo} alt={game.name} onError={() => setLogoFailed(true)} />
        ) : (
          <h1 dir="auto">{game.name}</h1>
        )}
        <div className="nh-meta">
          <span className="nh-pill nh-pill-store">
            {STORE_ICON[game.platform] && (
              <svg className="nh-store-logo" viewBox="0 0 24 24" aria-hidden="true" style={{ color: STORE_COLOR[game.platform] }}>
                <path d={STORE_ICON[game.platform]} />
              </svg>
            )}
            {PLATFORM_LABEL[game.platform] ?? game.platform}
          </span>
          {lastText && <span className="nh-pill last-played">{lastText}</span>}
          {props.download ? (
            <span className={props.download.update ? "nh-pill update" : "nh-pill downloading"}>{storeStateText(props.download)}</span>
          ) : (
            !game.installed && <span className="nh-pill soft">{tr("في المكتبة، مو مثبتة", "In library, not installed")}</span>
          )}
          {minutes > 0 && <span>{tr(`لعبت ${hoursText(minutes / 60)}`, `Played ${hoursText(minutes / 60)}`)}</span>}
          {game.timeToBeat.endless ? (
            <span>{tr("بدون نهاية", "Endless")}</span>
          ) : story !== null ? (
            <span>{tr(`القصة ${hoursText(story)}`, `Story ${hoursText(story)}`)}</span>
          ) : null}
          {left !== null && left > 0 && <span>{tr(`باقي تقريباً ${hoursText(left)}`, `About ${hoursText(left)} left`)}</span>}
        </div>
        <div className="nh-actions">
          <button type="button" className="nh-play" onClick={props.onPlay}>
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M8 5v14l11-7z" />
            </svg>
            {!game.installed ? tr("ثبّت", "Install") : props.download?.update ? tr("حدّث", "Update") : tr("العب", "Play")}
          </button>
          <button type="button" className="nh-details" onClick={props.onDetails}>
            {tr("التفاصيل والإعدادات", "Details & settings")}
          </button>
        </div>
      </div>
    </section>
  );
}
