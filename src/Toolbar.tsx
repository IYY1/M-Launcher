// أزرار الشريط فوق: «عندي ساعتين؟»، فاجئني، الإحصائيات، قائمة الرغبات، أضف لعبة، وافحص من جديد.
// ترتيبها وإظهارها من الإعدادات (appShared: TOOL_IDS).

import type { ReactNode } from "react";
import Icon from "./Icon";
import { tr } from "./i18n";
import type { ToolId } from "./appShared";

interface Props {
  budget: string | null;
  setBudget: (b: string | null) => void;
  surpriseMe: () => void;
  view: "home" | "stats" | "wishlist" | "policy";
  setView: (v: "home" | "stats" | "wishlist" | "policy") => void;
  hasSelected: boolean;
  setSelectedId: (id: string | null) => void;
  saleCount: number;
  startAdd: () => void;
  scanning: boolean;
  rescan: () => void;
}

export function toolbarButtons({ budget, setBudget, surpriseMe, view, setView, hasSelected, setSelectedId, saleCount, startAdd, scanning, rescan }: Props): Record<ToolId, ReactNode> {
  return {
    budget: (
          <button
            className={budget === null ? "btn glow" : "btn glow on"}
            title={tr("عندي ساعتين، وش ألعب؟ يقترح ألعاب تناسب وقتك", "Got two hours? Suggests games that fit your time")}
            aria-pressed={budget !== null}
            onClick={() => {
              // من أي صفحة (قائمة الرغبات، الإحصائيات، صفحة لعبة): يفتح صفحة الاقتراحات
              if (budget === null) {
                setSelectedId(null);
                setView("home");
                setBudget("2");
              } else setBudget(null);
            }}
          >
            <Icon name="clock" className="tb" />
            {tr("عندي ساعتين؟", "Got two hours?")}
          </button>
    ),
    surprise: (
          <button className="btn icon" aria-label={tr("فاجئني", "Surprise me")} title={tr("فاجئني: لعبة عشوائية من المثبتة", "Surprise me: a random installed game")} onClick={surpriseMe}>
          <Icon name="grid" className="tb" />
        </button>
    ),
    stats: (
        <button
          className={view === "stats" && !hasSelected ? "btn icon on" : "btn icon"}
          aria-label={tr("الإحصائيات", "Stats")}
          title={tr("الإحصائيات", "Stats")}
          onClick={() => {
            setSelectedId(null);
            setView(view === "stats" ? "home" : "stats");
          }}
        >
          <Icon name="bars" className="tb" />
        </button>
    ),
    wishlist: (
        <span className="wish-wrap">
          <button
            className={view === "wishlist" && !hasSelected ? "btn icon on wish-btn" : "btn icon wish-btn"}
            aria-label={tr("قائمة الرغبات", "Wishlist")}
            title={saleCount > 0 ? tr(`قائمة الرغبات: ${saleCount} عليها تخفيض`, `Wishlist: ${saleCount} on sale`) : tr("قائمة الرغبات", "Wishlist")}
            onClick={() => {
              setSelectedId(null);
              setView(view === "wishlist" ? "home" : "wishlist");
            }}
          >
            <Icon name="heart" className="tb" />
          </button>
          {/* برا الزر: بعض الثيمات تقص زوايا الأزرار */}
          {saleCount > 0 && <span className="wish-badge">{saleCount}</span>}
        </span>
    ),
    add: (
        <button className="btn" onClick={startAdd}>
            <Icon name="plus" className="tb" />
            {tr("أضف لعبة", "Add game")}
          </button>
    ),
    rescan: (
          <button
            className={scanning ? "btn icon spinning" : "btn icon"}
            aria-label={tr("افحص الجهاز من جديد", "Rescan this PC")}
            title={tr("افحص الجهاز من جديد", "Rescan this PC")}
            onClick={rescan}
          >
            <Icon name="refresh" className="tb" />
          </button>
    ),
  };
}
