import { lang, saveLang, tr } from "./i18n";
import { Fragment, useDeferredValue, useEffect, useMemo, useRef, useState, type Dispatch, type SetStateAction } from "react";
import "./App.css";
import Icon from "./Icon";
import * as api from "./api";
import { MOCK_DEVICE, MOCK_DIAGNOSIS, MOCK_GAMES, MOCK_PRESETS } from "./mockGames";
import { picksFor, planFor } from "./timeBudget";
import { installKeyboardNav } from "./keyboardNav";
import { installGamepad } from "./gamepad";
import ControllerHints from "./ControllerHints";
import NewHome, { Greeting, Poster, Tile } from "./NewHome";
import GamePage, { type GameTab } from "./GamePage";
import FreeGamePage from "./FreeGamePage";
import Stats from "./Stats";
import Wishlist, { onSale, selectedStores } from "./Wishlist";
import SettingsDialog from "./SettingsDialog";
import GamePerformance from "./GamePerformance";
import GameAside from "./GameAside";
import OfflineBar from "./OfflineBar";
import { BudgetBar, TimePlanView } from "./TimePlan";
import { toolbarButtons } from "./Toolbar";
import Filters from "./Filters";
import { AccountPickDialog, AddGameDialog, DiagnosisDialog, EpicDownloadBar, EpicInstallDialog, SwitchAskDialog } from "./AppDialogs";
import Welcome from "./Welcome";
import Policy from "./Policy";
import "./Welcome.css";
import { BUCKETS, MOCK_ACCOUNTS, TitleBar, VIEW_KEY, remembered, type DurationBucket, type Sort, type Status } from "./appHelpers";
import { ACCENTS, THEMES, TOOL_IDS, appIconFor, applyAccent, applyTheme, themePreview, type AccentId, type SettingsTab, type ToolId } from "./appShared";
import { availableRankGames, badgeRankFor, formatRankTooltip, rankGameLabel } from "./ranks";
import {
  type AccountBadge,
  type AppChoice,
  type Collections,
  type FreeGame,
  type SaveInfo,
  type SessionSettings,
  type TopGame,
  type WishState,
  type Download,
  type DiskSpace,
  type EpicDownloadProgress,
  type LegendaryStatus,
  PLATFORM_LABEL,
  type DiagnoseReport,
  type Device,
  type ApplyPlan,
  type SteamAccount,
  type SwitchTarget,
  type Leftover,
  type AccountChoice,
  type Measurement,
  type Estimate,
  type Game,
  type Platform,
  type Preset,
  type ProfileId,
} from "./types";

export default function App() {
  // داخل البرنامج نبدأ فاضي ونحمل الألعاب الحقيقية. البيانات الوهمية لمعاينة التصميم في المتصفح فقط.
  const [games, setGames] = useState<Game[]>(api.inApp ? [] : MOCK_GAMES);
  // دقايق اللعب لكل لعبة.
  const [played, setPlayed] = useState<Record<string, number>>({});
  // متى نزلت كل لعبة (لقائمة «جديد» في الرئيسية)
  const [installedAt, setInstalledAt] = useState<Record<string, number>>({});
  // آخر لعب بالساعة والدقيقة (التاريخ لحاله يخلي ألعاب نفس اليوم تتساوى).
  const [lastTimes, setLastTimes] = useState<Record<string, number>>({});
  // ألعاب Steam اللي تنزيلها ما اكتمل (تطلع «يتنزل 14%» بدل «في المكتبة»).
  const [downloads, setDownloads] = useState<Record<string, Download>>(
    api.inApp
      ? {}
      : {
          "steam:620": { percent: 45, running: true, update: true },
          "steam:1332010": { percent: 0, running: false, update: true },
        },
  );
  const [scanning, setScanning] = useState(api.inApp);
  // شاشات الترحيب: أول مرة بس على جهاز جديد
  const [welcome, setWelcome] = useState(false);
  useEffect(() => {
    api.welcomeNeeded().then(setWelcome, () => {});
  }, []);
  // null = لسا ما عرفنا. في معاينة المتصفح نعتبرها موجودة عشان ما يطلع التنبيه.
  const [hasKeys, setHasKeys] = useState<boolean | null>(api.inApp ? null : true);
  const [fetching, setFetching] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const [keys, setKeys] = useState({ id: "", secret: "" });
  const [savingKeys, setSavingKeys] = useState(false);
  /** نص خانة تصحيح المدة، أو null إذا الخانة مقفلة. */
  const [editHours, setEditHours] = useState<string | null>(null);
  /** نص خانة «عندي كم ساعة»، أو null إذا الوضع مقفل. */
  const [budget, setBudget] = useState<string | null>(null);
  const [device, setDevice] = useState<Device | null>(api.inApp ? null : MOCK_DEVICE);
  /** نتيجة «ليش لعبتي تقطّع؟». "loading" وقت الفحص. */
  const [diagnosis, setDiagnosis] = useState<DiagnoseReport | "loading" | null>(null);
  const [preset, setPreset] = useState<Preset | null>(null);
  const [estimate, setEstimate] = useState<Estimate | null>(null);
  const [measured, setMeasured] = useState<Measurement[]>([]);
  const [applyPlan, setApplyPlan] = useState<ApplyPlan | null>(null);
  // كم تغيير في الوضع الثاني (جودة/أداء)، عشان نقترح التبديل له لو الحالي ما فيه شي.
  const [otherModeChanges, setOtherModeChanges] = useState(0);
  // يزيد بعد تطبيق تلقائي، عشان مربع التطبيق يتحدث.
  const [planTick, setPlanTick] = useState(0);
  const [applyMsg, setApplyMsg] = useState<string | null>(null);
  const [applyBusy, setApplyBusy] = useState(false);
  const [autostart, setAutostartState] = useState(false);
  // «مرة وحدة لكل لعبة»، والألعاب اللي انطلب تنقاس جلستها الجاية.
  const [measureOnce, setMeasureOnce] = useState(false);
  const [measureNext, setMeasureNext] = useState<string[]>([]);
  const [autoApply, setAutoApplyState] = useState<{ enabled: boolean; mode: "quality" | "performance" }>({
    enabled: false,
    mode: "quality",
  });
  const [accounts, setAccounts] = useState<SteamAccount[]>(api.inApp ? [] : MOCK_ACCOUNTS);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("appearance");
  // حسابات Steam (للشريط العلوي والإعدادات)، ومساحة الأقراص.
  const [badges, setBadges] = useState<AccountBadge[]>([]);
  const [badgeBusy, setBadgeBusy] = useState<number | null>(null);
  const [accountMenuOpen, setAccountMenuOpen] = useState(false);
  const [accountQuery, setAccountQuery] = useState("");
  const accountMenuRef = useRef<HTMLDivElement>(null);
  const [showRanks, setShowRanksState] = useState<boolean>(() => {
    try {
      return localStorage.getItem("m-show-ranks") !== "0";
    } catch {
      return true;
    }
  });
  const setShowRanks = (on: boolean) => {
    setShowRanksState(on);
    try {
      localStorage.setItem("m-show-ranks", on ? "1" : "0");
    } catch {
      // بدون تخزين
    }
  };
  const [rankGame, setRankGameState] = useState<string>(() => {
    try {
      return localStorage.getItem("m-rank-game") || "auto";
    } catch {
      return "auto";
    }
  });
  const setRankGame = (game: string) => {
    setRankGameState(game);
    try {
      localStorage.setItem("m-rank-game", game);
    } catch {
      // بدون تخزين
    }
  };
  const [disks, setDisks] = useState<DiskSpace[]>([]);
  useEffect(() => {
    if (!api.inApp) {
      setBadges(MOCK_ACCOUNTS.map((a, i) => ({ account: a.id, name: a.nickname ?? a.name, active: i === 0, avatar: null, rank: null })));
      return;
    }
    api.steamBadges().then(setBadges, () => {});
  }, []);
  useEffect(() => {
    if (!accountMenuOpen) {
      setAccountQuery("");
      return;
    }
    if (api.inApp) api.steamBadges().then(setBadges, () => {});
    const onDocClick = (e: MouseEvent) => {
      if (accountMenuRef.current && !accountMenuRef.current.contains(e.target as Node)) {
        setAccountMenuOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setAccountMenuOpen(false);
    };
    document.addEventListener("mousedown", onDocClick);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDocClick);
      document.removeEventListener("keydown", onKey);
    };
  }, [accountMenuOpen]);
  useEffect(() => {
    if (!showSettings) return;
    if (!api.inApp) {
      setBadges(MOCK_ACCOUNTS.map((a, i) => ({ account: a.id, name: a.nickname ?? a.name, active: i === 0, avatar: null, rank: null })));
      setDisks([
        { mount: "C:", freeGb: 112.4, totalGb: 931 },
        { mount: "D:", freeGb: 640.2, totalGb: 1863 },
      ]);
      return;
    }
    api.steamBadges().then(setBadges, () => {});
    api.diskSpace().then(setDisks, () => {});
  }, [showSettings]);
  const [allSwitcher, setAllSwitcher] = useState(false);
  const [keyCount, setKeyCount] = useState(0);
  const [keyInput, setKeyInput] = useState("");
  const [keyBusy, setKeyBusy] = useState(false);
  const [leftovers, setLeftovers] = useState<Leftover[] | null>(null);
  // قائمة الزر اليمين على أي لعبة، وفحص التحديث التلقائي. (ملخص الجلسة صار في إشعار ويندوز.)
  const [ctxMenu, setCtxMenu] = useState<{ game: Game; x: number; y: number } | null>(null);
  const [updateInfo, setUpdateInfo] = useState<api.UpdateInfo | null>(null);
  const [updateBusy, setUpdateBusy] = useState(false);
  const [updateDismissed, setUpdateDismissed] = useState(false);

  // التحميل السريع لألعاب Epic (Legendary)
  const [epicInstall, setEpicInstall] = useState<Game | null>(null);
  const [legendaryStatus, setLegendaryStatus] = useState<LegendaryStatus | null>(null);
  const [epicDl, setEpicDl] = useState<EpicDownloadProgress | null>(null);

  useEffect(() => {
    if (!api.inApp) return;
    api.legendaryActive().then((cur) => {
      if (cur && ["tool", "preparing", "downloading", "verifying", "registering"].includes(cur.phase)) {
        setEpicDl(cur);
      }
    }, () => {});
    return api.onEpicDlProgress((p) => {
      setEpicDl(p);
      const isRunning = ["tool", "preparing", "downloading", "verifying", "registering"].includes(p.phase);
      setDownloads((prev) => {
        const next = { ...prev };
        if (isRunning) {
          next[p.gameId] = { percent: Math.round(p.percent), running: true, update: false };
        } else {
          delete next[p.gameId];
        }
        return next;
      });
      if (p.phase === "done") {
        setNotice(tr(`اكتمل تحميل ${p.gameName} وتسجيلها في Epic ✓ جاهزة للعب!`, `${p.gameName} installed & registered in Epic ✓ Ready to play!`));
        api.cachedLibrary().then(setGames, () => {});
      }
    });
  }, []);

  useEffect(() => {
    if (!ctxMenu) return;
    const close = () => setCtxMenu(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("scroll", close, true);
    window.addEventListener("blur", close);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("blur", close);
      window.removeEventListener("keydown", onKey);
    };
  }, [ctxMenu]);

  useEffect(() => {
    if (!api.inApp) return;
    const t = setTimeout(() => {
      api.checkAppUpdate().then(
        (info) => {
          if (info.available) setUpdateInfo(info);
        },
        () => {},
      );
    }, 10_000);
    return () => clearTimeout(t);
  }, []);

  // سؤال «أبدّل الحساب؟»: اللعبة والحساب، و busy وقت التبديل.
  const [switchAsk, setSwitchAsk] = useState<{ game: Game; target: SwitchTarget; busy: boolean } | null>(null);
  // اختيار الحساب قبل التشغيل: اللعبة، الحسابات اللي عندها، والحساب اللي قاعد نبدّل له.
  const [pick, setPick] = useState<{ game: Game; choices: AccountChoice[]; busy: string | null } | null>(null);
  // نافذة الاختيار تنسحب من عنوانها داخل البرنامج.
  const [rememberPick, setRememberPick] = useState(false);
  // الحساب الافتراضي للعبة المفتوحة (وحساباتها) لبطاقة «الحساب» في صفحة اللعبة
  const [gameDefault, setGameDefault] = useState<number | null>(null);
  const [gameChoices, setGameChoices] = useState<AccountChoice[]>([]);
  const [pickOffset, setPickOffset] = useState({ x: 0, y: 0 });
  // null = لسا ما فحصنا، "pending" = انضاف وينتظر تسجيل خروج.
  const [canMeasure, setCanMeasure] = useState<boolean | "pending" | null>(null);
  /** الوضع اللي اختاره المستخدم. يبقى نفسه لما يتنقل بين الألعاب إذا اللعبة عندها هالوضع. */
  const [profileId, setProfileId] = useState<ProfileId | null>(null);
  const profile =
    preset?.profiles.find((p) => p.id === profileId) ??
    preset?.profiles.find((p) => p.id === autoApply.mode) ??
    preset?.profiles[0] ??
    null;
  // «مختبرة» تنعامل مثل الجودة في التطبيق التلقائي.
  const applyMode = profile?.id === "performance" ? "performance" : "quality";
  const [pending, setPending] = useState<{ path: string; name: string } | null>(null);
  const [query, setQuery] = useState("");
  /** يفتح صفحة لعبة من اقتراحات البحث. */
  function openSuggestion(id: string) {
    setQuery("");
    setView("home");
    setSelectedId(id);
  }
  // الفلاتر والترتيب تنحفظ وترجع كل ما يفتح البرنامج.
  const saved = remembered();
  const [platform, setPlatform] = useState<Platform | "all">(saved.platform ?? "all");
  const [bucket, setBucket] = useState<DurationBucket | null>(saved.bucket ?? null);
  const [status, setStatus] = useState<Status | null>(saved.status ?? null);
  const [owned, setOwned] = useState<"mine" | "family" | null>(saved.owned ?? null);
  const [sort, setSort] = useState<Sort>(saved.sort ?? "name");
  useEffect(() => {
    try {
      localStorage.setItem(VIEW_KEY, JSON.stringify({ platform, bucket, status, owned, sort }));
    } catch {
      // بدون تخزين: الفلاتر ترجع للأصل المرة الجاية.
    }
  }, [platform, bucket, status, owned, sort]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [selectedFree, setSelectedFree] = useState<FreeGame | null>(null);
  const selectedIdRef = useRef<string | null>(null);
  selectedIdRef.current = selectedId;
  // صفحة اللعبة: أي تبويب مفتوح. يرجع «نظرة عامة» مع كل لعبة جديدة.
  const [gameTab, setGameTab] = useState<GameTab>("overview");
  useEffect(() => {
    setGameTab("overview");
  }, [selectedId]);
  const loadSaves = (id: string) => {
    if (!api.inApp) {
      setSaves({ locations: ["C:\\Steam\\userdata\\1\\870780\\remote"], backups: [{ when: Date.now() / 1000 - 3600, bytes: 2_400_000 }], folder: "x" });
      return;
    }
    setSaves("loading");
    api.saveInfo(id).then(setSaves, () => setSaves(null));
  };
  useEffect(() => {
    if (selectedId) loadSaves(selectedId);
    else setSaves(null);
  }, [selectedId]);
  // الرئيسية أو صفحة الإحصائيات.
  const [view, setView] = useState<"home" | "stats" | "wishlist" | "policy">("home");
  // «السياسة»: من رابط تحت الرئيسية، أو الإعدادات، أو أيقونة جنب الساعة
  useEffect(() => {
    const open = () => {
      setSelectedId(null);
      setView("policy");
    };
    window.addEventListener("mesh-open-policy", open);
    return () => window.removeEventListener("mesh-open-policy", open);
  }, []);
  // ضغطت إشعار: نروح للعبة أو لقائمة الرغبات
  const [wishOpen, setWishOpen] = useState<{ id: string; n: number } | null>(null);
  useEffect(() => {
    const go = (open: api.NotificationOpen | null) => {
      if (!open) return;
      // استلمناه: نمسح المحفوظ عشان ما يتكرر لما تنفتح الواجهة مرة ثانية
      api.takeNotificationOpen().catch(() => {});
      setShowSettings(false);
      if (open.kind === "game") {
        setQuery("");
        setView("home");
        setSelectedId(open.id);
      } else if (open.kind === "policy") {
        setSelectedId(null);
        setView("policy");
      } else if (open.kind === "wishlist") {
        setView("wishlist");
        if (open.id) setWishOpen({ id: open.id, n: Date.now() });
      } else {
        setView("home");
      }
    };
    api.takeNotificationOpen().then(go, () => {});
    return api.onNotificationOpen(go);
  }, []);
  // قائمة الرغبات: الأسعار المحفوظة، وتتحدث في الخلفية.
  const [wish, setWish] = useState<WishState | null>(null);
  useEffect(() => {
    if (!api.inApp) return;
    api.wishlistState().then(setWish, () => {});
    return api.onWishlistUpdated(() => api.wishlistState().then(setWish, () => {}));
  }, []);
  const saleCount = wish ? wish.items.filter((i) => onSale(i, selectedStores(wish.settings), wish.rates)).length : 0;
  // «فاجئني»: اللعبة اللي تطلع في البانر (n يتغير كل ضغطة حتى لو طلعت نفس اللعبة).
  const [surprise, setSurprise] = useState<{ id: string; n: number } | null>(null);
  // لعبة Epic قاعدة تشتغل: Epic يتأكد من الدخول والتحديثات قبل ما يشغلها، فنوريك إنه شغال.
  const [launching, setLaunching] = useState<Launching | null>(null);
  // ترتيب أزرار الشريط فوق وإخفاؤها (يتذكرها).
  const [toolbar, setToolbar] = useState<{ order: ToolId[]; hidden: ToolId[] }>(() => {
    try {
      const saved = JSON.parse(localStorage.getItem("mesh-toolbar") ?? "") as { order: ToolId[]; hidden: ToolId[] };
      const order = saved.order.filter((id) => TOOL_IDS.includes(id));
      let hidden = saved.hidden.filter((id) => TOOL_IDS.includes(id));
      // نقل «أضف لعبة» افتراضياً للإعدادات مرة وحدة عشان الشريط العلوي يصير أوسع وأرتب (ويقدر يرجّعه من الإعدادات لو بغى).
      if (!localStorage.getItem("m-migrated-add-tool")) {
        if (!hidden.includes("add")) hidden = [...hidden, "add"];
        localStorage.setItem("m-migrated-add-tool", "1");
      }
      return { order: [...order, ...TOOL_IDS.filter((id) => !order.includes(id))], hidden };
    } catch {
      try {
        localStorage.setItem("m-migrated-add-tool", "1");
      } catch {
        // بدون تخزين
      }
      return { order: TOOL_IDS, hidden: ["add"] };
    }
  });
  useEffect(() => {
    try {
      localStorage.setItem("mesh-toolbar", JSON.stringify(toolbar));
    } catch {
      // بدون تخزين: يرجع للأصل المرة الجاية.
    }
  }, [toolbar]);
  const moveTool = (id: ToolId, dir: number) =>
    setToolbar((t) => {
      const order = [...t.order];
      const i = order.indexOf(id);
      const j = i + dir;
      if (j < 0 || j >= order.length) return t;
      [order[i], order[j]] = [order[j], order[i]];
      return { ...t, order };
    });
  // الثيم: ألوان البرنامج (يتذكره).
  const [theme, setThemeState] = useState<string>(() => {
    try {
      const saved = localStorage.getItem("mesh-theme") ?? "default";
      return THEMES.some((t) => t.id === saved) ? saved : "default";
    } catch {
      return "default";
    }
  });
  const [themeOpen, setThemeOpen] = useState(false);
  const setTheme = (id: string) => {
    setThemeState(id);
    try {
      localStorage.setItem("mesh-theme", id);
    } catch {
      // بدون تخزين.
    }
  };
  useEffect(() => applyTheme(theme), [theme]);
  // لون التمييز لثيم M Launcher الأساسي (4 ألوان: أزرق / زمردي / جمري / بنفسجي). الافتراضي بنفسجي يناسب الأيقونة.
  const [accent, setAccentState] = useState<AccentId>(() => {
    try {
      const saved = localStorage.getItem("m-accent") as AccentId | null;
      return saved && ACCENTS.some((a) => a.id === saved) ? saved : "violet";
    } catch {
      return "violet";
    }
  });
  const setAccent = (id: AccentId) => {
    setTheme("default");
    setAccentState(id);
    try {
      localStorage.setItem("m-accent", id);
    } catch {
      // بدون تخزين.
    }
  };
  useEffect(() => applyAccent(accent), [accent]);
  // ملفات الحفظ للعبة المفتوحة: وين تحفظ ونسخها. "loading" وقت الجلب.
  const [saves, setSaves] = useState<SaveInfo | null | "loading">(null);
  const [savesBusy, setSavesBusy] = useState(false);
  // قبل اللعب وبعده (خطة الطاقة والبرامج) ونسخ الحفظ.
  const [sessionSettings, setSessionSettingsState] = useState<SessionSettings>({ backupSaves: true, powerPlan: false, closeApps: [] });
  const [closeAppsText, setCloseAppsText] = useState("");
  // البرامج اللي تختار منها (null = لسا ما جبناها).
  const [apps, setApps] = useState<AppChoice[] | null>(null);
  const toggleApp = (exe: string) => {
    const has = sessionSettings.closeApps.some((a) => a.toLowerCase() === exe);
    const closeApps = has ? sessionSettings.closeApps.filter((a) => a.toLowerCase() !== exe) : [...sessionSettings.closeApps, exe];
    setCloseAppsText(closeApps.join(", "));
    updateSession({ ...sessionSettings, closeApps });
  };
  useEffect(() => {
    if (!api.inApp) return;
    api.getSessionSettings().then((s) => {
      setSessionSettingsState(s);
      setCloseAppsText(s.closeApps.join(", "));
    }, () => {});
  }, []);
  function updateSession(next: SessionSettings) {
    setSessionSettingsState(next);
    if (api.inApp) api.setSessionSettings(next).catch((e) => setNotice(String(e)));
  }
  // أكثر الألعاب لعباً في Steam (صف في الرئيسية).
  const [topGames, setTopGames] = useState<TopGame[]>([]);
  // روابط صور Steam الصحيحة لكل ألعاب Steam (مكتبتك والأكثر لعباً). أول مرة تنجاب، بعدها محفوظة أسبوعين.
  const [, setArtTick] = useState(0);
  const artIds = useMemo(
    () => [...games.filter((g) => g.platform === "steam").map((g) => g.platformId), ...topGames.map((t) => t.appId)].join(","),
    [games, topGames],
  );
  useEffect(() => {
    if (artIds) api.loadSteamArt(artIds.split(",")).then((changed) => changed && setArtTick((t) => t + 1));
  }, [artIds]);
  useEffect(() => {
    if (!api.inApp) {
      setTopGames([
        { rank: 1, appId: "730", name: "Counter-Strike 2", peak: 1221105, lastWeekRank: 1 },
        { rank: 2, appId: "570", name: "Dota 2", peak: 728011, lastWeekRank: 2 },
        { rank: 3, appId: "2767030", name: "Marvel Rivals", peak: 152000, lastWeekRank: 5 },
      ]);
      return;
    }
    api.steamTopGames().then(setTopGames, () => {});
  }, []);
  // ألعاب Epic المجانية (صف في الرئيسية).
  const [freeGames, setFreeGames] = useState<FreeGame[]>([]);
  useEffect(() => {
    if (!api.inApp) {
      setFreeGames([
        { title: "Bread and Fred", url: "https://store.epicgames.com/p/bread-and-fred-1db362", image: null, starts: "2026-11-26T16:00:00.000Z", ends: "2026-12-03T16:00:00.000Z", now: false },
        { title: "Hades", url: "https://store.epicgames.com/p/hades", image: null, starts: "2026-11-19T16:00:00.000Z", ends: "2026-11-26T16:00:00.000Z", now: true },
      ]);
      return;
    }
    api.epicFreeGames().then(setFreeGames, () => {});
    return api.onFreeGamesUpdated(() => {
      api.epicFreeGames().then(setFreeGames, () => {});
    });
  }, []);
  // المخفية وقوائمك.
  const [collections, setCollections] = useState<Collections>({ hidden: [], lists: [] });
  useEffect(() => {
    if (api.inApp) api.getCollections().then(setCollections, () => {});
  }, []);
  function updateCollections(next: Collections) {
    setCollections(next);
    if (api.inApp) api.saveCollections(next).catch((e) => setNotice(String(e)));
  }
  // Esc يرجع من صفحة اللعبة أو الإحصائيات أو «عندي ساعتين؟». والأسهم و / من keyboardNav.
  useEffect(() => installKeyboardNav(), []);
  // يد التحكم، و LB/RB تقلب بين الرئيسية وقائمة الرغبات والإحصائيات
  useEffect(() => installGamepad(), []);
  useEffect(() => {
    const pages = ["home", "wishlist", "stats"] as const;
    const onPage = (e: Event) => {
      const step = (e as CustomEvent<number>).detail;
      setSelectedId(null);
      setSelectedFree(null);
      setBudget(null);
      setView((v) => pages[(pages.indexOf(v as (typeof pages)[number]) + step + pages.length) % pages.length]);
    };
    window.addEventListener("mesh-page", onPage);
    return () => window.removeEventListener("mesh-page", onPage);
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || document.querySelector(".dialog, .wr")) return;
      setSelectedId(null);
      setSelectedFree(null);
      setView("home");
      setBudget(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const [notice, setNotice] = useState<string | null>(null);
  // النت: لما يفصل نعرض شريط واحد بدل أخطاء متفرقة، والصفحات تعرض آخر شي محفوظ.
  const [online, setOnline] = useState(() => navigator.onLine);
  const [offlineSince, setOfflineSince] = useState<number | null>(() => (navigator.onLine ? null : Date.now()));
  useEffect(() => {
    const up = () => {
      setOnline(true);
      setOfflineSince(null);
      setNotice(tr("رجع النت ✓ أحدّث البيانات.", "You're back online ✓ Updating."));
      // قائمة الرغبات تتحدث لو قديمة، والمكتبة تشيك المتاجر
      if (api.inApp) api.refreshWishlist(false).catch(() => {});
    };
    const down = () => {
      setOnline(false);
      setOfflineSince(Date.now());
    };
    window.addEventListener("online", up);
    window.addEventListener("offline", down);
    return () => {
      window.removeEventListener("online", up);
      window.removeEventListener("offline", down);
    };
  }, []);
  // بدون نت: رسائل «ما قدرت أوصل للإنترنت» ما تطلع (الشريط فوق يكفي)
  useEffect(() => {
    if (!online && notice && /ما قدرت أوصل للإنترنت|Couldn't reach the internet|Failed to fetch|NetworkError/i.test(notice)) setNotice(null);
  }, [online, notice]);

  useEffect(() => {
    if (!notice) return;
    const t = setTimeout(() => setNotice(null), 2500);
    return () => clearTimeout(t);
  }, [notice]);

  /** يجيب مدد الألعاب اللي ما عندها. يشتغل بدون أي إعداد (HowLongToBeat). */
  async function fetchDurations() {
    if (!api.inApp) return;
    api.igdbReady().then(setHasKeys, () => {});
    setFetching(true);
    try {
      setGames(await api.refreshDurations());
    } catch (e) {
      setNotice(String(e));
    } finally {
      setFetching(false);
    }
  }

  async function rescan() {
    if (!api.inApp) return;
    setScanning(true);
    try {
      setGames(await api.scanLibrary());
      if (api.inApp) api.wishlistState().then(setWish, () => {});
    } catch (e) {
      setNotice(String(e));
    } finally {
      setScanning(false);
    }
    // نشغّل جلب معلومات PCGamingWiki بالتوازي مع جلب المدد (بدون انتظار انتهاء المدد أولاً).
    api.refreshGameInfo().catch(() => {});
    await fetchDurations();
  }

  async function saveKeys() {
    setSavingKeys(true);
    try {
      await api.saveIgdbKeys(keys.id, keys.secret);
      setKeys({ id: "", secret: "" });
      setShowSettings(false);
      setNotice(tr("المفاتيح شغالة وانحفظت. أجيب المدد الحين.", "The keys work and are saved. Fetching lengths now."));
      await fetchDurations();
    } catch (e) {
      setNotice(String(e));
    } finally {
      setSavingKeys(false);
    }
  }

  async function removeKeys() {
    try {
      if (api.inApp) await api.clearIgdbKeys();
      setHasKeys(false);
      setNotice(tr("انحذفت المفاتيح من جهازك", "The keys were removed from this PC"));
    } catch (e) {
      setNotice(String(e));
    }
  }

  async function saveDuration(game: Game, story: number | null) {
    try {
      setGames(await api.setManualDuration(game.id, story));
      setEditHours(null);
      if (story === null) await fetchDurations();
    } catch (e) {
      setNotice(String(e));
    }
  }

  // أول ما يفتح: نحمّل كاش المكتبة مع آخر وقت لعب دقيق وساعات اللعب وصور Steam مع بعض بنفس الدفعة
  // عشان صف «كمّل لعبها» والبانر يبدأون دايماً من آخر لعبة فعلية (مو بترتيب الكاش القديم).
  useEffect(() => {
    if (!api.inApp) return;
    Promise.all([
      api.cachedLibrary().catch(() => [] as Game[]),
      api.lastPlayed().catch(() => ({} as Record<string, number>)),
      api.playtimes().catch(() => ({} as Record<string, number>)),
      api.preloadCachedSteamArt().catch(() => {}),
    ]).then(([cached, last, times]) => {
      if (Object.keys(last).length > 0) setLastTimes(last);
      if (Object.keys(times).length > 0) setPlayed(times);
      if (cached.length > 0) setGames((current) => (current.length ? current : cached));
    });
    rescan();
  }, []);

  async function startAdd() {
    if (!api.inApp) {
      setNotice(tr("إضافة لعبة تشتغل داخل البرنامج نفسه", "Adding a game works inside the app itself"));
      return;
    }
    try {
      const path = await api.pickGameExe();
      if (path) setPending({ path, name: await api.suggestGameName(path) });
    } catch (e) {
      setNotice(String(e));
    }
  }

  async function confirmAdd() {
    if (!pending) return;
    try {
      const game = await api.addExternalGame(pending.path, pending.name);
      setGames((list) => [...list, game]);
      setSelectedId(game.id);
      setPending(null);
    } catch (e) {
      setNotice(String(e));
    }
  }

  async function runDiagnosis(game: Game) {
    setDiagnosis("loading");
    try {
      setDiagnosis(api.inApp ? await api.diagnoseGame(game.id) : { ...MOCK_DIAGNOSIS, game: game.name });
    } catch (e) {
      setDiagnosis(null);
      setNotice(String(e));
    }
  }

  async function play(game: Game, from?: Platform) {
    if (!api.inApp) {
      setNotice(tr("التشغيل يشتغل داخل البرنامج نفسه", "Launching works inside the app itself"));
      return;
    }
    try {
      // لعبة Steam على أكثر من حساب (أو على حساب غير الداخل): المستخدم يختار.
      if (!from && game.platform === "steam") {
        const choices = await api.gameAccounts(game.id);
        // في حساب واحد بس: ما فيه شي تختاره، نبدّل له ونشغّل على طول.
        if (choices.length === 1 && !choices[0].active) {
          api.learnAccount(game.id, choices[0].account).catch(() => {});
          await switchQuietly(game, choices[0].account, choices[0].name);
          return;
        }
        // في أكثر من حساب بس اخترت له حساب افتراضي: نشغّله عليه بدون سؤال.
        if (choices.length > 1) {
          const preferred = await api.defaultAccount(game.id).catch(() => null);
          const chosen = choices.find((c) => c.account === preferred);
          if (chosen) {
            if (chosen.active) {
              await api.launchGame(game.id);
              watchSteamLaunch(game);
              setNotice(tr(`جاري تشغيل ${game.name} على ${chosen.name}.`, `Starting ${game.name} on ${chosen.name}.`));
            } else {
              await switchQuietly(game, chosen.account, chosen.name);
            }
            return;
          }
        }
        if (choices.length > 1 || (choices.length === 1 && !choices[0].active)) {
          setPickOffset({ x: 0, y: 0 });
          setRememberPick(false);
          setPick({ game, choices, busy: null });
          return;
        }
      }
      // لعبة Epic غير مثبتة: نفتح نافذة التحميل السريع داخل M Launcher (عبر Legendary) مع خيار القرص أو الفتح في Epic الرسمي.
      if (!from && !game.installed && game.platform === "epic") {
        if (disks.length === 0) {
          api.diskSpace().then(setDisks, () => {});
        }
        api.legendaryStatus().then(setLegendaryStatus, () => {});
        setEpicInstall(game);
        return;
      }
      if (!from && !game.installed) {
        const target = await api.switchNeeded(game.id);
        if (target && (await api.learnedAccount(game.id)) === target.account) {
          await switchQuietly(game, target.account, target.name);
          return;
        }
        if (target) {
          setSwitchAsk({ game, target, busy: false });
          return;
        }
      }
      await api.launchGame(game.id, from);
      if ((from ?? game.platform) === "epic" && game.installed) setLaunching({ name: game.name, since: Date.now(), store: "epic" });
      if ((from ?? game.platform) === "steam" && game.installed) watchSteamLaunch(game);
      setNotice(
        game.installed
          ? tr(`جاري تشغيل ${game.name}. بقيسها لحالي في الخلفية.`, `Starting ${game.name}. I'll measure it in the background.`)
          : tr(`جاري فتح تثبيت ${game.name} في المتجر…`, `Opening ${game.name} install in its store…`),
      );
    } catch (e) {
      setNotice(String(e));
    }
  }

  async function saveSteamKey() {
    if (!keyInput.trim()) return;
    setKeyBusy(true);
    try {
      await api.addSteamKey(keyInput.trim());
      setKeyInput("");
      setKeyCount(await api.steamKeysCount());
      setNotice(tr("المفتاح شغال وانحفظ. أجيب قوائم الحسابات من Steam الحين.", "The key works and is saved. Fetching account lists from Steam now."));
      // القوائم تنجاب في الخلفية؛ نحدّث حالة الحسابات بعد شوي.
      setTimeout(() => api.steamAccounts().then(setAccounts, () => {}), 15000);
    } catch (e) {
      setNotice(String(e));
    } finally {
      setKeyBusy(false);
    }
  }

  /** بعد «العب» للعبة Steam: شريط فوق يقول هل Steam يحدّثها (ونسبته) أو قاعد يشغّلها، ويختفي أول ما تشتغل. */
  function watchSteamLaunch(game: Game) {
    if (game.platform !== "steam" || !game.installed) return;
    setLaunching({ name: game.name, since: Date.now(), store: "steam", appId: game.platformId });
  }

  /** تبديل بدون سؤال لحساب اتعلمناه (اللعبة في حساب واحد بس). */
  async function switchQuietly(game: Game, account: number, name: string) {
    setNotice(tr(`${game.name} على حساب ${name} بس. أبدّل له وأشغّلها…`, `${game.name} is only on ${name}. Switching and starting it…`));
    try {
      await api.switchAndLaunch(game.id, account);
      watchSteamLaunch(game);
      setNotice(tr(`بدّلت لـ ${name} وشغّلت ${game.name}.`, `Switched to ${name} and started ${game.name}.`));
    } catch (e) {
      setNotice(String(e));
    }
  }

  async function choose(choice: AccountChoice) {
    if (!pick) return;
    const game = pick.game;
    // «خلّه الافتراضي لهذي اللعبة»
    if (rememberPick && pick.choices.length > 1) {
      api.setDefaultAccount(game.id, choice.account).catch(() => {});
      setGameDefault(choice.account);
    }
    try {
      if (choice.active) {
        setPick(null);
        await api.launchGame(game.id);
        watchSteamLaunch(game);
        setNotice(tr(`جاري تشغيل ${game.name} على ${choice.name}.`, `Starting ${game.name} on ${choice.name}.`));
        return;
      }
      setPick({ ...pick, busy: choice.name });
      await api.switchAndLaunch(game.id, choice.account);
      watchSteamLaunch(game);
      // في حساب واحد بس: نتعلمه، والمرة الجاية نبدّل بدون سؤال. أكثر من حساب: نسأل كل مرة.
      if (pick.choices.length === 1) api.learnAccount(game.id, choice.account).catch(() => {});
      setNotice(tr(`بدّلت لـ ${choice.name} وشغّلت ${game.name}.`, `Switched to ${choice.name} and started ${game.name}.`));
    } catch (e) {
      setNotice(String(e));
    } finally {
      setPick(null);
    }
  }

  async function confirmSwitch() {
    if (!switchAsk) return;
    setSwitchAsk({ ...switchAsk, busy: true });
    try {
      await api.switchAndLaunch(switchAsk.game.id, switchAsk.target.account);
      api.learnAccount(switchAsk.game.id, switchAsk.target.account).catch(() => {});
      setNotice(tr(`بدّلت لـ ${switchAsk.target.name} وشغّلت ${switchAsk.game.name}.`, `Switched to ${switchAsk.target.name} and started ${switchAsk.game.name}.`));
    } catch (e) {
      setNotice(String(e));
    } finally {
      setSwitchAsk(null);
    }
  }

  async function rename(game: Game, name: string) {
    try {
      if (api.inApp) {
        setGames(await api.renameGame(game.id, name));
        // المدة والغلاف بالاسم الجديد
        api.refreshDurations().then(setGames, () => {});
      } else {
        setGames((list) => list.map((g) => (g.id === game.id ? { ...g, name } : g)));
      }
      setNotice(tr(`صار اسمها «${name}». أجيب غلافها ومدتها…`, `Renamed to «${name}». Getting its cover and length…`));
    } catch (e) {
      setNotice(String(e));
    }
  }

  async function remove(game: Game) {
    try {
      if (api.inApp) await api.removeGame(game.id);
      setGames((list) => list.filter((g) => g.id !== game.id));
      setSelectedId(null);
    } catch (e) {
      setNotice(String(e));
    }
  }

  // الألعاب مع وقت آخر لعب كامل (تاريخ ووقت) بدل اليوم بس.
  const timed = useMemo(
    () =>
      games.map((g) => {
        const secs = lastTimes[g.id];
        if (!secs) return g;
        // وقت Steam الدقيق يغلب تاريخ ملف التثبيت (التحديثات ممكن تغيّر التاريخ بدون لعب).
        return { ...g, lastPlayed: new Date(secs * 1000).toISOString() };
      }),
    [games, lastTimes],
  );

  const deferredQuery = useDeferredValue(query);
  const hiddenSet = useMemo(() => new Set(collections.hidden), [collections.hidden]);
  const visible = useMemo(() => {
    const q = deferredQuery.trim().toLowerCase();
    const test = bucket ? BUCKETS.find((b) => b.id === bucket)!.test : null;
    const list = timed.filter((g) => {
      if (q && !g.name.toLowerCase().includes(q)) return false;
      if (
        platform !== "all" &&
        g.platform !== platform &&
        !g.alternatives.some((a) => a.platform === platform)
      ) {
        return false;
      }
      if (status === "installed" && !g.installed) return false;
      if (status === "notInstalled" && g.installed) return false;
      // المخفية ما تطلع إلا بفلترها.
      if ((status === "hidden") !== hiddenSet.has(g.id)) return false;
      if (owned === "mine" && g.ownership !== "mine") return false;
      if (owned === "family" && g.ownership !== "family" && g.ownership !== "unsure") return false;
      if (test && (g.timeToBeat.story === null || !test(g.timeToBeat.story))) return false;
      return true;
    });
    return list.sort((a, b) => {
      if (sort === "shortest") {
        return (a.timeToBeat.story ?? Infinity) - (b.timeToBeat.story ?? Infinity);
      }
      if (sort === "lastPlayed") {
        return (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? "");
      }
      if (sort === "mostPlayed") {
        return (played[b.id] ?? 0) - (played[a.id] ?? 0);
      }
      return AR_SORT.compare(a.name, b.name);
    });
  }, [timed, deferredQuery, platform, bucket, status, owned, sort, played, hiddenSet]);

  // ملف خرب ورجع من آخر نسخة سليمة: نقول لك (نشيك كل دقيقتين).
  useEffect(() => {
    if (!api.inApp) return;
    const check = () =>
      api.recoveredFiles().then((files) => {
        if (files.length > 0) setNotice(tr(`لقيت ملف خربان (${files.join("، ")}) ورجّعته من آخر نسخة سليمة.`, `Found a damaged file (${files.join(", ")}) and restored its last good copy.`));
      }, () => {});
    const first = setTimeout(check, 8000);
    const t = setInterval(check, 120_000);
    return () => {
      clearTimeout(first);
      clearInterval(t);
    };
  }, []);

  // وقت اللعب والتنزيلات: تتحدث لما تتغير المكتبة فعلياً (عدد الألعاب أو المثبّتة)، مو مع كل دفعة مدد.
  const installedCount = useMemo(() => games.filter((g) => g.installed).length, [games]);
  useEffect(() => {
    if (api.inApp && games.length > 0) {
      api.playtimes().then(setPlayed, () => {});
      api.lastPlayed().then(setLastTimes, () => {});
      api.storeDownloads().then(setDownloads, () => {});
      api.installedTimes().then(setInstalledAt, () => {});
    }
  }, [games.length, installedCount]);

  const budgetHours = Math.max(0.5, Number(budget) || 0.5);
  const timePlan = useMemo(
    () => (budget === null ? null : planFor(timed, budgetHours)),
    [timed, budget, budgetHours],
  );
  // الألعاب اللي تحبها (من «ألعاب أحبها»): تتقدّم شوي في «اقتراحي لك».
  const [loves, setLoves] = useState<Set<string>>(new Set());
  useEffect(() => {
    if (budget === null || !api.inApp) return;
    api.radarState().then((r) => setLoves(new Set(r.loves.loves.map(([id]) => id))), () => {});
  }, [budget === null]);
  const timePicks = useMemo(
    () => (budget === null ? [] : picksFor(timed, budgetHours, played, loves)),
    [timed, budget, budgetHours, played, loves],
  );


  // بطاقات «عندي ساعتين»: ضغطة تفتح التفاصيل، ضغطتين تشغّل.
  const planTile = (g: Game) => (
    <Tile
      key={g.id}
      game={g}
      current={g.id === selectedId}
      download={downloads[g.id]}
      onClick={() => {
        setSelectedId(g.id === selectedId ? null : g.id);
        setEditHours(null);
      }}
      onPlay={() => play(g)}
    />
  );

  const selected = games.find((g) => g.id === selectedId) ?? null;
  // آخر مرة لعبتها، كتاريخ مقروء (بالميلادي).
  const selectedLast = (() => {
    const iso = timed.find((g) => g.id === selectedId)?.lastPlayed;
    if (!iso) return null;
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return null;
    return date.toLocaleDateString(lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB", { day: "numeric", month: "long", year: "numeric" });
  })();
  const homeGames = useMemo(() => timed.filter((g) => !collections.hidden.includes(g.id)), [timed, collections.hidden]);
  const listShelves = useMemo(
    () =>
      collections.lists.map((l) => ({
        id: l.id,
        name: l.name,
        games: l.games.map((id) => timed.find((g) => g.id === id)).filter((g): g is Game => !!g),
      })),
    [collections.lists, timed],
  );

  /** «فاجئني»: لعبة عشوائية مثبتة (مو مخفية) غير اللي في البانر الحين. */
  function surpriseMe() {
    const pool = homeGames.filter((g) => g.installed && g.id !== surprise?.id);
    if (pool.length === 0) {
      setNotice(tr("ما فيه ألعاب مثبتة أختار منها.", "No installed games to pick from."));
      return;
    }
    const pick = pool[Math.floor(Math.random() * pool.length)];
    setSelectedId(null);
    setView("home");
    setBudget(null);
    setSurprise({ id: pick.id, n: Date.now() });
    setNotice(tr(`وش رايك في ${pick.name}؟`, `How about ${pick.name}?`));
  }

  // المراقب لقى ألعاب جديدة: نحدّث الشبكة.
  useEffect(
    () =>
      api.onLaunchedInstead((name, platform, error) => {
        const store = PLATFORM_LABEL[platform as Platform] ?? platform;
        setNotice(
          error
            ? tr(`Steam رفض ${name}، وما قدرت أشغلها من ${store}: ${error}`, `Steam refused ${name}, and it couldn't start from ${store}: ${error}`)
            : tr(`Steam رفض ${name} (الرخصة مو متاحة لهالحساب)، فشغّلتها من ${store}.`, `Steam refused ${name} (the license isn't available to this account), so I started it from ${store}.`),
        );
      }),
    [],
  );
  useEffect(
    () =>
      api.onAutoApplied((_id, name, changes) => {
        const list = changes.map((c) => `${c.label}: ${c.fromName || c.from} → ${c.toName || c.to}`).join("، ");
        setNotice(tr(`طبّقت على ${name}: ${list}. العبها والبرنامج يقيس الفرق.`, `Applied to ${name}: ${list}. Play it and the launcher measures the difference.`));
        setPlanTick((t) => t + 1);
      }),
    [],
  );
  useEffect(
    () =>
      api.onNeedsSwitch((id, target) => {
        api.cachedLibrary().then((list) => {
          const game = list.find((g) => g.id === id);
          if (!game) return;
          api.learnedAccount(id).then(
            (learned) => (learned === target.account ? switchQuietly(game, target.account, target.name) : setSwitchAsk({ game, target, busy: false })),
            () => setSwitchAsk({ game, target, busy: false }),
          );
        }, () => {});
      }),
    [],
  );
  // تنزيل أو تحديث خلص: نحدّث العلامات (الإشعار طلع من ويندوز).
  useEffect(
    () =>
      api.onStoreFinished(() => {
        api.storeDownloads().then(setDownloads, () => {});
        api.cachedLibrary().then(setGames, () => {});
      }),
    [],
  );
  useEffect(
    () =>
      api.onSavesBackedUp((id) => {
        if (id === selectedIdRef.current) loadSaves(id);
      }),
    [],
  );
  useEffect(
    () =>
      api.onLibraryChanged((added) => {
        api.cachedLibrary().then((list) => {
          setGames(list);
          if (added > 0) setNotice(tr("لقيت لعبة جديدة وأضفتها", "Found a new game and added it"));
        }, () => {});
        api.wishlistState().then(setWish, () => {});
      }),
    [],
  );

  // لما يخلص قياس في الخلفية: نبلّغ، ونحدّث اللوحة إذا هي نفس اللعبة. (ينركب مرة وحدة بس.)
  const gamesRef = useRef(games);
  gamesRef.current = games;
  useEffect(
    () =>
      api.onMeasurementDone((id, error) => {
        setMeasureNext((list) => list.filter((g) => g !== id));
        const name = gamesRef.current.find((g) => g.id === id)?.name ?? tr("اللعبة", "the game");
        setNotice(error ? tr(`ما قدرت أقيس ${name}: ${error}`, `Couldn't measure ${name}: ${error}`) : tr(`خلص قياس ${name}. افتح لوحتها تشوف النتيجة.`, `Finished measuring ${name}. Open its panel to see the result.`));
        if (!error && id === selectedIdRef.current) {
          api.gameMeasurements(id).then(setMeasured, () => {});
          api.gamePreset(id).then(setPreset, () => {});
        }
      }),
    [],
  );

  // خطة التطبيق على ملف اللعبة: تتحدث مع اللعبة والوضع (جودة/أداء) وبعد كل قياس جديد.
  useEffect(() => {
    setApplyPlan(null);
    setApplyMsg(null);
    // في المتصفح: خطة تجريبية (طبّقت الإعدادات يوم 15) عشان تبان العلامة على سجل الأداء
    if (!api.inApp && selectedId) setApplyPlan({ file: null, changes: [], note: "", backedUp: true, result: null, appliedOn: "2026-11-15" });
    if (!api.inApp || !selectedId) return;
    let current = true;
    api.settingsPlan(selectedId, applyMode).then(
      (plan) => current && setApplyPlan(plan),
      () => {},
    );
    setOtherModeChanges(0);
    api.settingsPlan(selectedId, applyMode === "quality" ? "performance" : "quality").then(
      (plan) => current && setOtherModeChanges(plan.changes.length),
      () => {},
    );
    return () => {
      current = false;
    };
  }, [selectedId, applyMode, measured.length, planTick]);

  function switchLang(next: "ar" | "en") {
    if (next === lang) return;
    const done = () => saveLang(next);
    if (api.inApp) api.setLanguage(next).then(done, done);
    else done();
  }

  async function runApply(restore: boolean) {
    if (!selectedId) return;
    setApplyBusy(true);
    try {
      if (restore) {
        await api.restoreSettings(selectedId);
        setApplyMsg(tr("رجعت إعداداتك الأصلية.", "Your original settings are back."));
      } else {
        await api.applySettings(selectedId, applyMode);
        setApplyMsg(tr("تم. شغّل اللعبة والبرنامج يقيسها من جديد ويقارن.", "Done. Play the game and the launcher will measure it again and compare."));
      }
      setApplyPlan(await api.settingsPlan(selectedId, applyMode));
    } catch (e) {
      setApplyMsg(String(e));
    } finally {
      setApplyBusy(false);
    }
  }

  // مواصفات الجهاز مرة وحدة، والإعدادات المقترحة كل ما تتغير اللعبة المختارة.
  useEffect(() => {
    if (!api.inApp) return;
    api.deviceInfo().then(setDevice, () => {});
    api.getAutostart().then(setAutostartState, () => {});
    api.getAutoApply().then(setAutoApplyState, () => {});
    api.getMeasureMode().then((m) => setMeasureOnce(m.once), () => {});
    api.measureRequests().then(setMeasureNext, () => {});
    api.measurePermission().then(setCanMeasure, () => {});
    api.steamAccounts().then(setAccounts, () => {});
    api.switcherMode().then(setAllSwitcher, () => {});
    api.steamKeysCount().then(setKeyCount, () => {});
  }, []);

  useEffect(() => {
    setPreset(null);
    setEstimate(null);
    if (!selectedId) return;
    setMeasured([]);
    if (api.inApp) api.estimateGame(selectedId).then(setEstimate, () => {});
    if (api.inApp) api.gameMeasurements(selectedId).then(setMeasured, () => {});
    // في المتصفح (بدون البرنامج): جلسات تجريبية عشان نشوف سجل الأداء
    else
      setMeasured(
        [118, 121, 119, 138, 144, 142].map((fps, i) => ({
          date: `2026-11-${String(10 + i * 2).padStart(2, "0")}`,
          exe: "game.exe",
          seconds: 1800,
          frames: 200000,
          fpsAvg: fps,
          fpsLow1: Math.round(fps * 0.62),
          gpuBusy: 0.93,
          limit: "gpu" as const,
          stuttersPerMin: 0.4,
        })),
      );
    if (!api.inApp) {
      setPreset(MOCK_PRESETS[selectedId] ?? null);
      return;
    }
    let current = true;
    api.gamePreset(selectedId).then(
      (found) => current && setPreset(found),
      () => {},
    );
    return () => {
      current = false;
    };
  }, [selectedId]);

  // أزرار الشريط فوق: ترتيبها وإظهارها من الإعدادات (زر الإعدادات والثيم ثابتين).
  const toolButtons = toolbarButtons({ budget, setBudget, surpriseMe, view, setView, hasSelected: !!selected, setSelectedId, saleCount, startAdd, scanning, rescan });

  const filtersBlock = (
    <Filters {...{ games, platform, setPlatform, bucket, setBucket, status, setStatus, hiddenCount: collections.hidden.length, owned, setOwned, sort, setSort }} />
  );

  // اقتراحات البحث وأنت داخل صفحة لعبة (أو الإحصائيات/القائمة): أول 6 ألعاب تطابق اللي تكتبه
  const suggestions = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q || (view === "home" && !selected)) return [];
    const simple = (t: string) => t.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
    const wanted = simple(q);
    return games
      .filter((g) => g.name.toLowerCase().includes(q) || simple(g.name).includes(wanted))
      .sort((a, b) => Number(b.installed) - Number(a.installed) || Number(simple(b.name).startsWith(wanted)) - Number(simple(a.name).startsWith(wanted)) || a.name.localeCompare(b.name))
      .slice(0, 6);
  }, [query, games, view, selected]);

  // الحسابات اللي فيها اللعبة المفتوحة، والافتراضي (لبطاقة «الحساب الافتراضي»)
  useEffect(() => {
    if (!selected || selected.platform !== "steam" || !api.inApp) {
      setGameChoices([]);
      setGameDefault(null);
      return;
    }
    api.gameAccounts(selected.id).then(setGameChoices, () => setGameChoices([]));
    api.defaultAccount(selected.id).then(setGameDefault, () => setGameDefault(null));
  }, [selected?.id]);

  const gameAside = selected && (
    <GameAside
      {...{ selected, gameChoices, gameDefault, setGameDefault, setNotice, played, selectedLast, editHours, setEditHours, saveDuration, saves, savesBusy, setSavesBusy, loadSaves, sessionSettings, remove, rename }}
    />
  );

  const gamePerformance = selected && <GamePerformance {...{ applyBusy, applyMode, applyMsg, applyPlan, device, estimate, measureNext, measureOnce, measured, otherModeChanges, preset, profile, runApply, runDiagnosis, selected, setMeasureNext, setNotice, setProfileId }} />;

  return (
    <div className="app">
      <TitleBar iconSrc={appIconFor(theme, accent)} />
      <header className="topbar nh-top">
        <Greeting games={games} />
        {launching && <LaunchingPill launching={launching} setLaunching={setLaunching} />}
        <div className="search">
          <Icon name="search" className="tb" />
          <input
            type="search"
            placeholder={tr("ابحث في مكتبتك… (Elden Ring)", "Search your library… (Elden Ring)")}
            aria-label={tr("بحث", "Search")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              // داخل صفحة لعبة (أو الإحصائيات/القائمة): Enter يفتح أول نتيجة، Esc يمسح
              if (e.key === "Escape") setQuery("");
              if (e.key === "Enter" && suggestions.length > 0) openSuggestion(suggestions[0].id);
            }}
          />
          {!query && <kbd className="search-kbd" aria-hidden="true">/</kbd>}
          {suggestions.length > 0 && (
            <div className="search-suggest" role="listbox">
              {suggestions.map((g) => (
                <button key={g.id} type="button" role="option" className="search-hit" onClick={() => openSuggestion(g.id)}>
                  <span className="search-hit-art">
                    <Poster game={g} />
                  </span>
                  <span className="search-hit-text">
                    <strong dir="auto">{g.name}</strong>
                    <small>
                      {PLATFORM_LABEL[g.platform] ?? g.platform}
                      {g.installed ? tr(" · مثبتة", " · installed") : ""}
                    </small>
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="nh-tools">
          {/* أزرارك (ترتّبها وتخفيها من الإعدادات) في مجموعة، والثيم والإعدادات في مجموعة لحالها */}
          <div className="nh-toolgroup">
            {toolbar.order
              .filter((id) => !toolbar.hidden.includes(id))
              .map((id) => (
                <Fragment key={id}>{toolButtons[id]}</Fragment>
              ))}
          </div>
          <div className="nh-toolgroup system">
            {badges.length > 0 && (() => {
              const activeBadge = badges.find((b) => b.active) ?? badges[0];
              const q = accountQuery.trim().toLowerCase();
              const filteredBadges = q ? badges.filter((b) => b.name.toLowerCase().includes(q)) : badges;
              const activeAvatar = api.localImage(activeBadge.avatar);
              const rankGames = availableRankGames(badges);
              const effectiveRankGame = rankGame === "auto" || rankGames.includes(rankGame) ? rankGame : "auto";
              return (
                <div className="nh-acc-menu" ref={accountMenuRef}>
                  <button
                    type="button"
                    className={accountMenuOpen ? "nh-acc-btn open" : "nh-acc-btn"}
                    aria-label={tr("تبديل حساب Steam", "Switch Steam account")}
                    title={tr(`${activeBadge.name} — اضغط لتبديل حساب Steam`, `${activeBadge.name} — click to switch Steam account`)}
                    onClick={() => {
                      setThemeOpen(false);
                      setAccountMenuOpen((o) => !o);
                    }}
                  >
                    <span className="nh-acc-av">
                      {activeAvatar ? <img src={activeAvatar} alt="" /> : <span>{activeBadge.name.slice(0, 1).toUpperCase()}</span>}
                      <i className="nh-acc-dot" aria-hidden="true" />
                    </span>
                  </button>
                  {accountMenuOpen && (
                    <div className="nh-acc-pop" role="dialog" aria-label={tr("حسابات Steam", "Steam accounts")}>
                      <div className="nh-acc-head">
                        <strong>{tr("حسابات Steam", "Steam accounts")}</strong>
                        <small>{q ? `${filteredBadges.length} / ${badges.length}` : tr(`${badges.length} حساب`, `${badges.length} accounts`)}</small>
                      </div>
                      {showRanks && rankGames.length > 1 && (
                        <div className="nh-acc-games" role="tablist" aria-label={tr("لعبة الرانك", "Rank game")}>
                          <button
                            type="button"
                            className={effectiveRankGame === "auto" ? "nh-acc-game on" : "nh-acc-game"}
                            onClick={() => setRankGame("auto")}
                          >
                            {tr("تلقائي", "Auto")}
                          </button>
                          {rankGames.map((gid) => (
                            <button
                              key={gid}
                              type="button"
                              className={effectiveRankGame === gid ? "nh-acc-game on" : "nh-acc-game"}
                              onClick={() => setRankGame(gid)}
                            >
                              {rankGameLabel(gid)}
                            </button>
                          ))}
                        </div>
                      )}
                      {badges.length > 5 && (
                        <input
                          type="search"
                          className="nh-acc-search"
                          value={accountQuery}
                          onChange={(e) => setAccountQuery(e.target.value)}
                          placeholder={tr(`ابحث بين ${badges.length} حساب…`, `Filter ${badges.length} accounts…`)}
                          autoFocus
                        />
                      )}
                      <div className="nh-acc-list">
                        {filteredBadges.length === 0 ? (
                          <p className="nh-acc-empty">{tr("ما فيه حساب بهالاسم.", "No matching account.")}</p>
                        ) : (
                          filteredBadges.map((b) => {
                            const av = api.localImage(b.avatar);
                            const rankInfo = showRanks ? badgeRankFor(b, effectiveRankGame) : null;
                            const rk = api.localImage(rankInfo?.icon ?? null);
                            const isBusy = badgeBusy === b.account;
                            return (
                              <button
                                key={b.account}
                                type="button"
                                className={b.active ? "nh-acc-item active" : "nh-acc-item"}
                                disabled={badgeBusy !== null}
                                onClick={() => {
                                  if (b.active || !api.inApp) return;
                                  setBadgeBusy(b.account);
                                  api
                                    .switchAccount(b.account)
                                    .then(
                                      () => {
                                        setNotice(tr(`جاري تشغيل Steam بحساب ${b.name}…`, `Starting Steam as ${b.name}…`));
                                        setAccountMenuOpen(false);
                                        setBadges((prev) => prev.map((x) => ({ ...x, active: x.account === b.account })));
                                        window.setTimeout(() => api.steamBadges().then(setBadges, () => {}), 4000);
                                        window.setTimeout(() => api.steamBadges().then(setBadges, () => {}), 10000);
                                      },
                                      (err) => setNotice(String(err)),
                                    )
                                    .finally(() => setBadgeBusy(null));
                                }}
                              >
                                <span className="nh-acc-av">
                                  {av ? <img src={av} alt="" /> : <span>{b.name.slice(0, 1).toUpperCase()}</span>}
                                  {b.active && <i className="nh-acc-dot" aria-hidden="true" />}
                                </span>
                                <span className="nh-acc-name" dir="ltr">
                                  {b.name}
                                </span>
                                {rk && rankInfo && (
                                  <img
                                    className="nh-acc-rank"
                                    src={rk}
                                    alt={rankInfo.rank}
                                    title={formatRankTooltip(rankInfo)}
                                  />
                                )}
                                {isBusy ? (
                                  <span className="nh-acc-busy">{tr("أبدّل…", "Switching…")}</span>
                                ) : b.active ? (
                                  <i className="nh-acc-live" title={tr("داخل الحين", "Signed in")} aria-hidden="true" />
                                ) : null}
                              </button>
                            );
                          })
                        )}
                      </div>
                      <div className="nh-acc-foot">
                        <span>{showRanks && rankGames.length > 0 ? tr("مرّر على أيقونة الرانك للتفاصيل", "Hover rank icon for details") : tr("تبديل فوري مدمج", "Built-in quick switch")}</span>
                        <button
                          type="button"
                          onClick={() => {
                            setAccountMenuOpen(false);
                            setSettingsTab("accounts");
                            setShowSettings(true);
                          }}
                        >
                          {tr("إدارة الحسابات", "Accounts")}
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              );
            })()}
          <div className="theme-menu">
            <button className="btn icon" aria-label={tr("الثيم", "Theme")} title={tr("الثيم", "Theme")} onClick={() => setThemeOpen(!themeOpen)}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 3a9 9 0 1 0 0 18c1 0 1.5-.7 1.5-1.5 0-.4-.2-.8-.4-1.1-.3-.3-.4-.6-.4-1 0-.8.7-1.5 1.5-1.5H16a5 5 0 0 0 5-5c0-4.4-4-7.9-9-7.9z" />
                <circle cx="7.5" cy="11" r="1" />
                <circle cx="10.5" cy="7.5" r="1" />
                <circle cx="15" cy="8" r="1" />
              </svg>
            </button>
            {themeOpen && (
              <div className="theme-pop" onMouseLeave={() => setThemeOpen(false)}>
                {THEMES.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className={theme === t.id ? "theme-pop-item on" : "theme-pop-item"}
                    onClick={() => {
                      setTheme(t.id);
                      setThemeOpen(false);
                    }}
                  >
                    <span className="swatch" style={{ background: themePreview(t.preview) }} />
                    {t.name}
                  </button>
                ))}
                <div className="accent-dots">
                  <span>{tr("لون M Launcher", "Accent")}</span>
                  <div className="accent-dots-row">
                    {ACCENTS.map((a) => (
                      <button
                        key={a.id}
                        type="button"
                        className={theme === "default" && accent === a.id ? "accent-dot on" : "accent-dot"}
                        style={{ background: a.color }}
                        title={a.label}
                        aria-label={a.label}
                        onClick={() => setAccent(a.id)}
                      />
                    ))}
                  </div>
                </div>
              </div>
            )}
          </div>
          <button
            className="btn icon"
            aria-label={tr("الإعدادات", "Settings")}
            title={tr("الإعدادات", "Settings")}
            onClick={() => setShowSettings(true)}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
              <circle cx="12" cy="12" r="3" />
            </svg>
          </button>
          </div>
        </div>
      </header>

      {budget !== null && <BudgetBar {...{ budget, setBudget, budgetHours, unknown: timePlan?.unknown ?? 0 }} />}

      {!online && <OfflineBar since={offlineSince} />}
      {fetching && <div className="banner quiet">{tr("أجيب مدد الألعاب…", "Fetching game lengths…")}</div>}

      <main className="content">
        {selected ? (
          <GamePage
            game={selected}
            lastPlayedAt={lastTimes[selected.id] ?? (selected.lastPlayed ? Math.floor(Date.parse(selected.lastPlayed) / 1000) : api.inApp ? null : Math.floor(Date.now() / 1000) - 86400 * 21)}
            minutes={played[selected.id] ?? 0}
            download={downloads[selected.id]}
            hidden={collections.hidden.includes(selected.id)}
            lists={collections.lists}
            tab={gameTab}
            onTab={setGameTab}
            onBack={() => setSelectedId(null)}
            onPlay={(from) => play(selected, from)}
            onToggleHidden={() => {
              const hidden = collections.hidden.includes(selected.id);
              const nextHidden = hidden ? collections.hidden.filter((id) => id !== selected.id) : [...collections.hidden, selected.id];
              updateCollections({
                ...collections,
                hidden: nextHidden,
              });
              if (hidden && nextHidden.length === 0 && status === "hidden") setStatus(null);
              setNotice(hidden ? tr("رجعت تطلع في الرئيسية.", "It's back on the home page.") : tr("انخفت من الرئيسية. تلقاها من فلتر «المخفية».", "Hidden from the home page. Find it with the Hidden filter."));
            }}
            onToggleList={(listId) =>
              updateCollections({
                ...collections,
                lists: collections.lists.map((l) =>
                  l.id !== listId ? l : { ...l, games: l.games.includes(selected.id) ? l.games.filter((id) => id !== selected.id) : [...l.games, selected.id] },
                ),
              })
            }
            onNewList={(name) =>
              updateCollections({ ...collections, lists: [...collections.lists, { id: `list-${Date.now()}`, name, games: [selected.id] }] })
            }
            aside={gameAside}
            performance={gamePerformance}
          />
        ) : selectedFree ? (
          <FreeGamePage
            free={selectedFree}
            ownedGame={
              games.find(
                (g) =>
                  g.name.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "") ===
                  selectedFree.title.toLowerCase().replace(/[^\p{L}\p{N}]/gu, ""),
              ) ?? null
            }
            onBack={() => setSelectedFree(null)}
            onOpenOwned={(g) => {
              setSelectedFree(null);
              setSelectedId(g.id);
            }}
          />
        ) : view === "wishlist" ? (
          <Wishlist state={wish} onState={setWish} onBack={() => setView("home")} onNotice={setNotice} openRequest={wishOpen} />
        ) : view === "policy" ? (
          <Policy onBack={() => setView("home")} />
        ) : view === "stats" ? (
          <Stats games={timed} library={games} top={topGames} played={played} onOpen={(g) => setSelectedId(g.id)} onBack={() => setView("home")} />
        ) : timePlan ? (
          <TimePlanView {...{ timePlan, timePicks, fetching, budgetHours, planTile }} />
        ) : (
          <NewHome
            free={freeGames}
            onOpenFree={(f) => setSelectedFree(f)}
            games={homeGames}
            lists={listShelves}
            focus={surprise}
            onDeleteList={(id) => updateCollections({ ...collections, lists: collections.lists.filter((l) => l.id !== id) })}
            visible={visible}
            played={played}
            installedAt={installedAt}
            downloads={downloads}
            filtering={query.trim() !== ""}
            filters={filtersBlock}
            selectedId={selectedId}
            onPlay={(g) => play(g)}
            onDetails={(g) => {
              setSelectedId(g.id);
              setEditHours(null);
            }}
            onContextMenu={(g, x, y) => setCtxMenu({ game: g, x, y })}
            emptyText={
              platform === "xbox" && games.length > 0 && !games.some((g) => g.platform === "xbox" || g.alternatives.some((a) => a.platform === "xbox"))
                ? tr("ما فيه ألعاب Xbox مثبتة على جهازك. ثبّت لعبة من تطبيق Xbox وتطلع هنا تلقائيا.", "No Xbox games are installed on this PC. Install one from the Xbox app and it shows up here.")
                : games.length > 0
                  ? tr("ما فيه لعبة تطابق هالفلاتر. شيل واحد منها.", "No game matches these filters. Remove one.")
                  : scanning
                    ? tr("أفحص جهازك وأدور الألعاب…", "Scanning your PC for games…")
                    : tr("ما لقيت ألعاب على جهازك. أضف لعبة من الزر اللي فوق.", "No games found on your PC. Add one with the button above.")
            }
          />
        )}

      </main>

      {pending && <AddGameDialog {...{ pending, setPending, confirmAdd }} />}

      {welcome && (
        <Welcome
          games={games}
          scanning={scanning}
          autostart={autostart}
          setAutostart={(on) => api.setAutostart(on).then(() => setAutostartState(on), (err) => setNotice(String(err)))}
          switchLang={switchLang}
          onDone={() => setWelcome(false)}
        />
      )}
      {showSettings && <SettingsDialog {...{ accent, accounts, allSwitcher, apps, autoApply, autostart, badgeBusy, badges, canMeasure, closeAppsText, disks, hasKeys, keyBusy, keyCount, keyInput, keys, leftovers, measureOnce, moveTool, rankGame, removeKeys, saveKeys, saveSteamKey, savingKeys, sessionSettings, setAccent, setAccounts, setAllSwitcher, setApps, setAutoApplyState, setAutostartState, setBadgeBusy, setBadges, setCanMeasure, setCloseAppsText, setKeyCount, setKeyInput, setKeys, setLeftovers, setMeasureOnce, setNotice, setProfileId, setRankGame, setSettingsTab, setShowRanks, setShowSettings, setTheme, setToolbar, setWish, settingsTab, showRanks, startAdd, switchLang, theme, toggleApp, toolbar, updateSession, wish }} />}

      {pick && <AccountPickDialog {...{ pick, setPick, pickOffset, setPickOffset, rememberPick, setRememberPick, choose }} />}
      {switchAsk && <SwitchAskDialog {...{ switchAsk, setSwitchAsk, confirmSwitch }} />}
      {diagnosis && <DiagnosisDialog {...{ diagnosis, setDiagnosis, selected, runDiagnosis }} />}
      {epicInstall && (
        <EpicInstallDialog
          game={epicInstall}
          disks={disks}
          status={legendaryStatus}
          onStatusChange={setLegendaryStatus}
          onClose={() => setEpicInstall(null)}
          onStartFast={(g, baseDir) => {
            setEpicDl({
              gameId: g.id,
              appName: g.platformId,
              gameName: g.name,
              baseDir,
              phase: "preparing",
              percent: 0,
              downloadedMib: 0,
              totalMib: 0,
              speedMibS: 0,
              eta: null,
              message: tr("جاري بدء التحميل السريع…", "Starting fast download…"),
            });
            api.legendaryInstall(g.id, baseDir).catch((err) => {
              const s = String(err);
              if (s.includes("CANCELLED")) return;
              if (s.includes("NOT_LOGGED_IN")) {
                setEpicInstall(g);
                return;
              }
              setNotice(s);
            });
          }}
          onOpenOfficial={(g) => {
            api.launchGame(g.id).then(
              () => setNotice(tr(`جاري فتح تثبيت ${g.name} في لانشر Epic…`, `Opening ${g.name} install in Epic Launcher…`)),
              (err) => setNotice(String(err)),
            );
          }}
          setNotice={setNotice}
        />
      )}

      {ctxMenu && (() => {
        const g = ctxMenu.game;
        const left = Math.max(10, Math.min(ctxMenu.x, window.innerWidth - 252));
        const top = Math.max(10, Math.min(ctxMenu.y, window.innerHeight - 340));
        return (
          <div
            className="nh-ctx-menu"
            style={{ left, top }}
            role="menu"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="nh-ctx-head">
              <strong dir="auto">{g.name}</strong>
              <small>{PLATFORM_LABEL[g.platform] ?? g.platform}</small>
            </div>
            <button
              type="button"
              className="nh-ctx-item primary"
              onClick={() => {
                setCtxMenu(null);
                play(g);
              }}
            >
              {g.installed ? tr("▶ تشغيل", "▶ Play") : tr("⬇ تثبيت", "⬇ Install")}
            </button>
            {g.platform === "steam" && badges.length > 1 && (
              <button
                type="button"
                className="nh-ctx-item"
                onClick={() => {
                  setCtxMenu(null);
                  if (!api.inApp) return;
                  api.gameAccounts(g.id).then(
                    (choices) => {
                      if (choices.length > 0) {
                        setRememberPick(false);
                        setPickOffset({ x: 0, y: 0 });
                        setPick({ game: g, choices, busy: null });
                      } else {
                        setNotice(tr("ما لقيت حسابات Steam ثانية لهاللعبة.", "No other Steam accounts found for this game."));
                      }
                    },
                    (err) => setNotice(String(err)),
                  );
                }}
              >
                {tr("⇄ تشغيل بحساب Steam ثاني…", "⇄ Play on another account…")}
              </button>
            )}
            <button
              type="button"
              className="nh-ctx-item"
              onClick={() => {
                setCtxMenu(null);
                setSelectedId(g.id);
                setEditHours(null);
              }}
            >
              {tr("ℹ فتح صفحة اللعبة", "ℹ Open game page")}
            </button>
            {g.installPath && (
              <button
                type="button"
                className="nh-ctx-item"
                onClick={() => {
                  setCtxMenu(null);
                  api.openGameFolder(g.id).catch((err) => setNotice(String(err)));
                }}
              >
                {tr("📁 فتح مجلد اللعبة", "📁 Open game folder")}
              </button>
            )}
            {g.installed && (
              <button
                type="button"
                className="nh-ctx-item"
                onClick={() => {
                  setCtxMenu(null);
                  api.backupSaves(g.id).then(
                    (res) =>
                      setNotice(
                        res
                          ? tr(`انحفظت نسخة احتياطية لـ ${g.name} ✓`, `Backed up saves for ${g.name} ✓`)
                          : tr("ما فيه تغيير جديد في ملفات الحفظ.", "No new save changes to back up."),
                      ),
                    (err) => setNotice(String(err)),
                  );
                }}
              >
                {tr("💾 نسخ ملفات الحفظ الآن", "💾 Back up saves now")}
              </button>
            )}
            {collections.lists.length > 0 && (
              <div className="nh-ctx-lists">
                <small>{tr("القوائم:", "Lists:")}</small>
                <div className="nh-ctx-list-pills">
                  {collections.lists.map((l) => {
                    const inList = l.games.includes(g.id);
                    return (
                      <button
                        key={l.id}
                        type="button"
                        className={inList ? "nh-ctx-pill on" : "nh-ctx-pill"}
                        onClick={() => {
                          updateCollections({
                            ...collections,
                            lists: collections.lists.map((item) =>
                              item.id !== l.id
                                ? item
                                : {
                                    ...item,
                                    games: inList ? item.games.filter((id) => id !== g.id) : [...item.games, g.id],
                                  },
                            ),
                          });
                        }}
                      >
                        {inList ? "✓ " : "+ "}
                        {l.name}
                      </button>
                    );
                  })}
                </div>
              </div>
            )}
            {(() => {
              const isHidden = collections.hidden.includes(g.id);
              return (
                <button
                  type="button"
                  className={isHidden ? "nh-ctx-item primary" : "nh-ctx-item danger"}
                  onClick={() => {
                    setCtxMenu(null);
                    if (isHidden) {
                      const nextHidden = collections.hidden.filter((id) => id !== g.id);
                      updateCollections({ ...collections, hidden: nextHidden });
                      if (nextHidden.length === 0 && status === "hidden") setStatus(null);
                      setNotice(tr(`رجعت ${g.name} للمكتبة ✓`, `Restored ${g.name} to your library ✓`));
                    } else {
                      updateCollections({ ...collections, hidden: [...collections.hidden, g.id] });
                      setNotice(tr(`أخفيت ${g.name} (تقدر ترجعها من فلتر المخفية).`, `Hid ${g.name} (restore from Hidden filter).`));
                    }
                  }}
                >
                  {isHidden ? tr("↩ إظهار اللعبة", "↩ Unhide game") : tr("✕ إخفاء اللعبة", "✕ Hide game")}
                </button>
              );
            })()}
          </div>
        );
      })()}

      {updateInfo?.available && !updateDismissed && (
        <div className="nh-update-pill" role="status">
          <span>
            ✨ {tr(`تحديث جديد v${updateInfo.latestVersion} متوفر`, `Update v${updateInfo.latestVersion} available`)}
          </span>
          <button
            type="button"
            className="nh-update-go"
            disabled={updateBusy}
            onClick={() => {
              if (!updateInfo.downloadUrl) {
                api.openLink(updateInfo.htmlUrl);
                return;
              }
              setUpdateBusy(true);
              api.installAppUpdate().catch((err) => {
                setNotice(String(err));
                setUpdateBusy(false);
              });
            }}
          >
            {updateBusy ? tr("جاري التحميل…", "Downloading…") : tr("حدّث الآن", "Update now")}
          </button>
          <button type="button" className="nh-update-x" aria-label={tr("إغلاق", "Dismiss")} onClick={() => setUpdateDismissed(true)}>
            ×
          </button>
        </div>
      )}

      {epicDl && (
        <EpicDownloadBar
          progress={epicDl}
          onCancel={() => {
            api.legendaryCancel().catch((err) => setNotice(String(err)));
          }}
          onDismiss={() => setEpicDl(null)}
        />
      )}

      <ControllerHints />
      {notice && (
        <div className="notice" role="status">
          {notice}
        </div>
      )}
    </div>
  );
}

/** ترتيب الأسماء بالعربي: نفس `localeCompare(..., "ar")` بس بأداة وحدة بدل وحدة جديدة لكل مقارنة. */
const AR_SORT = new Intl.Collator("ar");

/** اللعبة اللي ضغطت «العب» عليها وتنتظر تشتغل. */
type Launching = { name: string; since: number; store: "epic" | "steam"; appId?: string };

/** «X يشتغل عبر Epic… 12 ث» أو «Steam يحدّث X قبل التشغيل… 45%». العداد يعيد رسم هالزر بس، مو البرنامج كله. */
function LaunchingPill({
  launching,
  setLaunching,
}: {
  launching: Launching;
  setLaunching: Dispatch<SetStateAction<Launching | null>>;
}) {
  const [secs, setSecs] = useState(() => Math.round((Date.now() - launching.since) / 1000));
  const [steam, setSteam] = useState<api.SteamLaunchState | null>(null);
  useEffect(() => {
    let lastBusy = launching.since;
    let alive = true;
    const tick = async () => {
      const now = Date.now();
      if (launching.store === "steam" && launching.appId) {
        const st = await api.steamLaunchState(launching.appId).catch(() => null);
        if (!alive) return;
        setSteam(st);
        // اشتغلت: نشيل الشريط (بعد ثانيتين عشان ما نصدّق علامة قديمة من Steam).
        if (st?.running && now - launching.since > 2000) {
          setLaunching(null);
          return;
        }
        if (st?.updating) lastBusy = now;
      }
      // 90 ثانية بعد آخر مرة كان فيه تحديث (التحديث نفسه ما له حد).
      if (now - lastBusy > 90_000) setLaunching(null);
      else setSecs(Math.round((now - launching.since) / 1000));
    };
    const t = setInterval(tick, launching.store === "steam" ? 2000 : 1000);
    tick();
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [launching.since, launching.store, launching.appId, setLaunching]);
  const updating = launching.store === "steam" && steam?.updating;
  const pct = steam?.percent ?? null;
  const size = steam && steam.totalGb > 0 ? ` · ${steam.doneGb.toFixed(1)}/${steam.totalGb.toFixed(1)} GB` : "";
  const text = updating
    ? tr(`Steam يحدّث ${launching.name} قبل التشغيل${pct !== null ? ` ${pct}%` : "…"}${size}`, `Steam is updating ${launching.name} first${pct !== null ? ` ${pct}%` : "…"}${size}`)
    : launching.store === "steam"
      ? tr(`${launching.name} يشتغل عبر Steam… ${secs} ث`, `${launching.name} starting via Steam… ${secs}s`)
      : tr(`${launching.name} يشتغل عبر Epic… ${secs} ث`, `${launching.name} starting via Epic… ${secs}s`);
  const title = updating
    ? tr("اللعبة تشتغل لحالها أول ما يخلص التحديث. اضغط للإخفاء.", "The game starts by itself when the update finishes. Click to hide.")
    : launching.store === "steam"
      ? tr("Steam يفتح ويشغّل اللعبة. اضغط للإخفاء.", "Steam is opening the game. Click to hide.")
      : tr("Epic يتأكد من دخولك والتحديثات والحفظ السحابي قبل ما يشغّل اللعبة", "Epic checks your sign-in, updates and cloud saves before starting the game");
  return (
    <button type="button" className={updating ? "launching-pill updating" : "launching-pill"} onClick={() => setLaunching(null)} title={title}>
      <span className="launching-dot" />
      {text}
      {updating && pct !== null && (
        <span className="launching-bar" aria-hidden="true">
          <i style={{ width: `${pct}%` }} />
        </span>
      )}
    </button>
  );
}
