/**
 * Sing mode's live path end to end, without a browser: the key handling in src/ui/singing.ts
 * talks to a stand-in for the audio engine that does what the worklet does with each message
 * (schedule at clock + lead, release by tag, cancel), on the real engine (the wasm build, in its
 * own instance as in the worklet). The store's tab switches are tested here too, against the
 * same stand-in: a second file mocking the engine module would replace this one's mid-run.
 */
import { describe, expect, mock, test } from "bun:test";
import { readFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";
import { initEngine, WasmVoice } from "./harness.ts";
import type { Gesture } from "../src/wasm/types.ts";
const MALE = { female: 0, child: 0 };

await initEngine();
const { activation } = await import("../src/wasm/engine.ts");
const midiToHz = (m: number) => 440 * Math.pow(2, (m - 69) / 12);

const FS = 48000;
let voice = new WasmVoice(FS);
/** what the worklet answers when a scheduled plan starts (singing.ts registers one at import) */
let planned: (m: { type: "planned"; id: number; t0: number; end: number }) => void = () => {};
/** what the store does when the audio is rebuilt lighter (an overloaded device) */
let rebuilt: () => void = () => {};
const fakeEngine = {
  latest: null,
  voiceClock: () => voice.clock,
  onPlanned: (f: typeof planned) => ((planned = f), () => {}),
  onRebuilt: (f: () => void) => ((rebuilt = f), () => {}),
  scheduleGestures: (gs: Gesture[], lead = 0.006) => {
    voice.schedule(gs, lead);
  },
  schedule: (plan: { gestures: Gesture[] }) => {
    voice.schedule(plan.gestures, 0.03, true);
    return 1;
  },
  release: (tag: number) => voice.release(tag),
  stopSpeech: () => voice.stop(),
};
let startAudio: () => void = () => {};
const engineStub = new Proxy(
  {
    ...fakeEngine,
    start: () => new Promise<void>((r) => (startAudio = r)),
  } as Record<string, unknown>,
  // every other engine call the store makes (volume, body, gate…) does nothing here
  { get: (t, k) => (k in t ? t[k as string] : () => {}), set: (t, k, v) => ((t[k as string] = v), true) },
);
mock.module("../src/audio/AudioEngine.ts", () => ({ engine: engineStub }));
const { useSing, singNoteOn, singNoteOff, playTune, stopSinging, tickSinging } = await import("../src/ui/singing.ts");
const gesturesOf = () => voice.score();
/** breath the score is giving now (strength-weighted activation of breath gestures) */
const breathNow = () => {
  const t = voice.clock;
  let breath = 0;
  for (const g of voice.score()) if (g.targets.breath !== undefined) breath += activation(g, t) * g.strength;
  return breath;
};

/** Render `sec` seconds; per 2.7 ms block: f0, voicing, output RMS, narrowest oral area. */
function run(sec: number) {
  const n = Math.round(sec * FS);
  const f0: number[] = [], voicing: number[] = [], rms: number[] = [], minOral: number[] = [];
  for (let i = 0; i < n; i += 128) {
    const m = Math.min(128, n - i);
    const out = voice.render(m);
    let e = 0;
    for (let j = 0; j < m; j++) e += out[j] * out[j];
    rms.push(Math.sqrt(e / m));
    const st = voice.state();
    f0.push(st.f0);
    voicing.push(st.voicing);
    let mn = Infinity;
    for (const a of st.orAreas) mn = Math.min(mn, a);
    minOral.push(mn);
  }
  // the last 40 % of the span, where a note has settled
  const late = <T,>(xs: T[]) => xs.slice(Math.floor(xs.length * 0.6));
  return { f0, voicing, rms, minOral, late };
}
const median = (xs: number[]) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
const cents = (f: number, midi: number) => 1200 * Math.log2(f / midiToHz(midi));

describe("Sing mode, live keys", () => {
  test("each key sings the next syllable at its pitch; legato, melisma and release to silence", () => {
    voice = new WasmVoice(FS);
    useSing.getState().setVibrato(0);
    useSing.getState().setLyrics("la ma -");
    expect(useSing.getState().syllables.map((s) => s.text)).toEqual(["la", "ma", "~"]);
    run(0.1);

    // first key: /la/ on A2
    singNoteOn(45, 96, MALE);
    expect(useSing.getState().cursor).toBe(1);
    const a = run(0.5);
    expect(Math.abs(cents(median(a.late(a.f0)), 45))).toBeLessThan(30);
    expect(Math.min(...a.late(a.voicing))).toBeGreaterThan(0.5);

    // second key pressed while the first is down: legato into /ma/ on C3 (the lips close once)
    singNoteOn(48, 96, MALE);
    const b = run(0.5);
    expect(Math.abs(cents(median(b.late(b.f0)), 48))).toBeLessThan(30);
    expect(Math.min(...b.minOral)).toBeLessThan(0.05); // the /m/ closure
    expect(Math.min(...b.late(b.minOral))).toBeGreaterThan(0.2); // open again on the vowel

    // releasing the first key (no longer sounding) changes nothing
    singNoteOff(45, MALE);
    const c = run(0.2);
    expect(Math.min(...c.voicing)).toBeGreaterThan(0.5);

    // melisma: the vowel carries on to E3 without a consonant
    singNoteOn(52, 96, MALE);
    expect(useSing.getState().cursor).toBe(0); // wrapped round
    const d = run(0.5);
    expect(Math.abs(cents(median(d.late(d.f0)), 52))).toBeLessThan(30);
    expect(Math.min(...d.minOral)).toBeGreaterThan(0.2);
    expect(Math.min(...d.voicing)).toBeGreaterThan(0.5);

    // releasing E3 while C3 is still down glides back to C3 on the same vowel
    singNoteOff(52, MALE);
    const e = run(0.4);
    expect(Math.abs(cents(median(e.late(e.f0)), 48))).toBeLessThan(30);
    expect(Math.min(...e.voicing)).toBeGreaterThan(0.5);

    // last key up: the note ends and the voice falls silent
    singNoteOff(48, MALE);
    const f = run(0.6);
    let peak = 0;
    for (const r of [...a.rms, ...b.rms]) peak = Math.max(peak, r);
    expect(Math.max(...f.rms.slice(Math.floor(0.3 * FS / 128)))).toBeLessThan(peak * 0.003); // < -50 dB
  });

  test("a soft key breathes less than a hard one", () => {
    const level = (velocity: number) => {
      voice = new WasmVoice(FS);
      useSing.getState().setLyrics("ah");
      run(0.05);
      singNoteOn(50, velocity, MALE);
      const r = run(0.5);
      singNoteOff(50, MALE);
      run(0.4);
      return { rms: median(r.late(r.rms)) };
    };
    const soft = level(30), hard = level(127);
    if (process.env.SING_VERBOSE) console.log(`hard vs soft key: ${(20 * Math.log10(hard.rms / soft.rms)).toFixed(1)} dB`);
    expect(hard.rms / soft.rms).toBeGreaterThan(1.6); // > 4 dB
  });

  test("a tune still waiting for audio or the dictionary is cancelled by a stop", async () => {
    voice = new WasmVoice(FS);
    let scheduled = 0;
    const schedule = engineStub.schedule as typeof fakeEngine.schedule;
    engineStub.schedule = (plan: { gestures: Gesture[] }) => (scheduled++, schedule(plan));
    let go!: () => void;
    const waiting = playTune("dreamy", MALE, () => new Promise<void>((r) => (go = r)));
    stopSinging(); // e.g. the mode changed while audio was starting
    go();
    expect(await waiting).toBe(false);
    expect(scheduled).toBe(0);
    expect(useSing.getState().playing).toBeNull();
    expect(await playTune("dreamy", MALE, () => Promise.resolve())).toBe(true);
    expect(scheduled).toBe(1);
    expect(useSing.getState().playing).toBe("dreamy");
    stopSinging();
    engineStub.schedule = schedule;
  });

  test("a tune sings the player's own words and leaves them as they are; the end is reported once", async () => {
    voice = new WasmVoice(FS);
    const sing = useSing.getState;
    sing().setLyrics("my own words to sing");
    sing().setCursor(2);
    let ended = 0;
    await playTune("joyful", MALE, () => Promise.resolve(), { onEnd: () => ended++ });
    expect(sing().playing).toBe("joyful");
    expect(sing().lyrics).toBe("my own words to sing");
    expect(sing().syllables.map((s) => s.text)).toEqual(["my", "own", "words", "to", "sing"]);
    expect(sing().cursor).toBe(2);
    // the syllable being sung, in the player's lyrics: the first, a little after the first beat
    planned({ type: "planned", id: 1, t0: voice.clock - 0.5, end: 0 });
    tickSinging();
    expect(sing().at).toBe(0);
    // sung to the end
    planned({ type: "planned", id: 1, t0: voice.clock - 1000, end: 0 });
    tickSinging();
    tickSinging();
    expect(sing().playing).toBeNull();
    expect(ended).toBe(1);
    // stopped: not reported as ended
    await playTune("joyful", MALE, () => Promise.resolve(), { onEnd: () => ended++ });
    stopSinging();
    expect(ended).toBe(1);
    // words typed during a tune stop it
    await playTune("joyful", MALE, () => Promise.resolve());
    sing().setLyrics("typed during the song");
    expect(sing().playing).toBeNull();
    expect(sing().lyrics).toBe("typed during the song");
  });

  test("changing the accent while a tune plays stops it and reads the lyrics in the new accent", async () => {
    voice = new WasmVoice(FS);
    const sing = useSing.getState;
    sing().setLang("es");
    sing().setDialect("neutro");
    sing().setLyrics("llave");
    expect(sing().syllables[0].onset[0].ipa).toBe("ʝ");
    await playTune("joyful", MALE, () => Promise.resolve());
    expect(sing().playing).toBe("joyful");
    sing().setDialect("rioplatense");
    expect(sing().playing).toBeNull();
    expect(sing().syllables[0].onset[0].ipa).toBe("ʃ");
    sing().setDialect("neutro");
    sing().setLang("en");
    sing().setTune("dreamy");
    sing().setLyrics("Hello there");
  });

  test("a run's hooks: no start for a run stopped while starting; a stop from anywhere is reported", async () => {
    // Video's clip lives in these: it once began recording for a start that had been cancelled
    voice = new WasmVoice(FS);
    const log: string[] = [];
    const hooks = { onStart: () => log.push("start"), onEnd: () => log.push("end"), onStop: () => log.push("stop") };
    let go!: () => void;
    const waiting = playTune("joyful", MALE, () => new Promise<void>((r) => (go = r)), hooks);
    stopSinging(); // the mode or body changed while audio was starting
    go();
    expect(await waiting).toBe(false);
    expect(log).toEqual([]);
    await playTune("joyful", MALE, () => Promise.resolve(), hooks);
    expect(log).toEqual(["start"]);
    stopSinging();
    expect(log).toEqual(["start", "stop"]);
    // a start that throws (the browser can't record): nothing is sung
    let scheduled = 0;
    const schedule = engineStub.schedule as typeof fakeEngine.schedule;
    engineStub.schedule = (plan: { gestures: Gesture[] }) => (scheduled++, schedule(plan));
    const failed = await playTune("joyful", MALE, () => Promise.resolve(), { onStart: () => { throw new Error("no recorder"); } }).catch(() => "threw");
    expect(failed).toBe("threw");
    expect(scheduled).toBe(0);
    expect(useSing.getState().playing).toBeNull();
    engineStub.schedule = schedule;
  });

  test("every demo song can be chosen and sings its own words a syllable to a note; the player's words come back with a mood", async () => {
    // #87's tunes menu left out the contributed demo songs ("Ночной ветер", Daisy Bell)
    const { DEMO_SONGS, MandarinLexicon } = await import("../src/wasm/engine.ts");
    const { TUNES } = await import("../src/song/tunes.ts");
    // 送别 is in Han characters, read with the lexicon the page fetches (/data/mandarin.txt.gz).
    // Bun has no DecompressionStream, so serve the file already inflated as the page would receive
    // it from a server that sends Content-Encoding: gzip. Put fetch back for the files after this one.
    const realFetch = globalThis.fetch;
    try {
      const lexicon = gunzipSync(readFileSync(new URL("../public/data/mandarin.txt.gz", import.meta.url))).toString();
      globalThis.fetch = (async () => new Response(lexicon)) as unknown as typeof fetch;
      await new MandarinLexicon().load(new URL("../public/data/mandarin.txt.gz", import.meta.url).href);
    } finally {
      globalThis.fetch = realFetch;
    }
    const melodies = TUNES.map((t) => JSON.stringify(t.phrases.flat()));
    for (const d of DEMO_SONGS) expect(melodies).toContain(JSON.stringify(d.notes.map(([m, b]) => [m, b])));
    const songs = TUNES.filter((t) => t.lyrics !== undefined);
    expect(songs.map((t) => t.name)).toContain("Ночной ветер");
    voice = new WasmVoice(FS);
    const sing = useSing.getState;
    let sent: { gestures: Gesture[] } | null = null;
    const schedule = engineStub.schedule as typeof fakeEngine.schedule;
    engineStub.schedule = (plan: { gestures: Gesture[] }) => ((sent = plan), schedule(plan));
    sing().setLyrics("my own words");
    for (const song of songs) {
      sing().setTune(song.id);
      expect(sing().lyrics).toBe(song.lyrics!);
      expect(await playTune(song.id, MALE, () => Promise.resolve())).toBe(true);
      expect(sent).not.toBeNull();
      // a syllable to each note: the n-th note is sung while the n-th syllable is lit
      const beat = 60 / song.bpm;
      const n = Math.min(5, song.phrases[0].length - 1);
      const start = song.phrases[0].slice(0, n).reduce((t, [, b]) => t + b * beat, 0.35);
      planned({ type: "planned", id: 1, t0: voice.clock - start - 0.01, end: 0 });
      tickSinging();
      expect(sing().at).toBe(n % sing().syllables.length);
      stopSinging();
    }
    sing().setTune("joyful");
    expect(sing().lyrics).toBe("my own words");
    // edited words are fitted to the song like any tune's
    sing().setTune(songs[0].id);
    sing().setLyrics("new words");
    expect(await playTune(songs[0].id, MALE, () => Promise.resolve())).toBe(true);
    stopSinging();
    engineStub.schedule = schedule;
    sing().setTune("dreamy");
    sing().setLyrics("Hello there");
  });

  test("Turkish lyrics: TR reads them and a tune sings them; a demo song is read as English, and the player's language comes back with a mood", async () => {
    const { TUNES } = await import("../src/song/tunes.ts");
    const { DEFAULT_LYRICS } = await import("../src/ui/singing.ts");
    voice = new WasmVoice(FS);
    const sing = useSing.getState;
    sing().setTune("joyful");
    sing().setLyrics(DEFAULT_LYRICS);
    // the opening words give way to Turkish's, and Turkish letters are read
    sing().setLang("tr");
    expect(sing().lyrics).toBe("Merhaba, ben havadan yapılmış bir sesim.");
    expect(sing().syllables.map((s) => s.text).slice(0, 5)).toEqual(["Mer", "ha", "ba", "ben", "ha"]);
    sing().setLyrics("çok güzel");
    expect(sing().syllables.map((s) => s.text)).toEqual(["çok", "gü", "zel"]);
    expect(await playTune("joyful", MALE, () => Promise.resolve())).toBe(true);
    expect(sing().syllables.map((s) => s.text)).toEqual(["çok", "gü", "zel"]);
    stopSinging();
    // a demo song in English brings its words, read as English
    const song = TUNES.find((t) => t.lyrics !== undefined && /^[ -~\s]*$/.test(t.lyrics))!;
    sing().setTune(song.id);
    expect(sing().lang).toBe("en");
    expect(sing().lyrics).toBe(song.lyrics!);
    sing().setTune("joyful");
    expect(sing().lang).toBe("tr");
    expect(sing().lyrics).toBe("çok güzel");
    sing().setLang("en");
    sing().setTune("dreamy");
    sing().setLyrics("Hello there");
  });

  test("the Tune menu lists the moods, then every song under its language; a Latin-script song sets the language, another script leaves it", async () => {
    const { TUNES, TUNE_MENU, SONG_LANG, isLatin } = await import("../src/song/tunes.ts");
    const { DEMO_SONGS } = await import("../src/wasm/engine.ts");
    const sing = useSing.getState;
    const byName = (n: string) => TUNES.find((t) => t.name === n)!;
    // each demo song's language is declared (a song added to the engine's catalog needs a line in
    // SONG_LANG), and every one the menu lists as a song has one
    for (const t of TUNES.filter((t) => t.lyrics !== undefined)) expect(SONG_LANG[t.name], t.name).toBeDefined();
    expect(Object.keys(SONG_LANG).every((n) => DEMO_SONGS.some((d) => d.name === n))).toBe(true);
    expect([byName("送别"), byName("さくら さくら"), byName("Ночной ветер"), byName("Daisy Bell")].map((t) => t.lang)).toEqual(["zh", "ja", "ru", "en"]);
    // these are what picking a song can set; the other scripts read themselves
    expect((["en", "tr", "es", "fi", "pl", "zh", "ja", "ko", "ru"] as const).filter((l) => isLatin(l))).toEqual(["en", "tr", "es", "fi", "pl"]);
    // every tune once: the moods first, then the songs, each language's together under its heading
    expect(TUNE_MENU.map((e) => e.tune.id).sort()).toEqual(TUNES.map((t) => t.id).sort());
    const groups = TUNE_MENU.map((e) => e.group).filter((g, i, a) => a.indexOf(g) === i);
    expect(groups[0]).toBe("Tunes, any words");
    for (const g of groups) {
      const at = TUNE_MENU.map((e, i) => (e.group === g ? i : -1)).filter((i) => i >= 0);
      expect(at[at.length - 1] - at[0] + 1, g).toBe(at.length);
    }
    expect(TUNE_MENU.filter((e) => e.group === "Tunes, any words").every((e) => e.tune.lang === undefined)).toBe(true);
    expect(TUNE_MENU.find((e) => e.tune.name === "送别")!.group).toBe("Songs in Mandarin");
    expect(TUNE_MENU.find((e) => e.tune.name === "Daisy Bell")!.group).toBe("Songs in English");
    // under TR, a song in Han script brings its words and leaves TR lit (Speak's language too)
    sing().setTune("joyful");
    sing().setLyrics("çok güzel");
    sing().setLang("tr");
    sing().setTune(byName("送别").id);
    expect(sing().lyrics).toBe(byName("送别").lyrics!);
    expect(sing().lang).toBe("tr");
    // a Latin-script song sets EN; a mood brings back the player's words and TR
    sing().setTune(byName("Daisy Bell").id);
    expect(sing().lang).toBe("en");
    sing().setTune("joyful");
    expect(sing().lyrics).toBe("çok güzel");
    expect(sing().lang).toBe("tr");
    sing().setLang("en");
    sing().setTune("dreamy");
    sing().setLyrics("Hello there");
  });

  test("after a demo song and a reload, a mood brings back the player's words and language", async () => {
    // a page load: the module again (its own store), over the storage the last one left
    const kept = new Map<string, string>();
    const at = [planned, rebuilt] as const;
    const had = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
    Object.defineProperty(globalThis, "localStorage", { configurable: true, value: { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) } });
    let n = 0;
    const load = async () => ((await import(`../src/ui/singing.ts?load=${++n}`)) as typeof import("../src/ui/singing.ts")).useSing.getState;
    try {
      const { TUNES } = await import("../src/song/tunes.ts");
      const [daisy, night] = ["Daisy Bell", "Ночной ветер"].map((n) => TUNES.find((t) => t.name === n)!);
      const first = await load();
      first().setLang("es");
      first().setLyrics("mis palabras");
      first().setTune(daisy.id);
      const second = await load();
      expect([second().tune, second().lang, second().lyrics]).toEqual([daisy.id, "en", daisy.lyrics!]);
      // another song after the reload doesn't take the first one's words for the player's
      second().setTune(night.id);
      const third = await load();
      third().setTune("joyful");
      expect([third().lang, third().lyrics]).toEqual(["es", "mis palabras"]);
      expect(JSON.parse(kept.get("chimera-sing")!).own).toBeNull();
      // a song's words cleared or typed over are the player's: the ones from before it don't return
      third().setTune(daisy.id);
      third().setLyrics("");
      third().setLyrics("nuevas");
      const fourth = await load();
      fourth().setTune("joyful");
      expect(fourth().lyrics).toBe("nuevas");
      expect(JSON.parse(kept.get("chimera-sing")!).own).toBeNull();
      fourth().setLyrics(daisy.lyrics!);
      fourth().setTune("dreamy");
      expect(fourth().lyrics).toBe(daisy.lyrics!);
      // a saved Polish song comes back; a language that isn't a name falls back to English
      kept.set("chimera-sing", JSON.stringify({ lyrics: "ręka", lang: "pl", tune: "joyful" }));
      const polish = await load();
      expect([polish().lang, polish().syllables.map((s) => s.text)]).toEqual(["pl", ["rę", "ka"]]);
      kept.set("chimera-sing", JSON.stringify({ lyrics: "ręka", lang: ["pl"], tune: "joyful" }));
      expect((await load())().lang).toBe("en");
      // odd or older storage: no words of the player's to bring back, the song's stay
      for (const own of [undefined, null, "x", { lyrics: 3, lang: "es" }, { lyrics: "a", lang: "toString" }]) {
        kept.set("chimera-sing", JSON.stringify({ lyrics: daisy.lyrics, lang: "en", tune: daisy.id, own }));
        const odd = await load();
        odd().setTune("joyful");
        expect([odd().lang, odd().lyrics]).toEqual(["en", daisy.lyrics!]);
      }
    } finally {
      if (had) Object.defineProperty(globalThis, "localStorage", had);
      else delete (globalThis as { localStorage?: unknown }).localStorage;
      [planned, rebuilt] = at;
    }
  });

  test("empty lyrics sing the tune on la, highlighting nothing", async () => {
    voice = new WasmVoice(FS);
    const sing = useSing.getState;
    sing().setLyrics("");
    expect(await playTune("somber", MALE, () => Promise.resolve())).toBe(true);
    planned({ type: "planned", id: 1, t0: voice.clock - 0.5, end: 0 });
    tickSinging();
    expect(sing().at).toBe(-1);
    stopSinging();
    sing().setLyrics("Hello there");
  });

  test("a quick next note drops the last one's breath-out; leaving Sing cancels a pending ending", () => {
    voice = new WasmVoice(FS);
    useSing.getState().setVibrato(0);
    useSing.getState().setLyrics("cat dog");
    run(0.05);
    singNoteOn(50, 96, MALE);
    run(0.4);
    singNoteOff(50, MALE); // "cat": its /t/ and the breath-out are scheduled
    expect(gesturesOf().some((g) => g.label === "exhale")).toBe(true);
    run(0.02);
    singNoteOn(52, 96, MALE); // "dog" straight after
    expect(gesturesOf().some((g) => g.label === "exhale")).toBe(false);
    const d = run(0.4);
    expect(Math.min(...d.late(d.voicing))).toBeGreaterThan(0.5);
    singNoteOff(52, MALE); // "dog": its /g/ ending is scheduled...
    run(0.01);
    stopSinging(); // ...and the mode changes at once
    run(0.06);
    // the cancelled ending's breath is gone (the note's own breath is at the end of its 70 ms fade)
    expect(breathNow()).toBeLessThan(0.01);
  });

  test("overlapping endings all stay owned: a stop cancels every one", () => {
    voice = new WasmVoice(FS);
    useSing.getState().setLyrics("cats dogs");
    run(0.05);
    singNoteOn(50, 96, MALE);
    run(0.3);
    singNoteOff(50, MALE); // "cats": /ts/ and breath-out
    run(0.01);
    singNoteOn(52, 96, MALE);
    run(0.03);
    singNoteOff(52, MALE); // "dogs" released quickly, while the /ts/ is still going
    run(0.01);
    stopSinging();
    run(0.08);
    expect(breathNow()).toBeLessThan(0.01);
  });
});

describe("keys pressed before the audio has started", () => {
  test("only the press still down sings, once, and not after the body changed", async () => {
    const { useStore } = await import("../src/ui/store.ts");
    voice = new WasmVoice(FS);
    useStore.setState({ started: false, mode: "play" });
    useStore.getState().setMode("sing");
    useSing.getState().setLyrics("one two three");
    let scheduled = 0;
    const sg = engineStub.scheduleGestures as typeof fakeEngine.scheduleGestures;
    engineStub.scheduleGestures = (gs: Gesture[], lead?: number) => (scheduled++, sg(gs, lead));
    const st = useStore.getState();
    // press, release and press again while audio starts: one note, one syllable
    st.noteOn(50);
    st.noteOff(50);
    st.noteOn(50);
    startAudio();
    await new Promise((r) => setTimeout(r, 0));
    await new Promise((r) => setTimeout(r, 0));
    expect(useStore.getState().started).toBe(true);
    expect(scheduled).toBe(1);
    expect(useSing.getState().cursor).toBe(1);
    useStore.getState().noteOff(50);

    // a press waiting for audio is dropped by a body change
    useStore.setState({ started: false });
    scheduled = 0;
    const before = useSing.getState().cursor;
    useStore.getState().noteOn(52);
    useStore.getState().setBody({ female: 1, child: 0 });
    startAudio();
    await new Promise((r) => setTimeout(r, 0));
    await new Promise((r) => setTimeout(r, 0));
    expect(scheduled).toBe(0);
    expect(useSing.getState().cursor).toBe(before);
    engineStub.scheduleGestures = sg;
  });
});

describe("settings that belong to one tab stay in it", () => {
  const sent: { source: Record<string, unknown>[]; artic: Record<string, unknown>[] } = { source: [], artic: [] };
  const recording = async () => {
    const { useStore } = await import("../src/ui/store.ts");
    const { beatReady } = await import("../src/wasm/engine.ts");
    engineStub.setSource = (v: Record<string, unknown>) => void sent.source.push(v);
    engineStub.setArtic = (v: Record<string, unknown>) => void sent.artic.push(v);
    useStore.setState({ mode: "play", started: true, body: MALE });
    useStore.getState().setSource({ voiced: true });
    sent.source.length = sent.artic.length = 0;
    return { st: useStore.getState, beatReady };
  };
  const done = () => {
    delete engineStub.setSource;
    delete engineStub.setArtic;
  };

  test("Play's Whisper doesn't make Speak or Sing voiceless, and Play whispers again on return", async () => {
    const { st } = await recording();
    st().setSource({ voiced: false });
    st().setMode("speak");
    expect(st().source.voiced).toBe(true);
    expect(sent.source.at(-1)).toEqual({ voiced: true });
    st().setMode("sing");
    expect(st().source.voiced).toBe(true);
    st().setMode("play");
    expect(st().source.voiced).toBe(false);
    expect(sent.source.at(-1)).toEqual({ voiced: false });
    done();
  });

  test("Whisper is kept through Bestiary and Beatbox too, and left alone when off", async () => {
    const { st } = await recording();
    st().setSource({ voiced: false });
    st().setMode("bestiary");
    st().setMode("beatbox");
    expect(st().source.voiced).toBe(true);
    st().setMode("play");
    expect(st().source.voiced).toBe(false);
    st().setSource({ voiced: true });
    sent.source.length = 0;
    st().setMode("speak");
    st().setMode("play");
    expect(st().source.voiced).toBe(true);
    expect(sent.source.filter((v) => "voiced" in v)).toEqual([]);
    done();
  });

  test("leaving Beatbox puts back the pose from before it", async () => {
    const { st, beatReady } = await recording();
    st().setArtic({ jaw: 0.9, lipAp: 1.2, lipProt: 0.3 }, false);
    const before = { ...st().artic };
    st().setMode("beatbox");
    const ready = beatReady(MALE);
    expect(st().artic.jaw).toBeCloseTo(ready.jaw!, 6);
    expect(st().artic.lipAp).toBeCloseTo(ready.lipAp!, 6);
    st().setMode("play");
    expect(st().artic).toEqual(before);
    expect(st().tipFree).toBe(false);
    expect(sent.artic.at(-1)).toEqual(before);
    done();
  });

  test("a pose dragged inside Beatbox doesn't follow the player out either", async () => {
    const { st } = await recording();
    st().setArtic({ jaw: 0.7, lipAp: 0.8 }, true);
    const before = { ...st().artic };
    st().setMode("beatbox");
    st().setArtic({ jaw: 0.2, tbY: 2 });
    st().setMode("speak");
    expect(st().artic).toEqual(before);
    done();
  });
});

describe("a main button pressed before the audio is up", () => {
  const store = async () => (await import("../src/ui/store.ts")).useStore;
  const failing = () => Promise.reject(new Error("no audio device"));

  test("Breathe breathes once the audio starts, but not in a tab switched to meanwhile", async () => {
    const useStore = await store();
    const st = useStore.getState;
    useStore.setState({ started: false, mode: "play", hold: false });
    let pending = st().toggleBreath();
    startAudio();
    await pending;
    expect(st().hold).toBe(true);
    st().setHold(false);
    // a tab switched to meanwhile (Sing breathes by itself: a held breath would drone), and away
    // and back again: the press belonged to the Play the player left
    for (const away of [["sing"], ["sing", "play"]] as const) {
      useStore.setState({ started: false, mode: "play", hold: false });
      pending = st().toggleBreath();
      for (const m of away) st().setMode(m);
      startAudio();
      await pending;
      expect(st().hold).toBe(false);
    }
  });

  test("a second press of Breathe while the audio starts turns it off again", async () => {
    const useStore = await store();
    const st = useStore.getState;
    useStore.setState({ started: false, mode: "bestiary", hold: false });
    const first = st().toggleBreath();
    const second = st().toggleBreath();
    startAudio();
    await Promise.all([first, second]);
    expect(st().hold).toBe(false);
    useStore.setState({ mode: "play" });
  });

  test("Speak says nothing if the tab or the body changed while the audio started or the dictionary loaded (an audio rebuilt meanwhile isn't a stop)", async () => {
    const useStore = await store();
    const { g2p, speakText, speakingNow } = await import("../src/ui/speech.ts");
    const st = useStore.getState;
    voice = new WasmVoice(FS);
    let scheduled = 0;
    const schedule = engineStub.schedule as typeof fakeEngine.schedule;
    // each plan its own id, as the engine gives them
    engineStub.schedule = (plan: { gestures: Gesture[] }) => (schedule(plan), ++scheduled);
    const load = g2p.load;
    const source = st().source;
    let loaded!: () => void;
    /** requests waiting for the dictionary now */
    let asked = 0;
    const loading = () => {
      const dictionary = new Promise<void>((r) => (loaded = r));
      g2p.load = () => (asked++, dictionary.then(() => void asked--));
    };
    const say = (ready?: () => Promise<void>, ipa = false) => speakText(ipa ? "həˈloʊ" : "Hello there.", { ipa, lang: "en", body: MALE, rate: 1, f0: 110 }, ready);

    // the dictionary still loading when the player leaves Speak, or picks another body in it
    for (const away of [() => st().setMode("sing"), () => st().setBody({ female: 1, child: 0 })]) {
      useStore.setState({ started: true, mode: "speak", body: MALE });
      loading();
      const waiting = say();
      await null; // past the audio (already up) and into the dictionary
      expect(asked).toBe(1);
      away();
      loaded();
      expect(await waiting).toBeNull();
    }
    // the audio still starting when the player leaves Speak (IPA: no dictionary to wait for after it)
    useStore.setState({ started: false, mode: "speak", body: MALE });
    let go!: () => void;
    const starting = say(() => new Promise<void>((r) => (go = r)), true);
    st().setMode("sing");
    go();
    expect(await starting).toBeNull();
    expect(scheduled).toBe(0);

    // left alone it speaks, once; a second press while the first waits is the one that speaks
    useStore.setState({ started: true, mode: "speak" });
    loading();
    const first = say();
    await null;
    expect(asked).toBe(1);
    const second = say();
    loaded();
    expect(await first).toBeNull();
    expect(await second).not.toBeNull();
    expect(scheduled).toBe(1);

    // the audio rebuilt lighter while the dictionary loads (a slow device does both): the player
    // stopped nothing, so it's said, on the new engine
    loading();
    const meanwhile = say();
    await null;
    expect(asked).toBe(1);
    rebuilt();
    loaded();
    expect(await meanwhile).not.toBeNull();
    expect(scheduled).toBe(2);
    expect(speakingNow()).toBe(true);
    // and a rebuild while it's said ends it, as before: the old engine's score is gone
    rebuilt();
    expect(speakingNow()).toBe(false);

    st().setMode("play");
    useStore.setState({ source });
    g2p.load = load;
    engineStub.schedule = schedule;
  });

  test("a failed start leaves Breathe off and the beat stopped, so the buttons offer a retry", async () => {
    const useStore = await store();
    const start = engineStub.start;
    engineStub.start = failing;
    useStore.setState({ started: false, mode: "play", hold: false });
    await useStore.getState().toggleBreath();
    expect(useStore.getState().hold).toBe(false);
    expect(useStore.getState().startError).toBe("no audio device");
    useStore.getState().setMode("beatbox");
    useStore.getState().setBeatPlaying(true);
    await new Promise((r) => setTimeout(r, 0));
    expect(useStore.getState().beat.playing).toBe(false);
    engineStub.start = start;
    useStore.setState({ startError: null });
  });
});

describe("voice presets (#184)", () => {
  test("a preset sets its body, tone and vibrato; Default voice puts the tone back and keeps the body; a hand edit is Custom", async () => {
    const { useStore } = await import("../src/ui/store.ts");
    const { chooseVoice, voiceChoiceOf, VOICE_PRESETS, DEFAULT_TONE } = await import("../src/ui/voices.ts");
    const { DEFAULT_VIBRATO } = await import("../src/ui/singing.ts");
    const st = () => useStore.getState();
    const now = () => voiceChoiceOf(st().body, st().register, st().source, useSing.getState().vibrato);
    st().setBody(MALE);
    chooseVoice("default");
    expect(now()).toBe("default");

    const child = VOICE_PRESETS.find((p) => p.id === "child1")!;
    chooseVoice("child1");
    expect(st().body).toEqual(child.body);
    for (const [k, v] of Object.entries(child.tone)) expect(st().source[k as keyof typeof child.tone]).toBe(v);
    expect(useSing.getState().vibrato).toBe(child.vibrato);
    expect(now()).toBe("child1");
    // pitch and breath pressure are not the preset's: they stay as the body set them
    expect(st().source.pressure).toBeGreaterThan(0);

    // edited by hand, it is no preset any more
    st().setSource({ breathiness: 0.5 });
    expect(now()).toBeNull();

    // Default voice: the app's tone and vibrato, on the body chosen
    chooseVoice("default");
    expect(st().body).toEqual(child.body);
    expect(st().source.breathiness).toBe(DEFAULT_TONE.breathiness);
    expect(useSing.getState().vibrato).toBe(DEFAULT_VIBRATO);
    expect(now()).toBe("default");

    st().setBody(MALE);
  });

  test("Female 1 shortens the tract; Male 1 sings a female body in the male register; the chips and Default voice drop both", async () => {
    const { useStore } = await import("../src/ui/store.ts");
    const { chooseVoice, voiceChoiceOf, VOICE_PRESETS } = await import("../src/ui/voices.ts");
    const { defaultF0, PRESETS } = await import("../src/ui/body.ts");
    const st = () => useStore.getState();
    const now = () => voiceChoiceOf(st().body, st().register, st().source, useSing.getState().vibrato);
    const preset = (id: string) => VOICE_PRESETS.find((p) => p.id === id)!;
    const bodies: unknown[] = [];
    engineStub.setBody = (b: unknown) => void bodies.push(b);

    chooseVoice("female1");
    expect(st().body).toEqual({ female: 1, child: 0, length: 0.877 });
    expect(bodies.at(-1)).toEqual(st().body); // the engine gets the length
    expect(st().register).toBeNull();
    expect(now()).toBe("female1");

    // Male 1: the plain female body, but the male register and pitch
    chooseVoice("male1");
    expect(st().body).toEqual(PRESETS.female);
    expect(st().register).toBe("male");
    expect(st().source.f0).toBe(defaultF0(PRESETS.male));
    expect(now()).toBe("male1");
    // the same body in its own register is not Male 1
    useStore.setState({ register: null });
    expect(now()).toBeNull();
    chooseVoice("male1");

    // a chip sets the body alone: own register and tract, and the tone left as it was → Custom
    st().setBody(PRESETS.female);
    expect(st().register).toBeNull();
    expect(now()).toBeNull();
    chooseVoice("female2");
    expect(st().body.length).toBe(preset("female2").body.length);
    st().setBody(PRESETS.female);
    expect(st().body.length).toBeUndefined();

    // Default voice from a shortened tract: the body's own length again
    chooseVoice("female2");
    chooseVoice("default");
    expect(st().body).toEqual(PRESETS.female);
    expect(now()).toBe("default");

    delete engineStub.setBody;
    st().setBody(MALE);
  });

  test("Male 1 lights Male; a chip leaves a preset for its body's default voice", async () => {
    const { useStore } = await import("../src/ui/store.ts");
    const { chooseBody, chooseVoice, voiceChoiceOf, voiceGroupOf } = await import("../src/ui/voices.ts");
    const { PRESETS } = await import("../src/ui/body.ts");
    const st = () => useStore.getState();
    const now = () => voiceChoiceOf(st().body, st().register, st().source, useSing.getState().vibrato);

    chooseBody("male");
    chooseVoice("default");
    chooseVoice("male1");
    expect(voiceGroupOf(st().body, now(), st().register)).toBe("male"); // on a female body
    // a knob turned on Male 1 keeps the Male chip lit
    st().setSource({ breathiness: 0.3 });
    expect(now()).toBeNull();
    expect(voiceGroupOf(st().body, now(), st().register)).toBe("male");
    // and the Male chip's Default voice is the male body, not Male 1's female one (review on #185)
    chooseVoice("default");
    expect(st().body).toEqual(PRESETS.male);
    expect(st().register).toBeNull();
    expect(now()).toBe("default");
    expect(voiceGroupOf(st().body, now(), st().register)).toBe("male");
    chooseVoice("male1");

    // to Female: her default voice
    chooseBody("female");
    expect(now()).toBe("default");
    expect(st().register).toBeNull();
    expect(voiceGroupOf(st().body, now())).toBe("female");
    chooseBody("child");

    // a tone of your own stays across a chip
    st().setSource({ breathiness: 0.55 });
    chooseBody("male");
    expect(st().source.breathiness).toBe(0.55);
    expect(now()).toBeNull();
    // a blend from the triangle lights no chip
    st().setBody({ female: 0.8, child: 0.1 });
    expect(voiceGroupOf(st().body, now())).toBeNull();

    st().setBody(PRESETS.male);
    chooseVoice("default");
  });

  test("the Voice menu: California is an accent on the voice chosen, and changes nothing else", async () => {
    const { useStore } = await import("../src/ui/store.ts");
    const { readAsEnglish, useSpeech } = await import("../src/ui/speech.ts");
    const { chooseBody, chooseVoice, pickVoice, voiceChoiceOf, voiceMenu } = await import("../src/ui/voices.ts");
    const { PRESETS } = await import("../src/ui/body.ts");
    const st = () => useStore.getState();
    const voice = () => ({ body: st().body, register: st().register, source: st().source, vibrato: useSing.getState().vibrato });
    const choice = () => voiceChoiceOf(st().body, st().register, st().source, useSing.getState().vibrato);
    const menu = (offered = true, speak = true) => voiceMenu({ choice: choice(), california: useSpeech.getState().california, offered, speak });
    const shown = (offered = true, speak = true) => {
      const m = menu(offered, speak);
      return m.options.find((o) => o.value === m.value)!.label;
    };
    const voices = ["default", "male1", "female1", "female2", "child1", "california"];

    // every voice is listed whichever body is chosen, a blend and a changed tone included
    for (const body of ["male", "female", "child"] as const) {
      chooseBody(body);
      expect(menu().options.map((o) => o.value)).toEqual(voices);
    }
    st().setBody({ female: 0.8, child: 0.1 });
    st().setSource({ breathiness: 0.55 });
    expect(menu().options.map((o) => o.value)).toEqual([...voices, "custom"]);
    chooseVoice("default");

    // on every voice: the accent goes on and off without touching it, and the menu names both
    for (const [id, label] of [["male1", "California · Male 1"], ["female1", "California · Female 1"], ["child1", "California · Child 1"], ["default", "California"]] as const) {
      pickVoice(id, true);
      const before = voice();
      pickVoice("california", true);
      expect(voice()).toEqual(before);
      expect(shown()).toBe(label);
      pickVoice(id, true);
      expect(useSpeech.getState().california).toBe(false);
      expect(voice()).toEqual(before);
      // Sing and Play show, and change, the voice alone
      pickVoice("california", true);
      expect(menu(false, false).value).toBe(id);
      pickVoice("female2", false);
      expect(shown()).toBe("California · Female 2");
    }

    // a tone of your own isn't hidden, and Custom takes the accent off it
    pickVoice("california", true);
    st().setSource({ breathiness: 0.55 });
    expect(shown()).toBe("California · Custom");
    expect(menu().options.at(-1)).toEqual({ value: "custom", label: "Custom", disabled: false });
    pickVoice("custom", true);
    expect(shown()).toBe("Custom");
    expect(st().source.breathiness).toBe(0.55);
    // and a body chip leaves a preset without leaving the accent
    pickVoice("female1", true);
    pickVoice("california", true);
    chooseBody("male");
    expect(st().body).toEqual(PRESETS.male);
    expect(shown()).toBe("California");

    // it is offered only for what it reads
    expect(menu(false).options.find((o) => o.value === "california")).toEqual({ value: "california", label: "California (English only)", disabled: true });
    expect(menu(false).value).toBe("default");
    expect(readAsEnglish("The blue bag.", "en", false)).toBe(true);
    expect(readAsEnglish("", "en", false)).toBe(true);
    expect(readAsEnglish("The blue bag.", "tr", false)).toBe(false);
    expect(readAsEnglish("ðə bˈlu bˈæɡ", "en", true)).toBe(false);
    expect(readAsEnglish("Say 你好 to them.", "en", false)).toBe(false);
    expect(readAsEnglish("nǐ hǎo", "en", false)).toBe(false);

    pickVoice("default", true);
  });

  test("a demo song follows the register, not the body", async () => {
    const { TUNES } = await import("../src/song/tunes.ts");
    const FEMALE = { female: 1, child: 0 };
    voice = new WasmVoice(FS);
    let sent: { gestures: Gesture[] } | null = null;
    const schedule = engineStub.schedule as typeof fakeEngine.schedule;
    engineStub.schedule = (plan: { gestures: Gesture[] }) => ((sent = plan), schedule(plan));
    const top = async (register?: "male") => {
      expect(await playTune("joyful", FEMALE, () => Promise.resolve(), {}, register)).toBe(true);
      stopSinging();
      return Math.max(...sent!.gestures.map((g) => g.targets.f0 ?? 0));
    };
    const tune = TUNES.find((t) => t.id === "joyful")!;
    const octaves = tune.octave.female - tune.octave.male;
    expect(octaves).toBeGreaterThan(0);
    expect((await top()) / (await top("male"))).toBeCloseTo(2 ** octaves, 2);
    engineStub.schedule = schedule;
  });
});
