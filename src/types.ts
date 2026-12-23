import { tr } from "./i18n";
/** "external" = لعبة مو من متجر، أضافها المستخدم باختيار ملف exe. */
export type Platform =
  | "steam"
  | "epic"
  | "xbox"
  | "battlenet"
  | "riot"
  | "rockstar"
  | "gog"
  | "ea"
  | "ubisoft"
  | "amazon"
  | "itch"
  | "external";

export const PLATFORM_LABEL: Record<Platform, string> = {
  steam: "Steam",
  epic: "Epic",
  xbox: "Xbox",
  battlenet: "Battle.net",
  riot: "Riot",
  rockstar: "Rockstar",
  gog: "GOG",
  ea: "EA",
  ubisoft: "Ubisoft",
  amazon: "Amazon",
  itch: "itch.io",
  external: tr("خارجية", "External"),
};

/** طريقة التشغيل: رابط يفتحه المتجر (steam://...) أو ملف exe مباشر (مع معاملات اختيارية). */
export interface LaunchTarget {
  kind: "uri" | "exe" | "shell";
  target: string;
  args?: string[];
}

/** المدد بالساعات. null يعني ما عندنا بيانات، وما نخمّن. */
export interface TimeToBeat {
  story: number | null;
  extras: number | null;
  complete: number | null;
  /** لعبة أونلاين أو بدون نهاية: ما لها مدة إنهاء */
  endless: boolean;
}

/** لازم يطابق `src-tauri/src/game.rs`. */
export interface Game {
  /** معرّف ثابت عندنا: "<platform>:<platformId>" */
  id: string;
  name: string;
  platform: Platform;
  /** معرّف اللعبة عند المتجر (رقم Steam، AppName في Epic، مسار exe للخارجية) */
  platformId: string;
  installPath: string | null;
  installed: boolean;
  /** مسار ملف محلي أو رابط للغلاف العمودي (2:3) */
  coverPath: string | null;
  /** رابط بديل لو coverPath ما اشتغل */
  coverFallback: string | null;
  /** نفس اللعبة في متاجر ثانية، لما تكون مثبتة من أكثر من متجر */
  alternatives: { platform: Platform; launch: LaunchTarget }[];
  launch: LaunchTarget | null;
  timeToBeat: TimeToBeat;
  /** تاريخ ISO لآخر مرة انلعبت */
  lastPlayed: string | null;
  /** لألعاب Steam لما فيه مفاتيح: لك (مؤكدة)، عائلة، أو ما تأكدنا (يا عائلة يا مسترجعة). */
  ownership?: "mine" | "family" | "unsure" | null;
  /** اسم الحساب اللي يملكها. */
  owner?: string | null;
}

export type PerfImpact = "light" | "medium" | "heavy";

export type Tier = "low" | "mid" | "high";

export const TIER_LABEL: Record<Tier, string> = { low: tr("ضعيف", "Low-end"), mid: tr("متوسط", "Mid-range"), high: tr("قوي", "High-end") };

export interface PresetSetting {
  /** الاسم مثل ما يطلع داخل اللعبة */
  name: string;
  /** القائمة اللي فيها الإعداد داخل اللعبة */
  menu: string | null;
  value: string;
  /** وش يسوي الإعداد، بسطر واحد. فاضي في الإعدادات اللي ما لها شرح */
  what: string;
  /** ليش هالقيمة. فاضي في الإعدادات اللي ما لها شرح */
  why: string;
  impact: PerfImpact | "";
  /** القيمة ما انجربت على اللعبة فعلياً */
  verify: boolean;
}

export type ProfileId = "quality" | "performance" | "tested";

export const PROFILE_LABEL: Record<ProfileId, string> = {
  quality: tr("جودة", "Quality"),
  performance: tr("أداء", "Performance"),
  tested: tr("مختبرة", "Tested"),
};

export type Confidence = "high" | "medium" | "low";

export const CONFIDENCE_LABEL: Record<Confidence, string> = {
  high: tr("تقدير قريب من قياس حقيقي", "Estimate close to a real measurement"),
  medium: tr("تقدير مبني على قياس قريب", "Estimate based on a similar measurement"),
  low: tr("تقدير بدون قياس مباشر", "Estimate without a direct measurement"),
};

export interface PresetSource {
  name: string;
  title: string;
  url: string;
  /** تاريخ النشر YYYY-MM-DD */
  date: string;
  testedOn: string;
}

/** مجموعة إعدادات وحدة: وضع الجودة، وضع الأداء، أو المختبرة من مصدر. */
export interface PresetProfile {
  id: ProfileId;
  /** الفريمات المتوقعة (للجودة والأداء) */
  fps: string | null;
  confidence: Confidence | null;
  /** كيف وصلنا للرقم */
  basis: string | null;
  /** الجهاز اللي انحسبت له الأرقام */
  builtFor: string | null;
  /** مصدر الاختبار (للمختبرة) */
  source: PresetSource | null;
  settings: PresetSetting[];
}

export type OptimizationRating = "bad" | "average" | "good" | "unknown";
export type Bottleneck = "cpu" | "gpu" | "balanced" | "unknown";

export const RATING_LABEL: Record<OptimizationRating, string> = {
  bad: tr("تحسين سيئ", "Poorly optimized"),
  average: tr("تحسين عادي", "Average optimization"),
  good: tr("تحسين زين", "Well optimized"),
  unknown: tr("فهم تلقائي", "Automatic profile"),
};

export const BOTTLENECK_LABEL: Record<Bottleneck, string> = {
  cpu: tr("المعالج هو الحد", "CPU-limited"),
  gpu: tr("كرت الشاشة هو الحد", "GPU-limited"),
  balanced: tr("متوازنة", "Balanced"),
  unknown: tr("الحد ما نعرفه", "Limit unknown"),
};

/** وش نفهم عن تحسين اللعبة */
export interface Optimization {
  rating: OptimizationRating;
  bottleneck: Bottleneck;
  engine: string | null;
  summary: string;
  points: string[];
}

/** قياس حقيقي انبنى عليه التقدير */
export interface Anchor {
  text: string;
  /** بدون رابط = قياس من جهاز المستخدم نفسه */
  url: string | null;
}

/** لازم يطابق `PresetView` في `src-tauri/core/src/presets.rs`. */
export interface Preset {
  tier: Tier;
  /** وين اللعبة تحفظ إعداداتها على هالجهاز */
  configPath: string | null;
  configExists: boolean;
  configNote: string | null;
  optimization: Optimization | null;
  anchors: Anchor[];
  /** الجودة، ثم الأداء، ثم المختبرة إذا موجودة */
  profiles: PresetProfile[];
  /** فهم تلقائي من ملفات اللعبة، مو من ملف مكتوب لها */
  auto: boolean;
}

export interface Device {
  hardware: {
    gpu: string;
    vramGb: number;
    cpu: string;
    threads: number;
    ramGb: number;
    width: number;
    height: number;
    refresh: number;
  };
  tier: Tier;
}

export type FindingLevel = "high" | "medium" | "low" | "info";

export const LEVEL_LABEL: Record<FindingLevel, string> = {
  high: tr("تأثير كبير", "Big impact"),
  medium: tr("تأثير متوسط", "Medium impact"),
  low: tr("تأثير بسيط", "Small impact"),
  info: tr("عن اللعبة", "About the game"),
};

/** لازم يطابق `Report` في `src-tauri/core/src/diagnose.rs`. */
export interface DiagnoseReport {
  game: string;
  gameRunning: boolean;
  /** مرتبة من الأكثر تأثير للأقل */
  findings: { level: FindingLevel; title: string; why: string; fix: string[] }[];
  /** اللي انفحص وطلع سليم */
  checked: string[];
  tookMs: number;
}

/** التوقع قبل التشغيل. لازم يطابق `Estimate` في `src-tauri/core/src/estimate.rs`. */
export interface Estimate {
  level: "recommended" | "minimum";
  requirement: string;
  matchedGpu: string;
  userGpu: string;
  fps1440: [number, number];
  fps1080: [number, number];
  basis: string;
  url: string;
}

/** قياس جلسة لعب. لازم يطابق `Session` في `src-tauri/core/src/measure.rs`. */
export interface Measurement {
  date: string;
  exe: string;
  seconds: number;
  frames: number;
  fpsAvg: number;
  fpsLow1: number;
  gpuBusy: number;
  limit: "gpu" | "cpu" | "cap";
  stuttersPerMin: number;
  /** ثواني القوائم والتحميل اللي انشالت من القياس. */
  skippedSeconds?: number;
}

/** تغيير واحد في ملف اللعبة. لازم يطابق `Change` في `src-tauri/core/src/apply.rs`. */
export interface SettingChange {
  key: string;
  label: string;
  from: string;
  to: string;
  /** القيم بكلام مفهوم («منخفض» بدل 0). */
  fromName?: string;
  toName?: string;
}

/** خطة تطبيق الإعدادات على ملف اللعبة. لازم يطابق `Plan` في `apply.rs`. */
export interface ApplyPlan {
  file: string | null;
  changes: SettingChange[];
  note: string;
  backedUp: boolean;
  /** وش صار بعد آخر تطبيق (الفريمات قبل وبعد، أو إن اللعبة رفضت). */
  result: string | null;
  /** يوم آخر تطبيق (YYYY-MM-DD)، يتعلّم على رسم الأداء. */
  appliedOn?: string | null;
}

/** حساب Steam على هالجهاز. لازم يطابق `Account` في `steam_owned.rs`. */
export interface SteamAccount {
  id: number;
  name: string;
  /** الاسم في MESH Account Switcher إذا الحساب فيه. */
  nickname: string | null;
  games: number;
  selected: boolean;
  /** true = مؤكد من Steam، false = خاص، null = ما فيه مفاتيح. */
  verified: boolean | null;
  /** مسار صورة الحساب على الجهاز. */
  avatar: string | null;
}

/** لعبة Steam مسترجعة وملفاتها لسا على الجهاز. */
export interface Leftover {
  appId: string;
  name: string;
  path: string | null;
  sizeGb: number;
}

/** حساب Steam نبدّل له قبل التشغيل. لازم يطابق `Target` في `account_switch.rs`. */
export interface SwitchTarget {
  account: number;
  name: string;
}

/** حساب Steam عنده اللعبة. لازم يطابق `Choice` في `account_switch.rs`. */
export interface AccountChoice {
  account: number;
  name: string;
  minutes: number;
  active: boolean;
  /** مسار صورة الحساب على الجهاز. */
  avatar: string | null;
  /** رانك اللعبة من MESH Ranks (إذا كانت من الألعاب المدعومة). */
  rank: RankInfo | null;
}

/** حساب في الإعدادات. لازم يطابق `Badge` في `account_switch.rs`. */
export interface AccountBadge {
  account: number;
  name: string;
  active: boolean;
  avatar: string | null;
  rank: RankInfo | null;
  /** كل الرانكات المسجّلة لهذا الحساب في MESH Ranks موزعة حسب معرّف اللعبة. */
  ranks?: Record<string, RankInfo>;
}

export interface DiskSpace {
  mount: string;
  freeGb: number;
  totalGb: number;
}

/** تنزيل أو تحديث في Steam أو Epic. لازم يطابق `Download` في `game.rs`. */
export interface Download {
  /** null لما المتجر ما يقول (Epic) */
  percent: number | null;
  running: boolean;
  /** true = تحديث للعبة مثبتة، false = تنزيل لعبة مو مثبتة */
  update: boolean;
}

/** تفاصيل اللعبة من متجر Steam. لازم يطابق `details.rs`. */
export interface GameDetails {
  steamId: string;
  description: string;
  genres: string[];
  developers: string[];
  publishers: string[];
  release: string | null;
  metacritic: number | null;
  screenshots: string[];
  trailers: { name: string; hls: string; thumbnail: string }[];
}

export interface UserList {
  id: string;
  name: string;
  games: string[];
}

/** المخفية وقوائمك. لازم يطابق `collections.rs`. */
export interface Collections {
  hidden: string[];
  lists: UserList[];
}

export interface PlayStats {
  /** يوم -> لعبة -> ثواني (من البرنامج) */
  daily: Record<string, Record<string, number>>;
  /** دقايق آخر أسبوعين لكل لعبة */
  twoWeeks: Record<string, number>;
}

/** خبر أو تحديث من المطوّر في Steam. لازم يطابق `news.rs`. */
export interface NewsItem {
  title: string;
  url: string;
  /** ثواني يونكس */
  date: number;
  summary: string;
  isUpdate: boolean;
}

/** لعبة مجانية هالفترة (Epic أو Steam 100%). لازم يطابق `epic_free.rs` و `steam_free.rs`. */
export interface FreeGame {
  title: string;
  /** المتجر: "epic" أو "steam" */
  store?: "epic" | "steam";
  /** رقم اللعبة في Steam (لفتحها مباشرة داخل تطبيق Steam) */
  appId?: string | null;
  url: string;
  image: string | null;
  wideImage?: string | null;
  description?: string | null;
  starts: string;
  ends: string;
  /** مجانية الحين (false = جاية) */
  now: boolean;
}

export interface SaveBackup {
  /** ثواني يونكس */
  when: number;
  bytes: number;
}

/** وين تحفظ اللعبة ونسخها. لازم يطابق `saves.rs`. */
export interface SaveInfo {
  locations: string[];
  backups: SaveBackup[];
  folder: string | null;
}

/** قبل اللعب وبعده. لازم يطابق `session.rs`. */
export interface SessionSettings {
  backupSaves: boolean;
  powerPlan: boolean;
  closeApps: string[];
  /** حالتك في Discord */
  discord?: boolean;
  /** إشعار ملخص بعد ما تخلص لعب */
  summary?: boolean;
  /** Ctrl+Alt+M يفتح البرنامج من أي مكان */
  shortcut?: boolean;
}

export interface AppChoice {
  name: string;
  exe: string;
  /** "running" = مفتوح الحين، "desktop" = اختصار على سطح المكتب */
  source: string;
}

/** من أكثر الألعاب لعباً في Steam. لازم يطابق `steam_top.rs`. */
export interface TopGame {
  rank: number;
  appId: string;
  name: string;
  peak: number;
  lastWeekRank: number;
}

/** قائمة الرغبات. لازم يطابق `wishlist.rs`. */
export interface WishSettings {
  local: string[];
  accounts: number[];
  stores: string[];
  /** دول Steam للمقارنة (فاضي = دولة العملة اللي اخترتها). */
  regions: string[];
  /** السعر اللي تبيه لكل لعبة بالريال. */
  targets?: Record<string, number>;
  /** نفس السعر مثل ما كتبته (لو بعملة غير الريال)، عشان ما يتحرك مع سعر الصرف. */
  targetInputs?: Record<string, { amount: number; currency: string }>;
  /** العملة اللي تنعرض فيها الأسعار (USD، EUR، GBP، CNY، RUB، SAR). */
  currency?: string;
  /** الحساب اللي تنفتح عليه صفحات Steam (null = اسألني). */
  storeAccount?: number | null;
  /** ألعاب حذفها المستخدم وكانت جاية من قائمة رغبات Steam عامة عشان ما ترجع مع المزامنة. */
  hidden?: string[];
}

/** أقل سعر شفناه للعبة. */
export interface PriceLow {
  sar: number;
  atWhere: string;
  seen: number;
}

export interface RegionPrice {
  country: string;
  currency: string;
  price: string;
  discount: number;
  /** تقريباً بالريال. */
  sar: number | null;
  /** متى ينتهي التخفيض. */
  ends?: number | null;
}

export interface WishItem {
  appId: string;
  name: string;
  from: string[];
  steam: { price: string; original: string | null; discount: number; ends: number | null; free: boolean; cents?: number } | null;
  regions?: RegionPrice[];
  /** لو ما نزلت للحين: متى بتنزل. */
  coming?: { date: number | null; display: string; text: string | null } | null;
  /** مجانية على Epic الحين (now) أو جاية. */
  epic?: { url: string; now: boolean; starts: string; ends: string } | null;
  /** مدة اللعبة من HowLongToBeat. */
  length?: TimeToBeat | null;
  deals: { storeId: string; price: number; normal: number; savings: number; dealId: string }[];
  /** حزم Steam أرخص لك من اللعبة لحالها (لأن عندك باقيها)، وحدة لكل دولة. */
  bundles?: BundleDeal[];
  /** أرقام الحسابات اللي اللعبة في قائمة رغباتها. */
  fromAccounts?: number[];
}

/** حزمة في Steam تطلع لك أرخص من اللعبة لحالها («كمّل مجموعتك»). */
export interface BundleDeal {
  bundleId: number;
  name: string;
  country: string;
  /** سعرك أنت بعملة الدولة. */
  price: string;
  sar: number | null;
  /** سعر اللعبة لحالها في نفس الدولة. */
  alone: string;
  discount: number;
  /** الحساب اللي عنده باقي الحزمة. */
  account: number;
  accountName: string;
  owned: string[];
  extra: string[];
}

/** سعر اللعبة في يوم (بالريال). */
export interface PricePoint {
  day: number;
  steam: Record<string, number>;
  store: number | null;
}

export interface WishState {
  settings: WishSettings;
  items: WishItem[];
  stores: Record<string, string>;
  fetchedAt: number;
  /** كم لعبة في قائمة كل حساب. */
  accountCounts?: Record<string, number>;
  /** حسابات بروفايلها خاص. */
  private?: number[];
  /** كم وحدة من كل عملة = ريال واحد. */
  rates?: Record<string, number>;
  /** حسابات سجّلت دخولها في نافذة Steam داخل البرنامج. */
  signedIn?: WebLogin[];
  /** أقل سعر شفناه لكل لعبة. */
  lows?: Record<string, PriceLow>;
}

/** حساب Steam سجّلت دخوله في البرنامج. */
export interface WebLogin {
  account: number;
  slot: string;
  name: string;
  /** الدخول انتهى: لازم يدخل من جديد. */
  expired: boolean;
}

/** رانك من MESH Ranks. لازم يطابق `RankInfo` في `ranks.rs`. */
export interface RankInfo {
  game: string;
  rank: string;
  level: number | null;
  change: "up" | "down" | null;
  prevRank: string | null;
  updated: string | null;
  gameName: string | null;
  icon: string | null;
  roles?: Record<string, string>;
}

/** التطبيق التلقائي بعد كل قياس. لازم يطابق `AutoApply` في `apply.rs`. */
export interface AutoApply {
  enabled: boolean;
  mode: "quality" | "performance";
}

export const LIMIT_LABEL: Record<Measurement["limit"], string> = {
  gpu: tr("كرت الشاشة هو الحد", "The GPU is the limit"),
  cpu: tr("المعالج هو الحد (الكرت عنده قوة زايدة)", "The CPU is the limit (the GPU has headroom)"),
  cap: tr("الفريمات مقفولة (من اللعبة أو حد الشاشة)", "Frame rate is capped (by the game or your screen)"),
};

/** رادار التخفيضات حسب ذوقك. */
export interface RadarPick {
  appId: string;
  name: string;
  savings: number;
  price: number;
  normal: number;
  dealId: string;
  score: number;
  why: string[];
}

export interface RadarLoves {
  loves: [string, string][];
  ignore: string[];
}

export interface Radar {
  fetchedAt: number;
  picks: RadarPick[];
  taste: string[];
  loves: RadarLoves;
}

/** «سنتك في الألعاب». لازم يطابق `recap.rs`. */
export interface Recap {
  year: number;
  trackingSince: string | null;
  totalSecs: number;
  daysPlayed: number;
  gamesPlayed: number;
  top: { id: string; name: string; secs: number }[];
  /** ثواني كل شهر، يناير أول */
  months: number[];
  busiestDay: [string, number] | null;
  longest: { id: string; name: string; secs: number; day: string } | null;
  fpsAvg: number | null;
  fpsSessions: number;
  bestFps: [string, number] | null;
  allTimeMinutes: number;
  /** الألعاب اللي لعبتها هالسنة (Steam و Epic وغيرها)، مع كل وقتك فيها. */
  library: { id: string; name: string; platform: string; minutes: number; lastPlayed: number }[];
}

/** إنجازات Steam. لازم يطابق `achievements.rs`. */
export interface Achievement {
  api: string;
  name: string;
  desc: string;
  icon: string | null;
  iconGray: string | null;
  hidden: boolean;
  unlocked: boolean;
  /** متى فتحته (ثواني يونكس) */
  at: number | null;
  /** كم % من اللاعبين فتحوه */
  percent: number | null;
}

export interface Achievements {
  total: number;
  unlocked: number;
  account: string | null;
  list: Achievement[];
}

/** حالة التحميل السريع لألعاب Epic (Legendary). لازم يطابق `legendary.rs`. */
export interface LegendaryStatus {
  binaryInstalled: boolean;
  loggedIn: boolean;
  account: string | null;
  baseDir: string;
}

/** تقدّم التحميل السريع للعبة Epic عبر Legendary. لازم يطابق `legendary.rs`. */
export interface EpicDownloadProgress {
  gameId: string;
  appName: string;
  gameName: string;
  baseDir: string;
  phase: "tool" | "preparing" | "downloading" | "verifying" | "registering" | "done" | "cancelled" | "error";
  percent: number;
  downloadedMib: number;
  totalMib: number;
  speedMibS: number;
  eta: string | null;
  message: string | null;
}
