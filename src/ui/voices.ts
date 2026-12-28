/**
 * Voice presets: a body (with its tract's length and the register it sings in) and the tone
 * controls the app already has (Pressed, Breathy, Bright, Rough, the vibrato's rate and Sing's
 * vibrato depth), set together from one menu. They are everyday voices to pick from, not
 * imitations of anyone (#184). California is in the same menu but is a reading, not a body or a
 * tone: the accent Speak says English text in (docs/california.md), on whichever voice is chosen.
 */
import { DEFAULT_SOURCE, type VoiceSource } from "../wasm/engine.ts";
import { inPlugin } from "../audio/pluginBridge.ts";
import type { BodyName } from "../worklet/protocol.ts";
import { presetOf, PRESETS, sameBody, tractLength, type BodyMix } from "./body.ts";
import { useStore } from "./store.ts";
import { DEFAULT_VIBRATO, useSing } from "./singing.ts";
import { useSpeech } from "./speech.ts";

/** The source values a preset sets; the rest (pitch, breath pressure, glide, fry) stay as they are. */
export type PresetTone = Pick<VoiceSource, "tension" | "breathiness" | "brightness" | "roughness" | "vibratoRate">;

export interface VoicePreset {
  id: string;
  label: string;
  /** the body chip it lights (Male 1 sings on a female body, but it is a male voice) */
  group: BodyName;
  /** what it is made of: the menu's tooltip */
  note: string;
  body: BodyMix;
  /** the register it sings in, when it isn't its body's own */
  register?: BodyName;
  tone: PresetTone;
  /** Sing's vibrato depth on held vowels (cents) */
  vibrato: number;
}

const TONE_KEYS = ["tension", "breathiness", "brightness", "roughness", "vibratoRate"] as const;

/** The app's own tone: what the body presets sing with. */
export const DEFAULT_TONE: PresetTone = {
  tension: DEFAULT_SOURCE.tension,
  breathiness: DEFAULT_SOURCE.breathiness,
  brightness: DEFAULT_SOURCE.brightness,
  roughness: DEFAULT_SOURCE.roughness,
  vibratoRate: DEFAULT_SOURCE.vibratoRate,
};

/**
 * Male 1 and the two female voices started from a fit of the engine to singers in ACE-Opencpop
 * (Shi et al., "Singing Voice Data Scaling-up: An Introduction to ACE-Opencpop and ACE-KiSing",
 * Interspeech 2024), then were adjusted by ear: roughness back to 0.1 and tension at most 0.6,
 * where the fit crackled. Only these aggregate numbers come from it. Child 1 is by ear alone: there
 * is no child singing data to fit.
 */
export const VOICE_PRESETS: readonly VoicePreset[] = [
  {
    id: "male1",
    label: "Male 1",
    group: "male",
    note: "Female body, male register · clear, full vibrato",
    // the fit's sound comes from the female folds; a male body with the same tract sounded otherwise
    body: PRESETS.female,
    register: "male",
    tone: { tension: 0.5, breathiness: 0.05, brightness: 0.35, roughness: 0.1, vibratoRate: 6.15 },
    vibrato: 27.5,
  },
  {
    id: "female1",
    label: "Female 1",
    group: "female",
    note: "Female body, shorter tract · breathy, light vibrato",
    body: { ...PRESETS.female, length: 0.877 },
    tone: { tension: 0.6, breathiness: 0.8, brightness: 0.4, roughness: 0.1, vibratoRate: 6.1 },
    vibrato: 10,
  },
  {
    id: "female2",
    label: "Female 2",
    group: "female",
    note: "Female body, short tract · clear, bright",
    body: { ...PRESETS.female, length: 0.818 },
    tone: { tension: 0.31, breathiness: 0, brightness: 0.6, roughness: 0.1, vibratoRate: 5.9 },
    vibrato: 20,
  },
  {
    id: "child1",
    label: "Child 1",
    group: "child",
    note: "Child body · a little breath, no vibrato",
    body: PRESETS.child,
    tone: { tension: 0.5, breathiness: 0.2, brightness: 0.3, roughness: 0.05, vibratoRate: 6 },
    vibrato: 0,
  },
];

/** The menu's entries: the body's own tone first, then the presets. */
export type VoiceChoice = "default" | (typeof VOICE_PRESETS)[number]["id"];

/** What the menu's tooltip says of each choice, and of a voice changed by hand (Custom). */
const DEFAULT_NOTE = "The app's own tone, on the body chosen";
const CUSTOM_NOTE = "Changed by hand · pick a voice to start again";
const CALIFORNIA_NOTE = "American accent";

const near = (a: number, b: number) => Math.abs(a - b) < 1e-6;
const sameTone = (s: PresetTone, t: PresetTone) => TONE_KEYS.every((k) => near(s[k], t[k]));

/**
 * Which entry the voice is now: a preset, the body's own tone ("default"), or null (Custom: a
 * control, the body or the register changed by hand).
 */
export function voiceChoiceOf(body: BodyMix, register: BodyName | null, source: PresetTone, vibrato: number): VoiceChoice | null {
  for (const p of VOICE_PRESETS) {
    if (sameBody(body, p.body) && register === (p.register ?? null) && sameTone(source, p.tone) && near(vibrato, p.vibrato)) return p.id;
  }
  const plain = register === null && tractLength(body) === 1;
  return plain && sameTone(source, DEFAULT_TONE) && near(vibrato, DEFAULT_VIBRATO) ? "default" : null;
}

/**
 * The body chip that is lit: a preset's group (Male 1 lights Male), else the register a preset
 * left (Male 1 with a knob turned is still a male voice), else the body when it is exactly one of
 * the three (a blend from the triangle lights none).
 */
export function voiceGroupOf(body: BodyMix, choice: VoiceChoice | null, register: BodyName | null = null): BodyName | null {
  return VOICE_PRESETS.find((p) => p.id === choice)?.group ?? register ?? presetOf(body);
}

/**
 * A body chip: that body, in its own register and tract. Leaving a preset goes to the new body's
 * default voice (another body's preset tone would read as Custom); a tone of your own stays.
 */
export function chooseBody(name: BodyName): void {
  const st = useStore.getState();
  const wasPreset = VOICE_PRESETS.some((p) => p.id === voiceChoiceOf(st.body, st.register, st.source, useSing.getState().vibrato));
  st.setBody(PRESETS[name]);
  if (wasPreset) chooseVoice("default");
}

/**
 * Pick a voice: a preset sets its body, register, tone and vibrato (rebuilding the voice only if
 * the body or register changes); "default" puts the tone and vibrato back on the body chosen,
 * at its own tract length and register. Under a register a preset left (Male 1 sings on a female
 * body), the body chosen is that register's: the Male chip's Default voice is the male body.
 */
export function chooseVoice(id: VoiceChoice): void {
  const p = VOICE_PRESETS.find((v) => v.id === id);
  const st = useStore.getState();
  const body = p ? p.body : st.register ? PRESETS[st.register] : { female: st.body.female, child: st.body.child };
  const register = p?.register ?? null;
  if (!sameBody(st.body, body) || st.register !== register) st.setBody(body, register);
  useStore.getState().setSource(p ? p.tone : DEFAULT_TONE);
  useSing.getState().setVibrato(p ? p.vibrato : DEFAULT_VIBRATO);
}

/** What the Voice menu lists: the voices, the accent, and a voice changed by hand. */
export type VoiceItem = VoiceChoice | "california" | "custom";

/**
 * The Voice menu: every voice, whichever body chip is lit (listing only the lit chip's hid most of
 * them), then California. The accent is worn by a voice, so with it on the entry names both
 * ("California · Female 1"); where Speak doesn't read California (`offered`) it is greyed out and
 * the menu shows the voice alone. The plugin has no presets (its bridge carries no tract length or
 * register), and its tone is the host's parameters.
 */
export function voiceMenu(o: { choice: VoiceChoice | null; california: boolean; offered: boolean; speak: boolean }): {
  value: VoiceItem;
  options: { value: VoiceItem; label: string; disabled?: boolean }[];
  note: string;
} {
  const accent = o.california && o.offered;
  const preset = VOICE_PRESETS.find((p) => p.id === o.choice);
  const worn = o.choice === null ? "Custom" : preset?.label;
  // the plugin's tone is the host's: its menu says nothing of it
  const note = inPlugin ? "" : o.choice === null ? CUSTOM_NOTE : preset?.note ?? DEFAULT_NOTE;
  const options: { value: VoiceItem; label: string; disabled?: boolean }[] = [
    { value: "default", label: "Default voice" },
    ...(inPlugin ? [] : VOICE_PRESETS.map((p) => ({ value: p.id, label: p.label }))),
    { value: "california", label: !o.speak ? "California (Speak only)" : !o.offered ? "California (English only)" : worn ? `California · ${worn}` : "California", disabled: !o.offered },
  ];
  // with the accent on it is a way back to the same voice without it
  if (o.choice === null) options.push({ value: "custom", label: "Custom", disabled: !accent });
  return { value: accent ? "california" : o.choice ?? "custom", options, note: [accent && CALIFORNIA_NOTE, note].filter(Boolean).join(" · ") };
}

/**
 * Pick from that menu. California only turns the accent on: the voice under it is Sing's and
 * Play's too. A voice picked where the accent is offered turns it off; elsewhere the accent isn't
 * on show, so Speak keeps it.
 */
export function pickVoice(item: VoiceItem, offered: boolean): void {
  if (offered) useSpeech.getState().edit({ california: item === "california" });
  if (item !== "california" && item !== "custom" && !inPlugin) chooseVoice(item);
}
