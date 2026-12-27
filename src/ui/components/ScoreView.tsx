import { useEffect, useRef } from "react";
import { usePhosphor } from "../usePhosphor.ts";
import { engine } from "../../audio/AudioEngine.ts";
import { currentPlan, onPlan, type SpokenPlan } from "../speech.ts";
import { activation, type Gesture } from "../../wasm/engine.ts";
import { core, mix, TEXT, V } from "../colors.ts";
import { beam, beamPts, blockLineH, label, LABEL_MIN, labelBlock, type LabelOpts, labelWidth, type Pt, seg, wrapLabel } from "../render/vector.ts";

/** rows of the score, coloured like the articulators on the face (lips pink, tongue green, soft palate white, glottis amber) */
const ROWS: { name: string; keys: string[]; color: string }[] = [
  { name: "Lips", keys: ["lipAp", "lipProt", "lipWidth", "labiodental"], color: V.pink },
  { name: "Tongue tip", keys: ["ttX", "ttY", "ttCurl", "lateral"], color: V.green },
  { name: "Tongue body", keys: ["tbX", "tbY", "root"], color: V.green },
  { name: "Soft palate", keys: ["velum"], color: V.white },
  { name: "Glottis", keys: ["abduction", "closure", "contact", "creak", "aspiration"], color: V.amber },
];

/**
 * the score's text: medium weight in a light tint of each row's colour. Thin strokes in the line
 * colours (at 9 px, 85%) all but vanished, worst on a phone
 */
const NAME: LabelOpts = { size: LABEL_MIN, weight: "m", ls: 0.14 };
const GESTURE: LabelOpts = { size: LABEL_MIN, weight: "m", align: "center", ls: 0.08 };
const HZ: LabelOpts = { size: LABEL_MIN, color: core(V.amber), weight: "m", ls: 0.1 };
const PHONE: LabelOpts = { size: 12, align: "center", ls: 0 };
const CLOCK: LabelOpts = { size: LABEL_MIN, color: mix(V.white, "#000000", 0.2), ls: 0.12 };

function rowOf(g: Gesture): number {
  const keys = Object.keys(g.targets);
  // vowel gestures touch body + lips; draw them on the body row
  if (keys.includes("tbX") && keys.includes("lipAp") && keys.length > 4) return 2;
  // tip-driven segments that also round the lips (/ɹ ʃ/) belong to the tongue-tip row
  if (keys.includes("ttX") || keys.includes("ttCurl")) return 1;
  for (let r = 0; r < ROWS.length; r++) if (keys.some((k) => ROWS[r].keys.includes(k))) return r;
  return -1;
}

/** current time on the plan's clock (s), or -1 when nothing is playing */
export function planNow(sp: SpokenPlan | null): number {
  const tele = engine.latest;
  return sp && sp.offset !== null && tele ? tele.t.clock - sp.offset : -1;
}

/** Gestural score of the current utterance (Articulatory Phonology), with a live playhead. */
export function ScoreView() {
  const planRef = useRef<SpokenPlan | null>(currentPlan());
  useEffect(() => onPlan((p) => (planRef.current = p)), []);
  const ref = usePhosphor(({ ctx, w, h }) => {
    const sp = planRef.current;
    // the rows start right after the longest name
    const left = 14 + Math.max(...ROWS.map((r) => labelWidth(ctx, r.name.toUpperCase(), NAME))) + 14;
    const right = w - 14, top = 18, bottom = h - 26;
    const rowH = (bottom - top) / (ROWS.length + 1);
    ROWS.forEach((r, i) => label(ctx, r.name.toUpperCase(), 14, top + rowH * (i + 0.62), { ...NAME, color: core(r.color) }));
    label(ctx, "PITCH", 14, top + rowH * (ROWS.length + 0.62), { ...NAME, color: core(V.amber) });
    for (let i = 1; i <= ROWS.length + 1; i++) seg(ctx, left, top + rowH * i, right, top + rowH * i, V.frame, 1);
    if (!sp) {
      // on black over the rules, wrapped to the score's width
      const msg = "SPEAK SOMETHING TO SEE ITS GESTURES: WHICH ARTICULATOR MOVES, WHEN, AND HOW THEY OVERLAP.";
      const cy = (top + bottom) / 2;
      const bh = wrapLabel(ctx, msg, right - left - 16, { size: LABEL_MIN, ls: 0.12 }).length * blockLineH(10) + 8;
      ctx.fillStyle = "#000";
      ctx.fillRect(left, cy - bh / 2, right - left, bh);
      labelBlock(ctx, msg, left + 8, cy, right - left - 16, { size: LABEL_MIN, color: TEXT.secondary, ls: 0.12 });
      return;
    }
    const plan = sp.plan;
    const T0 = -0.05, T1 = plan.end + 0.15;
    const f0s: { t: number; f: number }[] = [];
    for (const g of plan.gestures) {
      if (g.targets.f0 !== undefined) f0s.push({ t: (g.t0 + g.t1) / 2, f: g.targets.f0 });
    }
    f0s.sort((a, b) => a.t - b.t);
    // A late rise can end at the last syllable. Leave its frequency on the canvas,
    // keeping the same time scale for every row, the segments and the playhead.
    // (not .at(-1): Safari 15.0-15.3 lacks it, and a throw here stops the score's animation)
    const end = f0s.length ? f0s[f0s.length - 1] : undefined;
    const hz = end ? `${Math.round(end.f)} HZ` : "";
    let scale = (right - left) / (T1 - T0);
    if (end && end.t > T0) scale = Math.min(scale, (w - left - 12 - labelWidth(ctx, hz, HZ)) / (end.t - T0));
    const X = (t: number) => left + (t - T0) * scale;
    const now = planNow(sp);
    // Labels are placed after every gesture is drawn, row by row from left to right: a plan lists
    // its vowels before its consonants (California appends more after the exhale), so the order
    // gestures are drawn in is not the order their labels sit in.
    const candidates: { r: number; text: string; x: number; half: number; y: number; color: string }[] = [];
    for (const g of plan.gestures) {
      if (g.targets.f0 !== undefined) continue;
      const r = rowOf(g);
      if (r < 0) continue;
      const yb = top + rowH * (r + 1) - 3, yt = top + rowH * r + 7;
      const x0 = X(g.t0 - g.rampIn), xa = X(g.t0), xb = X(g.t1), x1 = X(g.t1 + g.rampOut);
      const isVowel = r === 2 && Object.keys(g.targets).length > 4;
      const act = now >= g.t0 - g.rampIn && now <= g.t1 + g.rampOut ? activation(g, now) : 0;
      // a gesture is a trapezoid: ramp in, plateau, ramp out
      const p = new Path2D();
      p.moveTo(x0, yb);
      p.lineTo(xa, yt);
      p.lineTo(xb, yt);
      p.lineTo(x1, yb);
      beam(ctx, p, ROWS[r].color, act > 0.05 ? 1.5 : 1.1, { alpha: act > 0.05 ? 0.6 + 0.4 * act : isVowel ? 0.42 : 0.75, hot: act > 0.5 });
      const lbl = g.label === "aspiration" || g.label === "voiceless" ? "OPEN" : g.label === "velum" ? "LOWERED" : g.label;
      if (!lbl) continue;
      // only within its own trapezoid's foot, as on main (the letters stand taller than the
      // trapezoid, so measuring at their tops would keep almost no label)
      const y = yb - 4, x = (xa + xb) / 2, half = labelWidth(ctx, lbl, GESTURE) / 2;
      if (x - half < x0 + 3 || x + half > Math.min(x1, right) - 3) continue;
      const color = core(ROWS[r].color);
      candidates.push({ r, text: lbl, x, half, y, color: isVowel && act < 0.05 ? mix(color, "#000000", 0.25) : color });
    }
    // Gestures overlap, so labels that fit can still collide: on each row keep as many as fit
    // side by side (taken by right edge, each 3 px clear of the last), then draw them above the
    // lines of the neighbouring gestures.
    candidates.sort((a, b) => a.x + a.half - (b.x + b.half));
    const lastLabel = ROWS.map(() => left);
    const labels: { text: string; x: number; y: number; color: string }[] = [];
    for (const c of candidates) {
      if (c.x - c.half < lastLabel[c.r] + 3) continue;
      lastLabel[c.r] = c.x + c.half;
      labels.push({ text: c.text, x: c.x, y: c.y, color: c.color });
    }
    for (const l of labels) label(ctx, l.text, l.x, l.y, { ...GESTURE, color: l.color });
    // the pitch contour
    if (f0s.length) {
      const fmin = Math.min(...f0s.map((q) => q.f)) * 0.92, fmax = Math.max(...f0s.map((q) => q.f)) * 1.08;
      const yb = top + rowH * (ROWS.length + 1) - 4, ya = top + rowH * ROWS.length + 6;
      const pts: Pt[] = f0s.map((q) => [X(q.t), yb - ((q.f - fmin) / Math.max(1, fmax - fmin)) * (yb - ya)]);
      beamPts(ctx, pts, V.amber, 1.3);
      const lastP = pts[pts.length - 1];
      label(ctx, hz, lastP[0] + 6, lastP[1] + 3, HZ);
    }
    // segments along the bottom
    let lastRight = left - 10;
    for (const s of plan.segments) {
      const x = X((s.t0 + s.t1) / 2);
      if (x < lastRight + 4) continue;
      const half = labelWidth(ctx, s.ipa, PHONE) / 2;
      if (x - half < lastRight + 4 || x + half > w - 4) continue;
      lastRight = x + half;
      const on = now >= s.t0 && now < s.t1;
      seg(ctx, X(s.t0), bottom + 2, X(s.t0), bottom + 6, V.blueDim, 1);
      label(ctx, s.ipa, x, h - 8, { ...PHONE, color: on ? V.white : TEXT.primary });
    }
    // playhead
    if (now >= T0 && now <= T1) {
      const x = X(now);
      seg(ctx, x, top - 4, x, bottom, V.white, 1.2, { hot: true });
      const tri = new Path2D();
      tri.moveTo(x - 5, top - 10);
      tri.lineTo(x + 5, top - 10);
      tri.lineTo(x, top - 3);
      tri.closePath();
      beam(ctx, tri, V.white, 1.1);
      const time = `${Math.max(0, now).toFixed(2)} S`;
      const flip = x + 8 + labelWidth(ctx, time, CLOCK) > w - 4;
      label(ctx, time, x + (flip ? -8 : 8), top - 4, { ...CLOCK, align: flip ? "right" : "left" });
    }
  });
  return <canvas ref={ref} className="score-canvas" aria-label="Gestural score of the current utterance: which articulator moves, when, and how they overlap" role="img" />;
}
