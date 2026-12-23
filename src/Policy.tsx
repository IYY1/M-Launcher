// «السياسة»: وش البرنامج يسوي وما يسوي، بمكان واحد: ما ندعم الكراك، بياناتك تظل عندك، كيف البرنامج
// يحميك، ومن وين تجي البيانات (مع شكر المواقع ورخصهم). كانت متفرقة في الإعدادات.

import { useEffect, useState } from "react";
import * as api from "./api";
import { tr } from "./i18n";
import "./Policy.css";

/** المواقع اللي نجيب منها بيانات، مع روابطها ووش ناخذ منها. */
export function Sources() {
  const [hltb, setHltb] = useState(false);
  useEffect(() => {
    api.hasHltb().then(setHltb).catch(() => {});
  }, []);
  const rows: [string, string, string][] = [
    ["Steam", "https://store.steampowered.com", tr("مكتبتك، الأسعار بالدول، العروض المجانية المؤقتة، الأخبار، الإنجازات، الأكثر لعباً.", "Your library, prices by country, temporary free-to-keep offers, news, achievements, most played.")],
    ["CheapShark", "https://www.cheapshark.com", tr("عروض المتاجر الثانية. الروابط تمر عن طريقهم.", "Deals from other stores. Links go through them.")],
    ...(hltb ? [["HowLongToBeat", "https://howlongtobeat.com", tr("مدة الألعاب أول شي.", "Game lengths first.")] as [string, string, string]] : []),
    ["IGDB", "https://www.igdb.com", tr("مدة الألعاب.", "Game lengths.")],
    ["PCGamingWiki", "https://www.pcgamingwiki.com", tr("معلومات الإعدادات والمحركات، ووصف وأغلفة الألعاب اللي مو في Steam. المحتوى برخصة CC BY-NC-SA 3.0.", "Settings and engine info, plus details and covers for games not on Steam. Content under CC BY-NC-SA 3.0.")],
    ["Microsoft Store", "https://apps.microsoft.com", tr("أغلفة ألعاب Xbox ووصفها.", "Covers and details for Xbox games.")],
    ["SteamSpy", "https://steamspy.com", tr("تصنيفات الألعاب (لذوقك).", "Game tags (for your taste).")],
    ["Exchange Rate API", "https://www.exchangerate-api.com", tr("أسعار الصرف لتحويل الأسعار لعملتك (Rates By Exchange Rate API).", "Exchange rates for converting prices to your currency (Rates By Exchange Rate API).")],
    ["Epic Games Store", "https://store.epicgames.com", tr("الألعاب المجانية هالأسبوع، وتحميل ألعابك المملوكة رسمياً عبر Legendary.", "This week's free games, and downloading games you legitimately own via Legendary.")],
  ];
  return (
    <ul className="sources-list">
      {rows.map(([name, url, what]) => (
        <li key={name}>
          <button type="button" className="link-btn accent" onClick={() => api.openLink(url)}>
            {name}
          </button>
          <span>{what}</span>
        </li>
      ))}
    </ul>
  );
}

/** المشاريع المفتوحة المصدر الرئيسية اللي البرنامج مبني عليها. القائمة الكاملة: THIRD-PARTY-NOTICES.txt */
function ThanksList({ local }: { local: boolean }) {
  const rows: [string, string, string, string][] = [
    ["Tauri", "https://tauri.app", "MIT / Apache-2.0", tr("أساس البرنامج: النافذة وربط الواجهة بويندوز.", "The app's foundation: the window and the link to Windows.")],
    ["React", "https://react.dev", "MIT", tr("الواجهة.", "The interface.")],
    ["hls.js", "https://github.com/video-dev/hls.js", "Apache-2.0", tr("فيديوهات الألعاب.", "Game trailers.")],
    ["PresentMon (Intel)", "https://github.com/GameTechDev/PresentMon", "MIT", tr("قياس الفريمات.", "Frame-rate measurement.")],
    ["Legendary", "https://github.com/legendary-gl/legendary", "GPL-3.0", tr("التحميل السريع لألعاب Epic المملوكة (أداة مستقلة تنزل عند الطلب فقط).", "Fast downloads for owned Epic games (standalone tool downloaded on demand).")],
    ["windows-rs", "https://github.com/microsoft/windows-rs", "MIT / Apache-2.0", tr("الكلام مع ويندوز (ومعه webview2-rs لمتصفحه).", "Talking to Windows (with webview2-rs for its web view).")],
    ["serde", "https://serde.rs", "MIT / Apache-2.0", tr("حفظ البيانات وقراءتها.", "Saving and reading data.")],
    ["ureq", "https://github.com/algesten/ureq", "MIT / Apache-2.0", tr("الاتصال بالنت.", "Internet requests.")],
    ["sysinfo", "https://github.com/GuillaumeGomez/sysinfo", "MIT", tr("معرفة الألعاب الشغالة وقطع الجهاز.", "Running games and PC parts.")],
    ["keyring", "https://github.com/hwchen/keyring-rs", "MIT / Apache-2.0", tr("حفظ المفاتيح في خزنة ويندوز.", "Keeping keys in Windows Credential Manager.")],
    ["notify", "https://github.com/notify-rs/notify", "CC0", tr("يعرف أول ما تنزل لعبة جديدة.", "Notices a new game the moment it installs.")],
    ["discord-rich-presence", "https://github.com/vionya/discord-rich-presence", "MIT", tr("وش تلعب في Discord.", "What you're playing on Discord.")],
    // تعلمنا منهم أماكن ملفات الإنجازات وأشكالها (الكود حقنا، والمعلومة منهم)
    ...(local
      ? ([
          ["Hydra", "https://github.com/hydralauncher/hydra", "MIT", tr("مرجع لأماكن ملفات الإنجازات وأشكالها.", "Reference for where achievement files live and their formats.")],
          ["Achievement Watcher", "https://github.com/xan105/Achievement-Watcher", "LGPL-3.0", tr("مرجع لأشكال ملفات الإنجازات.", "Reference for achievement file formats.")],
          ["SuccessStory", "https://github.com/Lacro59/playnite-successstory-plugin", "MIT", tr("مرجع لقراءة الإنجازات من المتاجر والملفات.", "Reference for reading achievements from stores and files.")],
        ] as [string, string, string, string][])
      : []),
  ];
  return (
    <ul className="sources-list">
      {rows.map(([name, url, license, what]) => (
        <li key={name}>
          <button type="button" className="link-btn accent" onClick={() => api.openLink(url)}>
            {name}
          </button>
          <span>
            {what} <span className="pol-lic">{license}</span>
          </span>
        </li>
      ))}
    </ul>
  );
}

export default function Policy({ onBack }: { onBack: () => void }) {
  // ميزة local-ach تقرا الإنجازات من ملفات الجهاز، فالكلام يتغير
  const [local, setLocal] = useState(false);
  useEffect(() => {
    api.hasLocalAchievements().then(setLocal).catch(() => {});
  }, []);
  return (
    <div className="st pol">
      <header className="st-head">
        <button type="button" className="st-back" onClick={onBack}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M15 5l-7 7 7 7" />
          </svg>
          {tr("رجوع", "Back")}
        </button>
        <h1>{tr("السياسة", "Policy")}</h1>
      </header>

      <p className="pol-lead">
        {tr(
          "M Launcher برنامج مجاني يجمع ألعابك اللي عندك أصلاً في مكان واحد. هذي الصفحة توضح وش يسوي، ووش ما يسوي، ومن وين تجي بياناته.",
          "M Launcher is a free app that gathers the games you already have in one place. This page explains what it does, what it doesn't, and where its data comes from.",
        )}
      </p>

      <section className="pol-card pol-piracy">
        <h2>{tr("ما ندعم القرصنة", "We don't support piracy")}</h2>
        <p>
          {local
            ? tr(
                "البرنامج يشغّل الألعاب اللي عندك على جهازك، ويسمح لك بتحميل ألعابك المملوكة رسمياً في حسابك على Epic عبر أداة Legendary المفتوحة المصدر فقط. ما يقرصن ألعاب، ولا يشيل حماية، ولا يفتح محتوى مدفوع. ويقرا الإنجازات اللي تحفظها أي لعبة على جهازك (يقراها بس، ما يغيّر فيها شي)، بدون ما يفحص من وين جت.",
                "The app launches games on your PC, and can download games you legitimately own on your Epic Games account through the open-source Legendary tool only. It doesn't pirate games, remove protection, or unlock paid content. It reads the achievements any game saves on your PC (read-only, it never changes them), without checking where the game came from.",
              )
            : tr(
                "البرنامج يشغّل الألعاب اللي عندك على جهازك، ويسمح لك بتحميل ألعابك المملوكة رسمياً في حسابك على Epic عبر أداة Legendary المفتوحة المصدر فقط. ما يقرصن ألعاب، ولا يشيل حماية، ولا يفتح محتوى مدفوع، ولا يقرا إنجازات الألعاب المكركة.",
                "The app launches games on your PC, and can download games you legitimately own on your Epic Games account through the open-source Legendary tool only. It doesn't pirate games, remove protection, unlock paid content, or read achievements from cracked games.",
              )}
        </p>
        <p>
          {tr(
            "مثل أي لانشر (وخيار «أضف لعبة مو من Steam» في Steam)، البرنامج يلقط أي لعبة على جهازك بشكل عام: من المتاجر، أو itch.io، أو موقع المطوّر، أو أي مكان. ما يفحص من وين جت، ومو كل لعبة EXE مكركة.",
            "Like any launcher (and Steam's own «Add a Non-Steam Game»), the app picks up any game on your PC: from stores, itch.io, a developer's site, or anywhere else. It doesn't check where a game came from, and not every .exe game is cracked.",
          )}
        </p>
        <p>
          {tr(
            "بس إحنا ما ندعم الألعاب المكركة: ما نساعد فيها، وما نرد على أسئلة أو مشاكل عنها. ولو عجبتك لعبة، اشترها وادعم اللي سووها.",
            "But we don't support cracked games: we don't help with them, and we don't answer questions or issues about them. If you enjoy a game, buy it and support the people who made it.",
          )}
        </p>
      </section>

      <section className="pol-card">
        <h2>{tr("بياناتك تظل عندك", "Your data stays on your PC")}</h2>
        <ul className="pol-points">
          <li>{tr("كل بيانات البرنامج (وقت لعبك، قوائمك، القياسات، الإعدادات) محفوظة على جهازك بس، في مجلد M-Launcher داخل AppData.", "All app data (play time, lists, measurements, settings) is stored only on your PC, in the M-Launcher folder inside AppData.")}</li>
          <li>{tr("ما فيه حساب، وما نجمع إحصائيات عنك، وما نبيع شي.", "There's no account, no tracking, and nothing is sold.")}</li>
          <li>{tr("الخادم الوحيد حقنا (مدة الألعاب) يستلم أرقام الألعاب وأسماءها بس، ولا شي عنك.", "Our only server (game lengths) receives game numbers and names only, nothing about you.")}</li>
          <li>{tr("المفاتيح اللي تحطها محفوظة في خزنة ويندوز للباسوردات، مو في ملف.", "Keys you add are kept in Windows Credential Manager, not in a file.")}</li>
          <li>{tr("تقدر تاخذ نسخة من بياناتك من الإعدادات، ولو حذفت البرنامج تقدر تختار تنمسح معه.", "You can back up your data from Settings, and choose to delete it when you uninstall.")}</li>
        </ul>
      </section>

      <section className="pol-card">
        <h2>{tr("كيف البرنامج يحميك", "How the app protects you")}</h2>
        <ul className="pol-points">
          <li>{tr("الواجهة ما تشغّل إلا الكود حقها: أي سكربت أو صفحة غريبة تنحجب.", "The interface only runs its own code: any foreign script or page is blocked.")}</li>
          <li>{tr("نافذة دخول Steam أو Epic تفتح صفحاتهم الرسمية بس، والباسورد تكتبه في موقعهم مباشرة والبرنامج ما يشوفه.", "The Steam and Epic sign-in windows only open their official pages. You type your password directly on their site; the app never sees it.")}</li>
          <li>{tr("أداة التحميل السريع (Legendary) ما تجي مدمجة، وتنزل عند الطلب من GitHub الرسمي فقط مع فحص بصمتها (SHA-256) قبل كل تشغيل.", "The fast Epic downloader (Legendary) isn't bundled; it downloads on demand from its official GitHub release only and its SHA-256 hash is verified before every run.")}</li>
          <li>{tr("إزالة الألعاب من التخزين تفحص مسار المجلد بدقة (تمنع مجلدات النظام والمستخدم والمجلدات اللي فيها ألعاب ثانية) وتطلب تأكيد صريح قبل أي حذف.", "Uninstalling games from Storage validates the folder path strictly (blocking system, user, and shared library roots or folders holding other games) and requires explicit confirmation before deleting.")}</li>
          <li>{tr("البرنامج ما يقرا كوكيز ولا باسوردات المتصفح.", "The app never reads browser cookies or passwords.")}</li>
          <li>{tr("روابط تشغيل الألعاب تنفحص قبل التشغيل: روابط المتاجر الحقيقية بس، وما يشغّل أدوات النظام. واللعبة اللي تضيفها بيدك يشغّل الملف اللي اخترته انت بس.", "Game launch links are checked first: real store links only, never system tools. A game you add yourself runs only the file you picked.")}</li>
          <li>{tr("كل اتصالات البرنامج مشفّرة (https).", "All the app's connections are encrypted (https).")}</li>
        </ul>
      </section>

      <section className="pol-card">
        <h2>{tr("من وين تجي البيانات", "Where the data comes from")}</h2>
        <p>{tr("شكراً لهالمواقع. البرنامج مجاني، وما يبيع ولا يعيد نشر بياناتهم.", "Thanks to these sites. The launcher is free and doesn't sell or republish their data.")}</p>
        <Sources />
      </section>

      <section className="pol-card">
        <h2>{tr("شكر للي ساعدونا", "Thanks to those who helped")}</h2>
        <p>
          {tr(
            "البرنامج مبني على مشاريع مفتوحة المصدر سواها ناس كثير ونشروها مجاناً. هذي أهمها، وكلها ببرامجها ورخصها في ملف الرخص.",
            "The app is built on open-source projects that many people made and shared for free. These are the main ones; all of them, with their licenses, are in the licenses file.",
          )}
        </p>
        <ThanksList local={local} />
        <button type="button" className="btn small pol-notices" onClick={() => api.openNotices().catch(() => {})}>
          {tr("افتح ملف الرخص كامل", "Open the full licenses file")}
        </button>
      </section>

      <section className="pol-card">
        <h2>{tr("العلامات التجارية", "Trademarks")}</h2>
        <p>
          {tr(
            "أسماء الألعاب وصورها وشعاراتها، وأسماء المتاجر (Steam و Epic Games وغيرها)، ملك أصحابها. M Launcher برنامج مستقل وما له علاقة رسمية بأي منهم.",
            "Game names, art and logos, and store names (Steam, Epic Games and others) belong to their owners. M Launcher is independent and not affiliated with any of them.",
          )}
        </p>
      </section>
    </div>
  );
}
