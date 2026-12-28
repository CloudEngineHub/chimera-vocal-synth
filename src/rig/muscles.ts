/**
 * The muscle chart: the body drawn as an anatomy chart's écorché (rig.html; docs/rig.md). Red
 * muscle bellies with their fibres showing, white glossy tendons and aponeuroses, dark grooves
 * between them, over a dark layer of deeper muscle, with the head's eyes, nose, lips and vocal
 * tract kept. For videos: the major muscles are where they belong, but it isn't anatomy to rely on.
 *
 * Built once, on the rig in its neutral pose (body cm: x forward, y up, z out of the right side):
 * each muscle (muscleLayout.ts) is a quad grid, u along its fibres from origin to insertion and v
 * across, laid out in one of two charts and cast onto the skin of its own part of the body (rays
 * out from the limb's bones, or from the trunk's and head's middle line; an arm hanging by the
 * trunk doesn't catch the trunk's rays). Each grid point keeps the skin triangle it landed on (its
 * three vertices and barycentric weights) and a height over the skin: the belly raised, its edges
 * tucked under so neighbours show a groove, tendons thin and flat.
 *
 * Posed, the points follow the skin itself: the rig skinned, the face's jaw, cheeks and lips on
 * top (`RigHead.face`), each point on its triangle's Phong-tessellated surface (so the low-poly
 * skin's facets don't show) and lifted along the interpolated normal. The skin is drawn too,
 * pushed in under the muscles, as dark deep muscle: a gap between named muscles reads as deeper
 * muscle, never as a hole.
 *
 * Use (after `await initChimera()`, as the head):
 *   const head = wearHead(rig, model);                    // no RigView: the skin isn't drawn as a grid
 *   const muscles = new Muscles(rig, head);               // leaves the rig in its neutral pose
 *   const view = new MuscleView(muscles);                 // draws the head as the chart has it
 *   scene.add(view.group, head.mount);                    // under the same parent
 *   // every frame: rig.pose(p) if it moves; view.update(camera, artic, tele, dt, height) (it updates the head);
 *   //              then view.pose() if the rig moved or `view.faceMoved`
 * Render with `renderer.outputColorSpace = THREE.LinearSRGBColorSpace`, as the head; no bloom.
 */
import * as THREE from "three";
import { vertexNormals, type Rig } from "./rig.ts";
import type { RigHead } from "./head.ts";
import { neutral } from "./pose.ts";
import type { HumanArtic } from "../wasm/types.ts";
import type { TelemetryMessage } from "../worklet/protocol.ts";
import { REST_ARTIC } from "../ui/render/anatomy3d.ts";
import { bodyPoint } from "../ui/render/profile.ts";
import { muscleLayout, type Patch } from "./muscleLayout.ts";

type V3 = THREE.Vector3;
const v = (x = 0, y = 0, z = 0) => new THREE.Vector3(x, y, z);
const RAD = Math.PI / 180;
const clamp = THREE.MathUtils.clamp;
const smooth = (e0: number, e1: number, x: number) => THREE.MathUtils.smoothstep(x, e0, e1);

/** the parts of the body's skin a muscle can be cast onto */
export type Region = "trunk" | "head" | "arm.R" | "arm.L" | "leg.R" | "leg.L";
export type Side = 1 | -1;
/** a ray out to the skin, from inside */
export interface Ray {
  o: V3;
  d: V3;
}
/** a way of laying muscles out: chart coordinates (a, b) to a ray; `sa`, `sb`: about how many cm one unit of each is (for spacing) */
export interface Chart {
  ray(a: number, b: number): Ray;
  sa: number;
  sb: number;
}

/** how far a muscle's edges are tucked under the skin (cm), so neighbours show a groove */
export const EDGE = -0.3;
/** how far under the skin the deep layer is drawn (cm) */
export const DEEP = 0.4;
/** how far the Phong surface leans from the flat triangle towards its curved one (0 flat, 1 full) */
const PHONG = 0.75;
/** the eye's centre in the head's own coordinates, and where it is on the male voice's head at neutral (body cm): the head's charts were laid out there */
const EYE: [number, number, number] = [6.15, 15.35, 3.15];
const LAID_OUT_EYE = new THREE.Vector3(12.2705, 83.5605, 0);

/** the muscle grid points' bindings and their places now */
export class Muscles {
  /** the patches, with where each one's points are in the flat arrays */
  readonly patches: (Patch & { at: number; nu: number; nv: number; flip: boolean })[] = [];
  /** each point's skin triangle (vertex ids), barycentric weights and height over the skin (cm) */
  tri = new Uint32Array(0);
  bary = new Float32Array(0);
  height = new Float32Array(0);
  /** each point's across (cm from the patch's middle line) and along (cm from its origin) at neutral; tendon, bone, edge distance (cm), seed */
  fib = new Float32Array(0);
  kind = new Float32Array(0);
  /** posed: each point and its surface normal (the grid's own: its bellies' shape) */
  P = new Float32Array(0);
  N = new Float32Array(0);
  /** the skin posed now (the face's motion on top), and its vertex normals */
  readonly skinned: Float32Array;
  readonly normals: Float32Array;
  /** how many points */
  n = 0;
  /** seconds the build took */
  readonly buildTime: number;

  private readonly tris: Uint32Array;
  /** each triangle's bounding sphere, for quick rejects */
  private readonly sphere: Float32Array;
  private readonly byRegion = new Map<Region, number[]>();

  /** the chart for this rig and the head it wears (it poses the rig neutral and places the head there to build it) */
  constructor(readonly rig: Rig, readonly head: RigHead) {
    const t0 = performance.now();
    rig.pose(neutral());
    head.update(new THREE.PerspectiveCamera(), REST_ARTIC, null, 0);
    this.skinned = new Float32Array(3 * rig.n);
    this.normals = new Float32Array(3 * rig.n);
    rig.skin(this.skinned);
    head.face(this.skinned, this.skinned);
    vertexNormals(rig, this.skinned, this.normals);
    // the skin's triangles, each in its region
    this.tris = new Uint32Array(6 * rig.nq);
    for (let f = 0; f < rig.nq; f++) {
      const q = rig.quads.subarray(4 * f, 4 * f + 4);
      this.tris.set([q[0], q[1], q[2], q[0], q[2], q[3]], 6 * f);
    }
    const nt = 2 * rig.nq;
    this.sphere = new Float32Array(4 * nt);
    const group = rig.bones.map((b) => {
      const m = /^(upperarm|forearm|hand|shoulderHelper|elbowHelper).*\.([RL])$/.exec(b.name) ?? /^(thigh|shin|foot|toes|kneeHelper|hipHelper|hipFront).*\.([RL])$/.exec(b.name);
      if (!m) return "trunk";
      return ((/^(thigh|shin|foot|toes|knee|hip)/.test(m[1]) ? "leg." : "arm.") + m[2]) as Region;
    });
    const S = this.skinned;
    for (let t = 0; t < nt; t++) {
      const a = this.tris[3 * t], b = this.tris[3 * t + 1], c = this.tris[3 * t + 2];
      let region: Region;
      if (a >= rig.bodyVertices || b >= rig.bodyVertices || c >= rig.bodyVertices) region = "head";
      else {
        const w = new Map<Region, number>();
        for (const i of [a, b, c]) for (let j = 0; j < rig.INF; j++) w.set(group[rig.skinIndex[rig.INF * i + j]], (w.get(group[rig.skinIndex[rig.INF * i + j]]) ?? 0) + rig.skinWeight[rig.INF * i + j]);
        region = [...w].reduce((x, y) => (y[1] > x[1] ? y : x))[0];
      }
      if (!this.byRegion.has(region)) this.byRegion.set(region, []);
      this.byRegion.get(region)!.push(t);
      const cx = (S[3 * a] + S[3 * b] + S[3 * c]) / 3, cy = (S[3 * a + 1] + S[3 * b + 1] + S[3 * c + 1]) / 3, cz = (S[3 * a + 2] + S[3 * b + 2] + S[3 * c + 2]) / 3;
      let r = 0;
      for (const i of [a, b, c]) r = Math.max(r, Math.hypot(S[3 * i] - cx, S[3 * i + 1] - cy, S[3 * i + 2] - cz));
      this.sphere.set([cx, cy, cz, r], 4 * t);
    }
    this.build();
    this.P = new Float32Array(3 * this.n);
    this.N = new Float32Array(3 * this.n);
    this.pose();
    this.buildTime = (performance.now() - t0) / 1000;
  }

  // ------------------------------------------------------------------ casting onto the skin
  private readonly e1 = v();
  private readonly e2 = v();
  private readonly pv = v();
  private readonly tv = v();
  private readonly qv = v();
  /** the first skin triangle of these regions a ray out from `o` along unit `d` crosses within `far`: the triangle and its barycentric weights */
  hit(o: V3, d: V3, regions: readonly Region[], far = 40): { t: number; w: [number, number, number]; dist: number } | null {
    const S = this.skinned, T = this.tris, SP = this.sphere;
    let best = far, bt = -1, bu = 0, bv = 0;
    for (const region of regions) {
      for (const t of this.byRegion.get(region) ?? []) {
        // the sphere against the ray's line, ahead of it
        const cx = SP[4 * t] - o.x, cy = SP[4 * t + 1] - o.y, cz = SP[4 * t + 2] - o.z, r = SP[4 * t + 3];
        const along = cx * d.x + cy * d.y + cz * d.z;
        if (along < -r || along - r > best) continue;
        if (cx * cx + cy * cy + cz * cz - along * along > r * r) continue;
        // Möller–Trumbore, both sides
        const a = 3 * T[3 * t], b = 3 * T[3 * t + 1], c = 3 * T[3 * t + 2];
        this.e1.set(S[b] - S[a], S[b + 1] - S[a + 1], S[b + 2] - S[a + 2]);
        this.e2.set(S[c] - S[a], S[c + 1] - S[a + 1], S[c + 2] - S[a + 2]);
        this.pv.crossVectors(d, this.e2);
        const det = this.e1.dot(this.pv);
        if (Math.abs(det) < 1e-9) continue;
        const inv = 1 / det;
        this.tv.set(o.x - S[a], o.y - S[a + 1], o.z - S[a + 2]);
        const u = this.tv.dot(this.pv) * inv;
        if (u < -1e-6 || u > 1 + 1e-6) continue;
        this.qv.crossVectors(this.tv, this.e1);
        const w = d.dot(this.qv) * inv;
        if (w < -1e-6 || u + w > 1 + 1e-6) continue;
        const dist = this.e2.dot(this.qv) * inv;
        if (dist <= 0 || dist >= best) continue;
        best = dist;
        bt = t;
        bu = u;
        bv = w;
      }
    }
    if (bt < 0) return null;
    return { t: bt, w: [1 - bu - bv, bu, bv], dist: best };
  }

  /** the nearest point of these regions' skin to `p`: its triangle and weights (for a ray that missed) */
  private nearest(p: V3, regions: readonly Region[]): { t: number; w: [number, number, number] } {
    const S = this.skinned, T = this.tris, tri = new THREE.Triangle(), q = v(), bc = v();
    let best = Infinity, bt = 0;
    const w: [number, number, number] = [1, 0, 0];
    for (const region of regions) {
      for (const t of this.byRegion.get(region) ?? []) {
        const [a, b, c] = [T[3 * t], T[3 * t + 1], T[3 * t + 2]];
        tri.set(v(S[3 * a], S[3 * a + 1], S[3 * a + 2]), v(S[3 * b], S[3 * b + 1], S[3 * b + 2]), v(S[3 * c], S[3 * c + 1], S[3 * c + 2]));
        tri.closestPointToPoint(p, q);
        const d = q.distanceToSquared(p);
        if (d < best) {
          best = d;
          bt = t;
          tri.getBarycoord(q, bc);
          w[0] = bc.x;
          w[1] = bc.y;
          w[2] = bc.z;
        }
      }
    }
    return { t: bt, w: [...w] };
  }

  // ------------------------------------------------------------------ the charts
  /** a skin point, posed now */
  private at(t: number, w: readonly number[]): V3 {
    const S = this.skinned, T = this.tris, out = v();
    for (let k = 0; k < 3; k++) {
      const i = 3 * T[3 * t + k];
      out.x += w[k] * S[i];
      out.y += w[k] * S[i + 1];
      out.z += w[k] * S[i + 2];
    }
    return out;
  }

  /** the trunk's, neck's and head's middle (x) at each height, every half cm from y0 */
  private middle(): { x: (y: number) => number; top: number } {
    const y0 = -12, ys: number[] = [], xs: number[] = [];
    let top = 0;
    for (let y = y0; y < 100; y += 0.5) {
      const f = this.hit(v(100, y, 0), v(-1, 0, 0), ["trunk", "head"], 200), b = this.hit(v(-100, y, 0), v(1, 0, 0), ["trunk", "head"], 200);
      if (!f || !b) continue;
      ys.push(y);
      xs.push((100 - f.dist + (-100 + b.dist)) / 2);
      top = y;
    }
    // smoothed (the nose and the chin would kink it)
    const sm = xs.map((_, i) => {
      let s = 0, n = 0;
      for (let j = Math.max(0, i - 6); j <= Math.min(xs.length - 1, i + 6); j++) (s += xs[j]), n++;
      return s / n;
    });
    return {
      x: (y) => {
        if (y <= ys[0]) return sm[0];
        if (y >= ys[ys.length - 1]) return sm[sm.length - 1];
        let i = 0;
        while (ys[i + 1] < y) i++;
        return sm[i] + ((sm[i + 1] - sm[i]) * (y - ys[i])) / (ys[i + 1] - ys[i]);
      },
      top,
    };
  }

  /** what the layout lays muscles out with */
  charts() {
    const rig = this.rig, head = this.head;
    const mid = this.middle();
    const J = (name: string) => rig.P[rig.bone(name)].clone();
    const hipZ = J("thigh.R").z;
    /** the axial chart: height y (cm) and angle theta round the body's middle (0 front, 90 out to its side, 180 behind); above `capY` it
     *  runs on over the crown (y as arc length). The hip's: low down its middle moves out towards the side's hip joint. */
    const capY = mid.top - 7;
    const axial = (side: Side, hip = false): Chart => ({
      sa: 1,
      sb: 0.2,
      ray: (y, theta, tilt = 0) => {
        const yy = Math.min(y, capY);
        const toHip = hip ? 1 - smooth(1, 17, yy) : 0;
        const o = v(mid.x(yy) + toHip * (J("thigh.R").x - mid.x(yy)) * 0.5, yy, side * hipZ * 0.75 * toHip);
        const up = (y > capY ? (y - capY) / 8 : 0) + tilt * RAD;
        const lift = Math.min(Math.PI / 2, up);
        const h = Math.cos(lift);
        const d = v(Math.cos(theta * RAD) * h, Math.sin(lift), side * Math.sin(theta * RAD) * h).normalize();
        return { o, d };
      },
    });
    /** a limb's chart: s along its segments (0 the shoulder or hip, 1 the elbow or knee, 2 the wrist or ankle, 3 the knuckles or the toes'
     *  joint), phi round it (0 front, as the palm or the top of the foot below the wrist or ankle; 90 its inside, 180 behind, −90 outside).
     *  Above the shoulder (s < 0) it runs on over the shoulder's cap; above the hip, straight on up. */
    const limb = (kind: "arm" | "leg", side: Side): Chart => {
      const s = side > 0 ? ".R" : ".L";
      const X = v(1, 0, 0), Y = v(0, 1, 0);
      const onBone = (name: string, rest: number[]) => {
        const i = rig.bone(name);
        return v(...(rest as [number, number, number])).sub(rig.H[i]).applyQuaternion(rig.S[i]).add(rig.P[i]);
      };
      let joints: V3[], antOf: (seg: number, t: number, axis: V3) => V3;
      if (kind === "arm") {
        const hand = (n: string) => onBone("hand" + s, rig.header.points[n + s]);
        const W = J("hand" + s), M = hand("finger3-1"), Mt = hand("finger3-4");
        joints = [J("upperarm" + s), J("forearm" + s), W, M, M.clone().lerp(Mt, 0.5)];
        const d1 = M.clone().sub(W).normalize(), d2 = Mt.clone().sub(M);
        const palm = d2.sub(d1.clone().multiplyScalar(d2.dot(d1))).normalize();
        antOf = (seg, t, axis) => {
          const a0 = X.clone().sub(axis.clone().multiplyScalar(X.dot(axis))).normalize();
          const a1 = palm.clone().sub(axis.clone().multiplyScalar(palm.dot(axis))).normalize();
          if (seg === 0) return a0;
          if (seg >= 2) return a1;
          const q = new THREE.Quaternion().setFromUnitVectors(a0, a1);
          return a0.applyQuaternion(new THREE.Quaternion().slerp(q, t)).normalize();
        };
      } else {
        const i = rig.bone("toes" + s);
        joints = [J("thigh" + s), J("shin" + s), J("foot" + s), J("toes" + s), onBone("toes" + s, rig.bones[i].tail)];
        antOf = (seg, _t, axis) => {
          const r = seg <= 1 ? X : Y;
          return r.clone().sub(axis.clone().multiplyScalar(r.dot(axis))).normalize();
        };
      }
      const L0 = joints[1].distanceTo(joints[0]);
      return {
        sa: L0,
        sb: kind === "arm" ? 0.07 : 0.1,
        ray: (sp, phi) => {
          const seg = clamp(Math.floor(sp), 0, joints.length - 2), t = sp - seg;
          const A = joints[seg], B = joints[seg + 1], axis = B.clone().sub(A).normalize();
          const ant = antOf(seg, clamp(t, 0, 1), axis), med = axis.clone().cross(ant).multiplyScalar(-side);
          const o = A.clone().lerp(B, kind === "leg" && seg === 0 ? Math.min(t, 1) : clamp(t, 0, 1));
          const d = ant.multiplyScalar(Math.cos(phi * RAD)).add(med.multiplyScalar(Math.sin(phi * RAD))).normalize();
          if (sp < 0 && kind === "arm") {
            // over the cap: turned up the limb's axis by the arc length above the joint, on a 5 cm ball
            const lift = Math.min(Math.PI / 2, (-sp * L0) / 5);
            d.multiplyScalar(Math.cos(lift)).addScaledVector(axis, -Math.sin(lift)).normalize();
          }
          return { o, d };
        },
      };
    };
    // the head's own points, to body cm (neutral)
    const M = head.mount.matrix.clone(), k = head.model.tract.scale, B = bodyPoint(head.model);
    const headPoint = (X: number, Yt: number, Z: number) => {
      const b = B(X, Yt);
      return v(b.x, b.y, Z * k).applyMatrix4(M);
    };
    // The head's charts were laid out on the male voice's head. The other voices' heads are as big
    // in body cm but sit lower on the neck (the female's 1.6 cm, the child's 2.6) and a little
    // further back, so those charts move with the head: by where its eye is against the male's.
    const shift = headPoint(...EYE).sub(LAID_OUT_EYE).setZ(0);
    /** a point of the head (its own coordinates) in its charts' frame: as if on the male head */
    const hp = (X: number, Yt: number, Z: number) => headPoint(X, Yt, Z).sub(shift);
    /** the crown's chart: angles from straight up, a forward (negative: back) and b out to the side, from the head's middle */
    const headO = v(mid.x(capY), capY - 3, 0);
    const crown = (side: Side): Chart => ({
      sa: 0.14,
      sb: 0.14,
      ray: (a, b) => ({ o: headO.clone(), d: v(Math.sin(a * RAD) * Math.cos(b * RAD), Math.cos(a * RAD) * Math.cos(b * RAD), side * Math.sin(b * RAD)).normalize() }),
    });
    /** the face's chart: z cm out from the middle line, at height y: rays straight forward from inside the head */
    const face = (side: Side): Chart => ({
      sa: 1,
      sb: 1,
      ray: (z, y) => {
        const yy = y + shift.y;
        return { o: v(mid.x(Math.min(yy, capY)) - 3, yy, side * z), d: v(1, 0, 0) };
      },
    });
    /** the head's and neck's side: x (forward) and y, rays straight out to the side from the middle */
    const flank = (side: Side): Chart => ({
      sa: 1,
      sb: 1,
      ray: (x, y) => ({ o: v(x + shift.x, y + shift.y, 0), d: v(0, 0, side) }),
    });
    /** where a chart's ray lands on these regions' skin (or null) */
    const land = (chart: Chart, a: number, b: number, regions: readonly Region[]) => {
      const { o, d } = chart.ray(a, b), h = this.hit(o, d, regions);
      return h ? o.addScaledVector(d, h.dist) : null;
    };
    /** a point's place in the crown's chart */
    const crownOf = (p: V3, side: Side): [number, number] => {
      const d = p.clone().sub(headO).normalize();
      const b = Math.asin(clamp(side * d.z, -1, 1)) / RAD;
      return [Math.atan2(d.x, d.y) / RAD, b];
    };
    /** the axial chart's angle at height y whose ray lands `z` cm out from the middle line, on the front (or the back) */
    const across = (back: boolean, y: number, z: number, regions: readonly Region[]) => {
      const ch = axial(1);
      // the hit's z grows with theta on the front and shrinks with it on the back
      let lo = back ? 90 : -30, hi = back ? 210 : 90;
      for (let i = 0; i < 22; i++) {
        const m = (lo + hi) / 2, { o, d } = ch.ray(y, m), h = this.hit(o, d, regions);
        const zh = h ? o.z + d.z * h.dist : 1e3;
        if (zh > z !== back) hi = m;
        else lo = m;
      }
      return (lo + hi) / 2;
    };
    const front = (y: number, z: number, regions: readonly Region[] = ["trunk", "head"]) => across(false, y, z, regions);
    const back = (y: number, z: number, regions: readonly Region[] = ["trunk", "head"]) => across(true, y, z, regions);
    return { axial, hip: (side: Side) => axial(side, true), crown, face, flank, land, crownOf, arm: (side: Side) => limb("arm", side), leg: (side: Side) => limb("leg", side), hp, front, back };
  }

  // ------------------------------------------------------------------ building
  private build(): void {
    const specs = muscleLayout(this.charts());
    const tri: number[] = [], bary: number[] = [], height: number[] = [], fib: number[] = [], kind: number[] = [];
    let seed = 0;
    const size = new Map<string, [number, number]>();
    for (const spec of specs) {
      seed = [...size.keys()].indexOf(spec.name.replace(/\.[RL]$/, "")) + 1 || size.size + 1;
      const chart = spec.chart, regions = spec.regions;
      // its cross lines, each resampled evenly (by the chart's rough cm) to M points across
      const M = 41;
      const lines = spec.lines.map((line) => resample(line, M, chart.sa, chart.sb));
      const chartAt = (u: number, vv: number): [number, number] => {
        const n = lines.length, f = clamp(u, 0, 1) * (n - 1), i = Math.min(n - 2, Math.floor(f)), t = f - i;
        const j = clamp(vv, 0, 1) * (M - 1), j0 = Math.min(M - 2, Math.floor(j)), s = j - j0;
        const P = (li: number) => {
          const L = lines[clamp(li, 0, n - 1)];
          return [L[j0][0] * (1 - s) + L[j0 + 1][0] * s, L[j0][1] * (1 - s) + L[j0 + 1][1] * s];
        };
        const p0 = P(i - 1), p1 = P(i), p2 = P(i + 1), p3 = P(i + 2);
        // Catmull-Rom across the lines (straight between two)
        const cr = (a: number, b: number, c: number, d: number) => 0.5 * (2 * b + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (-a + 3 * b - 3 * c + d) * t * t * t);
        return n === 2 ? [p1[0] + (p2[0] - p1[0]) * t, p1[1] + (p2[1] - p1[1]) * t] : [cr(p0[0], p1[0], p2[0], p3[0]), cr(p0[1], p1[1], p2[1], p3[1])];
      };
      const cast = (u: number, vv: number) => {
        const [a, b] = chartAt(u, vv);
        const { o, d } = chart.ray(a, b);
        const h = this.hit(o, d, regions);
        return h ? { ...h, p: this.at(h.t, h.w) } : null;
      };
      // its size on the skin, for its grid's spacing
      let Lu = 0, Lv = 0;
      const C = 6;
      const coarse: (V3 | null)[][] = [];
      for (let i = 0; i <= C; i++) coarse.push(Array.from({ length: C + 1 }, (_, j) => cast(i / C, j / C)?.p ?? null));
      for (let i = 0; i <= C; i++) {
        let lu = 0, lv = 0;
        for (let j = 1; j <= C; j++) {
          const a = coarse[j - 1][i], b = coarse[j][i];
          if (a && b) lu += a.distanceTo(b);
          const c = coarse[i][j - 1], d = coarse[i][j];
          if (c && d) lv += c.distanceTo(d);
        }
        Lu = Math.max(Lu, lu);
        Lv = Math.max(Lv, lv);
      }
      // (the left side takes the right's grid, so the two mirror each other point for point)
      const twin = size.get(spec.name.replace(/\.[RL]$/, ""));
      const nu = twin?.[0] ?? clamp(Math.ceil(Lu / (spec.du ?? 1.0)), 3, 160), nv = twin?.[1] ?? clamp(Math.ceil(Lv / (spec.dv ?? 0.7)), 2, 120);
      size.set(spec.name.replace(/\.[RL]$/, ""), [nu, nv]);
      const at = this.n, pts: (V3 | null)[] = [], hits: ({ t: number; w: number[] } | null)[] = [];
      for (let i = 0; i <= nu; i++) {
        for (let j = 0; j <= nv; j++) {
          const h = cast(i / nu, j / nv);
          hits.push(h);
          pts.push(h ? h.p : null);
        }
      }
      // a ray that missed (a gap in the skin, the lips' cut): the nearest skin to where its neighbours say it is
      const W = nv + 1;
      for (let pass = 0; pass < 60 && pts.some((p) => !p); pass++) {
        for (let q = 0; q < pts.length; q++) {
          if (pts[q]) continue;
          const i = Math.floor(q / W), j = q % W, near: V3[] = [];
          for (const [di, dj] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
            const ii = i + di, jj = j + dj;
            if (ii >= 0 && ii <= nu && jj >= 0 && jj <= nv && pts[ii * W + jj]) near.push(pts[ii * W + jj]!);
          }
          if (!near.length) continue;
          const guess = near.reduce((s, p) => s.add(p), v()).divideScalar(near.length);
          const h = this.nearest(guess, regions);
          hits[q] = h;
          pts[q] = this.at(h.t, h.w);
        }
      }
      if (pts.some((p) => !p)) {
        console.warn(`[muscles] ${spec.name}: missed the skin`);
        continue;
      }
      const p3 = pts as V3[];
      // across and along, in cm on the skin
      const across = new Float32Array(pts.length), along = new Float32Array(pts.length), widthAt = new Float32Array(nu + 1), lenAt = new Float32Array(nv + 1);
      for (let i = 0; i <= nu; i++) {
        for (let j = 1; j <= nv; j++) across[i * W + j] = across[i * W + j - 1] + p3[i * W + j].distanceTo(p3[i * W + j - 1]);
        widthAt[i] = across[i * W + nv];
      }
      for (let j = 0; j <= nv; j++) {
        for (let i = 1; i <= nu; i++) along[i * W + j] = along[(i - 1) * W + j] + p3[i * W + j].distanceTo(p3[(i - 1) * W + j]);
        lenAt[j] = along[nu * W + j];
      }
      // the fibres are the lines of the same v (they converge where the muscle narrows): across them, in cm at its mean width
      const meanW = widthAt.reduce((t, w) => t + w, 0) / (nu + 1);
      // its outward side: the grid's normal against the skin's at its middle
      const mi = Math.floor(nu / 2), mj = Math.floor(nv / 2);
      const du = p3[Math.min(nu, mi + 1) * W + mj].clone().sub(p3[Math.max(0, mi - 1) * W + mj]);
      const dv = p3[mi * W + Math.min(nv, mj + 1)].clone().sub(p3[mi * W + Math.max(0, mj - 1)]);
      const hm = hits[mi * W + mj]!, sn = v();
      for (let k = 0; k < 3; k++) {
        const i = 3 * this.tris[3 * hm.t + k];
        sn.add(v(this.normals[i], this.normals[i + 1], this.normals[i + 2]).multiplyScalar(hm.w[k]));
      }
      const flip = du.cross(dv).dot(sn) < 0;
      for (let i = 0; i <= nu; i++) {
        for (let j = 0; j <= nv; j++) {
          const q = i * W + j, h = hits[q]!, u = i / nu, vv = j / nv;
          tri.push(this.tris[3 * h.t], this.tris[3 * h.t + 1], this.tris[3 * h.t + 2]);
          bary.push(...h.w);
          const L = lenAt[j] || 1, Wd = widthAt[i] || 1;
          const a = along[q], c = across[q];
          const tend = spec.kind === "tendon" ? 1 : spec.kind === "bone" ? 0 : clamp(spec.tendon?.(u, vv, a, L, c, Wd) ?? 0, 0, 1);
          const bone = spec.kind === "bone" ? 1 : 0;
          // the belly: round across, tucked under at its edges; tapering to its tendons, flat
          const fromEdge = Math.min(c, Wd - c);
          const roundV = Math.sqrt(Math.max(0, Math.sin(Math.PI * clamp(c / Wd, 0, 1))));
          const endTaper = smooth(0, 1.2, Math.min(a, L - a));
          // (a narrow muscle is lower: a strap, not a tube)
          const hm = Math.min(spec.height ?? 0.5, 0.18 * Wd);
          const muscle = EDGE + (hm - EDGE) * roundV * (spec.tendon ? 1 : 0.4 + 0.6 * endTaper);
          const flat = (spec.kind === "bone" ? 0.12 : 0.06) + (spec.cord ?? 0) * roundV;
          const hgt = flat + (muscle - flat) * (1 - tend) * (1 - bone) + (spec.lift ?? 0);
          // flat sheets (tendons, aponeuroses, bone) tuck their edges a little too
          height.push(hgt + (tend > 0.5 || bone ? -0.12 * (1 - smooth(0, 0.35, fromEdge)) : 0));
          const ends = spec.tendon ? Wd : Math.min(a, L - a);
          fib.push((vv - 0.5) * meanW, a);
          kind.push(tend, bone, Math.min(fromEdge, ends), (seed * 0.618) % 1);
        }
      }
      this.patches.push({ ...spec, at, nu, nv, flip });
      this.n += pts.length;
    }
    this.tri = Uint32Array.from(tri);
    this.bary = Float32Array.from(bary);
    this.height = Float32Array.from(height);
    this.fib = Float32Array.from(fib);
    this.kind = Float32Array.from(kind);
  }

  // ------------------------------------------------------------------ posing
  /** the skin where the rig and the face are now (after rig.pose and head.update), and every muscle point on it */
  pose(): void {
    const rig = this.rig, S = this.skinned, NV = this.normals;
    rig.skin(S);
    this.head.face(S, S);
    vertexNormals(rig, S, NV);
    const P = this.P, T = this.tri, Wb = this.bary, H = this.height;
    for (let p = 0; p < this.n; p++) {
      const a = 3 * T[3 * p], b = 3 * T[3 * p + 1], c = 3 * T[3 * p + 2];
      const w0 = Wb[3 * p], w1 = Wb[3 * p + 1], w2 = Wb[3 * p + 2];
      // the flat point, then each corner's tangent plane's projection of it (Phong tessellation)
      const qx = w0 * S[a] + w1 * S[b] + w2 * S[c], qy = w0 * S[a + 1] + w1 * S[b + 1] + w2 * S[c + 1], qz = w0 * S[a + 2] + w1 * S[b + 2] + w2 * S[c + 2];
      const da = (qx - S[a]) * NV[a] + (qy - S[a + 1]) * NV[a + 1] + (qz - S[a + 2]) * NV[a + 2];
      const db = (qx - S[b]) * NV[b] + (qy - S[b + 1]) * NV[b + 1] + (qz - S[b + 2]) * NV[b + 2];
      const dc = (qx - S[c]) * NV[c] + (qy - S[c + 1]) * NV[c + 1] + (qz - S[c + 2]) * NV[c + 2];
      let nx = w0 * NV[a] + w1 * NV[b] + w2 * NV[c], ny = w0 * NV[a + 1] + w1 * NV[b + 1] + w2 * NV[c + 1], nz = w0 * NV[a + 2] + w1 * NV[b + 2] + w2 * NV[c + 2];
      const l = Math.sqrt(nx * nx + ny * ny + nz * nz) || 1;
      nx /= l;
      ny /= l;
      nz /= l;
      const h = H[p];
      // the skin's normal, kept where the grid's own is degenerate (below)
      this.N[3 * p] = nx;
      this.N[3 * p + 1] = ny;
      this.N[3 * p + 2] = nz;
      P[3 * p] = qx - PHONG * (w0 * da * NV[a] + w1 * db * NV[b] + w2 * dc * NV[c]) + h * nx;
      P[3 * p + 1] = qy - PHONG * (w0 * da * NV[a + 1] + w1 * db * NV[b + 1] + w2 * dc * NV[c + 1]) + h * ny;
      P[3 * p + 2] = qz - PHONG * (w0 * da * NV[a + 2] + w1 * db * NV[b + 2] + w2 * dc * NV[c + 2]) + h * nz;
    }
    // each point's normal: the grid's own, across its neighbours; the skin's where the grid has
    // none there (a ray that missed its region is filled in from the nearest skin, and a few such
    // points land together: the top of the adductor longus, at the groin)
    const N = this.N;
    for (const pt of this.patches) {
      const W = pt.nv + 1, sg = pt.flip ? -1 : 1;
      for (let i = 0; i <= pt.nu; i++) {
        const i0 = pt.at + Math.max(0, i - 1) * W, i1 = pt.at + Math.min(pt.nu, i + 1) * W;
        for (let j = 0; j <= pt.nv; j++) {
          const j0 = Math.max(0, j - 1), j1 = Math.min(pt.nv, j + 1);
          const ux = P[3 * (i1 + j)] - P[3 * (i0 + j)], uy = P[3 * (i1 + j) + 1] - P[3 * (i0 + j) + 1], uz = P[3 * (i1 + j) + 2] - P[3 * (i0 + j) + 2];
          const r = pt.at + i * W;
          const vx = P[3 * (r + j1)] - P[3 * (r + j0)], vy = P[3 * (r + j1) + 1] - P[3 * (r + j0) + 1], vz = P[3 * (r + j1) + 2] - P[3 * (r + j0) + 2];
          const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
          const l = Math.sqrt(nx * nx + ny * ny + nz * nz);
          if (!(l > 1e-6)) continue;
          const q = 3 * (r + j);
          N[q] = nx / (l * sg);
          N[q + 1] = ny / (l * sg);
          N[q + 2] = nz / (l * sg);
        }
      }
    }
  }
}

/** a polyline in chart space resampled to m points evenly (by the chart's rough cm) */
function resample(line: readonly (readonly number[])[], m: number, sa: number, sb: number): [number, number][] {
  if (line.length === 1) return Array.from({ length: m }, () => [line[0][0], line[0][1]]);
  const cum = [0];
  for (let i = 1; i < line.length; i++) cum.push(cum[i - 1] + Math.hypot((line[i][0] - line[i - 1][0]) * sa, (line[i][1] - line[i - 1][1]) * sb));
  const L = cum[cum.length - 1] || 1, out: [number, number][] = [];
  let k = 0;
  for (let j = 0; j < m; j++) {
    const s = (j / (m - 1)) * L;
    while (k < line.length - 2 && cum[k + 1] < s) k++;
    const t = clamp((s - cum[k]) / (cum[k + 1] - cum[k] || 1), 0, 1);
    out.push([line[k][0] + (line[k + 1][0] - line[k][0]) * t, line[k][1] + (line[k + 1][1] - line[k][1]) * t]);
  }
  return out;
}

// ------------------------------------------------------------------ drawing
const COMMON = /* glsl */ `
vec3 encode(vec3 c) {
  c = max(c, 0.0);
  return mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c));
}
float hash(float n) { return fract(sin(n) * 43758.5453); }
float noise(float x) { float i = floor(x), f = fract(x); f = f * f * (3.0 - 2.0 * f); return mix(hash(i), hash(i + 1.0), f); }
// lights fixed in the view (an orbiting camera keeps the chart lit): a key from the upper front-left,
// a soft fill from the right, a cool sky in the shadows, a little rim
const vec3 KEY = vec3(-0.45, 0.62, 0.64);
const vec3 FILL = vec3(0.75, -0.15, 0.64);
vec3 light(vec3 n, vec3 v, vec3 albedo, float gloss, float shine, float rimAmt) {
  vec3 k = normalize(KEY), f = normalize(FILL);
  float dk = max(dot(n, k), 0.0), df = max(dot(n, f), 0.0);
  vec3 col = albedo * (vec3(0.13, 0.14, 0.19) + 1.05 * dk * vec3(1.0, 0.97, 0.92) + 0.28 * df * vec3(0.85, 0.9, 1.0));
  vec3 h = normalize(k + v);
  float nh = max(dot(n, h), 0.0);
  col += shine * pow(nh, gloss) * vec3(1.0, 0.98, 0.95) * dk;
  col += 0.2 * shine * pow(max(dot(n, normalize(f + v)), 0.0), gloss * 0.5) * vec3(0.8, 0.85, 1.0);
  float rim = pow(1.0 - max(dot(n, v), 0.0), 3.0);
  col += rimAmt * rim * vec3(0.55, 0.6, 0.75);
  return col;
}`;

const VERT = /* glsl */ `
attribute vec2 fib;
attribute vec4 kind;
varying vec3 vN;
varying vec3 vV;
varying vec2 vFib;
varying vec4 vKind;
void main() {
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vN = normalMatrix * normal;
  vV = -mv.xyz;
  vFib = fib;
  vKind = kind;
  gl_Position = projectionMatrix * mv;
}`;

const FRAG = /* glsl */ `
uniform vec3 uMuscle;
uniform vec3 uTendon;
uniform vec3 uBone;
varying vec3 vN;
varying vec3 vV;
varying vec2 vFib;
varying vec4 vKind;
${COMMON}
void main() {
  vec3 n = normalize(vN), v = normalize(vV);
  float tendon = vKind.x, bone = vKind.y, edge = vKind.z, seed = vKind.w;
  // the fibres run along the muscle (lines of the same v): fine lines, in bundles of a few mm,
  // each bundle its own tone; faded where they'd be finer than a pixel
  float w = vFib.x + 0.025 * sin(vFib.y * 0.9 + seed * 40.0);
  float sp = mix(0.13, 0.07, tendon);
  float fw = fwidth(w);
  float fine = 1.0 - smoothstep(0.25 * sp, 0.6 * sp, fw);
  float stripe = 0.5 + 0.5 * cos(6.2832 * w / sp);
  stripe = smoothstep(0.15, 0.85, stripe);
  float bundle = noise(w / 0.4 + seed * 31.0) * 0.6 + noise(w / 1.3 + seed * 7.0) * 0.4;
  float coarse = 1.0 - smoothstep(0.1, 0.35, fw);
  // muscle: crimson, the fibres darker between, the bundles' tones, darker into the grooves
  vec3 m = uMuscle * mix(1.0, 0.55 + 0.45 * stripe, 0.75 * fine) * mix(1.0, 0.78 + 0.4 * bundle, coarse);
  float groove = smoothstep(0.0, 0.8, edge);
  m *= 0.3 + 0.7 * groove;
  // tendon: ivory, fine lines along it, a little shade at its edges
  vec3 t = uTendon * mix(1.0, 0.88 + 0.12 * stripe, fine) * (0.75 + 0.25 * smoothstep(0.0, 0.3, edge));
  vec3 albedo = mix(mix(m, t, tendon), uBone, bone);
  // wet: a small sharp highlight (broken up a little by the fibres), a faint broad sheen
  float gloss = mix(mix(70.0, 55.0, tendon), 6.0, bone);
  float shine = mix(mix(0.5, 0.45, tendon), 0.03, bone) * (0.3 + 0.7 * groove) * mix(1.0, 0.6 + 0.4 * stripe, fine * (1.0 - tendon));
  vec3 col = light(n, v, albedo, gloss, shine, mix(0.06, 0.1, tendon));
  gl_FragColor = vec4(encode(col), 1.0);
}`;

const DEEP_VERT = /* glsl */ `
attribute vec3 rest;
varying vec3 vN;
varying vec3 vV;
varying vec3 vRest;
void main() {
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vN = normalMatrix * normal;
  vV = -mv.xyz;
  vRest = rest;
  gl_Position = projectionMatrix * mv;
}`;

const DEEP_FRAG = /* glsl */ `
uniform vec3 uDeep;
varying vec3 vN;
varying vec3 vV;
varying vec3 vRest;
${COMMON}
void main() {
  vec3 n = normalize(vN), v = normalize(vV);
  // faint fibres, roughly down the body
  float w = (vRest.x + vRest.z) * 0.7 + 0.3 * sin(vRest.y * 0.35);
  float fw = fwidth(w);
  float stripe = 0.5 + 0.5 * cos(6.2832 * w / 0.3);
  vec3 albedo = uDeep * mix(1.0, 0.7 + 0.3 * stripe, 1.0 - smoothstep(0.06, 0.16, fw));
  gl_FragColor = vec4(encode(light(n, v, albedo, 20.0, 0.12, 0.05)), 1.0);
}`;

/** how the head is drawn over the chart (HeadDrawing's numbers; see anatomy3d.ts): the eyes, nose and lips, the vocal tract faint */
export const CHART_HEAD = {
  look: { inner: 0.45, bone: 0.2, outline: 0, shell: 0, skin: 0, features: 1.5 },
  parts: { brain: 0, skull: 0, spine: 0, ears: 0.6, pop: 1.6 },
};

/** The muscle chart drawn: the muscles, the deep layer under them, and the head drawn to go with them. */
export class MuscleView {
  readonly group = new THREE.Group();
  readonly mat: THREE.ShaderMaterial;
  readonly deepMat: THREE.ShaderMaterial;
  /** the face moved in the last update (the rig's pose aside): pose() again */
  faceMoved = true;
  private readonly geo = new THREE.BufferGeometry();
  private readonly deepGeo = new THREE.BufferGeometry();
  private readonly head: RigHead;
  private lastArtic = "";

  constructor(readonly muscles: Muscles) {
    const head = (this.head = muscles.head), rig = muscles.rig;
    head.setLook(CHART_HEAD.look);
    head.head.drawing = { ...head.head.drawing, fade: null, parts: { ...CHART_HEAD.parts } };
    // the muscles: every patch's grid as triangles, wound outwards
    const idx: number[] = [];
    for (const p of muscles.patches) {
      const W = p.nv + 1;
      for (let i = 0; i < p.nu; i++) {
        for (let j = 0; j < p.nv; j++) {
          const a = p.at + i * W + j, b = a + W, c = b + 1, d = a + 1;
          if (p.flip) idx.push(a, d, c, a, c, b);
          else idx.push(a, b, c, a, c, d);
        }
      }
    }
    this.geo.setIndex(idx);
    this.geo.setAttribute("position", new THREE.BufferAttribute(muscles.P, 3).setUsage(THREE.DynamicDrawUsage));
    this.geo.setAttribute("normal", new THREE.BufferAttribute(muscles.N, 3).setUsage(THREE.DynamicDrawUsage));
    this.geo.setAttribute("fib", new THREE.BufferAttribute(muscles.fib, 2));
    this.geo.setAttribute("kind", new THREE.BufferAttribute(muscles.kind, 4));
    this.mat = new THREE.ShaderMaterial({
      vertexShader: VERT,
      fragmentShader: FRAG,
      uniforms: {
        uMuscle: { value: new THREE.Vector3(0.38, 0.014, 0.018) },
        uTendon: { value: new THREE.Vector3(0.66, 0.64, 0.58) },
        uBone: { value: new THREE.Vector3(0.5, 0.44, 0.32) },
      },
    });
    // the skin, pushed in: the deep muscle under the named ones
    const di: number[] = [];
    for (let f = 0; f < rig.nq; f++) {
      const q = rig.quads.subarray(4 * f, 4 * f + 4);
      di.push(q[0], q[1], q[2], q[0], q[2], q[3]);
    }
    this.deepGeo.setIndex(di);
    this.deepGeo.setAttribute("position", new THREE.BufferAttribute(new Float32Array(3 * rig.n), 3).setUsage(THREE.DynamicDrawUsage));
    this.deepGeo.setAttribute("normal", new THREE.BufferAttribute(muscles.normals, 3).setUsage(THREE.DynamicDrawUsage));
    this.deepGeo.setAttribute("rest", new THREE.BufferAttribute(rig.rest.slice(), 3));
    this.deepMat = new THREE.ShaderMaterial({ vertexShader: DEEP_VERT, fragmentShader: DEEP_FRAG, uniforms: { uDeep: { value: new THREE.Vector3(0.05, 0.004, 0.006) } } });
    const deep = new THREE.Mesh(this.deepGeo, this.deepMat), mesh = new THREE.Mesh(this.geo, this.mat);
    deep.frustumCulled = mesh.frustumCulled = false;
    deep.renderOrder = -3;
    mesh.renderOrder = -2;
    this.group.add(deep, mesh);
    this.upload();
  }

  /** the canvas's size (nothing here depends on it: for the same calls as the other views) */
  resize(_w: number, _h: number, _pixelRatio = 1): void {}

  /** the muscles where the rig and the face are now (after rig.pose and update) */
  pose(): void {
    this.muscles.pose();
    this.upload();
    this.faceMoved = false;
  }

  private upload(): void {
    const m = this.muscles, S = m.skinned, NV = m.normals;
    const dp = this.deepGeo.getAttribute("position") as THREE.BufferAttribute, D = dp.array as Float32Array;
    for (let i = 0; i < S.length; i++) D[i] = S[i] - DEEP * NV[i];
    dp.needsUpdate = true;
    (this.deepGeo.getAttribute("normal") as THREE.BufferAttribute).needsUpdate = true;
    (this.geo.getAttribute("position") as THREE.BufferAttribute).needsUpdate = true;
    (this.geo.getAttribute("normal") as THREE.BufferAttribute).needsUpdate = true;
  }

  /**
   * Every frame, in place of head.update (it calls it): the head placed and drawn, and
   * `faceMoved` set if its face moved. `height`: the canvas's height in CSS px. After it, if the
   * rig moved or `faceMoved`: pose().
   */
  update(camera: THREE.PerspectiveCamera, artic: HumanArtic, tele: TelemetryMessage | null, dt: number, _height: number): void {
    this.group.updateWorldMatrix(true, false);
    this.head.update(camera, artic, tele, dt);
    // the face's skin follows the articulation and the cheeks' puff (which springs on by itself)
    const key = JSON.stringify(artic) + " " + this.head.head.face.puff;
    if (key !== this.lastArtic) this.faceMoved = true;
    this.lastArtic = key;
  }

  dispose(): void {
    this.geo.dispose();
    this.deepGeo.dispose();
    this.mat.dispose();
    this.deepMat.dispose();
  }
}
