//! Select the pitch accent and adjust the clock while syllables are still
//! whole. A glide is one possible accent even when it spans two targets.

use super::Boundary;
use crate::anatomy::human::BodyMix;
use crate::phonetics::Segment;
use crate::phonetics::english::Phrase;
use crate::phonetics::planner::is_vowel;

/// Pick a main accent from the lexically stressed syllables. A light verb is usually
/// a lead-in to a heavier word ("grab COFFEE", "got a new JOB"). A question still
/// needs time for the rise at the end. This is a phrasing heuristic, not a parser.
pub(super) fn phrasing(phrase: &mut Phrase, body: BodyMix, tone: Boundary) -> usize {
    let segments = &mut phrase.segments;
    let mut syllables = Vec::new();
    let mut word = 0;
    for (i, s) in segments.iter().enumerate() {
        if is_vowel(&s.ipa, body) {
            syllables.push((i, word));
        }
        if s.word_end == Some(true) {
            word += 1;
        }
    }
    let count = syllables.len();
    if count == 0 {
        return 0;
    }
    let last = syllables.iter().rposition(|&(i, _)| segments[i].stress == Some(1)).unwrap_or(count - 1);
    let focus = choose(segments, &phrase.words, &syllables, last, tone);
    let key = syllables[focus].0;
    accent_time(segments, body, key, syllables[last].0, count);
    word_time(segments, &phrase.words, body, tone, key, count);
    reductions(segments, &phrase.words, body, tone);
    focus
}

fn prominence(words: &[String], i: usize) -> f64 {
    let medial = i > 0 && i + 1 < words.len();
    match words[i].as_str() {
        // Most occurrences of “really” within a turn in Santa Barbara
        // speech have little pitch movement. Leave room for “really
        // GLAD” and “really GOOD”. Keep the full accent in “Really?”.
        "really" if medial => -0.46,
        // Leave the accent for the following verb in “trying to THINK”.
        "trying" if super::words::trying_to(words, i) => -0.24,
        "totally" if medial => 0.74,
        "actually" | "seriously" | "literally" | "definitely" | "honestly" if medial => 0.65,
        // The dictionary stresses even very common particles and
        // prepositions. Leave the main accent for a neighbouring word.
        "after" | "before" | "until" | "over" | "under" | "near" | "next" | "when" | "where" | "which" | "who" | "what"
        | "why" | "as" | "about" | "around" | "across" | "between" | "up" | "out" | "down" | "off" | "into" | "through"
        | "while" | "then" | "if" => -0.46,
        "just" | "little" | "pretty" | "gonna" | "kinda" | "take" | "took" | "such" | "thing" | "one" => -0.145,
        "get" | "go" | "grab" | "grabbed" | "did" | "put" | "want" | "come" | "came" | "got" | "went" | "say" | "see"
        | "think" | "like" | "said" | "that" | "i'll" | "i'm" | "it's" | "that's" | "there" | "here" => -0.24,
        "always" | "really" | "very" | "totally" | "never" | "still" => 0.09,
        _ => 0.0,
    }
}

fn choose(segments: &[Segment], words: &[String], syllables: &[(usize, usize)], last: usize, tone: Boundary) -> usize {
    let count = syllables.len();
    let mut focus = last;
    let mut best = f64::NEG_INFINITY;
    for (j, &(i, w)) in syllables.iter().enumerate() {
        if segments[i].stress != Some(1) {
            continue;
        }
        let pos = (j as f64 + 0.5) / count as f64;
        let weight = prominence(words, w);
        let edge = if j != last {
            0.
        } else {
            match tone {
                Boundary::Lead | Boundary::Offer | Boundary::Question | Boundary::Continue(_) => -0.31,
                Boundary::Emphasis => 0.26,
                _ => 0.0,
            }
        };
        let aim = match tone {
            Boundary::Wh => 0.23,
            Boundary::Question => 0.49,
            Boundary::Emphasis => 0.59,
            Boundary::Continue(_) | Boundary::Lead | Boundary::Offer => 0.34,
            _ => 0.386,
        };
        let open = if w == 0
            && j == 0
            && matches!(words[0].as_str(), "get" | "go" | "take" | "put" | "make" | "look" | "come" | "give" | "tell" | "keep")
        {
            0.54
        } else {
            0.
        };
        let score = weight + edge + open - (pos - aim).abs();
        if score > best {
            best = score;
            focus = j;
        }
    }
    focus
}

fn accent_time(segments: &mut [Segment], body: BodyMix, key: usize, end: usize, count: usize) {
    // Gather speed on the way into the accent, then give the last syllable
    // room to finish. Keep the explicit durations of taps and stop releases.
    for (i, s) in segments.iter_mut().enumerate() {
        if s.dur.is_some() {
            continue;
        }
        let stressed = s.stress == Some(1);
        let k = if is_vowel(&s.ipa, body) {
            if i == key {
                if i < end { 1.058 } else { 1.15 }
            } else if i >= end {
                if stressed { 0.97 } else { 1.06 }
            } else if matches!(s.ipa.as_str(), "ə" | "ɚ" | "ɝ") {
                1.
            } else if count <= 2 {
                1.02
            } else if i < key {
                if stressed { 0.90 } else { 0.91 }
            } else {
                if stressed { 0.91 } else { 0.96 }
            }
        } else if i >= end || matches!(s.ipa.as_str(), "ɾ" | "ɹ" | "ɫ" | "l") {
            1.0
        } else if i < key {
            0.94
        } else {
            0.95
        };
        s.length = Some(k * s.length.unwrap_or(1.));
    }
}

fn word_time(segments: &mut [Segment], words: &[String], body: BodyMix, tone: Boundary, key: usize, count: usize) {
    let mut j = 0;
    for (i, phones) in segments.split_inclusive_mut(|s| s.word_end == Some(true)).enumerate() {
        let start = j;
        j += phones.len();
        if (start..j).contains(&key) {
            continue;
        }
        if i + 1 == words.len() {
            // A trailing pronoun is often very short ("call me").
            let pronoun = matches!(words[i].as_str(), "you" | "me" | "it" | "her" | "them" | "him");
            let factor = if pronoun {
                0.81
            } else if tone == Boundary::Question {
                1.0
            } else if count <= 5 {
                0.916
            } else {
                0.96
            };
            for p in phones {
                if is_vowel(&p.ipa, body) && p.dur.is_none() {
                    p.length = Some(factor * p.length.unwrap_or(1.));
                }
            }
            continue;
        }
        let strong = phones.iter().any(|s| s.stress == Some(1));
        let mut gain = if i == 0 && tone != Boundary::Question {
            0.907
        } else if j <= key {
            0.967
        } else {
            1.0
        };
        if !strong {
            gain *= 0.962;
        }
        // Take less time over the subject and its auxiliary. Preserve
        // the start of a question, particularly "can" and "do".
        if i == 0 && tone != Boundary::Question && matches!(words[i].as_str(), "i" | "he" | "she" | "we" | "it" | "you" | "my") {
            gain *= 0.81;
        }
        if i == 1
            && matches!(words[0].as_str(), "i" | "he" | "she" | "we" | "they" | "it" | "you")
            && matches!(words[1].as_str(), "would" | "will" | "was" | "were" | "gonna" | "wanna" | "gotta")
        {
            gain *= 0.86;
        }
        for p in phones {
            if let Some(t) = p.dur {
                p.dur = Some(t * (0.3 + 0.7 * gain));
            } else {
                p.length = Some(gain * p.length.unwrap_or(1.));
            }
        }
    }
}

fn reductions(segments: &mut [Segment], words: &[String], body: BodyMix, tone: Boundary) {
    for i in 1..segments.len() {
        if matches!(segments[i].ipa.as_str(), "p" | "t" | "k" | "f" | "s" | "ʃ" | "θ" | "tʃ")
            && segments[i - 1].stress == Some(1)
            && is_vowel(&segments[i - 1].ipa, body)
        {
            let s = &mut segments[i - 1];
            s.length = Some(0.952 * s.length.unwrap_or(1.));
        }
    }
    // In a two-word pickup the short pronoun needs enough time for
    // voicing before the stronger syllable of "you know" or "I mean".
    let intro = matches!(tone, Boundary::Continue(_)) && super::opener(words);
    // In the LA conversations an initial "you know" runs together
    // as /jə noʊ/. The vowel of "know" takes about twice as long
    // before a pause. Keep both full vowels in "You know?".
    if let [you, know, ..] = words
        && you == "you" && know == "know" && (intro || words.len() > 2)
        && let [j, u, n, o, ..] = segments
        && j.ipa == "j" && u.ipa == "u̟" && n.ipa == "n" && o.ipa == "o̟ʊ"
    {
        u.ipa = "ə".into();
        u.dur = Some(0.069);
        o.dur = Some(if intro { 0.19 } else { 0.098 });
    }
    for (i, phones) in segments.split_inclusive_mut(|p| p.word_end == Some(true)).enumerate() {
        let (v, c) = if intro {
            if i == 0 && words.len() > 1 { (1.18, 0.97) } else { (0.88, 0.90) }
        } else if i + 1 == words.len() {
            break;
        } else {
            match words[i].as_str() {
                "actually" | "always" | "usually" | "totally" | "seriously" | "definitely" | "honestly" | "literally" => {
                    (0.80, 0.80)
                }
                // Shorten both vowels, keeping time for the tongue to
                // go from the bunched R to the tongue-tip closure of L.
                "really" if i > 0 => (0.86, 1.),
                "wanna" | "gotta" | "gonna" => (0.80, 0.88),
                "kind" if words[i + 1] == "of" => (0.82, 0.89),
                _ => continue,
            }
        };
        for s in phones {
            if s.dur.is_none() {
                s.length = Some(s.length.unwrap_or(1.) * if is_vowel(&s.ipa, body) { v } else { c });
            }
        }
    }
}
