// أشياء صغيرة مشتركة للواجهة الرئيسية: أنواع الفلاتر وقوائمها، شريط العنوان، والنصوص الصغيرة.

import type { ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import * as api from "./api";
import { tr } from "./i18n";
import { PLATFORM_LABEL, type Platform, type SteamAccount } from "./types";

export type DurationBucket = "lt5" | "5to15" | "15to40" | "gt40";
export type Status = "installed" | "notInstalled" | "hidden";

export const VIEW_KEY = "mesh-view";

/** حسابات تجريبية للمتصفح (معاينة الإعدادات بدون البرنامج). */
export const MOCK_ACCOUNTS: SteamAccount[] = [
  { id: 1, name: "player_main", nickname: "PlayerOne", games: 431, selected: true, verified: null, avatar: null },
  { id: 2, name: "player_alt", nickname: "PlayerTwo", games: 70, selected: true, verified: null, avatar: null },
  { id: 3, name: "player_alt2", nickname: "PlayerThree", games: 22, selected: false, verified: null, avatar: null },
];

/** شريط العنوان بتصميم البرنامج بدل شريط ويندوز: تسحبه تحرك النافذة، ودبل كليك يكبّرها. */
export function TitleBar({ iconSrc = "/app-icon.png" }: { iconSrc?: string }) {
  const win = () => (api.inApp ? getCurrentWindow() : null);
  return (
    <div className="titlebar" data-tauri-drag-region dir="ltr">
      <span className="titlebar-brand" data-tauri-drag-region>
        <img
          className="titlebar-icon"
          src={iconSrc}
          alt=""
          data-tauri-drag-region
          onError={(e) => {
            if (!e.currentTarget.src.endsWith("/app-icon.png")) e.currentTarget.src = "/app-icon.png";
          }}
        />
        <span className="titlebar-name" data-tauri-drag-region>
          M Launcher
        </span>
      </span>
      <div className="titlebar-buttons">
        <button type="button" aria-label={tr("تصغير", "Minimize")} onClick={() => void win()?.minimize()}>
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1 5h8" />
          </svg>
        </button>
        <button type="button" aria-label={tr("تكبير", "Maximize")} onClick={() => void win()?.toggleMaximize()}>
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <rect x="1.5" y="1.5" width="7" height="7" />
          </svg>
        </button>
        <button type="button" className="titlebar-close" aria-label={tr("إغلاق", "Close")} onClick={() => void win()?.close()}>
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1.5 1.5l7 7M8.5 1.5l-7 7" />
          </svg>
        </button>
      </div>
    </div>
  );
}

/** الفلاتر والترتيب من آخر مرة. */
export function remembered(): {
  platform?: Platform | "all";
  bucket?: DurationBucket | null;
  status?: Status | null;
  owned?: "mine" | "family" | null;
  sort?: Sort;
} {
  try {
    return JSON.parse(localStorage.getItem(VIEW_KEY) ?? "{}");
  } catch {
    return {};
  }
}
export type Sort = "name" | "shortest" | "lastPlayed" | "mostPlayed";

export const PLATFORMS = Object.keys(PLATFORM_LABEL) as Platform[];

export const BUCKETS: { id: DurationBucket; label: string; test: (h: number) => boolean }[] = [
  { id: "lt5", label: tr("أقل من 5 س", "Under 5 h"), test: (h) => h < 5 },
  { id: "5to15", label: tr("5 إلى 15 س", "5–15 h"), test: (h) => h >= 5 && h <= 15 },
  { id: "15to40", label: tr("15 إلى 40 س", "15–40 h"), test: (h) => h > 15 && h <= 40 },
  { id: "gt40", label: tr("أكثر من 40 س", "Over 40 h"), test: (h) => h > 40 },
];

export const SORTS: { id: Sort; label: string }[] = [
  { id: "name", label: tr("الاسم", "Name") },
  { id: "shortest", label: tr("الأقصر أول", "Shortest first") },
  { id: "lastPlayed", label: tr("آخر لعب", "Last played") },
  { id: "mostPlayed", label: tr("الأكثر لعب", "Most played") },
];

/** دقايق اللعب كنص: «45 دقيقة» أو «12 ساعة» أو «1,722 ساعة». */
export const playedText = (minutes: number) =>
  minutes < 60
    ? tr(`${minutes} دقيقة`, `${minutes} min`)
    : tr(`${Math.round(minutes / 60).toLocaleString()} ساعة`, `${Math.round(minutes / 60).toLocaleString()} h`);

export const hours = (h: number | null) => (h === null ? tr("؟", "?") : tr(`${h} س`, `${h} h`));

export function Chip(props: { active: boolean; onClick: () => void; children: ReactNode }) {
  return (
    <button
      className={props.active ? "chip active" : "chip"}
      aria-pressed={props.active}
      onClick={props.onClick}
    >
      {props.children}
    </button>
  );
}
