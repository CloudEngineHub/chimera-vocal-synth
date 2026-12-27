//! Syllable accents, declination and phrase endings for the spoken voice.

use super::{Boundary, female_weight};
use crate::anatomy::human::{ArticKey, BodyMix};
use crate::control::score::{ControlKey, Gesture, Targets};
use crate::math::{PI, cos, pow};
use crate::phonetics::planner::{EXHALE_LABEL, PlanOptions, expand};
use crate::phonetics::{Plan, PlannedSegment, Segment};

/// One contour takes the place of the shared planner's note targets.
pub(super) fn voice(plan: &mut Plan, input: &[Segment], opts: &PlanOptions, tone: Boundary, accent: usize, quick: bool) {
    let beats = nuclei(input, &plan.segments);
    // A line with no vowel ("Hmm.", "Shh!") keeps the shared pitch but still takes the
    // speaking posture below: the engine reads the FAUCES mark as "a California line".
    if !beats.is_empty() {
        plan.gestures.retain(|g| !g.targets.has(ControlKey::F0));
        Contour::new(plan, &beats, tone, accent, quick, opts.body).apply(plan, opts);
    }
    // Keep some narrowing above the glottis, but leave the outlet
    // about 1 cm² on the adult template. A tighter ring and squeezed
    // false folds gave even oral vowels a pinched sound. Release both
    // further with the opening of the true folds in "way home".
    for g in &mut plan.gestures {
        if g.label_str() == "breath" {
            g.targets.set(ArticKey::Epilarynx, 0.53).set(ArticKey::Ventricular, 0.30);
            g.targets.set(ControlKey::FAUCES, 1.0);
        } else if matches!(g.label_str(), "h" | "aspiration" | "voiceless")
            && g.targets.get(ControlKey::ABDUCTION).unwrap_or(0.) > 0.14
        {
            g.targets.set(ArticKey::Epilarynx, 0.32).set(ArticKey::Ventricular, 0.);
        }
    }
}

/// Only from rest. Between clauses the folds are still recovering from
/// the preceding exhale, even on a vowel like the second "I" in "I did. I...".
pub(super) fn vowel_onset(plan: &mut Plan, speed: f64) {
    let Some(first) = plan.segments.first() else {
        return;
    };
    if first.kind != "vowel" || first.ipa == "ə" {
        return;
    }
    // On "ice" the first accent could start the voice while the tongue
    // was still at rest. Bring up the breath during the approach to the
    // vowel, then let the accent take over. Leave the weak pickup in
    // "a little" or "about" light.
    let start = first.t0;
    let speed = speed.min(1.7);
    let accent = start - 0.037 / speed;
    for g in &mut plan.gestures {
        if !g.targets.has(ControlKey::BREATH) {
            continue;
        }
        if g.label_str() == "breath" {
            g.t0 = (start - 0.002 / speed).min(g.t1);
            g.ramp_in = 0.058 / speed;
        } else if g.t0 - g.ramp_in < accent {
            g.ramp_in = (g.t0 - accent).max(0.004);
        }
    }
    // On a stressed vowel, keep the folds in contact longer for the
    // first few pulses. Ease into regular voicing without a full stop.
    if first.stress == Some(1) {
        let contact = Targets::default().with(ControlKey::CREAK, 0.96);
        plan.gestures.push(Gesture::new(start - 0.077, start - 0.010 / speed, 0.036, 0.032 / speed, 1., contact).label("onset"));
    }
}

#[derive(Clone, Copy)]
struct Nucleus {
    start: f64,
    end: f64,
    stressed: bool,
    /// Short F0 perturbation after an obstruent and the smaller intrinsic effect of vowel height.
    onset: f64,
    height: f64,
    /// Extra breath support for a close or reduced vowel.
    support: f64,
    /// A voiced approach can carry a high tone into a falling accent.
    early: bool,
    /// One sonorant or tap joins this vowel directly to another.
    linked: bool,
}

impl Nucleus {
    fn centre(self) -> f64 {
        self.start + 0.55 * (self.end - self.start)
    }
}

/// The phonological unit of accent is a syllable, not an expanded diphthong target.
fn nuclei(input: &[Segment], planned: &[PlannedSegment]) -> Vec<Nucleus> {
    let mut out = Vec::new();
    let mut j = 0;
    for (i, s) in input.iter().enumerate() {
        let pos = j;
        let first = &planned[j];
        j += expand(&s.ipa).map_or(1, <[_]>::len);
        if first.kind != "vowel" {
            continue;
        }
        let onset = match i.checked_sub(1).map(|k| input[k].ipa.as_str()) {
            Some("p" | "t" | "k" | "s" | "ʃ" | "f" | "θ" | "tʃ") => 1.0,
            Some("d" | "b" | "g" | "m" | "n" | "v") => -0.3,
            _ => 0.0,
        };
        let height = match s.ipa.as_str() {
            "i" | "ɪ" | "u" | "u̟" | "ʉ̟" => 0.5,
            "ɑ" | "ɑ̹" | "æ̠" => -0.3,
            _ => 0.0,
        };
        let support = match s.ipa.as_str() {
            "i" | "u" | "u̟" | "ʉ̟" => 1.,
            "ɪ" | "ʊ" | "ʊ̟" | "ɪ̞" => 0.68,
            "ɚ" | "ɝ" | "ə" => 0.52,
            "o̟ʊ" | "oʊ" | "eɪ" => 0.38,
            _ => 0.,
        };
        let early = i > 0
            && (input[i - 1].word_end == Some(true)
                || planned[pos - 1].kind == "vowel"
                || matches!(input[i - 1].ipa.as_str(), "w" | "j" | "l" | "ɹ" | "m" | "n" | "ŋ" | "v" | "ð" | "z"));
        let linked = i >= 2
            && planned[pos - 2].kind == "vowel"
            && matches!(input[i - 1].ipa.as_str(), "m" | "n" | "ɱ" | "ŋ" | "l" | "ɫ" | "j" | "w" | "ɹ" | "ɾ");
        out.push(Nucleus {
            start: first.t0,
            end: planned[j - 1].t1,
            stressed: s.stress == Some(1),
            onset,
            height,
            support,
            early,
            linked,
        });
    }
    out
}

/// The same pair of ramps used by the score, here in semitones.
fn melody(points: &[(f64, f64)], t: f64) -> f64 {
    let i = points.partition_point(|&(u, _)| u < t);
    if i == 0 {
        return points[0].1;
    }
    let (a, lo) = points[i - 1];
    let Some(&(b, hi)) = points.get(i) else { return lo };
    lo + 0.5 * (hi - lo) * (1.0 - cos(PI * (t - a) / (b - a)))
}

/// Local laryngeal movements around a consonant. Obstruents lower f0
/// during voicing, voiceless ones raise it at release (Krug et al.,
/// JASA 2021). Begin slightly early for the instrument's 30 ms glide.
/// At equal weights a local gesture contributes half the requested shift.
fn inflections(plan: &mut Plan, tune: &[(f64, f64)], base: f64) {
    for (i, pair) in plan.segments.windows(2).enumerate() {
        let s = &pair[0];
        if pair[1].kind != "vowel" || s.t0 < tune[0].0 || s.t1 > tune[tune.len() - 1].0 {
            continue;
        }
        // Between vowels, let the accent and transglottal pressure
        // carry the pitch across the join. A second gesture put a
        // little jump on every nasal in “I mean ... anymore” and
        // doubled the dip in “the other one”.
        if i > 0 && plan.segments[i - 1].kind == "vowel"
            && matches!(s.ipa.as_str(), "m" | "n" | "ŋ" | "w" | "j" | "ɹ" | "l" | "ɫ" | "ð")
        {
            continue;
        }
        let d = s.t1 - s.t0;
        let (t, attack, release, amount) = match s.ipa.as_str() {
            "f" | "θ" | "ʃ" | "s" => (s.t1 - 0.015, 0.68 * d, 0.058, 3.62),
            "p" | "t" | "tʃ" | "k" => (s.t1 - 0.015, 0.68 * d, 0.058, 1.92),
            "v" | "z" | "ʒ" | "ð" | "b" | "d" | "g" | "dʒ" => (s.t0 + 0.38 * d, 0.62 * d, 0.58 * d, -2.17),
            // A sonorant can carry part of the following vowel's accent.
            // Avoid the sharp upwards step out of a low nasal.
            "m" | "n" | "ŋ" | "w" | "j" | "ɹ" | "l" | "ɫ" => {
                let rise = if matches!(s.ipa.as_str(), "m" | "n" | "ŋ") { 2.63 } else { 1.86 };
                (s.t0 + 0.28 * d, 0.48 * d + 0.019, 0.65 * d + 0.008, rise)
            }
            _ => continue,
        };
        let pitch = melody(tune, t);
        let scale = ((7.0 - pitch) / 3.0).clamp(0.0, 1.0);
        // Changes in transglottal pressure already give part of the
        // excursion. Avoid a separate accent on every consonant.
        let hz = base * pow(2.0, (pitch + 0.65 * amount * scale) / 12.0);
        plan.gestures
            .push(Gesture::new(t, t, attack, release, 1.25, Targets::default().with(ControlKey::F0, hz)).label("inflect"));
    }
}

/// Intersecting cosine ramps over the *whole* interval. The weights of two neighbours
/// add to one, so the voice never sags back to its base pitch between syllables.
fn intonate(plan: &mut Plan, mut points: Vec<(f64, f64)>, base: f64, start: f64) {
    points.retain(|(t, _)| *t >= start && *t <= plan.end);
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    // If an accent runs into the phrase edge in fast speech, keep the edge.
    let mut n = 0;
    for i in 0..points.len() {
        if n > 0 && points[i].0 - points[n - 1].0 < 0.022 {
            n -= 1;
        }
        points[n] = points[i];
        n += 1;
    }
    points.truncate(n);
    if points.is_empty() {
        return;
    }
    // The pitch glide rounds short peaks much more than long slopes.
    // Give the folds a little more to reach for at a quick reversal.
    let tune: Vec<_> = points
        .iter()
        .map(|&(t, st)| {
            let bend = 2. * st - melody(&points, t - 0.058) - melody(&points, t + 0.058);
            // At the top of the range (especially a short "Oh!") the voice
            // already reaches up. Do not amplify those peaks a second time.
            let depth = ((7.0 - st) / 3.0).clamp(0., 1.);
            (t, 0.875 * st + 0.21 + depth * (0.236 * bend).clamp(-1.64, 1.64))
        })
        .collect();
    inflections(plan, &tune, base);
    for (i, &(t, st)) in tune.iter().enumerate() {
        let attack = if i == 0 { 0.022 } else { t - points[i - 1].0 };
        let (until, release) = points.get(i + 1).map_or((plan.end, 0.04), |next| (t, next.0 - t));
        let hz = base * pow(2.0, st / 12.0);
        plan.gestures
            .push(Gesture::new(t, until, attack, release, 1.0, Targets::default().with(ControlKey::F0, hz)).label("pitch"));
    }
}

fn pressure(plan: &mut Plan, a: f64, b: f64, rise: f64, fall: f64, target: f64) {
    plan.gestures
        .push(Gesture::new(a, b.max(a), rise, fall, 2.4, Targets::default().with(ControlKey::BREATH, target)).label("stress"));
}

/// Phrase-level landmarks in seconds. Pitch points use semitones
/// relative to the speaking register until intonate() writes Hz.
struct Contour<'a> {
    beats: &'a [Nucleus],
    tone: Boundary,
    /// Syllable carrying the main accent and last stressed syllable.
    accent: usize,
    nuclear: usize,
    first: f64,
    finish: f64,
    high: f64,
    tail: f64,
    quick_fall: bool,
    /// How much time there is for a second full pitch excursion.
    recovery: f64,
    /// Share of the shorter adult folds in this instrument.
    short_folds: f64,
}

impl<'a> Contour<'a> {
    fn new(plan: &Plan, beats: &'a [Nucleus], tone: Boundary, accent: usize, quick: bool, body: BodyMix) -> Self {
        let first = plan.segments[0].t0;
        let last = beats[beats.len() - 1];
        let nuclear = beats.iter().rposition(|n| n.stressed).unwrap_or(beats.len() - 1);
        let focus = beats[accent];
        let edge = beats[nuclear];
        let short = beats.len() < 3;
        // A trailing weak syllable ("minutes", "coffee") can carry a
        // low plateau. Don't give it the same full falling accent as
        // a stressed final word. Amount in semitones, varying with
        // the distance from the last accent.
        let tail = if tone == Boundary::Fall && nuclear + 1 < beats.len() {
            let d = last.end - edge.end;
            (d * 7.5).min(1.83) * if nuclear == accent { 0.57 } else { 1.0 }
        } else {
            0.
        };
        let mut finish = last.end - 0.024;
        for s in plan.segments.iter().rev().take_while(|s| matches!(s.ipa.as_str(), "m" | "n" | "ŋ" | "ɫ" | "ɹ")) {
            finish += 0.68 * (s.t1 - s.t0);
        }
        finish = finish.max(first + 0.005);
        let span = finish - first;
        let high = match tone {
            Boundary::Emphasis => 6.74,
            Boundary::Question => 3.82,
            _ if short => 4.38,
            _ => (4.45 + 0.74 * (span - 1.) + 0.31 * focus.onset).clamp(4.15, 6.35),
        };
        // In long conversational statements the last stress often gets
        // another accent. Leave about two beats for the first rise and
        // fall and the intervening low before starting the next rise.
        let quick_fall = quick && tone == Boundary::Fall;
        let gap = edge.start - focus.start;
        let recovery = if quick_fall { ((gap - 0.48) / 0.44).clamp(0., 1.) } else { 0. };
        let short_folds = body.female * (1. - body.child);
        Self { beats, tone, accent, nuclear, first, finish, high, tail, quick_fall, recovery, short_folds }
    }

    fn rising(&self) -> bool {
        matches!(self.tone, Boundary::Question | Boundary::Continue(_) | Boundary::Lead | Boundary::Offer)
    }

    fn register(&self, opts: &PlanOptions) -> f64 {
        let span = self.finish - self.first;
        // A conversational register, still relative to the selected instrument.
        let register = 1.0 + (0.050 - 0.186 * opts.body.female) * (1.0 - opts.body.child);
        // Short responses and questions are spoken higher. A longer
        // statement starts high and gradually settles in the lower register.
        let rise = match self.tone {
            Boundary::Wh => 0.86,
            Boundary::Question => 1.58,
            Boundary::Lead => 0.28,
            Boundary::Offer => -0.33,
            Boundary::Continue(_) => 0.64,
            Boundary::Emphasis => 1.32,
            Boundary::Fall => -0.38,
        };
        let span_st = ((1.62 - span) * 0.88).clamp(-0.72, 0.96);
        // The shorter adult folds already get a lower centre from
        // register. A full extra semitone took them down to about
        // 170 Hz even in the middle of a conversational phrase.
        let lower = 1.0 - opts.body.child - 0.58 * self.short_folds;
        opts.f0.unwrap_or(110.) * register * pow(2.0, (rise + span_st - lower) / 12.0)
    }

    fn apply(&self, plan: &mut Plan, opts: &PlanOptions) {
        let start = self.first - 0.040;
        let mut points = vec![(start, if self.tone == Boundary::Wh { 2.84 } else { 0.62 })];
        let ending = self.ending(plan, opts.body, start);
        let boundary = ending[0].0;
        self.accents(plan, &mut points, boundary, start);
        points.extend(ending);
        self.release(plan);
        self.declination(&mut points, start);
        self.range(&mut points, opts.body, boundary);
        intonate(plan, points, self.register(opts), start);
    }

    /// The small rises come out much flatter after the folds have
    /// followed the score. Expand the phrase around its speaking pitch,
    /// saving headroom for the highest accents and final questions.
    fn range(&self, points: &mut [(f64, f64)], body: BodyMix, boundary: f64) {
        let span = (self.finish - self.first).max(0.13);
        let scale = 1. + (0.46 + 0.09 * female_weight(body)) * (1. - 0.8 * body.child);
        let shift = -0.27 - 0.42 * female_weight(body);
        let last = points.iter().map(|p| p.0).fold(0., f64::max);
        for (at, pitch) in points {
            // Let the short folds reach higher on the interior accents.
            // The edge has its own movement. Widening it too put a
            // second upward jump in the last vowel of “we should go”.
            let reach = if *at < boundary { self.short_folds } else { 0. };
            let scale = scale + 0.24 * reach;
            let pos = ((*at - self.first) / span).clamp(0., 1.);
            // Start below the first accent. Without the short climb
            // "we'll see" starts high and sits on one note. Keep the
            // final drop modest in the lower register.
            let onset = (1. - (*at - self.first).max(0.) / 0.220).max(0.);
            let start = 1.4 * (1. - 1.7 * pos).max(0.) - 3.2 * onset;
            let fall = if self.rising() { 0. } else { 0.7 * pos * pos };
            let edge = if matches!(self.tone, Boundary::Question | Boundary::Offer) && *at >= last - 0.060 { 1. } else { 0. };
            // Spread the prominence across both accents without
            // flattening the contrast between peaks and valleys.
            let reset = 1.5 * self.recovery * (pos - 0.5);
            let target = reset + 1.12 + (*pitch - 1.12) * scale + start - fall + shift - edge;
            let target = target + self.recovery * (1. - 0.8 * body.child) * (0.35 * (target - 1.5));
            let target = target + 1.14 * reach * (*pitch - 1.12).max(0.);
            // When a call is squeezed into a single beat, the phrase
            // reset and accent coincide. Ease into the top two semitones
            // so even a fast "Oh!" stays inside the speaking register.
            let top = (target - 6.5).max(0.);
            *pitch = target - top * top / (2. + top);
            if self.tone == Boundary::Wh {
                // Start high, then settle. Expanding the accents as
                // far as in an exclamation gave “How are you?” a
                // full octave dive. Keep about half the excursion,
                // centred a little above the speaking pitch.
                *pitch = 0.55 * *pitch + 1.25;
            }
        }
    }

    /// Give the edge tone first claim on the remaining time.
    fn ending(&self, plan: &Plan, body: BodyMix, start: f64) -> Vec<(f64, f64)> {
        let Self { beats, tone, accent, nuclear, first, finish, high, tail, quick_fall, recovery, .. } = *self;
        let span = finish - first;
        let last = beats[beats.len() - 1];
        let focus = beats[accent];
        let edge = beats[nuclear];
        let mut ending = Vec::new();
        match tone {
            // A light reply like “I dunno” can have no stressed vowel.
            // Let it settle as a whole. A last-syllable accent here
            // sounds like a new question even with a falling boundary.
            Boundary::Fall if quick_fall && last.linked && beats.len() >= 3 && beats.iter().all(|b| !b.stressed) => {
                let span = finish - start;
                ending.extend([(start + 0.39 * span, 2.8), (start + 0.80 * span, 1.1), (finish, 0.)]);
            }
            // "Hey!" and "Hi!" come in high after the /h/. Crest
            // early and let the folds slow through the long glide.
            // A full emphatic fall sounded like a second accent.
            Boundary::Emphasis
                if matches!(&plan.segments[..], [h, a, b]
                    if h.ipa == "h" && matches!((a.ipa.as_str(), b.ipa.as_str()), ("e", "i") | ("a", "ɪ"))) =>
            {
                let peak = (edge.start + 0.245 * (edge.end - edge.start)).min(finish - 0.04).max(start + 0.025);
                ending.extend([((peak - 0.145).max(start), 0.96), (peak, 6.1), (finish, -1.08)]);
            }
            Boundary::Question => {
                // Ritchart & Arvaniti (2014, Fig. 4): the rise in a
                // yes/no question includes the last stressed vowel.
                // Allow for the glide into the low target. Keep it
                // audible after a voiceless onset or at the very start.
                let offset = if nuclear == 0 {
                    0.065
                } else if edge.onset > 0. {
                    0.
                } else {
                    -0.085 * (1. - female_weight(body))
                };
                let low = (edge.start + offset).clamp(finish - 0.36, finish - 0.145).max(start);
                if nuclear == accent && low > start + 0.11 {
                    ending.push((low - 0.125, 3.05));
                }
                let top = (finish - 0.025).min(low + 0.30).max(low + 0.025);
                ending.extend([(low, -1.3), (top, 5.2)]);
            }
            Boundary::Offer => {
                // Ritchart & Arvaniti (2014): in Southern Californian
                // statements the turn is later and about half the size
                // of a yes/no rise. Leave room for pitch to catch up
                // before a coda stop interrupts the glottal flow.
                let stop = plan.end - last.end > 0.03 && finish < last.end;
                let lag = if stop { 0.115 } else { 0.092 };
                let high = if stop { 3.6 } else { 3.02 };
                // The loss of pressure at release also lowers pitch.
                // Keep the lead-in near the speaking level: dipping
                // another two semitones made "home" a full question.
                ending.extend([((finish - lag - 0.085).max(start), 0.), (finish - lag, -0.4), (finish - 0.011, high)]);
            }
            Boundary::Lead | Boundary::Continue(_) => {
                let top = if tone == Boundary::Lead { 3.72 } else { 4.38 };
                ending.extend([((finish - 0.17).max(start), -1.81), (finish - 0.095, -1.31), (finish - 0.012, top)]);
            }
            _ => {
                let final_accent = nuclear == accent;
                let t = if final_accent { edge.centre() - 0.035 } else { edge.start + 0.36 * (edge.end - edge.start) - 0.04 };
                // In “we should go” a late primary accent made the
                // pitch dip, jump up and dive all on one vowel. Start
                // the rise earlier and make it smaller. Keep a short
                // reply like “no” and an emphatic “go!” distinct.
                let settle = tone == Boundary::Fall && beats.len() > 1 && final_accent && nuclear + 1 == beats.len();
                let lead = if settle { 0.060 } else { 0. };
                let pt = (t.min(finish - 0.124) - lead).max(start) + 0.024 * recovery;
                let after = edge.start - focus.start;
                let level = if settle {
                    high - 1.51
                } else if final_accent {
                    high - 0.31
                } else if tone == Boundary::Wh {
                    1.13
                } else {
                    0.74 + 0.64 * after.min(1.5) + 0.39 * edge.onset - 0.54 * tail + 4.75 * recovery
                };
                let drop = match tone {
                    Boundary::Wh | Boundary::Emphasis => -2.82,
                    _ => (-0.14 - 0.42 * (span - 1.)).clamp(-1.5, -0.21),
                } - (1.0 - body.female) * (1.0 - body.child) * 0.57
                    - 1.07 * (1.8 - span).clamp(0., 1.);
                let low = if settle { 0. } else if final_accent { -1.27 } else { -0.86 };
                // The folds already slow as the pressure falls. A full
                // descent in a short conversational beat made even "go"
                // dive through the bottom of the register. Ease the last
                // part of the fall, less so on a trailing weak syllable.
                let drop = if quick_fall { drop + 1.65 - 0.5 * tail } else { drop };
                let floor = drop + tail + if quick_fall { 0.30 } else { 0. };
                ending.extend([
                    (pt - if final_accent { 0.157 } else { 0.108 + 0.036 * recovery }, low),
                    (pt, level),
                    ((pt + 0.137).min(finish), drop + 0.72 + 0.46 * tail),
                    (finish, floor),
                ]);
            }
        }
        ending
    }

    fn accents(&self, plan: &mut Plan, points: &mut Vec<(f64, f64)>, limit: f64, start: f64) {
        let Self { beats, tone, accent, nuclear, first, finish, high, .. } = *self;
        let span = finish - first;
        let focus = beats[accent];
        let edge = beats[nuclear];
        let short = beats.len() < 3;
        // A high target reached late in the accent after a low lead-in. Allow a smaller
        // rise earlier in a long group. Fit the two shoulders around the ending.
        let mut until = start;
        let mut previous = None;
        // A high tone can lead into the accent over a voiced onset or
        // crest in the following rhyme. Pinning every peak to mid-vowel
        // gave each successive stressed syllable the same little jump.
        // Keep the first accent on “how” in “How was your day?”.
        let slide = if accent == nuclear || (tone == Boundary::Wh && accent == 0) {
            0.0
        } else if focus.early && focus.start - first > 0.135 {
            -0.082
        } else {
            (0.44 * (beats[accent + 1].start - focus.start)).min(0.086)
        };
        let ft = focus.centre() - 0.034 + slide;
        // An early accent should still reach its vowel. In "we REALLY
        // liked it" the peak could land on the preceding pronoun.
        let ft = if focus.early { ft.max(focus.start + 0.025) } else { ft };
        // Expanding the accents for shorter folds left a deep dip
        // between them, e.g. on “the” in “found the keys”. Carry
        // pitch across an interior weak syllable, whether it has a
        // target of its own or lies on the flank of an accent. After
        // a voiceless release most of the lift is already there.
        let carry = |i: usize| {
            if i == 0 || i + 1 >= beats.len() || beats[i].stressed {
                0.
            } else if beats[i].onset > 0. {
                0.25 * self.short_folds
            } else {
                self.short_folds
            }
        };
        for (i, &b) in beats.iter().enumerate() {
            let pos = ((b.start - first) / span).min(1.);
            let main = i == accent;
            let secondary = !short
                && b.stressed
                && ((i < accent && previous.is_none() && focus.start - b.start > 0.39)
                    || (i > accent && edge.start - b.start > 0.47 && previous.is_some_and(|t| b.start - t > 0.47)));
            let strong = main || secondary;
            self.effort(plan, i, main, secondary, pos);
            if strong {
                previous = Some(b.start);
            }
            if main && (i != nuclear || matches!(tone, Boundary::Lead | Boundary::Continue(_) | Boundary::Offer)) || secondary {
                let pt = if main { ft.min(limit - 0.078) } else { (b.centre() - 0.088).max(start + 0.038) };
                // Carry an early rise into the next syllable. A quick
                // approach keeps the peak distinct from the vowel's
                // loudest moment in "we could grab coffee".
                let early = (1. - (pt - first).max(0.) / 0.65).max(0.);
                // Over a continuous voiced join, crest late in the
                // accented vowel. Starting that rise on the first
                // vowel made “my name” jump between two notes.
                let pt = if b.linked { b.start + 0.78 * (b.end - b.start) } else { pt + 0.061 * early };
                let pt = pt.min(limit - 0.078);
                let h = if main {
                    high + 0.49 * b.onset + b.height + 0.20 - 2.2 * self.recovery
                } else if i < accent {
                    2.43
                } else {
                    1.94
                } + 0.55 * early;
                let top = pt + if main { 0.033 } else { 0.017 };
                let dip = if main { -0.78 } else { -0.16 } + carry(i.saturating_sub(1));
                let end = top + if main { 0.161 } else { 0.121 };
                for point in [(pt - 0.156, dip), (pt - 0.014, h - 2.14), (top, h), (end, 0.15 + carry(i + 1))] {
                    if point.0 < limit - 0.034 {
                        points.push(point);
                    }
                }
                until = top + 0.217;
            } else if i < nuclear {
                let t = b.start - 0.025 + 0.23 * (b.end - b.start);
                if t > until && t < limit - 0.084 && (t - ft).abs() > 0.25 {
                    // Brief local pitch changes after an obstruent and with vowel height.
                    let lift = if b.stressed { 0.23 } else { carry(i) };
                    points.push((t, 0.45 - 1.7 * pos + 1.24 * b.onset + b.height + lift));
                }
            }
        }
    }

    fn effort(&self, plan: &mut Plan, i: usize, main: bool, secondary: bool, pos: f64) {
        let Self { beats, accent, nuclear, .. } = *self;
        let b = beats[i];
        let last = beats[beats.len() - 1];
        let strong = main || secondary;
        let lift = self.rising();
        let level = if main {
            1.078
        } else if secondary {
            1.033
        } else if i == nuclear {
            0.97
        } else if b.stressed {
            0.988
        } else {
            0.973
        };
        // Contact increases into the first accent and often eases before
        // final creak (Bird & Garellek 2019). Keep a steadier middle,
        // with a little more compression on the pitch accents.
        let mid = 0.5 * (b.start + b.end);
        let attack = (1.0 - (mid - beats[0].start) / 0.31).max(0.0);
        let release = if lift { 0.0 } else { (1.0 - (last.end - mid) / 0.38).max(0.) };
        let modal = if strong {
            0.96
        } else if b.stressed {
            0.82
        } else {
            0.76
        };
        let contact = (modal - 0.21 * attack - 0.18 * release).max(0.26);
        // With the shorter folds, let the back open a little during
        // the accent. Squeezing it shut gave “blue” a hard edge.
        let contact = contact * (1. - 0.16 * self.short_folds);
        // Let adduction span short voiced consonants. Narrower ramps
        // switched the folds back to the resting stroke for ~35 ms on
        // the /n/ and /ð/ of "on the way" despite continuous voicing.
        let from = b.start + 0.026;
        plan.gestures.push(
            Gesture::new(
                from,
                (b.end - 0.013).max(from),
                0.086,
                0.060,
                1.0,
                Targets::default().with(ControlKey::CONTACT, contact),
            )
            .label("contact"),
        );
        let taper = 0.084 * pos + if i >= nuclear && !lift && nuclear != accent { 0.102 } else { 0.0 };
        let pickup = matches!(self.tone, Boundary::Continue(_)) && beats.len() <= 2;
        let lead = (if pickup { 0.204 } else { 0.104 }) * (1.0 - 4.0 * pos).max(0.);
        // The smaller opening on a close vowel radiated a weak pulse
        // next to an open one. Carry a little more breath into the vowel.
        pressure(
            plan,
            b.start - 0.024,
            b.end - 0.036,
            if strong { 0.0836 } else { 0.04048 },
            0.08448,
            (level + 0.112 * b.support - taper + lead) * (1. - 0.053 * (attack + release)),
        );
    }

    fn release(&self, plan: &mut Plan) {
        let Self { beats, tone, first, finish, tail, .. } = *self;
        let short = beats.len() < 3;
        let span = finish - first;
        let lift = self.rising();
        pressure(
            plan,
            finish - 0.024,
            plan.end,
            0.115,
            0.041,
            if tone == Boundary::Offer {
                0.86
            } else if lift {
                0.94
            } else if short || self.quick_fall {
                0.72 + 0.012 * tail
            } else {
                0.645 + 0.012 * tail
            },
        );
        self.ease_breath(plan);
        if !lift && span > 0.17 {
            // Let the low register arrive while the last vowel is
            // still audible, before the pressure has died away.
            let creak = (0.42 + 0.14 * span).min(0.85) * (1. - 0.21 * tail);
            plan.gestures.push(
                Gesture::new(
                    (finish - 0.050).max(first),
                    plan.end,
                    0.172,
                    0.076,
                    1.0,
                    Targets::default().with(ControlKey::CREAK, creak * (1. - 0.18 * self.short_folds)),
                )
                .label("creak"),
            );
        }
    }

    fn ease_breath(&self, plan: &mut Plan) {
        let Some(c) = plan.segments.last() else { return };
        let last_start = self.beats[self.beats.len() - 1].start;
        // Both the speaking breath and the accent could persist as
        // the mouth opened. This gave "go" an audible puff and "did"
        // a second hiss, especially before another short phrase.
        let (ease, tail) = match c.ipa.as_str() {
            "d" => (0.078, 0.006),
            // A single emphatic beat puts the whole accent on the
            // seal in "wait". Ease off while the tip is still up.
            // Keep the air for clusters ("fast") and back stops.
            "t" if self.tone == Boundary::Emphasis && self.beats.len() == 1
                && matches!(plan.segments.as_slice(), [.., v, _] if v.kind == "vowel") => (0.070, 0.018),
            // Let the tongue release with a little more air behind
            // it. Taking this much away from a lip closure lost /p/.
            "t" | "k" | "g" => (0.030, 0.030),
            // With the tongue down again at the end of "mean?", the
            // pressure lag could voice a brief extra vowel after /n/.
            _ if c.kind == "nasal" => (0.085, -0.008),
            _ if matches!(c.kind.as_str(), "vowel" | "lateral" | "approximant") => (0.085, 0.),
            _ => return,
        };
        let ease = (0.5 * (plan.end - last_start)).min(ease);
        let from = plan.end - ease;
        for g in &mut plan.gestures {
            if g.label_str() == EXHALE_LABEL {
                if c.ipa == "d" {
                    g.t0 = plan.end;
                    g.ramp_in = 0.082;
                    g.targets.set(ControlKey::ABDUCTION, 0.16);
                } else if c.kind != "stop" {
                    g.t0 = plan.end + 0.032;
                    g.ramp_in = g.t0 - from;
                    g.strength = 2.;
                    g.targets.set(ControlKey::ABDUCTION, 0.106);
                }
            } else if g.targets.has(ControlKey::BREATH) && g.t1 > from {
                g.t1 = from.max(g.t0);
                g.ramp_out = (plan.end + tail - g.t1).max(0.020);
            }
        }
    }

    fn declination(&self, points: &mut Vec<(f64, f64)>, start: f64) {
        let Self { beats, tone, first, finish, .. } = *self;
        let short = beats.len() < 3;
        let span = finish - first;
        // Gradual declination across each group, a fresh start after a pause.
        for (t, v) in points.iter_mut() {
            *v += (1.28 + 0.4 * span).min(2.48) * (1. - ((*t - first) / span).clamp(0., 1.));
        }
        if let Boundary::Continue(i) = tone {
            // Don't start a new breath at the same high pitch on every item of a
            // list. A short lead-in rises through the second syllable.
            let step = f64::from(i.min(3));
            if i == 0 && matches!(beats, [a, b] if !a.stressed && b.stressed && b.linked) {
                // “You know,” and “I mean,” run together over a nasal.
                // Let the first syllable stay low. Reach up through
                // the second vowel instead of holding a high note.
                let d = finish - start;
                *points = vec![
                    (start, 2.18),
                    (start + 0.34 * d, 2.52),
                    (start + 0.66 * d, 3.42),
                    (finish - 0.003, 6.83),
                ];
            } else if short {
                *points = vec![(start, 2.18), (start + 0.57 * (finish - start), 3.81), (finish - 0.012, 4.32)];
            }
            for (_, st) in points.iter_mut() {
                *st = *st * (if short { 1. } else { 0.777 } - 0.062 * step) - 0.48 * step - if short { 0.86 } else { 0.56 };
            }
        }
    }
}
