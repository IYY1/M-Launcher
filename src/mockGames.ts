import type { DiagnoseReport, Device, Game, Platform, Preset, PresetProfile } from "./types";

// بيانات وهمية للمرحلة 0 فقط. تنحذف لما يجي الاكتشاف الحقيقي في المرحلة 1.

const steamCover = (appId: number) =>
  `https://cdn.cloudflare.steamstatic.com/steam/apps/${appId}/library_600x900.jpg`;

function mock(
  platform: Platform,
  platformId: string,
  name: string,
  coverAppId: number | null,
  hours: [number, number, number] | null,
  installed: boolean,
  lastPlayed: string | null,
): Game {
  return {
    id: `${platform}:${platformId}`,
    name,
    platform,
    platformId,
    installPath: installed ? `D:\\Games\\${name}` : null,
    installed,
    coverPath: coverAppId ? steamCover(coverAppId) : null,
    coverFallback: null,
    alternatives: name === "Control" ? [{ platform: "epic", launch: { kind: "uri", target: "" } }] : [],
    launch: null,
    timeToBeat: hours
      ? { story: hours[0], extras: hours[1], complete: hours[2], endless: false }
      : { story: null, extras: null, complete: null, endless: name === "Hi-Fi Rush" },
    lastPlayed,
  };
}

export const MOCK_GAMES: Game[] = [
  mock("epic", "Min", "Hades", 1145360, [22, 45, 95], true, "2026-11-02"),
  mock("steam", "870780", "Control", 870780, [12, 18, 27], true, "2026-11-10"),
  mock("gog", "1459256379", "Firewatch", 383870, [4, 5, 6], true, "2026-06-21"),
  // بدون مدد عن قصد: تمثل لعبة أونلاين بدون نهاية في المعاينة.
  mock("steam", "1817230", "Hi-Fi Rush", 1817230, null, true, "2026-09-14"),
  mock("steam", "620", "Portal 2", 620, [9, 14, 22], true, "2026-10-30"),
  mock("steam", "1332010", "Stray", 1332010, [5, 7, 10], true, null),
  mock("gog", "1207664423", "Inside", 304430, [4, 4, 5], false, "2025-12-01"),
  mock("xbox", "9PP5G1F0C2B6", "Halo Infinite", 1240440, [11, 22, 46], true, "2026-11-20"),
  mock("epic", "unknown", "لعبة بدون بيانات", null, null, false, null),
];

export const MOCK_DEVICE: Device = {
  hardware: {
    gpu: "NVIDIA GeForce RTX 4070",
    vramGb: 12,
    cpu: "AMD Ryzen 5 7600",
    threads: 12,
    ramGb: 31.9,
    width: 2560,
    height: 1440,
    refresh: 144,
  },
  tier: "high",
};

const mode = (
  id: "quality" | "performance",
  fps: string,
  confidence: "high" | "medium" | "low",
  basis: string,
  settings: [string, string, string][],
): PresetProfile => ({
  id,
  fps,
  confidence,
  basis,
  builtFor: "RTX 4070 · Ryzen 5 7600 · 2560×1440",
  source: null,
  settings: settings.map(([name, value, why]) => ({
    name,
    menu: null,
    value,
    what: "",
    why,
    impact: "",
    verify: false,
  })),
});

export const MOCK_PRESETS: Record<string, Preset> = {
  "steam:870780": {
    tier: "high",
    configPath: "C:\\Users\\you\\Documents\\My Games\\Control\\renderer.ini",
    configExists: true,
    configNote: null,
    optimization: {
      rating: "good",
      bottleneck: "gpu",
      engine: "Northlight",
      summary: "تحسينها زين، والفرق كله في Ray Tracing: بدونه خفيفة، ومعه من أثقل الألعاب.",
      points: [
        "Ray Tracing فيها من أحلى التطبيقات، بس ياخذ نص الفريمات.",
        "DLSS فيها نسخة قديمة، والصورة معه أنعم من اللازم.",
      ],
    },
    auto: false,
    anchors: [
      { text: "RTX 4070 على 1440p بإعدادات High بدون Ray Tracing: 140 فريم (مثال).", url: "https://example.com/" },
      { text: "على هالجهاز نفسه: مع Ray Tracing الفريمات 70–80. قياس صاحب الجهاز.", url: null },
    ],
    profiles: [
      mode("quality", "70–85", "high", "قياس على هالجهاز نفسه مع Ray Tracing.", [
        ["Ray Tracing", "High", "أحلى شكل للعبة، وكرتك يتحمله على 1440p."],
        ["DLSS", "Quality", "يعوض ثقل Ray Tracing."],
      ]),
      mode("performance", "130–150", "medium", "القياس بدون Ray Tracing هو 140. الباقي استنتاج.", [
        ["Ray Tracing", "Off", "أثقل شي في اللعبة."],
        ["Volumetric Lighting", "Medium", "ثقيل والفرق بسيط."],
      ]),
      {
        id: "tested",
        fps: null,
        confidence: null,
        basis: null,
        builtFor: null,
        source: {
          name: "OC3D",
          title: "Example review",
          url: "https://overclock3d.net/",
          date: "2023-09-30",
          testedOn: "اختبار داخلي عندهم على AMD RX 7900 XT",
        },
        settings: [
          {
            name: "Ray Tracing",
            menu: "Display",
            value: "Off",
            what: "انعكاسات وإضاءة تنحسب مثل الضوء الحقيقي.",
            why: "المصدر يقول إنه أول إعداد تطفيه إذا تبي فريمات.",
            impact: "heavy",
            verify: false,
          },
        ],
      },
    ],
  },
  // لعبة عندها الوضعين بس، بدون مختبرة وبدون مسار.
  "steam:620": {
    tier: "high",
    configPath: null,
    configExists: false,
    configNote: null,
    optimization: {
      rating: "good",
      bottleneck: "balanced",
      engine: "Source",
      summary: "لعبة قديمة وخفيفة، أي جهاز حديث يشغلها على أعلى شي.",
      points: [],
    },
    anchors: [],
    auto: false,
    profiles: [
      mode("quality", "300+", "low", "تقدير: اللعبة من 2011 وما تحتاج شي.", [["Anti-Aliasing", "8x MSAA", "الكرت فاضي، فخله ينعّم الصورة."]]),
      mode("performance", "300+", "low", "نفس الجودة، اللعبة ما تحتاج تنازلات.", [["Vertical Sync", "Off", "أقل تأخير."]]),
    ],
  },
};

/** نتيجة فحص وهمية لمعاينة الشكل في المتصفح. */
export const MOCK_DIAGNOSIS: DiagnoseReport = {
  game: "Control",
  gameRunning: false,
  tookMs: 1100,
  findings: [
    {
      level: "high",
      title: "شاشتك شغالة على 60Hz وهي تدعم 144Hz",
      why: "مهما طلّعت اللعبة فريمات، الشاشة تعرض 60 بس في الثانية.",
      fix: ["افتح Settings من قائمة ابدأ.", "روح System ثم Display ثم Advanced display.", "من Choose a refresh rate اختر 144Hz."],
    },
    {
      level: "medium",
      title: "القرص C: شبه ممتلئ: 40 جيجا فاضية بس",
      why: "اللعبة وكرت الشاشة يحتاجون مساحة يحفظون فيها ملفات مؤقتة.",
      fix: ["فضّي 20 جيجا على الأقل."],
    },
    {
      level: "low",
      title: "وضع الألعاب (Game Mode) في ويندوز مطفي",
      why: "Game Mode يمنع تحديثات ويندوز تشتغل وأنت تلعب.",
      fix: ["افتح Settings ثم Gaming ثم Game Mode وشغّله."],
    },
    {
      level: "info",
      title: "في Control، المعالج هو اللي يحد الفريمات مو كرت الشاشة",
      why: "تنزيل إعدادات الرسم ما يرفع الفريمات كثير.",
      fix: ["شف وضع «أداء» في لوحة اللعبة."],
    },
  ],
  checked: ["الرام: 66% مستخدمة من 31 جيجا", "خطة الطاقة: High performance", "ملف الصفحات شغال"],
};
