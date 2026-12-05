/**
 * Where the muscle chart's muscles are (muscles.ts builds them). Each is a patch lofted through
 * cross lines in a chart, origin (u = 0) to insertion (u = 1), each line across the fibres (v from
 * its first point to its last). Both sides are built from the same numbers, mirrored by the chart.
 * Laid out by eye on this body (176 cm, standing: feet at y −85, hip joints at 10, shoulders at
 * 56, the crown at 91), to read as an anatomy chart; not anatomy to rely on.
 *
 * The charts (angles in degrees, lengths in cm):
 *  - `axial(side)`: (y, theta) round the body's middle line: theta 0 the front's middle, 90 the
 *    side, 180 the back's middle. `front(y, z)` and `back(y, z)` give the theta landing z cm out
 *    from the middle line. `hip(side)`: the same, its middle moved out towards the hip low down.
 *  - `crown(side)`: (a, b) from the head's middle: a forward from straight up (negative: back),
 *    b out to the side (past 90: below the middle).
 *  - `face(side)`: (z, y): the face seen from the front, z cm out from the middle line.
 *  - `flank(side)`: (x, y): the head and neck seen from the side, x forward.
 *  - `arm(side)`, `leg(side)`: (s, phi): s along the limb (0 the shoulder or hip, 1 elbow or
 *    knee, 2 wrist or ankle, 3 knuckles or toes; below 0, over the shoulder's cap or on up past
 *    the hip), phi round it (0 front: the forearm's flexor side, the palm, the top of the foot;
 *    90 inside, 180 behind, −90 outside: the thumb's side of the forearm).
 */
import type { Chart, Region, Side } from "./muscles.ts";
import type * as THREE from "three";

export interface Patch {
  name: string;
  side: Side;
  chart: Chart;
  regions: readonly Region[];
  /** cross lines in the chart's coordinates, origin to insertion */
  lines: number[][][];
  /** a muscle (with tendons where `tendon` says), or all tendon or aponeurosis, or bone under the skin */
  kind?: "muscle" | "tendon" | "bone";
  /** the belly's height over the skin (cm) */
  height?: number;
  /** a round tendon's height (cm) */
  cord?: number;
  /** raised (cm) over what it overlaps */
  lift?: number;
  /** grid spacing along and across (cm) */
  du?: number;
  dv?: number;
  /** how much tendon (0–1) at u, v: `a` cm along of its length `L`, `c` cm across of its width `W` */
  tendon?: (u: number, v: number, a: number, L: number, c: number, W: number) => number;
}

export interface Charts {
  axial(side: Side): Chart;
  hip(side: Side): Chart;
  crown(side: Side): Chart;
  face(side: Side): Chart;
  flank(side: Side): Chart;
  land(chart: Chart, a: number, b: number, regions: readonly Region[]): THREE.Vector3 | null;
  crownOf(p: THREE.Vector3, side: Side): [number, number];
  arm(side: Side): Chart;
  leg(side: Side): Chart;
  front(y: number, z: number, regions?: readonly Region[]): number;
  back(y: number, z: number, regions?: readonly Region[]): number;
  hp(X: number, Y: number, Z: number): THREE.Vector3;
  toAxial(p: THREE.Vector3, side: Side): [number, number];
  k: number;
  J(name: string): THREE.Vector3;
  capY: number;
}

type Tendon = NonNullable<Patch["tendon"]>;
const ss = (e0: number, e1: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};
/** tendon at the origin end for `o` cm and the insertion end for `i` cm, each reaching `ov` / `iv` cm further in the middle (a V) */
export const ends = (o: number, i: number, ov = 0, iv = 0, blend = 0.5): Tendon => (_u, v, a, L) => {
  const mid = 1 - Math.abs(2 * v - 1);
  const oo = o + ov * mid, ii = i + iv * mid;
  return Math.max(o > 0 ? 1 - ss(oo - blend, oo + blend, a) : 0, i > 0 ? ss(L - ii - blend, L - ii + blend, a) : 0);
};
/** tendinous bands across, at these fractions along, `w` cm wide */
export const bands = (at: number[], w = 0.7): Tendon => (_u, _v, a, L) => Math.max(0, ...at.map((f) => 1 - ss(w / 2 - 0.15, w / 2 + 0.15, Math.abs(a - f * L))));
/** tendon across, from fraction v0 to v1 of the width (an aponeurosis beside the muscle) */
export const strip = (v0: number, v1: number, blend = 0.4): Tendon => (_u, _v, _a, _L, c, W) => ss(v0 * W - blend, v0 * W + blend, c) * (1 - ss(v1 * W - blend, v1 * W + blend, c));
/** tendon past a boundary along: from fraction `at(v)` of the length on (or before it, `before`) */
export const past = (at: (v: number) => number, before = false, blend = 0.5): Tendon => (_u, v, a, L) => {
  const t = ss(at(v) * L - blend, at(v) * L + blend, a);
  return before ? 1 - t : t;
};
/** the most of several */
export const any = (...fs: Tendon[]): Tendon => (u, v, a, L, c, W) => Math.max(...fs.map((f) => f(u, v, a, L, c, W)));

/** every muscle, both sides */
export function muscleLayout(C: Charts): Patch[] {
  const out: Patch[] = [];
  for (const side of [1, -1] as const) {
    const ax = C.axial(side), hip = C.hip(side), crown = C.crown(side), arm = C.arm(side), leg = C.leg(side);
    const s = side > 0 ? ".R" : ".L";
    const armR = `arm${s}` as Region, legR = `leg${s}` as Region;
    const add = (p: Omit<Patch, "side">) => out.push({ ...p, side, name: p.name + s });
    const F = (y: number, z: number) => C.front(y, z), Bk = (y: number, z: number) => C.back(y, z);
    /** a line on the front (or back) of the trunk: [y, z] pairs */
    const fl = (...p: number[][]) => p.map(([y, z]) => [y, F(y, z)]);
    const bl = (...p: number[][]) => p.map(([y, z]) => [y, Bk(y, z)]);
    const trunk: Region[] = ["trunk"], trunkArm: Region[] = ["trunk", armR], neck: Region[] = ["trunk", "head"];

    // ================================================================== the trunk, front
    // pectoralis major: a fan from the clavicle and sternum, converging on the front of the armpit
    add({
      name: "pectoralis major (clavicular)", chart: ax, regions: trunkArm, height: 0.6,
      lines: [fl([59.3, 13], [60.2, 8], [60.3, 2.2]), fl([56.8, 15], [57.2, 9], [57.2, 4]), [[53.5, F(53.5, 17)], [52.6, F(52.6, 16.8)]]],
      tendon: ends(0, 2.6, 0, 0.5),
    });
    add({
      name: "pectoralis major (sternal)", chart: ax, regions: trunkArm, height: 0.85,
      lines: [fl([59.6, 1.6], [55, 1.3], [49, 1.3], [44, 1.6], [41, 3], [40, 7.5], [40.8, 11]), fl([56, 6], [53, 4.5], [48, 4.5], [44, 6.5], [42.5, 11.5], [44, 14.5]), fl([54.2, 12], [51, 10.5], [47, 12], [46.4, 15.5]), [[52.8, F(52.8, 16.9)], [49.6, F(49.6, 16.6)]]],
      tendon: ends(0.6, 2.4, 0, 0.6),
    });
    // the sternum and clavicle, bare between the muscles
    add({ name: "sternum", chart: ax, regions: trunk, kind: "bone", lines: [fl([60, 0], [60, 1.5]), fl([50, 0], [50, 1.3]), fl([41.5, 0], [41.5, 1.4])] });
    add({ name: "clavicle", chart: ax, regions: trunkArm, kind: "bone", lines: [fl([60.6, 2], [59.6, 2.4]), fl([60.8, 8], [59.7, 8.3]), [[61.2, F(61.2, 13.5)], [60, F(60, 14)]], [[61.3, 72], [60.6, 74]]] });
    // rectus abdominis: two columns, three tendinous intersections, the linea alba between
    add({
      name: "rectus abdominis", chart: ax, regions: trunk, height: 0.65, dv: 0.5,
      lines: [fl([6, 0], [6.2, 3.6]), fl([14, 0], [14, 6.5]), fl([24, 0], [24, 7.8]), fl([33, 0], [33, 8.6]), fl([40.5, 0], [41.8, 10.5])],
      tendon: any(bands([0.5, 0.7, 0.88], 0.8), strip(-1, 0.09, 0.2), ends(1.4, 0.8)),
    });
    // the external oblique: red at the side, its white aponeurosis in front, down to the inguinal ligament
    add({
      name: "external oblique", chart: ax, regions: trunk, height: 0.45,
      lines: [
        [[44, F(44, 13.5)], [38.5, 72], [33, 84], [27, 98], [21, 112]],
        [[38, F(38, 11)], [32, F(32, 12.5)], [24, 80], [18, 92], [16.5, 104]],
        [[35, F(35, 9.2)], [26, F(26, 8.6)], [17, F(17, 9)], [12.5, F(12.5, 11.5)], [13.5, 86]],
        [[34, F(34, 8.7)], [22, F(22, 8)], [12, F(12, 6)], [7, F(7, 3)], [6.5, F(6.5, 4)]],
      ],
      tendon: past((v) => 0.42 + 0.25 * v * v),
    });
    // serratus anterior: fingers from the ribs, under the pectoralis and latissimus
    for (let i = 0; i < 5; i++) {
      const y = 47 - 3.1 * i;
      add({
        name: `serratus anterior ${i + 1}`, chart: ax, regions: trunk, height: 0.55, lift: 0.08,
        lines: [[[y + 0.7, F(y + 0.7, 13.6 - 0.3 * i)], [y - 1.2, F(y - 1.2, 13.4 - 0.3 * i)]], [[y + 1.6, 78], [y - 0.4, 80]], [[y + 3, 96], [y + 1.4, 98]]],
      });
    }

    // ================================================================== the neck
    // sternocleidomastoid: from the sternum and clavicle, up round the neck to behind the ear
    add({
      name: "sternocleidomastoid", chart: ax, regions: neck, height: 0.65,
      lines: [fl([59.8, 1.2], [60.3, 3.4], [60.7, 7.2]), [[64, 20], [64.6, 50]], [[70, 56], [70.8, 94]], [[76.2, 106], [77.4, 136]]],
      tendon: any(ends(2.2, 1.2), (_u, v, a) => (v < 0.35 ? 1 - ss(3.5, 4.5, a) : 0)),
    });
    // the strap muscles down the front of the neck, and the splenius between the sternocleidomastoid and trapezius
    add({ name: "sternohyoid", chart: ax, regions: neck, height: 0.25, lines: [fl([59.6, 0.1], [59.6, 1.7]), fl([64.5, 0.1], [64.5, 1.6]), fl([70, 0.1], [70, 1.3])], tendon: ends(0, 0.8) });
    add({ name: "splenius capitis", chart: ax, regions: neck, height: 0.35, lift: -0.15, lines: [bl([60, 0.3], [69, 0.3]), [[63, 150], [72, 132]], [[70, 118], [77, 116]]] });

    // ================================================================== the back
    // trapezius: a diamond from the skull down the spine, out to the clavicle, acromion and the scapula's spine
    add({
      name: "trapezius", chart: ax, regions: ["trunk", "head", armR], height: 0.5,
      lines: [
        bl([77, 0.2], [70, 0.2], [63, 0.2], [55, 0.2], [45, 0.2], [36, 0.2], [29, 0.2]),
        [[76, 150], [69, Bk(69, 4)], [63.5, Bk(63.5, 6)], [56, Bk(56, 6)], [47, Bk(47, 5)], [40, Bk(40, 4)], [35, Bk(35, 3)]],
        [[72.5, 118], [66, 115], [61, 112], [55.5, Bk(55.5, 10)], [50, Bk(50, 8.5)], [46, Bk(46, 7.5)], [44.5, Bk(44.5, 7)]],
        [[66, 85], [62.6, 90], [61.3, 102], [58.5, Bk(58.5, 15)], [55.5, Bk(55.5, 12.5)], [53, Bk(53, 9.5)], [52, Bk(52, 8)]],
      ],
      // the white diamond at the neck's base, the triangle where the lower fibres end
      tendon: any((_u, v, a) => 1 - ss(0.6 + 3.2 * Math.exp(-(((v - 0.42) / 0.14) ** 2)) - 0.4, 0.6 + 3.2 * Math.exp(-(((v - 0.42) / 0.14) ** 2)) + 0.4, a), ends(0, 0.5, 0, 0)),
    });
    // latissimus dorsi, and the thoracolumbar fascia it rises from
    add({
      name: "latissimus dorsi", chart: ax, regions: trunk, height: 0.45, lift: -0.05,
      lines: [
        [[43, Bk(43, 0.3)], [35, Bk(35, 0.3)], [26, Bk(26, 0.3)], [16, Bk(16, 0.3)], [15, Bk(15, 6)], [18, 122], [20, 108]],
        [[44, Bk(44, 6)], [37, Bk(37, 7.5)], [29, Bk(29, 10)], [23, 124], [24, 110], [26, 100]],
        [[45.5, 118], [40, 114], [34, 108], [31, 100], [32, 94]],
        [[48.5, 100], [47, 98], [45.5, 96]],
      ],
      tendon: any(past((v) => 0.06 + 0.32 * Math.pow(Math.sin(Math.PI * v), 1.2), true, 0.6), ends(0, 1.5)),
    });
    // the infraspinatus and teres major on the scapula, between the trapezius, deltoid and latissimus
    add({
      name: "infraspinatus", chart: ax, regions: trunkArm, height: 0.5, lift: -0.1,
      lines: [bl([51.5, 7.5], [46, 7.8], [40, 9]), bl([51.8, 11.5], [45, 13.5]), [[52, Bk(52, 15)], [50, 112]]],
      tendon: ends(0, 1.5),
    });
    add({
      name: "teres major", chart: ax, regions: trunkArm, height: 0.55, lift: -0.08,
      lines: [bl([42, 8.5], [39, 10.5]), [[45, 120], [42, 117]], [[48.2, 106], [46, 103]]],
    });
    // gluteus medius and maximus
    add({
      name: "gluteus medius", chart: hip, regions: ["trunk", legR], height: 0.5, lift: -0.1,
      lines: [[[18, 70], [20, 95], [19.5, 125], [17, 150]], [[13, 82], [14, 105], [13, 130]], [[8.5, 92], [8.5, 108]]],
      tendon: ends(0, 1.4),
    });
    add({
      name: "gluteus maximus", chart: hip, regions: ["trunk", legR], height: 0.85,
      lines: [[[18, 150], [14, 182], [8, 196], [2, 198]], [[14, 132], [8, 158], [1, 175], [-3, 183]], [[9, 112], [2, 135], [-4, 150], [-7, 160]], [[7, 99], [-1, 115], [-7, 128]]],
      tendon: ends(0.8, 0, 0, 0),
    });

    // ================================================================== the shoulder
    // the deltoid: the shoulder's cap, in three parts, to the middle of the arm's outside
    for (const [n, a, b, ia, ib] of [["deltoid (front)", 50, -22, -70, -80], ["deltoid (middle)", -22, -158, -80, -100], ["deltoid (back)", -158, -230, -100, -110]] as const) {
      const cap = (p: number) => -0.12 - 0.08 * Math.cos(((p + 90) * Math.PI) / 180);
      const mid = (p: number) => 0.14 + 0.03 * Math.cos(((p + 90) * Math.PI) / 180);
      add({
        name: n, chart: arm, regions: [armR, "trunk"], height: 0.85,
        lines: [[[cap(a), a], [cap((a + b) / 2), (a + b) / 2], [cap(b), b]], [[mid(a), a + (n === "deltoid (front)" ? -6 : 0)], [mid((a + b) / 2), (a + b) / 2], [mid(b), b + (n === "deltoid (back)" ? 8 : 0)]], [[0.34, (a + ia) / 2 + 4], [0.34, (b + ib) / 2 - 4]], [[0.47, ia], [0.47, ib]]],
        tendon: ends(0.5, 1.3),
      });
    }

    // ================================================================== the arm
    add({
      name: "biceps brachii", chart: arm, regions: [armR], height: 1.0,
      lines: [[[0.2, -12], [0.2, 32]], [[0.5, -30], [0.5, 42]], [[0.8, -22], [0.8, 32]], [[0.98, -2], [0.98, 16]], [[1.12, 4], [1.12, 14]]],
      tendon: ends(3, 5, 0, 1.5),
    });
    // its aponeurosis, a white sheet over the forearm's flexors
    add({ name: "bicipital aponeurosis", chart: arm, regions: [armR], kind: "tendon", lift: 0.5, lines: [[[0.98, 10], [0.98, 22]], [[1.08, 30], [1.08, 55]], [[1.16, 55], [1.16, 85]]] });
    add({
      name: "brachialis", chart: arm, regions: [armR], height: 0.5, lift: -0.15,
      lines: [[[0.45, -70], [0.45, 62]], [[0.75, -75], [0.75, 75]], [[1.02, -25], [1.02, 30]]],
    });
    add({
      name: "triceps (long head)", chart: arm, regions: [armR], height: 0.8,
      lines: [[[0.02, 150], [0.02, 182]], [[0.35, 120], [0.35, 188]], [[0.66, 135], [0.66, 185]], [[0.98, 165], [0.98, 185]]],
      tendon: ends(1.5, 9, 0, 2),
    });
    add({
      name: "triceps (lateral head)", chart: arm, regions: [armR], height: 0.85,
      lines: [[[0.12, 192], [0.12, 230]], [[0.4, 186], [0.4, 260]], [[0.7, 186], [0.7, 240]], [[0.98, 185], [0.98, 205]]],
      tendon: ends(0, 8.5, 0, 1.5),
    });
    // the forearm: brachioradialis on the thumb's side, the flexors from the inner elbow, the extensors from the outer
    add({
      name: "brachioradialis", chart: arm, regions: [armR], height: 0.85,
      lines: [[[0.68, -98], [0.68, -76]], [[1.05, -118], [1.05, -50]], [[1.45, -110], [1.45, -60]], [[1.92, -95], [1.92, -80]]],
      tendon: ends(0, 9, 0, 0),
    });
    add({
      name: "extensor carpi radialis", chart: arm, regions: [armR], height: 0.7,
      lines: [[[0.82, -112], [0.82, -98]], [[1.15, -150], [1.15, -112]], [[1.55, -140], [1.55, -118]], [[1.92, -135], [1.92, -122]], [[2.35, -150], [2.35, -138]]],
      tendon: ends(0, 15, 0, 0),
    });
    add({
      name: "pronator teres", chart: arm, regions: [armR], height: 0.6,
      lines: [[[0.97, 82], [0.97, 100]], [[1.2, 30], [1.2, 58]], [[1.45, -42], [1.45, -25]]],
      tendon: ends(0, 1.5),
    });
    add({
      name: "flexor carpi radialis", chart: arm, regions: [armR], height: 0.65,
      lines: [[[1.0, 78], [1.0, 92]], [[1.35, 12], [1.35, 40]], [[1.65, 5], [1.65, 20]], [[2.05, -12], [2.05, -2]]],
      tendon: ends(0, 10),
    });
    add({
      name: "palmaris longus", chart: arm, regions: [armR], height: 0.55,
      lines: [[[1.0, 92], [1.0, 100]], [[1.35, 42], [1.35, 58]], [[1.6, 28], [1.6, 36]], [[2.05, 8], [2.05, 15]]],
      tendon: ends(0, 12), cord: 0.12,
    });
    add({
      name: "flexor digitorum superficialis", chart: arm, regions: [armR], height: 0.45, lift: -0.1,
      lines: [[[1.15, -5], [1.15, 75]], [[1.6, -20], [1.6, 70]], [[2.0, -5], [2.0, 55]]],
      tendon: ends(0, 6),
    });
    add({
      name: "flexor carpi ulnaris", chart: arm, regions: [armR], height: 0.7,
      lines: [[[1.0, 100], [1.0, 135]], [[1.4, 62], [1.4, 112]], [[1.75, 60], [1.75, 85]], [[2.05, 58], [2.05, 72]]],
      tendon: ends(0, 4),
    });
    add({
      name: "extensor digitorum", chart: arm, regions: [armR], height: 0.6,
      lines: [[[1.02, -125], [1.02, -112]], [[1.4, 158], [1.4, 205]], [[1.75, 165], [1.75, 200]], [[2.0, 170], [2.0, 195]]],
      tendon: ends(0, 6),
    });
    add({
      name: "extensor carpi ulnaris", chart: arm, regions: [armR], height: 0.6,
      lines: [[[1.04, -132], [1.04, -124]], [[1.4, 128], [1.4, 156]], [[1.8, 118], [1.8, 138]], [[2.05, 112], [2.05, 124]]],
      tendon: ends(0, 6),
    });
    // the thumb's long muscles, crossing the extensors' lower third to the thumb's side
    add({
      name: "abductor pollicis longus", chart: arm, regions: [armR], height: 0.55, lift: 0.1,
      lines: [[[1.45, 175], [1.45, 205]], [[1.7, -130], [1.7, -108]], [[1.95, -95], [1.95, -80]], [[2.15, -78], [2.15, -66]]],
      tendon: ends(0, 4.5),
    });
    // the wrist's retinacula: white bands
    add({ name: "extensor retinaculum", chart: arm, regions: [armR], kind: "tendon", lift: 0.35, lines: [[[1.92, -95], [1.92, -245]], [[2.02, -95], [2.02, -245]]] });
    add({ name: "flexor retinaculum", chart: arm, regions: [armR], kind: "tendon", lift: 0.3, lines: [[[2.0, -60], [2.0, 70]], [[2.1, -60], [2.1, 70]]] });
    // the hand: the back's extensor tendons, the thenar and hypothenar
    for (let f = 0; f < 4; f++) {
      const p = 150 + f * 20;
      add({ name: `extensor tendon ${f + 1}`, chart: arm, regions: [armR], kind: "tendon", cord: 0.15, lift: 0.1, dv: 0.25, lines: [[[2.0, 172 + f * 5], [2.0, 178 + f * 5]], [[2.5, p + 2], [2.5, p + 8]], [[3.05, p], [3.05, p + 7]]] });
    }
    add({ name: "thenar", chart: arm, regions: [armR], height: 0.7, lines: [[[2.1, -40], [2.1, -10]], [[2.4, -80], [2.4, -5]], [[2.7, -95], [2.7, -60]]], tendon: ends(0, 0.8) });
    add({ name: "hypothenar", chart: arm, regions: [armR], height: 0.55, lines: [[[2.1, 45], [2.1, 85]], [[2.5, 50], [2.5, 95]], [[2.95, 55], [2.95, 92]]], tendon: ends(0, 0.8) });
    add({ name: "olecranon", chart: arm, regions: [armR], kind: "bone", lift: 0.05, lines: [[[0.96, 165], [0.96, 195]], [[1.06, 160], [1.06, 200]]] });

    // ================================================================== the leg
    add({
      name: "tensor fasciae latae", chart: hip, regions: ["trunk", legR], height: 0.6,
      lines: [[[14, 60], [15, 78]], [[8, 70], [8.5, 88]], [[1, 82], [1, 96]]],
      tendon: ends(0.6, 1.2),
    });
    add({ name: "iliotibial band", chart: leg, regions: [legR], kind: "tendon", lift: 0.18, lines: [[[0.12, -62], [0.12, -115]], [[0.5, -82], [0.5, -108]], [[0.9, -84], [0.9, -100]], [[1.05, -62], [1.05, -78]]] });
    add({
      name: "sartorius", chart: leg, regions: [legR, "trunk"], height: 0.35, lift: 0.05, dv: 0.45,
      lines: [[[-0.08, -48], [-0.07, -36]], [[0.15, -20], [0.15, 0]], [[0.4, 38], [0.4, 56]], [[0.7, 88], [0.7, 104]], [[0.96, 118], [0.96, 132]], [[1.12, 98], [1.12, 112]]],
      tendon: ends(0.8, 3.5),
    });
    add({
      name: "rectus femoris", chart: leg, regions: [legR], height: 0.95,
      lines: [[[0.04, -18], [0.04, -2]], [[0.35, -30], [0.35, 18]], [[0.7, -24], [0.7, 18]], [[0.9, -12], [0.9, 8]]],
      tendon: ends(4, 5, 8, 3),
    });
    add({
      name: "vastus lateralis", chart: leg, regions: [legR], height: 0.75, lift: -0.05,
      lines: [[[0.2, -30], [0.2, -90]], [[0.5, -26], [0.5, -112]], [[0.8, -20], [0.8, -98]], [[0.94, -14], [0.94, -55]]],
      tendon: ends(1, 3, 0, 1.5),
    });
    add({
      name: "vastus medialis", chart: leg, regions: [legR], height: 0.9, lift: -0.05,
      lines: [[[0.42, 18], [0.42, 70]], [[0.72, 12], [0.72, 92]], [[0.92, 10], [0.92, 72]], [[0.98, 14], [0.98, 34]]],
      tendon: ends(0, 1.3),
    });
    add({ name: "quadriceps tendon", chart: leg, regions: [legR], kind: "tendon", lift: 0.05, lines: [[[0.86, -16], [0.86, 12]], [[0.95, -20], [0.95, 18]]] });
    add({ name: "patella", chart: leg, regions: [legR], kind: "bone", lift: 0.35, lines: [[[0.93, -18], [0.93, 14]], [[0.98, -26], [0.98, 22]], [[1.04, -14], [1.04, 10]]] });
    add({ name: "patellar ligament", chart: leg, regions: [legR], kind: "tendon", lift: 0.15, lines: [[[1.03, -12], [1.03, 8]], [[1.13, -10], [1.13, 6]]] });
    add({
      name: "adductor longus", chart: leg, regions: [legR], height: 0.6,
      lines: [[[0.07, 70], [0.07, 90]], [[0.27, 48], [0.25, 90]], [[0.55, 70], [0.55, 88]]],
      tendon: ends(1.5, 1.5),
    });
    add({
      name: "adductor magnus", chart: leg, regions: [legR], height: 0.5, lift: -0.1,
      lines: [[[0.08, 95], [0.08, 140]], [[0.45, 95], [0.45, 150]], [[0.85, 112], [0.85, 132]]],
      tendon: ends(0, 3),
    });
    add({
      name: "gracilis", chart: leg, regions: [legR], height: 0.5, lift: 0.05, dv: 0.45,
      lines: [[[0.06, 90], [0.06, 106]], [[0.5, 98], [0.5, 112]], [[0.95, 128], [0.95, 138]], [[1.14, 112], [1.14, 120]]],
      tendon: ends(1, 7),
    });
    add({
      name: "biceps femoris", chart: leg, regions: [legR], height: 0.75,
      lines: [[[0.12, 165], [0.12, 182]], [[0.5, 180], [0.5, 230]], [[0.85, 200], [0.85, 245]], [[1.06, 240], [1.06, 252]]],
      tendon: ends(1.5, 6, 0, 0),
    });
    add({
      name: "semitendinosus", chart: leg, regions: [legR], height: 0.7,
      lines: [[[0.12, 150], [0.12, 168]], [[0.45, 150], [0.45, 180]], [[0.75, 142], [0.75, 160]], [[1.0, 128], [1.0, 138]], [[1.15, 112], [1.15, 118]]],
      tendon: ends(1.5, 14), cord: 0.15,
    });
    add({
      name: "semimembranosus", chart: leg, regions: [legR], height: 0.6, lift: -0.08,
      lines: [[[0.18, 125], [0.18, 150]], [[0.6, 118], [0.6, 150]], [[0.95, 125], [0.95, 145]]],
      tendon: ends(8, 3, 0, 0),
    });
    // the calf: gastrocnemius' two heads and the soleus, into the Achilles tendon
    add({
      name: "gastrocnemius (inside)", chart: leg, regions: [legR], height: 1.0,
      lines: [[[0.94, 140], [0.94, 176]], [[1.3, 110], [1.3, 179]], [[1.62, 140], [1.62, 179]], [[1.72, 168], [1.72, 180]]],
      tendon: ends(1.5, 4, 0, 4),
    });
    add({
      name: "gastrocnemius (outside)", chart: leg, regions: [legR], height: 0.9,
      lines: [[[0.94, 184], [0.94, 220]], [[1.27, 181], [1.27, 245]], [[1.58, 181], [1.58, 215]], [[1.68, 180], [1.68, 192]]],
      tendon: ends(1.5, 4, 0, 4),
    });
    add({
      name: "soleus", chart: leg, regions: [legR], height: 0.6, lift: -0.2,
      lines: [[[1.15, 105], [1.15, 255]], [[1.5, 100], [1.5, 260]], [[1.78, 135], [1.78, 225]]],
      tendon: ends(0, 3, 0, 3),
    });
    add({ name: "Achilles tendon", chart: leg, regions: [legR], kind: "tendon", cord: 0.25, lift: 0.1, lines: [[[1.6, 160], [1.6, 200]], [[1.82, 170], [1.82, 190]], [[2.02, 168], [2.02, 192]]] });
    // the shin: the tibia's bare face, tibialis anterior and its tendon, the extensors, the peronei
    add({ name: "tibia", chart: leg, regions: [legR], kind: "bone", lines: [[[1.1, 8], [1.1, 42]], [[1.5, 10], [1.5, 50]], [[1.86, 20], [1.86, 62]]] });
    add({
      name: "tibialis anterior", chart: leg, regions: [legR], height: 0.75,
      lines: [[[1.08, -50], [1.08, 10]], [[1.45, -48], [1.45, 10]], [[1.72, -14], [1.72, 8]], [[1.95, 2], [1.95, 14]], [[2.15, 35], [2.15, 50]], [[2.3, 58], [2.3, 70]]],
      tendon: ends(0, 13), cord: 0.15,
    });
    add({
      name: "extensor digitorum longus", chart: leg, regions: [legR], height: 0.55,
      lines: [[[1.08, -92], [1.08, -46]], [[1.5, -92], [1.5, -44]], [[1.85, -46], [1.85, -18]], [[2.0, -28], [2.0, -12]]],
      tendon: ends(0, 5),
    });
    for (let t = 0; t < 4; t++) {
      const p = -40 + t * 16;
      add({ name: `toe extensor tendon ${t + 1}`, chart: leg, regions: [legR], kind: "tendon", cord: 0.12, lift: 0.05, dv: 0.25, lines: [[[1.98, -24 + 3 * t], [1.98, -21 + 3 * t]], [[2.5, p + 4], [2.5, p + 9]], [[3.1, p], [3.1, p + 6]]] });
    }
    add({ name: "extensor hallucis tendon", chart: leg, regions: [legR], kind: "tendon", cord: 0.15, lift: 0.05, dv: 0.25, lines: [[[1.95, -5], [1.95, 1]], [[2.5, 22], [2.5, 28]], [[3.15, 30], [3.15, 38]]] });
    add({
      name: "peroneus longus", chart: leg, regions: [legR], height: 0.6,
      lines: [[[1.05, -128], [1.05, -88]], [[1.45, -140], [1.45, -88]], [[1.75, -135], [1.75, -105]], [[1.98, -150], [1.98, -135]], [[2.15, -130], [2.15, -112]]],
      tendon: ends(0, 10),
    });
    add({ name: "extensor digitorum brevis", chart: leg, regions: [legR], height: 0.45, lines: [[[2.15, -85], [2.15, -55]], [[2.45, -70], [2.45, -20]], [[2.8, -45], [2.8, 0]]], tendon: ends(0, 1.5) });
    add({ name: "abductor hallucis", chart: leg, regions: [legR], height: 0.5, lines: [[[2.05, 95], [2.05, 140]], [[2.5, 90], [2.5, 135]], [[2.95, 80], [2.95, 110]]], tendon: ends(0, 2) });
    add({ name: "extensor retinaculum (ankle)", chart: leg, regions: [legR], kind: "tendon", lift: 0.3, lines: [[[1.88, -110], [1.88, 50]], [[1.95, -110], [1.95, 50]]] });
    add({ name: "inferior extensor retinaculum", chart: leg, regions: [legR], kind: "tendon", lift: 0.3, lines: [[[2.1, -80], [2.1, 70]], [[2.2, -75], [2.2, 70]]] });

    // ================================================================== the head
    const flank = C.flank(side), H: Region[] = ["head"];
    // temporalis: a fan on the temple, converging under the zygomatic arch
    add({
      name: "temporalis", chart: flank, regions: H, height: 0.4,
      lines: [[[11.4, 85.2], [9.2, 88.6], [4, 90.1], [0, 89.2], [-2.6, 86.6], [-3.1, 83.2]], [[9.3, 82.8], [6.6, 84.6], [3.6, 85.1], [1, 84], [0.4, 82.2]], [[7.6, 79.7], [5, 79.7]]],
      tendon: ends(0.4, 1.3),
    });
    add({ name: "zygomatic arch", chart: flank, regions: H, kind: "bone", lift: 0.04, lines: [[[3.4, 80.9], [3.4, 80.1]], [[7, 81.1], [7, 80.3]], [[10.6, 81.7], [10.6, 80.7]]] });
    add({
      name: "masseter", chart: flank, regions: H, height: 0.55,
      lines: [[[9.9, 80.2], [7, 80.1], [4.2, 80.0]], [[9.6, 75.6], [6.5, 75.6], [3.7, 75.6]], [[8.6, 71.3], [6, 71.4], [3.6, 71.8]]],
      tendon: ends(1, 0, 1.6),
    });
    // the face, seen from the front: the rings round the eyes and lips, and the muscles of expression
    const face = C.face(side), eye = C.hp(6.15, 15.35, 3.15), lips = C.hp(7.15, 7.85, 0);
    const ring = (cz: number, cy: number, r0: [number, number], r1: [number, number], from: number, to: number, n: number) =>
      Array.from({ length: n + 1 }, (_, i) => {
        const a = ((from + ((to - from) * i) / n) * Math.PI) / 180;
        return [[cz + r0[0] * Math.cos(a), cy + r0[1] * Math.sin(a)], [cz + r1[0] * Math.cos(a), cy + r1[1] * Math.sin(a)]];
      });
    const none = () => 0;
    add({ name: "orbicularis oculi", chart: face, regions: H, height: 0.1, dv: 0.3, lines: ring(Math.abs(eye.z), eye.y, [1.15, 0.75], [3.1, 2.5], 0, 360, 24), tendon: none });
    add({ name: "orbicularis oris", chart: face, regions: H, height: 0.15, dv: 0.3, lines: ring(0, lips.y, [2.0, 0.6], [3.3, 2.1], -90, 90, 14), tendon: none });
    const brow = [[0.3, 85.3], [2.5, 85.8], [4.6, 85.9], [6.6, 85.0]], top = [[0.3, 90.7], [2.8, 90.7], [5.6, 90.0]];
    add({ name: "frontalis", chart: face, regions: H, height: 0.25, lines: [brow, [[0.3, 88.4], [3, 88.6], [6.4, 87.8]], top], tendon: past(() => 0.9) });
    // the galea: a white sheet from the frontalis over the crown to the occipitalis
    const g0 = top.map(([z, y]) => C.crownOf(C.land(face, z, y, H)!, side));
    add({ name: "galea aponeurotica", chart: crown, regions: H, kind: "tendon", lift: 0.02, lines: [g0.map(([a, b]) => [a + 1, b]), [[5, 0], [5, 28], [4, 55]], [[-30, 0], [-29, 30], [-25, 58]], [[-62, 0], [-62, 28], [-58, 56]]] });
    add({ name: "occipitalis", chart: crown, regions: H, height: 0.25, lines: [[[-60, 3], [-60, 26], [-56, 52]], [[-85, 4], [-85, 26], [-80, 50]], [[-102, 4], [-102, 22], [-98, 40]]], tendon: ends(1, 0) });
    add({ name: "levator labii superioris", chart: face, regions: H, height: 0.12, dv: 0.3, lines: [[[1.5, 82], [3.4, 82.1]], [[1.3, 79], [2.7, 79]], [[1.1, 76.6], [2.1, 76.5]]] });
    add({ name: "zygomaticus minor", chart: face, regions: H, height: 0.12, dv: 0.3, lines: [[[4.3, 81.8], [5.1, 81.6]], [[3.2, 79.2], [3.8, 79.1]], [[2.2, 77.0], [2.7, 76.9]]] });
    add({ name: "zygomaticus major", chart: face, regions: H, height: 0.18, dv: 0.3, lines: [[[5.6, 81.4], [6.4, 80.7]], [[4.3, 78.6], [5.0, 78.1]], [[2.9, 76.0], [3.3, 75.6]]] });
    add({ name: "depressor anguli oris", chart: face, regions: H, height: 0.15, dv: 0.3, lines: [[[3.0, 74.7], [3.4, 75.0]], [[2.9, 72.8], [4.0, 73.0]], [[2.7, 71.0], [4.7, 71.2]]] });
    add({ name: "depressor labii inferioris", chart: face, regions: H, height: 0.12, dv: 0.3, lines: [[[0.9, 73.8], [2.5, 73.9]], [[1.3, 71.2], [2.9, 71.2]]] });
    add({ name: "mentalis", chart: face, regions: H, height: 0.15, dv: 0.3, lines: [[[0.05, 73.6], [0.9, 73.6]], [[0.05, 71.2], [1.2, 71.4]]] });
  }
  return out;
}
