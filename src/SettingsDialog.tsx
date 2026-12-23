// نافذة الإعدادات الجديدة (7 تبويبات مرتّبة، هيدر ثابت، بحث فوري، ومعاينة مصغّرة للثيمات).

import { useEffect, useMemo, useRef, useState, type Dispatch, type SetStateAction } from "react";
import Icon from "./Icon";
import * as api from "./api";
import { glyphPreference, setGlyphPreference } from "./gamepad";
import { ACCENTS, SETTINGS_TABS, THEMES, TOOL_NAMES, appIconFor, type AccentId, type SettingsTab, type ToolId } from "./appShared";
import { lang, tr } from "./i18n";
import { availableRankGames, badgeRankFor, formatRankTooltip, rankGameLabel } from "./ranks";
import { Cup } from "./TrophyOverlay";
import type { AccountBadge, AppChoice, DiskSpace, Leftover, ProfileId, SessionSettings, SteamAccount, WishState } from "./types";

export interface SettingsDialogProps {
  accent: AccentId;
  accounts: SteamAccount[];
  allSwitcher: boolean;
  apps: AppChoice[] | null;
  autoApply: { enabled: boolean; mode: "quality" | "performance" };
  autostart: boolean;
  badgeBusy: number | null;
  badges: AccountBadge[];
  canMeasure: boolean | "pending" | null;
  closeAppsText: string;
  disks: DiskSpace[];
  hasKeys: boolean | null;
  keyBusy: boolean;
  keyCount: number;
  keyInput: string;
  keys: { id: string; secret: string };
  leftovers: Leftover[] | null;
  measureOnce: boolean;
  moveTool: (id: ToolId, dir: number) => void;
  rankGame: string;
  removeKeys: () => Promise<void>;
  saveKeys: () => Promise<void>;
  saveSteamKey: () => Promise<void>;
  savingKeys: boolean;
  sessionSettings: SessionSettings;
  setAccent: (id: AccentId) => void;
  setAccounts: Dispatch<SetStateAction<SteamAccount[]>>;
  setAllSwitcher: Dispatch<SetStateAction<boolean>>;
  setApps: Dispatch<SetStateAction<AppChoice[] | null>>;
  setAutoApplyState: Dispatch<SetStateAction<{ enabled: boolean; mode: "quality" | "performance" }>>;
  setAutostartState: Dispatch<SetStateAction<boolean>>;
  setBadgeBusy: Dispatch<SetStateAction<number | null>>;
  setBadges: Dispatch<SetStateAction<AccountBadge[]>>;
  setCanMeasure: Dispatch<SetStateAction<boolean | "pending" | null>>;
  setCloseAppsText: Dispatch<SetStateAction<string>>;
  setKeyCount: Dispatch<SetStateAction<number>>;
  setKeyInput: Dispatch<SetStateAction<string>>;
  setKeys: Dispatch<SetStateAction<{ id: string; secret: string }>>;
  setLeftovers: Dispatch<SetStateAction<Leftover[] | null>>;
  setMeasureOnce: Dispatch<SetStateAction<boolean>>;
  setNotice: Dispatch<SetStateAction<string | null>>;
  setProfileId: Dispatch<SetStateAction<ProfileId | null>>;
  setRankGame: (game: string) => void;
  setSettingsTab: Dispatch<SetStateAction<SettingsTab>>;
  setShowRanks: (on: boolean) => void;
  setShowSettings: Dispatch<SetStateAction<boolean>>;
  setTheme: (id: string) => void;
  setToolbar: Dispatch<SetStateAction<{ order: ToolId[]; hidden: ToolId[] }>>;
  setWish: Dispatch<SetStateAction<WishState | null>>;
  settingsTab: SettingsTab;
  showRanks: boolean;
  startAdd: () => void;
  switchLang: (next: "ar" | "en") => void;
  theme: string;
  toggleApp: (exe: string) => void;
  toolbar: { order: ToolId[]; hidden: ToolId[] };
  updateSession: (next: SessionSettings) => void;
  wish: WishState | null;
}

export default function SettingsDialog(props: SettingsDialogProps) {
  const {
    accent,
    accounts,
    allSwitcher,
    apps,
    autoApply,
    autostart,
    badgeBusy,
    badges,
    canMeasure,
    closeAppsText,
    disks,
    hasKeys,
    keyBusy,
    keyCount,
    keyInput,
    leftovers,
    measureOnce,
    moveTool,
    rankGame,
    removeKeys,
    saveKeys,
    saveSteamKey,
    sessionSettings,
    setAccent,
    setAccounts,
    setAllSwitcher,
    setApps,
    setAutoApplyState,
    setAutostartState,
    setBadgeBusy,
    setBadges,
    setCanMeasure,
    setCloseAppsText,
    setKeyCount,
    setKeyInput,
    setLeftovers,
    setMeasureOnce,
    setNotice,
    setProfileId,
    setRankGame,
    setSettingsTab,
    setShowRanks,
    setShowSettings,
    setTheme,
    setToolbar,
    setWish,
    settingsTab,
    showRanks,
    startAdd,
    switchLang,
    theme,
    toggleApp,
    toolbar,
    updateSession,
    wish,
  } = props;

  // بحث فوري في التبويبات والكلمات المفتاحية (مثل التصور المعتمد)
  const [search, setSearch] = useState("");
  // سحب وإفلات أزرار الشريط العلوي (Pointer Events عشان يشتغل بسلاسة في Tauri WebView2 بدون تعارض مع file-drop)
  const toolListRef = useRef<HTMLDivElement>(null);
  const dragRef = useRef<{ id: ToolId; anchorY: number } | null>(null);
  const orderRef = useRef<ToolId[]>(toolbar.order);
  orderRef.current = toolbar.order;
  const [dragState, setDragState] = useState<{ id: ToolId; offsetY: number } | null>(null);

  // MESH Ranks is optional in the installer: without it, its button is hidden
  const [hasRanks, setHasRanks] = useState(false);
  useEffect(() => {
    api.hasMeshRanks().then(setHasRanks).catch(() => {});
  }, []);

  useEffect(() => {
    if (!dragState) return;
    const prevSelect = document.body.style.userSelect;
    document.body.style.userSelect = "none";

    const onMove = (e: PointerEvent) => {
      const drag = dragRef.current;
      const listEl = toolListRef.current;
      if (!drag || !listEl) return;
      const order = orderRef.current;
      const curIdx = order.indexOf(drag.id);
      if (curIdx === -1) return;

      const children = Array.from(listEl.children) as HTMLElement[];
      if (curIdx > 0 && children[curIdx - 1]) {
        const prevRect = children[curIdx - 1].getBoundingClientRect();
        if (e.clientY < prevRect.top + prevRect.height / 2) {
          drag.anchorY -= prevRect.height;
          setToolbar((t) => {
            const next = [...t.order];
            const i = next.indexOf(drag.id);
            if (i <= 0) return t;
            [next[i - 1], next[i]] = [next[i], next[i - 1]];
            return { ...t, order: next };
          });
        }
      } else if (curIdx < children.length - 1 && children[curIdx + 1]) {
        const nextRect = children[curIdx + 1].getBoundingClientRect();
        if (e.clientY > nextRect.top + nextRect.height / 2) {
          drag.anchorY += nextRect.height;
          setToolbar((t) => {
            const next = [...t.order];
            const i = next.indexOf(drag.id);
            if (i === -1 || i >= next.length - 1) return t;
            [next[i], next[i + 1]] = [next[i + 1], next[i]];
            return { ...t, order: next };
          });
        }
      }
      setDragState({ id: drag.id, offsetY: e.clientY - drag.anchorY });
    };

    const onEnd = () => {
      dragRef.current = null;
      setDragState(null);
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onEnd);
    window.addEventListener("pointercancel", onEnd);
    return () => {
      document.body.style.userSelect = prevSelect;
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onEnd);
      window.removeEventListener("pointercancel", onEnd);
    };
  }, [Boolean(dragState), setToolbar]);
  const filteredTabs = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return SETTINGS_TABS;
    return SETTINGS_TABS.filter((t) => t.label.toLowerCase().includes(q) || t.desc.toLowerCase().includes(q) || t.kw.toLowerCase().includes(q));
  }, [search]);

  useEffect(() => {
    if (filteredTabs.length > 0 && !filteredTabs.some((t) => t.id === settingsTab)) {
      setSettingsTab(filteredTabs[0].id);
    }
  }, [filteredTabs, settingsTab, setSettingsTab]);

  // Discord: فيه رقم تطبيق؟
  const [discordOk, setDiscordOk] = useState<boolean | null>(null);
  useEffect(() => {
    if (!api.inApp) return;
    api.discordReady().then(setDiscordOk, () => setDiscordOk(false));
    const offDiscord = api.onDiscordReady(() => setDiscordOk(true));
    const offSteam = api.onSteamWebLogin(() => {
      api.wishlistState().then(setWish, () => {});
    });
    return () => {
      offDiscord();
      offSteam();
    };
  }, [setWish]);

  // Esc (وزر B في يد التحكم) يمسح البحث أول، وإلا يقفل الإعدادات
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      e.preventDefault();
      if (search) setSearch("");
      else setShowSettings(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [search, setShowSettings]);

  const currentTab = SETTINGS_TABS.find((t) => t.id === settingsTab) ?? SETTINGS_TABS[0];
  const activeAccent = ACCENTS.find((a) => a.id === accent) ?? ACCENTS[3];
  const navGroups: { title: string; ids: SettingsTab[] }[] = [
    { title: tr("المظهر والتجربة", "Personalize"), ids: ["appearance", "playing"] },
    { title: tr("الألعاب والأداء", "Gaming & Performance"), ids: ["trophies", "measure"] },
    { title: tr("الحسابات والنظام", "Accounts & System"), ids: ["accounts", "storage", "security"] },
  ];

  return (
    <div className="overlay settings-overlay" onClick={() => setShowSettings(false)}>
      <div className="dialog settings" onClick={(e) => e.stopPropagation()}>
        <nav className="settings-nav" aria-label={tr("أقسام الإعدادات", "Settings sections")}>
          <div className="settings-brand">
            <img className="settings-brand-icon" src={appIconFor(theme, accent)} alt="" />
            <div className="settings-brand-text">
              <h2>{tr("الإعدادات", "Settings")}</h2>
              <small>M Launcher</small>
            </div>
          </div>
          <div className="settings-search-wrap">
            <Icon name="search" className="settings-search-ic" />
            <input
              type="search"
              className="settings-search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={tr("ابحث: ثيم، epic، كاش…", "Search: theme, epic, cache…")}
              aria-label={tr("ابحث في الإعدادات", "Search settings")}
            />
            {search && (
              <button
                type="button"
                className="settings-search-clear"
                aria-label={tr("مسح البحث", "Clear search")}
                onClick={() => setSearch("")}
              >
                ×
              </button>
            )}
          </div>
          <div className="settings-tabs-list">
            {filteredTabs.length > 0 ? (
              search.trim() ? (
                filteredTabs.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className={settingsTab === t.id ? "settings-tab active" : "settings-tab"}
                    onClick={() => setSettingsTab(t.id)}
                  >
                    <span className="settings-tab-icon" aria-hidden="true">
                      <Icon name={t.icon} />
                    </span>
                    <span className="settings-tab-label">{t.label}</span>
                  </button>
                ))
              ) : (
                navGroups.map((group) => {
                  const tabs = group.ids
                    .map((id) => filteredTabs.find((t) => t.id === id))
                    .filter((t): t is (typeof SETTINGS_TABS)[number] => Boolean(t));
                  if (tabs.length === 0) return null;
                  return (
                    <div key={group.title} className="settings-nav-group">
                      <span className="settings-nav-label">{group.title}</span>
                      {tabs.map((t) => (
                        <button
                          key={t.id}
                          type="button"
                          className={settingsTab === t.id ? "settings-tab active" : "settings-tab"}
                          onClick={() => setSettingsTab(t.id)}
                        >
                          <span className="settings-tab-icon" aria-hidden="true">
                            <Icon name={t.icon} />
                          </span>
                          <span className="settings-tab-label">{t.label}</span>
                        </button>
                      ))}
                    </div>
                  );
                })
              )
            ) : (
              <small className="settings-hint" style={{ padding: "8px 10px" }}>
                {tr("ما فيه قسم يطابق بحثك", "No matching section")}
              </small>
            )}
          </div>
        </nav>

        <div className="settings-main">
          <header className="settings-head">
            <div className="settings-head-info">
              <span className="settings-head-badge" aria-hidden="true">
                <Icon name={currentTab.icon} className="settings-head-icon" />
              </span>
              <div>
                <h2>{currentTab.label}</h2>
                <p>{currentTab.desc}</p>
              </div>
            </div>
            <div className="settings-head-actions">
              <kbd className="settings-esc-kbd">ESC</kbd>
              <button type="button" className="settings-close" aria-label={tr("إغلاق", "Close")} onClick={() => setShowSettings(false)}>
                ×
              </button>
            </div>
          </header>

          <div className="settings-body">
            {settingsTab === "appearance" && (
              <>
                <section className="settings-section">
                  <h3>{tr("اللغة", "Language")}</h3>
                  <div className="lang-cards">
                    <button
                      type="button"
                      className={lang === "ar" ? "lang-card active" : "lang-card"}
                      onClick={() => switchLang("ar")}
                      dir="rtl"
                    >
                      <span className="lang-glyph">ع</span>
                      <span>
                        <strong>العربية</strong>
                        <small>الواجهة من اليمين لليسار</small>
                      </span>
                    </button>
                    <button
                      type="button"
                      className={lang === "en" ? "lang-card active" : "lang-card"}
                      onClick={() => switchLang("en")}
                      dir="ltr"
                    >
                      <span className="lang-glyph">Aa</span>
                      <span>
                        <strong>English</strong>
                        <small>Left-to-right interface</small>
                      </span>
                    </button>
                  </div>
                </section>

                <section className="settings-section">
                  <h3>{tr("الثيم والألوان", "Theme & colors")}</h3>
                  <div className="theme-row">
                    {THEMES.map((t) => {
                      const c1 = t.id === "default" ? activeAccent.color : t.preview[1];
                      const c2 = t.id === "default" ? activeAccent.color2 : t.preview[2];
                      return (
                        <button
                          key={t.id}
                          type="button"
                          className={theme === t.id ? "theme-card on" : "theme-card"}
                          onClick={() => setTheme(t.id)}
                        >
                          <span className="theme-mini" style={{ background: t.preview[0] }}>
                            <span className="theme-mini-bar">
                              <span className="theme-mini-pill" style={{ background: c1 }} />
                              <span className="theme-mini-dot" style={{ background: c2 }} />
                            </span>
                            <span className="theme-mini-cards">
                              <i style={{ background: `linear-gradient(135deg, ${c1}66, ${c2}44)` }} />
                              <i />
                              <i />
                            </span>
                          </span>
                          <strong>{t.name}</strong>
                          <small>{t.note}</small>
                        </button>
                      );
                    })}
                  </div>
                  {theme === "default" && (
                    <div className="accent-picker-row">
                      <small className="settings-hint">{tr("لون التمييز لثيم M Launcher:", "Accent color for M Launcher:")}</small>
                      <div className="accent-dots-row">
                        {ACCENTS.map((a) => (
                          <button
                            key={a.id}
                            type="button"
                            className={accent === a.id ? "accent-dot on" : "accent-dot"}
                            style={{ background: a.color }}
                            title={a.label}
                            aria-label={a.label}
                            onClick={() => setAccent(a.id)}
                          />
                        ))}
                      </div>
                    </div>
                  )}
                </section>

                <section className="settings-section">
                  <h3>{tr("أزرار الشريط فوق", "Top bar buttons")}</h3>
                  <div className={dragState ? "tool-list dragging" : "tool-list"} ref={toolListRef}>
                    {toolbar.order.map((id, i) => {
                      const on = !toolbar.hidden.includes(id);
                      const isDragging = dragState?.id === id;
                      return (
                        <div
                          key={id}
                          className={`tool-row${on ? "" : " off"}${isDragging ? " dragging" : ""}`}
                          style={isDragging ? { transform: `translateY(${dragState.offsetY}px)` } : undefined}
                          onPointerDown={(e) => {
                            if (e.button !== 0) return;
                            if ((e.target as HTMLElement).closest("button, input")) return;
                            e.preventDefault();
                            dragRef.current = { id, anchorY: e.clientY };
                            setDragState({ id, offsetY: 0 });
                          }}
                        >
                          <span className="tool-grip" aria-hidden="true" title={tr("اسحب لإعادة الترتيب", "Drag to reorder")}>
                            <svg viewBox="0 0 12 16" width="12" height="16">
                              <circle cx="3.5" cy="3.5" r="1.3" />
                              <circle cx="8.5" cy="3.5" r="1.3" />
                              <circle cx="3.5" cy="8" r="1.3" />
                              <circle cx="8.5" cy="8" r="1.3" />
                              <circle cx="3.5" cy="12.5" r="1.3" />
                              <circle cx="8.5" cy="12.5" r="1.3" />
                            </svg>
                          </span>
                          <span>{TOOL_NAMES[id]}</span>
                          <button type="button" className="btn icon small" disabled={i === 0} onClick={() => moveTool(id, -1)} aria-label={tr("لفوق", "Up")}>
                            ↑
                          </button>
                          <button type="button" className="btn icon small" disabled={i === toolbar.order.length - 1} onClick={() => moveTool(id, 1)} aria-label={tr("لتحت", "Down")}>
                            ↓
                          </button>
                          <input
                            type="checkbox"
                            className="switch"
                            checked={on}
                            onChange={(e) =>
                              setToolbar((t) => ({
                                ...t,
                                hidden: e.target.checked ? t.hidden.filter((h) => h !== id) : [...t.hidden, id],
                              }))
                            }
                            aria-label={TOOL_NAMES[id]}
                          />
                        </div>
                      );
                    })}
                  </div>
                  <p className="settings-hint">{tr("اسحب أي زر لإعادة ترتيبه. زر الإعدادات والثيم ثابتين.", "Drag any row to reorder. The settings and theme buttons always stay.")}</p>
                </section>

                <section className="settings-section">
                  <h3>{tr("إضافة لعبة يدوياً", "Add a game manually")}</h3>
                  <div className="setting-row">
                    <span>
                      <strong>{tr("أضف لعبة من جهازك", "Add a game from your PC")}</strong>
                      <small>{tr("البرنامج يلقط أغلب الألعاب لحاله، بس لو فاتته لعبة تقدر تختار ملف تشغيلها من هنا.", "The launcher detects most games automatically, but if one was missed you can pick its executable here.")}</small>
                    </span>
                    <button
                      type="button"
                      className="btn small"
                      onClick={() => {
                        setShowSettings(false);
                        startAdd();
                      }}
                    >
                      + {tr("أضف لعبة", "Add game")}
                    </button>
                  </div>
                </section>

                <section className="settings-section">
                  <h3>{tr("النظام والإشعارات", "System & notifications")}</h3>
                  <label className="setting-row">
                    <span>
                      <strong>{tr("التشغيل مع ويندوز", "Start with Windows")}</strong>
                      <small>
                        {tr(
                          "يفتح مخفي جنب الساعة، ويكتشف الألعاب ويقيسها لحاله. قفل النافذة يخفيها بس، والخروج الكامل من أيقونته هناك.",
                          "Opens hidden next to the clock and detects and measures games by itself. Closing the window only hides it; quit fully from its tray icon.",
                        )}
                      </small>
                    </span>
                    <input
                      type="checkbox"
                      className="switch"
                      checked={autostart}
                      disabled={!api.inApp}
                      onChange={(e) => {
                        const on = e.target.checked;
                        api.setAutostart(on).then(() => setAutostartState(on), (err) => setNotice(String(err)));
                      }}
                    />
                  </label>
                  <div className="setting-row">
                    <span>
                      <strong>{tr("إشعار «X جاهزة»", "\"X is ready\" notifications")}</strong>
                      <small>{tr("يطلع لما يخلص تنزيل أو تحديث لعبة، ويوديك لها بالضغط. لو ما طلع شيك إشعارات ويندوز.", "Shows when a download or update finishes and opens the game on click.")}</small>
                    </span>
                    <button type="button" className="btn small" disabled={!api.inApp} onClick={() => api.testNotification().catch((err) => setNotice(String(err)))}>
                      {tr("جرّب", "Test")}
                    </button>
                  </div>
                </section>

                <UpdateSection setNotice={setNotice} />
              </>
            )}

            {settingsTab === "playing" && (
              <>
                <PadGlyphs />
                <section className="settings-section">
                  <h3>{tr("قبل اللعبة وبعدها", "Before and after a game")}</h3>
                  <label className="setting-row">
                    <span>
                      <strong>{tr("نسخ ملفات الحفظ بعد كل جلسة", "Back up save files after each session")}</strong>
                      <small>{tr("لو تغيّر شي بس، ونبقي آخر 3 نسخ لكل لعبة.", "Only if something changed; the last 3 copies per game are kept.")}</small>
                    </span>
                    <input type="checkbox" className="switch" checked={sessionSettings.backupSaves} onChange={(e) => updateSession({ ...sessionSettings, backupSaves: e.target.checked })} />
                  </label>
                  <label className="setting-row">
                    <span>
                      <strong>{tr("ملخص بعد ما تخلص لعب", "Summary after you play")}</strong>
                      <small>{tr("بطاقة فخمة تعرض كم لعبت، الفريمات، الكؤوس اللي فتحتها بالجلسة، ونسخ الحفظ (للجلسات الأطول من 5 دقايق).", "Shows playtime, FPS, unlocked session trophies, and save backup status after sessions over 5 minutes.")}</small>
                    </span>
                    <input type="checkbox" className="switch" checked={sessionSettings.summary !== false} onChange={(e) => updateSession({ ...sessionSettings, summary: e.target.checked })} />
                  </label>
                  <div className="setting-row">
                    <span>
                      <strong>{tr("جرّب إشعار ملخص الجلسة", "Try the session summary notification")}</strong>
                      <small>{tr("إشعار ويندوز اللي يطلع لما تخلص لعب، بصورة لعبة حقيقية من مكتبتك وزر «العب».", "The Windows notification you get after playing, with a real game's picture from your library and a Play button.")}</small>
                    </span>
                    <button
                      type="button"
                      className="btn small"
                      disabled={!api.inApp}
                      onClick={() => {
                        setShowSettings(false);
                        api.testSessionSummary().catch((err) => setNotice(String(err)));
                      }}
                    >
                      {tr("جرّب الملخص", "Test summary")}
                    </button>
                  </div>
                  <label className="setting-row">
                    <span>
                      <strong>{tr("اختصار Ctrl+Alt+M", "Ctrl+Alt+M shortcut")}</strong>
                      <small>{tr("يفتح ويخفي النافذة من أي مكان في ويندوز. وزر يمين على أيقونة الساعة فيه آخر 5 ألعاب.", "Opens and hides the window from anywhere in Windows. Right-click the tray icon for your last 5 games.")}</small>
                    </span>
                    <input type="checkbox" className="switch" checked={sessionSettings.shortcut !== false} onChange={(e) => updateSession({ ...sessionSettings, shortcut: e.target.checked })} />
                  </label>
                  <label className="setting-row">
                    <span>
                      <strong>{tr("خطة طاقة «أداء عالي» وقت اللعب", "High performance power plan while playing")}</strong>
                      <small>{tr("ترجع خطتك الطبيعية لما تقفل اللعبة.", "Your plan comes back when you close the game.")}</small>
                    </span>
                    <input type="checkbox" className="switch" checked={sessionSettings.powerPlan} onChange={(e) => updateSession({ ...sessionSettings, powerPlan: e.target.checked })} />
                  </label>
                  <div className="setting-row column">
                    <span>
                      <strong>{tr("برامج تنقفل قبل اللعبة", "Apps to close before the game")}</strong>
                      <small>
                        {tr(
                          "أسماء ملفات التشغيل مفصولة بفاصلة (مثل brave.exe). تنقفل بهدوء مثل ما تضغط ×، وترجع تفتح بعد اللعبة.",
                          "Program file names separated by commas (like brave.exe). They close gently, like pressing ×, and reopen after the game.",
                        )}
                      </small>
                    </span>
                    {apps === null ? (
                      <button
                        type="button"
                        className="btn small"
                        onClick={() => {
                          setApps([]);
                          if (!api.inApp) {
                            setApps([
                              { name: "Brave", exe: "brave.exe", source: "running" },
                              { name: "Discord", exe: "discord.exe", source: "running" },
                              { name: "OBS Studio", exe: "obs64.exe", source: "desktop" },
                            ]);
                            return;
                          }
                          api.appChoices().then(setApps, () => setApps([]));
                        }}
                      >
                        {tr("اختر من برامج جهازك", "Pick from your PC's apps")}
                      </button>
                    ) : apps.length === 0 ? (
                      <p className="gp-muted">{tr("أدور البرامج…", "Looking for apps…")}</p>
                    ) : (
                      <div className="app-picker">
                        {apps.map((a) => {
                          const on = sessionSettings.closeApps.some((c) => c.toLowerCase() === a.exe);
                          return (
                            <label key={a.exe} className={on ? "app-pick on" : "app-pick"}>
                              <input type="checkbox" checked={on} onChange={() => toggleApp(a.exe)} />
                              <span dir="auto">{a.name}</span>
                              <small dir="ltr">{a.exe}</small>
                              <em>{a.source === "running" ? tr("مفتوح الحين", "Open now") : tr("سطح المكتب", "Desktop")}</em>
                            </label>
                          );
                        })}
                      </div>
                    )}
                    <input
                      type="text"
                      className="text-input"
                      dir="ltr"
                      placeholder="brave.exe, chrome.exe"
                      value={closeAppsText}
                      onChange={(e) => setCloseAppsText(e.target.value)}
                      onBlur={() =>
                        updateSession({
                          ...sessionSettings,
                          closeApps: closeAppsText
                            .split(",")
                            .map((a) => a.trim())
                            .filter(Boolean),
                        })
                      }
                    />
                  </div>
                </section>
              </>
            )}

            {settingsTab === "trophies" && <TrophiesTab setNotice={setNotice} />}

            {settingsTab === "accounts" && (() => {
              const rankGames = availableRankGames(badges);
              const effectiveRankGame = rankGame === "auto" || rankGames.includes(rankGame) ? rankGame : "auto";
              const activeBadge = badges.find((b) => b.active);
              const selectedLibsCount = allSwitcher ? accounts.length : accounts.filter((a) => a.selected).length;
              const triggerAddSteam = () => {
                if (!api.inApp) return;
                api.addSteamAccount().then(
                  () =>
                    setNotice(
                      tr(
                        "انفتحت شاشة دخول Steam — سجّل بالحساب الجديد مع تفعيل «تذكرني»، وبعدها اضغط «تحديث الحسابات».",
                        "Steam sign-in opened — sign in with \"Remember me\" checked, then click Refresh accounts.",
                      ),
                    ),
                  (err) => setNotice(String(err)),
                );
              };
              const refreshSteamLists = () => {
                if (!api.inApp) return;
                Promise.all([
                  api.steamBadges().then(setBadges, () => {}),
                  api.steamAccounts().then(setAccounts, () => {}),
                ]).then(() => setNotice(tr("تم تحديث قائمة حسابات ومكتبات Steam ✓", "Refreshed Steam accounts & libraries ✓")));
              };
              return (
              <div className="settings-acc-stack">
                <SettingsAccordion
                  title={tr("التبديل السريع لحسابات Steam (Account Switcher)", "Steam Account Switcher")}
                  subtitle={tr("تبديل فوري بين حساباتك وإضافة حسابات جديدة", "Instant switching & adding new accounts")}
                  badge={
                    activeBadge
                      ? tr(`${activeBadge.name} · ${badges.length} حساب`, `${activeBadge.name} · ${badges.length}`)
                      : tr(`${badges.length} حساب`, `${badges.length} accounts`)
                  }
                  badgeTone={activeBadge ? "ok" : "muted"}
                >
                  <div className="acc-toolbar">
                    <button type="button" className="btn small primary" disabled={!api.inApp} onClick={triggerAddSteam}>
                      {tr("+ إضافة حساب Steam جديد", "+ Add Steam account")}
                    </button>
                    <button type="button" className="btn small" disabled={!api.inApp} onClick={refreshSteamLists}>
                      {tr("↻ تحديث الحسابات", "↻ Refresh accounts")}
                    </button>
                    {hasRanks && (
                      <button
                        type="button"
                        className="btn small"
                        disabled={!api.inApp}
                        title={tr("يسجّل رانك كل حساب في Marvel Rivals (F9 داخل اللعبة) ويطلع جنب الحسابات هنا. باقي الألعاب تجريبية.", "Records each account's Marvel Rivals rank (F9 in game) and shows it next to the accounts here. Other games are experimental.")}
                        onClick={(ev) => {
                          const btn = ev.currentTarget;
                          api
                            .openMeshRanks()
                            .then((started) => {
                              if (started) return;
                              // already running: it lives in the tray (next to the clock)
                              const old = btn.textContent;
                              btn.textContent = tr("MESH Ranks شغال (في التراي)", "MESH Ranks is running (tray)");
                              window.setTimeout(() => (btn.textContent = old), 2500);
                            })
                            .catch((e) => api.logError("open-mesh-ranks", String(e)));
                        }}
                      >
                        {tr("🏆 افتح MESH Ranks", "🏆 Open MESH Ranks")}
                      </button>
                    )}
                  </div>
                  <p className="settings-hint">
                    {tr(
                      "الأخضر هو الداخل الحين. اضغط أي حساب للتبديل المباشر، أو «+ إضافة حساب Steam جديد» لفتح شاشة دخول Steam بدون نسيان حساباتك الحالية.",
                      "Green is signed in now. Click any account to switch, or + Add Steam account to sign in to a new one without losing saved accounts.",
                    )}
                  </p>
                  {hasRanks && (
                    <p className="settings-hint">
                      {tr(
                        "MESH Ranks مصمم ومجرّب على Marvel Rivals. باقي الألعاب تجريبية وما تجرّبت.",
                        "MESH Ranks is made for and tested on Marvel Rivals. Other games are experimental and untested.",
                      )}
                    </p>
                  )}
                  {rankGames.length > 0 && (
                    <>
                      <label className="setting-row">
                        <span>
                          <strong>{tr("عرض أيقونات الرانك جنب الحسابات", "Show rank icons next to accounts")}</strong>
                          <small>{tr("يعرض رانكات MESH Ranks جنب الحسابات. طفّه لو تبي قائمة بدون أيقونات.", "Shows MESH Ranks badges next to accounts.")}</small>
                        </span>
                        <input type="checkbox" className="switch" checked={showRanks} onChange={(e) => setShowRanks(e.target.checked)} />
                      </label>
                      {showRanks && rankGames.length > 1 && (
                        <label className="setting-row">
                          <span>
                            <strong>{tr("لعبة الرانك المعروضة", "Rank game shown")}</strong>
                            <small>{tr("اختر اللعبة اللي يطلع رانكها، أو خلّها تلقائي تتبع MESH Ranks.", "Pick which game's rank appears, or keep Auto.")}</small>
                          </span>
                          <select className="nh-acc-select" value={effectiveRankGame} onChange={(e) => setRankGame(e.target.value)}>
                            <option value="auto">{tr("تلقائي (يتبع MESH Ranks)", "Auto (follow MESH Ranks)")}</option>
                            {rankGames.map((gid) => (
                              <option key={gid} value={gid}>
                                {rankGameLabel(gid)}
                              </option>
                            ))}
                          </select>
                        </label>
                      )}
                    </>
                  )}
                  {badges.length === 0 ? (
                    <p className="settings-hint">{tr("ما فيه حسابات Steam محفوظة بعد — اضغط «+ إضافة حساب Steam جديد».", "No saved Steam accounts yet — click + Add Steam account.")}</p>
                  ) : (
                    <div className="account-grid">
                      {badges.map((b) => {
                        const rankInfo = showRanks ? badgeRankFor(b, effectiveRankGame) : null;
                        const rankIcon = api.localImage(rankInfo?.icon ?? null);
                        return (
                          <button
                            key={b.account}
                            type="button"
                            className={b.active ? "account-card active" : "account-card"}
                            disabled={badgeBusy !== null}
                            onClick={() => {
                              if (b.active || !api.inApp) return;
                              setBadgeBusy(b.account);
                              api
                                .switchAccount(b.account)
                                .then(
                                  () => {
                                    setNotice(tr(`جاري تشغيل Steam بحساب ${b.name}…`, `Starting Steam as ${b.name}…`));
                                    setBadges((prev) => prev.map((x) => ({ ...x, active: x.account === b.account })));
                                    window.setTimeout(() => api.steamBadges().then(setBadges, () => {}), 4000);
                                    window.setTimeout(() => api.steamBadges().then(setBadges, () => {}), 10000);
                                  },
                                  (err) => setNotice(String(err)),
                                )
                                .finally(() => setBadgeBusy(null));
                            }}
                          >
                            {api.localImage(b.avatar) ? (
                              <img className="avatar" src={api.localImage(b.avatar)!} alt="" />
                            ) : (
                              <span className="avatar placeholder">{b.name.slice(0, 1).toUpperCase()}</span>
                            )}
                            <span className="account-card-text">
                              <strong dir="ltr">{b.name}</strong>
                              <small>
                                {badgeBusy === b.account ? tr("أبدّل…", "Switching…") : b.active ? tr("داخل ✓", "Signed in ✓") : tr("اضغط للتبديل", "Click to switch")}
                              </small>
                            </span>
                            {rankIcon && rankInfo && (
                              <img className="nh-acc-rank" src={rankIcon} alt={rankInfo.rank} title={formatRankTooltip(rankInfo)} />
                            )}
                          </button>
                        );
                      })}
                    </div>
                  )}
                </SettingsAccordion>

                <SettingsAccordion
                  title={tr("مكتبات Steam (Steam Libraries)", "Steam Libraries")}
                  subtitle={tr("الحسابات اللي تظهر ألعابها في مكتبتك حتى لو مو مثبّتة", "Choose which Steam accounts appear in your library")}
                  badge={tr(`${selectedLibsCount} من ${accounts.length} مفعّلة`, `${selectedLibsCount}/${accounts.length} active`)}
                  badgeTone={selectedLibsCount > 0 ? "accent" : "muted"}
                >
                  <div className="acc-toolbar">
                    <button type="button" className="btn small primary" disabled={!api.inApp} onClick={triggerAddSteam}>
                      {tr("+ إضافة حساب Steam للمكتبة", "+ Add Steam account")}
                    </button>
                    <button type="button" className="btn small" disabled={!api.inApp} onClick={refreshSteamLists}>
                      {tr("↻ تحديث المكتبات", "↻ Refresh libraries")}
                    </button>
                  </div>
                  {accounts.some((a) => a.nickname !== null) && (
                    <label className="setting-row">
                      <span>
                        <strong>{tr("كل حسابات MESH Account Switcher", "All MESH Account Switcher accounts")}</strong>
                        <small>{tr("وأي حساب تضيفه للسويتشر بعدين ينضاف لحاله.", "Any account you add later is included automatically.")}</small>
                      </span>
                      <input
                        type="checkbox"
                        className="switch"
                        checked={allSwitcher}
                        onChange={(e) => {
                          const on = e.target.checked;
                          setAllSwitcher(on);
                          const done = () => api.steamAccounts().then(setAccounts, () => {});
                          if (on) api.useSwitcherAccounts().then(done, (err) => setNotice(String(err)));
                          else api.setSteamAccounts([]).then(done, (err) => setNotice(String(err)));
                        }}
                      />
                    </label>
                  )}
                  <div className="account-list">
                    {accounts.map((a) => (
                      <label key={a.id} className={allSwitcher ? "account-row locked" : "account-row"}>
                        {api.localImage(a.avatar) ? (
                          <img className="avatar small" src={api.localImage(a.avatar)!} alt="" />
                        ) : (
                          <span className="avatar small placeholder">{(a.nickname ?? a.name).slice(0, 1).toUpperCase()}</span>
                        )}
                        <span className="account-row-text">
                          <strong>
                            <bdi>{a.nickname ?? a.name}</bdi>
                          </strong>
                          <small>
                            {a.nickname && a.nickname !== a.name && (
                              <>
                                <bdi>{a.name}</bdi> ·{" "}
                              </>
                            )}
                            {tr(`${a.games} لعبة`, `${a.games} games`)}
                            {a.verified === true && <b className="ok-tag"> · {tr("مؤكد", "Verified")}</b>}
                          </small>
                        </span>
                        <input
                          type="checkbox"
                          className="switch"
                          checked={allSwitcher || a.selected}
                          disabled={allSwitcher}
                          onChange={(e) => {
                            const next = accounts.map((x) => (x.id === a.id ? { ...x, selected: e.target.checked } : x));
                            setAccounts(next);
                            api
                              .setSteamAccounts(next.filter((x) => x.selected).map((x) => x.id))
                              .catch((err) => setNotice(String(err)));
                          }}
                        />
                      </label>
                    ))}
                  </div>
                </SettingsAccordion>

                <EpicAccountSection setNotice={setNotice} />

                <SettingsAccordion
                  title={tr("حسابات Steam لقائمة الرغبات", "Steam accounts for wishlists")}
                  subtitle={tr("لمزامنة قوائم الرغبات الخاصة وحذف الألعاب من Steam", "Sync private wishlists & remove items on Steam")}
                  badge={
                    (wish?.signedIn ?? []).length > 0
                      ? tr(`${(wish?.signedIn ?? []).length} متصل ✓`, `${(wish?.signedIn ?? []).length} signed in ✓`)
                      : tr("غير مربوط", "Not linked")
                  }
                  badgeTone={(wish?.signedIn ?? []).length > 0 ? "ok" : "muted"}
                >
                  {(wish?.signedIn ?? []).length === 0 ? (
                    <p className="settings-hint">{tr("ما فيه حسابات داخلة لقائمة الرغبات.", "No accounts signed in for wishlists.")}</p>
                  ) : (
                    <div className="security-list">
                      {(wish?.signedIn ?? []).map((l) => (
                        <div key={l.account} className="setting-row">
                          <span>
                            <strong dir="ltr">{l.name}</strong>
                            <small>{l.expired ? tr("الدخول انتهى. ادخله من جديد.", "Signed out by Steam. Sign in again.") : tr("داخل ✓", "Signed in ✓")}</small>
                          </span>
                          <button
                            type="button"
                            className="btn small"
                            onClick={() =>
                              api
                                .steamWebLogout(l.account)
                                .then(() => api.wishlistState())
                                .then(setWish, (err) => setNotice(String(err)))
                            }
                          >
                            {tr("طلّعه", "Sign out")}
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                  {wish && badges.length > 1 && (
                    <label className="setting-row">
                      <span>
                        <strong>{tr("صفحات Steam تنفتح على", "Open Steam pages on")}</strong>
                        <small>{tr("لما تضغط «افتحها في Steam» من قائمة الرغبات.", "When opening store pages from the wishlist.")}</small>
                      </span>
                      <select
                        className="text-input"
                        value={wish.settings.storeAccount ?? ""}
                        onChange={(e) => {
                          const settings = { ...wish.settings, storeAccount: e.target.value ? Number(e.target.value) : null };
                          setWish({ ...wish, settings });
                          if (api.inApp) api.setWishlistSettings(settings).catch((err) => setNotice(String(err)));
                        }}
                      >
                        <option value="">{tr("اسألني كل مرة", "Ask me every time")}</option>
                        {badges.map((b) => (
                          <option key={b.account} value={b.account}>
                            {b.name}
                          </option>
                        ))}
                      </select>
                    </label>
                  )}
                  <button
                    type="button"
                    className="btn small connections-add"
                    disabled={!api.inApp}
                    onClick={() => api.steamWebLogin().catch((err) => setNotice(String(err)))}
                  >
                    {tr("+ أضف حساب Steam للرغبات", "+ Add Steam wishlist account")}
                  </button>
                </SettingsAccordion>

                <SettingsAccordion
                  title="Discord"
                  subtitle={tr("عرض اللعبة الحالية وصورتها في حالتك بـ Discord", "Show your current game in Discord Rich Presence")}
                  badge={sessionSettings.discord !== false ? tr("مفعّل ✓", "Enabled ✓") : tr("متوقف", "Off")}
                  badgeTone={sessionSettings.discord !== false ? "ok" : "muted"}
                >
                  <label className="setting-row">
                    <span>
                      <strong>{tr("حالتك في Discord", "Your Discord status")}</strong>
                      <small>{tr("«يلعب Marvel Rivals · عن طريق M Launcher» مع صورة اللعبة ومدة اللعب.", "\"Playing Marvel Rivals · via M Launcher\" with artwork and playtime.")}</small>
                      {discordOk === false && (
                        <small>
                          <button
                            type="button"
                            className="btn small"
                            onClick={(e) => {
                              e.preventDefault();
                              api.discordSetup().catch((err) => setNotice(String(err)));
                            }}
                          >
                            {tr("جهّز Discord (مرة وحدة)", "Set up Discord (once)")}
                          </button>{" "}
                          {tr("تنفتح صفحة Discord نفسها: سجّل دخول ← New Application ← سمّه M Launcher.", "Discord's own page opens: sign in → New Application → name it M Launcher.")}
                        </small>
                      )}
                      {discordOk && <small className="ok-text">{tr("جاهز ✓", "Ready ✓")}</small>}
                    </span>
                    <input type="checkbox" className="switch" checked={sessionSettings.discord !== false} onChange={(e) => updateSession({ ...sessionSettings, discord: e.target.checked })} />
                  </label>
                </SettingsAccordion>

                <SettingsAccordion
                  title={tr("متقدم: مفاتيح API (Steam / IGDB)", "Advanced: API keys (Steam / IGDB)")}
                  subtitle={tr("اختياري — لتأكيد ملكية الألعاب وبقايا المسترجعة", "Optional — verify game ownership & refunded leftovers")}
                  badge={keyCount > 0 ? tr(`${keyCount} مفتاح`, `${keyCount} key(s)`) : tr("اختياري", "Optional")}
                  badgeTone={keyCount > 0 ? "accent" : "muted"}
                >
                  <p className="settings-hint">
                    {tr(
                      "مع مفتاح Steam Web API، يظهر بالضبط وش يملك كل حساب وتختفي الألعاب المسترجعة. ينحفظ في خزنة ويندوز.",
                      "With a Steam Web API key, refunded games disappear and ownership is verified. Stored in Windows Credential Manager.",
                    )}
                  </p>
                  <div className="key-row">
                    <input
                      type="password"
                      dir="ltr"
                      value={keyInput}
                      placeholder={tr("الصق مفتاح Steam Web API هنا", "Paste Steam Web API key here")}
                      onChange={(e) => setKeyInput(e.target.value)}
                    />
                    <button type="button" className="btn small primary" disabled={keyBusy || !keyInput.trim()} onClick={saveSteamKey}>
                      {keyBusy ? tr("أتأكد…", "Checking…") : tr("أضف", "Add")}
                    </button>
                  </div>
                  {keyCount > 0 && (
                    <div className="key-actions">
                      <small>{tr(`${keyCount} مفتاح محفوظ`, `${keyCount} key(s) saved`)}</small>
                      <button type="button" className="link-btn" onClick={() => api.clearSteamKeys().then(() => setKeyCount(0), (err) => setNotice(String(err)))}>
                        {tr("احذف المفاتيح", "Delete keys")}
                      </button>
                      <button type="button" className="btn small" onClick={() => api.steamLeftovers().then(setLeftovers, (err) => setNotice(String(err)))}>
                        {tr("بقايا الألعاب المسترجعة", "Refunded game leftovers")}
                      </button>
                    </div>
                  )}
                  {leftovers && leftovers.length === 0 && <small>{tr("ما فيه بقايا ألعاب مسترجعة.", "No refunded game leftovers.")}</small>}
                  {leftovers?.map((l) => (
                    <div key={l.appId} className="leftover">
                      <span dir="auto">{l.name}</span>
                      <small>{l.sizeGb > 0 ? `${l.sizeGb} GB` : ""}</small>
                      <button type="button" className="link-btn" onClick={() => api.uninstallSteamGame(l.appId).catch((err) => setNotice(String(err)))}>
                        {tr("احذفها من Steam", "Uninstall in Steam")}
                      </button>
                    </div>
                  ))}
                  {hasKeys && (
                    <form
                      className="setting-row"
                      style={{ marginTop: 10 }}
                      onSubmit={(e) => {
                        e.preventDefault();
                        saveKeys();
                      }}
                    >
                      <span>
                        <strong>{tr("مفتاح IGDB لمدد الألعاب", "IGDB game lengths key")}</strong>
                        <small>{tr("محفوظ في خزنة ويندوز والمدد تتحدث تلقائياً.", "Saved in Windows Credential Manager.")}</small>
                      </span>
                      <button type="button" className="btn small" onClick={removeKeys}>
                        {tr("احذف المفتاح", "Delete key")}
                      </button>
                    </form>
                  )}
                </SettingsAccordion>
              </div>
              );
            })()}

            {settingsTab === "storage" && <StorageTab disks={disks} setNotice={setNotice} />}

            {settingsTab === "measure" && (
              <>
                <MeasuringSwitch setNotice={setNotice} />
                <section className="settings-section">
                  <h3>{tr("وضع التحسين", "Tuning mode")}</h3>
                  <p className="settings-hint">
                    {tr(
                      "على وش يمشي البرنامج لما يقترح أو يطبّق إعدادات: أحلى شكل، أو أعلى فريمات. صفحة كل لعبة تفتح على هالوضع.",
                      "What the launcher aims for when it suggests or applies settings: best looks, or highest frame rate. Each game's page opens on this mode.",
                    )}
                  </p>
                  <div className="segmented" role="radiogroup">
                    {(["quality", "performance"] as const).map((m) => (
                      <button
                        key={m}
                        type="button"
                        role="radio"
                        aria-checked={autoApply.mode === m}
                        className={autoApply.mode === m ? "active" : ""}
                        onClick={() => {
                          const next = { ...autoApply, mode: m };
                          setAutoApplyState(next);
                          setProfileId(null);
                          if (api.inApp) api.setAutoApply(next).catch((err) => setNotice(String(err)));
                        }}
                      >
                        <strong>{m === "quality" ? tr("الجودة", "Quality") : tr("الأداء", "Performance")}</strong>
                        <small>{m === "quality" ? tr("أحلى شكل بفريمات مريحة (60+)", "Best looks at 60+ fps") : tr("أعلى فريمات، قريب من حد شاشتك", "Highest fps, near your screen's limit")}</small>
                      </button>
                    ))}
                  </div>
                </section>
                <section className="settings-section">
                  <h3>{tr("متى يقيس", "When to measure")}</h3>
                  <div className="lang-cards">
                    {[false, true].map((once) => (
                      <button
                        key={String(once)}
                        type="button"
                        className={measureOnce === once ? "lang-card active" : "lang-card"}
                        disabled={!api.inApp}
                        onClick={() => api.setMeasureMode({ once }).then(() => setMeasureOnce(once), (err) => setNotice(String(err)))}
                      >
                        <span>
                          <strong>{once ? tr("مرة وحدة لكل لعبة", "Once per game") : tr("كل مرة ألعب", "Every time I play")}</strong>
                          <small>
                            {once
                              ? tr("يقيس اللعبة أول مرة بس، وتقدر تطلب قياس جديد من صفحة اللعبة.", "Measures a game the first time only; you can request a new one anytime.")
                              : tr("كل جلسة تنقاس، والقياسات الأحدث تغلب.", "Every session is measured; the newest measurements count most.")}
                          </small>
                        </span>
                      </button>
                    ))}
                  </div>
                </section>
                <section className="settings-section">
                  <h3>{tr("التحسين التلقائي", "Automatic tuning")}</h3>
                  <label className="setting-row">
                    <span>
                      <strong>{tr("طبّق التحسينات لحاله بعد كل قياس", "Apply improvements automatically after each measurement")}</strong>
                      <small>
                        {tr(
                          "ياخذ نسخة احتياطية قبل أول تغيير، و«رجّع إعداداتي» يرجعه، ولو اللعبة رفضت التعديل يرجّعه لحاله.",
                          "Backs up your original file before the first change, Restore puts it back, and rejected changes auto-revert.",
                        )}
                      </small>
                    </span>
                    <input
                      type="checkbox"
                      className="switch"
                      checked={autoApply.enabled}
                      disabled={!api.inApp}
                      onChange={(e) => {
                        const next = { ...autoApply, enabled: e.target.checked };
                        api.setAutoApply(next).then(() => setAutoApplyState(next), (err) => setNotice(String(err)));
                      }}
                    />
                  </label>
                </section>
                <section className="settings-section">
                  <h3>{tr("صلاحية القياس", "Measuring permission")}</h3>
                  {canMeasure === true || canMeasure === null ? (
                    <div className="status-card ok">
                      <span className="status-dot" />
                      {tr("صلاحية القياس (Performance Log Users) شغالة على هالجهاز ✓", "Measuring permission (Performance Log Users) works on this PC ✓")}
                    </div>
                  ) : canMeasure === "pending" ? (
                    <div className="status-card warn">
                      <span className="status-dot" />
                      {tr("انضاف حسابك. سجّل خروج من ويندوز وادخل مرة ثانية عشان القياس يشتغل.", "Your account was added. Sign out of Windows and back in for measuring to work.")}
                    </div>
                  ) : (
                    <div className="status-card warn">
                      <span className="status-dot" />
                      <span>
                        {tr(
                          "القياس يحتاج حسابك في مجموعة «Performance Log Users» في ويندوز (مرة وحدة بس بموافقة المدير).",
                          "Measuring needs your account in Windows' Performance Log Users group (one-time admin approval).",
                        )}
                      </span>
                      <button
                        type="button"
                        className="btn small primary"
                        onClick={() => api.fixMeasurePermission().then(() => setCanMeasure("pending"), (err) => setNotice(String(err)))}
                      >
                        {tr("فعّل القياس", "Enable measuring")}
                      </button>
                    </div>
                  )}
                </section>
              </>
            )}

            {settingsTab === "security" && (
              <>
                <DataBackup setNotice={setNotice} />
                <ErrorLog setNotice={setNotice} />
                <section className="settings-section">
                  <h3>{tr("السياسة والخصوصية", "Policy & privacy")}</h3>
                  <div className="setting-row">
                    <span>
                      <strong>{tr("السياسة ومصادر البيانات والرخص", "Policy, data sources & licenses")}</strong>
                      <small>{tr("ما ندعم القرصنة، بياناتك تظل على جهازك، وكيف البرنامج يحميك: كلها في صفحة وحدة.", "No piracy support, local-only data, how the app protects you, and credits.")}</small>
                    </span>
                    <button
                      type="button"
                      className="btn small"
                      onClick={() => {
                        setShowSettings(false);
                        window.dispatchEvent(new Event("mesh-open-policy"));
                      }}
                    >
                      {tr("افتح صفحة السياسة", "Open Policy")}
                    </button>
                  </div>
                </section>
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

/** قائمة منسدلة أنيقة لقسم في الإعدادات: تعرض ملخص الحالة وتنفتح/تنسكر بالضغط. */
function SettingsAccordion({
  title,
  subtitle,
  badge,
  badgeTone = "muted",
  defaultOpen = false,
  children,
}: {
  title: string;
  subtitle?: string;
  badge?: string;
  badgeTone?: "ok" | "accent" | "muted";
  defaultOpen?: boolean;
  children: React.ReactNode;
}) {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <section className={`settings-section settings-acc${open ? " open" : ""}`}>
      <button type="button" className="settings-acc-head" aria-expanded={open} onClick={() => setOpen((v) => !v)}>
        <span className="settings-acc-title">
          <strong>{title}</strong>
          {subtitle && <small>{subtitle}</small>}
        </span>
        <span className="settings-acc-right">
          {badge && <span className={`settings-acc-badge ${badgeTone}`}>{badge}</span>}
          <span className="settings-acc-chev" aria-hidden="true">
            ▾
          </span>
        </span>
      </button>
      {open && <div className="settings-acc-body">{children}</div>}
    </section>
  );
}

/** حساب Epic (منقول لـ «الحسابات والربط») + ربط التحميل السريع عبر Legendary داخل قائمة منسدلة أنيقة. */
function EpicAccountSection({ setNotice }: { setNotice: (text: string) => void }) {
  const [epic, setEpic] = useState<string | null>(null);
  const [epicWaiting, setEpicWaiting] = useState(false);
  const [leg, setLeg] = useState<{ binaryInstalled: boolean; loggedIn: boolean; account: string | null; baseDir: string } | null>(null);
  const [legWaiting, setLegWaiting] = useState(false);
  useEffect(() => {
    api.epicAccount().then(setEpic, () => {});
    api.legendaryStatus().then(setLeg, () => {});
    const offEpic = api.onEpicLogin((name) => {
      setEpicWaiting(false);
      if (name !== null) setEpic(name || "Epic");
    });
    const offLeg = api.onLegendaryLogin((name, err) => {
      setLegWaiting(false);
      if (name !== null) {
        api.legendaryStatus().then(setLeg, () => {});
        setNotice(tr(`تم ربط التحميل السريع لـ Epic باسم ${name || "Epic"} ✓`, `Linked Epic fast download as ${name || "Epic"} ✓`));
      } else if (err) {
        setNotice(err);
      }
    });
    return () => {
      offEpic();
      offLeg();
    };
  }, [setNotice]);
  const summaryBadge =
    epic && leg?.loggedIn
      ? tr("Epic + التحميل السريع ✓", "Epic + Fast DL ✓")
      : leg?.loggedIn
        ? tr("التحميل السريع جاهز ✓", "Fast DL ready ✓")
        : epic
          ? tr(`داخل: ${epic} ✓`, `Signed in: ${epic} ✓`)
          : tr("غير مربوط", "Not linked");
  return (
    <SettingsAccordion
      title={tr("حساب Epic والتحميل السريع (Legendary)", "Epic Account & Fast Download (Legendary)")}
      subtitle={tr("كؤوس Epic والتحميل السريع المباشر على القرص بدون فتح اللانشر البطيء", "Epic trophies & direct fast game downloads")}
      badge={summaryBadge}
      badgeTone={epic || leg?.loggedIn ? "ok" : "muted"}
    >
      <div className="setting-row">
        <span>
          <strong>
            {epic ? (
              <>
                {tr("حساب Epic للكؤوس:", "Epic trophies:")} <bdi>{epic}</bdi> ✓
              </>
            ) : (
              tr("حساب Epic للكؤوس — غير مسجّل دخول", "Epic trophies — not signed in")
            )}
          </strong>
          <small>
            {tr(
              "الدخول من صفحة Epic نفسها والمفتاح محفوظ في خزنة ويندوز.",
              "Sign in on Epic's own page; only a token is kept in Windows Credential Manager.",
            )}
          </small>
        </span>
        {epic ? (
          <button type="button" className="btn small" onClick={() => api.epicLogout().then(() => setEpic(null), (err) => setNotice(String(err)))}>
            {tr("اطلع", "Sign out")}
          </button>
        ) : (
          <button
            type="button"
            className="btn small primary"
            disabled={epicWaiting || !api.inApp}
            onClick={() => {
              setEpicWaiting(true);
              api.epicLogin().catch((err) => {
                setEpicWaiting(false);
                setNotice(String(err));
              });
            }}
          >
            {epicWaiting ? tr("أستناك تدخل…", "Waiting for sign-in…") : tr("ادخل حساب Epic", "Sign in to Epic")}
          </button>
        )}
      </div>

      <div className="setting-row">
        <span>
          <strong>
            ⚡ {tr("التحميل السريع لألعاب Epic (Legendary)", "Fast Epic downloads (Legendary)")}
            {leg?.loggedIn ? (
              <>
                {" — "}
                <bdi>{leg.account || "Epic"}</bdi> ✓
              </>
            ) : null}
          </strong>
          <small>
            {leg?.loggedIn
              ? tr(
                  `مجلد التثبيت الافتراضي: ${leg.baseDir} — يحمّل اللعبة مباشرة ويسجّلها تلقائياً في لانشر Epic الرسمي.`,
                  `Default install folder: ${leg.baseDir} — downloads directly and auto-registers in official Epic Launcher.`,
                )
              : tr(
                  "يحمّل ألعاب Epic بسرعة عالية على القرص اللي تختاره بدون فتح لانشر Epic البطيء (للتحميل فقط؛ التشغيل يظل رسمي).",
                  "Downloads Epic games fast to your chosen drive without opening Epic Launcher (download only; launching stays official).",
                )}
          </small>
        </span>
        {leg?.loggedIn ? (
          <button
            type="button"
            className="btn small"
            onClick={() =>
              api.legendaryLogout().then(
                () => api.legendaryStatus().then(setLeg, () => {}),
                (err) => setNotice(String(err)),
              )
            }
          >
            {tr("اطلع", "Sign out")}
          </button>
        ) : (
          <button
            type="button"
            className="btn small primary"
            disabled={legWaiting || !api.inApp}
            onClick={() => {
              setLegWaiting(true);
              api.legendaryLogin().catch((err) => {
                setLegWaiting(false);
                setNotice(String(err));
              });
            }}
          >
            {legWaiting ? tr("أستناك تدخل…", "Waiting for sign-in…") : tr("ربط للتحميل السريع", "Link fast download")}
          </button>
        )}
      </div>
    </SettingsAccordion>
  );
}

/** القياس اختياري: PresentMon (أداة Intel) يجي مع البرنامج، ويشتغل بس لما تفعّل القياس. */
function MeasuringSwitch({ setNotice }: { setNotice: (text: string) => void }) {
  const [on, setOn] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api.measuringEnabled().then(setOn, () => setOn(false));
  }, []);
  async function toggle() {
    setBusy(true);
    try {
      if (on) {
        await api.disableMeasuring();
        setOn(false);
        setNotice(tr("وقّفت القياس.", "Measuring is off."));
      } else {
        await api.enableMeasuring();
        setOn(true);
        setNotice(tr("القياس مفعّل ✓ العب أي لعبة والبرنامج يقيسها في الخلفية.", "Measuring is on ✓ Play any game and it gets measured in the background."));
      }
    } catch (err) {
      setNotice(String(err));
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="settings-section">
      <h3>
        <Icon name="ruler" />
        {tr("قياس الفريمات (PresentMon)", "Frame measuring (PresentMon)")}
      </h3>
      <p className="settings-hint">
        {tr(
          "يقيس الفريمات وأقل 1% والتقطيعات ووش اللي يحد اللعبة بأداة PresentMon من Intel، ويشيل القوائم والتحميل تلقائياً.",
          "Measures frame rate, 1% lows, stutters and bottlenecks with Intel PresentMon, automatically excluding menus and loading screens.",
        )}
      </p>
      <div className="setting-row">
        <span>
          <strong>{on ? tr("القياس مفعّل ✓", "Measuring is on ✓") : tr("القياس مو مفعّل", "Measuring is off")}</strong>
          <small>{on ? tr("يقيس في الخلفية لما تلعب.", "It measures in the background while you play.") : tr("الميزات الثانية كلها تشتغل بدونه.", "Everything else works without it.")}</small>
        </span>
        <button type="button" className={on ? "btn small" : "btn small primary"} disabled={busy || on === null || !api.inApp} onClick={toggle}>
          {busy ? tr("لحظة…", "One moment…") : on ? tr("وقّف القياس", "Turn off") : tr("فعّل القياس", "Turn on")}
        </button>
      </div>
    </section>
  );
}

/** نسخة احتياطية لبيانات البرنامج نفسه. */
function DataBackup({ setNotice }: { setNotice: (text: string) => void }) {
  const [busy, setBusy] = useState<"export" | "import" | null>(null);
  const [sure, setSure] = useState(false);
  async function doExport() {
    setBusy("export");
    try {
      const count = await api.exportDataBackup();
      if (count != null) setNotice(tr(`انحفظت النسخة ✓ (${count} ملف). حطها في فلاش أو Google Drive.`, `Backup saved ✓ (${count} files). Keep it on a USB stick or Google Drive.`));
    } catch (err) {
      setNotice(String(err));
    } finally {
      setBusy(null);
    }
  }
  async function doImport() {
    if (!sure) {
      setSure(true);
      return;
    }
    setSure(false);
    setBusy("import");
    try {
      const count = await api.importDataBackup();
      if (count != null) {
        setNotice(tr(`رجعت النسخة ✓ (${count} ملف). البرنامج يعيد التشغيل الحين…`, `Backup restored ✓ (${count} files). The launcher is restarting now…`));
        setTimeout(() => api.restartApp().catch(() => {}), 2500);
      }
    } catch (err) {
      setNotice(String(err));
    } finally {
      setBusy(null);
    }
  }
  return (
    <section className="settings-section">
      <h3>{tr("نسخة احتياطية لبيانات البرنامج", "Back up the launcher's data")}</h3>
      <p className="settings-hint">
        {tr(
          "ملف واحد فيه سجل الأسعار والقياسات ووقت اللعب و«ألعاب أحبها» وقوائمك وإعداداتك (بدون أي كلمات سر أو مفاتيح).",
          "One file with price history, measurements, play time, loved games, lists and settings (no passwords or keys).",
        )}
      </p>
      <div className="setting-row">
        <span>
          <strong>{tr("صدّر نسخة احتياطية", "Export a backup")}</strong>
          <small>{tr("احفظها على فلاش أو Google Drive.", "Save it to a USB stick or Google Drive.")}</small>
        </span>
        <button type="button" className="btn small primary" disabled={busy !== null || !api.inApp} onClick={doExport}>
          {busy === "export" ? tr("أحفظ…", "Saving…") : tr("صدّر", "Export")}
        </button>
      </div>
      <div className="setting-row">
        <span>
          <strong>{tr("رجّع نسخة", "Restore a backup")}</strong>
          <small>
            {sure
              ? tr("متأكد؟ بياناتك الحالية تتبدّل بالنسخة (ونحفظ نسخة منها قبل). اضغط مرة ثانية.", "Sure? Current data gets replaced (a safety copy is kept first). Click again.")
              : tr("البرنامج يعيد التشغيل بعدها.", "The launcher restarts afterwards.")}
          </small>
        </span>
        <button type="button" className={sure ? "btn small danger" : "btn small"} disabled={busy !== null || !api.inApp} onClick={doImport} onBlur={() => setSure(false)}>
          {busy === "import" ? tr("أرجّع…", "Restoring…") : sure ? tr("إيه، رجّعها", "Yes, restore") : tr("رجّع", "Restore")}
        </button>
      </div>
    </section>
  );
}

/** سجل الأخطاء. */
function ErrorLog({ setNotice }: { setNotice: (text: string) => void }) {
  const [log, setLog] = useState<string | null>(null);
  const [show, setShow] = useState(false);
  useEffect(() => {
    api.errorLog().then(setLog, () => setLog(""));
  }, []);
  const lines = (log ?? "").split("\n").filter(Boolean);
  return (
    <section className="settings-section">
      <h3>{tr("سجل الأخطاء", "Error log")}</h3>
      <p className="settings-hint">
        {tr(
          "أي شي يصير غلط ينكتب هنا بدون كلمات سر أو اسم مجلدك. تقدر تحفظه وترسله لو صار شي غريب.",
          "Anything that goes wrong is logged here without passwords or your folder name. Save it if something odd happens.",
        )}
      </p>
      <div className="setting-row errlog-row">
        <span>
          <strong>{lines.length === 0 ? tr("ما فيه أخطاء ✓", "No errors ✓") : tr(`${lines.length} سطر`, lines.length === 1 ? "1 line" : `${lines.length} lines`)}</strong>
          {lines.length > 0 && (
            <small dir="ltr" className="errlog-last">
              {lines[lines.length - 1]}
            </small>
          )}
        </span>
        {lines.length > 0 && (
          <button type="button" className="btn small" onClick={() => setShow(!show)}>
            {show ? tr("خبّه", "Hide") : tr("اعرضه", "Show")}
          </button>
        )}
        <button
          type="button"
          className="btn small primary"
          disabled={!api.inApp || lines.length === 0}
          onClick={() =>
            api.exportErrorLog().then(
              (n) => n != null && setNotice(tr("انحفظ السجل ✓ أرسل الملف.", "Log saved ✓ Send the file.")),
              (err) => setNotice(String(err)),
            )
          }
        >
          {tr("احفظه ملف", "Save as file")}
        </button>
        {lines.length > 0 && (
          <button type="button" className="btn small" onClick={() => api.clearErrorLog().then(() => setLog(""), (err) => setNotice(String(err)))}>
            {tr("امسحه", "Clear")}
          </button>
        )}
      </div>
      {show && (
        <pre className="errlog" dir="ltr">
          {lines.slice(-60).join("\n")}
        </pre>
      )}
    </section>
  );
}

/** «التخزين»: مساحة الأقراص + كل الألعاب المثبتة ومكانها (C: / D:) + كاش البرنامج + الألعاب اللي ما لعبتها من فترة. */
function StorageTab({ disks, setNotice }: { disks: DiskSpace[]; setNotice: (text: string) => void }) {
  const [info, setInfo] = useState<api.StorageInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [days, setDays] = useState(90);
  const [games, setGames] = useState<api.UnusedGame[] | null>(null);
  const [installed, setInstalled] = useState<api.InstalledStorageGame[] | null>(null);
  const [driveFilter, setDriveFilter] = useState<string>("all");
  const [installedQuery, setInstalledQuery] = useState("");
  const [confirmUninstallId, setConfirmUninstallId] = useState<string | null>(null);
  const [uninstallingId, setUninstallingId] = useState<string | null>(null);

  const runUninstall = (id: string, platform: string) => {
    if (!api.inApp || uninstallingId) return;
    // Steam يفتح نافذة تأكيده المباشرة؛ الباقي (حذف مباشر بأسلوب Revo) نطلب ضغطة تأكيد سريعة لمنع الحذف بالغلط.
    if (platform !== "steam" && confirmUninstallId !== id) {
      setConfirmUninstallId(id);
      return;
    }
    setConfirmUninstallId(null);
    setUninstallingId(id);
    api
      .uninstallGame(id)
      .then(
        (res) => {
          setNotice(res.message);
          if (res.mode === "deleted") {
            setInstalled((prev) => (prev ? prev.filter((x) => x.id !== id) : prev));
            setGames((prev) => (prev ? prev.filter((x) => x.id !== id) : prev));
            api.installedGamesStorage().then(setInstalled, () => {});
            api.unusedGames(days).then(setGames, () => {});
          }
        },
        (err) => setNotice(String(err)),
      )
      .finally(() => setUninstallingId(null));
  };
  useEffect(() => {
    api.storageInfo().then(setInfo, () => {});
    api.installedGamesStorage().then(setInstalled, () => setInstalled([]));
  }, []);
  useEffect(() => {
    setGames(null);
    api.unusedGames(days).then(setGames, () => setGames([]));
  }, [days]);
  const total = (games ?? []).reduce((a, g) => a + g.gb, 0);
  const gb = (n: number) => (n >= 100 ? Math.round(n).toLocaleString("en-US") : n.toFixed(1));
  const storeName = (p: string) =>
    p === "steam"
      ? "Steam"
      : p === "epic"
        ? "Epic"
        : p === "xbox"
          ? "Xbox"
          : p === "battlenet"
            ? "Battle.net"
            : p === "riot"
              ? "Riot"
              : p === "rockstar"
                ? "Rockstar"
                : p === "gog"
                  ? "GOG"
                  : p === "ea"
                    ? "EA"
                    : p === "ubisoft"
                      ? "Ubisoft"
                      : p === "amazon"
                        ? "Amazon"
                        : p === "itch"
                          ? "itch.io"
                          : tr("جهازك", "Local");
  const driveClass = (d: string) => {
    const ch = d.slice(0, 1).toUpperCase();
    if (ch === "C") return "drive-pill drive-c";
    if (ch === "D") return "drive-pill drive-d";
    if (ch === "E") return "drive-pill drive-e";
    if (ch) return "drive-pill drive-other";
    return "drive-pill drive-unknown";
  };
  const driveCounts = useMemo(() => {
    const map = new Map<string, { count: number; gb: number }>();
    for (const g of installed ?? []) {
      const key = g.drive || "?";
      const cur = map.get(key) ?? { count: 0, gb: 0 };
      cur.count += 1;
      cur.gb += g.gb ?? 0;
      map.set(key, cur);
    }
    return [...map.entries()].sort((a, b) => {
      if (a[0] === "?") return 1;
      if (b[0] === "?") return -1;
      return a[0].localeCompare(b[0]);
    });
  }, [installed]);
  const filteredInstalled = useMemo(() => {
    const q = installedQuery.trim().toLowerCase();
    return (installed ?? []).filter((g) => {
      if (driveFilter !== "all" && (g.drive || "?") !== driveFilter) return false;
      if (q && !g.name.toLowerCase().includes(q) && !(g.path ?? "").toLowerCase().includes(q)) return false;
      return true;
    });
  }, [installed, driveFilter, installedQuery]);
  const filteredGb = filteredInstalled.reduce((a, g) => a + (g.gb ?? 0), 0);
  const ago = (secs: number) => {
    if (!secs) return tr("ما فيه وقت لعب مسجّل", "No play time recorded");
    const d = Math.floor((Date.now() / 1000 - secs) / 86400);
    const m = Math.round(d / 30);
    return d < 60
      ? tr(`آخر مرة قبل ${d} يوم`, `Last played ${d} days ago`)
      : m < 12
        ? tr(`آخر مرة قبل ${m} ${m <= 10 ? "شهور" : "شهر"}`, `Last played ${m} months ago`)
        : tr("آخر مرة قبل أكثر من سنة", "Last played over a year ago");
  };
  return (
    <>
      {disks.length > 0 && (
        <section className="settings-section">
          <h3>{tr("مساحة الأقراص", "Disk space")}</h3>
          <div className="disk-list">
            {disks.map((d) => {
              const used = d.totalGb > 0 ? 1 - d.freeGb / d.totalGb : 0;
              const norm = d.mount.replace(/[\\/]+$/, "").toUpperCase();
              const infoDrive = driveCounts.find(([k]) => k === norm)?.[1];
              const active = driveFilter === norm;
              return (
                <button
                  key={d.mount}
                  type="button"
                  className={`disk-row disk-row-btn${used > 0.9 ? " low" : ""}${active ? " active" : ""}`}
                  onClick={() => setDriveFilter((prev) => (prev === norm ? "all" : norm))}
                  title={tr("اضغط لعرض الألعاب المثبتة على هذا القرص", "Click to filter installed games on this drive")}
                >
                  <strong className="disk-name" dir="ltr">
                    {norm || d.mount}
                  </strong>
                  <span className="disk-bar">
                    <span style={{ width: `${Math.round(used * 100)}%` }} />
                  </span>
                  <small className="disk-free">
                    <bdi>{Math.round(d.freeGb)} GB</bdi> {tr("فاضية من", "free of")} <bdi>{Math.round(d.totalGb)} GB</bdi>
                    {infoDrive && (
                      <span className="disk-games-count">
                        {" "}
                        · {tr(`${infoDrive.count} لعبة`, `${infoDrive.count} games`)}
                      </span>
                    )}
                  </small>
                </button>
              );
            })}
          </div>
        </section>
      )}

      <div className="settings-acc-stack">
      <SettingsAccordion
        title={tr("كل الألعاب المثبتة ومكانها (C: / D:)", "Installed games by drive")}
        subtitle={tr("حذف مباشر لأي لعبة مثل Revo Uninstaller", "Direct Revo-style uninstall for any installed game")}
        badge={installed ? tr(`${installed.length} لعبة`, `${installed.length} games`) : "…"}
        badgeTone="accent"
        defaultOpen
      >
        <div className="storage-installed-tools">
          <div className="seg" role="tablist">
            <button type="button" role="tab" aria-selected={driveFilter === "all"} className={driveFilter === "all" ? "on" : ""} onClick={() => setDriveFilter("all")}>
              {tr("الكل", "All")} ({installed?.length ?? 0})
            </button>
            {driveCounts.map(([drv, stat]) => (
              <button
                key={drv}
                type="button"
                role="tab"
                aria-selected={driveFilter === drv}
                className={driveFilter === drv ? "on" : ""}
                onClick={() => setDriveFilter(drv)}
              >
                <bdi dir="ltr">{drv === "?" ? tr("غير معروف", "Other") : drv}</bdi> ({stat.count})
              </button>
            ))}
          </div>
          <input
            type="search"
            className="storage-search"
            value={installedQuery}
            onChange={(e) => setInstalledQuery(e.target.value)}
            placeholder={tr("ابحث باسم اللعبة…", "Filter games…")}
          />
        </div>
        {installed === null ? (
          <p className="settings-hint">{tr("أجيب قائمة الألعاب المثبتة…", "Loading installed games…")}</p>
        ) : filteredInstalled.length === 0 ? (
          <p className="settings-hint">
            {installedQuery.trim()
              ? tr("ما فيه لعبة مثبتة تطابق بحثك.", "No installed games match your filter.")
              : tr("ما فيه ألعاب مثبتة على هذا القرص.", "No installed games found on this drive.")}
          </p>
        ) : (
          <>
            <div className="storage-installed-summary">
              <span>
                {tr(
                  `عرض ${filteredInstalled.length} لعبة`,
                  `Showing ${filteredInstalled.length} ${filteredInstalled.length === 1 ? "game" : "games"}`,
                )}
                {filteredGb > 0 && (
                  <>
                    {" · "}
                    <bdi dir="ltr">{gb(filteredGb)} GB</bdi>
                  </>
                )}
              </span>
            </div>
            <ul className="storage-list storage-installed-list">
              {filteredInstalled.map((g) => {
                const confirming = confirmUninstallId === g.id;
                const removing = uninstallingId === g.id;
                return (
                <li key={g.id} className="storage-installed-row">
                  <span className={driveClass(g.drive)} dir="ltr" title={g.path ?? undefined}>
                    {g.drive || "—"}
                  </span>
                  <span className="storage-name">
                    <bdi>{g.name}</bdi>
                    <small title={g.path ?? undefined}>
                      {storeName(g.platform)}
                      {g.path && (
                        <>
                          {" · "}
                          <bdi dir="ltr">{g.path}</bdi>
                        </>
                      )}
                    </small>
                  </span>
                  <span className="storage-size storage-installed-gb" dir="ltr">
                    {g.gb !== null ? (
                      <>
                        {gb(g.gb)} <small>GB</small>
                      </>
                    ) : (
                      <small>—</small>
                    )}
                  </span>
                  <button
                    type="button"
                    className={confirming ? "btn small danger" : "btn small uninstall-btn"}
                    disabled={!api.inApp || Boolean(uninstallingId)}
                    onClick={() => runUninstall(g.id, g.platform)}
                    onBlur={() => confirming && setConfirmUninstallId(null)}
                    title={tr("حذف اللعبة مباشرة من الجهاز", "Uninstall this game directly")}
                  >
                    {removing
                      ? tr("أحذف…", "Removing…")
                      : confirming
                        ? tr("تأكيد؟ ينحذف نهائي", "Confirm? Deletes for good")
                        : tr("حذف", "Uninstall")}
                  </button>
                </li>
                );
              })}
            </ul>
          </>
        )}
      </SettingsAccordion>

      <SettingsAccordion
        title={tr("مساحة البرنامج والكاش", "App space & cache")}
        subtitle={tr("تنظيف الكاش بدون لمس حساباتك أو بياناتك", "Clear cached images & prices safely")}
        badge={info ? `${Math.round(info.totalMb)} MB` : "…"}
        badgeTone="muted"
      >
        <p className="settings-hint">
          {tr(
            "البرنامج يحفظ صور وأسعار وأخبار عشان يكون سريع. الكاش ينظّف لحاله وتقدر تنظّفه هنا، ودخولاتك وبياناتك ما تنلمس.",
            "The launcher caches images, prices and news to stay fast. Clear cache anytime without touching your sign-ins or data.",
          )}
        </p>
        {info && (
          <div className="storage-bar" aria-hidden="true">
            <i className="data" style={{ width: `${(info.dataMb / Math.max(1, info.totalMb)) * 100}%` }} />
            <i className="cache" style={{ width: `${(info.cacheMb / Math.max(1, info.totalMb)) * 100}%` }} />
          </div>
        )}
        <div className="setting-row">
          <span>
            <strong>{info ? tr(`البرنامج ماخذ ${Math.round(info.totalMb)} ميجا`, `The launcher uses ${Math.round(info.totalMb)} MB`) : tr("أحسب…", "Calculating…")}</strong>
            {info && (
              <small>
                <span className="storage-key data" /> {tr(`بياناتك وصور الألعاب ${Math.round(info.dataMb)} ميجا`, `Your data & images ${Math.round(info.dataMb)} MB`)} ·{" "}
                <span className="storage-key cache" /> {tr(`كاش ينمسح ${Math.round(info.cacheMb)} ميجا`, `Clearable cache ${Math.round(info.cacheMb)} MB`)}
              </small>
            )}
          </span>
          <button
            type="button"
            className="btn small"
            disabled={busy || !api.inApp || !info || info.cacheMb < 1}
            onClick={() => {
              setBusy(true);
              api
                .storageClean()
                .then(
                  (freed) => {
                    setNotice(tr(`انمسح ${Math.round(freed)} ميجا ✓`, `Cleared ${Math.round(freed)} MB ✓`));
                    return api.storageInfo().then(setInfo);
                  },
                  (err) => setNotice(String(err)),
                )
                .finally(() => setBusy(false));
            }}
          >
            {busy ? tr("أنظّف…", "Cleaning…") : tr("نظّف الكاش", "Clear cache")}
          </button>
        </div>
      </SettingsAccordion>

      <SettingsAccordion
        title={tr("ألعاب ما لعبتها من فترة", "Games you haven't played in a while")}
        subtitle={tr("الألعاب الأكبر اللي تقدر تحذفها لتوفير مساحة", "Largest unused games you can uninstall to free space")}
        badge={games && games.length > 0 ? `${games.length} · ${gb(total)} GB` : tr("نظيف ✓", "Clean ✓")}
        badgeTone={games && games.length > 0 ? "accent" : "ok"}
      >
        <div className="storage-head">
          <div className="seg" role="tablist">
            {[
              [30, tr("شهر", "1 month")],
              [90, tr("3 شهور", "3 months")],
              [180, tr("6 شهور", "6 months")],
            ].map(([d, label]) => (
              <button key={d} type="button" role="tab" aria-selected={days === d} className={days === d ? "on" : ""} onClick={() => setDays(d as number)}>
                {label}
              </button>
            ))}
          </div>
          {games && games.length > 0 && (
            <strong className="storage-total">{tr(`${games.length} لعبة تاخذ ${gb(total)} جيجا`, `${games.length} games using ${gb(total)} GB`)}</strong>
          )}
        </div>
        {games === null ? (
          <p className="settings-hint">{tr("أحسب…", "Calculating…")}</p>
        ) : games.length === 0 ? (
          <p className="settings-hint">{tr("كل ألعابك المثبتة لعبتها قريب ✓", "You've played all your installed games recently ✓")}</p>
        ) : (
          <ul className="storage-list">
            {games.map((g) => {
              const confirming = confirmUninstallId === g.id;
              const removing = uninstallingId === g.id;
              return (
              <li key={g.id}>
                <span className="storage-size" dir="ltr">
                  {gb(g.gb)} <small>GB</small>
                </span>
                <span className="storage-name">
                  <bdi>{g.name}</bdi>
                  <small>
                    {g.drive && (
                      <>
                        <span className={`${driveClass(g.drive)} compact`} dir="ltr">
                          {g.drive}
                        </span>{" "}
                      </>
                    )}
                    {storeName(g.platform)} · {ago(g.lastPlayed)}
                  </small>
                </span>
                <span className="storage-meter" aria-hidden="true">
                  <i style={{ width: `${Math.min(100, (g.gb / Math.max(1, games[0].gb)) * 100)}%` }} />
                </span>
                <button
                  type="button"
                  className={confirming ? "btn small danger" : "btn small uninstall-btn"}
                  disabled={!api.inApp || Boolean(uninstallingId)}
                  onClick={() => runUninstall(g.id, g.platform)}
                  onBlur={() => confirming && setConfirmUninstallId(null)}
                >
                  {removing
                    ? tr("أحذف…", "Removing…")
                    : confirming
                      ? tr("تأكيد؟ ينحذف نهائي", "Confirm? Deletes for good")
                      : tr("حذف", "Uninstall")}
                </button>
              </li>
              );
            })}
          </ul>
        )}
      </SettingsAccordion>
      </div>
    </>
  );
}

/** «الكؤوس»: إشعار فوق اللعبة لما تاخذ إنجاز. */
function TrophiesTab({ setNotice }: { setNotice: (text: string) => void }) {
  const [s, setS] = useState<api.TrophySettings | null>(null);
  const [steamMuted, setSteamMuted] = useState<boolean | null>(null);
  const [steamBusy, setSteamBusy] = useState(false);
  useEffect(() => {
    api.trophySettings().then(setS, () => {});
    api.steamToastsMuted().then(setSteamMuted, () => setSteamMuted(null));
  }, []);
  if (!s) return null;
  const save = (next: api.TrophySettings) => {
    setS(next);
    if (api.inApp) api.setTrophySettings(next).catch((err) => setNotice(String(err)));
  };
  const toggleSteamMuted = async (next: boolean) => {
    setSteamBusy(true);
    try {
      await api.setSteamToastsMuted(next);
      setSteamMuted(next);
      setNotice(
        next
          ? tr("انطفت إشعارات Steam داخل الألعاب — الحين يطلع لك كأس M Launcher بس.", "Steam in-game popups disabled — only M Launcher trophies will show.")
          : tr("رجّعنا إشعارات Steam داخل الألعاب.", "Steam in-game popups re-enabled."),
      );
    } catch (err) {
      setNotice(String(err));
    } finally {
      setSteamBusy(false);
    }
  };
  const test = (kind: "bronze" | "silver" | "gold" | "platinum") => {
    if (api.inApp) api.trophyTest(kind).catch((err) => setNotice(String(err)));
  };
  return (
    <>
      <section className="settings-section">
        <h3>{tr("إشعار الكأس فوق اللعبة", "Trophy popup over your game")}</h3>
        <p className="settings-hint">
          {tr(
            "لما تفتح إنجاز يطلع فوق اللعبة اسمه وصورته وكأس حسب ندرته (برونز، فضة، ذهب، بلاتينيوم) بدون ما ياخذ الماوس أو الكيبورد.",
            "Shows over your game with name, icon and rarity tier (bronze, silver, gold, platinum) without stealing focus.",
          )}
        </p>
        <label className="setting-row">
          <span>
            <strong>{tr("شغّل إشعار الكؤوس", "Show trophy popups")}</strong>
            <small>{tr("طفّه لو ما تبيه.", "Turn it off if you prefer.")}</small>
          </span>
          <input type="checkbox" className="switch" checked={s.enabled} onChange={(e) => save({ ...s, enabled: e.target.checked })} />
        </label>
        <label className="setting-row">
          <span>
            <strong>{tr("الصوت", "Sound")}</strong>
            <small>{tr("كل درجة لها نغمتها حسب ندرتها، والبلاتينيوم له عزف احتفالي خاص.", "Each rarity tier has its own sound, with a grand fanfare for Platinum.")}</small>
          </span>
          <input type="checkbox" className="switch" checked={s.sound} disabled={!s.enabled} onChange={(e) => save({ ...s, sound: e.target.checked })} />
        </label>
        <div className="setting-row">
          <span>
            <strong>{tr("مكان الظهور", "Position")}</strong>
            <small>{tr("زاوية الشاشة اللي يطلع فيها الكأس.", "Which corner of the screen it shows in.")}</small>
          </span>
          <div className="seg" role="tablist">
            {(
              [
                ["top-left", tr("فوق يسار", "Top left")],
                ["top-right", tr("فوق يمين", "Top right")],
              ] as ["top-left" | "top-right", string][]
            ).map(([id, label]) => (
              <button key={id} type="button" role="tab" aria-selected={s.position === id} className={s.position === id ? "on" : ""} disabled={!s.enabled} onClick={() => save({ ...s, position: id })}>
                {label}
              </button>
            ))}
          </div>
        </div>
      </section>

      <section className="settings-section">
        <h3>{tr("جرّب الكأس الحين", "Try a trophy popup")}</h3>
        <p className="settings-hint">{tr("يطلع لك فوق الشاشة بالزاوية اللي اخترتها نفس اللي بيطلع وانت تلعب.", "Shows on your screen in the chosen corner exactly as it will in-game.")}</p>
        <div className="trophy-tests">
          <button type="button" className="trophy-test-btn bronze" disabled={!api.inApp} onClick={() => test("bronze")}>
            <span className="tt-cup"><Cup kind="bronze" /></span>
            <span>{tr("برونز", "Bronze")}</span>
          </button>
          <button type="button" className="trophy-test-btn silver" disabled={!api.inApp} onClick={() => test("silver")}>
            <span className="tt-cup"><Cup kind="silver" /></span>
            <span>{tr("فضة", "Silver")}</span>
          </button>
          <button type="button" className="trophy-test-btn gold" disabled={!api.inApp} onClick={() => test("gold")}>
            <span className="tt-cup"><Cup kind="gold" /></span>
            <span>{tr("ذهب", "Gold")}</span>
          </button>
          <button type="button" className="trophy-test-btn platinum" disabled={!api.inApp} onClick={() => test("platinum")}>
            <span className="tt-cup"><Cup kind="platinum" /></span>
            <span>{tr("بلاتينيوم", "Platinum")}</span>
          </button>
        </div>
      </section>

      <section className="settings-section">
        <h3>{tr("إشعارات Steam للإنجازات", "Steam achievement popups")}</h3>
        <p className="settings-hint">
          {tr(
            "عشان ما يطلع إشعارين لنفس الإنجاز، تقدر تطفي إشعارات Steam داخل الألعاب تلقائياً من هنا (يعيد تشغيل Steam بهدوء وقت التغيير).",
            "To avoid duplicate popups, you can auto-hide Steam's in-game toasts right here (restarts Steam quietly when toggled).",
          )}
        </p>
        {steamMuted !== null && (
          <label className="setting-row">
            <span>
              <strong>{tr("إخفاء إشعارات Steam داخل الألعاب تلقائياً", "Auto-hide Steam in-game popups")}</strong>
              <small>
                {steamBusy
                  ? tr("جاري تحديث Steam وإعادة تشغيله بهدوء…", "Updating Steam settings and restarting quietly…")
                  : tr("يضبط DisableToastsInGame في Steam عشان يطلع لك كأس M Launcher بس.", "Sets DisableToastsInGame in Steam so only M Launcher trophies show.")}
              </small>
            </span>
            <input
              type="checkbox"
              className="switch"
              checked={steamMuted}
              disabled={!api.inApp || steamBusy}
              onChange={(e) => toggleSteamMuted(e.target.checked)}
            />
          </label>
        )}
        <button type="button" className="btn small" disabled={!api.inApp} onClick={() => api.openSteamSettings().catch((err) => setNotice(String(err)))}>
          {tr("افتح إعدادات Steam", "Open Steam settings")}
        </button>
      </section>
    </>
  );
}

function UpdateSection({ setNotice }: { setNotice: (text: string) => void }) {
  const [repo, setRepo] = useState("IYY1/M-Launcher");
  const [savedRepo, setSavedRepo] = useState("IYY1/M-Launcher");
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [info, setInfo] = useState<api.UpdateInfo | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    api.updaterRepo().then((r) => {
      setRepo(r);
      setSavedRepo(r);
    }, () => {});
  }, []);

  const saveRepo = async () => {
    try {
      const clean = await api.setUpdaterRepo(repo);
      setRepo(clean);
      setSavedRepo(clean);
      setNotice(tr("انحفظ رابط مستودع التحديثات ✓", "Update repository saved ✓"));
    } catch (e) {
      setNotice(String(e));
    }
  };

  const checkNow = async () => {
    setChecking(true);
    setErr(null);
    try {
      if (repo.trim() !== savedRepo) {
        const clean = await api.setUpdaterRepo(repo);
        setRepo(clean);
        setSavedRepo(clean);
      }
      const res = await api.checkAppUpdate();
      setInfo(res);
    } catch (e) {
      setErr(String(e));
    } finally {
      setChecking(false);
    }
  };

  const installNow = async () => {
    if (!info?.downloadUrl) {
      if (info?.htmlUrl) api.openLink(info.htmlUrl);
      return;
    }
    setInstalling(true);
    try {
      await api.installAppUpdate();
    } catch (e) {
      setNotice(String(e));
      setInstalling(false);
    }
  };

  return (
    <section className="settings-section">
      <h3>{tr("تحديثات البرنامج (GitHub Releases)", "App updates (GitHub Releases)")}</h3>
      <div className="setting-row">
        <span>
          <strong>{tr("الإصدار الحالي: v0.1.1", "Current version: v0.1.1")}</strong>
          <small>{tr("يشيّك تلقائياً على GitHub Releases ويحمّل M-Launcher-Setup.exe الجديد بضغطة وحدة.", "Checks GitHub Releases automatically and installs new M-Launcher-Setup.exe builds in one click.")}</small>
        </span>
        <button type="button" className="btn small primary" disabled={!api.inApp || checking} onClick={checkNow}>
          {checking ? tr("أفحص…", "Checking…") : tr("فحص التحديثات", "Check now")}
        </button>
      </div>
      {info && (
        <div className={info.available ? "nh-upd-box avail" : "nh-upd-box"}>
          <div>
            <strong>
              {info.available
                ? tr(`تحديث جديد متوفر: v${info.latestVersion}`, `Update available: v${info.latestVersion}`)
                : tr(`أنت على آخر إصدار (v${info.currentVersion}) ✓`, `You're up to date (v${info.currentVersion}) ✓`)}
            </strong>
            {info.available && info.notes && <small className="nh-upd-notes">{info.notes}</small>}
          </div>
          {info.available && (
            <button type="button" className="btn small primary" disabled={installing} onClick={installNow}>
              {installing
                ? tr("جاري التحميل…", "Downloading…")
                : info.downloadUrl
                  ? tr("حمّل وثبّت الآن", "Download & install")
                  : tr("افتح صفحة الإصدار", "Open release")}
            </button>
          )}
        </div>
      )}
      {err && <p className="settings-hint">{err}</p>}
      <div className="setting-row column">
        <span>
          <strong>{tr("مستودع GitHub للتحديثات", "GitHub repository")}</strong>
          <small>{tr("ارفع ملف M-Launcher-Setup.exe داخل Release جديد في هذا المستودع وسيصل التحديث لكل من يستخدم البرنامج.", "Upload M-Launcher-Setup.exe to a new Release in this repo and every user gets notified automatically.")}</small>
        </span>
        <div className="key-row">
          <input
            type="text"
            className="text-input"
            dir="ltr"
            value={repo}
            onChange={(e) => setRepo(e.target.value)}
            placeholder="IYY1/M-Launcher"
          />
          <button type="button" className="btn small" disabled={!api.inApp || repo.trim() === savedRepo} onClick={saveRepo}>
            {tr("حفظ", "Save")}
          </button>
        </div>
      </div>
    </section>
  );
}

function PadGlyphs() {
  const [v, setV] = useState(glyphPreference());
  const choose = (next: "auto" | "xbox" | "ps") => {
    setV(next);
    setGlyphPreference(next);
  };
  return (
    <section className="settings-section">
      <h3>{tr("يد التحكم", "Controller")}</h3>
      <div className="setting-row">
        <span>
          <strong>{tr("شكل الأزرار", "Button style")}</strong>
          <small>{tr("«تلقائي» يختار حسب اليد الموصولة (Xbox أو PlayStation).", "«Automatic» follows the connected controller.")}</small>
        </span>
        <div className="seg" role="tablist">
          {(
            [
              ["auto", tr("تلقائي", "Auto")],
              ["xbox", "Xbox"],
              ["ps", "PlayStation"],
            ] as ["auto" | "xbox" | "ps", string][]
          ).map(([id, label]) => (
            <button key={id} type="button" role="tab" aria-selected={v === id} className={v === id ? "on" : ""} onClick={() => choose(id)}>
              {label}
            </button>
          ))}
        </div>
      </div>
    </section>
  );
}
