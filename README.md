<div align="center">

<img src="docs/images/icon.png" width="112" alt="M Launcher icon">

# M Launcher

**All your PC games in one place, and the tools other launchers leave out.**

Steam · Epic · Xbox · GOG · EA · Ubisoft · anything else on your PC

[![Download](https://img.shields.io/badge/Download-for%20Windows-a855f7?style=for-the-badge&logo=windows11&logoColor=white)](https://github.com/IYY1/M-Launcher/releases/latest/download/M-Launcher-Setup.exe)
[![Release](https://img.shields.io/github/v/release/IYY1/M-Launcher?style=for-the-badge&color=ec4899&label=Version)](https://github.com/IYY1/M-Launcher/releases/latest)

Free and open source · No ads · No tracking · English and Arabic

[Features](#features) · [Everything built in](#everything-built-in) · [Is it safe?](#is-it-safe) · [Install](#install) · [FAQ](#faq) · [العربية](#العربية)

<img src="docs/images/home.jpg" alt="M Launcher home screen" width="100%">

</div>

## What is it?

M Launcher finds the games you already have, whatever store they came from, and puts them in one clean library. Then it adds what usually takes five separate programs: a Steam account switcher, free-game alerts, a price tracker, a trophy system and a performance meter.

It is small and quiet: about 40 MB of memory and close to 0% CPU while it waits in the system tray.

## Features

### 🎮 One library for every store

Steam (all your accounts), Epic, Xbox / Game Pass, GOG, EA, Ubisoft, and games that came from no store at all. Every cover shows how long the game takes to finish, and you can filter by length, platform or status.

### 🎁 Free games, before you miss them

Epic's free games this week and what's coming next, plus paid Steam games that are free to keep for a limited time. The launcher checks by itself, shows how long is left, and marks the ones you already own. You claim them on the store's own page.

<img src="docs/images/library.jpg" alt="Free games, quick picks and the full library" width="100%">

### 🔁 Steam account switcher

Switch between your Steam accounts with one click. If a game belongs to another account, M Launcher can switch to it when you press Play. It uses the sign-ins Steam already saved, so it never asks for your Steam password.

<div align="center"><img src="docs/images/accounts.jpg" alt="Steam account switcher" width="80%"></div>

### 🏆 Trophies for your PC games

Achievements become bronze, silver and gold by how rare they are, with a platinum when you finish them all. They pop up over your game without taking focus. You also get a trophy level, a platinum cabinet, and the games you're closest to finishing.

<img src="docs/images/trophies.jpg" alt="Trophies page of a game" width="100%">

### 💸 Wishlist and price tracking

One wishlist for all your accounts, with prices from several stores and regions, converted to the currency you choose: **US dollar, euro, British pound, Chinese yuan, Russian ruble or Saudi riyal**. Set a target price and get a notification. It also remembers the lowest price it has seen, and suggests discounts that match your taste.

<img src="docs/images/wishlist.jpg" alt="Wishlist with prices from several stores" width="100%">

### ⚡ Real performance, measured on your PC

Measures your frame rate while you play using Intel's PresentMon, compares sessions, and tells you whether the CPU or the GPU is holding the game back. **Why does my game stutter?** checks your PC and explains what it found. Suggested settings come in Quality and Performance modes, and your original file is backed up first.

<div align="center"><img src="docs/images/performance.jpg" alt="Frame rate by session" width="80%"></div>

### ⏱️ Got two hours?

Tell it how much time you have and it picks something from your library that fits.

<img src="docs/images/twohours.jpg" alt="Games that fit the time you have" width="100%">

### 📊 Your stats

Play time per day, per game and per store, and a yearly recap.

<img src="docs/images/stats.jpg" alt="Statistics page" width="100%">

### 🎨 Seven themes

Pick a full look, not just a color.

<img src="docs/images/themes.jpg" alt="Six of the themes" width="100%">

## Everything built in

| | What you get |
|---|---|
| **Library** | Steam, Epic, Xbox / Game Pass, GOG, EA, Ubisoft and games outside any store · hide games · your own lists · notes per game |
| **Accounts** | Steam account switcher · automatic switch when a game belongs to another account |
| **Free games** | Epic weekly free games and upcoming ones · Steam free-to-keep offers · notifications |
| **Prices** | Wishlist from all accounts · several stores and regions · six currencies · target price · price history · sale countdowns · picks for your taste |
| **Game length** | Story, extras and everything, on every cover · picks that fit your time |
| **Trophies** | Bronze to platinum by rarity · pop-up with sound · level and platinum cabinet · Steam, Epic and local achievement files |
| **Performance** | Frame rate, 1% lows and stutters · session comparison · stutter check · suggested settings with backup and restore |
| **While playing** | High performance power plan, restored afterwards · close apps you choose and reopen them later · session summary · Discord status (one-time setup) |
| **Your data** | Save-file backups after you play · export and restore everything in one file |
| **Storage** | See what takes space and uninstall games |
| **Epic downloads** | Download games you own directly, with [Legendary](https://github.com/legendary-gl/legendary) (optional, fetched only when you ask) |
| **Comfort** | Controller and keyboard navigation · `Ctrl+Alt+M` opens it from anywhere · English and Arabic |

### MESH Ranks (optional)

A small companion that records each account's competitive rank and shows it next to your accounts. It is open source too: [IYY1/MESH-Ranks](https://github.com/IYY1/MESH-Ranks).

> [!IMPORTANT]
> MESH Ranks is made for and tested on **Marvel Rivals only**. Other games in its list are experimental and untested. It is off by default: tick it in the installer if you want it.

## Is it safe?

You shouldn't have to take my word for it. **M Launcher is open source and all its code is in this repository**, so anyone can read exactly what the program does or build it themselves. The optional MESH Ranks companion is a separate program with [its own open repository](https://github.com/IYY1/MESH-Ranks).

**🔒 Your accounts**
- There is no M Launcher account. Nothing to sign up for.
- You type passwords only on the store's own page, never into a form of ours.
- API keys you add are kept in Windows Credential Manager, not in a plain file.

**🕵️ Your privacy**
- No ads, no analytics, no tracking.
- Your library, play time and settings stay on your PC.
- It does go online for prices, covers, news and game lengths. To look those up it sends game names or store IDs to the services under [Credits](#credits).
- The only server of ours is a small one that looks up game lengths on IGDB. It receives game names and Steam game IDs, and its code is in [`server/lengths`](server/lengths).
- The full list of services and what each one is asked: [PRIVACY.md](PRIVACY.md).

**🛡️ Your PC**
- The launcher installs without administrator rights. Windows asks for permission only for things that need it: turning on frame measuring (once), games that require it, and MESH Ranks if you choose it.
- Updates come only from this repository's releases (the address is fixed in the code), and a download is refused if its SHA-256 doesn't match the one GitHub publishes.
- Extra tools are pinned: Legendary's download is checked against a known hash before it runs.
- Frame measuring uses Windows' own event tracing through PresentMon. The launcher doesn't inject anything into your games or change their memory.
- Before it edits a game's settings file it keeps your original, and one button puts it back.

> [!NOTE]
> **Windows may say "Windows protected your PC".** The installer isn't signed, because signing certificates cost money and this is a free project. Click **More info → Run anyway**, or check the file first:
>
> ```powershell
> Get-FileHash .\M-Launcher-Setup.exe -Algorithm SHA256
> ```
>
> Compare the result with the SHA-256 on the [release page](https://github.com/IYY1/M-Launcher/releases/latest). Only download it from here.

No independent company has audited the program. If you find a security problem, please [open an issue](https://github.com/IYY1/M-Launcher/issues).

## Install

1. Download [`M-Launcher-Setup.exe`](https://github.com/IYY1/M-Launcher/releases/latest/download/M-Launcher-Setup.exe).
2. Run it. If you want MESH Ranks, open the options and tick it.
3. Open M Launcher. It finds your games by itself.

**Needs:** Windows 10 or 11, 64-bit. To remove it, use *Installed apps* in Windows settings.

## FAQ

**Is it really free?**
Yes, all of it.

**Do I still need Steam or Epic?**
Yes. M Launcher starts your games through their own stores; it doesn't replace them.

**Can I get banned for using it?**
It doesn't touch the game's memory or files while you play. No launcher can promise what a game's publisher will decide, so frame measuring and MESH Ranks are both optional.

**Is everything in English?**
Yes, and you can switch to Arabic whenever you like.

**Will the suggested settings fit my PC?**
Take them as a starting point. Many were written with an RTX 5080 and a Ryzen 7 7800X3D in mind, so a different PC may need lower ones.

**A game is missing or its length is wrong?**
You can add a game by hand and type its length yourself from its page.

**Does it support pirated games?**
No. It lists what is on your PC without checking where it came from, but there is no help for cracked games here. If you enjoy a game, buy it.

## Build it yourself

<details>
<summary>Steps for developers</summary>

You need Node.js, Rust (GNU toolchain) and the Tauri 2 prerequisites for Windows. PresentMon isn't in the repo: download it from the link in `tools/presentmon/meta.txt` and put the exe in that folder.

```
npm install
powershell -ExecutionPolicy Bypass -File tools\sync-mesh-ranks.ps1   # once: prepares the optional MESH Ranks folder
npm run tauri dev          # run while developing
npm run build:app          # installer in src-tauri/target/release/bundle/nsis
```

`npm run tauri build` alone builds without HowLongToBeat and without reading local achievement files.

Tests:

```
cd src-tauri
cargo test -p mesh-launcher-core
```

| Folder | What's inside |
|---|---|
| `src-tauri/core/src/` | All the logic, in Rust, with tests |
| `src-tauri/src/` | The Tauri layer: windows, notifications, background watcher |
| `src/` | The interface: React and TypeScript |
| `installer/` | The installer |
| `server/lengths/` | Small Cloudflare Worker that looks up game lengths from IGDB |

</details>

## Credits

Data: Steam, Epic Games Store, Microsoft Store, CheapShark, HowLongToBeat, IGDB, PCGamingWiki (CC BY-NC-SA 3.0), SteamSpy, and [Rates By Exchange Rate API](https://www.exchangerate-api.com).

Built with Tauri, React and Rust, and with PresentMon by Intel. Every open-source part and its license is in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

M Launcher is an independent fan-made project. It isn't affiliated with or endorsed by Valve, Epic Games, Microsoft, HowLongToBeat, Marvel, NetEase or any other company. Game names, logos and artwork belong to their owners. The screenshots use sample data.

## Code signing policy

Releases are **not signed yet**. We plan to apply for free open-source signing, and this section will say so when it is in place.

- **Who changes the code, reviews it and approves releases:** [IYY1](https://github.com/IYY1).
- **Where installers come from:** [GitHub builds them](.github/workflows/build.yml) from the code in this repository, installs the result on a clean Windows machine and checks that it opens. Releases up to 0.1.1 were built on the author's PC instead.
- **Privacy:** [PRIVACY.md](PRIVACY.md).

## License

[MIT](LICENSE). Use the code, change it and share it, as long as you keep the copyright notice. Game names, logos and artwork in the screenshots aren't covered, and the open-source parts keep their own licenses.

---

<div dir="rtl" align="right">

## العربية

**كل ألعابك في مكان واحد، ومعها الأدوات اللي ما تلقاها في غيره.**

- 🎮 **مكتبة وحدة:** Steam بكل حساباتك، وEpic وXbox وGOG وEA وUbisoft، وأي لعبة ثانية على جهازك.
- 🎁 **ألعاب مجانية:** ألعاب Epic المجانية كل أسبوع واللي بعدها، وألعاب Steam اللي تصير مجانية لفترة، مع تنبيه.
- 🔁 **تبديل حسابات Steam** بضغطة وحدة، بدون ما يطلب كلمة السر.
- 🏆 **كؤوس** برونز وفضة وذهب وبلاتينيوم لإنجازاتك، تطلع فوق اللعبة.
- 💸 **قائمة رغبات** تقارن الأسعار بين المتاجر والدول بالعملة اللي تختارها (دولار، يورو، إسترليني، يوان، روبل، ريال)، وتنبهك إذا وصلت السعر اللي تبيه.
- ⚡ **قياس الأداء** وانت تلعب، ويقول لك ليش اللعبة تقطّع.
- ⏱️ **كم تاخذ اللعبة** عشان تخلصها، واقتراحات على قد وقتك.
- 🏅 **MESH Ranks (اختياري):** مخصص لـ **Marvel Rivals** ومجرّب عليها بس.

**هل هو آمن؟** كود M Launcher كامل قدامك هنا، وكود MESH Ranks الاختياري في [صفحته](https://github.com/IYY1/MESH-Ranks). ما فيه حساب ولا إعلانات ولا تتبع، ومكتبتك وإعداداتك تبقى على جهازك. كلمات السر تكتبها في صفحة المتجر نفسه بس، والتحديثات تنزل من هالصفحة وتنفحص قبل ما تتثبت.

لو طلع لك تنبيه من ويندوز وقت التثبيت، فهو لأن الملف غير موقّع بشهادة مدفوعة: اضغط **More info** ثم **Run anyway**.

البرنامج يفتح بالإنجليزي، وتقدر تحوله للعربي من أول شاشة أو من الإعدادات.

</div>
