/**
 * Words at the mouth: each spoken word's span in a speech plan, across diphthongs (planned as two
 * vowels) and phrase breaks.
 */
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";
import { initEngine } from "./harness.ts";

await initEngine();
const { EnglishG2P, planPhrases, tokenizeIpa } = await import("../src/wasm/engine.ts");
const { wordSpans } = await import("../src/ui/words.ts");
const { advanceTrail } = await import("../src/ui/mouthWords.ts");
const g2p = new EnglishG2P();
g2p.setDictionaryText(gunzipSync(readFileSync(new URL("../public/data/cmudict.txt.gz", import.meta.url))).toString());
const male = { female: 0, child: 0 };

describe("word spans", () => {
  test("California English keeps the live words on the connected pronunciation", () => {
    const text = "Wait, did you go home? I can meet you at the pool.";
    const plain = g2p.toPhrases(text);
    const [phrases, plan] = g2p.readCalifornia(text, { body: male, rate: 1.16, t0: 0.35 });
    const words = wordSpans(phrases, plan);
    expect(words.map((w) => w.text)).toEqual(plain.flatMap((p) => p.words!));
    const first = (ipa: string) => plan.segments.find((s) => s.ipa === ipa)!;
    // /d/ + /j/ share a single release on "did", and "go" still has both vowel targets.
    expect(words[1].t1).toBe(first("dʒ").t1);
    expect(words[2].t0).toBe(words[1].t1);
    expect(words[3].t1).toBe(first("u").t1);
    expect(words[4].t0).toBe(words[3].t1);
    expect(words[7].t1).toBe(first("tʃ").t1);
    expect(words[8].t0).toBe(words[7].t1);
    expect(words.at(-1)?.t1).toBe(plan.segments.at(-1)?.t1);
    expect(plan.gestures.some((g) => g.targets.contact)).toBe(true);
    expect(g2p.toPhrases(text)).toEqual(plain);
    const original = planPhrases(plain, { body: male, t0: 0, englishSpeech: true });
    expect(original.gestures.some((g) => g.targets.contact || g.targets.creak)).toBe(false);
  });

  test("the tap in what do you and the nasal in want to both end their own word", () => {
    const [phrases, plan] = g2p.readCalifornia("What do you want to do? I can do it if you want to.", { body: male, t0: 0 });
    const spans = wordSpans(phrases, plan);
    expect(spans.map((s) => s.text)).toEqual("what do you want to do i can do it if you want to".split(" "));
    const phones = (i: number) => {
      const { t0, t1 } = spans.at(i)!;
      return plan.segments.filter((s) => s.t0 >= t0 && s.t1 <= t1).map((s) => s.ipa).join("");
    };
    expect([0, 1, 2, 3, 4, 5].map(phones)).toEqual(["wʌ̟ɾ", "ə", "jə", "wɒn", "ə", "dʉ̟"]);
    expect([-2, -1].map(phones)).toEqual(["wɒnt", "u̟"]);
    for (const s of spans) expect(s.t1).toBeGreaterThan(s.t0);
  });

  test("a diphthong doesn't shift the words after it", () => {
    const phrases = g2p.toPhrases("I'll be here all week.");
    const plan = planPhrases(phrases, { body: male, t0: 0 });
    const words = wordSpans(phrases, plan);
    expect(words.map((w) => w.text)).toEqual(["i'll", "be", "here", "all", "week"]);
    // "I'll" is a, ɪ, ɫ in the plan: it ends where the ɫ ends, and "be" starts on the b
    const l = plan.segments.findIndex((s) => s.ipa === "ɫ");
    expect(words[0].t1).toBe(plan.segments[l].t1);
    expect(words[1].t0).toBe(plan.segments.find((s) => s.ipa === "b")!.t0);
    expect(words[4].t1).toBe(plan.segments[plan.segments.length - 1].t1);
    for (let i = 1; i < words.length; i++) expect(words[i].t0).toBeGreaterThanOrEqual(words[i - 1].t1 - 1e-9);
  });

  test("phrases follow one another, and IPA input is shown as IPA", () => {
    const phrases = [
      { segments: tokenizeIpa("haɪ ðɛə"), intonation: "statement" as const, pause: 0.3 },
      { segments: tokenizeIpa("goʊ"), intonation: "statement" as const, pause: 0.3 },
    ];
    const plan = planPhrases(phrases, { body: male, t0: 0 });
    const words = wordSpans(phrases, plan);
    expect(words.map((w) => w.text)).toEqual(["haɪ", "ðɛə", "goʊ"]);
    // the second phrase's word starts after the pause, on its own g
    expect(words[2].t0).toBe(plan.segments.find((s) => s.ipa === "g")!.t0);
    expect(words[2].t0).toBeGreaterThan(words[1].t1 + 0.2);
  });
});

describe("words said", () => {
  test("a token with no sound isn't a word, so the next word keeps its place", () => {
    const phrases = g2p.toPhrases("hello -- world");
    const ends = phrases.flatMap((p) => p.segments).filter((s) => s.wordEnd).length;
    expect(phrases.flatMap((p) => p.words)).toEqual(["hello", "world"]);
    expect(ends).toBe(2);
    const plan = planPhrases(phrases, { body: male, t0: 0 });
    expect(wordSpans(phrases, plan).map((w) => w.text)).toEqual(["hello", "world"]);
  });
});

describe("the trail at the mouth", () => {
  const word = (key: string) => ({ key, text: key });
  test("a word that comes back after a brief gap stays, a new one sends it off", () => {
    const t = { entries: [] as { word: { key: unknown; text: string }; left: number | null }[] };
    advanceTrail(t, word("a"), 0);
    advanceTrail(t, null, 0.02); // a frame between two notes of one syllable
    expect(t.entries[0].left).toBe(0.02);
    advanceTrail(t, word("a"), 0.04);
    expect(t.entries.map((e) => [e.word.key, e.left])).toEqual([["a", null]]);
    advanceTrail(t, word("b"), 0.1);
    expect(t.entries.map((e) => [e.word.key, e.left])).toEqual([["a", 0.1], ["b", null]]);
    // gone once it has flown off
    advanceTrail(t, word("b"), 1);
    expect(t.entries.map((e) => e.word.key)).toEqual(["b"]);
  });
});
