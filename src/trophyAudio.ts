// محرّك أصوات الكؤوس الاحترافي (Web Audio API):
// صدى ستيريو (Concert-Hall Convolver) + ضغط ديناميكي دافئ + محاكاة جرس كريستالي/سيليستا بفلتر ترددات
// عشان كل درجة تطلع بصوت فخم ومميّز حسب ندرتها (برونز < فضة < ذهب < بلاتينيوم ملحمي متزامن مع تشكّل الميدالية).

export type TrophyKind = "bronze" | "silver" | "gold" | "platinum";

interface AudioRig {
  ac: AudioContext;
  dry: GainNode;
  wet: GainNode;
  noiseBuf: AudioBuffer;
}

let rig: AudioRig | null = null;

/** ينشئ Impulse Response ستيريو ناعم يشبه قاعة كونسرت (بدون أي ملفات خارجية). */
function makeHallImpulse(ac: AudioContext, seconds = 2.4, decay = 2.8): AudioBuffer {
  const rate = ac.sampleRate;
  const len = Math.floor(rate * seconds);
  const buf = ac.createBuffer(2, len, rate);
  for (let ch = 0; ch < 2; ch++) {
    const data = buf.getChannelData(ch);
    let lp = 0;
    for (let i = 0; i < len; i++) {
      const t = i / len;
      // pre-delay خفيف 18ms عشان ضربة الجرس تبقى واضحة ومصقولة
      if (i < rate * 0.018) {
        data[i] = 0;
        continue;
      }
      const env = Math.pow(1 - t, decay);
      const white = Math.random() * 2 - 1;
      // تنعيم الترددات العالية تدريجياً مع الزمن زي الصدى الحقيقي
      lp = lp * (0.55 + t * 0.35) + white * (0.45 - t * 0.35);
      data[i] = lp * env;
    }
  }
  return buf;
}

function makeNoiseBuffer(ac: AudioContext, seconds = 1.6): AudioBuffer {
  const len = Math.floor(ac.sampleRate * seconds);
  const buf = ac.createBuffer(1, len, ac.sampleRate);
  const data = buf.getChannelData(0);
  for (let i = 0; i < len; i++) data[i] = Math.random() * 2 - 1;
  return buf;
}

function getRig(): AudioRig {
  if (rig) {
    if (rig.ac.state === "suspended") void rig.ac.resume();
    return rig;
  }
  const ac = new AudioContext();

  // ماستر باس: ضاغط ديناميكي ناعم + EQ دافئ يمنع أي حدّة مزعجة
  const comp = ac.createDynamicsCompressor();
  comp.threshold.value = -14;
  comp.knee.value = 18;
  comp.ratio.value = 4;
  comp.attack.value = 0.004;
  comp.release.value = 0.18;

  const warmth = ac.createBiquadFilter();
  warmth.type = "lowshelf";
  warmth.frequency.value = 200;
  warmth.gain.value = 2.5;

  const silk = ac.createBiquadFilter();
  silk.type = "highshelf";
  silk.frequency.value = 7200;
  silk.gain.value = -2.5;

  const master = ac.createGain();
  master.gain.value = 0.88;

  comp.connect(warmth).connect(silk).connect(master).connect(ac.destination);

  const dry = ac.createGain();
  dry.gain.value = 0.85;
  dry.connect(comp);

  const convolver = ac.createConvolver();
  convolver.buffer = makeHallImpulse(ac, 2.5, 2.7);
  const wet = ac.createGain();
  wet.gain.value = 0.42;
  wet.connect(convolver).connect(comp);

  rig = { ac, dry, wet, noiseBuf: makeNoiseBuffer(ac) };
  return rig;
}

/** صوت جرس كريستالي/سيليستا حقيقي (أساس دافئ + توافقيات زجاجية تتلاشى بسرعة + توزيع ستيريو). */
function bell(
  r: AudioRig,
  freq: number,
  t0: number,
  dur: number,
  gain: number,
  pan = 0,
  reverbSend = 0.55,
  bright = 1,
) {
  const { ac, dry, wet } = r;

  const panner = ac.createStereoPanner();
  panner.pan.value = Math.max(-1, Math.min(1, pan));

  const filter = ac.createBiquadFilter();
  filter.type = "lowpass";
  filter.frequency.setValueAtTime(Math.min(14000, freq * (4.2 * bright)), t0);
  filter.frequency.exponentialRampToValueAtTime(Math.max(900, freq * 1.65), t0 + dur * 0.75);
  filter.Q.value = 0.7;

  const drySend = ac.createGain();
  drySend.gain.value = 1;
  const wetSend = ac.createGain();
  wetSend.gain.value = reverbSend;

  filter.connect(panner);
  panner.connect(drySend).connect(dry);
  panner.connect(wetSend).connect(wet);

  // 1) الجسم الأساسي الدافئ (Sine + لمسة Triangle)
  const osc1 = ac.createOscillator();
  const g1 = ac.createGain();
  osc1.type = "sine";
  osc1.frequency.value = freq;
  g1.gain.setValueAtTime(0.0001, t0);
  g1.gain.linearRampToValueAtTime(gain, t0 + 0.008);
  g1.gain.exponentialRampToValueAtTime(0.0001, t0 + dur);
  osc1.connect(g1).connect(filter);
  osc1.start(t0);
  osc1.stop(t0 + dur + 0.05);

  // 2) توافقي الأوكتاف (يعطي بريق المعدن المصقول)
  const osc2 = ac.createOscillator();
  const g2 = ac.createGain();
  osc2.type = "triangle";
  osc2.frequency.value = freq * 2;
  g2.gain.setValueAtTime(0.0001, t0);
  g2.gain.linearRampToValueAtTime(gain * 0.24 * bright, t0 + 0.005);
  g2.gain.exponentialRampToValueAtTime(0.0001, t0 + dur * 0.45);
  osc2.connect(g2).connect(filter);
  osc2.start(t0);
  osc2.stop(t0 + dur * 0.5 + 0.05);

  // 3) لمعة زجاجية عالية جداً وقصيرة (شبيهة برنّة الكريستال/بلايستيشن)
  if (freq * 3.004 < 12000) {
    const osc3 = ac.createOscillator();
    const g3 = ac.createGain();
    osc3.type = "sine";
    osc3.frequency.value = freq * 3.004;
    g3.gain.setValueAtTime(0.0001, t0);
    g3.gain.linearRampToValueAtTime(gain * 0.1 * bright, t0 + 0.004);
    g3.gain.exponentialRampToValueAtTime(0.0001, t0 + Math.min(0.32, dur * 0.28));
    osc3.connect(g3).connect(filter);
    osc3.start(t0);
    osc3.stop(t0 + Math.min(0.36, dur * 0.34));
  }
}

/** وتر مخملي ستيريو دافئ (للذهب والبلاتينيوم). */
function padNote(r: AudioRig, freq: number, t0: number, dur: number, gain: number, attack = 0.22) {
  const { ac, dry, wet } = r;
  const filter = ac.createBiquadFilter();
  filter.type = "lowpass";
  filter.frequency.setValueAtTime(900, t0);
  filter.frequency.linearRampToValueAtTime(2200, t0 + attack + 0.35);
  filter.frequency.exponentialRampToValueAtTime(750, t0 + dur);

  const env = ac.createGain();
  env.gain.setValueAtTime(0.0001, t0);
  env.gain.linearRampToValueAtTime(gain, t0 + attack);
  env.gain.setValueAtTime(gain * 0.85, t0 + dur * 0.45);
  env.gain.exponentialRampToValueAtTime(0.0001, t0 + dur);

  const drySend = ac.createGain();
  drySend.gain.value = 0.55;
  const wetSend = ac.createGain();
  wetSend.gain.value = 0.85;

  filter.connect(env);
  env.connect(drySend).connect(dry);
  env.connect(wetSend).connect(wet);

  // صوتين بفارق سنتات بسيط يمين ويسار لعمق سينمائي
  for (const [detune, pan] of [
    [-5, -0.45],
    [5, 0.45],
  ] as const) {
    const o = ac.createOscillator();
    const p = ac.createStereoPanner();
    o.type = "triangle";
    o.frequency.value = freq;
    o.detune.value = detune;
    p.pan.value = pan;
    o.connect(p).connect(filter);
    o.start(t0);
    o.stop(t0 + dur + 0.08);
  }
}

/** موجة هواء/بريق صاعدة متزامنة مع تجمّع الطاقة قبل قفل البلاتينيوم. */
function airRiser(r: AudioRig, t0: number, dur: number, gain: number) {
  const { ac, dry, wet, noiseBuf } = r;
  const src = ac.createBufferSource();
  src.buffer = noiseBuf;

  const bp = ac.createBiquadFilter();
  bp.type = "bandpass";
  bp.Q.value = 2.6;
  bp.frequency.setValueAtTime(520, t0);
  bp.frequency.exponentialRampToValueAtTime(3600, t0 + dur);

  const env = ac.createGain();
  env.gain.setValueAtTime(0.0001, t0);
  env.gain.exponentialRampToValueAtTime(gain, t0 + dur * 0.88);
  env.gain.exponentialRampToValueAtTime(0.0001, t0 + dur + 0.08);

  const wetSend = ac.createGain();
  wetSend.gain.value = 0.7;

  src.connect(bp).connect(env);
  env.connect(dry);
  env.connect(wetSend).connect(wet);

  src.start(t0);
  src.stop(t0 + dur + 0.12);
}

/** ضربة باص سينمائية عميقة عند لحظة قفل ميدالية البلاتينيوم. */
function subImpact(r: AudioRig, t0: number, gain: number) {
  const { ac, dry, wet } = r;
  const o = ac.createOscillator();
  const g = ac.createGain();
  o.type = "sine";
  o.frequency.setValueAtTime(110, t0);
  o.frequency.exponentialRampToValueAtTime(55, t0 + 0.32);
  o.frequency.exponentialRampToValueAtTime(48.99, t0 + 1.9);

  g.gain.setValueAtTime(0.0001, t0);
  g.gain.linearRampToValueAtTime(gain, t0 + 0.014);
  g.gain.exponentialRampToValueAtTime(0.0001, t0 + 2.2);

  const wetSend = ac.createGain();
  wetSend.gain.value = 0.25;

  o.connect(g);
  g.connect(dry);
  g.connect(wetSend).connect(wet);
  o.start(t0);
  o.stop(t0 + 2.3);
}

/** يشغّل صوت الكأس الاحترافي المناسب لكل درجة. */
export function playTrophySound(kind: TrophyKind): void {
  const r = getRig();
  const now = r.ac.currentTime + 0.02;

  if (kind === "bronze") {
    // 1. برونز: رنّة زجاجية دافئة وهادئة (نغمتين أنيقتين بدون إزعاج)
    bell(r, 659.25, now, 0.42, 0.16, -0.1, 0.3, 0.75); // E5
    bell(r, 987.77, now + 0.085, 0.65, 0.17, 0.12, 0.36, 0.85); // B5
    return;
  }

  if (kind === "silver") {
    // 2. فضة: ثلاثية فضية أنقى وأكثر بريقاً ولمعاناً من البرونز
    bell(r, 739.99, now, 0.52, 0.16, -0.22, 0.48, 0.95); // F#5
    bell(r, 987.77, now + 0.08, 0.68, 0.18, 0.04, 0.54, 1.0); // B5
    bell(r, 1479.98, now + 0.16, 1.05, 0.16, 0.26, 0.68, 1.15); // F#6
    return;
  }

  if (kind === "gold") {
    // 3. ذهب: وتر ذهبي غني ومشرق يليق بالندرة (<10%)
    padNote(r, 220.0, now + 0.04, 1.65, 0.08, 0.18); // A3
    padNote(r, 329.63, now + 0.06, 1.65, 0.07, 0.2); // E4
    bell(r, 880.0, now, 0.72, 0.17, -0.35, 0.6, 1.05); // A5
    bell(r, 1108.73, now + 0.075, 0.85, 0.18, -0.1, 0.64, 1.1); // C#6
    bell(r, 1318.51, now + 0.15, 1.1, 0.2, 0.15, 0.7, 1.15); // E6
    bell(r, 1760.0, now + 0.23, 1.55, 0.18, 0.35, 0.82, 1.25); // A6
    bell(r, 2217.46, now + 0.32, 0.9, 0.065, 0.1, 0.85, 1.1); // C#7 sparkle
    return;
  }

  // 4. بلاتينيوم: تحفة سينمائية متزامنة بالملّي ثانية مع المراحل الأربع للميدالية الإمبراطورية!
  // Act I (0.04s–0.86s): هواء بلوري صاعد + شحن متناغم
  airRiser(r, now + 0.04, 0.82, 0.065);
  padNote(r, 293.66, now + 0.08, 0.95, 0.065, 0.52); // D4 swell
  padNote(r, 440.0, now + 0.18, 0.88, 0.055, 0.48); // A4 swell

  // Act II (0.50s–0.78s): 4 تكات بلورية ناعمة مع قفل الأسهم الأربعة + ومضة اشتعال نجمة التاج
  bell(r, 1174.66, now + 0.5, 0.28, 0.065, -0.4, 0.5, 1.0); // D6
  bell(r, 1318.51, now + 0.56, 0.28, 0.07, 0.4, 0.5, 1.0); // E6
  bell(r, 1479.98, now + 0.62, 0.3, 0.075, -0.25, 0.55, 1.05); // F#6
  bell(r, 1760.0, now + 0.68, 0.34, 0.08, 0.25, 0.6, 1.1); // A6
  bell(r, 2349.32, now + 0.78, 0.45, 0.075, 0, 0.7, 1.2); // D7 crown star ignite

  // Act III (0.88s): لحظة القفل والانفجار الضوئي — ضربة باص سينمائية + جرس كاتدرائي مهيب
  subImpact(r, now + 0.88, 0.26);
  bell(r, 293.66, now + 0.88, 2.2, 0.17, 0, 0.75, 0.95); // D4 deep chime
  bell(r, 587.33, now + 0.88, 2.1, 0.19, -0.18, 0.8, 1.15); // D5
  bell(r, 880.0, now + 0.89, 2.0, 0.17, 0.2, 0.82, 1.15); // A5
  bell(r, 1174.66, now + 0.9, 1.9, 0.15, 0, 0.85, 1.2); // D6

  // Act IV (1.02s–3.8s): وتر Dmaj9 مخملي ستيريو + لحن ملكي صاعد + نجوم بلورية متلألئة
  padNote(r, 293.66, now + 0.94, 3.3, 0.095, 0.28); // D4
  padNote(r, 440.0, now + 0.96, 3.2, 0.085, 0.32); // A4
  padNote(r, 659.25, now + 1.0, 3.1, 0.07, 0.36); // E5 (9th — gives luxury PlayStation shimmer!)
  padNote(r, 739.99, now + 1.04, 3.0, 0.075, 0.38); // F#5

  const melody: [number, number, number][] = [
    [880.0, 1.06, -0.32], // A5
    [987.77, 1.18, -0.1], // B5
    [1174.66, 1.3, 0.14], // D6
    [1479.98, 1.44, 0.34], // F#6
    [1760.0, 1.59, 0.0], // A6
  ];
  for (const [f, offset, pan] of melody) {
    bell(r, f, now + offset, 1.65, 0.145, pan, 0.88, 1.2);
  }

  // بريق نجوم خفيف يتناثر يمين ويسار مع اللوحة
  const sparkles = [2349.32, 2637.02, 2959.96, 3520.0, 2959.96, 3520.0];
  sparkles.forEach((f, i) => {
    bell(r, f, now + 1.68 + i * 0.11, 0.62, 0.038, i % 2 === 0 ? -0.55 : 0.55, 0.92, 1.0);
  });
}
