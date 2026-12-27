//! Reserve time for the tongue and lips before the planner expands glides.
//! A duration in seconds replaces the base clock. A length is a multiplier
//! on it. Set both before applying the phrase accent and speaking rate.

use super::{Boundary, vowels::regional_vowels};
use crate::anatomy::human::BodyMix;
use crate::phonetics::Segment;
use crate::phonetics::english::Phrase;
use crate::phonetics::inventory::{Manner, phoneme};
use crate::phonetics::planner::is_vowel;

/// Below about 83 ms for an unstressed "the", simply scaling every
/// gesture by rate leaves too little time to lower the tongue tip.
/// Share the rate adjustment between the clock and the two contacts.
pub(super) fn article_adjustment(speed: f64) -> f64 {
    (speed - 1.2).clamp(0., 0.5)
}

// In /skt/ the approaching dorsum takes time away from /s/.
// Reserve the same overlap in the clock and the two closures.
pub(super) fn skt_adjustment(speed: f64) -> f64 {
    (speed - 1.30).clamp(0., 0.7)
}

// At speed the jaw and the tip need to start moving sooner together.
pub(super) fn tap_advance(speed: f64) -> f64 {
    ((speed - 1.14) / 0.76).clamp(0., 1.)
}

/// When a phrase sounds like a turn in conversation, run its middle
/// faster. A one- or two-word answer already has its own timing.
pub(super) fn conversational(words: &[String], tone: Boundary) -> bool {
    matches!(tone, Boundary::Question | Boundary::Wh | Boundary::Offer)
        || words.iter().any(|w| {
            match w.as_str() {
                "we" | "us" | "our" | "i" | "my" | "you" | "me" | "your" => true,
                "yeah" | "hey" | "wow" | "nope" | "oh" | "ugh" | "so" | "like" | "okay" | "please" => true,
                "really" | "actually" | "just" | "literally" | "totally" | "probably" | "maybe" => true,
                "kind" | "kinda" | "wanna" | "gonna" | "gotta" | "let's" => true,
                _ => ["n't", "'ve", "'m", "'ll", "'re"].iter().any(|ending| w.ends_with(ending)),
            }
        })
}

/// Apply the local changes after the accent has set the length of each
/// vowel. Leave the last stress almost at reading speed. If the speaker
/// carries on ("Maybe I did. I don't remember."), keep that beat shorter.
pub(super) fn pace(phrase: &mut Phrase, body: BodyMix, quick: bool, linked: bool, speed: f64) {
    let words = &phrase.words;
    for (i, phones) in phrase.segments.split_inclusive_mut(|s| s.word_end == Some(true)).enumerate() {
        let word = words[i].as_str();
        let last = i + 1 == words.len();
        // In "I can see" and "we could go" keep the release and the
        // vowel on one short beat. At higher rates give time back to
        // the vowel or the tongue closes before the voice comes in.
        if !last && matches!(word, "can" | "could") && let [k, vowel, _] = phones && vowel.ipa == "ə" {
            k.vot = Some(0.022);
            vowel.dur = Some((0.058 + 0.051 * (speed - 1.13).max(0.)).min(0.088));
        }
        let again = i > 0 && words[i - 1] == word;
        let repeat = again || (!last && words[i + 1] == word);
        if !quick && !repeat {
            continue;
        }
        let auxiliary = matches!(
            word,
            "did" | "do" | "would" | "will" | "was" | "could" | "should" | "have" | "had" | "can" | "is" | "has" | "were" | "are"
        );
        for p in phones {
            let vowel = is_vowel(&p.ipa, body);
            let mut stretch = 1.;
            if repeat {
                // Leave room for both beats in "really really".
                stretch += if !vowel { 0.1665 } else if again { 0.32 } else { 0.45 };
            } else if last {
                stretch += if !vowel { 0.05 } else if p.stress == Some(1) { 0.14 } else { 0.09 };
                if linked {
                    stretch -= 0.084;
                    if auxiliary {
                        stretch -= if vowel { 0.24 } else { 0.168 };
                    }
                }
            } else if word.ends_with("n't") {
                stretch -= if vowel { 0.18 } else { 0.126 };
            } else if word == "a" {
                stretch -= 0.14;
            } else if matches!(word, "go" | "know" | "like" | "going" | "think") {
                stretch -= 0.071;
            }
            if let Some(d) = &mut p.dur {
                // A fixed vowel duration often protects a narrow opening
                // between contacts ("jacket in"). Only take half the
                // acceleration there or the following word disappears.
                if quick && vowel && !last {
                    stretch += 0.065;
                }
                *d *= stretch;
            } else if stretch != 1. {
                p.length = Some(p.length.unwrap_or(1.) * stretch);
            }
        }
    }
    // The tongue tip has to release before the back can finish a /k/.
    // At 1.7×, "that can't" allowed only 30 ms, so the tongue was
    // already moving away when it reached the palate. Reserve the
    // normal 65 ms through the fast range, before division by rate.
    let phones = &mut phrase.segments;
    let fast = article_adjustment(speed);
    for i in 1..phones.len() {
        // In a fast "around four" the lip still has to reach the
        // incisors before it can release into a full vowel.
        if speed > 1. && phones[i - 1].ipa == "f" && phones[i].stress.unwrap_or(0) > 0 && is_vowel(&phones[i].ipa, body) {
            scale_duration(&mut phones[i - 1], 1. + 0.45 * (speed - 1.).min(1.));
        }
        // Between voiceless frication and R, leave room for the
        // stressed vowel in "California" and "short". Phrase-final
        // "four" already gets a long vowel.
        if i + 2 < phones.len()
            && phones[i].ipa == "o"
            && phones[i].stress.unwrap_or(0) > 0
            && phones[i + 1].ipa == "ɹ"
            && matches!(phones[i - 1].ipa.as_str(), "f" | "s" | "ʃ" | "θ")
        {
            scale_duration(&mut phones[i], 1.19 + 0.30 * (speed - 1.).min(1.));
        }
        // The lip must reach the teeth before the tongue reaches
        // the ridge in "lives". If a seal follows ("saves time"),
        // leave room for the Z between the two contacts.
        if speed > 1. && phones[i - 1].ipa == "v" && phones[i].ipa == "z" {
            let extra = (speed - 1.).min(0.8);
            scale_duration(&mut phones[i - 1], 1. + 0.90 * extra);
            if phones.get(i + 1).is_some_and(|s| matches!(s.ipa.as_str(), "n" | "d" | "t")) {
                scale_duration(&mut phones[i], 1. + 0.60 * extra);
            }
        } else if speed > 1.2
            && i >= 2
            && phones[i - 1].ipa == "v"
            && is_vowel(&phones[i - 2].ipa, body)
            && is_vowel(&phones[i].ipa, body)
        {
            // The lip can travel from one open vowel to the next
            // without reaching the teeth in a fast "have in mind".
            scale_duration(&mut phones[i - 1], 1. + 0.65 * (speed - 1.2).min(0.8));
        }
        // After an open back vowel, the tap has a long way to travel
        // in both directions. Keep a voiced interval before the tip
        // has to rise again in "got a new car" or "gotta check".
        if i >= 3
            && phones[i - 3].ipa == "ɑ̹"
            && phones[i - 2].ipa == "ɾ"
            && phones[i - 1].stress == Some(0)
            && matches!(phones[i - 1].ipa.as_str(), "ə" | "ɪ")
        {
            let tip = matches!(phones[i].ipa.as_str(), "t" | "d" | "tʃ" | "dʒ" | "ʃ" | "s" | "z" | "ʒ" | "n" | "l");
            let span = if tip { 0.085 + 0.055 * (speed - 1.).min(1.25) } else { 0.069 };
            phones[i - 2].dur = Some(0.023);
            let vowel = &mut phones[i - 1];
            vowel.dur = Some(vowel.dur.unwrap_or(0.).max(span));
        }
        // After a short vowel between /s z/ and /n/ the tongue has
        // to rise a second time. At speed it could miss the seal.
        if i >= 2
            && phones[i].ipa == "n"
            && matches!(phones[i - 2].ipa.as_str(), "s" | "z")
            && matches!(phones[i - 1].ipa.as_str(), "ə" | "ɪ")
            && phones[i - 1].stress != Some(1)
        {
            scale_duration(&mut phones[i], 1.09 + 0.55 * (speed - 1.).min(1.));
        }
        // At high rates the tip stayed up from TH to T in “take the
        // train” and from D to T in “trying to tell”. Reserve time to
        // lower it for the vowel, even when “to” has a fixed duration.
        if fast > 0. && i >= 2 && phones[i - 1].ipa == "ə" && phones[i - 1].word_end == Some(true) {
            let tip = matches!(phones[i].ipa.as_str(), "t" | "d" | "n" | "s" | "z" | "tʃ" | "dʒ");
            if phones[i - 2].ipa == "ð" {
                // After a /p/ release the folds also need to come
                // back together before the vowel can sound.
                let after_p = i >= 3 && phones[i - 3].ipa == "p";
                let travel = if after_p || tip { 1.34 } else { 0.22 };
                let schwa = &mut phones[i - 1];
                schwa.length = Some(schwa.length.unwrap_or(1.) * (1. + travel * fast));
            } else if i >= 3 && phones[i - 3].ipa == "n" && phones[i - 2].ipa == "d"
                && (tip || matches!(phones[i].ipa.as_str(), "ʃ" | "l"))
            {
                scale_duration(&mut phones[i - 1], 1. + 1.34 * fast);
            }
        }
        let overlap = skt_adjustment(speed);
        if overlap > 0. && phones[i - 1].ipa == "s" && phones[i].ipa == "k" && phones.get(i + 1).is_some_and(|s| s.ipa == "t") {
            let s = &mut phones[i - 1];
            s.length = Some(s.length.unwrap_or(1.) * (1. + 0.34 * overlap));
        }
        // The same race between two closures occurs before /gl/.
        // At speed the tongue could miss the palate in "that glass".
        let into_gl = matches!(phones[i - 1].ipa.as_str(), "p" | "b" | "t")
            && phones[i].ipa == "g"
            && phones.get(i + 1).is_some_and(|s| s.ipa == "l");
        if into_gl {
            phones[i].dur = Some(0.065 * speed.min(1.75));
        } else if phones[i - 1].ipa == "t" && phones[i].ipa == "k" {
            phones[i].dur = Some(0.065 * speed.min(2.));
        }
        // The lower lip has to reach the teeth and seal there
        // while /m/ still has an open route through the nose.
        if phones[i - 1].ipa == "m" && matches!(phones[i].ipa.as_str(), "f" | "v") {
            phones[i - 1].dur = Some(0.062 * speed.min(2.));
        }
    }
}

pub(super) fn hiss(s: &str) -> bool {
    matches!(s, "f" | "s" | "ʃ" | "θ")
}

/// Across "need an", "light in" and "got a new ...". Leave a
/// syllabic nasal within one word ("button") alone.
pub(super) fn tap_before_n(phones: &[Segment]) -> bool {
    matches!(phones, [tap, v, n, ..] if tap.ipa == "ɾ" && tap.word_end == Some(true)
        && matches!(v.ipa.as_str(), "ə" | "ɪ") && n.ipa == "n")
}

/// A word ending in /i/ runs into a stressed /i/. Check before
/// diphthong expansion so the end of "they" doesn't count.
pub(super) fn repeated_i(left: &Segment, right: &Segment) -> bool {
    left.ipa == "i" && left.word_end == Some(true) && right.ipa == "i" && right.stress == Some(1)
}

pub(super) fn vowel_after_s_or_z(left: &str, vowel: &str) -> bool {
    matches!(left, "s" | "z") && matches!(vowel, "ə" | "ɪ")
}

/// Reserve time between contacts after the stress rules, before the
/// clock divides each duration by the speaking rate.
pub(super) fn connected_durations(phones: &[Segment], durations: &mut [f64], rate: f64, body: BodyMix) {
    let speed = rate.max(1.);
    let extra = (speed - 1.).min(1.);
    // Give the stop in /tʃ/ room without eating into the hiss.
    for (p, duration) in phones.iter().zip(durations.iter_mut()) {
        if p.ipa == "tʃ" {
            *duration += 0.018;
        }
    }
    for (i, s) in phones.windows(2).enumerate() {
        // In "charge the" the blade has to leave the R, seal,
        // open a groove and then go on to the teeth.
        if matches!(s[0].ipa.as_str(), "ɫ" | "ɹ") && matches!(s[1].ipa.as_str(), "tʃ" | "dʒ") {
            durations[i] = durations[i].max(0.050 * rate);
            durations[i + 1] = durations[i + 1].max(0.072 * rate);
        }
        if matches!(s[0].ipa.as_str(), "tʃ" | "dʒ") && s[1].ipa == "ð" {
            durations[i] = durations[i].max(0.072 * rate);
        }
        // In "I'm checking" and "best breakfast", let the lips seal
        // before rounding. Affricates also need time for the tongue
        // to release before the end of the hiss.
        if (matches!(s[0].ipa.as_str(), "m" | "b" | "p") && matches!(s[1].ipa.as_str(), "ʃ" | "ʒ" | "tʃ" | "dʒ"))
            || (s[0].ipa == "b" && s[1].ipa == "ɹ")
        {
            durations[i] = durations[i].max(0.055 * rate);
            if matches!(s[1].ipa.as_str(), "tʃ" | "dʒ") {
                durations[i + 1] = durations[i + 1].max(0.055 * rate);
            }
        }
        // Keep enough voiced cycles on both sides of the laryngeal
        // constriction in “we each”, even when speaking quickly.
        if repeated_i(&s[0], &s[1]) {
            durations[i] = durations[i].max(0.095 * rate);
            durations[i + 1] = durations[i + 1].max(0.090 * rate);
        }
        // Keep a single strike across "said his" even at a slow pace.
        // After /ɑ/ or /kə/ the tip is already on its way up. In that
        // case let a fast tap stay short to leave room for the vowel.
        let tap = s[0].ipa == "ɾ" && s[0].word_end == Some(true);
        let before_n = tap_before_n(&phones[i..]);
        if before_n || tap && matches!(s[1].ipa.as_str(), "ɪ" | "ɚ") {
            let early = i > 0 && phones[i - 1].ipa == "ɑ̹"
                || i >= 2 && phones[i - 2].ipa == "k" && phones[i - 1].ipa == "ə";
            // Out of a curl the tip is already high. The rising jaw
            // in PRICE and the early strike after STRUT also keep the
            // tip on the ridge too long. Let go a little sooner.
            let span = match phones[..i].last().map(|v| v.ipa.as_str()) {
                Some("ɝ" | "ɚ") if before_n => 0.016,
                Some("aɪ" | "ʌ̟") if before_n => 0.023,
                _ => 0.026,
            } * rate;
            durations[i] = if early { durations[i].min(span) } else { span };
            durations[i + 1] = durations[i + 1].max(0.050 * speed);
        }
        // The tip has to lower and curl before it can return to
        // the ridge for N in "got her number".
        if (tap || s[0].ipa == "ɦ") && s[1].ipa == "ɚ" {
            durations[i + 1] = durations[i + 1].max(0.072 * speed);
        }
        // A tap *starting* weak “to”. Allow space to release the
        // lips in “me to” and lower the tip in “try to do”.
        if i > 0 && phones[i - 1].word_end == Some(true) && s[0].ipa == "ɾ"
            && s[1].ipa == "ə" && s[1].word_end == Some(true)
        {
            if phones[i - 1].ipa == "i" {
                durations[i - 1] = durations[i - 1].max(0.078 * rate);
            }
            let tip = phones.get(i + 2).is_some_and(|p| {
                matches!(p.ipa.as_str(), "t" | "d" | "s" | "z" | "n" | "l" | "tʃ" | "dʒ" | "ʃ" | "ʒ" | "ɾ")
            });
            durations[i] = 0.025 * rate;
            durations[i + 1] = durations[i + 1].max(if tip { 0.071 } else { 0.053 } * rate);
        }
        // Give the breath in "way home" room between voiced vowels.
        // Give a stressed H time to emerge from a vowel ("way home")
        // or a release ("right here"). Keep weak "him", "her" short.
        if s[1].ipa == "h" {
            let stressed = phones.get(i + 2).is_some_and(|v| v.stress == Some(1));
            if is_vowel(&s[0].ipa, body) {
                durations[i + 1] += if stressed { 0.030 } else { 0.014 } / speed;
            } else if stressed
                && phoneme(&s[0].ipa, body).is_some_and(|p| matches!(p.manner, Manner::Stop | Manner::Affricate | Manner::Fricative))
            {
                durations[i + 1] += 0.021 / speed;
            }
        }
        // “Nice view” sounded like “nice you”. Keep the lip at the
        // incisors for a few cycles before starting the glide.
        if hiss(&s[0].ipa) && s[1].ipa == "v" {
            durations[i + 1] = durations[i + 1].max(0.091);
        }
    }
    for (i, s) in phones.windows(3).enumerate() {
        // In “this at lunch” the tip needs time to fall away from
        // the hiss and to seal again for T before moving on to L.
        if s[2].ipa == "t" && s[1].stress.unwrap_or(0) == 0 && vowel_after_s_or_z(&s[0].ipa, &s[1].ipa) {
            durations[i + 1] = durations[i + 1].max(0.040 * speed);
            durations[i + 2] = durations[i + 2].max(0.054 * speed);
        }
        // Allow the folds to meet again after the hiss. In “fifteen”
        // the lower lip also has to leave the teeth and return.
        if !matches!(s[1].ipa.as_str(), "ɪ" | "ɪ̞" | "ə")
            || s[0].word_end == Some(true)
            || s[1].word_end == Some(true)
            || !hiss(&s[0].ipa)
            || !hiss(&s[2].ipa)
        {
            continue;
        }
        let stressed = s[1].stress.unwrap_or(0) > 0;
        let two_fs = s[0].ipa == "f" && s[2].ipa == "f";
        let travel = if two_fs { 0.096 + 0.050 * extra } else { 0.077 + 0.045 * extra };
        durations[i + 1] = durations[i + 1].max(travel + if stressed { 0.014 } else { 0. });
        if s[0].ipa == "f" && !stressed {
            durations[i] = durations[i].max(0.060 + 0.055 * extra);
        }
    }
}

fn scale_duration(phone: &mut Segment, factor: f64) {
    if let Some(d) = &mut phone.dur {
        *d *= factor;
    } else {
        phone.length = Some(phone.length.unwrap_or(1.) * factor);
    }
}

pub(super) fn time(phrase: &mut Phrase, body: BodyMix, tone: Boundary) {
    for (i, phones) in phrase.segments.split_inclusive_mut(|s| s.word_end == Some(true)).enumerate() {
        let word = phrase.words[i].trim_matches('\'');
        let final_word = i + 1 == phrase.words.len();
        // In the LA conversations these pickups often occupy a single
        // short beat. In isolation or as a question they can run longer.
        if i == 0 && final_word && matches!(tone, Boundary::Continue(_)) && matches!(word, "yeah" | "no") {
            for phone in phones.iter_mut() {
                phone.dur = Some(if is_vowel(&phone.ipa, body) { 0.155 } else { 0.078 });
            }
        }
        if word == "probably" && !final_word && phones.len() == 6 {
            for (p, d) in phones.iter_mut().zip([0.050, 0.044, 0.082, 0.056, 0.041, 0.068]) {
                p.dur = Some(d);
            }
            phones[5].stress = Some(0);
        }
        lengths(phones, word, body, final_word);
        clusters(phones, body, final_word);
        onset(phones, body);
        if final_word {
            final_rhyme(phones, body, tone);
        }
        regional_vowels(phones, word);
    }
    boundaries(&mut phrase.segments, body);
    // The first /h/ shares its airflow with the following vowel.
    if let Some(first) = phrase.segments.first_mut()
        && first.ipa == "h"
    {
        first.dur = Some(0.054);
    }
}

pub(super) fn aspirated_l(phones: &[Segment], i: usize) -> bool {
    i > 0
        && phones[i].ipa == "l"
        && !phones[i].component_start
        && matches!(phones[i - 1].ipa.as_str(), "k" | "p")
        && phones[i - 1].word_end != Some(true)
        && !(i > 1 && phones[i - 2].ipa == "s" && phones[i - 2].word_end != Some(true))
}

fn lengths(phones: &mut [Segment], word: &str, body: BodyMix, final_word: bool) {
    let weak = !phones.iter().any(|p| p.stress == Some(1));
    // Klatt already cuts the stressed vowel in “birthday” and “work”.
    // A second cut crowds out the curl of the tongue. Keep the usual
    // final reduction where the base clock lengthens it, as in “word”.
    let short_r = phones.iter().position(|s| s.ipa == "ɝ" && s.stress == Some(1)).filter(|&i| {
        let tail = &phones[i + 1..];
        tail.first().is_some_and(|s| matches!(s.ipa.as_str(), "p" | "t" | "k" | "tʃ")) || tail.iter().any(|s| is_vowel(&s.ipa, body))
    });
    let n = phones.len();
    for (j, p) in phones.iter_mut().enumerate() {
        if p.dur.is_some() {
            continue;
        }
        let vowel = is_vowel(&p.ipa, body);
        if n == 1 && p.ipa == "ə" {
            // The release of the preceding consonant can take most of a 55 ms article.
            p.dur = Some(0.084);
            continue;
        }
        let k = if weak && !final_word {
            match (word, p.ipa.as_str()) {
                ("to", "u") => {
                    p.ipa = "ə".into();
                    p.dur = Some(0.076);
                    continue;
                }
                ("to", "t") => {
                    p.aspirated = Some(false);
                    0.72
                }
                ("you", "u") if n == 1 => 1.04,
                ("can" | "could", "k") => {
                    p.short_ramp = Some(true);
                    0.88
                }
                ("their" | "there", "ɛ") => {
                    p.dur = Some(0.073);
                    continue;
                }
                ("i", "aɪ") => 0.95,
                ("your" | "for" | "are", "ɚ") => 0.94,
                (_, "w" | "j") => 0.82,
                (_, "z") => 1.04,
                (_, "v") => 0.81,
                (_, "ɹ") => 0.89,
                (_, "h") => 1.05,
                (_, "ə" | "ɪ") => 1.0,
                (_, "i") => 0.94,
                (_, "u" | "ɝ" | "ɚ" | "aɪ" | "oʊ") => 0.78,
                _ => 0.86,
            }
        } else if vowel {
            match p.stress {
                Some(1) if final_word && short_r != Some(j) => 0.83,
                Some(1) if matches!(p.ipa.as_str(), "ɪ" | "ɛ" | "ʌ") => 1.12,
                Some(1) => 1.02,
                _ => 0.91,
            }
        } else {
            match p.ipa.as_str() {
                "ɾ" => 0.93,
                "g" => 1.03,
                "h" => 1.11,
                "s" => 1.02,
                "l" | "ɫ" => 0.9,
                // Leave time for voicing under the seal as the breath
                // fades. The short medial /n/ left less than 35 ms at
                // the end of "van". Final /ŋ/ already has a longer span.
                "n" if final_word && j + 1 == n => 1.30,
                "m" if final_word && j + 1 == n => 1.22,
                "n" | "ŋ" => 0.80,
                "z" => 1.13,
                "v" => 0.81,
                "f" => 0.80,
                "θ" => 0.79,
                "j" => 0.78,
                "w" | "ɹ" => 1.0,
                _ => 0.94,
            }
        };
        p.length = Some(k);
    }
}

/// An /l/ between a stressed vowel and a weak vowel within a word,
/// as in "Malibu". Exclude onsets across word and compound boundaries.
pub(super) fn medial_l(phones: &[Segment], i: usize, body: BodyMix) -> bool {
    i > 0
        && phones[i].ipa == "l"
        && !phones[i].component_start
        && phones[i - 1].word_end != Some(true)
        && phones[i - 1].stress.is_some_and(|s| s > 0)
        && phones[i].word_end != Some(true)
        && phones.get(i + 1).is_some_and(|v| !v.component_start && v.stress == Some(0) && is_vowel(&v.ipa, body))
}

fn clusters(phones: &mut [Segment], body: BodyMix, final_word: bool) {
    let n = phones.len();
    // In "music" and "view" give the tongue time to reach the palate
    // before the rounded vowel. A short glide and a long /u/ blurred
    // the initial consonant, particularly the V in "the view".
    for j in 1..n.saturating_sub(1) {
        if phones[j].ipa != "j" || phones[j + 1].ipa != "u" || phones[j].component_start || phones[j].dur.is_some() {
            continue;
        }
        let v = phones[j - 1].ipa == "v";
        for (p, scale) in phones[j - 1..=j + 1].iter_mut().zip([if v { 1.41 } else { 1. }, 1.40, 0.86]) {
            if let Some(d) = &mut p.dur {
                *d *= scale;
            } else {
                p.length = Some(p.length.unwrap_or(1.) * scale);
            }
        }
    }
    // Don't give "Cal" as much time as the main stress in "California".
    // Preserve explicit durations, particularly the reduced vowel.
    for j in 1..n.saturating_sub(1) {
        if phones[j - 1].stress == Some(2) && medial_l(phones, j, body) {
            for (p, scale) in phones[j - 1..=j + 1].iter_mut().zip([0.80, 0.90, 0.82]) {
                if p.dur.is_none() {
                    p.length = Some(p.length.unwrap_or(1.) * scale);
                }
            }
        }
    }
    // Klatt's single vowel + R nucleus leaves as little as 40 ms
    // between consonants. Let a front nucleus reach its target before
    // retroflexion in "hear", "rare" and "cleared".
    if !final_word {
        for j in 1..n {
            if phones[j].ipa == "ɹ"
                && phones[j - 1].stress == Some(1)
                && !phones[j].component_start
                && matches!(phones[j - 1].ipa.as_str(), "ɛ" | "ɪ" | "i")
                && !phones.get(j + 1).is_some_and(|s| is_vowel(&s.ipa, body))
            {
                phones[j - 1].dur = Some(0.094);
                phones[j].dur = Some(0.061);
            }
        }
    }
    // Length as well as height separates FLEECE from KIT. On the
    // training readings, even the final weak one in "easy" had 65 ms
    // of periodic sound (40 ms here) and the first one almost 100.
    for j in 0..n {
        if phones[j].ipa != "i" || phones[j].dur.is_some() {
            continue;
        }
        let k = if phones[j].stress.unwrap_or(0) == 0 {
            1.38
        } else if j > 0 && matches!(phones[j - 1].ipa.as_str(), "s" | "ʃ" | "z" | "f" | "tʃ" | "dʒ" | "θ" | "v" | "ð") {
            1.24
        } else {
            1.12
        };
        phones[j].length = Some(k * phones[j].length.unwrap_or(1.0));
    }
    // Of roughly 160 ms for /kl/ or /pl/, let the lateral take
    // ~84. This leaves part of the L voiced after the aspiration.
    for j in 1..n {
        if aspirated_l(phones, j) {
            phones[j - 1].aspirated = Some(true);
            phones[j - 1].vot = Some(0.043);
            phones[j].dur = Some(0.084);
            phones[j - 1].length = Some(1.02);
        }
    }
    for j in 1..n.saturating_sub(1) {
        if phones[j].dur.is_some() || phones[j].component_start {
            continue;
        }
        let prev = phones[j - 1].ipa.as_str();
        let next = phones[j + 1].ipa.as_str();
        let vowel = &phones[j];
        // Between a sibilant and a coronal stop the overlapping
        // blade movements can seal right through "acid" or "sausage".
        if matches!(prev, "s" | "z" | "ʃ")
            && matches!(next, "d" | "dʒ" | "tʃ")
            && matches!(vowel.ipa.as_str(), "ə" | "ɪ")
            && vowel.stress == Some(0)
        {
            phones[j].dur = Some(0.085);
            continue;
        }
        let factor = if prev == "ɹ" && vowel.ipa == "i" && next == "ɾ" {
            1.12
        } else if vowel.stress.unwrap_or(0) == 0
            && matches!(prev, "f" | "s" | "ʃ" | "θ")
            && matches!(vowel.ipa.as_str(), "ɪ" | "ə")
            && matches!(next, "p" | "t" | "k" | "ɾ")
        {
            1.28
        } else {
            continue;
        };
        phones[j].length = Some(vowel.length.unwrap_or(1.0) * factor);
    }
    for j in 1..n {
        if phones[j - 1].ipa == "h" && phones[j].ipa == "ə" && phones[j].dur.is_none() {
            phones[j].dur = Some(0.086);
        }
    }
    // In "telephone" and "California" releasing the lateral
    // then devoicing for /f/ left about 30 ms of voiced schwa.
    for j in 1..n.saturating_sub(1) {
        if phones[j - 1].ipa == "l" && phones[j].ipa == "ə" && phones[j + 1].ipa == "f" {
            phones[j].dur = Some(0.078);
        }
    }
    // A long opening movement in "wine" and "why". The median
    // approach to PRICE is 85–95 ms in the reference readings.
    for j in 1..n {
        if phones[j - 1].ipa == "w" && phones[j].ipa == "aɪ" {
            phones[j - 1].dur = Some(0.093);
        }
    }
}

fn onset(phones: &mut [Segment], body: BodyMix) {
    // Both lips have to open between the stop and the next labial.
    if let [stop, nucleus, next, ..] = phones
        && stop.ipa == "b"
        && nucleus.ipa == "ɪ"
        && nucleus.stress == Some(0)
        && matches!(next.ipa.as_str(), "f" | "v" | "m" | "p" | "b")
        && nucleus.dur.is_none()
    {
        nucleus.dur = Some(0.077);
    }
    // In a short first syllable, the breath after a stop can
    // swallow the first target of FACE ("tasty", "Taylor",
    // "Casey"). Give the glide about as much time as in "Katie".
    if let [stop, nucleus, rest @ ..] = phones
        && matches!(stop.ipa.as_str(), "p" | "t" | "k")
        && nucleus.ipa == "eɪ"
        && nucleus.stress == Some(1)
        && rest.iter().any(|s| is_vowel(&s.ipa, body))
    {
        stop.vot = Some(0.035);
        nucleus.dur = Some(0.148);
    }
    // The initial release would take up the whole unstressed vowel in “canoe”.
    // Reserve about 50 ms of voiced vowel after the shorter aspiration.
    if let [stop, nucleus, ..] = phones
        && matches!(stop.ipa.as_str(), "p" | "t" | "k")
        && stop.aspirated != Some(false)
        && matches!(nucleus.ipa.as_str(), "ə" | "ɚ")
        && nucleus.stress.unwrap_or(0) == 0
    {
        stop.vot = Some(0.035);
        nucleus.dur = Some(0.088);
    }
}

fn final_rhyme(phones: &mut [Segment], body: BodyMix, tone: Boundary) {
    // Give the rhyme time to finish while the breath runs down. Preserve
    // short taps and unstressed prefixes, even in the last word.

    let last = phones.iter().rposition(|s| s.stress == Some(1)).or_else(|| phones.iter().rposition(|s| is_vowel(&s.ipa, body)));
    if let Some(j) = last {
        for s in &mut phones[j..] {
            if s.ipa == "ɾ" {
                continue;
            }
            let stretch = if matches!(tone, Boundary::Continue(_)) {
                1.03
            } else if is_vowel(&s.ipa, body) {
                1.13
            } else {
                1.05
            };
            s.length = Some(stretch * s.length.unwrap_or(1.0));
        }
    }
}

fn boundaries(input: &mut [Segment], body: BodyMix) {
    // Two weak vowels can swallow an intervening tap. After /k/ the tongue
    // must first leave the soft palate, then touch the ridge and release
    // again. In "jacket in" this left just 11 ms open for the next vowel.
    for i in 2..input.len().saturating_sub(1) {
        // Between a tap and the next stop, a short unstressed vowel
        // can be as quiet as the tap itself ("Rita put", "read it").
        if input[i].ipa == "ɾ"
            && matches!(input[i + 1].ipa.as_str(), "ɪ" | "ə")
            && input[i + 1].stress == Some(0)
            && input.get(i + 2).is_some_and(|s| matches!(s.ipa.as_str(), "t" | "d" | "p" | "b" | "k" | "g"))
        {
            input[i].dur = Some(0.025);
            input[i + 1].dur = Some(input[i + 1].dur.unwrap_or(0.).max(0.092));
        }
        if input[i].ipa == "ɾ"
            && input[i - 1].ipa == "ə"
            && input[i - 2].ipa == "k"
            && !input[i - 1].component_start
            && !input[i].component_start
        {
            // Raise the weak syllable of "jacket in" or "pick it up".
            // When /k/ starts the word itself, keep the schwa. Otherwise
            // "we could always" comes out as "we kid always".
            if i > 2 && input[i - 3].word_end != Some(true) && !input[i - 2].component_start {
                input[i - 1].ipa = "ɪ".into();
            }
            input[i - 1].dur = Some(0.090);
            input[i].dur = Some(0.026);
            if input[i + 1].stress == Some(0) && matches!(input[i + 1].ipa.as_str(), "ɪ" | "ə") {
                input[i + 1].dur = Some(input[i + 1].dur.unwrap_or(0.0).max(0.076));
            }
        }
    }
    // In two adjacent rhotic syllables ("there early") the tongue
    // can stay curled right through the boundary. Preserve the vowel
    // before the curl, including a reduced "there" or "their".
    for i in 2..input.len() {
        if input[i].ipa == "ɝ"
            && input[i].stress == Some(1)
            && input[i - 1].word_end == Some(true)
            && input[i - 1].ipa == "ɹ"
            && matches!(input[i - 2].ipa.as_str(), "ɛ" | "ɪ" | "i")
            && input[i - 2].word_end != Some(true)
        {
            input[i - 2].stress = Some(1);
            input[i - 2].dur = Some(0.125);
            input[i - 1].dur = Some(0.074);
            input[i].length = Some(1.12 * input[i].length.unwrap_or(1.0));
            if i >= 3 && input[i - 3].ipa == "ð" && input[i - 3].word_end != Some(true) {
                input[i - 3].dur = Some(0.057);
            }
        }
    }
    // Keep hiatus across words from swallowing the second vowel ("way over").
    let mut prev_vowel = false;
    for p in input {
        let v = is_vowel(&p.ipa, body);
        if v && prev_vowel && p.stress == Some(1) {
            p.length = Some(p.length.unwrap_or(1.0) * 1.28);
        }
        prev_vowel = v && p.word_end == Some(true);
    }
}
