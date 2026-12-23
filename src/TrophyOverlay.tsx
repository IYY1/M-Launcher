// نافذة الكأس فوق اللعبة (index.html#trophy). تاخذ الإشعارات وحدة وحدة من البرنامج، وتعرض كل واحد
// بحركته وصوته وبفخامة تتصاعد حسب ندرته: برونز هادئ، فضة مصقولة، ذهب ملكي، وبلاتينيوم (الميدالية الإمبراطورية)
// يتكوّن بـ 4 مراحل متزامنة مع الصوت واسم تروفي البلاتينيوم الحقيقي أو المولّد بذكاء لكل لعبة.

import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import ReactDOM from "react-dom/client";
import { playTrophySound } from "./trophyAudio";
import "./TrophyOverlay.css";

interface Popup {
  kind: "bronze" | "silver" | "gold" | "platinum";
  name: string;
  desc: string;
  icon: string | null;
  percent: number | null;
  game: string;
  unlocked: number;
  total: number;
  hours: number | null;
  cover?: string | null;
  sound: boolean;
  en: boolean;
}

/** نص بلغة البرنامج. */
const t = (p: Popup, ar: string, en: string) => (p.en ? en : ar);

const SHOW_MS = { bronze: 5200, silver: 6000, gold: 6800, platinum: 9800 };
const OUT_MS = 450;

// ---------- رسومات الكؤوس المتدرّجة (كل درجة لها تصميمها الخاص) ----------
export function Cup({ kind }: { kind: Popup["kind"] }) {
  if (kind === "bronze") {
    return (
      <svg className="to-cup cup-bronze" viewBox="0 0 64 64" aria-hidden="true">
        <defs>
          <linearGradient id="cup-br-body" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="#ebb686" />
            <stop offset="38%" stopColor="#c47d43" />
            <stop offset="100%" stopColor="#5a3114" />
          </linearGradient>
          <linearGradient id="cup-br-base" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#9c5e2c" />
            <stop offset="100%" stopColor="#3c200d" />
          </linearGradient>
        </defs>
        <path d="M22 17h20v9a10 10 0 01-20 0z" fill="url(#cup-br-body)" stroke="rgba(255,222,190,.35)" strokeWidth="1" />
        <path d="M22 20h-4.5a4.5 4.5 0 004.5 7M42 20h4.5a4.5 4.5 0 01-4.5 7" fill="none" stroke="url(#cup-br-body)" strokeWidth="2.4" strokeLinecap="round" />
        <path d="M29.2 35.5h5.6v6.5h4.2l1.6 5H23.4l1.6-5h4.2z" fill="url(#cup-br-base)" />
        <rect x="21" y="47" width="22" height="4.2" rx="1.5" fill="url(#cup-br-base)" stroke="rgba(255,222,190,.22)" strokeWidth=".8" />
        <path d="M26 20v5a6 6 0 003 5" fill="none" stroke="rgba(255,240,224,.45)" strokeWidth="1.4" strokeLinecap="round" />
      </svg>
    );
  }

  if (kind === "silver") {
    return (
      <svg className="to-cup cup-silver" viewBox="0 0 64 64" aria-hidden="true">
        <defs>
          <linearGradient id="cup-sv-body" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="#ffffff" />
            <stop offset="32%" stopColor="#dbe4f0" />
            <stop offset="72%" stopColor="#8596ae" />
            <stop offset="100%" stopColor="#364152" />
          </linearGradient>
          <linearGradient id="cup-sv-rim" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor="#a7b7cc" />
            <stop offset="50%" stopColor="#ffffff" />
            <stop offset="100%" stopColor="#8b9cb3" />
          </linearGradient>
          <radialGradient id="cup-sv-glow" cx=".5" cy=".42" r=".55">
            <stop offset="0%" stopColor="#dce7f5" stopOpacity=".28" />
            <stop offset="100%" stopColor="#dce7f5" stopOpacity="0" />
          </radialGradient>
        </defs>
        <circle cx="32" cy="30" r="28" fill="url(#cup-sv-glow)" />
        <path d="M20 17h-5.5c-2 0-3 1.4-2.5 3.6.7 3.2 3.2 6.2 8 6.8M44 17h5.5c2 0 3 1.4 2.5 3.6-.7 3.2-3.2 6.2-8 6.8" fill="none" stroke="url(#cup-sv-body)" strokeWidth="2.8" strokeLinecap="round" />
        <path d="M19.5 14.5h25v10.5c0 7.2-5.4 13-12.5 13s-12.5-5.8-12.5-13z" fill="url(#cup-sv-body)" stroke="rgba(255,255,255,.72)" strokeWidth="1.1" />
        <rect x="18" y="13" width="28" height="3" rx="1.5" fill="url(#cup-sv-rim)" />
        <polygon points="32,19 35.2,24 32,29 28.8,24" fill="#ffffff" fillOpacity=".78" stroke="rgba(120,140,168,.6)" strokeWidth=".7" />
        <path d="M28.5 37.5h7v5.5h5l2 4.5h-21l2-4.5h5z" fill="url(#cup-sv-body)" />
        <rect x="19" y="47.5" width="26" height="4.8" rx="1.8" fill="url(#cup-sv-body)" stroke="rgba(255,255,255,.45)" strokeWidth=".8" />
        <path d="M23.5 18v6.5a8 8 0 003.8 6.4" fill="none" stroke="rgba(255,255,255,.85)" strokeWidth="1.6" strokeLinecap="round" />
      </svg>
    );
  }

  if (kind === "gold") {
    return (
      <svg className="to-cup cup-gold" viewBox="0 0 64 64" aria-hidden="true">
        <defs>
          <linearGradient id="cup-gd-body" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="#fffbe0" />
            <stop offset="28%" stopColor="#ffd859" />
            <stop offset="68%" stopColor="#d98c16" />
            <stop offset="100%" stopColor="#693804" />
          </linearGradient>
          <linearGradient id="cup-gd-rim" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor="#e59e24" />
            <stop offset="50%" stopColor="#fff9d2" />
            <stop offset="100%" stopColor="#d18412" />
          </linearGradient>
          <radialGradient id="cup-gd-glow" cx=".5" cy=".42" r=".58">
            <stop offset="0%" stopColor="#ffda55" stopOpacity=".46" />
            <stop offset="60%" stopColor="#f59e0b" stopOpacity=".14" />
            <stop offset="100%" stopColor="#f59e0b" stopOpacity="0" />
          </radialGradient>
        </defs>
        <circle cx="32" cy="31" r="30" fill="url(#cup-gd-glow)" />
        <path d="M13 31c-2.5-3.5-2.5-9.5 1-14m37 14c2.5-3.5 2.5-9.5-1-14" fill="none" stroke="#ffdf73" strokeWidth="1.6" strokeLinecap="round" opacity=".75" />
        <path d="M19 16h-6.5c-2.2 0-3.2 1.8-2.5 4.4 1 3.8 4 7.4 9.5 8M45 16h6.5c2.2 0 3.2 1.8 2.5 4.4-1 3.8-4 7.4-9.5 8" fill="none" stroke="url(#cup-gd-body)" strokeWidth="3.2" strokeLinecap="round" />
        <path d="M26 11.5l3-3.5 3 2.6 3-2.6 3 3.5z" fill="#fff3b0" stroke="#d98c16" strokeWidth=".7" />
        <path d="M18.5 13h27v11.5c0 7.8-6 14-13.5 14s-13.5-6.2-13.5-14z" fill="url(#cup-gd-body)" stroke="#fff3be" strokeWidth="1.2" />
        <rect x="16.5" y="11.5" width="31" height="3.4" rx="1.7" fill="url(#cup-gd-rim)" />
        <polygon points="32,17.5 33.8,22.2 38.8,22.4 34.8,25.5 36.2,30.2 32,27.4 27.8,30.2 29.2,25.5 25.2,22.4 30.2,22.2" fill="#fffbe6" stroke="#b46908" strokeWidth=".7" />
        <path d="M28 38h8v4.8h5.5l2.2 4.2H20.3l2.2-4.2H28z" fill="url(#cup-gd-body)" />
        <rect x="18" y="47" width="28" height="3.6" rx="1.4" fill="url(#cup-gd-rim)" />
        <rect x="15.5" y="50.6" width="33" height="4.4" rx="1.8" fill="url(#cup-gd-body)" stroke="rgba(255,244,190,.55)" strokeWidth=".9" />
        <path d="M22.5 17v7a8.8 8.8 0 004 7" fill="none" stroke="rgba(255,253,235,.9)" strokeWidth="1.8" strokeLinecap="round" />
      </svg>
    );
  }

  // بلاتينيوم المصغّر (للإحصائيات والأزرار): نفس الميدالية الإمبراطورية بكأسها ونجمتها
  return (
    <svg className="to-cup cup-platinum" viewBox="0 0 64 64" aria-hidden="true">
      <defs>
        <linearGradient id="cup-pl-ring" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#ffffff" />
          <stop offset="38%" stopColor="#cfe6ff" />
          <stop offset="74%" stopColor="#8fa9d6" />
          <stop offset="100%" stopColor="#ffffff" />
        </linearGradient>
        <radialGradient id="cup-pl-bg" cx=".5" cy=".35" r=".6">
          <stop offset="0%" stopColor="#26355c" />
          <stop offset="100%" stopColor="#070a14" />
        </radialGradient>
      </defs>
      <circle cx="32" cy="32" r="27" fill="url(#cup-pl-bg)" stroke="url(#cup-pl-ring)" strokeWidth="2.4" />
      <circle cx="32" cy="32" r="22.5" fill="none" stroke="rgba(220,238,255,.28)" strokeWidth=".8" />
      <path d="M32 1.5l1.8 5-1.8 2.2-1.8-2.2zM32 62.5l1.8-5-1.8-2.2-1.8 2.2zM1.5 32l5-1.8 2.2 1.8-2.2 1.8zM62.5 32l-5-1.8-2.2 1.8 2.2 1.8z" fill="#e8f3ff" />
      <path d="M32 10.5l1.6 4 4 1.6-4 1.6-1.6 4-1.6-4-4-1.6 4-1.6z" fill="#ffffff" />
      <path d="M22 22.5h20v6.8c0 5.4-4.4 9.6-10 9.6s-10-4.2-10-9.6z" fill="url(#cup-pl-ring)" stroke="#ffffff" strokeWidth=".9" />
      <path d="M22 24.5h-4c-1.3 0-1.9 1-1.4 2.6.6 2.2 2.4 4.1 5.4 4.5M42 24.5h4c1.3 0 1.9 1 1.4 2.6-.6 2.2-2.4 4.1-5.4 4.5" fill="none" stroke="url(#cup-pl-ring)" strokeWidth="2.1" strokeLinecap="round" />
      <path d="M29.4 38.6h5.2v4.2h4l1.4 3.2H24l1.4-3.2h4z" fill="url(#cup-pl-ring)" />
      <rect x="22" y="46" width="20" height="3.2" rx="1.2" fill="url(#cup-pl-ring)" />
    </svg>
  );
}

/** صورة الإنجاز داخل إطار بلون الدرجة، وكأس صغير على طرفها. بدون صورة: الكأس بس. */
function Emblem({ p }: { p: Popup }) {
  const [broken, setBroken] = useState(false);
  if (!p.icon || broken) return <Cup kind={p.kind} />;
  return (
    <span className="to-icon">
      <img src={p.icon} alt="" onError={() => setBroken(true)} />
      <span className="to-badge">
        <Cup kind={p.kind} />
      </span>
    </span>
  );
}

function sparks(n: number, rMin: number, rMax: number, colors: string[], baseDelay = 0.32) {
  return Array.from({ length: n }, (_, i) => {
    const a = (i / n) * Math.PI * 2 + (i % 2) * 0.18;
    const r = rMin + ((i * 37) % Math.max(1, rMax - rMin));
    const size = i % 3 === 0 ? 5.5 : i % 2 === 0 ? 4 : 3;
    return (
      <i
        key={i}
        style={
          {
            "--x": `${(Math.cos(a) * r).toFixed(1)}px`,
            "--y": `${(Math.sin(a) * r).toFixed(1)}px`,
            "--d": `${(baseDelay + (i % 6) * 0.045).toFixed(2)}s`,
            "--c": colors[i % colors.length],
            "--sz": `${size}px`,
          } as React.CSSProperties
        }
      />
    );
  });
}

/** شرارات تتجمّع من الخارج للداخل قبل انبثاق الميدالية (Act I). */
function convergeSparks(n: number) {
  const colors = ["#ffffff", "#cfe6ff", "#a5d2ff", "#e0d4ff"];
  return Array.from({ length: n }, (_, i) => {
    const a = (i / n) * Math.PI * 2 + 0.25;
    const r = 74 + ((i * 23) % 44);
    return (
      <i
        key={i}
        style={
          {
            "--x": `${(Math.cos(a) * r).toFixed(1)}px`,
            "--y": `${(Math.sin(a) * r).toFixed(1)}px`,
            "--d": `${(0.02 + (i % 5) * 0.045).toFixed(2)}s`,
            "--c": colors[i % colors.length],
          } as React.CSSProperties
        }
      />
    );
  });
}

/** الميدالية الإمبراطورية للبلاتينيوم (تصميم B) — تتشكّل تدريجياً من 4 مراحل في الإشعار، وتظهر كاملة بهيبتها في صفحة اللعبة. */
export function Crest() {
  return (
    <div className="to-crest">
      <span className="rays" />
      <span className="orbit" />
      <span className="glow" />
      <span className="med-flash" />
      <span className="wave" />
      <span className="wave" />
      <svg viewBox="0 0 132 132" aria-hidden="true">
        <defs>
          <linearGradient id="cb-ring" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="#ffffff" />
            <stop offset="38%" stopColor="#d4e8ff" />
            <stop offset="72%" stopColor="#8faad8" />
            <stop offset="100%" stopColor="#ffffff" />
          </linearGradient>
          <linearGradient id="cb-chalice" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="#ffffff" />
            <stop offset="30%" stopColor="#e6f2ff" />
            <stop offset="68%" stopColor="#99b4df" />
            <stop offset="100%" stopColor="#46597c" />
          </linearGradient>
          <linearGradient id="cb-rim" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor="#9db7df" />
            <stop offset="50%" stopColor="#ffffff" />
            <stop offset="100%" stopColor="#8ba6cf" />
          </linearGradient>
          <radialGradient id="cb-bg" cx="50%" cy="35%" r="62%">
            <stop offset="0%" stopColor="#26365e" />
            <stop offset="60%" stopColor="#10172c" />
            <stop offset="100%" stopColor="#060811" />
          </radialGradient>
        </defs>
        {/* نواة الميدالية */}
        <circle className="m-core" cx="66" cy="66" r="57" fill="url(#cb-bg)" />
        {/* الحلقة الخارجية تُرسم حول الميدالية */}
        <circle className="m-ring-outer" cx="66" cy="66" r="57" fill="none" stroke="url(#cb-ring)" strokeWidth="3.6" strokeDasharray="360" />
        {/* الحلقة الفلكية الداخلية */}
        <circle className="m-ring-inner" cx="66" cy="66" r="49" fill="none" stroke="rgba(220,238,255,.32)" strokeWidth="1.1" strokeDasharray="5 4" />
        {/* الأسهم الأربعة الملكية تُغلق للداخل */}
        <path className="m-spike spike-n" d="M66 1l3.2 9.5-3.2 4.5-3.2-4.5z" fill="#eef6ff" />
        <path className="m-spike spike-s" d="M66 131l3.2-9.5-3.2-4.5-3.2 4.5z" fill="#eef6ff" />
        <path className="m-spike spike-w" d="M1 66l9.5-3.2 4.5 3.2-4.5 3.2z" fill="#eef6ff" />
        <path className="m-spike spike-e" d="M131 66l-9.5-3.2-4.5 3.2 4.5 3.2z" fill="#eef6ff" />
        {/* كأس البلاتينيوم المنحوت */}
        <g className="m-chalice">
          <path d="M45 48h-7.8c-2.6 0-3.6 2-2.7 5.2 1.3 4.6 5 8.6 11 9.4M87 48h7.8c2.6 0 3.6 2 2.7 5.2-1.3 4.6-5 8.6-11 9.4" fill="none" stroke="url(#cb-chalice)" strokeWidth="3.6" strokeLinecap="round" />
          <path d="M45 44h42v14.5c0 11.4-9.2 20-21 20s-21-8.6-21-20z" fill="url(#cb-chalice)" stroke="#ffffff" strokeWidth="1.2" />
          <rect x="42" y="42" width="48" height="4" rx="2" fill="url(#cb-rim)" />
          <path d="M51 49v9c0 5 2.6 9.5 6 12" fill="none" stroke="rgba(255,255,255,.92)" strokeWidth="2" strokeLinecap="round" />
          <path d="M61 78h10v8h8.2l2.8 6H50l2.8-6H61z" fill="url(#cb-chalice)" />
          <rect x="47" y="92" width="38" height="4" rx="1.4" fill="url(#cb-rim)" />
          <rect x="43" y="96" width="46" height="5.5" rx="2" fill="url(#cb-chalice)" stroke="rgba(255,255,255,.5)" strokeWidth=".8" />
        </g>
        {/* نجمة التاج تشتعل فوق الكأس */}
        <path className="m-star" d="M66 20l3 8 8 3-8 3-3 8-3-8-8-3 8-3z" fill="#ffffff" />
      </svg>
    </div>
  );
}

function pct(p: number | null) {
  if (p === null) return null;
  return p < 1 ? p.toFixed(1) : p < 10 ? p.toFixed(1).replace(/\.0$/, "") : Math.round(p).toString();
}

function Card({ p }: { p: Popup }) {
  const label = p.en
    ? `${{ bronze: "Bronze", silver: "Silver", gold: "Gold", platinum: "" }[p.kind]} trophy`
    : `كأس ${{ bronze: "برونزي", silver: "فضي", gold: "ذهبي", platinum: "" }[p.kind]}`;
  return (
    <div className={`to-card ${p.kind}`}>
      {p.kind !== "bronze" && <span className="sweep" />}
      {p.kind === "gold" && <span className="sweep sweep-2" />}
      <div className="to-emb">
        {p.kind === "gold" && <span className="to-halo" />}
        <Emblem p={p} />
        {p.kind !== "bronze" && <span className="glint" />}
      </div>
      {p.kind === "silver" && <div className="sparks">{sparks(6, 26, 44, ["#ffffff", "#d3e0f2"])}</div>}
      {p.kind === "gold" && <div className="sparks">{sparks(16, 32, 68, ["#ffcf4a", "#fff4c2", "#f59e0b", "#ffffff"])}</div>}
      <div className="to-text">
        <div className="kicker" dir="auto">
          {p.kind === "gold" && <span className="to-star" aria-hidden="true">✦</span>}
          {label}
        </div>
        <div className="name" dir="auto">{p.name}</div>
        {p.desc && <div className="desc" dir="auto">{p.desc}</div>}
        <div className="rar" dir="auto">
          {pct(p.percent) !== null ? t(p, `${pct(p.percent)}% من اللاعبين · `, `${pct(p.percent)}% of players · `) : ""}
          {p.unlocked} / {p.total}
        </div>
      </div>
    </div>
  );
}

/** لمسة لونية خفيفة لكل لعبة في حال ما كان عندها صورة غلاف محفوظة. */
function gameAccentGradient(name: string): string {
  const n = name.toLowerCase();
  if (n.includes("cyberpunk")) return "linear-gradient(145deg, #facc15 0%, #be123c 55%, #06b6d4 100%)";
  if (n.includes("red dead")) return "linear-gradient(145deg, #dc2626 0%, #7c2d12 58%, #f59e0b 100%)";
  if (n.includes("god of war")) return "linear-gradient(145deg, #2563eb 0%, #1e3a8a 55%, #38bdf8 100%)";
  if (n.includes("elden") || n.includes("witcher")) return "linear-gradient(145deg, #d97706 0%, #451a03 55%, #fde047 100%)";
  if (n.includes("hollow") || n.includes("bloodborne")) return "linear-gradient(145deg, #4338ca 0%, #1e1b4b 55%, #818cf8 100%)";
  if (n.includes("spider")) return "linear-gradient(145deg, #ef4444 0%, #1d4ed8 60%, #f87171 100%)";
  if (n.includes("marvel") || n.includes("overwatch")) return "linear-gradient(145deg, #f97316 0%, #7e22ce 55%, #38bdf8 100%)";
  let h = 2166136261;
  for (let i = 0; i < n.length; i++) h = Math.imul(h ^ n.charCodeAt(i), 16777619);
  const hue1 = Math.abs(h) % 360;
  const hue2 = (hue1 + 38) % 360;
  return `linear-gradient(145deg, hsl(${hue1} 72% 48%) 0%, hsl(${hue2} 62% 28%) 100%)`;
}

function resolveCoverUrl(cover?: string | null): string | null {
  if (!cover) return null;
  if (/^https?:\/\//i.test(cover) || cover.startsWith("asset:") || cover.startsWith("data:")) return cover;
  try {
    return convertFileSrc(cover);
  } catch {
    return null;
  }
}

function Platinum({ p }: { p: Popup }) {
  const [artBroken, setArtBroken] = useState(false);
  const coverUrl = artBroken ? null : resolveCoverUrl(p.cover);
  const floaters = Array.from({ length: 16 }, (_, i) => (
    <i
      key={i}
      style={
        {
          left: `${(8 + i * 5.6).toFixed(1)}%`,
          "--d": `${(1.4 + (i % 7) * 0.44).toFixed(2)}s`,
        } as React.CSSProperties
      }
    />
  ));
  const subtitle = p.desc || t(p, "جبت كل إنجازات اللعبة بالكامل.", "Earned every achievement in the game.");
  return (
    <div className="to-plat">
      <span className="flash" />
      <div className="converge">{convergeSparks(10)}</div>
      <Crest />
      <div className="burst">{sparks(32, 58, 152, ["#ffffff", "#cfe6ff", "#99d4ff", "#d8c4ff", "#a5f3fc"], 0.88)}</div>
      <div className="plaque">
        <span className="plat-tint" style={{ background: gameAccentGradient(p.game) }} />
        {coverUrl && <img className="plat-art" src={coverUrl} alt="" onError={() => setArtBroken(true)} />}
        <span className="aurora" />
        <span className="sheen" />
        <span className="sheen sheen-2" />
        <div className="float">{floaters}</div>
        <div className="label">
          <span className="crown" aria-hidden="true">✦</span>
          <b>{t(p, "بلاتينيوم", "Platinum")}</b>
          <i />
        </div>
        <div className="plat-title" dir="auto">{p.name}</div>
        <div className="plat-sub" dir="auto">
          <strong>{p.game}</strong>
          <span>·</span>
          <em>{subtitle}</em>
        </div>
        <div className="stats">
          <span>
            {p.unlocked} / {p.total}
          </span>
          {p.hours !== null && p.hours > 0 && <span dir="auto">{t(p, `ختمتها في ${p.hours} ساعة`, `Finished in ${p.hours} h`)}</span>}
          {pct(p.percent) !== null && <span dir="auto">{t(p, `${pct(p.percent)}% نادر جداً`, `${pct(p.percent)}% Ultra Rare`)}</span>}
        </div>
      </div>
    </div>
  );
}

function Overlay() {
  const [current, setCurrent] = useState<{ p: Popup; n: number; leaving: boolean } | null>(null);
  const [right, setRight] = useState(false);
  useEffect(() => {
    invoke<{ position: string }>("trophy_settings").then((s) => setRight(s.position === "top-right"), () => {});
  }, []);

  useEffect(() => {
    let alive = true;
    const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
    (async () => {
      let n = 0;
      for (;;) {
        const p = await invoke<Popup | null>("trophy_next").catch(() => null);
        if (!alive) return;
        if (!p) {
          const closed = await invoke<boolean>("trophy_close").catch(() => true);
          if (closed) return;
          continue;
        }
        n += 1;
        setCurrent({ p, n, leaving: false });
        if (p.sound) {
          try {
            playTrophySound(p.kind);
          } catch {
            // بدون صوت
          }
        }
        await wait(SHOW_MS[p.kind]);
        setCurrent({ p, n, leaving: true });
        await wait(OUT_MS + 150);
      }
    })();
    return () => {
      alive = false;
    };
  }, []);

  if (!current) return null;
  const isPlat = current.p.kind === "platinum";
  return (
    <div key={current.n} className={`to-stage play${isPlat ? " plat-stage" : ""}${right ? " right" : ""}${current.p.en ? "" : " ar"}${current.leaving ? " leaving" : ""}`}>
      {isPlat ? <Platinum p={current.p} /> : <Card p={current.p} />}
    </div>
  );
}

export function mountTrophyOverlay() {
  document.documentElement.classList.add("trophy-mode");
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(<Overlay />);
}
