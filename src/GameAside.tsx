// العمود الجانبي في صفحة اللعبة: الحساب الافتراضي، وقتك، مدة اللعبة، ملفات الحفظ، ومعلومات.

import { useState } from "react";
import * as api from "./api";
import { lang, tr } from "./i18n";
import { hours, playedText } from "./appHelpers";
import { PLATFORM_LABEL, type AccountChoice, type Game, type SaveInfo, type SessionSettings } from "./types";

interface Props {
  selected: Game;
  gameChoices: AccountChoice[];
  gameDefault: number | null;
  setGameDefault: (v: number | null) => void;
  setNotice: (text: string | null) => void;
  played: Record<string, number>;
  selectedLast: string | null;
  editHours: string | null;
  setEditHours: (v: string | null) => void;
  saveDuration: (game: Game, story: number | null) => void;
  saves: SaveInfo | null | "loading";
  savesBusy: boolean;
  setSavesBusy: (v: boolean) => void;
  loadSaves: (id: string) => void;
  sessionSettings: SessionSettings;
  remove: (game: Game) => void;
  rename: (game: Game, name: string) => void;
}

export default function GameAside({ selected, gameChoices, gameDefault, setGameDefault, setNotice, played, selectedLast, editHours, setEditHours, saveDuration, saves, savesBusy, setSavesBusy, loadSaves, sessionSettings, remove, rename }: Props) {
  // «غيّر الاسم»: لو الاسم طلع غلط، تكتب الصح (والغلاف والمدة ينجابون من جديد)
  const [naming, setNaming] = useState<string | null>(null);
  return (
    <>
      {gameChoices.length > 1 && (
        <section className="gp-card">
          <h3>{tr("الحساب الافتراضي", "Default account")}</h3>
          <p className="gp-muted">{tr("اللعبة في أكثر من حساب. اختر وش يشتغل عليه «العب».", "This game is on more than one account. Choose what \"Play\" uses.")}</p>
          <select
            className="text-input"
            value={gameDefault ?? ""}
            onChange={(e) => {
              const v = e.target.value ? Number(e.target.value) : null;
              setGameDefault(v);
              api.setDefaultAccount(selected.id, v).catch((err) => setNotice(String(err)));
            }}
          >
            <option value="">{tr("اسألني كل مرة", "Ask me every time")}</option>
            {gameChoices.map((c) => (
              <option key={c.account} value={c.account}>
                {c.name}
                {c.minutes > 0 ? ` · ${playedText(c.minutes)}` : ""}
              </option>
            ))}
          </select>
        </section>
      )}
      <section className="gp-card">
        <h3>{tr("وقتك", "Your time")}</h3>
        <div className="gp-big-number">
          {(played[selected.id] ?? 0) > 0 ? playedText(played[selected.id]) : tr("ما لعبتها بعد", "Not played yet")}
        </div>
        {(played[selected.id] ?? 0) > 0 && (
          <p className="gp-muted">
            {selected.platform === "steam" ? tr("من Steam، كل حساباتك", "From Steam, all your accounts") : tr("من يوم ما البرنامج صار يحسب", "Since the launcher started counting")}
          </p>
        )}
        {selectedLast && (
          <div className="gp-line">
            <span>{tr("آخر مرة", "Last played")}</span>
            <strong>{selectedLast}</strong>
          </div>
        )}
      </section>
      <section className="gp-card">
        <h3>
          {tr("مدة اللعبة", "How long to beat")}
          <small>HowLongToBeat</small>
        </h3>
        {selected.timeToBeat.endless ? (
          <p className="gp-muted">{tr("لعبة أونلاين أو بدون نهاية، فما لها مدة تخلص فيها.", "Online or endless game, so there's no length to finish.")}</p>
        ) : (
          <div className="gp-stat-row">
            <div className="gp-stat">
              <span>{tr("القصة", "Story")}</span>
              <strong>{hours(selected.timeToBeat.story)}</strong>
            </div>
            <div className="gp-stat">
              <span>{tr("مع الجانبي", "+ Extras")}</span>
              <strong>{hours(selected.timeToBeat.extras)}</strong>
            </div>
            <div className="gp-stat">
              <span>{tr("كل شي", "Everything")}</span>
              <strong>{hours(selected.timeToBeat.complete)}</strong>
            </div>
          </div>
        )}
        {editHours === null ? (
          <button className="gp-text-btn" onClick={() => setEditHours("")}>
            {tr("المدة غلط أو ناقصة؟ اكتبها بيدك", "Length wrong or missing? Enter it yourself")}
          </button>
        ) : (
          <form
            className="hours-form"
            onSubmit={(e) => {
              e.preventDefault();
              const value = Number(editHours);
              if (value > 0) saveDuration(selected, value);
              else setNotice(tr("اكتب عدد ساعات أكبر من صفر", "Enter a number of hours above zero"));
            }}
          >
            <label htmlFor="story-hours">{tr("مدة القصة بالساعات", "Story length in hours")}</label>
            <div>
              <input
                id="story-hours"
                type="number"
                min="0.5"
                step="0.5"
                autoFocus
                value={editHours}
                onChange={(e) => setEditHours(e.target.value)}
              />
              <button type="submit" className="btn primary">
                {tr("احفظ", "Save")}
              </button>
              <button type="button" className="btn" onClick={() => saveDuration(selected, null)}>
                {tr("رجّعها تلقائي", "Back to automatic")}
              </button>
            </div>
          </form>
        )}
      </section>
      {selected.installed && (
        <section className="gp-card">
          <h3>{tr("ملفات الحفظ", "Save files")}</h3>
          {saves === "loading" ? (
            <p className="gp-muted">{tr("أدور وين تحفظ اللعبة…", "Looking for where the game saves…")}</p>
          ) : saves && saves.locations.length > 0 ? (
            <>
              <div className="gp-line">
                <span>{tr("آخر نسخة", "Last backup")}</span>
                <strong>
                  {saves.backups[0]
                    ? new Date(saves.backups[0].when * 1000).toLocaleString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })
                    : tr("ما فيه للحين", "None yet")}
                </strong>
              </div>
              <div className="gp-line">
                <span>{tr("النسخ المحفوظة", "Backups kept")}</span>
                <strong>
                  <bdi>{saves.backups.length} / 3</bdi>
                  {saves.backups[0] && (
                    <>
                      {" · "}
                      <bdi>{(saves.backups[0].bytes / 1048576).toFixed(1)} MB</bdi>
                    </>
                  )}
                </strong>
              </div>
              <div className="gp-save-actions">
                <button
                  type="button"
                  className="btn"
                  disabled={savesBusy || !api.inApp}
                  onClick={() => {
                    setSavesBusy(true);
                    api
                      .backupSaves(selected.id)
                      .then(
                        () => {
                          setNotice(tr("انأخذت نسخة من ملفات الحفظ.", "Your save files are backed up."));
                          loadSaves(selected.id);
                        },
                        (e) => setNotice(String(e)),
                      )
                      .finally(() => setSavesBusy(false));
                  }}
                >
                  {savesBusy ? tr("أنسخ…", "Copying…") : tr("انسخ الحين", "Back up now")}
                </button>
                {saves.folder && (
                  <button type="button" className="btn" onClick={() => api.openSaveBackups(selected.id).catch((e) => setNotice(String(e)))}>
                    {tr("افتح مجلد النسخ", "Open backups folder")}
                  </button>
                )}
              </div>
              <p className="gp-muted gp-small">
                {sessionSettings.backupSaves
                  ? tr("تنأخذ نسخة لحالها بعد كل جلسة لعب لو تغيّر شي، ونبقي آخر 3.", "A copy is taken by itself after each session if anything changed; the last 3 are kept.")
                  : tr("النسخ بعد كل جلسة مقفل من الإعدادات.", "Backups after each session are off in Settings.")}
              </p>
            </>
          ) : (
            <p className="gp-muted">
              {tr(
                "ما نعرف وين تحفظ هاللعبة على جهازك (ممكن تحفظ في Steam Cloud بس، أو في الريجستري).",
                "We don't know where this game saves on your PC (it may use Steam Cloud only, or the registry).",
              )}
            </p>
          )}
        </section>
      )}
      <section className="gp-card">
        <h3>{tr("معلومات", "Info")}</h3>
        <div className="gp-line">
          <span>{tr("المتجر", "Store")}</span>
          <strong>
            {[selected.platform, ...selected.alternatives.map((a) => a.platform)].map((p) => PLATFORM_LABEL[p]).join(tr(" و ", ", "))}
          </strong>
        </div>
        <div className="gp-line">
          <span>{tr("الحالة", "Status")}</span>
          <strong>{selected.installed ? tr("مثبّتة", "Installed") : tr("غير مثبّتة", "Not installed")}</strong>
        </div>
        {selected.ownership && (
          <div className="gp-line">
            <span>{tr("الملكية", "Ownership")}</span>
            <strong>
              {selected.ownership === "mine"
                ? `${tr("لك", "Yours")}${selected.owner ? ` (${selected.owner})` : ""}`
                : selected.ownership === "family"
                  ? tr("من العائلة", "From family")
                  : tr("يا من العائلة يا مسترجعة", "Family or refunded")}
            </strong>
          </div>
        )}
        {selected.installPath && (
          <div className="gp-line">
            <span>{tr("المكان", "Location")}</span>
            <strong dir="ltr" className="gp-path">
              {selected.installPath}
            </strong>
          </div>
        )}
        {selected.platform === "external" && !selected.installed && (
          <p className="gp-muted">{tr("ملف اللعبة مو موجود في مكانه. إذا نقلتها، شيلها وأضفها من جديد.", "The game's file isn't where it was. If you moved it, remove it and add it again.")}</p>
        )}
        {naming === null ? (
          <button className="gp-text-btn" onClick={() => setNaming(selected.name)}>
            {tr("الاسم غلط؟ غيّره", "Wrong name? Rename it")}
          </button>
        ) : (
          <form
            className="gp-rename"
            onSubmit={(e) => {
              e.preventDefault();
              const name = naming.trim();
              if (name && name !== selected.name) rename(selected, name);
              setNaming(null);
            }}
          >
            <input
              autoFocus
              value={naming}
              onChange={(e) => setNaming(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  e.preventDefault();
                  e.stopPropagation();
                  setNaming(null);
                }
              }}
              aria-label={tr("اسم اللعبة", "Game name")}
              dir="auto"
            />
            <button type="submit" className="btn small">
              {tr("احفظ", "Save")}
            </button>
            <button type="button" className="gp-text-btn" onClick={() => setNaming(null)}>
              {tr("إلغاء", "Cancel")}
            </button>
          </form>
        )}
        <button className="gp-text-btn danger" onClick={() => remove(selected)}>
          {tr("مو لعبة؟ شيلها من القائمة (ملفاتها ما تنحذف)", "Not a game? Remove it from the list (files stay)")}
        </button>
      </section>
    </>
  );
}
