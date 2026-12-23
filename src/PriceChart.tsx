// رسم أسعار اللعبة مع الوقت (بالريال): خط لكل دولة Steam تتابعها، وخط لأرخص متجر.
// السجل يبدأ من أول ما البرنامج تابع اللعبة (ما فيه مصدر مجاني للأسعار القديمة).

import { useEffect, useMemo, useState } from "react";
import Icon from "./Icon";
import * as api from "./api";
import { lang, tr } from "./i18n";
import type { PriceLow, PricePoint } from "./types";

/** ألوان ثابتة لكل خط (اللون يتبع الخط، ما يتغير لو أخفيت خط ثاني). */
const COLORS: Record<string, string> = { SA: "#3987e5", UA: "#d95926", store: "#199e70" };
const MORE = ["#c98500", "#d55181", "#8b7cf6"];

const W = 640;
const H = 220;
const PAD = { top: 14, right: 14, bottom: 26, left: 46 };

function mockHistory(): PricePoint[] {
  const day = 86400;
  const today = Math.floor(Date.now() / 1000 / day) * day;
  return Array.from({ length: 45 }, (_, i) => {
    const sale = i > 20 && i < 30;
    return {
      day: today - (44 - i) * day,
      steam: { SA: sale ? 99 : 199, UA: sale ? 52 : 86 },
      store: i % 9 === 0 ? null : sale ? 61 : 120 - (i % 5),
    };
  });
}

interface Props {
  appId: string;
  /** اسم الدولة (السعودية، أوكرانيا...). */
  regionName: (code: string) => string;
  low?: PriceLow;
}

export default function PriceChart({ appId, regionName, low }: Props) {
  const [points, setPoints] = useState<PricePoint[] | null>(api.inApp ? null : mockHistory());
  const [hidden, setHidden] = useState<string[]>([]);
  const [hover, setHover] = useState<number | null>(null);

  useEffect(() => {
    if (!api.inApp) return;
    api.priceHistory(appId).then(setPoints, () => setPoints([]));
  }, [appId]);

  const locale = lang === "ar" ? "ar-u-nu-latn-ca-gregory" : "en-GB";
  const rtl = lang === "ar";
  const date = (secs: number) => new Date(secs * 1000).toLocaleDateString(locale, { day: "numeric", month: "short" });

  // الخطوط: دول Steam (السعودية أول) وبعدها أرخص متجر.
  const series = useMemo(() => {
    const countries = [...new Set((points ?? []).flatMap((p) => Object.keys(p.steam)))].sort((a, b) => (a === "SA" ? -1 : b === "SA" ? 1 : a.localeCompare(b)));
    let extra = 0;
    const list = countries.map((c) => ({ key: c, label: `Steam · ${regionName(c)}`, color: COLORS[c] ?? MORE[extra++ % MORE.length], value: (p: PricePoint): number | null => p.steam[c] ?? null }));
    if ((points ?? []).some((p) => p.store != null)) list.push({ key: "store", label: tr("أرخص متجر", "Cheapest store"), color: COLORS.store, value: (p: PricePoint) => p.store ?? null });
    return list;
  }, [points, regionName]);

  if (points === null) {
    return (
      <section className="st-card pc">
        <h3><Icon name="trend" />{tr("السعر مع الوقت", "Price over time")}</h3>
        <div className="gp-skeleton">
          <span />
        </div>
      </section>
    );
  }

  if (points.length < 2) {
    return (
      <section className="st-card pc">
        <h3><Icon name="trend" />{tr("السعر مع الوقت", "Price over time")}</h3>
        <p className="st-note">
          {points.length === 1
            ? tr(`بدأت أسجل أسعارها من ${date(points[0].day)}. الرسم يطلع بعد كم يوم.`, `Recording its prices since ${date(points[0].day)}. The chart shows up after a few days.`)
            : tr("بأسجل أسعارها من أول تحديث. الرسم يطلع بعد كم يوم.", "I'll record its prices from the next update. The chart shows up after a few days.")}
        </p>
      </section>
    );
  }

  const shown = series.filter((s) => !hidden.includes(s.key));
  const values = shown.flatMap((s) => points.map(s.value)).filter((v): v is number => v != null);
  if (low && !hidden.includes("low")) values.push(low.sar);
  const max = Math.max(1, ...values);
  const min = Math.min(...values, max);
  // الأرقام على المحور: من تحت أقل سعر بشوي لفوق أعلى سعر بشوي
  const step = niceStep((max - min) / 3 || max / 3);
  const yMin = Math.max(0, Math.floor((min - step * 0.3) / step) * step);
  const yMax = Math.ceil((max + step * 0.3) / step) * step;
  const first = points[0].day;
  const last = points[points.length - 1].day;
  const x = (day: number) => PAD.left + ((day - first) / Math.max(1, last - first)) * (W - PAD.left - PAD.right);
  const y = (v: number) => PAD.top + (1 - (v - yMin) / Math.max(1, yMax - yMin)) * (H - PAD.top - PAD.bottom);
  const ticks: number[] = [];
  for (let v = yMin; v <= yMax + 0.001; v += step) ticks.push(v);

  // خط على شكل درج: السعر يظل نفسه لين يتغير
  const path = (value: (p: PricePoint) => number | null) => {
    let d = "";
    let prev: number | null = null;
    for (const p of points) {
      const v = value(p);
      if (v == null) {
        prev = null;
        continue;
      }
      d += prev == null ? `M${x(p.day).toFixed(1)},${y(v).toFixed(1)}` : `H${x(p.day).toFixed(1)}V${y(v).toFixed(1)}`;
      prev = v;
    }
    return d;
  };

  const at = hover != null ? points[hover] : null;
  const pickPoint = (clientX: number, rect: DOMRect) => {
    const px = ((clientX - rect.left) / rect.width) * W;
    let best = 0;
    for (let i = 1; i < points.length; i++) if (Math.abs(x(points[i].day) - px) < Math.abs(x(points[best].day) - px)) best = i;
    setHover(best);
  };
  const toggle = (key: string) => setHidden((h) => (h.includes(key) ? h.filter((k) => k !== key) : [...h, key]));

  return (
    <section className="st-card pc">
      <h3>
        <Icon name="trend" />{tr("السعر مع الوقت", "Price over time")}
        <small>{tr(`بالريال، من ${date(first)}`, `In SR, since ${date(first)}`)}</small>
      </h3>
      <div className="pc-legend">
        {series.map((s) => (
          <button key={s.key} type="button" className={hidden.includes(s.key) ? "pc-key off" : "pc-key"} onClick={() => toggle(s.key)}>
            <i style={{ background: s.color }} />
            {s.label}
          </button>
        ))}
        {low && (
          <button type="button" className={hidden.includes("low") ? "pc-key off" : "pc-key"} onClick={() => toggle("low")}>
            <i className="dash" />
            {tr("أقل سعر شفناه", "Lowest seen")}
          </button>
        )}
      </div>
      <div className="pc-plot">
        <svg viewBox={`0 0 ${W} ${H}`} role="img" aria-label={tr("رسم أسعار اللعبة", "Price chart")} onMouseMove={(e) => pickPoint(e.clientX, e.currentTarget.getBoundingClientRect())} onMouseLeave={() => setHover(null)}>
          {ticks.map((t) => (
            <g key={t}>
              <line className="pc-grid" x1={PAD.left} x2={W - PAD.right} y1={y(t)} y2={y(t)} />
              <text className="pc-axis" x={PAD.left - 8} y={y(t) + 4} textAnchor="end">
                {Math.round(t)}
              </text>
            </g>
          ))}
          {/* التواريخ بالعربي تنكتب من اليمين، فنقلب «البداية والنهاية» حقها */}
          <text className="pc-axis" x={PAD.left} y={H - 6} direction={rtl ? "rtl" : "ltr"} textAnchor={rtl ? "end" : "start"}>
            {date(first)}
          </text>
          <text className="pc-axis" x={W - PAD.right} y={H - 6} direction={rtl ? "rtl" : "ltr"} textAnchor={rtl ? "start" : "end"}>
            {date(last)}
          </text>
          {low && !hidden.includes("low") && <line className="pc-low" x1={PAD.left} x2={W - PAD.right} y1={y(low.sar)} y2={y(low.sar)} />}
          {shown.map((s) => (
            <path key={s.key} d={path(s.value)} fill="none" stroke={s.color} strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" />
          ))}
          {at && (
            <g>
              <line className="pc-cross" x1={x(at.day)} x2={x(at.day)} y1={PAD.top} y2={H - PAD.bottom} />
              {shown.map((s) => {
                const v = s.value(at);
                return v == null ? null : <circle key={s.key} cx={x(at.day)} cy={y(v)} r={4.5} fill={s.color} className="pc-dot" />;
              })}
            </g>
          )}
        </svg>
        {at && (
          <div className="pc-tip" style={{ insetInlineStart: x(at.day) / W > 0.6 ? undefined : `${(x(at.day) / W) * 100}%`, insetInlineEnd: x(at.day) / W > 0.6 ? `${(1 - x(at.day) / W) * 100}%` : undefined }}>
            <b>{date(at.day)}</b>
            {shown.map((s) => {
              const v = s.value(at);
              return v == null ? null : (
                <span key={s.key}>
                  <i style={{ background: s.color }} />
                  {s.label}
                  <em dir="ltr">{v.toFixed(0)} SR</em>
                </span>
              );
            })}
          </div>
        )}
      </div>
      {low && (
        <small className="pc-foot">
          <LowSeen low={low} date={date(low.seen)} />
        </small>
      )}
    </section>
  );
}

/** خطوة «حلوة» للمحور (1، 2، 5، 10، 20، 50...). */
function niceStep(raw: number): number {
  const p = Math.pow(10, Math.floor(Math.log10(Math.max(raw, 0.01))));
  const n = raw / p;
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 5 ? 5 : 10) * p;
}

/** «أقل سعر شفناه ≈ 43 SR · Steam · UA · 24 نوفمبر»: كل جزء معزول عشان العربي والإنجليزي ما يتلخبطون. */
export function LowSeen({ low, date }: { low: PriceLow; date: string }) {
  return (
    <>
      {tr("أقل سعر شفناه", "Lowest seen")} <bdi dir="ltr">≈ {low.sar.toFixed(0)} SR</bdi> · <bdi dir="ltr">{low.atWhere}</bdi> · <bdi>{date}</bdi>
    </>
  );
}
