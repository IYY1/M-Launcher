// «ما فيه نت»: شريط واحد فوق بدل أخطاء متفرقة.

import { lang, tr } from "./i18n";

export default function OfflineBar({ since: offlineSince }: { since: number | null }) {
  return (
    <div className="banner offline" role="status">
      <span>
        <strong>{tr("ما فيه نت.", "You're offline.")}</strong>{" "}
        {tr(
          `تشوف آخر بيانات محفوظة${offlineSince ? ` (من الساعة ${new Date(offlineSince).toLocaleTimeString(lang === "ar" ? "ar-u-nu-latn" : "en-GB", { hour: "numeric", minute: "2-digit" })})` : ""}. ألعابك تشتغل عادي، والأسعار والأخبار تتحدث لحالها لما يرجع النت.`,
          `You're seeing the last saved data${offlineSince ? ` (since ${new Date(offlineSince).toLocaleTimeString("en-GB", { hour: "numeric", minute: "2-digit" })})` : ""}. Your games still launch; prices and news update by themselves when you're back online.`,
        )}
      </span>
    </div>
  );
}
