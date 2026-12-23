// «عندي ساعتين، وش ألعب؟»: يختار من الألعاب المثبتة حسب الوقت اللي عند المستخدم.

import { tr } from "./i18n";
import type { Game } from "./types";

/** لعبة انلعبت خلال هالمدة تعتبر «شغال فيها» وتنقترح للتكملة. */
const RECENT_DAYS = 30;

export interface TimePlan {
  /** قصتها تخلص في الوقت اللي عندك. الأطول أول، عشان تملأ الجلسة. */
  finish: Game[];
  /** أطول من وقتك بس لعبتها قريب، فتكمل فيها. الأحدث لعب أول. */
  resume: Game[];
  /** ألعاب أونلاين أو بدون نهاية: تناسب أي وقت. اللي لعبتها أحدث أول. */
  anytime: Game[];
  /** ألعاب مثبتة ما نعرف مدتها، فما نقدر نحكم عليها. */
  unknown: number;
}

export function planFor(games: Game[], hours: number, today = new Date()): TimePlan {
  const installed = games.filter((g) => g.installed);
  const cutoff = new Date(today.getTime() - RECENT_DAYS * 86_400_000).toISOString().slice(0, 10);

  const finish = installed
    .filter((g) => g.timeToBeat.story !== null && g.timeToBeat.story <= hours)
    .sort((a, b) => b.timeToBeat.story! - a.timeToBeat.story!);

  const resume = installed
    .filter(
      (g) =>
        g.timeToBeat.story !== null &&
        g.timeToBeat.story > hours &&
        g.lastPlayed !== null &&
        g.lastPlayed >= cutoff,
    )
    .sort((a, b) => b.lastPlayed!.localeCompare(a.lastPlayed!));

  const anytime = installed
    .filter((g) => g.timeToBeat.endless)
    .sort((a, b) => (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? ""));

  return {
    finish,
    resume,
    anytime,
    unknown: installed.filter((g) => g.timeToBeat.story === null && !g.timeToBeat.endless).length,
  };
}

// ───── «اقتراحي لك»: أحسن 3 ألعاب لوقتك، وليش ─────

export interface Pick {
  game: Game;
  /** ليش اخترناها، بجملة وحدة. */
  why: string;
  score: number;
}

/** ساعات بالعربي: «45 دقيقة»، «ساعة»، «ساعتين»، «3 ساعات»، «12 ساعة». */
export function hoursText(h: number): string {
  if (h < 1) {
    const m = Math.max(5, Math.round((h * 60) / 5) * 5);
    return tr(`${m} دقيقة`, `${m} min`);
  }
  const r = Math.round(h * 2) / 2;
  if (r === 1) return tr("ساعة", "1 hour");
  if (r === 2) return tr("ساعتين", "2 hours");
  // «3 ساعات» بس للأعداد الصحيحة، و«3.5 ساعة» و«1,740 ساعة»
  const n = r >= 100 ? Math.round(r).toLocaleString("en-US") : String(r);
  if (Number.isInteger(r) && r >= 3 && r <= 10) return tr(`${n} ساعات`, `${n} hours`);
  return tr(`${n} ساعة`, `${n} hours`);
}

/** «اليوم»، «أمس»، «قبل يومين»، «قبل 5 أيام»، «قبل 20 يوم». */
export function agoText(days: number): string {
  if (days <= 0) return tr("اليوم", "today");
  if (days === 1) return tr("أمس", "yesterday");
  if (days === 2) return tr("قبل يومين", "2 days ago");
  if (days <= 10) return tr(`قبل ${days} أيام`, `${days} days ago`);
  return tr(`قبل ${days} يوم`, `${days} days ago`);
}

/**
 * يختار أحسن الألعاب المثبتة لوقتك ويقول ليش:
 * لعبة باقي لك عليها شوي وتخلصها، لعبة لعبتها قريب تكمّل فيها، لعبة تخلصها كاملة في جلستك،
 * أو لعبة أونلاين من اللي تلعبها كثير. الألعاب اللي تحبها تتقدّم شوي، واللي خلصتها غالباً ما تنقترح.
 * `played`: دقائق اللعب لكل لعبة. `loves`: أرقام Steam للألعاب اللي تحبها.
 */
export function picksFor(games: Game[], hours: number, played: Record<string, number>, loves: Set<string>, today = new Date(), count = 3): Pick[] {
  const now = today.getTime();
  const picks: Pick[] = [];
  for (const g of games) {
    if (!g.installed) continue;
    const story = g.timeToBeat.story;
    const playedH = (played[g.id] ?? 0) / 60;
    const days = g.lastPlayed ? Math.max(0, Math.floor((now - new Date(g.lastPlayed).getTime()) / 86_400_000)) : null;
    let score = 0;
    let why = "";
    if (g.timeToBeat.endless) {
      const recent = days !== null && days <= 14 ? 14 - days : 0;
      score = 45 + Math.min(playedH, 200) / 10 + recent;
      why =
        playedH >= 20
          ? tr(`من أكثر ألعابك لعباً (${hoursText(playedH)})، وتناسب أي وقت`, `One of your most played (${hoursText(playedH)}), fits any time`)
          : tr("أونلاين أو بدون نهاية، تلعب قد ما عندك", "Online or endless: play as long as you have");
    } else if (story !== null) {
      // بدأتها: فيها وقت لعب، أو انلعبت قبل (حتى لو وقتها مو معروف، مثل بعض ألعاب Epic)
      const timed = playedH >= 0.5;
      const started = timed || days !== null;
      const left = story - playedH;
      if (timed && left <= 0.25) continue; // خلصتها غالباً
      if (timed && left <= hours && (days === null || days <= 90)) {
        score = 100 + (days !== null ? Math.max(0, 30 - days) / 3 : 0);
        why = tr(`باقي لك تقريباً ${hoursText(left)} وتخلصها`, `About ${hoursText(left)} left to finish it`);
      } else if (started && days !== null && days <= 14) {
        score = 80 - days;
        why = timed
          ? tr(`لعبتها ${agoText(days)}، كمّل فيها (باقي تقريباً ${hoursText(left)})`, `You played it ${agoText(days)}, keep going (about ${hoursText(left)} left)`)
          : tr(`لعبتها ${agoText(days)}، كمّل فيها`, `You played it ${agoText(days)}, keep going`);
      } else if (!started && story <= hours) {
        score = 70 + (story / hours) * 10;
        why = tr(`تخلصها كاملة في جلسة وحدة (${hoursText(story)})`, `Finish it in one sitting (${hoursText(story)})`);
      } else if (!started) {
        score = 30;
        why = tr(`ما بدأتها، وأول ${hoursText(hours)} منها بداية حلوة`, `You haven't started it, the first ${hoursText(hours)} are a good start`);
      } else {
        continue;
      }
    } else {
      continue;
    }
    if (g.platform === "steam" && loves.has(g.platformId)) {
      score += 15;
      why += tr(" · من الألعاب اللي تحبها", " · one you love");
    }
    picks.push({ game: g, why, score });
  }
  return picks.sort((a, b) => b.score - a.score).slice(0, count);
}
