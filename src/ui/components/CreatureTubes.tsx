import { usePhosphor } from "../usePhosphor.ts";
import { useStore } from "../store.ts";
import type { CreatureDef } from "../../wasm/types.ts";
import { liveTelemetry, previewTelemetry } from "../creatureLive.ts";
import { TEXT, V, heat, pressureLevel } from "../colors.ts";
import { beam, beamPts, dot, label, LABEL_MIN, type Pt } from "../render/vector.ts";

const a2d = (A: number) => 2 * Math.sqrt(Math.max(0, A) / Math.PI);

/** Each airway tube unrolled into a lane: one ring per section (shared diameter scale), lit by sound pressure. */
export function CreatureTubes({ def }: { def: CreatureDef }) {
  const ref = usePhosphor(({ ctx, w, h }) => {
    const live = liveTelemetry(def.id);
    const tele = live ?? previewTelemetry(def, useStore.getState().cparams[def.id]);
    const lanes = def.visual.tubes.filter((t) => tele.tubes[t.tube]);
    if (!lanes.length) return;
    let dMax = 0.01;
    for (const l of lanes) for (const a of tele.tubes[l.tube].areas) dMax = Math.max(dMax, a2d(a));
    const labelW = 120;
    const laneH = (h - 6) / lanes.length;
    lanes.forEach((l, li) => {
      const data = tele.tubes[l.tube];
      const y = 3 + laneH * (li + 0.5);
      label(ctx, (l.label ?? l.tube).toUpperCase(), 14, y + 3, { size: LABEL_MIN, color: TEXT.secondary, ls: 0.16 });
      const n = data.areas.length;
      const x0 = labelW, x1 = w - 14;
      const dx = (x1 - x0) / n;
      const r = (k: number) => Math.max(0.8, (a2d(data.areas[k]) / dMax) * (laneH - 6) * 0.5);
      const topL: Pt[] = [], botL: Pt[] = [];
      for (let k = 0; k < n; k++) {
        const x = x0 + (k + 0.5) * dx;
        topL.push([x, y - r(k)]);
        botL.push([x, y + r(k)]);
        const lv = live ? Math.pow(pressureLevel(data.rms[k] * 0.6), 0.85) : 0;
        const p = new Path2D();
        p.ellipse(x, y, Math.max(1, r(k) * 0.28), r(k), 0, 0, Math.PI * 2);
        beam(ctx, p, live ? heat(lv) : V.blueDim, 1, { alpha: live ? 0.35 + 0.65 * lv : 0.6 });
      }
      beamPts(ctx, topL, V.blue, 1.1);
      beamPts(ctx, botL, V.blue, 1.1);
    });
  });
  return <canvas ref={ref} className="instrument-canvas" aria-label="Airway tubes unrolled, lit by sound pressure" role="img" />;
}

/** The whale has no airway tubes. Unfold the two legs of the click, nose tip to the right. */
export function WhaleNose({ def }: { def: CreatureDef }) {
  const ref = usePhosphor(({ ctx, w, h }) => {
    const { source, params } = liveTelemetry(def.id) ?? previewTelemetry(def, useStore.getState().cparams[def.id]);
    const { lips, junk } = source;
    const top = h * 0.42, bottom = h * 0.82, mid = (top + bottom) / 2;
    const front = w - 38, back = 24, cx = w / 2;

    // The frontal air sac turns the pulse around. A fraction returns to the distal sac.
    const sacs = new Path2D();
    sacs.moveTo(back + 10, top - 10);
    sacs.quadraticCurveTo(back - 12, mid, back + 10, bottom + 6);
    sacs.moveTo(front + 3, top - 11);
    sacs.quadraticCurveTo(front + 16, top, front + 3, top + 11);
    beam(ctx, sacs, V.blue, 2, { hot: true });
    const leg = (path: Pt[], y: number, dir: number, level: number) => {
      const color = heat(0.45 + 0.55 * level);
      beamPts(ctx, path, color, 1.2 + level, { hot: level > 0.2 });
      beamPts(ctx, [[cx - 6 * dir, y - 4], [cx, y], [cx - 6 * dir, y + 4]], color, 1.6);
    };
    leg([[front, top], [back + 32, top], [back, mid]], top, -1, lips);
    leg([[back, mid], [back + 32, bottom], [w - 12, bottom]], bottom, 1, junk);
    beamPts(ctx, [[front - 12, bottom], [front + 7, mid], [front + 7, top + 5]], heat(0.35 + 0.55 * junk), 1, { dash: [3, 5], alpha: params.reflectivity });
    dot(ctx, front, top, 2.5 + lips * 4, V.green);
    label(ctx, "FRONTAL SAC", 14, 15, { color: TEXT.label });
    label(ctx, "DISTAL SAC", w - 14, 15, { color: TEXT.label, align: "right" });
    label(ctx, "SPERMACETI", cx, top - 7, { color: TEXT.secondary, align: "center" });
    label(ctx, "JUNK", cx, bottom - 7, { color: TEXT.secondary, align: "center" });
  });
  return <canvas ref={ref} className="instrument-canvas" aria-label="A click travels back through the spermaceti organ, reflects at the frontal air sac, then travels forward through the junk. The distal sac reflects part of it again." role="img" />;
}
