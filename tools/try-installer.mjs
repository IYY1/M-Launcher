// Tries the finished installer the way a person would: opens it, presses Install, opens the app, installs again
// over it, then uninstalls. Made for a clean, throwaway Windows machine (GitHub Actions).
// It installs to the normal place and closes a running M Launcher, so it refuses to run anywhere else.
//   node tools/try-installer.mjs M-Launcher-Setup.exe shots
import { spawn, execFileSync } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

if (process.env.GITHUB_ACTIONS !== "true") throw new Error("Only for a clean GitHub Actions machine: this replaces the installed M Launcher.");

const setup = resolve(process.argv[2]);
const shots = resolve(process.argv[3] ?? "shots");
mkdirSync(shots, { recursive: true });
const home = join(process.env.LOCALAPPDATA, "M Launcher");
const exe = join(home, "m-launcher.exe");
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function check(ok, what) {
  if (!ok) throw new Error(`FAILED: ${what}`);
  console.log(`ok  ${what}`);
}

async function until(what, seconds, test) {
  const end = Date.now() + seconds * 1000;
  let last;
  while (Date.now() < end) {
    try {
      const value = await test();
      if (value) return value;
    } catch (e) {
      last = e;
    }
    await sleep(500);
  }
  throw new Error(`Waited ${seconds}s for: ${what}${last ? ` (${last.message})` : ""}`);
}

/** Starts a program with its web view open for inspection, and connects to its page. */
async function open(program, port) {
  // GitHub runs everything as administrator, and there a web view takes this setting only from the machine's policy.
  const policy = String.raw`HKLM\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments`;
  for (const name of ["m-launcher-installer.exe", "m-launcher.exe"]) {
    execFileSync("reg", ["add", policy, "/v", name, "/t", "REG_SZ", "/d", `--remote-debugging-port=${port}`, "/f"], { stdio: "ignore" });
  }
  spawn(program, [], { detached: true, stdio: "ignore" }).unref();
  const page = await until(`${program} to open`, 60, async () => (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page" && t.url.includes("tauri.localhost")));
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, no) => ((ws.onopen = ok), (ws.onerror = () => no(new Error("no connection to the page")))));
  let id = 0;
  const waiting = new Map();
  const errors = [];
  ws.onmessage = (m) => {
    const d = JSON.parse(m.data);
    if (d.method === "Runtime.exceptionThrown") errors.push(d.params.exceptionDetails.exception?.description ?? d.params.exceptionDetails.text);
    waiting.get(d.id)?.(d);
    waiting.delete(d.id);
  };
  const send = (method, params = {}) => new Promise((done) => (waiting.set(++id, done), ws.send(JSON.stringify({ id, method, params }))));
  await send("Runtime.enable");
  const run = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.result.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description ?? "page error");
    return r.result.result.value;
  };
  const shot = async (name) => writeFileSync(join(shots, `${name}.png`), Buffer.from((await send("Page.captureScreenshot", { format: "png" })).result.data, "base64"));
  await until("the page to load", 30, () => run("document.readyState === 'complete'"));
  return { run, shot, errors, close: () => ws.close() };
}

const stop = (name) => {
  try {
    execFileSync("taskkill", ["/F", "/IM", name], { stdio: "ignore" });
  } catch {
    // it wasn't running
  }
};
const registry = (key, value) => {
  try {
    return execFileSync("reg", ["query", key, "/v", value], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] });
  } catch {
    return "";
  }
};
const UNINSTALL = String.raw`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\M Launcher`;

async function install(port, name) {
  const ui = await open(setup, port);
  await sleep(1500);
  check((await ui.run("document.getElementById('btnInstall').innerText")) === "Install M Launcher", "the installer opens in English");
  await ui.shot(`${name}-start`);
  await ui.run("document.getElementById('btnInstall').click()");
  await until("the installation to finish", 150, async () => {
    const error = await ui.run("getComputedStyle(document.getElementById('errBox')).display !== 'none' && document.getElementById('errBox').innerText");
    if (error) {
      await ui.shot(`${name}-error`);
      console.log(`The installer says: ${error}`);
      process.exit(1);
    }
    return ui.run("document.getElementById('step3').classList.contains('on')");
  });
  await sleep(700);
  await ui.shot(`${name}-done`);
  check(existsSync(exe), "m-launcher.exe is installed");
  ui.close();
  stop("m-launcher-installer.exe");
}

// 1. A normal install
check(!existsSync(home), "the machine is clean");
await install(9333, "1-install");
check(!existsSync(join(home, "mesh-ranks")), "MESH Ranks isn't in the installer");
check(existsSync(join(home, "PresentMon.exe")), "PresentMon is there");
check(registry(UNINSTALL, "DisplayVersion").includes("REG_SZ"), "it is listed in Installed apps");

// 2. The app opens for the first time
const app = await open(exe, 9444);
await until("the app to draw something", 30, () => app.run("document.body.innerText.trim().length > 40"));
await sleep(4000);
check((await app.run("document.documentElement.lang + ' ' + document.documentElement.dir")) === "en ltr", "the app opens in English");
await app.shot("2-app");
console.log((await app.run("document.body.innerText")).replace(/\s+/g, " ").slice(0, 400));
check(app.errors.length === 0, `no errors in the app ${app.errors.join(" | ")}`);
const wishlist = await app.run("window.__TAURI_INTERNALS__.invoke('wishlist_state')");
check(["USD", "EUR", "GBP", "CNY", "RUB", "SAR"].includes(wishlist.settings.currency), `a currency is chosen on a new PC (${wishlist.settings.currency})`);
const call = (command) => app.run(`window.__TAURI_INTERNALS__.invoke('${command}')`);
check((await call("has_mesh_ranks")) === false, "nothing about MESH Ranks shows without it");

// 3. MESH Ranks is a separate program. Someone puts it in any folder and opens it once, which writes its data file:
//    the launcher finds it by itself, with the ranks of the Steam accounts on this PC (all made up here).
const anywhere = "C:\\My tools\\Ranks folder";
const steam = "C:\\Pretend Steam";
mkdirSync(join(anywhere, "ranks"), { recursive: true });
mkdirSync(join(steam, "config"), { recursive: true });
mkdirSync(join(process.env.APPDATA, "MeshRanks"), { recursive: true });
writeFileSync(join(anywhere, "MeshRanks.exe"), "pretend");
writeFileSync(join(anywhere, "ranks", "Celestial.png"), "pretend");
writeFileSync(join(steam, "config", "loginusers.vdf"), `"users"\n{\n"76561198000000001"\n{\n"AccountName" "player_main"\n"PersonaName" "Player One"\n"RememberPassword" "1"\n"MostRecent" "1"\n"Timestamp" "1790000000"\n}\n}\n`);
execFileSync("reg", ["add", String.raw`HKCU\Software\Valve\Steam`, "/v", "SteamPath", "/t", "REG_SZ", "/d", steam, "/f"], { stdio: "ignore" });
writeFileSync(
  join(process.env.APPDATA, "MeshRanks", "data.json"),
  JSON.stringify({ RanksDir: join(anywhere, "ranks"), SelectedGame: "marvel_rivals", EnabledGames: ["marvel_rivals"], Accounts: [{ Game: "marvel_rivals", Sid: "76561198000000001", Rank: "Celestial II", Level: 70 }] }),
);
check((await call("has_mesh_ranks")) === true, "MESH Ranks is found by itself, wherever it is");
const badge = (await call("steam_badges"))[0];
check(badge?.rank?.rank === "Celestial II" && existsSync(badge.rank.icon), "its rank and picture show next to the account");
app.close();
stop("m-launcher.exe");
await sleep(1500);

// 4. Installing over it
await install(9555, "3-update");

// 5. Uninstall
stop("m-launcher.exe");
execFileSync(join(home, "uninstall.exe"), ["/S"]);
await until("the uninstaller to finish", 60, () => !existsSync(exe));
check(!existsSync(exe), "the uninstaller removes the app");
check(!registry(UNINSTALL, "DisplayVersion"), "it is gone from Installed apps");
console.log("Everything worked.");
process.exit(0);
