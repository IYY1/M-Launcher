// تبويب «الأداء والإعدادات» في صفحة اللعبة (كان داخل App.tsx). الحالة تبقى في App وتوصل هنا كخصائص.

import { useEffect, useState, type Dispatch, type SetStateAction } from "react";
import * as api from "./api";
import FpsHistory from "./FpsHistory";
import { tr } from "./i18n";
import {
  BOTTLENECK_LABEL,
  CONFIDENCE_LABEL,
  LIMIT_LABEL,
  PROFILE_LABEL,
  RATING_LABEL,
  TIER_LABEL,
  type ApplyPlan,
  type Device,
  type Estimate,
  type Game,
  type Measurement,
  type PerfImpact,
  type Preset,
  type PresetProfile,
  type ProfileId,
} from "./types";

const IMPACT_LABEL: Record<PerfImpact, string> = {
  light: tr("تأثير خفيف", "Light impact"),
  medium: tr("تأثير متوسط", "Medium impact"),
  heavy: tr("تأثير ثقيل", "Heavy impact"),
};

export interface GamePerformanceProps {
  applyBusy: boolean;
  applyMode: "quality" | "performance";
  applyMsg: string | null;
  applyPlan: ApplyPlan | null;
  device: Device | null;
  estimate: Estimate | null;
  measureNext: string[];
  measureOnce: boolean;
  measured: Measurement[];
  otherModeChanges: number;
  preset: Preset | null;
  profile: PresetProfile | null;
  runApply: (restore: boolean) => Promise<void>;
  runDiagnosis: (game: Game) => Promise<void>;
  selected: Game;
  setMeasureNext: Dispatch<SetStateAction<string[]>>;
  setNotice: Dispatch<SetStateAction<string | null>>;
  setProfileId: Dispatch<SetStateAction<ProfileId | null>>;
}

export default function GamePerformance(props: GamePerformanceProps) {
  const { applyBusy, applyMode, applyMsg, applyPlan, device, estimate, measureNext, measureOnce, measured, otherModeChanges, preset, profile, runApply, runDiagnosis, selected, setMeasureNext, setNotice, setProfileId } = props;
  return (
    <div className="gp-perf">
      <div className="gp-col">
        <section className="gp-card">
          <h3>{tr("على جهازك", "On your PC")}</h3>
          {device && (
            <div className="gp-device">
              <span dir="ltr">{device.hardware.gpu.replace(/^(NVIDIA GeForce|AMD Radeon) /, "")}</span>
              <span dir="ltr">
                {device.hardware.width}×{device.hardware.height} · {device.hardware.refresh}Hz
              </span>
              <span>{tr(`جهاز ${TIER_LABEL[device.tier]}`, `${TIER_LABEL[device.tier]} PC`)}</span>
            </div>
          )}
          {measured.length > 0 && (() => {
            const last = measured[measured.length - 1];
            return (
              <>
              <div className={`fps-box ${last.limit === "gpu" ? "high" : "medium"} measured`}>
                <div className="fps-head">
                  <span>{tr("قياس من جهازك", "Measured on your PC")} ({last.date})</span>
                  <strong>{Math.round(last.fpsAvg)} {tr("فريم", "fps")}</strong>
                </div>
                <p className="fps-conf">
                  {tr("أقل 1%:", "1% low:")} {Math.round(last.fpsLow1)} · {LIMIT_LABEL[last.limit]}
                </p>
                <p className="fps-basis">
                  {tr(`الكرت كان شغال ${Math.round(last.gpuBusy * 100)}% من وقت كل فريم.`, `The GPU was busy ${Math.round(last.gpuBusy * 100)}% of each frame.`)}
                  {last.stuttersPerMin > 0 ? tr(` تقطيعات: ${last.stuttersPerMin} في الدقيقة.`, ` Stutters: ${last.stuttersPerMin} per minute.`) : tr(" بدون تقطيعات.", " No stutters.")}
                  {tr(` انحسب من ${Math.max(1, Math.round(last.seconds / 60))} دقيقة لعب`, ` Based on ${Math.max(1, Math.round(last.seconds / 60))} minutes of play`)}
                  {(last.skippedSeconds ?? 0) >= 60
                    ? tr(`، وانشالت ${Math.round((last.skippedSeconds ?? 0) / 60)} دقيقة قوائم وتحميل.`, `; ${Math.round((last.skippedSeconds ?? 0) / 60)} minutes of menus and loading left out.`)
                    : "."}
                  {measured.length > 1 ? tr(` (${measured.length} جلسات مقاسة)`, ` (${measured.length} sessions measured)`) : ""}
                </p>
              </div>
              <FpsHistory sessions={measured} appliedOn={applyPlan?.appliedOn ?? null} />
              </>
            );
          })()}
          {measureOnce && selected.installed && (
            <button
              type="button"
              className={measureNext.includes(selected.id) ? "btn primary measure-next" : "btn measure-next"}
              onClick={() => {
                const on = !measureNext.includes(selected.id);
                api.requestMeasure(selected.id, on).then(
                  () => setMeasureNext((list) => (on ? [...list, selected.id] : list.filter((id) => id !== selected.id))),
                  (err) => setNotice(String(err)),
                );
              }}
            >
              {measureNext.includes(selected.id)
                ? tr("بتنقاس المرة الجاية ✓ (اضغط للإلغاء)", "Will be measured next time ✓ (click to cancel)")
                : tr("قِس المرة الجاية", "Measure next time")}
            </button>
          )}
          {estimate && (
            <div className="fps-box low estimate">
              <div className="fps-head">
                <span>{tr("التوقع قبل التشغيل (1440p)", "Estimate before playing (1440p)")}</span>
                <strong>
                  {device && estimate.fps1440[0] >= device.hardware.refresh
                    ? tr(`فوق حد شاشتك (${device.hardware.refresh})`, `Above your screen's limit (${device.hardware.refresh})`)
                    : `${estimate.fps1440[0]}–${estimate.fps1440[1]}`}
                </strong>
              </div>
              <p className="fps-basis">{estimate.basis}</p>
              <p className="fps-basis" dir="ltr">
                {estimate.requirement}
              </p>
            </div>
          )}
          {measured.length === 0 && !estimate && <MeasureHint />}
        </section>
        {preset?.optimization && (
          <section className={`gp-card understanding ${preset.optimization.rating}`}>
            <h3>{tr("فهم اللعبة", "How the game runs")}</h3>
            <div className="tags">
              <span className="impact rating">{RATING_LABEL[preset.optimization.rating]}</span>
              <span className="impact">{BOTTLENECK_LABEL[preset.optimization.bottleneck]}</span>
              {preset.optimization.engine && (
                <span className="impact" dir="ltr">
                  {preset.optimization.engine}
                </span>
              )}
            </div>
            <p className="summary">{preset.optimization.summary}</p>
            {preset.auto && (
              <p className="auto-note">
                {tr("ما عندنا فهم مكتوب لهاللعبة، فهذا تلقائي من ملفاتها على جهازك.", "There's no written profile for this game, so this one is automatic from its files on your PC.")}
              </p>
            )}
            {preset.optimization.points.length > 0 && (
              <ul>
                {preset.optimization.points.map((point) => (
                  <li key={point}>{point}</li>
                ))}
              </ul>
            )}
          </section>
        )}
        <section className="gp-card">
          <h3>{tr("ليش لعبتي تقطّع؟", "Why does my game stutter?")}</h3>
          <p className="gp-muted">{tr("يفحص جهازك الحين (الذاكرة، البرامج الشغالة، الطاقة) ويقول لك وش يأثر على اللعبة.", "Checks your PC now (memory, running apps, power) and tells you what affects the game.")}</p>
          <button className="btn wide gp-diag" onClick={() => runDiagnosis(selected)}>
            {tr("افحص الحين", "Check now")}
          </button>
        </section>
      </div>
      <div className="gp-col">
        <section className="gp-card">
          <h3>{tr("الإعدادات المقترحة", "Suggested settings")}</h3>
          {preset && profile ? (
            <>
              <div className="profile-tabs" role="tablist">
                {preset.profiles.map((p) => (
                  <button
                    key={p.id}
                    role="tab"
                    aria-selected={p.id === profile.id}
                    className={p.id === profile.id ? "chip active" : "chip"}
                    onClick={() => setProfileId(p.id)}
                  >
                    {PROFILE_LABEL[p.id]}
                  </button>
                ))}
              </div>
              {profile.id === "tested" && profile.source && (
                <p className="source tested">
                  {tr("مختبرة من", "Tested by")} {profile.source.name} ({profile.source.date.slice(0, 4)}).{" "}
                  {profile.source.testedOn}.{" "}
                  <button className="link-btn accent" onClick={() => api.openLink(profile.source!.url)}>
                    {tr("افتح المصدر", "Open the source")}
                  </button>
                </p>
              )}
              {profile.fps && (
                <div className={`fps-box ${profile.confidence ?? "low"}`}>
                  <div className="fps-head">
                    <span>{tr("الفريمات المتوقعة", "Expected fps")}</span>
                    <strong dir="auto">{profile.fps}</strong>
                  </div>
                  <p className="fps-conf">
                    {profile.confidence && CONFIDENCE_LABEL[profile.confidence]}
                    {profile.builtFor && (
                      <>
                        {" · "}
                        <span dir="ltr">{profile.builtFor}</span>
                      </>
                    )}
                  </p>
                  {profile.basis && <p className="fps-basis">{profile.basis}</p>}
                </div>
              )}
              <ul className="presets">
                {profile.settings.map((s) => (
                  <li key={s.name}>
                    <div className="preset-row">
                      <span dir="ltr">{s.name}</span>
                      <strong dir="auto">{s.value}</strong>
                    </div>
                    {s.what && <p className="what">{s.what}</p>}
                    {s.why && <p>{s.why}</p>}
                    <div className="tags">
                      {s.impact && (
                        <span className={`impact ${s.impact}`}>{IMPACT_LABEL[s.impact]}</span>
                      )}
                      {s.menu && (
                        <span className="impact" dir="ltr">
                          {s.menu}
                        </span>
                      )}
                      {s.verify && (
                        <span
                          className="impact check"
                          title={tr("هالقيمة ما انجربت على اللعبة فعلياً. جربها وشف إذا تناسبك.", "This value hasn't been tested on the game. Try it and see if it suits you.")}
                        >
                          {tr("جرّبها", "Try it")}
                        </span>
                      )}
                    </div>
                  </li>
                ))}
              </ul>
              {/* يظهر دايماً، عشان المستخدم يعرف ليش ما فيه زر «طبّق» (ما فيه ملف، أو يحتاج قياس، أو ما يحتاج تغيير). */}
              {applyPlan && selected.installed && (
                <div className="apply-box">
                  <div className="fps-head">
                    <span>{tr("تطبيق تلقائي على ملف اللعبة", "Apply automatically to the game's file")}</span>
                    <small>
                      {applyMode === "performance" ? tr("وضع الأداء", "Performance mode") : tr("وضع الجودة", "Quality mode")}
                    </small>
                  </div>
                  {applyPlan.result && <p className="fps-conf">{applyPlan.result}</p>}
                  <p className="fps-basis">{applyPlan.note}</p>
                  {applyPlan.changes.length > 0 && (
                    <ul className="apply-changes">
                      {applyPlan.changes.map((c) => (
                        <li key={c.key}>
                          <span>{c.label}</span>
                          <span>
                            {c.fromName || c.from} {tr("←", "→")} <strong>{c.toName || c.to}</strong>
                          </span>
                        </li>
                      ))}
                    </ul>
                  )}
                  <div className="apply-actions">
                    {applyPlan.changes.length > 0 && (
                      <button className="btn primary" disabled={applyBusy} onClick={() => runApply(false)}>
                        {tr("طبّق", "Apply")}
                      </button>
                    )}
                    {applyPlan.backedUp && (
                      <button className="btn" disabled={applyBusy} onClick={() => runApply(true)}>
                        {tr("رجّع إعداداتي", "Restore my settings")}
                      </button>
                    )}
                  </div>
                  {applyPlan.changes.length === 0 && otherModeChanges > 0 && (
                    <button
                      type="button"
                      className="btn"
                      onClick={() => setProfileId(applyMode === "quality" ? "performance" : "quality")}
                    >
                      {applyMode === "quality"
                        ? tr("وضع الأداء فيه تغيير مقترح: اعرضه", "Performance mode has a suggestion: show it")
                        : tr("وضع الجودة فيه تغيير مقترح: اعرضه", "Quality mode has a suggestion: show it")}
                    </button>
                  )}
                  {applyMsg && <p className="apply-msg">{applyMsg}</p>}
                  <small className="apply-note">
                    {tr("قبل أول تغيير ناخذ نسخة من ملفك الأصلي، و«رجّع إعداداتي» يرجعه مثل ما كان. اقفل اللعبة قبل التطبيق.", "Before the first change we back up your original file, and Restore my settings puts it back exactly. Close the game before applying.")}
                  </small>
                </div>
              )}
              {preset.anchors.length > 0 && (
                <div className="anchors">
                  <small>{tr("القياسات اللي بنينا عليها:", "Measurements this is based on:")}</small>
                  <ul>
                    {preset.anchors.map((a) => (
                      <li key={a.text}>
                        {a.text}{" "}
                        {a.url && (
                          <button className="link-btn accent" onClick={() => api.openLink(a.url!)}>
                            {tr("المصدر", "Source")}
                          </button>
                        )}
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              {preset.configPath && (
                <div className="external-info">
                  <small>
                    {preset.configExists
                      ? tr("اللعبة تحفظ إعداداتها هنا:", "The game saves its settings here:")
                      : tr("اللعبة تحفظ إعداداتها هنا (الملف يتكوّن بعد أول تشغيل):", "The game saves its settings here (the file appears after the first launch):")}
                  </small>
                  <span dir="ltr">{preset.configPath}</span>
                </div>
              )}
            </>
          ) : (
            <p className="no-presets">{tr("ما أضفنا إعدادات لهاللعبة بعد.", "No settings for this game yet.")}</p>
          )}
        </section>
      </div>
    </div>
  );
}

/** «العبها والبرنامج يقيسها»، أو لو القياس مو مفعّل: وين تفعّله. */
function MeasureHint() {
  const [on, setOn] = useState<boolean | null>(null);
  useEffect(() => {
    api.measuringEnabled().then(setOn, () => setOn(false));
  }, []);
  if (on === null) return null;
  return (
    <p className="gp-muted">
      {on
        ? tr("العبها والبرنامج يقيسها لحاله في الخلفية.", "Play it and the launcher measures it by itself in the background.")
        : tr("القياس مو مفعّل. تفعّله من الإعدادات ← القياس.", "Measuring is off. Turn it on in Settings → Measuring.")}
    </p>
  );
}
