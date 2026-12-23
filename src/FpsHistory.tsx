// سجل أداء اللعبة: الفريمات جلسة بجلسة (المتوسط وأقل 1%)، عشان تشوف إذا التعديلات فادت.
// مثل: «بعد ما طبّقت الإعدادات، Marvel طلعت من 120 إلى 144».

import Icon from "./Icon";
import { useState } from "react";
import { tr } from "./i18n";
import type { Measurement } from "./types";
import "./Wishlist.css";
import "./FpsHistory.css";

const AVG = "#3987e5";
const LOW = "#d95926";
const W = 900;
const H = 230;
const PAD = { top: 12, right: 12, bottom: 24, left: 40 };

export default function FpsHistory({ sessions, appliedOn }: { sessions: Measurement[]; appliedOn?: string | null }) {
  const [hover, setHover] = useState<number | null>(null);
  // آخر 20 جلسة
  const list = sessions.slice(-20);
  if (list.length < 2) return null;
  const first = list[0];
  const last = list[list.length - 1];
  const change = first.fpsAvg > 0 ? Math.round(((last.fpsAvg - first.fpsAvg) / first.fpsAvg) * 100) : 0;
  const max = Math.max(...list.map((s) => s.fpsAvg)) * 1.08;
  const min = Math.min(...list.map((s) => s.fpsLow1)) * 0.85;
  const x = (i: number) => PAD.left + (i / (list.length - 1)) * (W - PAD.left - PAD.right);
  const y = (v: number) => PAD.top + (1 - (v - min) / Math.max(1, max - min)) * (H - PAD.top - PAD.bottom);
  const line = (pick: (s: Measurement) => number) => list.map((s, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(pick(s)).toFixed(1)}`).join("");
  const ticks = [min, (min + max) / 2, max].map((v) => Math.round(v));
  const at = hover != null ? list[hover] : null;
  // يوم «طبّقت الإعدادات»: خط بين آخر جلسة قبله وأول جلسة بعده (لو فيه جلسات قبل وبعد)
  const afterIdx = appliedOn ? list.findIndex((s) => s.date >= appliedOn) : -1;
  const markX = afterIdx > 0 ? (x(afterIdx - 1) + x(afterIdx)) / 2 : null;
  const beforeAvg = afterIdx > 0 ? list.slice(0, afterIdx).reduce((a, s) => a + s.fpsAvg, 0) / afterIdx : 0;
  const afterAvg = afterIdx > 0 ? list.slice(afterIdx).reduce((a, s) => a + s.fpsAvg, 0) / (list.length - afterIdx) : 0;

  return (
    <div className="fh">
      <div className="fh-head">
        <strong><Icon name="bars" />{tr("الأداء جلسة بجلسة", "Performance by session")}</strong>
        <span className={change > 2 ? "fh-change up" : change < -2 ? "fh-change down" : "fh-change"}>
          {tr(`من ${Math.round(first.fpsAvg)} إلى ${Math.round(last.fpsAvg)} فريم`, `From ${Math.round(first.fpsAvg)} to ${Math.round(last.fpsAvg)} fps`)}
          {Math.abs(change) > 2 && <b dir="ltr"> ({change > 0 ? "+" : ""}{change}%)</b>}
        </span>
      </div>
      {markX != null && (
        <p className="fh-mark-note">
          {tr(
            `قبل ما تطبّق الإعدادات: ${Math.round(beforeAvg)} فريم في المتوسط. بعدها: ${Math.round(afterAvg)}.`,
            `Before applying settings: ${Math.round(beforeAvg)} fps on average. After: ${Math.round(afterAvg)}.`,
          )}
        </p>
      )}
      <div className="fh-legend">
        <span>
          <i style={{ background: AVG }} />
          {tr("المتوسط", "Average")}
        </span>
        <span>
          <i style={{ background: LOW }} />
          {tr("أقل 1%", "1% low")}
        </span>
      </div>
      <div className="fh-plot">
        <svg
          viewBox={`0 0 ${W} ${H}`}
          role="img"
          aria-label={tr("رسم الفريمات لكل جلسة", "FPS per session")}
          onMouseMove={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            const px = ((e.clientX - r.left) / r.width) * W;
            setHover(Math.max(0, Math.min(list.length - 1, Math.round(((px - PAD.left) / (W - PAD.left - PAD.right)) * (list.length - 1)))));
          }}
          onMouseLeave={() => setHover(null)}
        >
          {ticks.map((t) => (
            <g key={t}>
              <line className="pc-grid" x1={PAD.left} x2={W - PAD.right} y1={y(t)} y2={y(t)} />
              <text className="pc-axis" x={PAD.left - 6} y={y(t) + 4} textAnchor="end">
                {t}
              </text>
            </g>
          ))}
          <text className="pc-axis" x={PAD.left} y={H - 6} textAnchor="start">
            {first.date.slice(5)}
          </text>
          <text className="pc-axis" x={W - PAD.right} y={H - 6} textAnchor="end">
            {last.date.slice(5)}
          </text>
          {markX != null && (
            <g className="fh-mark">
              <line x1={markX} x2={markX} y1={PAD.top} y2={H - PAD.bottom} />
              <text x={markX} y={PAD.top + 12} textAnchor="middle" direction="rtl">
                {tr("طبّقت الإعدادات", "Settings applied")}
              </text>
            </g>
          )}
          <path d={line((s) => s.fpsLow1)} fill="none" stroke={LOW} strokeWidth={2} strokeLinejoin="round" />
          <path d={line((s) => s.fpsAvg)} fill="none" stroke={AVG} strokeWidth={2} strokeLinejoin="round" />
          {list.map((s, i) => (
            <g key={i}>
              <circle cx={x(i)} cy={y(s.fpsAvg)} r={hover === i ? 5 : 3.5} fill={AVG} className="pc-dot" />
              <circle cx={x(i)} cy={y(s.fpsLow1)} r={hover === i ? 5 : 3.5} fill={LOW} className="pc-dot" />
            </g>
          ))}
          {at && hover != null && <line className="pc-cross" x1={x(hover)} x2={x(hover)} y1={PAD.top} y2={H - PAD.bottom} />}
        </svg>
        {at && hover != null && (
          <div className="pc-tip" style={x(hover) / W > 0.6 ? { insetInlineEnd: `${(1 - x(hover) / W) * 100}%` } : { insetInlineStart: `${(x(hover) / W) * 100}%` }}>
            <b>{at.date}</b>
            <span>
              <i style={{ background: AVG }} />
              {tr("المتوسط", "Average")}
              <em>{Math.round(at.fpsAvg)}</em>
            </span>
            <span>
              <i style={{ background: LOW }} />
              {tr("أقل 1%", "1% low")}
              <em>{Math.round(at.fpsLow1)}</em>
            </span>
          </div>
        )}
      </div>
    </div>
  );
}
