// «عندي ساعتين؟»: الشريط فوق (كم ساعة عندك) وصفحة الاقتراحات (اقتراحي لك، تخلصها، كمّل فيها، العب قد ما تبي).

import type { ReactNode } from "react";
import { tr } from "./i18n";
import { hours } from "./appHelpers";
import type { Pick, TimePlan } from "./timeBudget";
import type { Game } from "./types";

/** «عندي 2 ساعة» مع − و +. */
export function BudgetBar({ budget, setBudget, budgetHours, unknown }: { budget: string; setBudget: (b: string | null) => void; budgetHours: number; unknown: number }) {
  return (
    <section className="budget-bar" aria-label={tr("عندي وقت", "I have time")}>
      <label htmlFor="budget-hours">{tr("عندي", "I have")}</label>
      <button
        className="btn icon"
        aria-label={tr("نقّص نص ساعة", "Half an hour less")}
        onClick={() => setBudget(String(Math.max(0.5, budgetHours - 0.5)))}
      >
        −
      </button>
      <input
        id="budget-hours"
        type="number"
        min="0.5"
        step="0.5"
        value={budget}
        onChange={(e) => setBudget(e.target.value)}
      />
      <button
        className="btn icon"
        aria-label={tr("زوّد نص ساعة", "Half an hour more")}
        onClick={() => setBudget(String(budgetHours + 0.5))}
      >
        +
      </button>
      <span>{tr("ساعة", "hours")}</span>
      <span className="budget-hint">
        {unknown > 0
          ? tr(`${unknown} لعبة مثبتة ما نعرف مدتها، فما دخلت في الاقتراح.`, `${unknown} installed games have no known length, so they're left out.`)
          : ""}
      </span>
      <button className="btn" onClick={() => setBudget(null)}>
        {tr("رجوع لكل الألعاب", "Back to all games")}
      </button>
    </section>
  );
}

/** صفحة الاقتراحات حسب وقتك. */
export function TimePlanView({ timePlan, timePicks, fetching, budgetHours, planTile }: { timePlan: TimePlan; timePicks: Pick[]; fetching: boolean; budgetHours: number; planTile: (g: Game) => ReactNode }) {
  return (
    <div className="nh">
      {timePlan.finish.length + timePlan.resume.length + timePlan.anytime.length === 0 ? (
        <p className="nh-empty">
          {fetching
            ? tr("أجيب مدد ألعابك، لحظة…", "Fetching your game lengths, one moment…")
            : tr("ما فيه لعبة مثبتة تناسب هالوقت. جرب تزوّد الساعات.", "No installed game fits this time. Try adding hours.")}
        </p>
      ) : (
        <>
          {timePicks.length > 0 && (
            <section className="nh-row tb-picks">
              <h2>
                {tr("اقتراحي لك", "My picks for you")}
                <small>{tr("حسب وقتك، ووين وصلت، والألعاب اللي تحبها", "Based on your time, your progress and the games you love")}</small>
              </h2>
              <div className="tb-picks-list">
                {timePicks.map((p, i) => (
                  <div key={p.game.id} className={i === 0 ? "tb-pick first" : "tb-pick"}>
                    {planTile(p.game)}
                    <p className="tb-why">{p.why}</p>
                  </div>
                ))}
              </div>
            </section>
          )}
          {timePlan.finish.length > 0 && (
            <section className="nh-row">
              <h2>
                {tr("تخلصها في", "Finish within")} {hours(budgetHours)}
                <small>{tr("قصتها أقصر من وقتك، والأطول أول", "Story shorter than your time, longest first")}</small>
              </h2>
              <div className="nh-grid">{timePlan.finish.map(planTile)}</div>
            </section>
          )}
          {timePlan.resume.length > 0 && (
            <section className="nh-row">
              <h2>
                {tr("كمّل فيها", "Keep going")}
                <small>{tr("أطول من وقتك، بس لعبتها آخر شهر", "Longer than your time, but played in the last month")}</small>
              </h2>
              <div className="nh-grid">{timePlan.resume.map(planTile)}</div>
            </section>
          )}
          {timePlan.anytime.length > 0 && (
            <section className="nh-row">
              <h2>
                {tr("العب قد ما تبي", "Play as long as you like")}
                <small>{tr("ألعاب أونلاين أو بدون نهاية، تناسب أي وقت", "Online or endless games, fit any time")}</small>
              </h2>
              <div className="nh-grid">{timePlan.anytime.map(planTile)}</div>
            </section>
          )}
        </>
      )}
    </div>
  );
}
