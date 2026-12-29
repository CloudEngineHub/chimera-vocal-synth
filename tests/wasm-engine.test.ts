/**
 * The wasm build of the Rust engine: no imports, and the same samples as the native build (bit
 * for bit) on the voice scenarios, driven through the gesture-record codec the worklet uses.
 * Needs `bun run wasm` (the wasm build) and cargo (it renders the native reference).
 */
import { fileURLToPath } from "node:url";
import { describe, expect, test } from "bun:test";
import { readFileSync, existsSync } from "node:fs";
import { writeGestures, writeSteps, scheduleRecords, LAYOUT_VERSION, CONTROL_KEYS, GESTURE_RECORD, MAX_BEAT_STEPS } from "../src/wasm/wire.ts";
import type { Gesture } from "../src/wasm/types.ts";
import { checkLayout } from "../src/wasm/chimera.ts";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const WASM = `${ROOT}target/wasm32-unknown-unknown/release/chimera_wasm.wasm`;
const SOURCE_KEYS = ["f0", "glide", "pressure", "breathiness", "tension", "fry", "roughness", "vibratoDepth", "vibratoRate", "drift", "voiced", "brightness"];

interface Exports {
  memory: WebAssembly.Memory;
  [k: string]: unknown;
}

function instance(): Exports {
  const mod = new WebAssembly.Module(readFileSync(WASM));
  expect(WebAssembly.Module.imports(mod)).toEqual([]);
  return new WebAssembly.Instance(mod, {}).exports as unknown as Exports;
}

type Op = { at: number; op: string; [k: string]: unknown };
type F = (...a: number[]) => number;

function render(x: Exports, s: { body: string; fsOut: number; samples: number; ops: Op[] }): Float32Array {
  const fn = (name: string) => x[name] as F;
  const h = fn("engine_new")(s.fsOut);
  const [female, child] = { male: [0, 0], female: [1, 0], child: [0, 1] }[s.body] ?? [0, 0];
  if (female || child) fn("engine_set_body")(h, female, child, 1);
  const out = new Float32Array(s.samples);
  const ops = [...s.ops].sort((a, b) => a.at - b.at);
  let i = 0, oi = 0;
  while (i < s.samples) {
    while (oi < ops.length && ops[oi].at <= i) {
      const o = ops[oi++];
      const vals = () => new Float64Array(x.memory.buffer, fn("engine_values")(h), 32).fill(NaN);
      if (o.op === "gate") fn("engine_set_gate")(h, o.level as number);
      else if (o.op === "artic") {
        const v = vals();
        for (const [k, val] of Object.entries(o.values as object)) v[CONTROL_KEYS.indexOf(k as never)] = val as number;
        fn("engine_set_artic")(h, o.tipFree === undefined ? 2 : o.tipFree ? 1 : 0);
      } else if (o.op === "source") {
        const v = vals();
        for (const [k, val] of Object.entries(o.values as object)) v[SOURCE_KEYS.indexOf(k)] = typeof val === "boolean" ? (val ? 1 : 0) : val;
        fn("engine_set_source")(h);
      } else if (o.op === "schedule") {
        const gs = o.gestures as Gesture[];
        const n = writeGestures(x.memory.buffer, fn("engine_records")(h), gs, 4000);
        fn("engine_schedule")(h, n, o.offset as number, 0);
      } else if (o.op === "release") fn("engine_release")(h, o.tag as number);
      else fn("engine_stop_speech")(h);
    }
    const next = oi < ops.length ? Math.max(i + 1, ops[oi].at) : Infinity;
    const m = Math.min(128, s.samples - i, next - i);
    const p = fn("engine_render")(h, m);
    out.set(new Float32Array(x.memory.buffer, p, m), i);
    i += m;
  }
  fn("engine_free")(h);
  return out;
}

describe("wasm engine", () => {
  test.skipIf(!existsSync(WASM))("renders the voice scenarios bit-identically to the native build", () => {
    const proc = Bun.spawnSync(["cargo", "run", "-q", "--release", "-p", "chimera-wasm", "--example", "render_scenarios"], { cwd: ROOT });
    expect(proc.exitCode).toBe(0);
    const scenarios = JSON.parse(readFileSync(`${ROOT}crates/chimera/tests/golden/voice.json`, "utf8"));
    const x = instance();
    for (const s of scenarios) {
      const wasm = render(x, s);
      const native = new Float32Array(readFileSync(`${ROOT}target/native-render/${s.name}.f32`).buffer.slice(0));
      expect(wasm.length).toBe(native.length);
      let diff = 0, first = -1, maxd = 0;
      for (let i = 0; i < wasm.length; i++)
        if (Object.is(wasm[i], native[i]) === false) {
          diff++;
          if (first < 0) first = i;
          maxd = Math.max(maxd, Math.abs(wasm[i] - native[i]));
        }
      if (diff) console.log(`${s.name}: first difference at ${first} (${(first / s.fsOut).toFixed(4)} s): wasm ${wasm[first]} native ${native[first]}; max |Δ| ${maxd}`);
      expect(`${s.name}: ${diff} samples differ`).toBe(`${s.name}: 0 samples differ`);
    }
  }, 120000);
  test("gesture records are 304 bytes", () => {
    expect(GESTURE_RECORD).toBe(304);
    expect(CONTROL_KEYS.length).toBe(26);
    expect(LAYOUT_VERSION).toBe(3);
    // the engine that reads them agrees, and initChimera's check refuses one that doesn't: a
    // module exporting only the two answers of the old layout (v1, 272-byte records)
    const x = instance() as unknown as Record<string, () => number>;
    expect([x.chimera_layout_version(), x.chimera_gesture_record_size()]).toEqual([LAYOUT_VERSION, GESTURE_RECORD]);
    expect(() => checkLayout(x as unknown as WebAssembly.Exports)).not.toThrow();
    const name = (s: string) => [s.length, ...new TextEncoder().encode(s)];
    const exportsSection = [2, ...name("chimera_layout_version"), 0, 0, ...name("chimera_gesture_record_size"), 0, 1];
    const code = [2, 4, 0, 0x41, 1, 0x0b, 5, 0, 0x41, 0x90, 0x02, 0x0b]; // i32.const 1; i32.const 272
    const old = new Uint8Array([0, 0x61, 0x73, 0x6d, 1, 0, 0, 0, 1, 5, 1, 0x60, 0, 1, 0x7f, 3, 3, 2, 0, 0, 7, exportsSection.length, ...exportsSection, 10, code.length, ...code]);
    const stale = new WebAssembly.Instance(new WebAssembly.Module(old), {}).exports;
    expect(() => checkLayout(stale)).toThrow(/v1, 272 bytes/);
    const bytes = new ArrayBuffer(GESTURE_RECORD * 2);
    const g = { t0: 0.1, t1: 1.1, rampIn: 0.05, rampOut: 0.03, strength: 1, targets: { contact: 0.875, creak: 0.375, aspiration: 0.625, fauces: 0.75 }, label: "ɫ" };
    expect(writeGestures(bytes, 0, [g, g], 2)).toBe(2);
    const dv = new DataView(bytes, GESTURE_RECORD);
    expect(dv.getFloat64(240, true)).toBe(0.875);
    expect(dv.getFloat64(248, true)).toBe(0.375);
    expect(dv.getFloat64(256, true)).toBe(0.625);
    expect(dv.getFloat64(264, true)).toBe(0.75);
    expect(dv.getUint8(272)).toBe(2);
    expect(new TextDecoder().decode(new Uint8Array(bytes, GESTURE_RECORD + 273, 2))).toBe("ɫ");
  });

  // #100: the worklet's path for a long beat (writeSteps → engine_set_beat) played only the first
  // 128 steps, then looped, and the tempo stopped at 200 bpm
  test.skipIf(!existsSync(WASM))("a 256-step beat plays to its last step at 240 bpm", () => {
    const x = instance();
    const fn = (name: string) => x[name] as F;
    const fs = 16000;
    const h = fn("engine_new")(fs);
    const steps = Array.from({ length: 300 }, (_, i) => ({ id: ["B", "t", "Pf", "t"][i % 4] }));
    const n = writeSteps(x.memory.buffer, fn("engine_records")(h), steps);
    expect(n).toBe(MAX_BEAT_STEPS);
    fn("engine_set_beat")(h, 1, n, 240, 0, 1);
    let last = -1, top = -1, firstAt = -1, loopedAt = -1;
    for (let i = 0; i < 17 * fs && loopedAt < 0; i += 128) {
      fn("engine_render")(h, 128);
      const s = fn("engine_beat_step")(h);
      if (s === 0 && firstAt < 0) firstAt = i / fs;
      if (s >= 0 && s < last) loopedAt = i / fs;
      top = Math.max(top, s);
      last = s;
    }
    expect(top).toBe(MAX_BEAT_STEPS - 1);
    // 256 sixteenths at 240 bpm: 16 s
    expect(loopedAt - firstAt).toBeCloseTo(16, 1);
  }, 30_000); // 16 s of audio: about 4 s on a CI runner, over the default 5 s on a slow one

  // review of #239: past the score's room a plan's gestures are only dropped, so encoding and sending
  // them was work for nothing on the audio thread, and it grew with the plan: 79,000 gestures took
  // 20 ms (the worklet sends these pieces a render quantum apart: tests/live-control.test.ts)
  test.skipIf(!existsSync(WASM))("a plan far past the score's room is sent a record area at a time, and stops at the room", () => {
    const x = instance();
    const fn = (name: string) => x[name] as F;
    const h = fn("engine_new")(48000);
    const room = () => fn("engine_score_room")(h);
    expect(room()).toBe(16384);
    // the exports, counting what reaches the engine
    let sent = 0, calls = 0, refused = 0;
    const counting = {
      ...x,
      engine_schedule: (h: number, n: number, lead: number, replace: number) => (calls++, (sent += n), fn("engine_schedule")(h, n, lead, replace)),
      engine_refuse: (h: number, n: number) => ((refused += n), fn("engine_refuse")(h, n)),
    } as unknown as Parameters<typeof scheduleRecords>[0];
    const plan: Gesture[] = Array.from({ length: 5 * 16384 }, (_, i) => ({ t0: 1 + i * 1e-3, t1: 1.5 + i * 1e-3, rampIn: 0.04, rampOut: 0.05, strength: 1, targets: { breath: 0.5 } }));
    // a score partly full takes the room left, a record area at a time, and counts the rest
    scheduleRecords(counting, h, plan.slice(0, 100), 0.03, false);
    sent = calls = 0;
    scheduleRecords(counting, h, plan, 0.03, false);
    expect([sent, calls, refused, room()]).toEqual([16384 - 100, 5, plan.length - (16384 - 100), 0]);
    // a replacing plan has the whole score
    sent = calls = refused = 0;
    scheduleRecords(counting, h, plan, 0.03, true);
    expect([sent, calls, refused, room()]).toEqual([16384, 5, plan.length - 16384, 0]);
    // a full score takes nothing more (one call, empty, as an empty plan makes)
    sent = calls = refused = 0;
    scheduleRecords(counting, h, plan.slice(0, 10), 0.03, false);
    expect([sent, calls, refused]).toEqual([0, 1, 10]);
    fn("engine_free")(h);
  });
});
