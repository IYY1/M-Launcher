// مساعدات عرض الرانكات متعددة الألعاب من MESH Ranks (10 ألعاب + أدوار متعددة).
import { tr } from "./i18n";
import type { AccountBadge, RankInfo } from "./types";

const GAME_ORDER = [
  "marvel_rivals",
  "overwatch2",
  "cs2",
  "dota2",
  "apex_legends",
  "rocket_league",
  "r6_siege",
  "valorant",
  "league_of_legends",
  "fortnite",
] as const;

const GAME_NAMES: Record<string, [ar: string, en: string]> = {
  marvel_rivals: ["مارفل رايفلز", "Marvel Rivals"],
  overwatch2: ["أوفرواتش 2", "Overwatch 2"],
  cs2: ["كاونتر سترايك 2", "Counter-Strike 2"],
  dota2: ["دوتا 2", "Dota 2"],
  apex_legends: ["أبيكس ليجندز", "Apex Legends"],
  rocket_league: ["روكيت ليق", "Rocket League"],
  r6_siege: ["رينبو سيكس سيج", "Rainbow Six Siege"],
  valorant: ["فالورانت", "VALORANT"],
  league_of_legends: ["ليج أوف ليجندز", "League of Legends"],
  fortnite: ["فورتنايت", "Fortnite"],
};

const ROLE_ORDER = ["Tank", "Damage", "Support", "Open", "1v1", "2v2", "3v3", "Solo/Duo", "Flex", "TFT"];

export function rankGameLabel(gameId: string): string {
  const pair = GAME_NAMES[gameId];
  return pair ? tr(pair[0], pair[1]) : gameId;
}

/** الألعاب اللي فعلاً فيها رانك واحد على الأقل بين حسابات المستخدم، مرتبة. */
export function availableRankGames(badges: AccountBadge[]): string[] {
  const seen = new Set<string>();
  for (const b of badges) {
    if (b.ranks) {
      for (const k of Object.keys(b.ranks)) seen.add(k);
    } else if (b.rank) {
      seen.add(b.rank.game || "marvel_rivals");
    }
  }
  const ordered: string[] = [];
  for (const id of GAME_ORDER) {
    if (seen.delete(id)) ordered.push(id);
  }
  for (const extra of Array.from(seen).sort()) ordered.push(extra);
  return ordered;
}

/** يرجّع الرانك المعروض للحساب حسب اختيار المستخدم (`auto` = يتبع اللعبة المختارة في MESH Ranks). */
export function badgeRankFor(badge: AccountBadge, rankGame: string): RankInfo | null {
  if (rankGame === "auto") return badge.rank ?? null;
  if (badge.ranks && badge.ranks[rankGame]) return badge.ranks[rankGame];
  if (badge.rank && badge.rank.game === rankGame) return badge.rank;
  return null;
}

/** نص الأدوار المتعددة مرتباً (مثل `Tank: Diamond 3 · Damage: Master 4 · Support: Platinum 1`). */
export function formatRankRoles(roles?: Record<string, string> | null): string {
  if (!roles) return "";
  const entries = Object.entries(roles).filter(([, v]) => Boolean(v));
  if (entries.length === 0) return "";
  entries.sort((a, b) => {
    const ia = ROLE_ORDER.indexOf(a[0]);
    const ib = ROLE_ORDER.indexOf(b[0]);
    if (ia !== -1 && ib !== -1) return ia - ib;
    if (ia !== -1) return -1;
    if (ib !== -1) return 1;
    return a[0].localeCompare(b[0]);
  });
  return entries.map(([k, v]) => `${k}: ${v}`).join(" · ");
}

/** تلميح كامل عند التمرير على أيقونة الرانك. */
export function formatRankTooltip(info: RankInfo | null): string {
  if (!info) return "";
  const head = `${rankGameLabel(info.game || "marvel_rivals")} · ${info.rank}${info.level ? ` (Lv ${info.level})` : ""}`;
  const roles = formatRankRoles(info.roles);
  return roles ? `${head}\n${roles}` : head;
}
