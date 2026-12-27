//! Connected speech, reductions and pronunciation variants. Work with whole diphthongs
//! here, with word and compound boundaries still present.

use crate::anatomy::human::BodyMix;
use crate::phonetics::Segment;
use crate::phonetics::english::{Phrase, append_s, arpabet_to_segments};
use crate::phonetics::planner::is_vowel;
use std::borrow::Cow;

/// Keep local abbreviations as single words for stress and highlighting.
/// Uppercase matters in "LA", "La Jolla" and "a lax rule".
fn local_entry(word: &str) -> Option<&'static str> {
    Some(match word {
        "LA" => "EH2 L EY1",
        "SF" => "EH2 S EH1 F",
        "LAX" => "EH2 L EY2 EH1 K S",
        "SFO" => "EH2 S EH2 F OW1",
        "PCH" => "P IY2 S IY2 EY1 CH",
        "UCLA" => "Y UW2 S IY2 EH2 L EY1",
        "USC" => "Y UW2 EH2 S IY1",
        "SoCal" | "SOCAL" => "S OW2 K AE1 L",
        "NorCal" | "NORCAL" => "N AO2 R K AE1 L",
        _ => return None,
    })
}

fn initials(w: &str) -> Option<Vec<Segment>> {
    let mut phones = arpabet_to_segments(local_entry(w)?);
    // Let the first letter sound before the next stressed vowel.
    // The L ends "ell" even before A. A light onset gave "a lay".
    for p in &mut phones {
        if p.ipa == "ɛ" && p.stress == Some(2) {
            p.dur = Some(0.145);
        } else if p.ipa == "l" {
            p.ipa = "ɫ".into();
            p.dur = Some(0.086);
        }
    }
    Some(phones)
}

/// Local English readings where the first dictionary entry is missing
/// or misleading (e.g. a final R in Pasadena, one syllable in Merced).
/// Let these take the usual vowel shifts, taps and dark L.
fn place(w: &str, words: &[String], i: usize) -> Option<Vec<Segment>> {
    let after = |s: &str| i > 0 && words[i - 1].eq_ignore_ascii_case(s);
    let before = |s: &str| words.get(i + 1).is_some_and(|next| next.eq_ignore_ascii_case(s));
    let entry = match w.to_ascii_lowercase().as_str() {
        "pasadena" => "P AE2 S AH0 D IY1 N AH0",
        "merced" => "M ER0 S EH1 D",
        "ojai" => "OW1 HH AY2",
        "brea" => "B R EY1 AH0",
        "cahuenga" => "K AH0 W EH1 NG G AH0",
        "cienega" => "S IY0 EH1 N AH0 G AH0",
        "sepulveda" => "S EH0 P UH1 L V AH0 D AH0",
        // Use the port and neighbourhood readings only in the place
        // names, so "I met Pedro" and "I met Marin" still work.
        "pedro" if after("san") => "P IY1 D R OW0",
        "feliz" if after("los") => "F IY1 L AH0 S",
        "marin" if ["county", "headlands", "city"].into_iter().any(before)
            || ["in", "from", "to", "through"].into_iter().any(after) =>
        {
            "M AH0 R IH1 N"
        }
        _ => return None,
    };
    Some(arpabet_to_segments(entry))
}

pub(super) fn name(words: &[String], i: usize) -> Option<Vec<Segment>> {
    let w = words[i].trim_matches('\'');
    let stem = w.strip_suffix("'s").or_else(|| w.strip_suffix("'S"));
    let bare = stem.unwrap_or(w);
    let mut phones = initials(bare).or_else(|| place(bare, words, i))?;
    if stem.is_some() {
        append_s(&mut phones);
    }
    Some(phones)
}

/// Join "L.A." before sentence splitting. Keep the last stop at the
/// end of a sentence, but drop it in e.g. "L.A. for the weekend".
pub(super) fn normalize(text: &str) -> Cow<'_, str> {
    let has_dots = text.as_bytes().windows(3).any(|w| matches!(w, [b'A'..=b'Z', b'.', b'A'..=b'Z']));
    if !has_dots && !text.contains(['é', 'É']) {
        return text.into();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_uppercase() && rest[1..].starts_with('.') && !out.ends_with(char::is_alphanumeric) {
            let mut end = 1;
            while matches!(&rest.as_bytes()[end..], [b'.', b'A'..=b'Z', ..]) {
                end += 2;
            }
            let short = rest[..end].replace('.', "");
            if !rest[end..].starts_with(char::is_alphanumeric) && local_entry(&short).is_some() {
                out.push_str(&short);
                rest = &rest[end..];
                if let Some(tail) = rest.strip_prefix('.')
                    && (tail.starts_with([',', '?', '!', '\'', '’'])
                        || tail.starts_with(char::is_whitespace) && tail.trim_start().starts_with(char::is_lowercase))
                {
                    rest = tail;
                }
                continue;
            }
        }
        out.push(match c {
            'é' => 'e',
            'É' => 'E',
            _ => c,
        });
        rest = &rest[c.len_utf8()..];
    }
    out.into()
}

pub(super) fn prepare(phrase: &mut Phrase, body: BodyMix) {
    link(phrase, body);
    for (i, phones) in phrase.segments.split_inclusive_mut(|s| s.word_end == Some(true)).enumerate() {
        pronunciation(phones, &phrase.words, i, body);
    }
}

/// A likely perfect ("could have gone"), as opposed to a main verb
/// ("could have coffee", "would have to"). Keep ambiguous cases full.
fn modal_perfect(modal: &str, next: &str) -> bool {
    const IRREGULAR: &[&str] = &[
        "been", "done", "had", "gone", "made", "said", "gotten", "known", "seen", "come", "taken", "given", "told", "left",
        "heard", "felt", "found", "bought", "brought", "thought", "eaten", "written", "forgotten", "kept", "lost", "sworn",
        "put", "met", "sent", "won", "chosen",
    ];
    matches!(modal, "would" | "could" | "should" | "might" | "must" | "may" | "wouldn't" | "couldn't" | "shouldn't")
        && ((next.len() > 3 && next.ends_with("ed")) || IRREGULAR.contains(&next))
}

/// Keep the full ending in “I'm trying” and “I was trying to.”
pub(super) fn trying_to(words: &[String], i: usize) -> bool {
    i + 2 < words.len() && words[i] == "trying" && words[i + 1] == "to"
}

/// A single release shared across a word boundary. Keep one word end for every spoken word
/// so the transcription and the live highlight follow what the performer actually says.
fn link(phrase: &mut Phrase, body: BodyMix) {
    let input = std::mem::take(&mut phrase.segments);
    let out = &mut phrase.segments;
    out.reserve(input.len());
    let mut word = 0;
    let mut iter = input.into_iter();
    while let Some(mut s) = iter.next() {
        let end = s.word_end == Some(true);
        let next = iter.as_slice().first();
        let current = phrase.words[word].as_str();
        // In “go to the beach” the weak form starts with a tap.
        // A full stop interrupts voicing between the vowels. Leave
        // “too”, “two” and the end of “I wanted to” distinct.
        if current == "to" && word + 1 < phrase.words.len() && s.ipa == "t" && !end
            && next.is_some_and(|x| x.stress != Some(1))
            && out.last().is_some_and(|v| v.word_end == Some(true) && is_vowel(&v.ipa, body) && !matches!(v.ipa.as_str(), "ɚ" | "ɝ"))
        {
            s.ipa = "ɾ".into();
            s.dur = Some(0.031);
            s.aspirated = Some(false);
        }
        // In “I just got back”, go from the hiss straight into the
        // next consonant. Keep a vowel between the two noises. The
        // LA recordings give this word about a fifth of a second.
        if current == "just" && word > 0 && end && s.ipa == "t"
            && next.is_some_and(|c| !is_vowel(&c.ipa, body))
            && let [.., onset, vowel, hiss] = out.as_mut_slice()
            && onset.ipa == "dʒ" && vowel.ipa == "ʌ" && hiss.ipa == "s"
        {
            onset.dur = Some(0.068);
            vowel.ipa = "ə".into();
            vowel.stress = Some(0);
            vowel.dur = Some(0.083);
            hiss.dur = Some(0.084);
            hiss.word_end = Some(true);
            word += 1;
            continue;
        }
        // “I don't know” often comes out in a single beat. Keep a
        // short /d/ and rounded vowel for the negative. Share one /n/
        // across the boundary. Leave “I really don't know” emphatic.
        if current == "don't"
            && word > 0 && phrase.words[word - 1] == "i"
            && phrase.words.get(word + 1).is_some_and(|w| w == "know")
            && s.ipa == "d" && !end
            && let [v, n, t, onset, glide, ..] = iter.as_slice()
            && v.ipa == "oʊ" && n.ipa == "n" && t.ipa == "t" && t.word_end == Some(true)
            && onset.ipa == "n" && glide.ipa == "oʊ" && glide.word_end == Some(true)
        {
            let mut v = iter.next().unwrap();
            iter.next();
            iter.next();
            let mut onset = iter.next().unwrap();
            let mut glide = iter.next().unwrap();
            s.dur = Some(0.048);
            v.ipa = "ʊ".into();
            v.stress = Some(0);
            v.dur = Some(0.108);
            v.word_end = Some(true);
            onset.dur = Some(0.095);
            glide.dur = Some(if word + 2 == phrase.words.len() { 0.194 } else { 0.114 });
            glide.stress = Some(0);
            out.extend([s, v, onset, glide]);
            word += 2;
            continue;
        }
        // In a quick "probably" the lips often don't part at all for
        // the schwa. Make one closure instead of two and a long silence.
        // Keep the full three syllables when the word stands on its own.
        if current == "probably"
            && word + 1 < phrase.words.len()
            && s.ipa == "b"
            && !end
            && let [vowel, stop, ..] = iter.as_slice()
            && vowel.ipa == "ə" && stop.ipa == "b"
            && vowel.word_end != Some(true) && stop.word_end != Some(true)
        {
            iter.next();
            iter.next();
            out.push(s);
            continue;
        }
        // In "what do you" one tap bridges the two vowels. Keep the
        // first vowel with "what", and the reduced second one with "do".
        if s.ipa == "t"
            && end
            && word + 3 < phrase.words.len()
            && current == "what"
            && phrase.words[word + 1] == "do"
            && phrase.words[word + 2] == "you"
            && next.is_some_and(|x| x.ipa == "d" && x.word_end != Some(true))
        {
            s.ipa = "ɾ".into();
            s.dur = Some(0.027);
            iter.next();
            word += 1;
            out.push(s);
            continue;
        }
        // In “trying to think” the tongue tip makes one contact for
        // both words. Let the vowel glide straight into N, then lift
        // the velum and release as a short voiced stop. Without the
        // nasal this sounds like “try to”.
        if s.ipa == "aɪ" && !end && trying_to(&phrase.words, word)
            && let [v, nasal, stop, schwa, ..] = iter.as_slice()
            && v.ipa == "ɪ" && nasal.ipa == "ŋ" && nasal.word_end == Some(true)
            && stop.ipa == "t" && schwa.word_end == Some(true)
        {
            iter.next();
            let mut nasal = iter.next().unwrap();
            let mut stop = iter.next().unwrap();
            s.dur = Some(0.119);
            nasal.ipa = "n".into();
            nasal.dur = Some(0.044);
            stop.ipa = "d".into();
            stop.dur = Some(0.024);
            stop.aspirated = Some(false);
            out.extend([s, nasal, stop]);
            word += 1;
            continue;
        }
        // Habitual "used to" has /st/. Preserve the /zd/ of the verb
        // in "used the..." and in a passive like "was used to open".
        if s.ipa == "z"
            && !end
            && current == "used"
            && phrase.words.get(word + 1).is_some_and(|w| w == "to")
            && (word == 0 || !matches!(phrase.words[word - 1].as_str(), "be" | "is" | "was" | "are" | "were" | "been" | "being"))
            && next.is_some_and(|n| n.ipa == "d" && n.word_end == Some(true))
        {
            s.ipa = "s".into();
            s.dur = Some(0.084);
            iter.next();
            s.word_end = Some(true);
            out.push(s);
            word += 1;
            continue;
        }
        // A single nasal contact for the /nt/ of "twenty", "winter".
        // It has to follow a stressed vowel and lead into an unstressed
        // one in the same component. Keep /nt/ in "want it", "entire".
        if s.ipa == "n"
            && !s.component_start
            && !end
            && out.last().is_some_and(|v| v.stress == Some(1) && is_vowel(&v.ipa, body) && v.word_end != Some(true))
            && next.is_some_and(|t| t.ipa == "t" && t.word_end != Some(true) && !t.component_start)
            && iter
                .as_slice()
                .get(1)
                .is_some_and(|v| !v.component_start && v.stress == Some(0) && matches!(v.ipa.as_str(), "ə" | "ɚ" | "i" | "oʊ"))
        {
            iter.next();
            s.dur = Some(0.071);
            out.push(s);
            continue;
        }
        // The full four-syllable reading of "actually" can sound
        // emphatic in the middle of a sentence. Reduce /tʃuə/ to /tʃə/.
        if current == "actually" && word > 0 && !end && s.ipa == "u" && next.is_some_and(|n| n.ipa == "ə") {
            iter.as_mut_slice()[0].dur = Some(0.085);
            continue;
        }
        // A weak prevocalic ER has two movements. Curl the tongue in the
        // onset of the next syllable, leaving the vowel audible in "around".
        if !end && s.ipa == "ɚ" && next.is_some_and(|n| is_vowel(&n.ipa, body) && !n.component_start) {
            s.ipa = "ə".into();
            s.dur = Some(0.077);
            out.push(s);
            out.push(Segment { dur: Some(0.047), stress: Some(0), ..Segment::new("ɹ") });
            continue;
        }
        // Before a consonant the nasal can be the only closure in weak
        // "and". Keep the release before a vowel and across a pause.
        if current == "and"
            && s.ipa == "n"
            && next.is_some_and(|d| d.ipa == "d" && d.word_end == Some(true))
            && iter.as_slice().get(1).is_some_and(|n| !is_vowel(&n.ipa, body) && n.ipa != "j")
        {
            iter.next();
            s.word_end = Some(true);
            word += 1;
            out.push(s);
            continue;
        }
        // Across a word boundary a tap can lead even into a stressed
        // vowel ("get out", "pick it up"). Keep the closure in a cluster.
        if end
            && matches!(s.ipa.as_str(), "t" | "d")
            && !s.component_start
            && out.last().is_some_and(|v| {
                v.word_end != Some(true)
                    && is_vowel(&v.ipa, body)
                    && (v.stress == Some(0) || matches!(current, "get" | "got" | "put" | "let" | "not" | "at" | "it"))
            })
            && next.is_some_and(|n| is_vowel(&n.ipa, body))
        {
            s.ipa = "ɾ".into();
        }
        if current == "the" && s.ipa == "ə" && end && next.is_some_and(|n| is_vowel(&n.ipa, body)) {
            s.ipa = "i".into();
        }
        if !end
            && s.ipa == "ə"
            && matches!(current, "for" | "your")
            && next.is_some_and(|n| n.ipa == "ɹ" && n.word_end == Some(true))
        {
            if iter.as_slice().get(1).is_some_and(|after| is_vowel(&after.ipa, body)) {
                // Linking R begins the next syllable. After /f/ a 40 ms schwa
                // disappears into frication, leaving /fɹ/ in "for a walk".
                s.ipa = "o".into();
                s.dur = Some(0.086);
                iter.as_mut_slice()[0].dur = Some(0.055);
            } else {
                s.ipa = "ɚ".into();
                iter.next();
                s.word_end = Some(true);
            }
        } else if end
            && let Some(n) = next
            && n.word_end != Some(true)
        {
            let next_word = phrase.words[word + 1].as_str();
            match (s.ipa.as_str(), n.ipa.as_str(), next_word) {
                // In "let him in" the tongue taps straight into the weak
                // vowel. Keep a separate H after a cluster or a rhotic,
                // before subject "he", and on the last word of the phrase.
                ("t" | "d", "h", "his" | "him" | "her")
                    if word + 2 < phrase.words.len()
                        && out.last().is_some_and(|v| {
                            v.word_end != Some(true) && is_vowel(&v.ipa, body) && !matches!(v.ipa.as_str(), "ɝ" | "ɚ")
                        }) =>
                {
                    iter.next();
                    s.ipa = "ɾ".into();
                    s.dur = Some(0.028);
                }
                // Give "would have" the tap and weak vowel of "would've".
                // Keep the word end on the tap, and the V with "have".
                (_, "h", "have") if phrase.words.get(word + 2).is_some_and(|w| modal_perfect(current, w)) => {
                    iter.next();
                    if matches!(current, "would" | "could" | "should" | "might")
                        && let Some(v) = out.last_mut().filter(|v| is_vowel(&v.ipa, body))
                    {
                        // In "might" the jaw has farther to travel before
                        // the tongue tip can reach the ridge.
                        let glide = current == "might";
                        if !glide {
                            v.ipa = "ʊ".into();
                        }
                        v.dur = Some(if glide { 0.115 } else { 0.089 });
                        s.ipa = "ɾ".into();
                        s.dur = Some(if glide { 0.032 } else { 0.026 });
                    }
                }
                ("d" | "t", "j", "you" | "your") if word + 2 < phrase.words.len() => {
                    s.ipa = if s.ipa == "t" { "tʃ" } else { "dʒ" }.into();
                    s.dur = Some(0.094);
                    iter.next();
                }
                ("t", "t", "to") => {
                    // "Want to" before another word can go straight from
                    // the nasal to the schwa. Keep the stop in "I want to."
                    if current == "want"
                        && word + 2 < phrase.words.len()
                        && let Some(n) = out.last_mut().filter(|p| p.ipa == "n" && p.word_end != Some(true))
                    {
                        n.word_end = Some(true);
                        n.dur = Some(0.060);
                        iter.next();
                        word += 1;
                        continue;
                    }
                    s.aspirated = Some(false);
                    // A reduced “gotta” has a tap. “Right to” keeps one voiceless
                    // release. Tapping every /t+t/ here made “sheet to” sound like “sheet of”.
                    if current == "got" && word + 2 < phrase.words.len() {
                        s.ipa = "ɾ".into();
                    } else if out.last().is_some_and(|p| is_vowel(&p.ipa, body)) {
                        s.dur = Some(0.086);
                    }
                    iter.next();
                }
                _ => {}
            }
        }
        word += usize::from(s.word_end == Some(true));
        out.push(s);
    }
}

/// Choose between dictionary variants and light or full forms of auxiliaries.
/// Absolute durations here reserve time for sounds that a normal reduction loses.
fn pronunciation(phones: &mut [Segment], words: &[String], i: usize, body: BodyMix) {
    let word = words[i].trim_matches('\'');
    let final_word = i + 1 == words.len();
    let prominent = final_word || i == 0;
    let weak_have = word == "have" && phones.len() == 2;
    let prev = i.checked_sub(1).map(|j| words[j].as_str());
    let next = words.get(i + 1).map(String::as_str);
    // The dictionary lists the verb ("to perfect") before the adjective.
    // Keep that verb after a modal, an infinitive marker or a personal subject.
    let adjective = word == "perfect"
        && !prev.is_some_and(|p| {
            ["to", "shall", "will", "can", "could", "would", "should", "might", "must", "i", "we", "you", "they", "and"]
                .contains(&p)
        });
    let object = next.is_some_and(|w| {
        ["a", "an", "the", "my", "your", "his", "her", "our", "their", "some", "one", "this", "that", "these", "those"]
            .contains(&w)
    });
    let full_had = prominent || object || next == Some("to");
    // The dictionary gives the noun in “a good use of time”. Look
    // for an object, a subject or an auxiliary in “could use a break”.
    // A preceding “to” also suggests the verb, except in “put it to use”.
    let verb_use = word == "use"
        && next != Some("of")
        && (object
            || matches!(next, Some("it" | "me" | "us" | "them" | "him" | "mine"))
            || prev.is_some_and(|w| {
                ["i", "you", "we", "they", "can", "could", "would", "will", "should", "may", "might", "must", "please"]
                    .contains(&w)
                    || w.ends_with("n't")
                    || w.ends_with("'ll")
                    || w.ends_with("'d")
            })
            || prev == Some("to") && !words[i.saturating_sub(4)..i].iter().any(|w| w == "put")
            || i == 0 && !final_word && next != Some("by"));
    // Match the dictionary's “e-mail” family. A weak first syllable
    // disappears after the article, leaving “the mail”.
    if matches!(word, "email" | "emails" | "email's" | "emailed" | "emailing")
        && let [first, m, second, ..] = phones
        && first.ipa == "i" && m.ipa == "m" && second.ipa == "eɪ"
    {
        first.stress = Some(1);
        second.stress = Some(2);
    }
    // Some dictionary pronunciations use the unstressed ending of "city"
    // in weekday names. Use secondary stress and the vowel of "day".
    let plain = word.strip_suffix("'s").or_else(|| word.strip_suffix('s')).unwrap_or(word);
    if matches!(plain, "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday")
        && let Some(last) = phones.iter_mut().rev().find(|s| is_vowel(&s.ipa, body))
        && last.ipa == "i"
    {
        last.ipa = "eɪ".into();
        last.stress = Some(2);
    }
    if !final_word {
        pickup(phones, words, i, body);
    }
    for p in phones {
        match (word, p.ipa.as_str()) {
            ("use", "s") if verb_use => p.ipa = "z".into(),
            ("perfect", "ɚ" | "ɝ") if adjective => {
                p.ipa = "ɝ".into();
                p.stress = Some(1);
            }
            ("perfect", "ɛ") if adjective => {
                p.ipa = "ɪ".into();
                p.stress = Some(0);
                p.dur = Some(0.088);
            }
            // CMUdict gives standalone "Los" the vowel in GOAT.
            // In the English name of the city it is the vowel in LOT.
            ("los", "oʊ") if next == Some("angeles") => p.ipa = "ɑ".into(),
            ("on", "ə") => p.ipa = "ɑ".into(),
            ("or", "ə") if prominent => {
                p.ipa = "ɔ".into();
                p.dur = Some(0.085);
            }
            ("should", "ə") if prominent => {
                p.ipa = "ʊ".into();
                p.dur = Some(0.088);
            }
            // A can of soup has a stressed vowel even in mid-phrase.
            ("can", "ə") if matches!(prev, Some("a" | "the" | "my" | "your" | "his" | "her" | "our" | "their")) => {
                p.ipa = "æ".into();
                p.stress = Some(1);
            }
            ("can", "ə") if prominent => p.ipa = "æ".into(),
            ("could" | "would", "ə") if prominent => p.ipa = "ʊ".into(),
            ("had", "ə") if full_had => {
                p.ipa = "æ".into();
                p.dur = Some(0.103);
            }
            ("have", "ə" | "æ") if weak_have => {
                p.ipa = "ə".into();
                p.stress = Some(0);
                p.dur = Some(0.082);
            }
            ("have", "ə") => {
                p.ipa = "æ".into();
                if !prominent {
                    p.dur = Some(0.107);
                }
            }
            ("that", "ə") if !prominent => {
                p.ipa = "æ".into();
                p.dur = Some(0.095);
            }
            ("are", "ə") if prominent => p.ipa = "ɑ".into(),
            ("that", "ə") if prominent => {
                p.ipa = "æ".into();
                p.stress = Some(1);
            }
            ("there" | "their", "ə") => p.ipa = "ɛ".into(),
            // A little voiced breath on an unstressed pronoun. A full
            // /h/ opened a conspicuous gap in "he said he's sorry".
            ("his" | "her" | "him" | "he" | "he's" | "he'll" | "he'd", "h") if !prominent => {
                p.ipa = "ɦ".into();
                p.dur = Some(0.045);
            }
            ("her" | "were", "ɝ") if !final_word => p.ipa = "ɚ".into(),
            _ => {}
        }
    }
}

/// A light pickup before a verb, including both words when
/// "I would" is written out. Keep the two word boundaries.
fn pickup(phones: &mut [Segment], words: &[String], i: usize, body: BodyMix) {
    let word = words[i].trim_matches('\'');
    let prev = i.checked_sub(1).map(|j| words[j].as_str());
    let before_verb =
        ["would", "will", "can", "could", "should", "might", "have", "had", "am", "was", "want", "wanna", "gotta", "did", "do"]
            .contains(&words[i + 1].as_str());
    let after_subject = matches!(prev, Some("i" | "you" | "he" | "she" | "we" | "they" | "it"));
    let contraction = word.split_once('\'').is_some_and(|(s, aux)| {
        matches!(s, "i" | "he" | "she" | "we" | "you" | "it" | "they") && matches!(aux, "d" | "ve" | "ll" | "m" | "s" | "re")
    });
    for p in phones.iter_mut() {
        if contraction {
            p.stress = Some(0);
        }
        if p.dur.is_none() {
            match (word, p.ipa.as_str()) {
                // Preserve both targets. "They went" and "they were" can
                // otherwise leave only 55 ms between tongue and lips.
                ("they", "eɪ") if i == 0 => p.dur = Some(0.099),
                ("i", "aɪ") if before_verb => p.dur = Some(0.093),
                ("would" | "will", "w") if after_subject => p.dur = Some(0.045),
                ("would" | "will", "ə" | "ɪ") if after_subject => p.dur = Some(0.048),
                ("would", "d") if after_subject => p.dur = Some(0.042),
                ("and", "ə") => {
                    // Starting a phrase on schwa brought the voice in
                    // before the tongue moved. Give "and I" a short,
                    // open [ɛ] pickup. Keep medial "and" reduced.
                    if i == 0 {
                        p.ipa = "ɛ".into();
                    }
                    p.dur = Some(0.048);
                }
                // /dʊ jə/ after a pause, /də jə/ inside the question.
                // Coalescing both as /dʒə/ obscured "do" vs "did".
                ("do", "u") if i + 2 < words.len() && words[i + 1] == "you" => {
                    p.ipa = if i == 0 { "ʊ" } else { "ə" }.into();
                    p.dur = Some(0.052);
                }
                ("you", "j") if prev == Some("do") => p.dur = Some(0.036),
                ("you", "u") if prev == Some("do") => {
                    p.ipa = "ə".into();
                    p.dur = Some(0.067);
                }
                // Keep the main verb audible in "what do you do for work?"
                ("do", "u") if after_subject => p.dur = Some(0.130),
                ("want", _) if i + 2 < words.len() && words[i + 1] == "to" && is_vowel(&p.ipa, body) => p.dur = Some(0.125),
                // After /mg/ the tongue is still forward. Give it a
                // short, low back target so "gonna" doesn't sound like "genna".
                ("gonna", "ɑ") => p.dur = Some(0.073),
                (_, "aɪ") if contraction => p.dur = Some(0.117),
                _ => {}
            }
        }
    }
}
