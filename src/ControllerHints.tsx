// شريط أزرار اليد تحت الشاشة: يطلع لما تمسك يد التحكم ويختفي لما ترجع للماوس.
// الأشكال حسب اختيارك (Xbox أو بلايستيشن) أو حسب اليد نفسها.

import { useEffect, useState, type ReactElement } from "react";
import { glyphPreference, type Glyphs } from "./gamepad";
import { tr } from "./i18n";
import "./ControllerHints.css";

type Btn = "a" | "b" | "x" | "y" | "lr" | "menu";

const XBOX: Record<Btn, { label: string; cls: string }> = {
  a: { label: "A", cls: "xa" },
  b: { label: "B", cls: "xb" },
  x: { label: "X", cls: "xx" },
  y: { label: "Y", cls: "xy" },
  lr: { label: "LB RB", cls: "bumper" },
  menu: { label: "☰", cls: "menu" },
};

/** رموز بلايستيشن مرسومة (✕ ○ □ △) بألوانها. */
function PsGlyph({ b }: { b: "a" | "b" | "x" | "y" }) {
  const paths: Record<string, ReactElement> = {
    a: <path d="M8 8l8 8M16 8l-8 8" />,
    b: <circle cx="12" cy="12" r="4.6" />,
    x: <rect x="7.6" y="7.6" width="8.8" height="8.8" rx="0.6" />,
    y: <path d="M12 6.8l5.2 9H6.8z" />,
  };
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true">
      {paths[b]}
    </svg>
  );
}

const PS_CLS: Record<string, string> = { a: "pa", b: "pb", x: "px", y: "py" };

function Key({ b, glyphs }: { b: Btn; glyphs: Glyphs }) {
  if (glyphs === "ps" && (b === "a" || b === "b" || b === "x" || b === "y")) {
    return (
      <span className={`ch-key round ${PS_CLS[b]}`}>
        <PsGlyph b={b} />
      </span>
    );
  }
  if (glyphs === "ps" && b === "lr") return <span className="ch-key bumper">L1 R1</span>;
  if (glyphs === "ps" && b === "menu") return <span className="ch-key menu">OPTIONS</span>;
  const x = XBOX[b];
  return <span className={`ch-key ${b === "a" || b === "b" || b === "x" || b === "y" ? "round" : ""} ${x.cls}`}>{x.label}</span>;
}

export default function ControllerHints() {
  const [active, setActive] = useState(false);
  const [detected, setDetected] = useState<Glyphs>("xbox");
  const [pref, setPref] = useState(glyphPreference());
  const [hello, setHello] = useState(false);

  useEffect(() => {
    const on = (e: Event) => {
      const d = (e as CustomEvent).detail ?? {};
      if (typeof d.active === "boolean") {
        setActive(d.active);
        if (d.active) {
          setHello(true);
          setTimeout(() => setHello(false), 2200);
        }
      }
      if (d.glyphs === "xbox" || d.glyphs === "ps") setDetected(d.glyphs);
      setPref(glyphPreference());
    };
    window.addEventListener("mesh-pad", on);
    return () => window.removeEventListener("mesh-pad", on);
  }, []);

  const glyphs: Glyphs = pref === "auto" ? detected : pref;
  const items: [Btn, string][] = [
    ["a", tr("اختيار", "Select")],
    ["b", tr("رجوع", "Back")],
    ["x", tr("العب", "Play")],
    ["y", tr("بحث", "Search")],
    ["lr", tr("الصفحات", "Pages")],
    ["menu", tr("الإعدادات", "Settings")],
  ];
  return (
    <div className={active ? "ch on" : "ch"} aria-hidden={!active}>
      {hello && <div className="ch-hello">{tr("🎮 يد التحكم جاهزة", "🎮 Controller ready")}</div>}
      <div className="ch-bar">
        {items.map(([b, label]) => (
          <span key={b} className="ch-item">
            <Key b={b} glyphs={glyphs} />
            {label}
          </span>
        ))}
      </div>
    </div>
  );
}
