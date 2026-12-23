// كل كلام الواجهة مع Rust يمر من هنا.

import { tr } from "./i18n";
import { convertFileSrc, invoke as rawInvoke } from "@tauri-apps/api/core";

/** كل أمر لـ Rust: لو رجع خطأ، ينكتب في سجل الأخطاء (عشان نعرف وش صار بعدين). */
async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await rawInvoke<T>(cmd, args);
  } catch (err) {
    if (cmd !== "log_error") rawInvoke("log_error", { place: cmd, message: String(err) }).catch(() => {});
    throw err;
  }
}
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Achievements, PricePoint, Recap, Radar, RadarLoves, AccountBadge, AccountChoice, AppChoice, TopGame, WishSettings, WishState, Collections, DiskSpace, Download, EpicDownloadProgress, FreeGame, GameDetails, LegendaryStatus, NewsItem, PlayStats, SaveBackup, SaveInfo, SessionSettings, ApplyPlan, AutoApply, SettingChange, DiagnoseReport, Device, Estimate, Game, Leftover, Measurement, Preset, SteamAccount, SwitchTarget } from "./types";

/** false لما الواجهة مفتوحة في متصفح عادي (للتجربة) مو داخل البرنامج. */
export const inApp = "__TAURI_INTERNALS__" in window;

/** النافذة مو قدام المستخدم؟ (المؤقتات اللي تتكرر تتخطى دورها) */
export const idle = () => document.documentElement.classList.contains("mesh-idle");

/** آخر نتيجة فحص محفوظة. ترجع فوراً. */
export const cachedLibrary = () => invoke<Game[]>("cached_library");

/** يفحص الجهاز من جديد: المتاجر والمجلدات. */
export const scanLibrary = () => invoke<Game[]>("scan_library");

/** `platform`: لتشغيلها من متجر ثاني هي مثبتة فيه. بدونه تشتغل من متجرها الأساسي. */
export const launchGame = (id: string, platform?: string) =>
  invoke<void>("launch_game", { id, platform: platform ?? null });

/** روابط صور لعبة Steam الصحيحة (من Steam نفسه، لأن الألعاب الجديدة صورها بمكان ثاني). */
export interface SteamArtLinks {
  capsule: string | null;
  header: string | null;
  hero: string | null;
  logo: string | null;
}

const steamArtMap: Record<string, SteamArtLinks> = {};
const steamArtListeners = new Map<string, Set<() => void>>();
const steamArtGlobalListeners = new Set<() => void>();
let cachedArtPromise: Promise<void> | null = null;

function notifySteamArt(ids: string[]) {
  for (const id of ids) {
    const set = steamArtListeners.get(id);
    if (set) for (const cb of set) cb();
  }
  if (ids.length > 0) {
    for (const cb of steamArtGlobalListeners) cb();
  }
}

/** اشتراك خفيف لبطاقة لعبة وحدة: يعيد رسمها فقط لما يوصل رابط صورتها (بدون إعادة رسم كل البطاقات). */
export function subscribeSteamArt(appId: string | undefined, cb: () => void): () => void {
  if (!appId) return () => {};
  let set = steamArtListeners.get(appId);
  if (!set) {
    set = new Set();
    steamArtListeners.set(appId, set);
  }
  set.add(cb);
  return () => {
    set!.delete(cb);
    if (set!.size === 0) steamArtListeners.delete(appId);
  };
}

/** روابط صور لعبة Steam لو جبناها. */
export const artOf = (appId?: string | null): SteamArtLinks | undefined => (appId ? steamArtMap[appId] : undefined);

/** يحمّل روابط الصور المحفوظة محلياً فوراً (< 2ms) عشان كل الأغلفة تطلع من أول لحظة بدون 404. */
export function preloadCachedSteamArt(): Promise<void> {
  if (!inApp) return Promise.resolve();
  if (!cachedArtPromise) {
    cachedArtPromise = invoke<Record<string, SteamArtLinks>>("steam_art_cached")
      .then((got) => {
        const added: string[] = [];
        for (const [id, links] of Object.entries(got)) {
          if (!steamArtMap[id]) added.push(id);
          steamArtMap[id] = links;
        }
        notifySteamArt(added);
      })
      .catch(() => {});
  }
  return cachedArtPromise;
}

/** يجيب روابط الصور الناقصة فقط على دفعات متوازية (أسرع 4 مرات)، ويحدّث كل بطاقة فور وصول رابطها. */
export async function loadSteamArt(ids: (string | null | undefined)[]): Promise<boolean> {
  if (!inApp) return false;
  await preloadCachedSteamArt();
  const need = [...new Set(ids)].filter((id): id is string => !!id && /^\d+$/.test(id) && !steamArtMap[id]);
  if (!need.length) return false;
  let anyChanged = false;
  const chunks: string[][] = [];
  for (let i = 0; i < need.length; i += 50) chunks.push(need.slice(i, i + 50));
  // 4 طلبات بالتوازي كحد أقصى عشان ما نضغط على Steam وبنفس الوقت تجي الصور بسرعة فورية.
  let idx = 0;
  const worker = async () => {
    while (idx < chunks.length) {
      const batch = chunks[idx++];
      const got = await invoke<Record<string, SteamArtLinks>>("steam_art", { ids: batch }).catch(() => ({}) as Record<string, SteamArtLinks>);
      const keys = Object.keys(got);
      if (keys.length > 0) {
        Object.assign(steamArtMap, got);
        anyChanged = true;
        notifySteamArt(keys);
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(4, chunks.length) }, () => worker()));
  return anyChanged;
}

/** روابط الغلاف بالترتيب اللي نجربها فيه. الملف المحلي يتحول لرابط يفهمه البرنامج.
 *  لألعاب Steam: الملف المحلي أول، بعده capsule ثم header الصحيحين من Steam، وبعدها الروابط الاحتياطية. */
export function coverSources(game: Game): string[] {
  const candidates: string[] = [];
  if (game.platform === "steam") {
    const raw = [game.coverPath, game.coverFallback].filter((src): src is string => !!src);
    const local = raw.filter((s) => !s.startsWith("http"));
    const remote = raw.filter((s) => s.startsWith("http"));
    const art = artOf(game.platformId);
    candidates.push(
      ...local,
      ...(art?.capsule ? [art.capsule] : []),
      ...(art?.header ? [art.header] : []),
      ...remote,
    );
  } else {
    // للمتاجر الأخرى (Xbox / Battle.net / Riot / Rockstar / GOG / Epic...):
    // الغلاف العمودي الرسمي في coverPath يغلب الشعار المربع المحلي في coverFallback.
    if (game.coverPath) candidates.push(game.coverPath);
    if (game.coverFallback) candidates.push(game.coverFallback);
  }
  const deduped: string[] = [];
  for (const s of candidates) {
    if (!deduped.includes(s)) deduped.push(s);
  }
  return deduped.map((src) => (src.startsWith("http") || !inApp ? src : convertFileSrc(src)));
}

/** يشيل اللعبة من القائمة فقط. ملفاتها ما تنلمس. */
/** «غيّر الاسم»: يرجع المكتبة بالاسم الجديد. بعدها refreshDurations يجيب المدة والغلاف. */
export const renameGame = (id: string, name: string) => invoke<Game[]>("rename_game", { id, name });

export const removeGame = (id: string) => invoke<void>("remove_game", { id });

/** هل مفاتيح IGDB محفوظة في خزنة ويندوز؟ */
export const igdbReady = () => invoke<boolean>("igdb_ready");

/** يتأكد إن المفاتيح شغالة ثم يحفظها. يرمي رسالة عربية إذا غلط. */
export const saveIgdbKeys = (clientId: string, clientSecret: string) =>
  invoke<void>("save_igdb_keys", { clientId, clientSecret });

export const clearIgdbKeys = () => invoke<void>("clear_igdb_keys");

/** يجيب المدد الناقصة أو القديمة من IGDB ويرجع المكتبة محدثة. */
export const refreshDurations = () => invoke<Game[]>("refresh_durations");

/** تصحيح مدة القصة باليد. null يرجعها للجلب التلقائي. */
export const setManualDuration = (id: string, story: number | null) =>
  invoke<Game[]>("set_manual_duration", { id, story });

/** مواصفات الجهاز وفئته. */
export const deviceInfo = () => invoke<Device>("device_info");

/** الإعدادات المقترحة للعبة حسب فئة الجهاز. null إذا ما عندنا ملف لها. */
export const gamePreset = (id: string) => invoke<Preset | null>("game_preset", { id });

/** «ليش لعبتي تقطّع؟». ياخذ قريب ثانية ونص. */
export const diagnoseGame = (id: string) => invoke<DiagnoseReport>("diagnose_game", { id });

/** يجيب معلومات PCGamingWiki للألعاب الجديدة في الخلفية. يرجع عدد اللي سأل عنها. */
export const refreshGameInfo = () => invoke<number>("refresh_game_info");

/** التوقع قبل التشغيل من متطلبات Steam. null للعبة مو من Steam أو بدون كرت معروف. */
export const estimateGame = (id: string) => invoke<Estimate | null>("estimate_game", { id });

/** قياسات اللعبة على هالجهاز، الأحدث آخر. */
export const gameMeasurements = (id: string) => invoke<Measurement[]>("game_measurements", { id });

/** يبلّغ البرنامج باللغة عشان رسائله (الفحص والقياس والتطبيق) تطلع بنفس اللغة. */
export const setLanguage = (lang: string) => invoke<void>("set_language", { lang });

/** هل حساب ويندوز يقدر يقيس الألعاب؟ */
export const measurePermission = () => invoke<boolean>("measure_permission");

/** يطلب موافقة المدير ويضيف الحساب لمجموعة القياس. */
export const fixMeasurePermission = () => invoke<void>("fix_measure_permission");
/** القياس مفعّل؟ (PresentMon محمّل) */
export const measuringEnabled = () => (inApp ? invoke<boolean>("measuring_enabled") : Promise.resolve(false));
/** يفعّل القياس: يحمّل PresentMon من Intel ويتأكد من بصمته. */
export const enableMeasuring = () => invoke<void>("enable_measuring");
/** يوقف القياس ويشيل PresentMon. */
export const disableMeasuring = () => invoke<void>("disable_measuring");

/** حسابات Steam اللي دخلت على هالجهاز ولها مكتبة. */
export const steamAccounts = () => invoke<SteamAccount[]>("steam_accounts");

/** كل حسابات MESH Account Switcher، واللي ينضاف له بعدين. */
export const useSwitcherAccounts = () => invoke<void>("use_switcher_accounts");

/** هل الاختيار «كل حسابات السويتشر»؟ */
export const switcherMode = () => invoke<boolean>("switcher_mode");

/** يختار الحسابات اللي مكتبتها تنضاف للبرنامج. */
export const setSteamAccounts = (ids: number[]) => invoke<void>("set_steam_accounts", { ids });

/** كم مفتاح Steam Web API محفوظ. */
export const steamKeysCount = () => invoke<number>("steam_keys_count");

/** يتأكد من المفتاح عند Steam ويحفظه في خزنة ويندوز. */
export const addSteamKey = (key: string) => invoke<void>("add_steam_key", { key });

export const clearSteamKeys = () => invoke<void>("clear_steam_keys");

/** ألعاب Steam المسترجعة اللي ملفاتها لسا على الجهاز. */
export const steamLeftovers = () => invoke<Leftover[]>("steam_leftovers");

/** يفتح نافذة الحذف حقت Steam. */
export const uninstallSteamGame = (appId: string) => invoke<void>("uninstall_steam_game", { appId });

/** دقايق اللعب لكل لعبة. */
export const playtimes = () => invoke<Record<string, number>>("playtimes");

/** تفاصيل اللعبة (وصف، صور، تريلر) من متجر Steam. */
export const gameDetails = (id: string) => invoke<GameDetails | null>("game_details", { id });

/** تفاصيل أي لعبة من متجر Steam برقمها (لألعاب قائمة الرغبات). */
export const storeDetails = (appId: string) => invoke<GameDetails | null>("store_details", { appId });

/** تفاصيل لعبة Epic مجانية باسمها (وصف، صور، تريلر، ومدة إنهائها) لصفحتها داخل البرنامج. */
export interface FreeGameInfo {
  details: GameDetails | null;
  timeToBeat: { story: number | null; extras: number | null; complete: number | null; endless: boolean };
  hero: string | null;
}
export const freeGameDetails = (title: string, appId?: string | null) =>
  invoke<FreeGameInfo>("free_game_details", { title, appId: appId ?? null });

/** المخفية وقوائمك. */
export const getCollections = () => invoke<Collections>("get_collections");

export const saveCollections = (collections: Collections) => invoke<void>("save_collections", { collections });

/** وقت اللعب يوم بيوم وآخر أسبوعين. */
export const playStats = () => invoke<PlayStats>("play_stats");

/** التنزيلات والتحديثات في Steam و Epic. */
export const storeDownloads = () => invoke<Record<string, Download>>("store_downloads");

/** حالة لعبة Steam بعد «العب»: اشتغلت؟ ولا Steam يحدّثها أول؟ */
export interface SteamLaunchState {
  running: boolean;
  updating: boolean;
  percent: number | null;
  doneGb: number;
  totalGb: number;
}
export const steamLaunchState = (appId: string) =>
  inApp
    ? invoke<SteamLaunchState>("steam_launch_state", { appId })
    : Promise.resolve<SteamLaunchState>({ running: false, updating: false, percent: null, doneGb: 0, totalGb: 0 });

/** آخر مرة لعبت كل لعبة بالضبط (ثواني يونكس): Steam ومراقبة البرنامج. */
export const lastPlayed = () => invoke<Record<string, number>>("last_played");

/** متى نقيس: كل مرة أو مرة وحدة لكل لعبة. */
export const getMeasureMode = () => invoke<{ once: boolean }>("get_measure_mode");

export const setMeasureMode = (mode: { once: boolean }) => invoke<void>("set_measure_mode", { mode });

/** «قِس المرة الجاية» للعبة (أو إلغاؤه). */
export const requestMeasure = (id: string, on: boolean) => invoke<void>("request_measure", { id, on });

export const measureRequests = () => invoke<string[]>("measure_requests");

/** التطبيق التلقائي بعد كل قياس. */
export const getAutoApply = () => invoke<AutoApply>("get_auto_apply");

export const setAutoApply = (setting: AutoApply) => invoke<void>("set_auto_apply", { setting });

/** يبلّغ لما البرنامج يطبّق تحسينات لحاله بعد قياس: (معرّف اللعبة، اسمها، التغييرات). */
export function onAutoApplied(handler: (id: string, name: string, changes: SettingChange[]) => void) {
  if (!inApp) return () => {};
  const off = listen<[string, string, SettingChange[]]>("auto-applied", (e) => handler(e.payload[0], e.payload[1], e.payload[2]));
  return () => void off.then((f) => f());
}

/** يفتح بوابة مطوّري Discord داخل البرنامج (مرة وحدة، ياخذ رقم التطبيق بروحه). */
export const discordSetup = () => invoke<void>("discord_setup");
/** فيه رقم تطبيق Discord؟ */
export const discordReady = () => invoke<boolean>("discord_ready");
export function onDiscordReady(handler: (id: string) => void) {
  if (!inApp) return () => {};
  const off = listen<string>("discord-ready", (e) => handler(e.payload));
  return () => void off.then((f) => f());
}

/** رادار التخفيضات حسب ذوقك. */
export const radarState = () => invoke<Radar>("radar_state");
export const refreshRadar = (force: boolean) => invoke<Radar>("refresh_radar", { force });
export const setRadarLoves = (loves: RadarLoves) => invoke<void>("set_radar_loves", { loves });

/** تخفيضات Steam الكبيرة: الشغالة الحين أو الجاية. */
export const steamSale = () => invoke<{ season: string; starts: number; ends: number; active: boolean } | null>("steam_sale");

/** يطلع إشعار تجربة من ويندوز. */
export const testNotification = () => invoke<void>("test_notification");

/** هل البرنامج يشتغل مع ويندوز؟ */
export const getAutostart = () => invoke<boolean>("get_autostart");

export const setAutostart = (on: boolean) => invoke<void>("set_autostart", { on });

/** وش بيتغير في ملف اللعبة لو طبقنا. `mode`: "quality" أو "performance". */
export const settingsPlan = (id: string, mode: string) => invoke<ApplyPlan>("settings_plan", { id, mode });

/** يطبق الإعدادات على ملف اللعبة بعد نسخة احتياطية. يرمي رسالة عربية إذا ما قدر. */
export const applySettings = (id: string, mode: string) => invoke<ApplyPlan>("apply_settings", { id, mode });

/** يرجع ملف إعدادات اللعبة الأصلي. */
export const restoreSettings = (id: string) => invoke<void>("restore_settings", { id });

/** ملف محلي (مثل صورة حساب) كرابط تقدر الواجهة تعرضه. */
export const localImage = (path: string | null) => (path && inApp ? convertFileSrc(path) : null);

/** الحساب اللي اتعلمناه للعبة. */
export const learnedAccount = (id: string) => invoke<number | null>("learned_account", { id });

/** يحفظ إن اللعبة على هالحساب (بعد أول تبديل). */
/** الحساب الافتراضي اللي اخترته للعبة (لو في أكثر من حساب). null = اسأل كل مرة. */
export const defaultAccount = (id: string) => invoke<number | null>("default_account", { id });
export const setDefaultAccount = (id: string, account: number | null) => invoke<void>("set_default_account", { id, account });

export const learnAccount = (id: string, account: number) => invoke<void>("learn_account", { id, account });

/** حساباتك في الإعدادات (الداخل الحين أول). */
export const steamBadges = () => invoke<AccountBadge[]>("steam_badges");

/** يبدّل حساب Steam بالسويتشر بدون تشغيل لعبة. */
export const switchAccount = (account: number) => invoke<void>("switch_account", { account });

/** المساحة الفاضية في الأقراص. */
export const diskSpace = () => invoke<DiskSpace[]>("disk_space");

/** حسابات Steam اللي عندها اللعبة (الأكثر لعب أول). */
export const gameAccounts = (id: string) => invoke<AccountChoice[]>("game_accounts", { id });

/** هل اللعبة (المو مثبتة) على حساب Steam ثاني؟ */
export const switchNeeded = (id: string) => invoke<SwitchTarget | null>("switch_needed", { id });

/** يبدّل الحساب بالسويتشر ثم يشغّل اللعبة أو يفتح تثبيتها. */
export const switchAndLaunch = (id: string, account: number) => invoke<void>("switch_and_launch", { id, account });

/** يبلّغ لما Steam يرفض تشغيل لعبة لأنها على حساب ثاني: (معرّف اللعبة، الحساب). */
export function onNeedsSwitch(handler: (id: string, target: SwitchTarget) => void) {
  if (!inApp) return () => {};
  const off = listen<[string, SwitchTarget]>("needs-switch", (e) => handler(e.payload[0], e.payload[1]));
  return () => void off.then((f) => f());
}

/** Steam رفض اللعبة فشغّلناها من متجر ثاني: (اسم اللعبة، المتجر، الخطأ أو null). */
export function onLaunchedInstead(handler: (name: string, platform: string, error: string | null) => void) {
  if (!inApp) return () => {};
  const off = listen<[string, string, string | null]>("launched-instead", (e) => handler(e.payload[0], e.payload[1], e.payload[2]));
  return () => void off.then((f) => f());
}

/** يبلّغ لما يخلص قياس لعبة: (معرّف اللعبة، رسالة الخطأ أو null). */
export function onMeasurementDone(handler: (id: string, error: string | null) => void) {
  if (!inApp) return () => {};
  const off = listen<[string, string | null]>("measurement-done", (e) => handler(e.payload[0], e.payload[1]));
  return () => void off.then((f) => f());
}

/** يبلّغ لما المكتبة تتغير (لعبة انضافت أو انشالت أو خلص تنزيلها). الرقم = كم لعبة جديدة. */
export function onLibraryChanged(handler: (added: number) => void) {
  if (!inApp) return () => {};
  const off = listen<number>("library-changed", (e) => handler(e.payload ?? 0));
  return () => void off.then((f) => f());
}

/** آخر أخبار اللعبة وتحديثاتها (من المطوّر في Steam). */
export const gameNews = (id: string) => invoke<NewsItem[]>("game_news", { id });

/** ألعاب Epic المجانية الحين والجاية. */
export const epicFreeGames = () => invoke<FreeGame[]>("epic_free_games");

/** يفتح صفحة اللعبة في تطبيق Epic نفسه. */
export const openEpicPage = (url: string) => invoke<void>("open_epic_page", { url });

/** قائمة الرغبات وأسعارها. */
export const wishlistState = () => invoke<WishState>("wishlist_state");

export const refreshWishlist = (force: boolean) => invoke<WishState>("refresh_wishlist", { force });

/** يشيك قوائم حسابات Steam الحين. يرجع الحالة الجديدة لو تغير شي. */
export const syncWishlist = () => invoke<WishState | null>("sync_wishlist");

export const setWishlistSettings = (settings: WishSettings) => invoke<void>("set_wishlist_settings", { settings });

/** يحذف لعبة من قائمة الرغبات (محلياً ومن Steam للحسابات المسجّلة دخولها). */
export const removeWishlistItem = (appId: string, accounts: number[]) =>
  invoke<{ state: WishState; removedFromSteam: number }>("remove_wishlist_item", { appId, accounts });

/** يسترجع الألعاب المخفية من قوائم رغبات Steam العامة. */
export const restoreHiddenWishlist = () => invoke<WishState>("restore_hidden_wishlist");

export const wishlistSearch = (term: string) => invoke<{ appId: string; name: string; price: string }[]>("wishlist_search", { term });

/** يفتح نافذة دخول Steam: يدخل بأي حساب (الباسورد يكتبه المستخدم في صفحة Steam نفسها). */
export const steamWebLogin = () => invoke<void>("steam_web_login");
export const steamWebLogout = (account: number) => invoke<void>("steam_web_logout", { account });

/** نافذة دخول Steam انقفلت بدون دخول. */
export function onSteamWebCancel(handler: () => void) {
  if (!inApp) return () => {};
  const off = listen("steam-web-cancel", () => handler());
  return () => void off.then((f) => f());
}

export function onSteamWebLogin(handler: (r: { account: number; name: string }) => void) {
  if (!inApp) return () => {};
  const off = listen<{ account: number; name: string }>("steam-web-login", (e) => handler(e.payload));
  return () => void off.then((f) => f());
}

/** دخول Epic خلص: (اسمك في Epic)، أو فشل/انقفلت النافذة. */
export function onEpicLogin(done: (name: string | null) => void) {
  if (!inApp) return () => {};
  const a = listen<string>("epic-login", (e) => done(e.payload));
  const b = listen<string>("epic-login-failed", () => done(null));
  return () => {
    void a.then((f) => f());
    void b.then((f) => f());
  };
}

export function onWishlistUpdated(handler: () => void) {
  if (!inApp) return () => {};
  const off = listen("wishlist-updated", () => handler());
  return () => void off.then((f) => f());
}

/** مجلدات مكتبات Steam. */
export const steamLibraries = () => invoke<string[]>("steam_libraries");

/** أكثر 50 لعبة تنلعب في Steam الحين. */
export const steamTopGames = () => invoke<TopGame[]>("steam_top_games");

/** يفتح صفحة اللعبة في متجر Steam داخل التطبيق. */
export const openSteamStore = (appId: string) => invoke<void>("open_steam_store", { appId });
/** يفتح رابط خبر/تحديث داخل تطبيق Steam مباشرة (ويرجع للمتصفح لو Steam مو مثبّت). */
export const openSteamUrl = (url: string) =>
  inApp ? invoke<void>("open_steam_url", { url }).catch(() => openLink(url)) : void window.open(url, "_blank");
/** يفتح صفحة حزمة في Steam. */
export const openSteamBundle = (bundleId: number) => invoke<void>("open_steam_bundle", { bundleId });
/** سجل أسعار لعبة من قائمة الرغبات. */
export const priceHistory = (appId: string) => invoke<PricePoint[]>("price_history", { appId });

/** وين تحفظ اللعبة ونسخها الاحتياطية. */
export const saveInfo = (id: string) => invoke<SaveInfo | null>("save_info", { id });

export const backupSaves = (id: string) => invoke<SaveBackup | null>("backup_saves", { id });

export const openSaveBackups = (id: string) => invoke<void>("open_save_backups", { id });

/** يفتح مجلد تثبيت اللعبة في مستكشف ويندوز. */
export const openGameFolder = (id: string) => invoke<void>("open_game_folder", { id });

/** تجربة إشعار ملخص الجلسة في ويندوز. */
export const testSessionSummary = () => invoke<void>("test_session_summary");

/** نظام التحديث التلقائي عبر GitHub Releases. */
export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  available: boolean;
  releaseName: string;
  notes: string;
  downloadUrl: string | null;
  htmlUrl: string;
  sizeBytes: number | null;
  repo: string;
}

export const checkAppUpdate = () => invoke<UpdateInfo>("check_app_update");
export const installAppUpdate = () => invoke<void>("install_app_update");
export const updaterRepo = () => (inApp ? invoke<string>("updater_repo") : Promise.resolve("IYY1/M-Launcher"));
export const setUpdaterRepo = (repo: string) => invoke<string>("set_updater_repo", { repo });

/** قبل اللعب وبعده، ونسخ الحفظ. */
export const getSessionSettings = () => invoke<SessionSettings>("get_session_settings");

export const appChoices = () => invoke<AppChoice[]>("app_choices");

export const setSessionSettings = (settings: SessionSettings) => invoke<void>("set_session_settings", { settings });

/** تنزيل أو تحديث خلص (الإشعار طلع من البرنامج نفسه). */
export function onStoreFinished(handler: (id: string) => void) {
  if (!inApp) return () => {};
  const off = listen<string>("store-finished", (e) => handler(e.payload));
  return () => void off.then((f) => f());
}

/** انأخذت نسخة من ملفات الحفظ بعد جلسة لعب. */
export function onSavesBackedUp(handler: (id: string) => void) {
  if (!inApp) return () => {};
  const off = listen<string>("saves-backed-up", (e) => handler(e.payload));
  return () => void off.then((f) => f());
}

/** يفتح رابط في متصفح المستخدم. */
export const openLink = (url: string) => (inApp ? openUrl(url) : void window.open(url, "_blank"));

/** يفتح نافذة اختيار ملف exe. يرجع null إذا المستخدم لغى. */
export async function pickGameExe(): Promise<string | null> {
  const picked = await open({
    title: tr("اختر ملف تشغيل اللعبة", "Choose the game's executable"),
    multiple: false,
    filters: [{ name: tr("ملف تشغيل", "Executable"), extensions: ["exe"] }],
  });
  return typeof picked === "string" ? picked : null;
}

export const suggestGameName = (path: string) => invoke<string>("suggest_game_name", { path });

export const addExternalGame = (path: string, name: string) =>
  invoke<Game>("add_external_game", { path, name });

/** «سنتك في الألعاب»: ملخص السنة. */
export const yearRecap = (year: number) => invoke<Recap>("year_recap", { year });

/** يحفظ نسخة من بيانات البرنامج: يسألك وين. يرجع كم ملف، أو null لو لغيت. */
export async function exportDataBackup(): Promise<number | null> {
  const day = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  const path = await save({
    defaultPath: `M-Launcher-backup-${day.getFullYear()}-${p(day.getMonth() + 1)}-${p(day.getDate())}.json`,
    filters: [{ name: tr("نسخة M Launcher", "M Launcher backup"), extensions: ["json"] }],
  });
  if (!path) return null;
  return invoke<number>("export_data_backup", { path });
}

/** يرجّع نسخة: يسألك عن الملف. يرجع كم ملف رجع، أو null لو لغيت. */
export async function importDataBackup(): Promise<number | null> {
  const path = await open({ multiple: false, directory: false, filters: [{ name: tr("نسخة M Launcher", "M Launcher backup"), extensions: ["json"] }] });
  if (!path || Array.isArray(path)) return null;
  return invoke<number>("import_data_backup", { path });
}

export const restartApp = () => invoke<void>("restart_app");
/** ملفات خربت ورجعت من آخر نسخة سليمة. */
export const recoveredFiles = () => (inApp ? invoke<string[]>("recovered_files") : Promise.resolve([] as string[]));

/** وين وصل تحديث الأسعار (null = ما فيه تحديث شغال). */
export const wishlistProgress = () => (inApp ? invoke<{ step: string; done: number; total: number } | null>("wishlist_progress") : Promise.resolve(null));

/** ملاحظتك على اللعبة (نص فاضي لو ما فيه). */
export const gameNote = (id: string) => (inApp ? invoke<{ text: string; updated: number }>("game_note", { id }) : Promise.resolve({ text: "", updated: 0 }));
export const setGameNote = (id: string, text: string) => (inApp ? invoke<void>("set_game_note", { id, text }) : Promise.resolve());

/** يكتب خطأ في السجل (أخطاء الواجهة نفسها). */
export const logError = (place: string, message: string) => (inApp ? rawInvoke<void>("log_error", { place, message }).catch(() => {}) : Promise.resolve());
export const errorLog = () => (inApp ? rawInvoke<string>("error_log") : Promise.resolve("2026-11-24 17:22:40 [measure] Marvel Rivals (steam:2767030): PresentMon recorded no frames\n2026-11-24 18:01:02 [wishlist_state] HTTP 429"));
export const clearErrorLog = () => invoke<void>("clear_error_log");
/** يحفظ السجل في ملف: يسألك وين. يرجع كم سطر، أو null لو لغيت. */
export async function exportErrorLog(): Promise<number | null> {
  const path = await save({ defaultPath: "M-Launcher-errors.txt", filters: [{ name: "Text", extensions: ["txt"] }] });
  if (!path) return null;
  return invoke<number>("export_error_log", { path });
}

/** إنجازات Steam للعبة (null = ما فيها). */
export const gameAchievements = (id: string) => invoke<Achievements | null>("game_achievements", { id });

/** «التخزين» في الإعدادات. */
export interface StorageInfo {
  totalMb: number;
  cacheMb: number;
  dataMb: number;
}
export interface UnusedGame {
  id: string;
  name: string;
  platform: string;
  drive: string;
  gb: number;
  /** ثواني يونكس، 0 = ما فيه وقت لعب مسجّل */
  lastPlayed: number;
}
export interface InstalledStorageGame {
  id: string;
  name: string;
  platform: string;
  drive: string;
  path: string | null;
  gb: number | null;
}
export const storageInfo = () => (inApp ? invoke<StorageInfo>("storage_info") : Promise.resolve({ totalMb: 117.8, cacheMb: 71.2, dataMb: 46.6 }));
export const storageClean = () => invoke<number>("storage_clean");
export const installedGamesStorage = () =>
  inApp
    ? invoke<InstalledStorageGame[]>("installed_games_storage")
    : Promise.resolve<InstalledStorageGame[]>([
        { id: "steam:2767030", name: "Marvel Rivals", platform: "steam", drive: "D:", path: "D:\\SteamLibrary\\steamapps\\common\\Marvel Rivals", gb: 62.4 },
        { id: "steam:1091500", name: "Cyberpunk 2077", platform: "steam", drive: "D:", path: "D:\\SteamLibrary\\steamapps\\common\\Cyberpunk 2077", gb: 75.8 },
        { id: "epic:hades", name: "Hades", platform: "epic", drive: "C:", path: "C:\\Program Files\\Epic Games\\Hades", gb: 15.1 },
      ]);
export const unusedGames = (days: number) =>
  inApp
    ? invoke<UnusedGame[]>("unused_games", { days })
    : Promise.resolve<UnusedGame[]>([
        { id: "steam:3321460", name: "Crimson Desert Enhanced", platform: "steam", drive: "D:", gb: 141.7, lastPlayed: 0 },
        { id: "steam:1091500", name: "Cyberpunk 2077", platform: "steam", drive: "D:", gb: 75.8, lastPlayed: 0 },
        { id: "steam:381210", name: "Dead by Daylight", platform: "steam", drive: "C:", gb: 62.2, lastPlayed: Date.now() / 1000 - 86400 * 130 },
        { id: "epic:hades", name: "Hades", platform: "epic", drive: "C:", gb: 15.1, lastPlayed: Date.now() / 1000 - 86400 * 220 },
      ]);
export interface UninstallOutcome {
  mode: "deleted" | "launched";
  message: string;
  rescan: boolean;
}
export const uninstallGame = (id: string) => invoke<UninstallOutcome>("uninstall_game", { id });
export const addSteamAccount = () => (inApp ? invoke<void>("add_steam_account") : Promise.resolve());

/** البرنامج مبني مع HowLongToBeat؟ */
export const openNotices = () => (inApp ? invoke<void>("open_notices") : Promise.resolve());
/** MESH Ranks انثبت مع البرنامج؟ (اختياري في المثبّت) */
export const hasMeshRanks = () => (inApp ? invoke<boolean>("has_mesh_ranks") : Promise.resolve(true));

/** يفتح MESH Ranks اللي ينزل مع البرنامج (يسأل ويندوز «نعم/لا» لأنه يشتغل كمسؤول). */
export const openMeshRanks = () => (inApp ? invoke<boolean>("open_mesh_ranks") : Promise.resolve(false));
export const hasLocalAchievements = () => (inApp ? invoke<boolean>("has_local_achievements") : Promise.resolve(false));
export const epicLogin = () => (inApp ? invoke<void>("epic_login") : Promise.resolve());
export const epicLogout = () => (inApp ? invoke<void>("epic_logout") : Promise.resolve());
export const epicAccount = () => (inApp ? invoke<string | null>("epic_account") : Promise.resolve(null));

/** التحميل السريع لألعاب Epic عبر Legendary (للتحميل فقط؛ التشغيل يظل رسمي). */
export const legendaryStatus = () =>
  inApp
    ? invoke<LegendaryStatus>("legendary_status")
    : Promise.resolve<LegendaryStatus>({ binaryInstalled: true, loggedIn: false, account: null, baseDir: "D:\\Epic Games" });
export const legendarySetDir = (dir: string) => invoke<string>("legendary_set_dir", { dir });
export const legendaryLogin = () => (inApp ? invoke<void>("legendary_login") : Promise.resolve());
export const legendaryLogout = () => (inApp ? invoke<void>("legendary_logout") : Promise.resolve());
export const legendaryActive = () =>
  inApp ? invoke<EpicDownloadProgress | null>("legendary_active") : Promise.resolve(null);
export const legendaryCancel = () => (inApp ? invoke<boolean>("legendary_cancel") : Promise.resolve(false));
export const legendaryInstall = (gameId: string, baseDir: string) =>
  invoke<string>("legendary_install", { gameId, baseDir });

export function onLegendaryLogin(handler: (name: string | null, err?: string) => void) {
  if (!inApp) return () => {};
  const ok = listen<string>("legendary-login", (e) => handler(e.payload));
  const fail = listen<string>("legendary-login-failed", (e) => handler(null, e.payload));
  return () => {
    void ok.then((f) => f());
    void fail.then((f) => f());
  };
}

export function onEpicDlProgress(handler: (progress: EpicDownloadProgress) => void) {
  if (!inApp) return () => {};
  const off = listen<EpicDownloadProgress>("epic-dl-progress", (e) => handler(e.payload));
  return () => void off.then((f) => f());
}

/** وصل عرض مجاني جديد على Steam (يحدّث شريط المجانيات في الرئيسية لحظياً). */
export function onFreeGamesUpdated(handler: () => void) {
  if (!inApp) return () => {};
  const off = listen("free-games-updated", () => handler());
  return () => void off.then((f) => f());
}
export const hasHltb = () => (inApp ? invoke<boolean>("has_hltb") : Promise.resolve(false));

/** شاشات الترحيب (أول مرة بس). في المتصفح: لو الرابط فيه ?welcome */
export const welcomeNeeded = () => (inApp ? invoke<boolean>("welcome_needed") : Promise.resolve(location.search.includes("welcome")));
export const welcomeDone = () => (inApp ? invoke<void>("welcome_done") : Promise.resolve());

/** متى نزلت كل لعبة مثبتة (ثواني يونكس)، لقائمة «جديد». */
export const installedTimes = () => (inApp ? invoke<Record<string, number>>("installed_times") : Promise.resolve({} as Record<string, number>));

/** وين يودّي الإشعار لما ينضغط. */
export type NotificationOpen = { kind: "game"; id: string } | { kind: "wishlist"; id: string | null } | { kind: "home" } | { kind: "policy" };

/** إشعار انضغط (والواجهة مفتوحة). */
export function onNotificationOpen(handler: (open: NotificationOpen) => void) {
  if (!inApp) return () => {};
  const off = listen<NotificationOpen>("notification-open", (e) => handler(e.payload));
  return () => void off.then((f) => f());
}

/** إشعار انضغط والواجهة كانت مقفولة: ناخذه أول ما تفتح (ويتمسح). */
export const takeNotificationOpen = () => (inApp ? invoke<NotificationOpen | null>("take_notification_open") : Promise.resolve(null));

/** إعدادات «الكؤوس». */
export interface TrophySettings {
  enabled: boolean;
  sound: boolean;
  position: "top-left" | "top-right";
}
export const trophySettings = () => (inApp ? invoke<TrophySettings>("trophy_settings") : Promise.resolve({ enabled: true, sound: true, position: "top-left" } as TrophySettings));
export const setTrophySettings = (settings: TrophySettings) => invoke<void>("set_trophy_settings", { settings });
/** زر «جرّب»: يطلّع شكل الدرجة فوق الشاشة. */
export const trophyTest = (kind: "bronze" | "silver" | "gold" | "platinum") => invoke<void>("trophy_test", { kind });
/** يفتح إعدادات Steam. */
export const openSteamSettings = () => invoke<void>("open_steam_settings");

/** هل إشعارات Steam داخل الألعاب مطفية؟ null لو Steam مو مثبّت. */
export const steamToastsMuted = () => (inApp ? invoke<boolean | null>("steam_toasts_muted") : Promise.resolve(false));

/** يطفي أو يشغّل إشعارات Steam داخل الألعاب تلقائياً (DisableToastsInGame). */
export const setSteamToastsMuted = (disable: boolean) => invoke<void>("set_steam_toasts_muted", { disable });

export interface PlatinumGame {
  id: string;
  name: string;
  total: number;
  platinumTitle: string;
  hours: number | null;
}

export interface ClosestGame {
  id: string;
  name: string;
  unlocked: number;
  total: number;
  pct: number;
  remaining: number;
}

/** ملخص مستوى ونقاط الكؤوس (بأسلوب بلايستيشن 1–999). */
export interface TrophyProfile {
  level: number;
  rank: "bronze" | "silver" | "gold" | "platinum";
  points: number;
  progressPct: number;
  pointsToNext: number;
  bronze: number;
  silver: number;
  gold: number;
  platinum: number;
  total: number;
  gamesWithTrophies: number;
  platinumGames: PlatinumGame[];
  closestGames: ClosestGame[];
}

export const trophyProfile = () =>
  inApp
    ? invoke<TrophyProfile>("trophy_profile")
    : Promise.resolve<TrophyProfile>({
        level: 42,
        rank: "bronze",
        points: 2490,
        progressPct: 50,
        pointsToNext: 30,
        bronze: 84,
        silver: 22,
        gold: 6,
        platinum: 1,
        total: 113,
        gamesWithTrophies: 14,
        platinumGames: [{ id: "steam:620", name: "Portal 2", total: 51, platinumTitle: "Aperture Legend", hours: 28 }],
        closestGames: [{ id: "steam:1091500", name: "Cyberpunk 2077", unlocked: 53, total: 57, pct: 93, remaining: 4 }],
      });
