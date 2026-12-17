//! Regional vowel postures and trajectories, in the selected body.

use super::rhythm::tap_advance;
use crate::anatomy::human::{ArticKey, ArticPatch};
use crate::control::score::Gesture;
use crate::phonetics::planner::{PlanOptions, artic_targets, expand, is_vowel, vowel_artic};
use crate::phonetics::{Plan, Segment};

/// Context is restricted to one word, including for a GOOSE before a dark L and a THOUGHT
/// before R. An L or R across a word boundary must not steal the preceding word's vowel.
pub(super) fn regional_vowels(phones: &mut [Segment], word: &str) {
    for i in 0..phones.len() {
        let next = phones.get(i + 1).filter(|s| !s.component_start).map(|s| s.ipa.as_str());
        let prev = i.checked_sub(1).filter(|_| !phones[i].component_start).map(|j| phones[j].ipa.as_str());
        let sound = match phones[i].ipa.as_str() {
            "ɔ" if next == Some("ɹ") => "o",
            "ɑ" | "ɔ" if prev == Some("w") && next != Some("ɹ") => "ɒ",
            "ɑ" | "ɔ" if next != Some("ɹ") => "ɑ̹",
            // In a short “yeah” the tongue stays higher after /j/ and
            // relaxes toward the centre. Backing it as in “yak” gave “yah”.
            "æ" if word == "yeah" || matches!(next, Some("n" | "m" | "ŋ")) => "æ̝",
            "æ" if next != Some("ɹ") => "æ̠",
            "oʊ" if next != Some("ɫ") => "o̟ʊ",
            "u" if matches!(next, Some("ɫ" | "ɹ")) => continue,
            "u" if matches!(prev, Some("t" | "d" | "n" | "s" | "z")) => "ʉ̟",
            "u" => "u̟",
            "ʊ" if !matches!(next, Some("ɫ" | "ɹ")) => "ʊ̟",
            "ʌ" => "ʌ̟",
            "ɪ" if phones[i].stress == Some(1) && !matches!(next, Some("ɹ" | "ŋ" | "ɫ")) => "ɪ̞",
            "ɛ" if next != Some("ɹ") => "ɛ̞",
            _ => continue,
        };
        phones[i].ipa = sound.into();
    }
}

/// Interpolate these two tongue, jaw and lip configurations of the current body. The
/// fraction belongs to the second posture. Fronting keeps rounded lips on both endpoints.
pub(in crate::phonetics) fn blend(ipa: &str) -> Option<(&'static str, &'static str, f64)> {
    Some(match ipa {
        "ɑ̹" => ("ɑ", "ɒ", 0.72),
        "æ̝" => ("æ", "e", 0.17),
        "æ̠" => ("æ̞", "a", 0.70),
        "o̟" => ("o", "œ", 0.49),
        "ʉ̟" => ("u", "y", 0.90),
        "u̟" => ("u", "y", 0.69),
        // Advance the tongue with a small lip opening. Moving toward
        // open-mid /œ/ put F1 about 60 Hz too high in "good" and "put".
        "ʊ̟" => ("ʊ", "ø", 0.55),
        "ʌ̟" => ("ʌ", "ɐ", 0.80),
        "ɪ̞" => ("ɪ", "ɛ", 0.26),
        "ɛ̞" => ("ɛ", "æ̞", 0.17),
        _ => return None,
    })
}

pub(super) fn shape(plan: &mut Plan, input: &[Segment], opts: &PlanOptions, count: usize) {
    // Shared by GOOSE before a dark L and the end of GOAT. Set this
    // before shaping the glides so "coat" can move away from "cold".
    let back = vowel_artic("u̝", opts.body).expect("calibrated back u");
    let u = vowel_artic("u", opts.body).unwrap();
    let close = artic_targets(&ArticPatch::blend(&[(0.3, u), (0.7, back)]));
    for g in &mut plan.gestures[..count] {
        if g.label_str() == "u" {
            g.targets = close;
        }
    }
    glides(plan, input, opts);
    let mut extra = Vec::new();
    let speed = opts.rate.unwrap_or(1.).max(1.);
    use ArticKey::TbY;
    for g in &mut plan.gestures[..count] {
        match g.label_str() {
            // In San Francisco the nucleus of GOOSE moves forward, its glide stays
            // high and back (Hall-Lew, ICPhS 2011). Overlap two tongue and lip postures
            // inside the vowel. Don't add another syllable or move a word boundary.
            "u̟" | "ʉ̟" => {
                g.speed = Some(1.35);
                if let Some(y) = g.targets.get(TbY) {
                    g.targets.set(TbY, y + 0.07);
                }
                let d = g.t1 - g.t0;
                if d >= 0.070 / speed {
                    let mut tail = *g;
                    tail.t0 = g.t0 + 0.80 * d;
                    tail.ramp_in = 0.44 * d;
                    // Keep some of the fronting through the glide.
                    // A full return to the back target dropped F2
                    // below 1 kHz in the lower voice in "Malibu".
                    let start = vowel_artic(g.label_str(), opts.body).unwrap();
                    tail.targets = artic_targets(&ArticPatch::blend(&[(0.36, start), (0.64, back)]));
                    g.t1 = tail.t0 - tail.ramp_in;
                    g.ramp_out = tail.ramp_in;
                    extra.push(tail);
                }
            }
            "æ̠" => {
                // Oral TRAP opens towards [a] while the front of the
                // tongue draws back. A single averaged target left F2
                // stationary through almost the whole vowel of "bag".
                let front = vowel_artic("æ̞", opts.body).unwrap();
                let low = vowel_artic("a", opts.body).unwrap();
                g.targets = artic_targets(&ArticPatch::blend(&[(0.76, front), (0.24, low)]));
                let d = g.t1 - g.t0;
                if d > 0.040 / speed {
                    let mut tail = *g;
                    tail.t0 = g.t0 + 0.70 * d;
                    tail.t1 = g.t1 - 0.17 * d;
                    tail.ramp_in = 0.60 * d;
                    tail.ramp_out = 0.31 * d;
                    tail.strength = 4.5;
                    tail.targets = artic_targets(&low);
                    extra.push(tail);
                }
            }
            "æ̝" => {
                // Start raised, then relax towards the centre while
                // the mouth is still open. Just lowering the tongue
                // kept the vowel in "van" close to the one in "ten".
                if let Some(to) = vowel_artic("ɐ", opts.body) {
                    let d = g.t1 - g.t0;
                    extra.push(Gesture::new(g.t0 + 0.79 * d, g.t1, 0.55 * d, 0.025 / speed, 2.8, artic_targets(&to)).label("æ̝"));
                }
            }
            _ => {}
        }
    }

    // The isolated targets lift the larynx almost a centimetre going
    // from GOOSE to FLEECE. Keep the smaller excursion of connected
    // speech, including the second half of a moving vowel. The rounded
    // targets already have a long tract, especially before dark L.
    for g in plan.gestures[..count].iter_mut().chain(extra.iter_mut()) {
        if let Some(h) = g.targets.get(ArticKey::Larynx)
            && let Some(projection) = g.targets.get(ArticKey::LipProt)
        {
            let (height, lips) = connected(h, projection, g.targets.has(ArticKey::Jaw));
            g.targets.set(ArticKey::Larynx, height).set(ArticKey::LipProt, lips);
        }
    }
    transitions(&mut plan.gestures[..count], input, opts);
    plan.gestures.extend(extra);
}

// Give full vowel postures up to 1.6 mm more pharynx and 0.7 mm
// more lip projection. Ease off where the larynx is already low
// (/ɝ/) or the lips far forward (/u/). Leave the separate
// constriction of /w/ alone.
fn connected(h: f64, projection: f64, full: bool) -> (f64, f64) {
    let unrounded = 1. - (1.5 * projection).clamp(0., 1.);
    let height = h - 0.5 * h.max(0.) - 0.19 * unrounded;
    let room = if full { ((h + 0.92) * 1.9).clamp(0., 1.) } else { 0. };
    let forward = 0.07 * (1.4 - projection).clamp(0., 1.) * room;
    (height - 0.16 * room, projection + forward)
}

// A consonant starting from a vowel must start from the same height
// as that vowel. Using isolated /i/ lifted the larynx during "he goes".
pub(super) fn height(v: &ArticPatch) -> f64 {
    connected(v.get(ArticKey::Larynx).unwrap_or(0.), v.get(ArticKey::LipProt).unwrap_or(0.), true).0
}

// Motion between the two targets of PRICE, MOUTH, CHOICE and FACE. The
// tongue has inertia. Reaching past a lax offglide lets the voice approach it
// before a short word ends, while keeping the original word clock.
fn glides(plan: &mut Plan, input: &[Segment], o: &PlanOptions) {
    // The planner emits one vowel gesture for every vowel target, then the
    // consonants. Match to the original segment to leave hiatus alone.
    let mut vowels = plan.gestures.iter_mut();
    let mut j = 0;
    for (i, s) in input.iter().enumerate() {
        let first = &plan.segments[j];
        let count = expand(&s.ipa).map_or(1, <[_]>::len);
        j += count;
        if first.kind != "vowel" {
            continue;
        }
        let a = vowels.next().expect("planned vowel");
        debug_assert_eq!(first.t0, a.t0);
        if j > count && matches!(plan.segments[j - count - 1].ipa.as_str(), "h" | "ɦ") {
            let h = &plan.segments[j - count - 1];
            a.t0 -= 0.64 * (h.t1 - h.t0);
            a.ramp_in = 0.034 / o.rate.unwrap_or(1.0).max(1.0);
            if s.ipa == "ə" {
                a.targets.set(ArticKey::LipAp, 0.73).set(ArticKey::LipProt, 0.10).set(ArticKey::Jaw, 0.72);
            }
        }
        if count == 1 {
            // “Car” and “hard” were starting with spread lips and a
            // high second formant. Approach the curl from the same
            // open, slightly rounded posture as “cot”. Between vowels
            // the R already has its own early rounding gesture.
            if s.ipa == "ɑ"
                && s.word_end != Some(true)
                && plan.segments.get(j).is_some_and(|r| r.ipa == "ɹ")
                && !plan.segments.get(j + 1).is_some_and(|next| next.kind == "vowel")
            {
                a.targets = artic_targets(&vowel_artic("ɑ̹", o.body).unwrap());
            }
            // In “do you”, the tongue and lips are still partway
            // toward /u/ during the short, unstressed second vowel.
            // The D can be a tap shared with “what”.
            if s.ipa == "ə"
                && s.word_end == Some(true)
                && let [.., d, u, glide] = &input[..i]
                && matches!(d.ipa.as_str(), "d" | "ɾ")
                && matches!(u.ipa.as_str(), "ʊ̟" | "ə")
                && u.word_end == Some(true)
                && glide.ipa == "j"
            {
                let reduced = vowel_artic("ə", o.body).unwrap();
                let rounded = vowel_artic("u̟", o.body).unwrap();
                a.targets = artic_targets(&ArticPatch::blend(&[(0.46, reduced), (0.54, rounded)]));
            }
            // In “big” and “fig”, approach the velar closure from
            // higher up. The full KIT lowering here sounded like DRESS.
            // Keep the same duration and stay within the word.
            if s.ipa == "ɪ̞" && s.word_end != Some(true) && plan.segments.get(j).is_some_and(|next| next.ipa == "g") {
                let kit = vowel_artic("ɪ", o.body).unwrap();
                let fleece = vowel_artic("i", o.body).unwrap();
                a.targets = artic_targets(&ArticPatch::blend(&[(0.58, kit), (0.42, fleece)]));
            }
            if s.ipa == "i" {
                // FLEECE needs the constriction to survive into the following
                // consonant. The reference posture alone gave F1 ~470/380 Hz
                // in speech and shortened the contrast with KIT in e.g. "seat".
                for (key, delta) in [(ArticKey::TbY, 0.10), (ArticKey::Jaw, -0.08), (ArticKey::LipAp, -0.30)] {
                    if let Some(v) = a.targets.get(key) {
                        a.targets.set(key, v + delta);
                    }
                }
                a.speed = Some(1.30);
            }
            if j >= 2 && plan.segments[j - 2].ipa == "ɹ" && matches!(s.ipa.as_str(), "i" | "ɪ" | "ɪ̞") {
                a.speed = Some(1.55);
            }
            continue;
        }
        let z = vowels.next().expect("planned offglide");
        debug_assert_eq!(count, 2);
        let mix = |a: &str, b: &str, t: f64| {
            let u = vowel_artic(a, o.body).unwrap();
            let v = vowel_artic(b, o.body).unwrap();
            artic_targets(&ArticPatch::blend(&[(1.0 - t, u), (t, v)]))
        };
        let d = z.t1 - a.t0;
        let length = d * o.rate.unwrap_or(1.);
        match s.ipa.as_str() {
            "aɪ" => {
                // Give PRICE time to start low and back in "ride".
                // A quick "I" barely starts the same movement.
                let full = ((length - 0.076) / 0.070).clamp(0., 1.);
                let back = 0.16 + (1.22 - 0.16) * full;
                a.targets = if back < 1. { mix("a", "ɑ", back) } else { mix("ɑ", "ɒ", back - 1.) };
                z.targets = mix("ɪ", "i", 0.54);
            }
            "aʊ" => z.targets = mix("ʊ", "o", 0.61),
            "ɔɪ" => {
                // Hold the rounded back posture through the middle of
                // CHOICE. Leaving it early made “voice” sound like “vice”.
                a.targets = mix("ɔ", "o", 0.90);
                if let Some(x) = a.targets.get(ArticKey::TbX) {
                    a.targets.set(ArticKey::TbX, x - 0.20);
                }
                z.targets = mix("ɪ", "i", 0.16);
            }
            "eɪ" => a.targets = mix("e", "ɛ", 0.17),
            "o̟ʊ" => {
                // As the lips round in "coat", the tongue rises a little
                // and travels forward (Havenhill 2024, fig. 4). Going
                // all the way back to /u/ kept F2 falling into the T.
                // Leave a wider opening than for /u/ so "go to" has
                // time for a clear vowel before the tongue taps.
                use ArticKey::*;
                for (key, delta) in [(TbX, 0.20), (TbY, -0.19), (Jaw, 0.16), (Larynx, 0.21), (LipAp, 0.11)] {
                    if let Some(x) = z.targets.get(key) {
                        z.targets.set(key, x + delta);
                    }
                }
            }
            _ => continue,
        }
        let after_stop = j > count && matches!(plan.segments[j - count - 1].ipa.as_str(), "p" | "t" | "k");
        let (from, to) = if s.ipa == "aɪ" {
            let hold = 0.055 * ((length - 0.083) / 0.082).clamp(0., 1.);
            // In a fast "writing" or "might have", reach the offglide
            // early enough to bring the jaw up for the tap.
            let tap = plan.segments.get(j).is_some_and(|s| s.ipa == "ɾ");
            let advance = if tap { tap_advance(o.rate.unwrap_or(1.)) } else { 0. };
            (0.15 + hold - 0.11 * advance, 0.72 + hold - 0.44 * advance)
        } else if s.ipa == "ɔɪ" {
            (0.28, 0.87)
        } else if s.ipa == "o̟ʊ" {
            (0.12, 0.65)
        } else if s.ipa == "eɪ" && after_stop {
            // Don't leave the nucleus during the aspirated release.
            let short = ((0.175 - length) / 0.027).clamp(0., 1.);
            (0.15 + 0.13 * short, 0.72 + 0.07 * short)
        } else {
            (0.15, 0.72)
        };
        a.t1 = a.t0 + from * d;
        z.t0 = a.t0 + to * d;
        a.ramp_out = z.t0 - a.t1;
        z.ramp_in = a.ramp_out;
        a.speed = Some(1.30);
        z.speed = Some(1.30);
    }
}

/// Carry the vowel movement through a consonant. Cut into the long plateau
/// of the previous vowel and start the next one while the current one
/// still sounds. The constriction is a separate, stronger gesture.
fn transitions(vowels: &mut [Gesture], input: &[Segment], opts: &PlanOptions) {
    let mut iter = vowels.iter_mut();
    let mut last = None::<(&mut Gesture, bool, bool)>;
    let speed = opts.rate.unwrap_or(1.).max(1.);
    for (i, s) in input.iter().enumerate() {
        if !is_vowel(&s.ipa, opts.body) {
            continue;
        }
        // An alias such as ɚ → ɝ still owns just one target.
        let mut targets = iter.by_ref().take(expand(&s.ipa).map_or(1, <[_]>::len));
        let next = targets.next().expect("planned vowel");
        let front = matches!(s.ipa.as_str(), "i" | "ɪ" | "ɪ̞");
        let stop = input[i + 1..]
            .iter()
            .take_while(|p| !is_vowel(&p.ipa, opts.body))
            .any(|p| matches!(p.ipa.as_str(), "t" | "d" | "k" | "g" | "p" | "b" | "ɾ" | "tʃ" | "dʒ"));
        if let Some((prev, was_front, sealed)) = last {
            let gap = next.t0 - prev.t1;
            let old = prev.t1 - prev.t0;
            let new = next.t1 - next.t0;
            if gap >= -0.0001 && gap < 0.29 / speed {
                // In “see the view” the tongue started down halfway
                // through “see”. Stay high longer and start the lift
                // into a high front vowel sooner. Across a stop, leave
                // the full travel time. Raising the tongue early into
                // the seals in “keep going” compressed the trapped air.
                let leave = if was_front && !sealed { 0.13 } else { 0.45 };
                let mut start = prev.t1 - (leave * old).min(0.080 / speed);
                let end = if front && !sealed && !stop {
                    start = (start - 0.014 / speed).max(prev.t0);
                    next.t0 - (0.12 * new).min(0.028 / speed)
                } else {
                    next.t0 + (0.18 * new).min(0.046 / speed)
                };
                if end - start > 0.045 / speed {
                    prev.t1 = start;
                    next.t0 = end;
                    prev.ramp_out = end - start;
                    next.ramp_in = end - start;
                }
            }
        }
        last = match s.ipa.as_str() {
            "u̟" | "ʉ̟" | "æ̝" => None,
            _ => Some((targets.last().unwrap_or(next), front, stop)),
        };
    }
    debug_assert!(iter.next().is_none());
}
