//! Conversational California English. This front end shares English's dictionary, stress,
//! flaps and word boundaries. The clock and pitch contour belong to spoken text only.

mod accent;
mod consonants;
mod prosody;
mod rhythm;
mod vowels;
mod words;

use crate::anatomy::human::BodyMix;
use super::Plan;
use super::english::{EnglishG2P, Phrase};
use super::planner::{EXHALE_LABEL, PlanOptions, is_vowel, plan_utterance_indexed};

#[derive(Clone, Copy, PartialEq)]
enum Boundary {
    Fall,
    /// Number of preceding comma groups in the same sentence.
    Continue(u8),
    Lead,
    /// A statement that invites a response, with a small, late pitch rise.
    Offer,
    Question,
    Wh,
    Emphasis,
}

/// An introductory word or two can run straight into the main clause.
fn opener(words: &[String]) -> bool {
    match words {
        [w] => matches!(w.as_str(), "okay" | "ok" | "so" | "well" | "oh" | "like" | "then" | "anyway" | "actually"),
        [w, v] => matches!((w.as_str(), v.as_str()), ("you", "know") | ("i", "mean") | ("and", "then")),
        _ => false,
    }
}

/// A proposal or a hedged assertion often invites confirmation. Keep
/// direct commands, short answers and categorical statements falling.
/// This is a reading of the text, not a claim about every speaker.
fn invites_reply(words: &[String]) -> bool {
    let [first, second, rest @ ..] = words else { return false };
    if rest.is_empty() {
        return false;
    }
    let start = (first.as_str(), second.as_str());
    match start {
        ("i", "think" | "guess" | "thought" | "wonder" | "suppose")
        | ("you", "know" | "said" | "mean")
        | ("maybe" | "apparently" | "probably", _)
        | ("it", "seems" | "looks" | "sounds") => true,
        ("i'm", "thinking" | "wondering") | ("i", "mean") | ("and", "then") => true,
        ("i'm", "pretty") => rest[0] == "sure",
        ("i", "was") => matches!(rest[0].as_str(), "thinking" | "wondering"),
        ("we", "could" | "should") => rest.len() >= 2 && !matches!(rest[0].as_str(), "still" | "never" | "not"),
        _ => false,
    }
}

fn boundary(delimiter: &str, phrase: &Phrase) -> Boundary {
    if delimiter.contains('?') {
        // Information questions normally fall. A yes/no question makes a larger, earlier rise.
        let wh = phrase.words.first().is_some_and(|w| {
            matches!(w.split('\'').next().unwrap_or(""), "what" | "where" | "when" | "why" | "who" | "whose" | "which" | "how")
        });
        if wh { Boundary::Wh } else { Boundary::Question }
    } else if delimiter.contains('!') {
        Boundary::Emphasis
    } else if !delimiter.is_empty() && !delimiter.contains('.') {
        Boundary::Continue(0)
    } else {
        Boundary::Fall
    }
}

/// Read an English text, keeping the exact pronunciation that produced the score for the UI.
pub fn read(g: &EnglishG2P, text: &str, options: &PlanOptions) -> (Vec<Phrase>, Plan) {
    let mut phrases = Vec::new();
    let mut all = Plan { end: options.t0, ..Plan::default() };
    let mut start = options.t0;
    let mut groups = Vec::new();
    g.for_each_phrase(&words::normalize(text), words::name, |phrase, delimiter| {
        groups.push((boundary(delimiter, &phrase), phrase));
    });
    let mut groups = groups.into_iter().peekable();
    let mut commas = 0;
    while let Some((mut tone, mut phrase)) = groups.next() {
        let first = phrase.words.first().map(String::as_str);
        if let Boundary::Continue(_) = tone {
            tone = Boundary::Continue(commas);
            commas = commas.saturating_add(1);
        } else {
            // In an alternative question the first choice rises and the last lands low.
            if tone == Boundary::Question && commas > 0 && first == Some("or") {
                tone = Boundary::Fall;
            }
            commas = 0;
        }
        // Finish the statement before starting a fresh question. Two
        // consecutive rises made "after work. Do you..." run together.
        if tone == Boundary::Fall && !matches!(groups.peek(), Some((Boundary::Question | Boundary::Wh, _))) {
            if first != Some("or")
                && phrase.words.len() >= 4
                && groups.peek().is_some_and(|(_, next)| {
                    next.words.first().is_some_and(|w| {
                        matches!(w.as_str(), "so" | "and" | "but" | "then" | "it" | "that's" | "do" | "did" | "are" | "can")
                    })
                })
            {
                tone = Boundary::Lead;
            } else if invites_reply(&phrase.words) {
                tone = Boundary::Offer;
            }
        }
        // A call for attention has its own accent and room for a breath.
        let call = phrase.words.len() == 1 && matches!(first, Some("hey" | "oh" | "wow" | "hi" | "wait" | "look"));
        if tone == Boundary::Continue(0) && call {
            tone = Boundary::Emphasis;
        }
        let spoken = rhythm::conversational(&phrase.words, tone);
        let quick = spoken && phrase.words.len() > 2 && !phrase.words.windows(2).any(|w| w[0] == w[1]);
        let linked = spoken
            && matches!(tone, Boundary::Fall | Boundary::Offer | Boundary::Lead)
            && phrase.words.len() <= 5
            && groups.peek().is_some_and(|(b, p)| {
                !matches!(b, Boundary::Question | Boundary::Wh)
                    && p.words.first().is_some_and(|w| {
                        matches!(
                            w.as_str(),
                            "we" | "you" | "it" | "he" | "she" | "i" | "they" | "that's" | "it's" | "i'm" | "there" |
                            "so" | "and" | "or" | "but"
                        )
                    })
            });
        if linked && tone == Boundary::Offer {
            tone = Boundary::Fall;
        }
        phrase.pause = match tone {
            // The next breath starts 60 ms before its first phone.
            // Leave 105 ms between a short reply and its continuation.
            _ if linked => 0.045,
            Boundary::Emphasis if call => 0.174,
            Boundary::Continue(_) if phrase.words.len() == 1 && matches!(first, Some("yeah" | "no")) => 0.068,
            Boundary::Continue(_) if opener(&phrase.words) => 0.071,
            Boundary::Continue(_) if phrase.words.len() <= 2 => 0.092,
            Boundary::Continue(_) if groups.peek().is_some_and(|(b, _)| matches!(b, Boundary::Continue(_))) => 0.106,
            Boundary::Continue(_) => 0.131,
            _ => 0.275,
        };
        let rate = options.rate.filter(|p| p.is_finite() && *p > 0.0);
        // The planner already reserves 60 ms before the first phone.
        // Leave room for a longer approach even on a zero-based clock.
        let lead = phrase.segments.first().map_or(0., |s| consonants::extra_lead(&s.ipa));
        if lead > 0. {
            start = start.max(lead);
        }
        let opts = PlanOptions {
            // the reader's formulas take the axes as given; out-of-range or NaN axes from a
            // Rust caller are clamped as the engine clamps them
            body: options.body.clamped(),
            t0: start,
            f0: Some(options.f0.filter(|p| p.is_finite() && *p > 0.0).unwrap_or_else(|| crate::engine::default_f0(options.body))),
            rate: if quick { Some(rate.unwrap_or(1.) * 1.13) } else { rate },
            english_speech: true,
            ..PlanOptions::default()
        };
        words::prepare(&mut phrase, opts.body);
        rhythm::time(&mut phrase, opts.body, tone);
        let accent = accent::phrasing(&mut phrase, opts.body, tone);
        let speed = opts.rate.unwrap_or(1.0).max(1.0);
        rhythm::pace(&mut phrase, opts.body, quick, linked, speed);

        // The first span contains all the vowel targets. Subsequent spans
        // hold the gestures belonging to each phone, including empty spans.
        let mut starts = Vec::with_capacity(phrase.segments.len() + 1);
        let phones = &phrase.segments;
        let mut part = plan_utterance_indexed(phones, &opts, Some(&mut starts), |durations| {
            rhythm::connected_durations(phones, durations, opts.rate.unwrap_or(1.), opts.body);
        });
        vowels::shape(&mut part, phones, &opts, starts[0]);
        consonants::articulation(&mut part, phones, &opts, &starts);
        consonants::reinforce(&mut part, phones, &starts, speed);
        prosody::voice(&mut part, phones, &opts, tone, accent, quick);
        if all.segments.is_empty() {
            prosody::vowel_onset(&mut part, speed);
        }
        consonants::prepare_onset(&mut part, speed);
        // An exhale held for 100 ms overlaps the next breath on short
        // pauses. Keep the folds apart through the release, then let
        // them meet in time for "did. I" or "look, I" without an /h/.
        // The same puff can unvoice the glide in "right, we".
        let sonorant = matches!(tone, Boundary::Continue(_))
            && groups.peek().and_then(|(_, next)| next.segments.first()).is_some_and(|s| {
                is_vowel(&s.ipa, opts.body) || matches!(s.ipa.as_str(), "w" | "j" | "ɹ" | "l" | "ɫ" | "m" | "n" | "ŋ")
            });
        if linked || sonorant {
            for g in &mut part.gestures {
                if g.label_str() == EXHALE_LABEL {
                    g.t1 = (part.end + 0.040).max(g.t0);
                    g.ramp_out = 0.030;
                }
            }
        }

        all.end = part.end;
        all.gestures.append(&mut part.gestures);
        all.segments.append(&mut part.segments);
        start = all.end + phrase.pause;
        phrases.push(phrase);
    }
    (phrases, all)
}

/// How much of the body is the adult female: a child has no female axis (`BodyMix::weights`).
/// The body pad can leave `female` at 1 in the child corner, the same body as `BodyMix::CHILD`.
pub(super) fn female_weight(body: BodyMix) -> f64 {
    body.female * (1.0 - body.child)
}
