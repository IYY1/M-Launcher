// صفحة قائمة الرغبات: كل لعبة مع سعرها في Steam بالدول اللي تتابعها محوّل لعملتك (الحساب من جوا بالريال)، وأرخص سعرين من المتاجر اللي تختارها. التخفيضات عليها علامة.
// الألعاب من قائمتك في البرنامج، ومن قوائم رغبات كل حسابات Steam (الحسابات الداخلة تنفحص كل دقيقة (ووقت اللعب كل 10 دقايق)، والباقي كل 10 دقايق).

import { Fragment, useEffect, useState } from "react";
import Icon from "./Icon";
import * as api from "./api";
import { Media } from "./GamePage";
import { hoursText } from "./NewHome";
import Loves from "./Loves";
import PriceChart, { LowSeen } from "./PriceChart";
import Radar from "./Radar";
import { lang, tr } from "./i18n";
import { amountText, CURRENCIES, currencyCode, fromSar, HOME_REGIONS, money, setMoney, targetAmount, targetSar, toSar } from "./money";
import type { AccountBadge, BundleDeal, GameDetails, WishItem, WishSettings, WishState } from "./types";
import "./Stats.css";
import "./Wishlist.css";

/** المتاجر اللي تنعرض لو ما اخترت شي. */
const DEFAULT_STORES = ["1", "25", "7", "11", "15", "3"];

/** دول Steam اللي نقدر نقارن أسعارها. لازم تطابق `REGIONS` في `wishlist.rs`. */
const REGIONS: [string, string, string][] = [
  ["SA", "السعودية", "Saudi Arabia"],
  ["UA", "أوكرانيا", "Ukraine"],
  ["US", "أمريكا", "United States"],
  ["TR", "تركيا", "Turkey"],
  ["AR", "الأرجنتين", "Argentina"],
  ["KZ", "كازاخستان", "Kazakhstan"],
  ["IN", "الهند", "India"],
  ["BR", "البرازيل", "Brazil"],
  ["DE", "أوروبا (ألمانيا)", "Europe (Germany)"],
  ["GB", "بريطانيا", "United Kingdom"],
  ["CN", "الصين", "China"],
  ["RU", "روسيا", "Russia"],
];

export function selectedRegions(s: WishSettings | undefined): string[] {
  return s?.regions?.length ? s.regions : (HOME_REGIONS[s?.currency ?? "SAR"] ?? HOME_REGIONS.SAR);
}

const regionName = (code: string) => {
  const r = REGIONS.find(([c]) => c === code);
  return r ? tr(r[1], r[2]) : code;
};

export function selectedStores(s: WishSettings | undefined): string[] {
  return s && s.stores.length > 0 ? s.stores : DEFAULT_STORES;
}

/** أرخص متجر واحد من اللي اخترتها (غير Steam، لأن Steam له سطوره بالريال وبالدول). */
export function bestDeals(item: WishItem, stores: string[]) {
  return item.deals.filter((d) => d.storeId !== "1" && stores.includes(d.storeId)).slice(0, 1);
}

/** اللعبة عليها تخفيض (في Steam، أو 10% وأكثر في متجر من اللي اخترتها). */
/** أرخص سعر Steam بالريال (من كل الدول اللي تتابعها). */
function steamCheapest(item: WishItem): number | null {
  const prices = (item.regions ?? []).map((r) => r.sar).filter((x): x is number => x != null);
  if (prices.length) return Math.min(...prices);
  return item.steam?.cents ? item.steam.cents / 100 : null;
}

/** تخفيض متجر يستاهل: سعره بالريال أرخص من أرخص سعر Steam. غير كذا ما يهمك. */
function realDeal(sar: number | null, steam: number | null): boolean {
  return sar != null && (steam == null || sar < steam);
}

/** اللعبة عليها تخفيض حقيقي: Steam نفسه مخفّضها، أو متجر يبيعها أرخص من Steam. */
export function onSale(item: WishItem, stores: string[], rates?: Record<string, number>): boolean {
  if (item.epic?.now) return true;
  const regions = item.regions ?? [];
  if (regions.length ? regions.some((r) => r.discount > 0) : (item.steam?.discount ?? 0) > 0) return true;
  const steam = steamCheapest(item);
  return bestDeals(item, stores).some((d) => d.savings >= 10 && realDeal(usdToSar(d.price, rates), steam));
}

const MOCK: WishState = {
  settings: { local: ["1245620", "1091500"], accounts: [], stores: [], regions: [], targets: { "1091500": 50 } },
  lows: { "1245620": { sar: 120, atWhere: "Steam · UA", seen: Date.now() / 1000 - 86400 * 40 }, "1091500": { sar: 43.05, atWhere: "Steam · UA", seen: Date.now() / 1000 } },
  accountCounts: { "1": 0, "2": 1, "3": 0 },
  private: [1],
  signedIn: [{ account: 3, slot: "1", name: "player_alt2", expired: false }],
  items: [
    {
      appId: "1091500",
      name: "Cyberpunk 2077",
      from: ["player_main"],
      steam: { price: "79.80 SR", original: "199.50 SR", discount: 60, ends: Date.now() / 1000 + 86400 * 4, free: false },
      regions: [
        { country: "SA", currency: "SAR", price: "79.80 SR", discount: 60, sar: 79.8 },
        { country: "UA", currency: "UAH", price: "519,60₴", discount: 60, sar: 43.05 },
      ],
      deals: [
        { storeId: "15", price: 23.99, normal: 59.99, savings: 60, dealId: "x" },
        { storeId: "1", price: 23.99, normal: 59.99, savings: 60, dealId: "y" },
      ],
      bundles: [
        { bundleId: 78737, name: "Cyberpunk 2077 + Phantom Liberty", country: "UA", price: "387₴", sar: 32.1, alone: "519,60₴", discount: 10, account: 3, accountName: "player_alt2", owned: ["Phantom Liberty"], extra: [] },
      ],
    },
    {
      appId: "1245620",
      name: "ELDEN RING",
      length: { story: 59, extras: 100, complete: 135, endless: false },
      from: ["player_main", "player_alt"],
      steam: { price: "249.00 SR", original: null, discount: 0, ends: null, free: false },
      regions: [
        { country: "SA", currency: "SAR", price: "249.00 SR", discount: 0, sar: 249 },
        { country: "UA", currency: "UAH", price: "1 799,00₴", discount: 0, sar: 149.05 },
      ],
      deals: [
        { storeId: "23", price: 52.69, normal: 59.99, savings: 12, dealId: "z" },
        { storeId: "15", price: 53.88, normal: 59.99, savings: 10, dealId: "w" },
      ],
    },
    {
      appId: "4115450",
      name: "Phantom Blade Zero",
      from: ["PlayerOne"],
      steam: null,
      regions: [],
      deals: [],
      coming: { date: 1814338800, display: "date_quarter", text: null },
    },
    {
      appId: "1145360",
      name: "Hades",
      from: ["PlayerOne"],
      steam: { price: "92.00 SR", original: null, discount: 0, ends: null, free: false, cents: 9200 },
      regions: [{ country: "UA", currency: "UAH", price: "419,00₴", discount: 0, sar: 34.7 }],
      deals: [],
      epic: { url: "https://store.epicgames.com/p/hades", now: true, starts: "2026-11-19T16:00:00.000Z", ends: "2026-11-26T16:00:00.000Z" },
    },
  ],
  stores: { "1": "Steam", "3": "GreenManGaming", "7": "GOG", "11": "Humble Store", "15": "Fanatical", "23": "GameBillet", "25": "Epic Games Store" },
  fetchedAt: Date.now() / 1000 - 3600,
  rates: { SAR: 1, USD: 0.2667, EUR: 0.2492, GBP: 0.2085, CNY: 1.79, RUB: 22.04, UAH: 12.07 },
};

/** سطر سعر واحد في بطاقة اللعبة: من وين، وكم بالريال. */
interface PriceRow {
  key: string;
  source: string;
  /** السعر بعملته (لو مو العملة المعروضة). */
  local: string | null;
  sar: number | null;
  /** النص لو ما عندنا رقم بالريال (مثل «مجانية»). */
  text: string;
  discount: number;
  original: string | null;
  /** متى ينتهي التخفيض (ثواني). */
  ends: number | null;
  open?: () => void;
}

type SortMode = "smart" | "low" | "high" | "discount" | "name";

const SORTS: [SortMode, string, string][] = [
  ["smart", "التخفيضات أول", "Deals first"],
  ["low", "الأرخص", "Cheapest"],
  ["high", "الأغلى", "Priciest"],
  ["discount", "أكبر تخفيض", "Biggest discount"],
  ["name", "الاسم", "Name"],
];

function savedSort(): SortMode {
  try {
    const v = localStorage.getItem("mesh-wish-sort");
    return SORTS.some(([m]) => m === v) ? (v as SortMode) : "smart";
  } catch {
    return "smart";
  }
}

/** السعر بالدولار بالريال تقريباً (بسعر صرف اليوم). */
export function usdToSar(usd: number, rates: Record<string, number> | undefined): number | null {
  const r = rates?.USD;
  return r && r > 0 ? usd / r : null;
}

const SALE_NAMES: Record<string, [string, string, string]> = {
  winter: ["تخفيضات الشتاء", "Winter Sale", "❄"],
  spring: ["تخفيضات الربيع", "Spring Sale", "🌸"],
  summer: ["تخفيضات الصيف", "Summer Sale", "☀"],
  autumn: ["تخفيضات الخريف", "Autumn Sale", "🍂"],
};

/** شريط تخفيضات Steam الكبيرة: «تبدأ بعد 27 يوم» أو «شغالة لين 4 يناير: 7 ألعاب من قائمتك مخفّضة». */
function SaleBar({ onSalesOnly, salesOnly, saleCount }: { onSalesOnly: () => void; salesOnly: boolean; saleCount: number }) {
  const [sale, setSale] = useState<{ season: string; starts: number; ends: number; active: boolean } | null>(null);
  useEffect(() => {
    if (!api.inApp) {
      setSale({ season: "winter", starts: Date.UTC(2026, 11, 17, 18) / 1000, ends: Date.UTC(2027, 0, 4, 18) / 1000, active: true });
      return;
    }
    api.steamSale().then(setSale, () => {});
  }, []);
  if (!sale) return null;
  const [ar, en, icon] = SALE_NAMES[sale.season] ?? SALE_NAMES.autumn;
  const name = tr(ar, en);
  const nowSec = Date.now() / 1000;
  const startDays = Math.max(0, Math.ceil((sale.starts - nowSec) / 86400));
  const endDays = Math.max(0, Math.ceil((sale.ends - nowSec) / 86400));
  return (
    <div className={sale.active ? `wl-salebar on season-${sale.season}` : "wl-salebar"}>
      <span className="wl-salebar-icon" aria-hidden="true">{icon}</span>
      <div className="wl-salebar-copy">
        {sale.active ? (
          <>
            <strong>
              {tr(`${name} شغالة الآن في Steam`, `${name} is live on Steam`)}
              <span className="wl-salebar-pill">
                {endDays <= 1
                  ? tr("آخر يوم ⏳", "Last day ⏳")
                  : tr(`باقي ${endDays} يوم · لين ${shortDate(sale.ends)}`, `${endDays}d left · until ${shortDate(sale.ends)}`)}
              </span>
            </strong>
            <small>
              {saleCount > 0
                ? tr(`${saleCount} لعبة من قائمتك عليها تخفيض الحين`, `${saleCount} games from your wishlist are on sale right now`)
                : tr("تصفح قائمتك وحدّث الأسعار لمعرفة أحدث التخفيضات", "Refresh prices anytime to catch the latest discounts")}
            </small>
          </>
        ) : (
          <>
            <strong>{name}</strong>
            <small>
              {tr(
                `في Steam تبدأ ${startDays <= 1 ? "بكرة" : `بعد ${startDays} يوم`} (${shortDate(sale.starts)})`,
                `on Steam starts ${startDays <= 1 ? "tomorrow" : `in ${startDays} days`} (${shortDate(sale.starts)})`,
              )}
            </small>
          </>
        )}
      </div>
      {sale.active && saleCount > 0 && (
        <button type="button" className={salesOnly ? "btn small primary" : "btn small"} onClick={onSalesOnly}>
          {salesOnly ? tr("عرض الكل", "Show all") : tr(`عرض المخفّضة (${saleCount})`, `Show deals (${saleCount})`)}
        </button>
      )}
    </div>
  );
}

/** يفتح صفحة اللعبة في Steam. صفحة القائمة تبدّله بنافذة «على أي حساب؟» (لو عندك أكثر من حساب). */
function openDirect(appId: string) {
  if (api.inApp) api.openSteamStore(appId);
  else api.openLink(`https://store.steampowered.com/app/${appId}`);
}
let openInSteam: (item: WishItem) => void = (item) => openDirect(item.appId);

/** يفتح صفحة الحزمة في Steam. صفحة القائمة تبدّله بنسخة تبدّل للحساب اللي عنده باقي الحزمة أول. */
function openBundleDirect(bundleId: number) {
  if (api.inApp) api.openSteamBundle(bundleId).catch(() => api.openLink(`https://store.steampowered.com/bundle/${bundleId}/`));
  else api.openLink(`https://store.steampowered.com/bundle/${bundleId}/`);
}
let openBundle: (b: BundleDeal) => void = (b) => openBundleDirect(b.bundleId);

/** أرخص حزمة للعبة (من كل الدول). */
const bestBundle = (item: WishItem) => (item.bundles ?? []).reduce<BundleDeal | null>((best, b) => (best == null || (b.sar ?? Infinity) < (best.sar ?? Infinity) ? b : best), null);

/** سطر صغير في كرت اللعبة: «📦 أرخص مع حزمة: 387₴ ≈ 32 SR». */
function BundleLine({ item, cheapest }: { item: WishItem; cheapest: number | null }) {
  const b = bestBundle(item);
  if (!b) return null;
  const cheaper = b.sar != null && (cheapest == null || b.sar < cheapest - 0.5);
  return (
    <button type="button" className={cheaper ? "wl-bundle best" : "wl-bundle"} onClick={() => openBundle(b)} title={tr(`حزمة «${b.name}» لـ ${b.accountName}`, `Bundle "${b.name}" for ${b.accountName}`)}>
      <span>
        <Icon name="package" />
        {tr("مع حزمة", "With a bundle")}
      </span>
      <small dir="auto">{tr(`لـ ${b.accountName}`, `for ${b.accountName}`)}</small>
      {b.sar != null && (
        <small className="wl-bundle-local" dir="ltr">
          {b.price}
        </small>
      )}
      <b dir="ltr">{b.sar != null ? `≈ ${money(b.sar)}` : b.price}</b>
    </button>
  );
}

/** كرت الحزم في صفحة اللعبة: كل حزمة، ليش أرخص، وزر يفتحها. */
function BundleCard({ item }: { item: WishItem }) {
  const list = item.bundles ?? [];
  if (!list.length) return null;
  return (
    <section className="st-card wl-bundles">
      <h3>
        <Icon name="package" />{tr("أرخص مع حزمة", "Cheaper in a bundle")}
        <small>{tr("عندك جزء منها، فـ Steam يبيعك الباقي بخصم الحزمة", "You own part of it, so Steam sells you the rest with the bundle discount")}</small>
      </h3>
      {list.map((b) => (
        <div key={`${b.bundleId}-${b.country}`} className="wl-bundle-row">
          <div className="wl-bundle-head">
            <strong dir="auto">{b.name}</strong>
            <span className="wl-bundle-where">
              Steam · {regionName(b.country)} · {tr(`لـ ${b.accountName}`, `for ${b.accountName}`)}
            </span>
          </div>
          <div className="wl-bundle-price">
            <s dir="ltr">{b.alone}</s>
            <b dir="ltr">{b.price}</b>
            {b.sar != null && <small dir="ltr">≈ {money(b.sar)}</small>}
            <em>-{b.discount}%</em>
          </div>
          <small className="wl-bundle-why" dir="auto">
            {tr(`عندك: ${b.owned.join("، ")}`, `You own: ${b.owned.join(", ")}`)}
            {b.extra.length > 0 && tr(` · وتجيك معها: ${b.extra.join("، ")}`, ` · You also get: ${b.extra.join(", ")}`)}
          </small>
          <button type="button" className="btn small" onClick={() => openBundle(b)}>
            {tr("افتح الحزمة في Steam", "Open the bundle in Steam")}
          </button>
        </div>
      ))}
    </section>
  );
}

/** تاريخ قصير (مثل «24 نوفمبر»). */
const shortDate = (secs: number) =>
  new Date(secs * 1000).toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "short" });

/** نص وقت انتهاء العرض بشكل حي: لا يعرض تاريخاً منتهياً أبداً! */
function saleEndsLabel(secs: number | null): { text: string; expired: boolean; urgent: boolean } | null {
  if (!secs || !Number.isFinite(secs)) return null;
  const left = secs - Date.now() / 1000;
  if (left <= 0) {
    return { text: tr("انتهى · حدّث الأسعار", "Ended · refresh"), expired: true, urgent: false };
  }
  const hours = Math.ceil(left / 3600);
  if (hours < 24) {
    return { text: tr(`باقي ${hours} س`, `${hours}h left`), expired: false, urgent: true };
  }
  const days = Math.ceil(left / 86400);
  const dLabel =
    days === 1 ? tr("باقي يوم", "1d left") : days === 2 ? tr("باقي يومين", "2d left") : days <= 10 ? tr(`باقي ${days} أيام`, `${days}d left`) : tr(`باقي ${days} يوم`, `${days}d left`);
  return { text: tr(`لين ${shortDate(secs)} · ${dLabel}`, `until ${shortDate(secs)} · ${dLabel}`), expired: false, urgent: days <= 2 };
}

/** وقت آخر تحديث بدقة (مثل «قبل 5 د» أو «17 ديسمبر · 21:45»). */
function updatedLabel(secs: number): string {
  const diff = Math.max(0, Math.floor(Date.now() / 1000 - secs));
  if (diff < 60) return tr("محدّث الآن ✓", "Updated just now ✓");
  if (diff < 3600) {
    const mins = Math.floor(diff / 60);
    return tr(`آخر تحديث قبل ${mins} د`, `Updated ${mins}m ago`);
  }
  const d = new Date(secs * 1000);
  const time = d.toLocaleTimeString(lang === "ar" ? "ar-u-nu-latn" : "en-GB", { hour: "2-digit", minute: "2-digit", hour12: false });
  return tr(`آخر تحديث ${shortDate(secs)} · ${time}`, `Updated ${shortDate(secs)} · ${time}`);
}

/** أرخص سعر بالريال من سطور الأسعار. */
const cheapestOf = (rows: PriceRow[]) => rows.reduce<number | null>((min, r) => (r.sar != null && (min == null || r.sar < min) ? r.sar : min), null);

/** سطور الأسعار (Steam بدولك وأرخص متجر)، الأرخص بالأخضر. */
function PriceRows({ list, hideEnds = false }: { list: PriceRow[]; hideEnds?: boolean }) {
  const cheapest = cheapestOf(list);
  return (
    <ul className="wl-rows">
      {list.map((r) => {
        const endInfo = !hideEnds ? saleEndsLabel(r.ends) : null;
        const cc = r.key === "steam" ? "SA" : r.key.startsWith("r-") ? r.key.slice(2) : null;
        return (
          <li key={r.key}>
            <button type="button" className={r.sar != null && r.sar === cheapest && list.length > 1 ? "wl-row best" : "wl-row"} onClick={r.open}>
              {cc && <span className="wl-row-cc">{cc}</span>}
              <span className="wl-src" dir="auto">
                {r.source}
                {endInfo ? (
                  <small className={endInfo.expired ? "wl-until expired" : endInfo.urgent ? "wl-until urgent" : "wl-until"}>
                    {endInfo.text}
                  </small>
                ) : null}
              </span>
              {r.discount > 0 && <em>-{r.discount}%</em>}
              {r.original && (
                <s className="wl-was" dir="ltr">
                  {r.original}
                </s>
              )}
              {r.local && r.sar != null && (
                <small className="wl-local" dir="ltr">
                  {r.local}
                </small>
              )}
              <b dir="ltr">{r.sar != null && r.local ? `≈ ${money(r.sar)}` : r.text}</b>
            </button>
          </li>
        );
      })}
    </ul>
  );
}

/** مدة اللعبة: «⏱ القصة 25 س · كامل 60 س». */
function LengthLine({ item }: { item: WishItem; list?: PriceRow[] }) {
  const t = item.length;
  if (!t) return null;
  if (t.endless) return <small className="wl-length">{tr("⏱ بدون نهاية (أونلاين أو تلعبها قد ما تبي)", "⏱ Endless (online or play as long as you like)")}</small>;
  const parts: string[] = [];
  if (t.story) parts.push(tr(`القصة ${hoursText(t.story)}`, `Story ${hoursText(t.story)}`));
  if (t.complete && t.complete > (t.story ?? 0) * 1.3) parts.push(tr(`كامل ${hoursText(t.complete)}`, `Everything ${hoursText(t.complete)}`));
  if (!parts.length) return null;
  return <small className="wl-length">⏱ {parts.join(" · ")}</small>;
}

/** «أقل سعر شفناه» و«السعر اللي تبيه» تحت أسعار اللعبة. */
function PriceNotes({ item, state, list }: { item: WishItem; state: WishState; list: PriceRow[] }) {
  const now = cheapestOf(list);
  const low = state.lows?.[item.appId];
  const target = targetSar(state.settings, item.appId, state.rates);
  const wanted = targetAmount(state.settings, item.appId);
  const soon = item.epic && !item.epic.now ? item.epic : null;
  if (!low && target == null && !soon) return null;
  return (
    <div className="wl-notes">
      {soon && (
        <small className="wl-epic-soon">
          <Icon name="gift" />{tr(`بتصير مجانية على Epic من ${shortDate(Date.parse(soon.starts) / 1000)}`, `Free on Epic from ${shortDate(Date.parse(soon.starts) / 1000)}`)}
        </small>
      )}
      {low && (
        <small className={now != null && now <= low.sar + 0.5 ? "wl-low hot" : "wl-low"}>
          {now != null && now <= low.sar + 0.5
            ? <><Icon name="flame" />{tr("هذا أقل سعر شفناه", "Lowest price we've seen")}</>
            : <LowSeen low={low} date={shortDate(low.seen)} />}
        </small>
      )}
      {target != null && wanted != null && (
        <small className={now != null && now <= target ? "wl-target hit" : "wl-target"}>
          {now != null && now <= target
            ? <><Icon name="target" />{tr(`وصلت سعرك (${amountText(wanted)})`, `Hit your price (${amountText(wanted)})`)}</>
            : <><Icon name="target" />{tr(`تبيها بـ ${amountText(wanted)}`, `You want it at ${amountText(wanted)}`)}</>}
        </small>
      )}
    </div>
  );
}

/** متى بتنزل اللعبة اللي ما نزلت (مثل «الربع 2 2027» أو «ما انعلن»). */
function comingText(c: NonNullable<WishItem["coming"]>): string {
  const locale = lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB";
  const d = c.date ? new Date(c.date * 1000) : null;
  if (d && c.display === "date_full") return d.toLocaleDateString(locale, { day: "numeric", month: "short", year: "numeric" });
  if (d && c.display === "date_month") return d.toLocaleDateString(locale, { month: "long", year: "numeric" });
  if (d && c.display === "date_quarter") return tr(`الربع ${Math.floor(d.getMonth() / 3) + 1} ${d.getFullYear()}`, `Q${Math.floor(d.getMonth() / 3) + 1} ${d.getFullYear()}`);
  if (d && c.display === "date_year") return String(d.getFullYear());
  if (c.display === "text_tba") return tr("ما انعلن موعدها", "To be announced");
  return c.text && c.display !== "text_comingsoon" ? c.text : tr("قريباً", "Coming soon");
}

/** كل أسعار اللعبة (Steam بالسعودية، Steam بالدول الثانية، والمتاجر)، الأرخص أول. */
function priceRows(item: WishItem, state: WishState, stores: string[]): PriceRow[] {
  const rows: PriceRow[] = [];
  const steam = item.steam;
  // مجانية على Epic الحين: أول سطر.
  if (item.epic?.now) {
    const epic = item.epic;
    rows.push({
      key: "epic",
      source: "Epic Games Store",
      local: null,
      sar: 0,
      text: tr("مجانية", "Free"),
      discount: 100,
      original: null,
      ends: Date.parse(epic.ends) / 1000 || null,
      open: () => (api.inApp ? api.openEpicPage(epic.url).catch(() => api.openLink(epic.url)) : api.openLink(epic.url)),
    });
  }
  const sa = item.regions?.find((r) => r.country === "SA")?.sar ?? (steam?.cents ? steam.cents / 100 : null);
  const openSteam = () => openInSteam(item);
  // السعودية تنجاب دايماً (للاسم)، بس ما تنعرض إلا لو تتابعها أو ما فيه سعر غيرها.
  const inRiyal = currencyCode() === "SAR";
  if (steam && (selectedRegions(state.settings).includes("SA") || !item.regions?.length)) {
    rows.push({
      key: "steam",
      // كل سطر Steam مكتوب جنبه دولته: Steam · السعودية، Steam · أوكرانيا...
      source: `Steam · ${regionName("SA")}`,
      local: inRiyal || steam.free ? null : steam.price,
      sar: steam.free ? 0 : sa,
      text: steam.free ? tr("مجانية", "Free") : steam.price,
      discount: steam.discount,
      original: inRiyal && steam.discount > 0 ? steam.original : null,
      ends: steam.discount > 0 ? steam.ends : null,
      open: openSteam,
    });
  }
  for (const r of item.regions ?? []) {
    if (r.country === "SA") continue;
    rows.push({
      key: `r-${r.country}`,
      source: `Steam · ${regionName(r.country)}`,
      local: r.currency === currencyCode() ? null : r.price,
      sar: r.sar,
      text: r.price,
      discount: r.discount,
      original: null,
      ends: r.discount > 0 ? (r.ends ?? (steam?.discount ? steam.ends : null)) : null,
      open: openSteam,
    });
  }
  const steamMin = steamCheapest(item);
  for (const d of bestDeals(item, stores)) {
    const sar = usdToSar(d.price, state.rates);
    rows.push({
      key: `d-${d.storeId}`,
      source: state.stores[d.storeId] ?? d.storeId,
      local: currencyCode() === "USD" ? null : `$${d.price.toFixed(2)}`,
      sar,
      text: `$${d.price.toFixed(2)}`,
      // نسبة التخفيض تطلع بس لو المتجر أرخص من Steam فعلاً.
      discount: realDeal(sar, steamMin) ? Math.round(d.savings) : 0,
      original: null,
      ends: null,
      open: () => api.openLink(`https://www.cheapshark.com/redirect?dealID=${encodeURIComponent(d.dealId)}`),
    });
  }
  // سطور Steam (دولك) أول، الأرخص فوق، وبعدها أرخص متجر واحد.
  const price = (r: PriceRow) => r.sar ?? Infinity;
  const steamRows = rows.filter((r) => !r.key.startsWith("d-")).sort((a, b) => price(a) - price(b));
  return [...steamRows, ...rows.filter((r) => r.key.startsWith("d-"))];
}

interface Props {
  state: WishState | null;
  onState: (s: WishState) => void;
  onBack: () => void;
  onNotice: (text: string) => void;
  /** يفتح صفحة لعبة من القائمة (من إشعار انضغط). `n` يتغير كل مرة عشان تنفتح حتى لو نفس اللعبة. */
  openRequest?: { id: string; n: number } | null;
}

export default function Wishlist({ state, onState, onBack, onNotice, openRequest }: Props) {
  const [busy, setBusy] = useState(false);
  // وين وصل تحديث الأسعار (حتى لو شغّال في الخلفية): نسأل كل ثانية ونص
  const [progress, setProgress] = useState<{ step: string; done: number; total: number } | null>(null);
  useEffect(() => {
    if (!api.inApp) return;
    const tick = () => (api.idle() ? undefined : api.wishlistProgress().then(setProgress, () => setProgress(null)));
    tick();
    const t = setInterval(tick, 1500);
    return () => clearInterval(t);
  }, []);
  const [term, setTerm] = useState("");
  const [hits, setHits] = useState<{ appId: string; name: string; price: string }[]>([]);
  const [showSettings, setShowSettings] = useState(false);
  const [accounts, setAccounts] = useState<AccountBadge[]>([]);
  const [signing, setSigning] = useState(false);
  const [sort, setSort] = useState<SortMode>(savedSort);
  // صفحة لعبة من القائمة (الوصف والصور والتريلر والسعر اللي تبيه).
  const [openId, setOpenId] = useState<string | null>(null);
  useEffect(() => {
    if (openRequest) {
      setTab("list");
      setOpenId(openRequest.id);
    }
  }, [openRequest]);
  // «تفتحها في Steam على أي حساب؟»
  const [storePick, setStorePick] = useState<{ appId: string; choices: AccountBadge[]; owners: number[] } | null>(null);
  const [rememberStore, setRememberStore] = useState(false);
  // «قائمتي» أو «يناسب ذوقك» (رادار التخفيضات)
  const [tab, setTab] = useState<"list" | "radar" | "loves">("list");
  const [salesOnly, setSalesOnly] = useState(false);
  const [listFilter, setListFilter] = useState("");
  function pickSort(mode: SortMode) {
    setSort(mode);
    try {
      localStorage.setItem("mesh-wish-sort", mode);
    } catch {
      /* ما يهم */
    }
  }
  // روابط صور Steam الصحيحة للقائمة ونتايج البحث (الألعاب الجديدة صورها بمكان ثاني).
  const [, setArtTick] = useState(0);
  const artIds = [...(state?.items ?? []).map((i) => i.appId), ...hits.map((h) => h.appId)].join(",");
  useEffect(() => {
    if (artIds) api.loadSteamArt(artIds.split(",")).then((changed) => changed && setArtTick((t) => t + 1));
  }, [artIds]);

  /** يفتح نافذة دخول Steam: تدخل بأي حساب، والبرنامج يعرفه بروحه. */
  function addAccount() {
    if (!api.inApp) return;
    setSigning(true);
    api.steamWebLogin().catch((e) => {
      setSigning(false);
      onNotice(String(e));
    });
  }

  const addButton = (
    <button type="button" className="btn primary small" onClick={addAccount}>
      {signing ? tr("أستناك تدخل في نافذة Steam…", "Waiting for you in the Steam window…") : tr("+ أضف حساب Steam", "+ Add a Steam account")}
    </button>
  );
  const s = state ?? (api.inApp ? null : MOCK);

  useEffect(() => {
    if (!api.inApp) {
      onState(MOCK);
      setAccounts([
        { account: 1, name: "player_main", active: true, avatar: null, rank: null },
        { account: 2, name: "player_alt", active: false, avatar: null, rank: null },
        { account: 3, name: "player_alt2", active: false, avatar: null, rank: null },
      ]);
      return;
    }
    api.steamBadges().then(setAccounts, () => {});
    const offLogin = api.onSteamWebLogin((r) => {
      setSigning(false);
      setBusy(true);
      onNotice(tr(`دخلت ${r.name}. أسحب قائمته…`, `Signed in as ${r.name}. Pulling the wishlist…`));
      api.wishlistState().then(onState, () => {});
    });
    // سكّرت نافذة Steam بدون ما تدخل: نرجع الزر على طول.
    const offCancel = api.onSteamWebCancel(() => setSigning(false));
    // أول ما تجهز الألعاب (أو تخلص الأسعار) نوقف «أحدّث».
    const offUpdated = api.onWishlistUpdated(() => setBusy(false));
    // أول ما تنفتح: نزامن الألعاب الجديدة من Steam ونجيب الأسعار لو قديمة أو انتهى أي عرض.
    setBusy(true);
    api
      .refreshWishlist(false)
      .then(onState, () => {})
      .finally(() => setBusy(false));
    // التحديث التلقائي كل 5 دقايق يسويه المراقب بالخلفية (lib.rs)، والصفحة تتحدث من حدث wishlist-updated.
    return () => {
      offLogin();
      offCancel();
      offUpdated();
    };
  }, []);

  async function save(settings: WishSettings, refresh: boolean) {
    if (!s) return;
    onState({ ...s, settings });
    if (!api.inApp) return;
    await api.setWishlistSettings(settings);
    if (refresh) {
      setBusy(true);
      try {
        onState(await api.refreshWishlist(true));
      } finally {
        setBusy(false);
      }
    }
  }

  async function search() {
    if (!term.trim()) return;
    if (!api.inApp) {
      setHits([{ appId: "1145360", name: "Hades", price: "92.00 SR" }]);
      return;
    }
    setHits(await api.wishlistSearch(term).catch(() => []));
  }

  // كل الأسعار تحت (وفي الصفحات اللي داخلها) تنعرض بهالعملة.
  setMoney(s?.settings.currency ?? "SAR", s?.rates);
  if (!s) return <div className="st"><p className="st-note">{tr("أجيب قائمتك…", "Loading your list…")}</p></div>;
  const stores = selectedStores(s.settings);
  const sameName = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();
  async function openOn(appId: string, account: number, open: () => void = () => openDirect(appId)) {
    const target = accounts.find((a) => a.account === account);
    if (!target || target.active) {
      open();
      return;
    }
    onNotice(tr(`أبدّل لـ ${target.name} وأفتح الصفحة في Steam…`, `Switching to ${target.name} and opening the page in Steam…`));
    try {
      await api.switchAccount(account);
      api.steamBadges().then(setAccounts, () => {});
      open();
    } catch (err) {
      onNotice(String(err));
    }
  }
  // سعر الحزمة يطلع للحساب اللي عنده باقيها بس، فنبدّل له أول
  openBundle = (b) => {
    if (!api.inApp || accounts.length <= 1) return openBundleDirect(b.bundleId);
    openOn("", b.account, () => openBundleDirect(b.bundleId));
  };
  // نختار بس بين حسابات «الربط» (اللي سجّلت دخولها في الإعدادات ← الربط)، ومنها اللي اللعبة في قائمة رغباتها.
  // لو ولا واحد منها عنده اللعبة (أضفتها بنفسك): كل حسابات الربط. ولو ما ربطت ولا حساب: كل الحسابات.
  const ownersOf = (item: WishItem) =>
    item.fromAccounts?.length ? item.fromAccounts : accounts.filter((a) => item.from.some((f) => sameName(f, a.name))).map((a) => a.account);
  const choicesFor = (item: WishItem) => {
    const linked = new Set((s.signedIn ?? []).map((l) => l.account));
    const pool = linked.size ? accounts.filter((a) => linked.has(a.account)) : accounts;
    const base = pool.length ? pool : accounts;
    const owners = ownersOf(item);
    const withGame = base.filter((a) => owners.includes(a.account));
    return withGame.length ? withGame : base;
  };
  openInSteam = (item) => {
    const appId = item.appId;
    if (!api.inApp || accounts.length <= 1) return openDirect(appId);
    const choices = choicesFor(item);
    // حساب واحد بس عنده اللعبة في قائمته: نفتح عليه على طول
    if (choices.length === 1) {
      openOn(appId, choices[0].account);
      return;
    }
    const preferred = s.settings.storeAccount;
    if (preferred != null && choices.some((a) => a.account === preferred)) {
      openOn(appId, preferred);
      return;
    }
    setRememberStore(false);
    setStorePick({ appId, choices, owners: ownersOf(item) });
  };
  const storePicker = storePick && (
    <div className="overlay" onClick={() => setStorePick(null)}>
      <div className="dialog account-dialog" onClick={(e) => e.stopPropagation()}>
        <h2>{tr("تفتحها في Steam على أي حساب؟", "Open it in Steam on which account?")}</h2>
        <div className="account-choices">
          {storePick.choices.map((a) => (
              <button
                key={a.account}
                type="button"
                className={a.active ? "account-choice active" : "account-choice"}
                onClick={() => {
                  const appId = storePick.appId;
                  setStorePick(null);
                  if (rememberStore) save({ ...s.settings, storeAccount: a.account }, false);
                  openOn(appId, a.account);
                }}
              >
                {api.localImage(a.avatar) ? <img className="avatar" src={api.localImage(a.avatar)!} alt="" /> : <span className="avatar placeholder">{a.name.slice(0, 1).toUpperCase()}</span>}
                <span className="account-name" dir="ltr">
                  {a.name}
                </span>
                <small>
                  {storePick.owners.includes(a.account) ? <><Icon name="heart" filled />{tr("في قائمة رغباته", "On its wishlist")}</> : a.active ? tr("الداخل الحين", "Signed in now") : ""}
                </small>
              </button>
            ))}
        </div>
        <label className="remember-pick">
          <input type="checkbox" checked={rememberStore} onChange={(e) => setRememberStore(e.target.checked)} />
          {tr("لما تكون اللعبة في قائمته، افتح عليه على طول بدون ما تسألني (تغيّره من الإعدادات ← الربط)", "When the game is on its wishlist, open on it without asking (change it in Settings → Connections)")}
        </label>
        <p className="dialog-text">{tr("لو اخترت حساب غير الداخل، أبدّل له بالسويتشر (Steam يعيد التشغيل) وبعدها أفتح الصفحة.", "If you pick another account, I'll switch with the Switcher (Steam restarts) and then open the page.")}</p>
      </div>
    </div>
  );

  const removeItem = (item: WishItem) => {
    const accounts = item.fromAccounts ?? [];
    // إزالة فورية من الواجهة لإحساس سريع، ثم مزامنة الحذف مع الخلفية و Steam
    const nextLocal = s.settings.local.filter((id) => id !== item.appId);
    const nextTargets = { ...(s.settings.targets ?? {}) };
    delete nextTargets[item.appId];
    onState({
      ...s,
      items: s.items.filter((i) => i.appId !== item.appId),
      settings: { ...s.settings, local: nextLocal, targets: nextTargets },
    });
    if (openId === item.appId) setOpenId(null);
    if (!api.inApp) {
      onNotice(tr(`انحذفت ${item.name} من قائمة الرغبات ✓`, `Removed ${item.name} from wishlist ✓`));
      return;
    }
    api.removeWishlistItem(item.appId, accounts).then(
      (res) => {
        onState(res.state);
        onNotice(
          res.removedFromSteam > 0
            ? tr(`انحذفت ${item.name} من البرنامج ومن Steam ✓`, `Removed ${item.name} from M Launcher and Steam ✓`)
            : accounts.length > 0
              ? tr(
                  `انحذفت ${item.name} من القائمة (سجّل دخول حسابها داخل قائمة الرغبات لحذفها من Steam تلقائياً)`,
                  `Removed ${item.name} from list (sign in to that Steam account in Wishlist to also remove it on Steam)`,
                )
              : tr(`انحذفت ${item.name} من قائمة الرغبات ✓`, `Removed ${item.name} from wishlist ✓`),
        );
      },
      (err) => onNotice(String(err)),
    );
  };

  const opened = openId ? s.items.find((i) => i.appId === openId) : undefined;
  if (opened) {
    return (
      <>
        {storePicker}
      <WishGame
        item={opened}
        state={s}
        list={priceRows(opened, s, stores)}
        onBack={() => setOpenId(null)}
        onRemove={() => removeItem(opened)}
        onTarget={(amount) => {
          const targets = { ...(s.settings.targets ?? {}) };
          const targetInputs = { ...(s.settings.targetInputs ?? {}) };
          delete targets[opened.appId];
          delete targetInputs[opened.appId];
          if (amount != null) {
            targets[opened.appId] = Math.round(toSar(amount) * 100) / 100;
            if (currencyCode() !== "SAR") targetInputs[opened.appId] = { amount, currency: currencyCode() };
          }
          save({ ...s.settings, targets, targetInputs }, false);
        }}
      />
      </>
    );
  }

  return (
    <div className="st wl">
      {storePicker}
      <header className="st-head wl-header">
        <button type="button" className="st-back" onClick={onBack}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M15 5l-7 7 7 7" />
          </svg>
          {tr("رجوع", "Back")}
        </button>
        <div className="wl-title-wrap">
          <h1>{tr("قائمة الرغبات", "Wishlist")}</h1>
          <span className={busy || progress ? "wl-updated live" : "wl-updated"}>
            {progress ? (
              <ProgressText p={progress} />
            ) : busy ? (
              tr("أحدّث الأسعار…", "Updating prices…")
            ) : s.fetchedAt ? (
              updatedLabel(s.fetchedAt)
            ) : (
              ""
            )}
          </span>
        </div>
        <div className="wl-sort wl-tabs" role="tablist">
          <button type="button" className={tab === "list" ? "on" : ""} onClick={() => setTab("list")}>
            {tr("قائمتي", "My list")}
            {s.items.length > 0 && <b className="wl-tab-cnt">{s.items.length}</b>}
          </button>
          <button type="button" className={tab === "radar" ? "on" : ""} onClick={() => setTab("radar")}>
            <Icon name="target" />{tr("يناسب ذوقك", "Matches your taste")}
          </button>
          <button type="button" className={tab === "loves" ? "on" : ""} onClick={() => setTab("loves")}>
            <Icon name="heart" filled />{tr("ألعاب أحبها", "Games I love")}
          </button>
        </div>
        <div className="wl-head-actions">
          <button
            type="button"
            className="btn small"
            disabled={busy || !api.inApp}
            onClick={() => {
              setBusy(true);
              api.refreshWishlist(true).then(onState, () => {}).finally(() => setBusy(false));
            }}
          >
            {busy ? tr("أحدّث…", "Refreshing…") : tr("↻ حدّث الأسعار", "↻ Refresh")}
          </button>
          <button
            type="button"
            className="btn small"
            disabled={signing}
            title={tr("تدخل حساب Steam مرة وحدة، وقائمة رغباته تنسحب بروحها بعدها (حتى لو خاصة)", "Sign in to a Steam account once and its wishlist syncs on its own (even if private)")}
            onClick={addAccount}
          >
            {signing ? tr("أستناك…", "Waiting…") : tr("+ حساب", "+ Account")}
          </button>
          <button type="button" className={showSettings ? "btn small on" : "btn small"} onClick={() => setShowSettings(!showSettings)}>
            {tr("⚙ الإعدادات", "⚙ Settings")}
          </button>
        </div>
      </header>

      {showSettings && (
        <section className="st-card wl-settings">
          <h3>
            {tr("قوائم رغبات حسابات Steam", "Steam account wishlists")}
            <small>{tr("الحسابات الداخلة تنفحص كل دقيقة (ووقت اللعب كل 10 دقايق)، والباقي كل 10 دقايق", "Signed-in accounts are checked every minute (every 10 while you play); the rest every 10 minutes")}</small>
          </h3>
          <div className="wl-logins">
            <p className="wl-logins-note">
              {tr(
                "الحسابات الخاصة: ادخلها هنا مرة وحدة وتنقرى قوائمها بروحها بعدها وتظل خاصة. تقدر تضيف كم حساب تبي. الباسورد تكتبه في صفحة Steam نفسها، والبرنامج ما يشوفه ولا يحفظه.",
                "Private accounts: sign in here once and their wishlists sync on their own while staying private. Add as many as you like. You type the password into Steam's own page; the app never sees or stores it.",
              )}
            </p>
            <div className="wl-checks">
              {(s.signedIn ?? []).map((l) => (
                <span key={l.account} className={l.expired ? "wl-check expired" : "wl-check on"}>
                  <span dir="ltr">{l.name}</span>
                  {s.accountCounts?.[String(l.account)] ? <small className="wl-acc">{s.accountCounts[String(l.account)]}</small> : null}
                  {l.expired ? (
                    <button type="button" className="wl-acc locked" onClick={addAccount} title={tr("Steam طلب دخول من جديد", "Steam asked to sign in again")}>
                      {tr("انتهى الدخول، ادخل من جديد", "signed out, sign in again")}
                    </button>
                  ) : (
                    <small className="wl-acc signed">{tr("داخل ✓", "signed in ✓")}</small>
                  )}
                  <button
                    type="button"
                    className="wl-x"
                    title={tr("طلّعه من البرنامج", "Sign out here")}
                    onClick={() => {
                      if (!api.inApp) return;
                      api.steamWebLogout(l.account).then(() => onState({ ...s, signedIn: (s.signedIn ?? []).filter((x) => x.account !== l.account) }));
                    }}
                  >
                    ×
                  </button>
                </span>
              ))}
              {addButton}
            </div>
          </div>
          <h3>{tr("حسابات Steam على الجهاز", "Steam accounts on this PC")}<small>{tr("العامة تنقرى بدون دخول", "Public ones are read without signing in")}</small></h3>
          <div className="wl-checks">
            {accounts.map((a) => {
              const on = s.settings.accounts.length === 0 || s.settings.accounts.includes(a.account);
              const count = s.accountCounts?.[String(a.account)];
              const signed = s.signedIn?.some((l) => l.account === a.account);
              const locked = s.private?.includes(a.account) && !signed;
              return (
                <label key={a.account} className={on ? "wl-check on" : "wl-check"}>
                  <input
                    type="checkbox"
                    checked={on}
                    onChange={(e) => {
                      const all = accounts.map((x) => x.account);
                      const current = s.settings.accounts.length ? s.settings.accounts : all;
                      const next = e.target.checked ? [...current, a.account] : current.filter((x) => x !== a.account);
                      // كلهم مختارين = تلقائي (يدخل أي حساب جديد بروحه).
                      save({ ...s.settings, accounts: all.every((x) => next.includes(x)) ? [] : next }, true);
                    }}
                  />
                  <span dir="ltr">{a.name}</span>
                  {count ? <small className="wl-acc">{count}</small> : null}
                  {signed ? (
                    <small className="wl-acc signed">{tr("داخل ✓", "signed in ✓")}</small>
                  ) : locked ? (
                    <small className="wl-acc locked">{tr("خاص", "private")} <Icon name="lock" /></small>
                  ) : null}
                </label>
              );
            })}
          </div>
          <h3>{tr("العملة", "Currency")}<small>{tr("كل الأسعار والرسم والتنبيهات تطلع فيها", "Prices, the chart and alerts are shown in it")}</small></h3>
          <div className="wl-checks" role="radiogroup" aria-label={tr("العملة", "Currency")}>
            {CURRENCIES.map(([code, ar, en]) => {
              const on = (s.settings.currency ?? "SAR") === code;
              return (
                <label key={code} className={on ? "wl-check on" : "wl-check"}>
                  <input
                    type="radio"
                    name="wl-currency"
                    checked={on}
                    // لو ما اخترت دول بنفسك، دولة المقارنة تتبع العملة، فنجيب أسعارها.
                    onChange={() => save({ ...s.settings, currency: code }, s.settings.regions.length === 0)}
                  />
                  <b className="wl-cc">{code}</b>
                  <span>{tr(ar, en)}</span>
                </label>
              );
            })}
          </div>
          <h3>
            {tr("سعر Steam في دول ثانية", "Steam price in other regions")}
            <small>{tr("محوّل لعملتك بسعر صرف اليوم", "Converted to your currency at today's rate")}</small>
          </h3>
          <div className="wl-checks">
            {REGIONS.map(([code]) => {
              const regions = selectedRegions(s.settings);
              const on = regions.includes(code);
              return (
                <label key={code} className={on ? "wl-check on" : "wl-check"}>
                  <input
                    type="checkbox"
                    checked={on}
                    onChange={(e) => {
                      const next = e.target.checked ? [...regions, code] : regions.filter((x) => x !== code);
                      if (next.length) save({ ...s.settings, regions: next }, true);
                    }}
                  />
                  <b className="wl-cc">{code}</b>
                  <span>{regionName(code)}</span>
                </label>
              );
            })}
          </div>
          <h3>{tr("المتاجر اللي تقارن بينها", "Stores to compare")}<small>{tr("أسعارها بالدولار (من CheapShark)", "Prices in USD (from CheapShark)")}</small></h3>
          <div className="wl-checks">
            {Object.entries(s.stores).map(([id, name]) => (
              <label key={id} className={stores.includes(id) ? "wl-check on" : "wl-check"}>
                <input
                  type="checkbox"
                  checked={stores.includes(id)}
                  onChange={(e) => save({ ...s.settings, stores: e.target.checked ? [...stores, id] : stores.filter((x) => x !== id) }, false)}
                />
                <span>{name}</span>
              </label>
            ))}
          </div>
        </section>
      )}

      {tab === "loves" ? (
        <Loves />
      ) : tab === "radar" ? (
        <Radar
          usdToSar={(usd) => usdToSar(usd, s.rates)}
          inList={s.items.map((i) => i.appId)}
          onAdd={(appId, name) => {
            save(
              {
                ...s.settings,
                local: s.settings.local.includes(appId) ? s.settings.local : [...s.settings.local, appId],
                hidden: (s.settings.hidden ?? []).filter((id) => id !== appId),
              },
              true,
            );
            onNotice(tr(`انضافت ${name} لقائمتك. أجيب أسعارها…`, `Added ${name}. Getting its prices…`));
          }}
        />
      ) : (
        <>
        <section className="st-card wl-add">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              search();
            }}
          >
            <input dir="auto" className="text-input" placeholder={tr("أضف لعبة لقائمتك: اكتب اسمها", "Add a game: type its name")} value={term} onChange={(e) => setTerm(e.target.value)} />
            <button type="submit" className="btn primary">{tr("دوّر", "Search")}</button>
          </form>
          {hits.length > 0 && (
            <div className="wl-hits">
              {hits.map((h) => {
                const has = s.settings.local.includes(h.appId);
                return (
                  <div key={h.appId} className="wl-hit">
                    <img src={api.artOf(h.appId)?.header ?? `https://cdn.cloudflare.steamstatic.com/steam/apps/${h.appId}/capsule_184x69.jpg`} alt="" />
                    <span dir="auto">{h.name}</span>
                    <small>{h.price}</small>
                    <button
                      type="button"
                      className={has ? "btn" : "btn primary"}
                      disabled={has}
                      onClick={() => {
                        save(
                          {
                            ...s.settings,
                            local: [...s.settings.local, h.appId],
                            hidden: (s.settings.hidden ?? []).filter((id) => id !== h.appId),
                          },
                          true,
                        );
                        onNotice(tr(`انضافت ${h.name} لقائمتك. أجيب أسعارها…`, `Added ${h.name}. Getting its prices…`));
                      }}
                    >
                      {has ? tr("بقائمتك ✓", "In your list ✓") : <><Icon name="heart" />{tr("أضف", "Add")}</>}
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {s.items.length === 0 ? (
          <p className="st-note">{tr("قائمتك فاضية. أضف لعبة من فوق، أو أضف حساب Steam.", "Your list is empty. Add a game above, or add a Steam account.")}</p>
        ) : (
          (() => {
            const rows = new Map(s.items.map((item) => [item.appId, priceRows(item, s, stores)]));
            const best = (item: WishItem) =>
              (rows.get(item.appId) ?? []).reduce<number | null>((min, r) => (r.sar != null && (min == null || r.sar < min) ? r.sar : min), null);
            const off = (item: WishItem) => Math.max(0, ...(rows.get(item.appId) ?? []).map((r) => r.discount));
            const byName = (a: WishItem, b: WishItem) => a.name.localeCompare(b.name);
            const missingLast = (x: number | null, dir: number) => (x == null ? Infinity : x * dir);
            const q = listFilter.trim().toLowerCase();
            const items = s.items
              .filter((item) => (!salesOnly || onSale(item, stores, s.rates)) && (!q || item.name.toLowerCase().includes(q)))
              .sort((a, b) => {
                // اللي ما نزلت (أو بدون أي سعر) دايماً تحت، الأقرب نزولاً أول.
                const late = (i: WishItem) => !!i.coming || (!i.steam && !(i.regions ?? []).length);
                if (late(a) !== late(b)) return late(a) ? 1 : -1;
                if (a.coming && b.coming) return (a.coming.date ?? Infinity) - (b.coming.date ?? Infinity) || byName(a, b);
                switch (sort) {
                  case "low":
                    return missingLast(best(a), 1) - missingLast(best(b), 1) || byName(a, b);
                  case "high":
                    return missingLast(best(a), -1) - missingLast(best(b), -1) || byName(a, b);
                  case "discount":
                    return off(b) - off(a) || byName(a, b);
                  case "name":
                    return byName(a, b);
                  default:
                    return Number(onSale(b, stores, s.rates)) - Number(onSale(a, stores, s.rates)) || off(b) - off(a) || byName(a, b);
                }
              });
            const sales = s.items.filter((item) => onSale(item, stores, s.rates)).length;
            const lowsHit = s.items.filter((item) => {
              const b = best(item);
              const low = s.lows?.[item.appId];
              const target = targetSar(s.settings, item.appId, s.rates);
              return (b != null && low != null && b <= low.sar + 0.5) || (b != null && target != null && b <= target);
            }).length;
            return (
              <>
                <SaleBar onSalesOnly={() => setSalesOnly((v) => !v)} salesOnly={salesOnly} saleCount={sales} />
                <div className="wl-kpis">
                  <button type="button" className={!salesOnly ? "wl-kpi on" : "wl-kpi"} onClick={() => setSalesOnly(false)}>
                    <strong>{s.items.length}</strong>
                    <span>{tr("في قائمتك", "In wishlist")}</span>
                  </button>
                  <button type="button" className={salesOnly ? "wl-kpi deal on" : "wl-kpi deal"} onClick={() => setSalesOnly((v) => !v)}>
                    <strong>{sales}</strong>
                    <span>{tr("عليها تخفيض الآن", "On sale now")}</span>
                  </button>
                  {lowsHit > 0 && (
                    <div className="wl-kpi hot">
                      <strong>{lowsHit}</strong>
                      <span>{tr("أقل سعر / وصلت هدفك 🔥", "All-time low / target 🔥")}</span>
                    </div>
                  )}
                  <input
                    type="search"
                    className="wl-filter-input"
                    value={listFilter}
                    onChange={(e) => setListFilter(e.target.value)}
                    placeholder={tr("فلتر قائمتك بالاسم…", "Filter your list…")}
                  />
                </div>
                <div className="wl-bar">
                  <div className="wl-sort" role="group" aria-label={tr("الترتيب", "Sort")}>
                    {SORTS.map(([mode, ar, en]) => (
                      <button key={mode} type="button" className={sort === mode ? "on" : ""} onClick={() => pickSort(mode)}>
                        {tr(ar, en)}
                      </button>
                    ))}
                  </div>
                  {(s.settings.hidden?.length ?? 0) > 0 && (
                    <button
                      type="button"
                      className="btn small"
                      onClick={() => {
                        if (!api.inApp) return;
                        api.restoreHiddenWishlist().then(
                          (next) => {
                            onState(next);
                            onNotice(tr("رجّعنا الألعاب المحذوفة — أحدّث القائمة…", "Restored hidden games — refreshing…"));
                            setBusy(true);
                            api.refreshWishlist(true).then(onState, () => {}).finally(() => setBusy(false));
                          },
                          (err) => onNotice(String(err)),
                        );
                      }}
                    >
                      {tr(`استرجاع المحذوفة (${s.settings.hidden?.length})`, `Restore hidden (${s.settings.hidden?.length})`)}
                    </button>
                  )}
                </div>
                <div className="wl-grid">
                  {items.map((item, index) => {
                    const late = (i?: WishItem) => !!i && (!!i.coming || (!i.steam && !(i.regions ?? []).length));
                    const firstComing = late(item) && !late(items[index - 1]);
                    const list = rows.get(item.appId) ?? [];
                    const top = off(item);
                    const sale = onSale(item, stores, s.rates);
                    const cardEndSec = list.find((r) => r.ends)?.ends ?? null;
                    const cardEnd = sale ? saleEndsLabel(cardEndSec) : null;
                    return (
                      <Fragment key={item.appId}>
                      {firstComing && (
                        <h3 className="wl-section">
                          {tr("ما نزلت للحين", "Not released yet")}
                          <small>{items.filter((i) => late(i)).length}</small>
                        </h3>
                      )}
                      <article className={late(item) ? "wl-card coming" : sale ? "wl-card sale" : "wl-card"}>
                        <div className="wl-art">
                          <img
                            className="wl-open"
                            src={api.artOf(item.appId)?.header ?? `https://cdn.cloudflare.steamstatic.com/steam/apps/${item.appId}/header.jpg`}
                            alt=""
                            loading="lazy"
                            title={tr("افتح صفحة اللعبة", "Open the game's page")}
                            onClick={() => setOpenId(item.appId)}
                          />
                          {cardEnd && (
                            <span className={cardEnd.expired ? "wl-art-end expired" : cardEnd.urgent ? "wl-art-end urgent" : "wl-art-end"}>
                              ⏳ {cardEnd.text}
                            </span>
                          )}
                          {item.epic?.now ? (
                            <span className="wl-off epic"><Icon name="gift" />{tr("مجانية على Epic", "Free on Epic")}</span>
                          ) : (
                            top > 0 && <span className="wl-off">-{top}%</span>
                          )}
                          {item.from.length > 1 && (
                            <span className="wl-twice" title={tr(`موجودة في: ${item.from.map((f) => (f === "mesh" ? "قائمتك" : f)).join("، ")}`, `In: ${item.from.map((f) => (f === "mesh" ? "your list" : f)).join(", ")}`)}>
                              ×{item.from.length}
                            </span>
                          )}
                          <button
                            type="button"
                            className="wl-remove"
                            title={tr("احذفها من قائمة الرغبات", "Remove from wishlist")}
                            onClick={(e) => {
                              e.stopPropagation();
                              removeItem(item);
                            }}
                          >
                            ×
                          </button>
                        </div>
                        <div className="wl-body">
                          <strong className="wl-name wl-open" dir="auto" title={item.name} onClick={() => setOpenId(item.appId)}>
                            {item.name}
                          </strong>
                          <div className="wl-meta-line">
                            <small className="wl-from">{item.from.map((f) => (f === "mesh" ? tr("قائمتك", "Your list") : f)).join(" · ")}</small>
                            <LengthLine item={item} list={list} />
                          </div>
                          {item.coming ? (
                            <p className="wl-release">
                              {tr("تنزل:", "Releases:")} <b>{comingText(item.coming)}</b>
                            </p>
                          ) : list.length === 0 ? (
                            <p className="wl-noprice">{tr("ما لقيت لها سعر", "No price found")}</p>
                          ) : (
                            <>
                              <PriceRows list={list} hideEnds={Boolean(cardEnd)} />
                              <BundleLine item={item} cheapest={cheapestOf(list)} />
                              <PriceNotes item={item} state={s} list={list} />
                            </>
                          )}
                        </div>
                      </article>
                      </Fragment>
                    );
                  })}
                </div>
              </>
            );
          })()
        )}
        </>
      )}
      <p className="wl-credit">
        {tr("الأسعار المحوّلة تقريبية. ", "Converted prices are approximate. ")}
        <a href="https://www.exchangerate-api.com" onClick={(e) => (e.preventDefault(), api.openLink("https://www.exchangerate-api.com"))}>
          Rates By Exchange Rate API
        </a>
        {" · "}
        {tr("العروض من ", "Deals from ")}
        <a href="https://www.cheapshark.com" onClick={(e) => (e.preventDefault(), api.openLink("https://www.cheapshark.com"))}>
          CheapShark
        </a>
      </p>
    </div>
  );
}

/** صفحة لعبة من قائمة الرغبات: صورها وتريلرها ووصفها، وأسعارها، والسعر اللي تبيه. */
function WishGame({ item, state, list, onBack, onRemove, onTarget }: { item: WishItem; state: WishState; list: PriceRow[]; onBack: () => void; onRemove: () => void; onTarget: (amount: number | null) => void }) {
  const [details, setDetails] = useState<GameDetails | null | undefined>(undefined);
  const target = targetAmount(state.settings, item.appId);
  const [draft, setDraft] = useState(target != null ? String(target) : "");
  useEffect(() => {
    if (!api.inApp) {
      setDetails(null);
      return;
    }
    api.storeDetails(item.appId).then(setDetails, () => setDetails(null));
  }, [item.appId]);
  const art = api.artOf(item.appId);
  const hero = art?.hero ?? art?.header ?? `https://cdn.cloudflare.steamstatic.com/steam/apps/${item.appId}/header.jpg`;
  const openSteam = () => openInSteam(item);
  const cheapest = cheapestOf(list);
  return (
    <div className="st wl wl-page">
      <header className="st-head">
        <button type="button" className="st-back" onClick={onBack}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M15 5l-7 7 7 7" />
          </svg>
          {tr("قائمة الرغبات", "Wishlist")}
        </button>
      </header>

      <section className="wl-hero">
        <img src={hero} alt="" />
        <div className="wl-hero-text">
          <h1 dir="auto">{item.name}</h1>
          <small>{item.from.map((f) => (f === "mesh" ? tr("قائمتك", "Your list") : f)).join(" · ")}</small>
          <div className="wl-hero-actions">
            <button type="button" className="btn primary" onClick={openSteam}>
              {tr("افتحها في Steam", "Open in Steam")}
            </button>
            <button type="button" className="btn" onClick={onRemove}>
              {tr("حذف من قائمة الرغبات", "Remove from wishlist")}
            </button>
          </div>
        </div>
      </section>

      <div className="wl-page-grid">
        <div className="wl-page-main">
          {!item.coming && <PriceChart appId={item.appId} regionName={regionName} low={state.lows?.[item.appId]} />}
          {details === undefined ? (
            <div className="gp-skeleton">
              <span />
              <span className="short" />
            </div>
          ) : details ? (
            <>
              <Media details={details} />
              <section className="st-card wl-about">
                <h3>{tr("عن اللعبة", "About")}</h3>
                <p dir="auto">{details.description}</p>
                {details.genres.length > 0 && (
                  <div className="wl-genres">
                    {details.genres.map((g) => (
                      <span key={g}>{g}</span>
                    ))}
                  </div>
                )}
                <dl className="wl-facts">
                  {details.developers.length > 0 && (
                    <>
                      <dt>{tr("المطوّر", "Developer")}</dt>
                      <dd>{details.developers.join("، ")}</dd>
                    </>
                  )}
                  {item.length && (item.length.endless || item.length.story) && (
                    <>
                      <dt>{tr("المدة", "Length")}</dt>
                      <dd>
                        <LengthLine item={item} list={list} />
                      </dd>
                    </>
                  )}
                  {details.release && (
                    <>
                      <dt>{tr("النزول", "Release")}</dt>
                      <dd>{details.release}</dd>
                    </>
                  )}
                  {details.metacritic != null && (
                    <>
                      <dt>Metacritic</dt>
                      <dd>{details.metacritic}</dd>
                    </>
                  )}
                </dl>
              </section>
            </>
          ) : (
            <p className="st-note">{tr("ما قدرت أجيب تفاصيلها من Steam.", "Couldn't get its details from Steam.")}</p>
          )}
        </div>

        <aside className="wl-page-side">
          <section className="st-card">
            <h3>{tr("الأسعار", "Prices")}</h3>
            {item.coming ? (
              <p className="wl-release">
                {tr("تنزل:", "Releases:")} <b>{comingText(item.coming)}</b>
              </p>
            ) : list.length === 0 ? (
              <p className="wl-noprice">{tr("ما لقيت لها سعر", "No price found")}</p>
            ) : (
              <>
                <PriceRows list={list} />
                <BundleLine item={item} cheapest={cheapestOf(list)} />
                <PriceNotes item={item} state={state} list={list} />
              </>
            )}
          </section>
          <BundleCard item={item} />
          <section className="st-card wl-target-card">
            <h3><Icon name="target" />{tr("السعر اللي تبيه", "Your price")}</h3>
            <p className="settings-hint">
              {tr("لما يوصل أرخص سعر (أي دولة أو متجر) لهالرقم أو أقل، يجيك إشعار.", "When the cheapest price (any country or store) gets to this or lower, you get a notification.")}
            </p>
            <form
              className="wl-target-form"
              onSubmit={(e) => {
                e.preventDefault();
                const n = Number(draft);
                if (draft.trim() && n > 0) onTarget(Math.round(n * 100) / 100);
              }}
            >
              <input className="text-input" type="number" min="0.01" step="any" inputMode="decimal" dir="ltr" placeholder={cheapest != null ? String(Math.max(1, Math.floor(fromSar(cheapest) * 0.7))) : "50"} value={draft} onChange={(e) => setDraft(e.target.value)} />
              <span>{currencyCode() === "SAR" ? "SR" : currencyCode()}</span>
              <button type="submit" className="btn primary small">
                {tr("احفظ", "Save")}
              </button>
              {target != null && (
                <button
                  type="button"
                  className="btn small"
                  onClick={() => {
                    setDraft("");
                    onTarget(null);
                  }}
                >
                  {tr("شيله", "Clear")}
                </button>
              )}
            </form>
          </section>
        </aside>
      </div>
    </div>
  );
}

/** «أحدّث الأسعار: 12 من 40 · عروض المتاجر» مع شريط صغير يتعبّى. */
function ProgressText({ p }: { p: { step: string; done: number; total: number } }) {
  const step: Record<string, string> = {
    steam: tr("أسعار Steam", "Steam prices"),
    stores: tr("عروض المتاجر", "store deals"),
    bundles: tr("الحزم", "bundles"),
    lengths: tr("مدة الألعاب", "game lengths"),
  };
  const label = step[p.step] ?? "";
  const counted = p.total > 0;
  return (
    <span className="wl-progress" role="status">
      {counted
        ? tr(`أحدّث الأسعار: ${p.done} من ${p.total} · ${label}`, `Updating prices: ${p.done} of ${p.total} · ${label}`)
        : tr(`أحدّث الأسعار · ${label}…`, `Updating prices · ${label}…`)}
      {counted && (
        <span className="wl-progress-bar" aria-hidden="true">
          <i style={{ width: `${Math.round((p.done / p.total) * 100)}%` }} />
        </span>
      )}
    </span>
  );
}
