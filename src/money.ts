// العملة اللي تنعرض فيها الأسعار. البرنامج يحسب ويقارن بالريال من جوا، ويحوّل وقت العرض بس.
import type { WishSettings } from "./types";

/** العملات اللي تقدر تختارها: [الرمز، الاسم بالعربي، بالإنجليزي]. لازم تطابق `CURRENCIES` في `wishlist.rs`. */
export const CURRENCIES: [string, string, string][] = [
  ["USD", "دولار أمريكي $", "US dollar $"],
  ["EUR", "يورو €", "Euro €"],
  ["GBP", "جنيه إسترليني £", "British pound £"],
  ["CNY", "يوان صيني ¥", "Chinese yuan ¥"],
  ["RUB", "روبل روسي ₽", "Russian ruble ₽"],
  ["SAR", "ريال سعودي", "Saudi riyal"],
];

/** دولة Steam الافتراضية لكل عملة. لازم تطابق `home_regions` في `wishlist.rs`. */
export const HOME_REGIONS: Record<string, string[]> = { USD: ["US"], EUR: ["DE"], GBP: ["GB"], CNY: ["CN"], RUB: ["RU"], SAR: ["SA", "UA"] };

let code = "SAR";
let rate = 1;

/** تنادى من صفحة القائمة قبل ما ترسم أي سعر. لو ما عندنا سعر صرف للحين نعرض بالريال، ما نخمّن. */
export function setMoney(currency: string | undefined, rates: Record<string, number> | undefined) {
  const r = currency ? rates?.[currency] : undefined;
  const known = currency === "SAR" || (r != null && r > 0);
  code = known && currency ? currency : "SAR";
  rate = code === "SAR" ? 1 : (r ?? 1);
}

/** رمز العملة المعروضة الحين. */
export const currencyCode = () => code;
export const fromSar = (sar: number) => sar * rate;
export const toSar = (amount: number) => amount / rate;

/** مبلغ بالعملة المعروضة (بدون تحويل): «$9.99» أو «43 SR». */
export function amountText(amount: number): string {
  const n = code === "USD" || code === "EUR" || code === "GBP" ? amount.toFixed(2).replace(/\.00$/, "") : String(Number(amount.toFixed(amount < 10 ? 2 : 0)));
  switch (code) {
    case "USD":
      return `$${n}`;
    case "EUR":
      return `${n}€`;
    case "GBP":
      return `£${n}`;
    case "CNY":
      return `¥${n}`;
    case "RUB":
      return `${n} ₽`;
    default:
      return `${n} SR`;
  }
}

/** سعر محسوب بالريال، مكتوب بالعملة المعروضة. */
export const money = (sar: number) => amountText(fromSar(sar));

/** السعر اللي تبيه بالعملة المعروضة: نفس الرقم اللي كتبته لو بنفس العملة، وإلا محوّل. */
export function targetAmount(s: WishSettings, appId: string): number | null {
  const typed = s.targetInputs?.[appId];
  if (typed && typed.currency === code) return typed.amount;
  const sar = s.targets?.[appId];
  return sar == null ? null : Math.round(fromSar(sar) * 100) / 100;
}

/** السعر اللي تبيه بالريال بسعر صرف اليوم (نفس `target_sar` في `wishlist.rs`). */
export function targetSar(s: WishSettings, appId: string, rates: Record<string, number> | undefined): number | null {
  const typed = s.targetInputs?.[appId];
  const r = typed ? rates?.[typed.currency] : undefined;
  if (typed && r && r > 0) return typed.amount / r;
  return s.targets?.[appId] ?? null;
}
