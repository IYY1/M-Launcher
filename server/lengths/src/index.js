// خادم مدة الألعاب لـ MESH Launcher (Cloudflare Worker).
// مفتاح IGDB (Twitch) محفوظ هنا كسر (secret) وما يطلع لأحد. البرنامج يرسل أرقام Steam أو أسماء ألعاب،
// والخادم يسأل IGDB ويرجع المدد بالساعات. النتائج تنحفظ أسبوع (عشان ما نثقل على IGDB: 4 طلبات بالثانية).
//
// POST /v1/lengths   {"steam": ["620", "1145360"], "names": ["Hades"]}
//   -> {"steam": {"620": {"story": 4.5, "extras": 10.5, "complete": 27}}, "names": {"Hades": {...}}}
//
// الأسرار (تنحط بـ «wrangler secret put» أو من لوحة Cloudflare): TWITCH_CLIENT_ID و TWITCH_CLIENT_SECRET

const TOKEN_URL = "https://id.twitch.tv/oauth2/token";
const API = "https://api.igdb.com/v4";
const STEAM_SOURCE = 1;
const MAX_STEAM = 50;
const MAX_NAMES = 10;
const CACHE_SECONDS = 7 * 24 * 3600;

let token = null; // { value, expires } لكل نسخة من الخادم

function json(body, status = 200, extra = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json; charset=utf-8", ...extra },
  });
}

/** مفتاح مقارنة الأسماء: أحرف وأرقام صغيرة بس (نفس اللي في البرنامج). */
function key(name) {
  return [...name.toLowerCase()].filter((c) => /[\p{L}\p{N}]/u.test(c)).join("");
}

/** «Dead Space (2023)» -> «Dead Space» (نفس clean_name في البرنامج، الجزء اللي يأثر على المطابقة). */
function clean(name) {
  let c = name.replace(/[™®©]/g, "").trim();
  if (c.endsWith(")") && c.lastIndexOf("(") > 0) c = c.slice(0, c.lastIndexOf("(")).trim();
  return c;
}

function hours(seconds) {
  return typeof seconds === "number" && seconds > 0 ? Math.round((seconds / 3600) * 2) / 2 : null;
}

const clientId = (env) => (env.TWITCH_CLIENT_ID ?? "").trim();

async function getToken(env) {
  if (token && token.expires > Date.now() + 60_000) return token.value;
  const url = `${TOKEN_URL}?client_id=${encodeURIComponent(clientId(env))}&client_secret=${encodeURIComponent((env.TWITCH_CLIENT_SECRET ?? "").trim())}&grant_type=client_credentials`;
  const res = await fetch(url, { method: "POST" });
  // رسالة Twitch (مثل «invalid client») ما فيها أسرار
  if (!res.ok) throw new Error(`token ${res.status} ${(await res.text()).slice(0, 120)}`);
  const data = await res.json();
  token = { value: data.access_token, expires: Date.now() + data.expires_in * 1000 };
  return token.value;
}

async function igdb(env, endpoint, body) {
  const res = await fetch(`${API}/${endpoint}`, {
    method: "POST",
    headers: { "Client-ID": clientId(env), Authorization: `Bearer ${await getToken(env)}`, Accept: "application/json" },
    body,
  });
  if (res.status === 401) token = null;
  if (!res.ok) throw new Error(`igdb ${endpoint} ${res.status}`);
  return res.json();
}

// نفس قواعد البرنامج (igdb.rs: to_time و endless_from_modes)
const MAX_STORY = 300;
const half = (x) => Math.round(x * 2) / 2;

/** أوقات IGDB إلى مدة: نرتبها لو مقلوبة، القصة = المتوسط الهندسي للسريع والعادي، وأكثر من 300 ساعة = بدون نهاية. */
function toTime(hastily, normally, completely) {
  const slots = [hastily, normally, completely];
  const sorted = slots.filter((x) => x != null).sort((a, b) => a - b);
  for (let i = 0, k = 0; i < 3; i++) if (slots[i] != null) slots[i] = sorted[k++];
  const [fast, normal] = slots;
  let complete = slots[2];
  // «كامل» أكثر من 10 أضعاف العادي = رقم مزح
  const base = normal ?? fast;
  if (complete != null && base != null && complete > base * 10) complete = null;
  let story = null;
  if (fast != null && normal != null) story = half(Math.sqrt(fast * normal));
  else if (fast != null) story = fast;
  else if (normal != null) story = Math.max(0.5, half(normal * 0.75));
  if (story != null && story > MAX_STORY) return { story: null, extras: null, complete: null, endless: true };
  return { story, extras: normal ?? null, complete: complete ?? null, endless: false };
}

/** جماعية بس وما هي تعاونية (أو MMO / Battle Royale بدون لعب فردي) = بدون نهاية. */
function endlessFromModes(modes) {
  return modes.length > 0 && !modes.includes(1) && (!modes.includes(3) || modes.includes(5) || modes.includes(6));
}

const hasTime = (t) => !!t && (t.story != null || t.extras != null || t.complete != null || t.endless);

async function times(env, gameIds) {
  if (gameIds.length === 0) return new Map();
  const rows = await igdb(env, "game_time_to_beats", `fields game_id,hastily,normally,completely; where game_id = (${gameIds.join(",")}); limit 500;`);
  return new Map(rows.map((r) => [r.game_id, toTime(hours(r.hastily), hours(r.normally), hours(r.completely))]));
}

// قتال 4، شوتر 5، سباق 10، رياضة 14، MOBA 36
const ENDLESS_GENRES = [4, 5, 10, 14, 36];

async function kinds(env, gameIds) {
  if (gameIds.length === 0) return new Map();
  const rows = await igdb(env, "games", `fields game_modes,genres; where id = (${gameIds.join(",")}); limit 500;`);
  return new Map(rows.map((r) => [r.id, { modes: r.game_modes ?? [], genres: r.genres ?? [] }]));
}

async function lookup(env, steam, names) {
  const out = { steam: {}, names: {} };
  // أرقام Steam -> ألعاب IGDB
  const steamToGame = new Map();
  if (steam.length) {
    const quoted = steam.map((s) => `"${s}"`).join(",");
    const rows = await igdb(env, "external_games", `fields game,uid,external_game_source,url; where uid = (${quoted}); limit 500;`);
    for (const r of rows) {
      const isSteam = r.external_game_source === STEAM_SOURCE || (r.url ?? "").includes("steampowered.com");
      if (isSteam && r.uid && r.game && !steamToGame.has(r.uid)) steamToGame.set(r.uid, r.game);
    }
  }
  // الأسماء: مطابقة كاملة بس (عشان ما نعطي مدة لعبة ثانية). لو فيه أكثر من لعبة بنفس الاسم
  // (مثل Hades 2020 و Hades قديمة)، ناخذ أول وحدة لها مدة.
  const nameToGames = new Map();
  for (const name of names) {
    const search = clean(name).replace(/["\\]/g, "");
    const rows = await igdb(env, "games", `search "${search}"; fields name; where version_parent = null; limit 10;`);
    const hits = rows.filter((r) => r.name && (key(r.name) === key(clean(name)) || key(clean(r.name)) === key(clean(name)))).map((r) => r.id);
    if (hits.length) nameToGames.set(name, hits);
  }
  const t = await times(env, [...new Set([...steamToGame.values(), ...[...nameToGames.values()].flat()])]);
  const pick = (ids) => ids.find((id) => hasTime(t.get(id))) ?? ids[0];
  const chosen = new Map();
  for (const s of steam) if (steamToGame.has(s)) chosen.set(`s:${s}`, steamToGame.get(s));
  for (const n of names) if (nameToGames.has(n)) chosen.set(`n:${n}`, pick(nameToGames.get(n)));
  // جماعية بس (أو Battle Royale / MMO) = بدون نهاية، حتى لو فيه أوقات
  const k = await kinds(env, [...new Set(chosen.values())]);
  const answer = (id) => {
    if (id == null) return null;
    const { modes = [], genres = [] } = k.get(id) ?? {};
    // أونلاين من نوع رياضة/سباق/قتال/شوتر وقصتها أطول من 100 ساعة (مثل Rocket League) = ساعات لعب، مو قصة
    const longOnline = modes.includes(2) && (t.get(id)?.story ?? 0) > 100 && genres.some((g) => ENDLESS_GENRES.includes(g));
    const endlessGenre = genres.some((g) => ENDLESS_GENRES.includes(g));
    // جماعية بس ونوعها شوتر/قتال/رياضة (Marvel Rivals، ARC Raiders)، حتى لو تعاونية
    const onlineOnly = modes.length > 0 && !modes.includes(1) && endlessGenre;
    if (endlessFromModes(modes) || onlineOnly || longOnline) return { story: null, extras: null, complete: null, endless: true };
    return hasTime(t.get(id)) ? t.get(id) : null;
  };
  for (const s of steam) out.steam[s] = answer(chosen.get(`s:${s}`));
  for (const n of names) out.names[n] = answer(chosen.get(`n:${n}`));
  return out;
}

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url);
    if (url.pathname === "/") return json({ service: "MESH Launcher game lengths", data: "IGDB.com" });
    if (url.pathname !== "/v1/lengths" || request.method !== "POST") return json({ error: "not found" }, 404);
    let body;
    try {
      body = await request.json();
    } catch {
      return json({ error: "bad json" }, 400);
    }
    const steam = [...new Set((Array.isArray(body.steam) ? body.steam : []).map(String).filter((s) => /^\d{1,10}$/.test(s)))].slice(0, MAX_STEAM).sort();
    const names = [...new Set((Array.isArray(body.names) ? body.names : []).map(String).map((n) => n.trim().slice(0, 120)).filter(Boolean))].slice(0, MAX_NAMES).sort();
    if (steam.length + names.length === 0) return json({ error: "nothing asked" }, 400);

    // نفس السؤال خلال أسبوع: من الذاكرة
    const cacheKey = new Request(`https://cache.invalid/v2/lengths?s=${steam.join(",")}&n=${names.map(encodeURIComponent).join("|")}`);
    const cache = caches.default;
    const hit = await cache.match(cacheKey);
    if (hit) return hit;

    try {
      const result = await lookup(env, steam, names);
      const res = json(result, 200, { "cache-control": `public, max-age=${CACHE_SECONDS}` });
      ctx.waitUntil(cache.put(cacheKey, res.clone()));
      return res;
    } catch (e) {
      return json({ error: "upstream", detail: String(e.message ?? e) }, 502);
    }
  },
};
