import { useId, type CSSProperties } from "react";
import { cn } from "../../lib/cn";
import type { ProfileEffectId } from "./profileEffects";
import "./profileEffects.css";

interface ParticleStyle extends CSSProperties {
  "--x"?: string;
  "--y"?: string;
  "--s"?: string;
  "--h"?: string;
  "--dx"?: string;
  "--dur"?: string;
  "--del"?: string;
  "--c"?: string;
  "--fs"?: string;
}

const SAKURA_PETALS: readonly (ParticleStyle & { fill: string })[] = [
  { "--x": "6%", "--s": "11px", "--dx": "26px", "--dur": "6.2s", "--del": "-0.5s", fill: "#fbcfe8" },
  { "--x": "16%", "--s": "9px", "--dx": "32px", "--dur": "5.4s", "--del": "-2.7s", fill: "#f9a8d4" },
  { "--x": "27%", "--s": "12px", "--dx": "22px", "--dur": "7.0s", "--del": "-4.1s", fill: "#fce7f3" },
  { "--x": "39%", "--s": "10px", "--dx": "36px", "--dur": "5.8s", "--del": "-1.4s", fill: "#f472b6" },
  { "--x": "50%", "--s": "8.5px", "--dx": "28px", "--dur": "6.5s", "--del": "-3.3s", fill: "#fbcfe8" },
  { "--x": "61%", "--s": "11.5px", "--dx": "24px", "--dur": "5.9s", "--del": "-0.9s", fill: "#f9a8d4" },
  { "--x": "72%", "--s": "9.5px", "--dx": "30px", "--dur": "6.8s", "--del": "-4.9s", fill: "#fce7f3" },
  { "--x": "83%", "--s": "11px", "--dx": "20px", "--dur": "5.6s", "--del": "-2.2s", fill: "#f472b6" },
  { "--x": "92%", "--s": "9px", "--dx": "18px", "--dur": "6.4s", "--del": "-3.8s", fill: "#fbcfe8" },
  { "--x": "33%", "--s": "10px", "--dx": "29px", "--dur": "7.2s", "--del": "-5.5s", fill: "#f9a8d4" },
];

const NEON_STREAKS: readonly ParticleStyle[] = [
  { "--x": "10%", "--h": "28px", "--c": "#22d3ee", "--dur": "1.6s", "--del": "-0.2s" },
  { "--x": "19%", "--h": "36px", "--c": "#e879f9", "--dur": "2.1s", "--del": "-1.1s" },
  { "--x": "28%", "--h": "24px", "--c": "#38bdf8", "--dur": "1.5s", "--del": "-0.7s" },
  { "--x": "37%", "--h": "42px", "--c": "#22d3ee", "--dur": "2.3s", "--del": "-1.8s" },
  { "--x": "47%", "--h": "30px", "--c": "#f472b6", "--dur": "1.75s", "--del": "-0.4s" },
  { "--x": "56%", "--h": "38px", "--c": "#22d3ee", "--dur": "2.0s", "--del": "-1.3s" },
  { "--x": "65%", "--h": "26px", "--c": "#e879f9", "--dur": "1.55s", "--del": "-0.9s" },
  { "--x": "75%", "--h": "40px", "--c": "#38bdf8", "--dur": "2.2s", "--del": "-1.6s" },
  { "--x": "84%", "--h": "32px", "--c": "#22d3ee", "--dur": "1.8s", "--del": "-0.5s" },
  { "--x": "93%", "--h": "28px", "--c": "#e879f9", "--dur": "1.95s", "--del": "-1.4s" },
  { "--x": "102%", "--h": "34px", "--c": "#38bdf8", "--dur": "1.7s", "--del": "-0.8s" },
  { "--x": "110%", "--h": "26px", "--c": "#22d3ee", "--dur": "2.05s", "--del": "-1.2s" },
];

const MATRIX_COLS: readonly { style: ParticleStyle; glyphs: string[]; head: string }[] = [
  { style: { "--x": "2%", "--fs": "10px", "--dur": "3.6s", "--del": "-0.4s" }, glyphs: ["0", "7", "1", "9", "4", "0", "3", "8", "2"], head: "5" },
  { style: { "--x": "9%", "--fs": "11px", "--dur": "4.4s", "--del": "-2.1s" }, glyphs: ["9", "2", "0", "5", "1", "A", "6", "3", "7", "0"], head: "8" },
  { style: { "--x": "16%", "--fs": "10px", "--dur": "3.3s", "--del": "-1.2s" }, glyphs: ["1", "4", "8", "0", "6", "2", "9", "5"], head: "1" },
  { style: { "--x": "23%", "--fs": "12px", "--dur": "4.8s", "--del": "-3.4s" }, glyphs: ["3", "0", "7", "2", "9", "1", "ｱ", "4", "8", "6"], head: "0" },
  { style: { "--x": "30%", "--fs": "10px", "--dur": "3.9s", "--del": "-0.9s" }, glyphs: ["8", "5", "1", "0", "4", "7", "2", "9", "3"], head: "7" },
  { style: { "--x": "37%", "--fs": "11px", "--dur": "4.2s", "--del": "-2.7s" }, glyphs: ["6", "1", "9", "3", "0", "F", "5", "8", "2", "4"], head: "9" },
  { style: { "--x": "44%", "--fs": "10px", "--dur": "3.5s", "--del": "-1.8s" }, glyphs: ["2", "7", "0", "4", "8", "1", "6", "3"], head: "4" },
  { style: { "--x": "51%", "--fs": "12px", "--dur": "4.6s", "--del": "-0.2s" }, glyphs: ["5", "9", "1", "6", "0", "3", "ﾐ", "7", "2", "8"], head: "2" },
  { style: { "--x": "58%", "--fs": "10px", "--dur": "3.8s", "--del": "-2.9s" }, glyphs: ["0", "3", "8", "5", "2", "9", "1", "4", "6"], head: "0" },
  { style: { "--x": "65%", "--fs": "11px", "--dur": "4.3s", "--del": "-1.5s" }, glyphs: ["7", "4", "1", "8", "0", "C", "3", "9", "5", "2"], head: "6" },
  { style: { "--x": "72%", "--fs": "10px", "--dur": "3.4s", "--del": "-3.1s" }, glyphs: ["4", "0", "6", "2", "9", "7", "1", "5"], head: "3" },
  { style: { "--x": "79%", "--fs": "12px", "--dur": "4.9s", "--del": "-0.7s" }, glyphs: ["1", "8", "3", "0", "5", "2", "ｶ", "6", "9", "4"], head: "8" },
  { style: { "--x": "86%", "--fs": "10px", "--dur": "3.7s", "--del": "-2.4s" }, glyphs: ["9", "5", "2", "7", "0", "4", "8", "1", "3"], head: "1" },
  { style: { "--x": "93%", "--fs": "11px", "--dur": "4.1s", "--del": "-1.1s" }, glyphs: ["6", "0", "4", "9", "1", "E", "7", "2", "5", "8"], head: "9" },
];

const MATRIX_PREVIEW_COLS = MATRIX_COLS.filter((_, i) => i % 2 === 0);

const STARS: readonly (ParticleStyle & { sparkle?: boolean })[] = [
  { "--x": "8%", "--y": "14%", "--s": "9px", "--c": "#ffffff", "--dur": "2.6s", "--del": "-0.3s", sparkle: true },
  { "--x": "17%", "--y": "34%", "--s": "4px", "--c": "#bfdbfe", "--dur": "3.1s", "--del": "-1.5s" },
  { "--x": "25%", "--y": "10%", "--s": "6px", "--c": "#fef08a", "--dur": "2.4s", "--del": "-0.8s", sparkle: true },
  { "--x": "34%", "--y": "28%", "--s": "3.5px", "--c": "#ffffff", "--dur": "3.5s", "--del": "-2.2s" },
  { "--x": "44%", "--y": "16%", "--s": "8px", "--c": "#93c5fd", "--dur": "2.9s", "--del": "-1.1s", sparkle: true },
  { "--x": "54%", "--y": "38%", "--s": "4px", "--c": "#ffffff", "--dur": "3.2s", "--del": "-2.7s" },
  { "--x": "63%", "--y": "12%", "--s": "10px", "--c": "#ffffff", "--dur": "2.5s", "--del": "-0.5s", sparkle: true },
  { "--x": "72%", "--y": "26%", "--s": "4.5px", "--c": "#fef08a", "--dur": "3.4s", "--del": "-1.9s" },
  { "--x": "81%", "--y": "18%", "--s": "7px", "--c": "#bfdbfe", "--dur": "2.8s", "--del": "-0.9s", sparkle: true },
  { "--x": "90%", "--y": "32%", "--s": "4px", "--c": "#ffffff", "--dur": "3.0s", "--del": "-2.4s" },
  { "--x": "14%", "--y": "68%", "--s": "5px", "--c": "#93c5fd", "--dur": "3.6s", "--del": "-1.4s" },
  { "--x": "85%", "--y": "72%", "--s": "7px", "--c": "#fef08a", "--dur": "3.1s", "--del": "-2.1s", sparkle: true },
  { "--x": "60%", "--y": "78%", "--s": "4px", "--c": "#ffffff", "--dur": "2.9s", "--del": "-0.6s" },
];

const SHOOTING_STARS: readonly ParticleStyle[] = [
  { "--x": "18%", "--y": "12%", "--dur": "6.5s", "--del": "-1.2s" },
  { "--x": "52%", "--y": "24%", "--dur": "8.2s", "--del": "-5.0s" },
];

export interface ProfileEffectOverlayProps {
  effectId?: ProfileEffectId | null;
  variant?: "card" | "preview";
  className?: string;
}

export function ProfileEffectOverlay({
  effectId,
  variant = "card",
  className,
}: ProfileEffectOverlayProps) {
  const auroraGradId = useId();
  if (!effectId || effectId === "none") return null;

  const isPreview = variant === "preview";

  return (
    <div
      aria-hidden="true"
      data-profile-effect={effectId}
      className={cn(
        "oc-pf-effect pointer-events-none",
        `oc-pf-effect--${effectId}`,
        isPreview && "oc-pf-effect--preview",
        className,
      )}
    >
      {effectId === "embers" && (
        <div className="oc-pf-ember-glow" />
      )}

      {effectId === "sakura" && (
        <>
          <div className="oc-pf-sakura-tint" />
          {(isPreview ? SAKURA_PETALS.slice(0, 6) : SAKURA_PETALS).map(({ fill, ...style }, i) => (
            <svg
              key={i}
              viewBox="0 0 16 16"
              className="oc-pf-petal"
              style={style}
              focusable="false"
            >
              <path
                d="M8 1C11.2 2.4 13.5 6 12.6 9.8C11.9 12.8 9.7 14.5 8 15C6.3 14.5 4.1 12.8 3.4 9.8C2.5 6 4.8 2.4 8 1Z"
                fill={fill}
              />
              <path d="M8 1.3L7.1 4.2L8 3.2L8.9 4.2Z" fill="#ffffff" fillOpacity="0.45" />
            </svg>
          ))}
        </>
      )}

      {effectId === "neon-rain" && (
        <>
          <div className="oc-pf-neon-sheen" />
          {(isPreview ? NEON_STREAKS.slice(0, 8) : NEON_STREAKS).map((style, i) => (
            <span key={i} className="oc-pf-rain-drop" style={style} />
          ))}
        </>
      )}

      {effectId === "aurora" && (
        <div className="oc-pf-aurora-wrap">
          <div className="oc-pf-aurora-band oc-pf-aurora-band--1" />
          <div className="oc-pf-aurora-band oc-pf-aurora-band--2" />
          <div className="oc-pf-aurora-band oc-pf-aurora-band--3" />
          <svg
            viewBox="0 0 320 120"
            preserveAspectRatio="none"
            className="oc-pf-aurora-ribbon"
            focusable="false"
          >
            <defs>
              <linearGradient id={auroraGradId} x1="0%" y1="0%" x2="100%" y2="0%">
                <stop offset="0%" stopColor="#34d399" stopOpacity="0" />
                <stop offset="30%" stopColor="#34d399" stopOpacity="0.55" />
                <stop offset="65%" stopColor="#22d3ee" stopOpacity="0.5" />
                <stop offset="100%" stopColor="#a78bfa" stopOpacity="0" />
              </linearGradient>
            </defs>
            <path
              d="M0 52 C 65 18, 125 82, 195 42 C 250 12, 285 58, 320 34 L 320 0 L 0 0 Z"
              fill={`url(#${auroraGradId})`}
            />
          </svg>
        </div>
      )}

      {effectId === "matrix" && (
        <>
          <div className="oc-pf-matrix-tint" />
          {(isPreview ? MATRIX_PREVIEW_COLS : MATRIX_COLS).map((col, i) => {
            const trail = isPreview ? col.glyphs.slice(-6) : col.glyphs;
            return (
              <div key={i} className="oc-pf-matrix-col" style={col.style}>
                {trail.map((g, gi) => (
                  <span
                    key={gi}
                    className="oc-pf-matrix-digit"
                    style={{ opacity: Number((0.18 + ((gi + 1) / trail.length) * 0.78).toFixed(2)) }}
                  >
                    {g}
                  </span>
                ))}
                <span className="oc-pf-matrix-head">{col.head}</span>
              </div>
            );
          })}
        </>
      )}

      {effectId === "starfield" && (
        <>
          {(isPreview ? STARS.slice(0, 8) : STARS).map(({ sparkle, ...style }, i) =>
            sparkle ? (
              <svg
                key={i}
                viewBox="0 0 16 16"
                className="oc-pf-star"
                style={style}
                focusable="false"
              >
                <path
                  d="M8 0.5L9.7 6.3L15.5 8L9.7 9.7L8 15.5L6.3 9.7L0.5 8L6.3 6.3Z"
                  fill="currentColor"
                />
              </svg>
            ) : (
              <span
                key={i}
                className="oc-pf-star rounded-full bg-current"
                style={style}
              />
            ),
          )}
          {(isPreview ? SHOOTING_STARS.slice(0, 1) : SHOOTING_STARS).map((style, i) => (
            <span key={`shoot-${i}`} className="oc-pf-shooting-star" style={style} />
          ))}
        </>
      )}

      {effectId === "glitch" && (
        <>
          <div className="oc-pf-scanlines" />
          <div className="oc-pf-vhs-roll" />
          <div className="oc-pf-glitch-edge" />
          <div className="oc-pf-glitch-slice" />
        </>
      )}
    </div>
  );
}