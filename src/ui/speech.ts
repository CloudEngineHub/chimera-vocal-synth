/**
 * Main-thread speech planning: text/IPA → phrases → gestural plan → worklet. In the plugin Rust plans
 * and plays, and this follows what it says (docs/plugin.md, "Speak").
 */
import { create } from "zustand";
import { inPlugin } from "../audio/pluginBridge.ts";
import type { BodyMix } from "../wasm/types.ts";
import { EnglishG2P, MandarinLexicon, hasHan, isMandarinText, speakPhrases as readText, type DialectPreset, type Lang, type Phrase } from "../wasm/engine.ts";
import { tokenizeIpa } from "../wasm/engine.ts";
import { planPhrases, type Plan, type Segment } from "../wasm/engine.ts";
import { engine } from "../audio/AudioEngine.ts";
import type { Gesture } from "../wasm/types.ts";
import { ipaPhraseTexts } from "./skipped.ts";
import { wordSpans, type WordSpan } from "./words.ts";

export const g2p = new EnglishG2P();
/** the Mandarin front end's lexicon, loaded when lyrics first have Han characters */
export const zh = new MandarinLexicon();

interface SpeechState {
  text: string;
  /** the text is IPA */
  ipa: boolean;
  /** Only applies to English text, never the IPA pad or songs. */
  california: boolean;
  /** A direct listening link opens Speak in English, even over a saved song in another language, until a language is picked or Speak is left. */
  openInEnglish: boolean;
  rate: number;
  /** in the plugin: the lines a note says, and the next one */
  lines: string[];
  cursor: number;
  edit: (e: { text?: string; ipa?: boolean; california?: boolean; rate?: number }) => void;
  setCursor: (i: number) => void;
}

export const useSpeech = create<SpeechState>((set) => ({
  text: "Hello. Can you hear me?",
  ipa: false,
  california: false,
  openInEnglish: false,
  rate: 1,
  lines: [],
  cursor: 0,
  edit: (e) => {
    set(e);
    if (inPlugin) engine.pluginSpeech(e);
  },
  setCursor: (i) => {
    set({ cursor: i });
    engine.pluginSpeechCursor(i);
  },
}));

/**
 * Whether all of the text is read as English, so California applies: not IPA, not another language's
 * chip, and in the browser no Mandarin in it (the plugin's Rust reads such text as English).
 */
export function readAsEnglish(text: string, lang: Lang, ipa: boolean): boolean {
  return !ipa && lang === "en" && (inPlugin || !isMandarinText(text, lang));
}

export interface SpokenPlan {
  plan: Plan;
  /** worklet-clock offset of the plan's time 0 (set when the worklet confirms) */
  offset: number | null;
  id: number;
  transcription: string;
  /** each word's span in the plan */
  words: WordSpan[];
}

let current: SpokenPlan | null = null;
/** the plan a stop cut short: its words are no longer being said */
let cutId = -1;
/**
 * bumped by every stop by the player and every new request: text still waiting for audio or the
 * dictionary then gives up (the audio rebuilt lighter isn't a stop: see `cutSpeech`)
 */
let speakToken = 0;
const listeners = new Set<(p: SpokenPlan | null) => void>();
engine.onPlanned((m) => {
  if (current && m.id === current.id) {
    current = { ...current, offset: m.t0 };
    for (const l of listeners) l(current);
  }
});

export function onPlan(l: (p: SpokenPlan | null) => void): () => void {
  listeners.add(l);
  return () => listeners.delete(l);
}

export function currentPlan(): SpokenPlan | null {
  return current;
}

export function ipaToPhrases(text: string): Phrase[] {
  return ipaPhraseTexts(text).map((p) => ({ segments: tokenizeIpa(p), intonation: "statement" as const, pause: 0.3, words: [] }));
}

export function transcribe(phrases: { segments: Segment[]; intonation?: string }[]): string {
  return phrases.map((p) => p.segments.map((s) => (s.stress === 1 ? "ˈ" : s.stress === 2 ? "ˌ" : "") + s.ipa + (s.wordEnd ? " " : "")).join("").trim() + (p.intonation === "question" ? "?" : "")).join(" | ");
}

export function speakPhrases(phrases: { segments: Segment[]; intonation?: "statement" | "question" | "flat"; pause?: number; words?: string[] }[], o: { body: BodyMix; rate: number; f0: number; englishSpeech?: boolean; lang?: Lang }): SpokenPlan {
  return playPlan(phrases, planPhrases(phrases, { ...o, t0: 0 }));
}

function playPlan(phrases: { segments: Segment[]; intonation?: string; words?: string[] }[], plan: Plan): SpokenPlan {
  const id = engine.schedule({ gestures: plan.gestures.map((g: Gesture) => ({ ...g, targets: { ...g.targets } })), segments: plan.segments, end: plan.end });
  current = { plan, offset: null, id, transcription: transcribe(phrases), words: wordSpans(phrases, plan) };
  for (const l of listeners) l(current);
  return current;
}

/**
 * Say text: IPA, or words split into script runs, each read by its reader (Han characters and
 * lines of toned pinyin as Mandarin, other Latin words as `lang`, English unless said), after
 * `ready` (e.g. audio startup) resolves. Says nothing (null) if stopped meanwhile (the tab or the
 * body changing) or asked to say something else; a rebuild of the audio done meanwhile doesn't
 * stop it.
 */
export async function speakText(text: string, o: { ipa: boolean; california?: boolean; lang?: Lang; dialect?: DialectPreset; body: BodyMix; rate: number; f0: number }, ready?: () => Promise<void>): Promise<SpokenPlan | null> {
  const token = ++speakToken;
  await ready?.();
  if (token !== speakToken || !text.trim()) return null;
  const lang = o.lang ?? "en";
  let phrases: Phrase[];
  // with Mandarin in it, English words carry English speech's rules on their own segments, and the
  // rest of the plan is not English
  let mandarin = false;
  if (o.ipa) phrases = ipaToPhrases(text);
  else {
    mandarin = isMandarinText(text, lang);
    // the dictionary unavailable, the letter-to-sound rules still work; the lexicon unavailable,
    // Han characters aren't said
    await Promise.all([lang === "en" || mandarin ? g2p.load().catch(() => {}) : null, mandarin && hasHan(text) ? zh.load().catch(() => {}) : null]);
    // stopped or replaced while the dictionaries loaded (the first time, a download)
    if (token !== speakToken) return null;
    // California reads English text on its own; text with Mandarin in it keeps the mixed reader
    if (o.california && readAsEnglish(text, lang, o.ipa)) {
      const [spoken, plan] = g2p.readCalifornia(text, { body: o.body, f0: o.f0, rate: o.rate, t0: 0 });
      return spoken.length ? playPlan(spoken, plan) : null;
    }
    phrases = readText(text, lang, o.dialect);
  }
  if (!phrases.length) return null;
  return speakPhrases(phrases, { ...o, englishSpeech: o.ipa || (!mandarin && lang === "en"), lang });
}

/** The player stops speech (Stop, the tab, the body): what is being said, and text still waiting. */
export function stopSpeaking(): void {
  speakToken++;
  cutSpeech();
}

/**
 * What the engine is saying ends, but text still waiting is said after all: the audio rebuilt
 * lighter (an overloaded device) took the old engine's score, and the player stopped nothing.
 */
export function cutSpeech(): void {
  engine.stopSpeech();
  if (current) cutId = current.id;
}

/** Whether an utterance is sounding: scheduled (or waiting for the worklet) and not over or stopped. */
export function speakingNow(): boolean {
  const p = current;
  if (!p || p.id === cutId) return false;
  const t = engine.voiceClock();
  if (p.offset === null || t === null) return true;
  return t - p.offset < p.plan.end;
}

/** The word being spoken now (null between words and once the speech is over or stopped). */
export function spokenWordNow(): { key: string; text: string } | null {
  const p = current;
  const t = engine.voiceClock();
  if (!p || p.offset === null || t === null || p.id === cutId) return null;
  const pt = t - p.offset;
  const i = p.words.findIndex((w) => pt >= w.t0 && pt < w.t1 + 0.05);
  return i < 0 ? null : { key: `${p.id}:${i}`, text: p.words[i].text };
}

// ---- in the plugin: what Rust is saying

/** `spokenLine` values: bridge's NOT_SPEAKING and SAYING_PAD. */
const NOT_SPEAKING = -1, SAYING_PAD = -2;
let spokenSerial = -1;

/** Rust's spoken serial changed: fetch that plan, unless it has been replaced since it started. */
export async function followSpoken(serial: number, line: number, generation: number, t0: number): Promise<void> {
  if (serial === spokenSerial) return;
  spokenSerial = serial;
  // what was sounding has stopped, whether or not the reply below is usable
  if (current) cutId = current.id;
  if (line === NOT_SPEAKING) return;
  const r = await fetch(line === SAYING_PAD ? "/speech/pad" : `/speech/${line}`, { cache: "no-store" });
  if (!r.ok) return;
  const got = (await r.json()) as { generation: number; phrases: Phrase[]; plan: Plan };
  // a plan from another generation isn't what's sounding, and another line may have started by now
  if (got.generation !== generation || serial !== spokenSerial) return;
  current = { plan: got.plan, offset: t0, id: serial, transcription: transcribe(got.phrases), words: wordSpans(got.phrases, got.plan) };
  for (const l of listeners) l(current);
}
