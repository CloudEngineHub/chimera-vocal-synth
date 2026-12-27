//! Consonant gestures on the expanded timeline. A closure needs an open
//! route on release and enough room on both sides for the vowel to sound.

use super::rhythm::{article_adjustment, aspirated_l, hiss, medial_l, repeated_i, skt_adjustment, tap_advance, tap_before_n};
use super::vowels;
use super::female_weight;
use crate::anatomy::human::{ArticKey::*, BodyMix};
use crate::control::score::{ControlKey, Gesture, Targets};
use crate::phonetics::planner::{PlanOptions, VOICED_FRICATIVE_OPENING, expand, vowel_artic};
use crate::phonetics::{Plan, PlannedSegment, Segment};

/// Time beyond the usual 60 ms of preparation for a stop after a pause.
pub(super) fn extra_lead(ipa: &str) -> f64 {
    match ipa {
        "k" => 0.055,
        "d" => 0.040,
        _ => 0.,
    }
}

/// Two complementary ramps keep the speed continuous, even at a
/// closure strong enough to hold back an overlapping vowel target.
fn approach(g: &mut Gesture, start: f64, strength: f64) -> Gesture {
    let mut rest = Targets::default();
    for (key, _) in g.targets.iter() {
        if let ControlKey::Artic(k) = key {
            rest.set(k, crate::anatomy::human::NEUTRAL.get(k));
        }
    }
    g.ramp_in = (g.t0 - start).max(0.003);
    Gesture::new(start, start, 0.003, g.ramp_in, strength * g.strength, rest).label("approach")
}

/// Let the mouth close before lung pressure rises. The tongue starts at
/// rest after a pause. A strong closure gesture against that weak rest was
/// nearly a step even with a 30 ms ramp. The resulting thump and 25 ms of
/// voicing before "take" could be heard as an extra syllable.
pub(super) fn prepare_onset(plan: &mut Plan, speed: f64) {
    let Some(s) = plan.segments.first() else {
        return;
    };
    let start = s.t0 - 0.057 - extra_lead(&s.ipa);
    // With a voiced onset, rising all the way to speaking pressure
    // before the first gesture can add a little vowel before "read",
    // or a second release before the /d/ in "did". Bring the breath
    // up with the consonant. Keep the early start at faster rates.
    let rise = match s.ipa.as_str() {
        "d" | "b" | "g" | "l" | "ɫ" => 0.096,
        "w" | "ɹ" => 0.084,
        "m" | "n" | "j" => 0.071,
        "h" => 0.088,
        _ => 0.,
    };
    if rise > 0. {
        // In "do you" the tip could squeeze a short click out of the
        // mouth before the D. Approach from rest with the folds still
        // apart after inhalation. Close them as the breath builds so
        // the release can be voiced. A lighter rest lets the tip seal
        // early enough even on a fast pickup.
        if s.ipa == "d"
            && let Some(g) = plan.gestures.iter_mut().find(|g| g.label_str() == "d" && g.t0 < s.t0 && g.targets.has(TtY))
        {
            let rest = approach(g, start, 1. / 3.);
            let open = s.t0 - 0.080;
            let gap = Targets::default().with(ControlKey::ABDUCTION, 0.60);
            plan.gestures.push(Gesture::new(open, open, 0.014, 0.075, 2., gap).label("prepare"));
            plan.gestures.push(rest);
        }
        let time = rise / speed.min(1.6);
        for g in &mut plan.gestures {
            if !g.targets.has(ControlKey::BREATH) {
                continue;
            }
            if g.label_str() == "breath" {
                g.t0 = (s.t0 - 0.060 + time).min(g.t1);
                g.ramp_in = time;
            } else if g.t0 - g.ramp_in < s.t0 - 0.007 {
                g.ramp_in = (g.t0 - s.t0 + 0.007).max(0.003);
            }
        }
        return;
    }
    if !matches!(s.ipa.as_str(), "p" | "t" | "k" | "tʃ") {
        return;
    }
    // In "can you" the moving tongue and the first puff of air
    // excited a short whistle ahead of the real burst. Give the back
    // of the tongue more time to rise to the palate.
    let velar = s.ipa == "k";
    let breath = s.t0 - 0.015 - 0.009 * (speed - 1.).min(1.5);
    let mut rest = None;
    for g in &mut plan.gestures {
        if g.targets.has(ControlKey::BREATH) && g.t0 - g.ramp_in < breath {
            if g.label_str() == "breath" {
                g.t0 = (breath + g.ramp_in).min(g.t1);
            } else {
                g.ramp_in = (g.t0 - breath).max(0.003);
            }
        }
        // On a fast pickup the pressure has to build before the closure.
        // Begin opening the glottis early enough to keep the stop voiceless.
        if g.label_str() == "aspiration" && g.t0 < s.t1 {
            g.t0 = g.t0.min(s.t0 - 0.010);
            // Even before the lungs start, raising the back of the
            // tongue displaces air. Part the folds while it rises so
            // less of that air whistles out through the closing gap.
            if velar {
                g.t0 -= 0.042;
            }
        }
        if g.t0 > s.t0 || g.label_str() != s.ipa {
            continue;
        }
        if g.t0 == s.t0 {
            // Back the tongue and bring up the jaw with the dorsum.
            // Moving straight up first put the seal too far forward
            // for the burst in "key" to sound distinct from "tea".
            if velar {
                g.ramp_in = g.t0 - start;
            }
            continue;
        }
        // A quick “take” could start without a seal. Bring the tip
        // up sooner, still using the whole approach from rest.
        let advance = if velar {
            0.005
        } else if s.ipa == "t" && g.targets.has(TtY) {
            0.025 * quick_tip(speed)
        } else {
            0.
        };
        g.t0 = (s.t0 - 0.004 / speed - advance).min(g.t1);
        rest = Some(approach(g, start, 1.));
    }
    if let Some(g) = rest {
        plan.gestures.push(g);
    }
}

// From conversational speed to a rapid pickup.
fn quick_tip(speed: f64) -> f64 {
    ((speed - 1.13) / 0.68).clamp(0., 1.)
}

/// Neighbours on the planned timeline include both targets of a glide.
/// Use the original phones for word boundaries, PRICE and the offglide
/// before /f/. Use the immediate neighbours for contact and timing.
struct Context<'a> {
    current: &'a PlannedSegment,
    left: &'a [PlannedSegment],
    right: Option<&'a PlannedSegment>,
    prev: Option<&'a Segment>,
    next: Option<&'a Segment>,
    word_end: bool,
    /// Either strike in a pair like "need an".
    tap_n: bool,
    aspirated_l: bool,
    medial_l: bool,
    speed: f64,
    body: BodyMix,
}

pub(super) fn articulation(plan: &mut Plan, input: &[Segment], opts: &PlanOptions, starts: &[usize]) {
    let speed = opts.rate.unwrap_or(1.0).max(1.0);
    let mut extra = Vec::new();
    let mut offset = 0;
    for (i, phone) in input.iter().enumerate() {
        let at = offset;
        offset += expand(&phone.ipa).map_or(1, <[_]>::len);
        let context = Context {
            current: &plan.segments[at],
            left: &plan.segments[..at],
            right: plan.segments.get(at + 1),
            prev: input[..i].last(),
            next: input.get(i + 1),
            word_end: phone.word_end == Some(true),
            tap_n: tap_before_n(&input[i..]) || i >= 2 && tap_before_n(&input[i - 2..]),
            aspirated_l: aspirated_l(input, i),
            medial_l: medial_l(input, i, opts.body),
            speed,
            body: opts.body,
        };
        context.support(&mut extra);
        for g in &mut plan.gestures[starts[at]..starts[at + 1]] {
            context.shape(g, &mut extra);
            // At speed, finish moving out of the glide before the seal.
            // In "we got" the tongue was still sweeping forward under
            // /g/, in "you go" it was still moving back.
            if speed > 1.
                && matches!(phone.ipa.as_str(), "w" | "j")
                && g.targets.has(TbX)
                && let [v, stop, ..] = &plan.segments[at + 1..]
                && v.kind == "vowel"
                && matches!(stop.ipa.as_str(), "b" | "d" | "g")
            {
                let lead = 0.017 * (speed - 1.).min(0.7);
                g.t1 = (g.t1 - lead).max(g.t0);
            }
        }
        // In "was in", "listen" and "is it", the approaching /n/
        // or /t/ could keep the tip up through the entire vowel.
        // Coordinate the release and return after shaping both.
        if matches!(phone.ipa.as_str(), "n" | "t")
            && let [.., s, v] = context.left
            && super::rhythm::vowel_after_s_or_z(&s.ipa, &v.ipa)
            && (phone.ipa == "n" || v.stress.unwrap_or(0) == 0)
            && (v.t1 - v.t0) * speed < 0.103
        {
            for g in &mut plan.gestures[starts[at - 2]..starts[at - 1]] {
                let lead = if g.targets.has(TtY) {
                    0.016
                } else if g.targets.has(ControlKey::ABDUCTION) || g.label_str() == "voiced frication" {
                    0.022
                } else {
                    continue;
                };
                g.t1 = (g.t1 - lead / speed).max(g.t0);
                g.ramp_out = (g.ramp_out - 0.006 / speed).max(0.004);
            }
            let n = context.current;
            for g in &mut plan.gestures[starts[at]..starts[at + 1]] {
                let lead = if g.targets.has(TtY) {
                    g.t1 = g.t1.max(n.t1 - 0.018 / speed);
                    if phone.ipa == "t" {
                        // Keep the approach long enough to seal before
                        // "the" in "at the store", even at higher rates.
                        g.t0 = g.t0.max(n.t0 - 0.016).min(g.t1);
                        continue;
                    }
                    0.015
                } else if phone.ipa == "n" && g.targets.has(Velum) {
                    0.005
                } else {
                    continue;
                };
                let start = (v.t0 + 0.042 / speed).max(n.t0 - lead / speed);
                g.t0 = (g.t0 + 0.010 / speed).max(start).min(g.t1);
                g.ramp_in = (g.ramp_in - 0.010 / speed).max(0.005);
            }
        }
    }
    // Do not invalidate the planner's gesture offsets during the walk.
    plan.gestures.extend(extra);
}

impl Context<'_> {
    // On the way from a front or central vowel through /t,d/ to /k/,
    // the tip can seal the mouth before the tongue body starts back.
    // From a back vowel the same intervention caused suction ("goat came").
    fn vowel_before_tip_and_k(&self) -> Option<&str> {
        match self.left {
            [.., v, s]
                if self.current.ipa == "k"
                    && matches!(s.ipa.as_str(), "d" | "t")
                    && matches!(v.ipa.as_str(), "i" | "ɪ" | "ɪ̞" | "ɛ̞" | "æ̠" | "e" | "ɛ" | "æ̝" | "ə" | "ʌ̟") =>
            {
                Some(&v.ipa)
            }
            _ => None,
        }
    }

    // The dorsum is well back for /ɫ/. Letting it rush forward while
    // the lips or tongue seal the mouth drew air in at the release
    // ("little blue", "real gold"). Keep some retraction until then.
    fn after_dark_l(&self, extra: &mut Vec<Gesture>) {
        let c = self.current;
        let speed = self.speed;
        let (x, start, end, rise, fall, weight) = match c.ipa.as_str() {
            "b" => (2.18, c.t0 - 0.010 / speed, c.t1 - 0.006 / speed, 0.028, 0.023, 6.),
            "d" => {
                // At speed the lips can already be shut by the time
                // the tip drops. Hold back until they start to part.
                let hold = if self.right.is_some_and(|s| s.ipa == "b") { 0.050 * (speed - 1.).min(0.7) } else { 0. };
                (2.54, c.t0 - 0.010 / speed, c.t1 - 0.007 / speed + hold, 0.029, 0.023, 5.)
            }
            "g" => {
                // For a velar the dorsum also has to make the seal.
                // Counter the pull of a front vowel and start earlier
                // at speed, when there's little time to move before it.
                let fast = (speed - 1.).min(0.7);
                let next = self.right.and_then(|s| vowel_artic(&s.ipa, self.body)).and_then(|p| p.get(TbX)).unwrap_or(2.95);
                let x = 2.24 - 0.24 * fast + (-0.37 + 0.12 * fast) * (next - 2.95);
                let start = c.t0 - 0.029 / speed - 0.017 * fast;
                let end = c.t1 - 0.004 / speed + 0.004 * fast;
                (x, start, end, 0.035, 0.025, 9.)
            }
            _ => return,
        };
        let tongue = Targets::default().with(TbX, x);
        extra.push(Gesture::new(start, end.max(start), rise / speed, fall / speed, weight, tongue).label(&c.ipa));
    }

    // The folds are already vibrating in "we vote" just as in "never".
    // A full restart at a word boundary turns the V into an F.
    fn v_between_vowels(&self) -> bool {
        self.current.ipa == "v"
            && self.left.last().is_some_and(|p| p.kind == "vowel")
            && self.right.is_some_and(|s| s.kind == "vowel")
    }

    fn support(&self, extra: &mut Vec<Gesture>) {
        let c = self.current;
        let speed = self.speed;
        if self.prev.is_some_and(|s| s.ipa == "ɫ") {
            self.after_dark_l(extra);
        }
        // Voicing gets faint behind the sealed tongue ("all done").
        // Support the breath through contact, easing before release.
        // Leave final stops to the terminal breath contour. The
        // tongue already compresses the air on the way to /ɹ/
        // and /l/ in "grew" and "gloss". Extra drive can pop.
        let drive = match (c.ipa.as_str(), self.right) {
            ("d", Some(_)) => Some(1.29),
            ("g", Some(s)) if !matches!(s.ipa.as_str(), "ɹ" | "l") => Some(1.21),
            _ => None,
        };
        if let Some(drive) = drive {
            let a = c.t0 - 0.008;
            let breath = Targets::default().with(ControlKey::BREATH, drive);
            extra.push(Gesture::new(a, (c.t1 - 0.015).max(a), 0.028, 0.024, 3., breath).label("stress"));
        }
        // Keep the closure voiced, then part the folds briefly as the
        // tip lifts off. Otherwise the first pulse of "day" is already
        // as loud as the vowel and masks the release.
        if c.ipa == "d" && self.right.is_some_and(|s| s.kind == "vowel" && s.t0 <= c.t1 + 0.001) {
            let end = c.t1 - 0.009 / speed;
            let start = (end - 0.004 / speed).max(c.t0 + 0.007 / speed).min(end);
            self.part_folds(extra, start, end);
        }
        // Ease off the breath as the lip rises. Full driving pressure
        // made a loud jet at the teeth in "over". Between vowels the
        // folds stay close. Two constrictions in "lives" need more air.
        if c.ipa == "v" {
            let a = c.t0 - 0.020 / speed;
            let b = (c.t1 - 0.022 / speed).max(a);
            let drive = if self.v_between_vowels() { 0.55 } else { 0.65 };
            let breath = Targets::default().with(ControlKey::BREATH, drive);
            extra.push(Gesture::new(a, b, 0.032 / speed, 0.028 / speed, 7.4, breath).label("lip"));
        }
        if c.kind == "nasal" {
            // The low resonance weakened by ~2 dB as the lips or tongue
            // closed. Support the breath through the closure. Opening the
            // nasal port further lowered the velum onto the tongue.
            let a = c.t0 - 0.009 / speed;
            let z = (c.t1 - 0.021 / speed).max(a);
            let breath = Targets::default().with(ControlKey::BREATH, 1.20);
            extra.push(Gesture::new(a, z, 0.035 / speed, 0.040 / speed, 4., breath).label("stress"));
        }
        // In "a bit" the tongue can already approach KIT while the
        // lips hold B. Wait after another stop, where the tongue has
        // its own seal to release, and move up and forward together.
        let toward_kit = c.ipa == "b"
            && self.left.last().is_some_and(|s| s.kind == "vowel")
            && self.right.is_some_and(|s| s.ipa == "ɪ̞");
        if matches!(c.ipa.as_str(), "b" | "d" | "g")
            && let Some(lead) = self.left.last().filter(|s| s.kind == "vowel")
            && self.right.is_some_and(|s| s.kind == "vowel")
            && let Some(prev) = vowel_artic(&lead.ipa, self.body)
        {
            // Make room for incoming air behind a voiced stop. Advance
            // the root and lower the larynx as the seal forms. Following
            // the next vowel straight away cut the voice in "the door".
            // After a high rounded vowel the dorsum is already high.
            // A full expansion drew air in at the /b/ in "blue bag".
            let x = prev.get(TbX).unwrap_or(3.);
            let y = prev.get(TbY).unwrap_or(6.9);
            let rounded = ((y - 7.1) * 2.).clamp(0., 1.) * (prev.get(LipProt).unwrap_or(0.) * 1.4).clamp(0., 1.);
            let amount = 1. - 0.85 * rounded;
            let advance = 0.12 - 0.21 * (y - 6.9) + 0.14 * (3. - x) - 0.19 * rounded;
            let advance = if toward_kit { advance + 0.38 } else { advance };
            let support = Targets::default()
                .with(TbX, self.front_g().unwrap_or((x + advance).clamp(1.3, 4.3)))
                .with(Root, prev.get(Root).unwrap_or(0.) + 0.25 * amount)
                .with(Larynx, vowels::height(&prev) - 0.36 * amount);
            let a = c.t0 + 0.015 / speed;
            extra.push(Gesture::new(a, c.t1.max(a), 0.036 / speed, 0.033 / speed, 5., support).label(&c.ipa));
        }
        if c.ipa == "b" {
            // Move the dorsum partway to rest before the lips seal. A
            // full descent from GOOSE into TRAP with the lips together
            // drew the mouth down to −22 cm H₂O in "blue bag". Rising
            // to rest during the final /b/ of "job" did the opposite.
            let rest = if toward_kit { 7.45 } else { 6.93 };
            let y = self.left.last().and_then(|s| vowel_artic(&s.ipa, self.body)).and_then(|p| p.get(TbY)).unwrap_or(6.95);
            // With no following vowel, returning all the way from
            // rounded LOT cut the last vibration off at the lip seal.
            // Before /ð/ the tongue tip is about to rise too.
            // Moving both together compressed the air in "job that".
            let carry = if self.right.is_some_and(|s| s.ipa == "ð") {
                0.80
            } else if self.right.is_none() && y < 6.95 {
                0.61
            } else {
                0.35
            };
            let mut tongue = Targets::default().with(TbY, rest + carry * (y - 6.95));
            // In "young boy" the back still touches the soft palate.
            // Hold it near the contact until it drops. Pulling it
            // back with both ends sealed caused excessive suction.
            if self.prev.is_some_and(|s| s.ipa == "ŋ") {
                tongue.set(TbX, 3.05);
            }
            let lead = if toward_kit { 0.013 } else { 0.004 };
            let a = c.t0 - lead / speed;
            extra.push(Gesture::new(a, (c.t1 - 0.007 / speed).max(a), 0.061 / speed, 0.048 / speed, 5., tongue).label("b"));
        }
        if c.ipa == "d"
            && self.right.is_some_and(|s| s.ipa == "ɹ")
            && let Some(prev) = self.left.last().and_then(|s| vowel_artic(&s.ipa, self.body))
            && let Some(x) = prev.get(TbX)
            && x > 2.
        {
            // In "wide road" retracting towards /ɹ/ under the seal
            // doubled the oral pressure and devoiced the /d/. Keep
            // the tongue forward until the tip has started to drop.
            let support = Targets::default()
                .with(TbX, 3.29 + 0.91 * (x - 3.2))
                .with(Root, prev.get(Root).unwrap_or(0.) + 0.13)
                .with(Larynx, prev.get(Larynx).unwrap_or(0.) - 0.32);
            let a = c.t0 + 0.017 / speed;
            extra.push(Gesture::new(a, (c.t1 + 0.005 / speed).max(a), 0.032 / speed, 0.04 / speed, 7., support).label("d"));
        }
        if c.ipa == "k" && self.next.is_some() {
            // Sustain pressure under the velar seal. Once released, the
            // jet has most of the oral cavity to traverse before the lips.
            let z = c.t1;
            extra.push(
                Gesture::new(
                    z - 0.039 / speed,
                    z + 0.005 / speed,
                    0.038 / speed,
                    0.033 / speed,
                    3.4,
                    Targets::default().with(ControlKey::BREATH, 1.21),
                )
                .label("stress"),
            );
        }
        if let Some(v) = self.vowel_before_tip_and_k() {
            // Leave room behind the tip until release. In "great kid"
            // retracting under the seal drove the pressure past 40 cm H₂O.
            let x = vowel_artic(v, self.body).and_then(|p| p.get(TbX)).unwrap_or(3.05).max(3.05);
            let support = Targets::default().with(TbX, x + 0.08).with(Root, 0.35).with(Larynx, -0.40);
            let start = c.t0 - 0.008 / speed;
            let end = c.t0 + 0.006 / speed;
            extra.push(Gesture::new(start, end, 0.044 / speed, 0.019 / speed, 5., support).label("k"));
        } else if c.ipa == "g" && self.prev.is_some_and(|s| s.ipa == "d") {
            // The /d/ brings the tongue forward even from a back vowel.
            // In "could grab" and "road goes", make room behind the
            // shared seal until it starts to lift.
            // From a front vowel ("we'd go") the tongue is already
            // high. Retracting it under the seal compresses the air.
            let front = match self.left {
                [.., v, _] => vowel_artic(&v.ipa, self.body).and_then(|p| p.get(TbX)),
                _ => None,
            };
            // The lower vowel posture leaves less room for a further
            // drop of the larynx. Keep the front vowel's full advance
            // until release, especially in "we'd go" and "need glasses".
            let x = front.unwrap_or(3.05).max(3.05);
            let support = Targets::default().with(TbX, x).with(Root, 0.26).with(Larynx, -0.23);
            let z = (c.t1 - 0.009 / speed).max(c.t0);
            extra.push(Gesture::new(c.t0, z, 0.036 / speed, 0.032 / speed, 4., support).label("g"));
        } else if c.ipa == "g" {
            self.velar_seal(extra);
        }
    }

    fn high_before_g(s: &PlannedSegment) -> bool {
        matches!(s.ipa.as_str(), "i" | "ɪ" | "ɪ̞" | "u̟" | "ʉ̟" | "z")
    }

    fn retracting_g(&self) -> Option<f64> {
        let prev = self.left.last()?;
        if self.current.ipa != "g" || !Self::high_before_g(prev) {
            return None;
        }
        match self.next.map(|s| s.ipa.as_str()) {
            Some("ɹ" | "w") => Some(2.93),
            Some("g") => Some(3.20),
            // Coming off the high vowel in “figs”, returning to rest
            // while sealed cuts off the voice. A vowel and light L
            // have their own tongue trajectories through the release.
            _ if prev.ipa == "ɪ̞" && self.right.is_none_or(|s| s.kind != "vowel" && s.ipa != "l") => Some(3.20),
            _ => None,
        }
    }

    // In “foggy” and “dog is” the vowel on either side pulls
    // the tongue in opposite directions. Meet the palate further
    // forward. A seal over the back vowel lasted 30 ms into /i/
    // and cut the voice off. Both gestures must agree on the
    // position so the tongue doesn't move back under seal.
    fn front_g(&self) -> Option<f64> {
        (self.current.ipa == "g"
            && self.left.last().is_some_and(|v| v.ipa == "ɑ̹")
            && self.right.is_some_and(|v| matches!(v.ipa.as_str(), "i" | "ɪ" | "ɪ̞")))
        .then_some(2.8)
    }

    fn g_after_ts_or_dz(&self) -> bool {
        self.right.is_some_and(|s| s.kind == "vowel")
            && matches!(self.left, [.., t, s] if matches!(t.ipa.as_str(), "t" | "d") && matches!(s.ipa.as_str(), "s" | "z"))
    }

    fn velar_seal(&self, extra: &mut Vec<Gesture>) {
        let c = self.current;
        let speed = self.speed;
        if let Some(x) = self.retracting_g() {
            // Resist the pull of /ɹ/ or /w/ during contact. In "big
            // game" the seal spans both Gs. Keep making room behind
            // it until the second releases, with a longer slide forward.
            let second = self.right.filter(|s| s.ipa == "g");
            let support = Targets::default().with(TbX, x).with(Root, 0.33).with(Larynx, -0.32);
            let a = c.t0 + 0.004 / speed;
            let z = (second.unwrap_or(c).t1 - 0.006 / speed).max(a);
            extra.push(Gesture::new(a, z, 0.038 / speed, 0.020 / speed, 6., support).label("g"));
            return;
        }
        if self.g_after_ts_or_dz() {
            // In “that's got” and “the kids got”, the tongue tip stays
            // up through two consonants. As it drops, slide the back
            // forward under seal to make room for voicing behind it.
            let support = Targets::default().with(TbX, 3.6).with(Root, 0.42).with(Larynx, -0.56);
            let a = c.t0 + 0.020 / speed;
            let z = (c.t1 - 0.006 / speed).max(a);
            extra.push(Gesture::new(a, z, 0.023 / speed, 0.018 / speed, 7., support).label("g"));
            return;
        }
        // The dorsum can still be forward from the preceding vowel
        // when the lips or tongue tip are busy in "I've got", "she's got".
        let (left, across_fricative) = match self.left {
            [.., v, f] if matches!(f.ipa.as_str(), "v" | "f" | "s" | "z" | "θ" | "ð") => (v, true),
            [.., v] => (v, false),
            [] => return,
        };
        let Some(prev) = vowel_artic(&left.ipa, self.body) else { return };
        // The return to rest can pull just as hard as a front vowel.
        // In "dog" the tongue moved a centimetre forward under
        // seal, drawing pressure below −20 cm H₂O. Carry the back
        // vowel position through the closure in "dog food" too.
        let y = self.right.and_then(|s| vowel_artic(&s.ipa, self.body)).and_then(|v| v.get(TbX))
            .or_else(|| (left.ipa == "ɑ̹" && !across_fricative).then_some(crate::anatomy::human::NEUTRAL.tb_x));
        let (Some(x), Some(y), Some(r)) = (prev.get(TbX), y, prev.get(Root)) else { return };
        if y > x + 0.35 {
            // In "bag in" and "dog is" the advance toward /ɪ/ pulled
            // a vacuum behind the seal. Start forward before contact,
            // then wait for the release to complete the movement.
            let travel = (y - x).min(1.8);
            let support = Targets::default().with(TbX, self.front_g().unwrap_or(x + 0.35 * travel));
            let a = c.t0 - 0.021 / speed;
            extra.push(Gesture::new(a, (c.t1 - 0.012 / speed).max(a), 0.060 / speed, 0.028 / speed, 5., support).label("g"));
        } else if x > y + 0.34 {
            // In /igɑ/ the tongue moved back 2 cm during the seal, compressing
            // the pharynx to ~50 cm H₂O and cutting off the voice. Let it slide
            // only part of the way while the root advances and the larynx drops.
            // Holding the tongue all the way forward gave a palatal release.
            let travel = (x - y).min(1.45);
            let drop = vowels::height(&prev) - 0.27 * travel;
            let support = Targets::default().with(TbX, x - 0.20 * travel).with(Root, r + 0.13 * travel).with(Larynx, drop);
            let a = c.t0 - 0.005 / speed;
            let lead = if across_fricative { 0.010 } else { 0.017 };
            extra.push(Gesture::new(a, (c.t1 - lead / speed).max(a), 0.032 / speed, 0.018 / speed, 7., support).label("g"));
        }
    }

    fn shape(&self, g: &mut Gesture, extra: &mut Vec<Gesture>) {
        let speed = self.speed;
        let c = self.current;
        // Let the blade leave the L in "little church" or the R in
        // "charge" in time to meet the palate just behind the ridge.
        if matches!(c.ipa.as_str(), "ɫ" | "ɹ") && g.targets.has(TtY)
            && self.next.is_some_and(|s| matches!(s.ipa.as_str(), "tʃ" | "dʒ"))
        {
            let lead = if c.ipa == "ɫ" { 0.040 } else { 0.030 };
            let pull = lead / speed + 0.016 * (speed - 1.).min(0.7);
            g.t1 = (g.t1 - pull).max(g.t0);
            g.ramp_out = 0.010 / speed;
        }
        // After /s/ the blade is already raised. In "asked" and
        // "desktop" a full /t/ approach seals in front of /k/ and
        // traps a pocket of air as the dorsum rises. Let the back
        // release first, keeping time for the tip to seal at speed.
        if c.ipa == "t" && g.targets.has(TtY) && matches!(self.left, [.., s, k] if s.ipa == "s" && k.ipa == "k") {
            let fast = skt_adjustment(speed);
            g.t0 = (c.t0 - 0.006 - 0.002 * fast).min(g.t1);
            g.t1 = g.t1.max(c.t1 - (0.020 - 0.009 * fast) / speed);
        }
        // Let air out around the tongue in "we'll be" and "call me".
        // Aim for a few mm between the lips during L. They can be
        // nearly closed after /i/, or still far apart in "I'll be".
        // At speed move the seal later, keeping time for contact.
        if matches!(c.ipa.as_str(), "b" | "p" | "m") && g.targets.has(LipAp) && self.prev.is_some_and(|s| s.ipa == "ɫ") {
            let fast = (speed - 1.13).clamp(0., 0.7);
            g.t1 += 0.014 * fast;
            g.t0 = (g.t0 + 0.012 * fast).min(g.t1);
            let lips = Targets::default().with(LipAp, 0.39);
            extra.push(Gesture::new(c.t0 - 0.049, c.t0 - 0.030, 0.032, 0.024, 10., lips).label("ɫ"));
        }
        // Let the lips meet while the tongue is still up in "going
        // back". A gap between closures lets an extra vowel slip in.
        if c.ipa == "b" && g.targets.has(LipAp) && self.prev.is_some_and(|s| s.ipa == "ŋ") {
            g.t0 -= 0.008 / speed;
        }
        // In fast "grab the bag" the lower lip can start its
        // descent into /ð/ before it even touches the upper lip.
        if c.ipa == "b" && g.targets.has(LipAp) && self.next.is_some_and(|s| s.ipa == "ð") {
            let fast = (speed - 1.).min(0.7);
            g.t0 -= 0.010 * fast;
            g.t1 += 0.006 * fast;
        }
        // The lips meet before the target and stay shut as they
        // relax. Leave a little more of the vowel audible in "a baby"
        // and "the blue bag" without weakening the seal itself.
        if c.ipa == "b"
            && g.targets.has(LipAp)
            && self.left.last().is_some_and(|s| s.kind == "vowel")
            && self.right.is_some_and(|s| s.kind == "vowel" || s.ipa == "l")
        {
            g.t0 = (g.t0 + 0.005 / speed).min(g.t1);
            g.t1 = (g.t1 - 0.005 / speed).max(g.t0);
            if self.right.is_some_and(|s| s.ipa == "l") {
                // Untuck the lip after V in “live a block away”.
                // At speed, allow time for contact even from the wide
                // vowel of “grab lunch”, before L pulls the lips apart.
                let hold = 0.016 * (speed - 1.13).clamp(0., 0.87);
                g.targets.set(Labiodental, 0.);
                g.t0 -= hold;
                g.t1 += hold;
            }
        }
        // In "cold brew" and "old place" leave time for the tip to
        // drop before the lips seal. Release a quick B a little
        // earlier so the tongue can advance without drawing air in.
        if matches!(c.ipa.as_str(), "b" | "p") && g.targets.has(LipAp) && matches!(self.left, [.., l, d] if l.ipa == "ɫ" && d.ipa == "d") {
            g.t0 = (g.t0 + 0.015 / speed).min(g.t1);
            if c.ipa == "b" {
                g.t1 = (g.t1 - 0.014 * (speed - 1.).min(0.7)).max(g.t0);
            }
        }
        if g.targets.has(TtY) && self.prev.is_some_and(|s| s.ipa == "ɫ") && matches!(c.ipa.as_str(), "d" | "t" | "n") {
            if c.ipa == "d" && self.right.is_some_and(|s| matches!(s.ipa.as_str(), "b" | "p")) {
                g.t1 = (g.t1 - 0.007 / speed).max(g.t0);
            }
            // Keep the tip up front as the sides seal. Before a
            // second stop, let D move back to avoid a trapped
            // pocket of air between closures ("old gold").
            if !(c.ipa == "d" && self.next.is_some_and(|s| matches!(s.ipa.as_str(), "k" | "g" | "p" | "b"))) {
                g.targets.set(TtX, 7.25).set(TtY, 9.02);
            }
            g.targets.set(Lateral, 0.);
            g.speed = Some(2.12);
            g.t1 = (g.t1 + 0.016 * (speed - 1.).min(0.7)).min(c.t1).max(g.t0);
        }
        // The second closure of "get the door" has little time to
        // settle at high rates. Let the tip stay up until release.
        let fast = article_adjustment(speed);
        if fast > 0.
            && matches!(c.ipa.as_str(), "t" | "d" | "n")
            && g.targets.has(TtY)
            && self.prev.is_some_and(|v| v.word_end == Some(true))
            && matches!(self.left, [.., th, v] if th.ipa == "ð" && v.ipa == "ə")
        {
            g.t1 = (g.t1 + 0.036 * fast).min(c.t1).max(g.t0);
        }
        // In “take your time” the tip stayed up through the start
        // of the vowel. Let the air out earlier, keeping
        // the time available for the vowel. ST already has a short
        // release. After dark L and at speed the seal needs the time.
        if c.ipa == "t"
            && g.targets.has(TtY)
            && self.right.is_some_and(|s| s.kind == "vowel")
            && !self.prev.is_some_and(|s| matches!(s.ipa.as_str(), "s" | "ɫ"))
        {
            // From rest the tongue used to land behind the groove
            // for SH. Aim just behind S on the slope of the ridge.
            if self.prev.is_none() {
                g.targets.set(TtX, 6.85).set(TtY, 9.28);
            }
            let fast = quick_tip(speed);
            let release = 1. - fast;
            g.t1 = (g.t1 - 0.013 * release / speed).max(g.t0);
            // From the low tip in “my team” and “come to work”
            // the shortest gestures could reverse before contact.
            if self.left.last().is_some_and(|s| s.kind == "vowel" || s.ipa == "m") {
                g.t0 -= (0.052 - (g.t1 - g.t0)).clamp(0., 0.025 * fast);
            }
            // Dropping straight to the vowel gave a low pop and only
            // 6 ms of frication. Pass just below the ridge on the way
            // down so the jet strikes the teeth as the seal opens.
            if release > 0. {
                let at = g.t1 + g.ramp_out;
                let tip = Targets::default().with(TtX, 6.51).with(TtY, 8.58);
                extra.push(
                    Gesture::new(at, at + 0.010 * release / speed, 0.008 / speed, 0.012 / speed, 2. * release, tip).label("release"),
                );
            }
        }
        if c.ipa == "d"
            && let Some(y) = g.targets.get(TtY)
            && self.right.is_some_and(|s| s.kind == "vowel")
            && !self.left.last().is_some_and(|s| s.ipa == "ɫ")
        {
            // The tip takes time to leave the ridge. Less overshoot
            // and a small head start put the burst ahead of the vowel.
            // After dark L the brief seal already needs all its time.
            let prev = self.prev.map(|p| p.ipa.as_str());
            // From rest the tip travels farther. Keep its full
            // height or the seal briefly leaks in "Do you".
            if prev.is_some() {
                g.targets.set(TtY, y - 0.12);
            }
            if prev == Some("aɪ") && self.next.is_some_and(|s| s.ipa == "ʊ̟") {
                // In "I dunno" start earlier only. Holding longer
                // costs the whole rounded vowel between D and N.
                g.t0 -= 0.011 * (speed - 1.13).clamp(0., 1.);
            } else if matches!(prev, Some("aɪ" | "aʊ" | "v")) {
                // At speed the tip can miss the roof in "my dad",
                // "how did" and "drove down". Split the extra time
                // across both ends so the preceding sound survives.
                let fast = ((speed - 1.13) / 0.79).clamp(0., 1.);
                g.t0 -= 0.006 * fast;
                g.t1 += 0.007 * fast;
            }
            g.t1 = (g.t1 - 0.006 * (2. - speed).max(0.) / speed).max(g.t0);
        }
        // A full-strength approximant anticipated across a stop can
        // compress the sealed cavity ("it was", "green"). Wait for
        // release before retracting the dorsum, even in “blue”.
        let approach = self.prev.and_then(|p| match (p.ipa.as_str(), c.ipa.as_str()) {
            // In “have you” the tongue has a long way to climb. Start
            // while air can still escape past the rising lower lip.
            ("v", "j") => Some((-0.038, 0.042)),
            ("g", "l") => Some((0.010, 0.014)),
            ("d", "j") if matches!(self.left, [.., l, _] if l.ipa == "ɫ") => Some((0.005, 0.018)),
            ("g", "ɹ") if matches!(self.left, [.., l, _] if l.ipa == "ɫ") => Some((0.014, 0.017)),
            ("t" | "d", "w") | ("b", "l") => Some((0.009, 0.014)),
            ("b" | "d" | "g", "ɹ") => Some((0.002, 0.017)),
            _ => None,
        });
        if let Some((lag, rise)) = approach {
            g.t0 = (c.t0 + lag / speed).min(g.t1);
            g.ramp_in = rise / speed;
        }
        // Untuck the lower lip from the incisors before a lip seal.
        // Letting it relax on its own left a narrow channel for the
        // whole /b/ of "we've been", even with the lips compressed.
        if matches!(c.ipa.as_str(), "v" | "f")
            && g.targets.has(Labiodental)
            && self.next.is_some_and(|n| matches!(n.ipa.as_str(), "p" | "b" | "m"))
        {
            // With less time between the teeth and the upper lip,
            // make a shallower tuck. Otherwise the two lips miss
            // each other in a quick "plenty of places".
            let tuck = 0.25 + 0.75 * crate::math::exp(-4.6 * (speed - 1.));
            g.targets.set(Labiodental, tuck);
            g.t1 = (g.t1 - 0.028 / speed).max(g.t0);
        } else if matches!(c.ipa.as_str(), "p" | "b" | "m")
            && g.targets.has(LipAp)
            && let Some(prev) = self.prev.filter(|p| matches!(p.ipa.as_str(), "v" | "f"))
        {
            g.targets.set(Labiodental, 0.);
            if prev.ipa == "f" && c.ipa == "b" {
                // Behind a closed mouth the open folds of /f/ can
                // drive a pressure spike in "off Broadway".
                g.t1 = (g.t1 - 0.013 / speed).max(g.t0);
            } else if c.ipa != "p" {
                // Give the voiced seal time to form in "give me".
                g.t1 += 0.005 * (speed - 1.).min(1.);
            }
        }
        // In "I'm from" the lower lip can seal against the upper
        // incisors for both sounds, then part slightly for /f/.
        // Switching sites opened a leak all the way through /m/.
        // Draw in the lips too, especially after the /oʊ/ of "home".
        if c.ipa == "m" && g.targets.has(LipAp) && self.right.is_some_and(|s| matches!(s.ipa.as_str(), "f" | "v")) {
            g.targets.set(Labiodental, 1.).set(LipAp, -0.34).set(LipProt, 0.09);
            g.speed = Some(2.4);
            g.t0 -= 0.010 / speed;
            g.t1 += 0.010 / speed;
        }
        // Release the high tongue of /j/ into the vowel. On a short
        // "you" the constriction could persist for the whole syllable.
        if c.ipa == "j"
            && g.targets.has(TbX)
            && self.right.is_some_and(|s| matches!(s.ipa.as_str(), "u" | "u̟" | "ʉ̟" | "ə" | "ʊ" | "ʊ̟"))
        {
            g.t1 = (g.t1 - 0.026 / speed).max(g.t0);
            g.ramp_out = (g.ramp_out - 0.013 / speed).max(0.0);
        }
        self.adjacent_vowels(g, extra);
        if hiss(&c.ipa) && self.right.is_some_and(|s| s.ipa == "v") {
            // Ease out of the hiss as the lip reaches the teeth. In
            // “nice video” the folds stayed apart for almost all of V.
            if g.label_str() == "voiceless" {
                g.t1 = (c.t1 - 0.026 / speed).max(g.t0);
                g.ramp_out = 0.017 / speed;
            } else if g.targets.has(TtY) || g.targets.has(Labiodental) {
                g.t1 = (g.t1 - 0.014 / speed).max(g.t0);
            }
        }
        // In "morning", uncurl the tip in time for /n/. Moving the
        // dorsum its full 9 mm forward under the seal expanded the
        // pharynx and pulled air in through the nose. Share a more
        // central posture until the tip starts to drop.
        if c.ipa == "ɹ" && self.right.is_some_and(|s| s.ipa == "n") {
            if g.targets.has(TtCurl) {
                g.t1 = (g.t1 - 0.016 / speed).max(g.t0);
            } else if g.targets.has(TbX) {
                g.targets.set(TbX, 2.8);
            }
        }
        if c.ipa == "n" && self.left.last().is_some_and(|s| s.ipa == "ɹ") && g.targets.has(TbX) {
            g.targets.set(TbX, 2.55).set(TbY, 7.3).set(Root, -0.4);
            g.strength = 4.;
            g.t1 = (g.t1 - 0.015 / speed).max(g.t0);
            g.ramp_out = 0.032 / speed;
        }
        // In "only" the tip stays up across /nl/. The earlier /l/
        // gesture let air escape around it throughout the nasal.
        // Hold both sides against the palate until the handoff.
        if c.ipa == "n" && self.right.is_some_and(|s| s.ipa == "l") && g.targets.has(TtY) {
            g.targets.set(Lateral, 0.);
            // Capped at the planner's trill speed, 3.5: past it the tip overshoots on alternate
            // 2 ms control steps (the plugin's rate goes to 3.0; the site's slider to 1.8).
            g.speed = Some((1.7 * speed).min(3.5));
            // Allow for travel after a wide vowel in fast "town looks".
            g.t0 -= 0.006 * (speed - 1.).min(0.7);
            g.t1 = g.t1.max(c.t1);
        }
        // In “one and two” the tip stayed against the ridge through
        // the whole schwa. Leave time to drop and close the nasal
        // port, even when the second /n/ is too short for the usual
        // delay. Steepen the return so the second /n/ still seals.
        if c.ipa == "n"
            && (g.targets.has(TtY) || g.targets.has(Velum))
            && let [.., first, vowel] = self.left
            && first.ipa == "n"
            && vowel.ipa == "ə"
        {
            let delay = 0.008 / speed;
            let lead = if g.targets.has(TtY) { 0.031 } else { 0.034 };
            g.t0 = (g.t0 + delay).max(vowel.t0 + lead / speed).min(g.t1);
            g.ramp_in = (g.ramp_in - delay).max(0.005);
        }
        // The tip could stay against the ridge through all of "an"
        // in "need an hour". Give it time to drop after the strike.
        // The nasal port can lead the return a little.
        if self.tap_n && c.ipa == "n" && (g.targets.has(TtY) || g.targets.has(Velum))
            && let Some(vowel) = self.left.last()
        {
            let (delay, cut) = if g.targets.has(TtY) { (0.016, 0.010) } else { (0.008, 0.004) };
            g.t0 = (g.t0 + delay / speed).max(vowel.t0 + 0.043 / speed).min(g.t1);
            g.ramp_in = (g.ramp_in - cut / speed).max(0.005);
        }
        // The lips must meet as the hiss ends. Waiting until the blade
        // is down lets the next vowel sound *before* the seal.
        if matches!(c.ipa.as_str(), "b" | "m" | "p")
            && g.targets.has(LipAp)
            && self.prev.is_some_and(|s| matches!(s.ipa.as_str(), "ʃ" | "ʒ" | "tʃ" | "dʒ" | "s" | "z"))
        {
            g.t0 -= 0.010 / speed;
        }
        if g.targets.has(ControlKey::ABDUCTION)
            && matches!(c.ipa.as_str(), "ʃ" | "ʒ" | "tʃ" | "dʒ" | "s" | "z")
            && self.next.is_some_and(|s| matches!(s.ipa.as_str(), "b" | "m" | "p"))
        {
            g.t1 += 0.011 / speed;
        }
        if matches!(c.ipa.as_str(), "t" | "d") && self.right.is_some_and(|s| s.ipa == "k") && g.targets.has(TtY) {
            // At speed the tip can start down before it has made contact.
            let fast = (speed - 1.).min(1.);
            g.t0 -= 0.006 * fast;
            g.t1 += 0.002 * fast;
        }
        // The shorter adult folds leave only about 0.24 cm² for the
        // air in "she" after scaling. Spread them further to keep the
        // pressure behind the blade through SH and the release of CH.
        if matches!(c.ipa.as_str(), "ʃ" | "tʃ")
            && matches!(g.label_str(), "voiceless" | "aspiration")
            && let Some(gap) = g.targets.get(ControlKey::ABDUCTION)
        {
            let adult = self.body.female * (1. - self.body.child);
            // Spread the longer folds less so the hiss after the
            // seal in "check" doesn't drown out the vowel.
            let ease = if c.ipa == "tʃ" { 0.04 * (1. - self.body.female) * (1. - self.body.child) } else { 0. };
            g.targets.set(ControlKey::ABDUCTION, gap + 0.11 * adult - ease);
        }
        match g.label_str() {
            "d" if g.targets.has(TtY) && self.next.is_some_and(|s| matches!(s.ipa.as_str(), "k" | "g")) => {
                // As the back rises, let the tip make a lighter contact.
                // Two full seals trap a pocket of compressed air.
                g.targets.set(TtY, 8.94);
                g.t1 += 0.004 / speed;
            }
            "ɦ" => {
                // Spread the folds briefly without losing vibration
                // through the whole first half of the next vowel.
                let k = self.body.body().scale;
                g.targets.set(ControlKey::ABDUCTION, 0.072 * k * k);
                g.strength = 2.;
                g.t0 = (g.t0 + 0.007 / speed).min(g.t1);
                g.t1 = (g.t1 - 0.009 / speed).max(g.t0);
                let air = Targets::default().with(ControlKey::ASPIRATION, 0.73);
                extra.push(Gesture::new(g.t0 - 0.028 / speed, g.t1 + 0.030 / speed, 0.03 / speed, 0.03 / speed, 1., air).label("aspiration jet"));
            }
            "aspiration" | "h" => self.aspiration(g, extra),
            "ɹ" if g.targets.has(TtCurl) => self.rhotic(g, extra),
            "ɾ" | "ɫ" | "l" | "w" => self.sonorant(g, extra, approach.map(|(_, rise)| rise)),
            "k" | "g" => self.velar(g),
            "v" | "ð" | "voiceless" | "stop-like ð" | "voiced frication" => self.dental(g),
            "ʃ" | "ʒ" | "tʃ" | "dʒ" | "s" | "z" => self.sibilant(g, extra),
            // The lips come out of compression through a narrow slit before they
            // can reach the vowel. A jump to the vowel's aperture makes a low thump.
            "p" | "b" if g.targets.has(LipAp) => {
                let into_k = self.next.is_some_and(|s| s.ipa == "k");
                if into_k && speed > 1. {
                    // Make contact earlier at speed so the lips can part
                    // before the rising dorsum traps air behind them.
                    let fast = (speed - 1.).min(1.);
                    g.t0 -= 0.026 * fast;
                    g.t1 = (g.t1 - 0.007 * fast).max(g.t0);
                    g.speed = Some(g.speed.unwrap_or(1.) + 0.5 * fast);
                }
                let (slit, hold, release, strength) = if g.label_str() == "b" {
                    match self.next.map(|s| s.ipa.as_str()) {
                        // A compressed lip here gave 26 cm H₂O in “job could”.
                        Some("k") => (0.040, 0.045, 0.020, 20.),
                        // During /g/ the folds stay together. Allow
                        // an earlier escape in "job go" or pressure
                        // can reach five times the driving pressure.
                        Some("g") => {
                            g.t1 = (g.t1 - 0.007 / speed).max(g.t0);
                            (0.082, 0.048, 0.020, 20.)
                        }
                        Some("t" | "d") => (0.020, 0.035, 0.020, 12.),
                        _ => return,
                    }
                } else {
                    // The lips take longer to separate than the tongue
                    // takes to leave the palate. Begin parting them
                    // sooner so the puff still precedes a stressed vowel.
                    if self.right.is_some_and(|v| v.kind == "vowel" && v.stress.unwrap_or(0) > 0) {
                        g.t1 = (g.t1 - 0.011 / speed).max(g.t0);
                    }
                    if into_k {
                        g.t1 = (g.t1 - 0.006 / speed).max(g.t0);
                    }
                    (if into_k { 0.075 } else { 0.050 }, 0.037, 0.021, 18.)
                };
                extra.push(
                    Gesture::new(
                        g.t1 + 0.012 / speed,
                        g.t1 + hold / speed,
                        0.018 / speed,
                        release / speed,
                        strength,
                        Targets::default().with(LipAp, slit),
                    )
                    .label(g.label_str()),
                );
            }
            // Keep a retracted tongue low: the velum could shut the
            // throat behind the port in "all morning". Before /k g/
            // the dorsum is moving forward, so it can also start up
            // while the lips are still together ("I'm gonna").
            "m" if g.targets.has(LipAp) => {
                // After a high front vowel the tongue is already clear
                // of the velum. Lowering it as the lips close gives
                // “time” a second syllable. Keep the movement if the
                // tongue must make another contact, as in “I'm not”.
                if self.right.is_none_or(|s| s.kind == "vowel")
                    && self.left.last().is_some_and(|s| matches!(s.ipa.as_str(), "i" | "ɪ" | "ɪ̞"))
                {
                    return;
                }
                let a = g.t0 + 0.004 / speed;
                let velar = self.right.is_some_and(|s| matches!(s.ipa.as_str(), "k" | "g"));
                extra.push(
                    Gesture::new(
                        a,
                        (g.t1 - 0.016 / speed).max(a),
                        0.037 / speed,
                        0.047 / speed,
                        2.0,
                        Targets::default().with(TbY, if velar { 7.52 } else { 6.15 }),
                    )
                    .label("m"),
                );
            }
            "velum" if g.targets.has(Velum) => {
                // The velum was already down across nearly half the vowel
                // time in "I remember that morning". Bring it down closer
                // to contact and back up with the release.
                g.targets.set(Velum, 0.51);
                let oral = |s: &PlannedSegment| matches!(s.kind.as_str(), "vowel" | "approximant" | "lateral");
                if self.left.last().is_some_and(oral) {
                    g.t0 = (g.t0 + 0.013 / speed).min(g.t1);
                    g.ramp_in = (g.ramp_in - 0.015 / speed).max(0.005);
                }
                if self.right.is_none() {
                    // The resting target presses past the palate. Going
                    // straight to rest stops the flap abruptly at contact,
                    // displacing air through the mouth after "van" or
                    // "home". Aim for first contact before pressing shut.
                    let seal = g.t1 + g.ramp_out;
                    let closed = Targets::default().with(Velum, 0.);
                    extra.push(Gesture::new(seal, seal + 0.027, g.ramp_out, 0.030, 2., closed).label("seal"));
                } else if self.right.is_some_and(oral) {
                    g.t1 = (g.t1 - 0.010 / speed).max(g.t0);
                    g.ramp_out = (g.ramp_out - 0.010 / speed).max(0.005);
                } else if let Some(stop) = self.right.filter(|s| matches!(s.ipa.as_str(), "b" | "d" | "g" | "p" | "t" | "k")) {
                    // The velum takes about 30 ms beyond the ramp to seal.
                    // Preserve the longer overlap before a voiced stop, but
                    // leave time for oral closure even in a quick "Monday".
                    let share = if matches!(stop.ipa.as_str(), "b" | "d" | "g") { 0.72 } else { 0.55 };
                    let seal = stop.t0 + share * (stop.t1 - stop.t0);
                    g.t1 = g.t1.min(seal - g.ramp_out - 0.030).max(g.t0);
                }
            }
            _ => {}
        }
    }

    fn velar(&self, g: &mut Gesture) {
        let c = self.current;
        let speed = self.speed;
        let tip_first = self.vowel_before_tip_and_k().is_some();
        let fast = (speed - 1.).min(1.);
        let nasal = self.left.last().filter(|s| matches!(s.ipa.as_str(), "m" | "n"));
        let into_l = c.ipa == "g" && self.next.is_some_and(|s| s.ipa == "l");
        if self.retracting_g().is_some() && g.targets.has(TbX) {
            // Start moving back while air can still escape. In "he
            // grabbed" the same movement under seal gave 31 cm H₂O
            // and a voiceless release. Staying forward gave a /d/.
            g.targets.set(TbX, 2.60);
            g.strength = 6.;
            // Keep this lead in real time. After /l/ in a quick
            // "really green" the tongue still has to come forward.
            g.t0 = c.t0 - 0.045;
            g.t1 = (c.t1 - 0.005 / speed).max(g.t0);
            g.ramp_in = 0.032 / speed;
            g.ramp_out = 0.022 / speed;
        }
        if into_l && nasal.is_none() && !self.prev.is_some_and(|s| s.ipa == "d") && g.targets.has(TbX) {
            // Keep the closure near the preceding vowel. Pulling the
            // tongue back for /l/ while it was still up for /g/ made
            // the air pressure jump past 50 cm H₂O in "you glow".
            let (x, lead, end, strength) = if self.prev.is_some_and(|s| matches!(s.ipa.as_str(), "p" | "b" | "t")) {
                (2.91, 0.004, 0.007, 6.)
            } else {
                let prev = self.left.last().and_then(|s| vowel_artic(&s.ipa, self.body)).and_then(|v| v.get(TbX)).unwrap_or(2.95);
                (3.05 + 0.42 * (prev - 2.95), 0.019, 0.005, 7.)
            };
            g.targets.set(TbX, x);
            g.strength = strength;
            g.t0 -= lead / speed;
            g.t1 = (g.t1 - end / speed).max(g.t0);
            g.ramp_in = 0.032 / speed;
            g.ramp_out = 0.018 / speed;
        }
        if c.ipa == "k" && g.targets.has(TbY) {
            // Leave enough overlap for a seal, without driving a long
            // stretch of the tongue hard against the roof of the mouth.
            // The more anterior contact after a nasal requires a bit
            // more height, especially with a small tongue at speed.
            let height = if nasal.is_some() { 8.28 } else if tip_first { 8.25 } else { 8.15 };
            g.targets.set(TbY, height);
            if self.prev.is_some_and(|s| s.ipa == "s") && self.next.is_some_and(|s| s.ipa == "t") {
                g.t0 -= 0.017 * skt_adjustment(speed);
            }
            g.ramp_out = 0.024 / speed;
            // Keep rising through the release of the tip ("get Kelsey").
            g.t1 += if tip_first { 0.018 } else { 0.004 } / speed;
            g.speed = Some(1.29);
        }
        if let Some(prev) = nasal {
            if g.targets.has(TbX) {
                // Move forward before rising. Otherwise contact behind
                // the closed lips compresses the air in "Mom got" to over
                // 40 cm H₂O. Let go in time for the vowel in "gonna".
                g.targets.set(TbX, if prev.ipa == "m" { 3.60 } else { 3.27 });
                g.strength = 5.;
                g.t0 = c.t0 - 0.016 / speed;
                g.t1 = (c.t1 - 0.017 / speed).max(g.t0);
                g.ramp_out = 0.026 / speed;
            } else if g.targets.has(TbY) {
                // Air can still leave through the nose. Start up before
                // the lips or tip release to avoid an intervening vowel.
                g.t0 = (c.t0 - 0.015).max(prev.t0 - 0.005).min(g.t1);
                g.ramp_in = 0.011 / speed;
            }
            return;
        }
        // A front vowel can pull the dorsum so far forward that /k/
        // sounds coronal ("cable" → "table"). A high offglide can
        // have the same effect from the other side ("I caught").
        // Anchor the dorsum through the seal, then free it just before
        // opening. Less correction is needed on the way *out* of /i/.
        let before_front = self.right.is_some_and(|v| matches!(v.ipa.as_str(), "e" | "i" | "ɛ" | "ɛ̞" | "ɪ" | "ɪ̞" | "æ̝"));
        let after_front = self.left.last().is_some_and(|v| matches!(v.ipa.as_str(), "i" | "ɪ"))
            && self.right.is_some_and(|v| v.kind == "vowel");
        if c.ipa == "k" && g.targets.has(TbX) && (before_front || after_front) {
            // Retracting too far after the high vowel also produced a
            // sharp hiss in the shorter tract ("we called"). At high
            // rates the tongue has less time to travel back on its own.
            g.targets.set(TbX, if before_front { 2.04 } else { 2.17 + 0.28 * female_weight(self.body) / speed });
            g.strength = 5.;
            g.ramp_out = 0.025 / speed;
            g.t1 = (g.t1 - 0.014 / speed).max(g.t0);
        }
        if tip_first && g.targets.has(TbX) {
            // Start back late. Staying forward until the end made
            // "kid" sound like it began with another /t/.
            g.ramp_in = 0.018 / speed;
            g.t0 = (g.t0 + 0.006 / speed).min(g.t1);
        }
        match g.label_str() {
            // With a lighter tip on /d/ the dorsum can start up while
            // the blade is still high. Waiting for the release gave
            // a brief vowel between "could" and "grab".
            "k" | "g" if g.targets.has(TbY) && self.prev.is_some_and(|p| p.ipa == "d") => {
                // After a lateral the tongue is already up. A full
                // lead caused suction during the /d/ of "old gold".
                let lead = if matches!(self.left, [.., p, _] if p.kind != "vowel") { 0.038 } else { 0.052 };
                g.t0 = (c.t0 - lead / speed).min(g.t1);
                g.ramp_in = 0.014 / speed;
            }
            // A front closure has to open before the dorsum finishes rising.
            // Its usual 24 ms lead + 30 ms ramp can compress trapped air to
            // 8x lung pressure in "grab coffee". Start the strong approach
            // just before the boundary, as the lips or tongue tip let go.
            "k" | "g" if g.targets.has(TbY) && self.prev.is_some_and(|p| matches!(p.ipa.as_str(), "p" | "b" | "t")) => {
                let lag = if into_l {
                    // Before L there is less time to bring the dorsum
                    // up. Start as the tip drops, or after the lips part.
                    g.speed = Some(1.);
                    g.t1 += 0.012 * fast;
                    match self.prev.map(|s| s.ipa.as_str()) {
                        Some("t") => -0.004 * fast,
                        Some("b") => 0.015,
                        _ => 0.010,
                    }
                } else if tip_first {
                    -0.006 * fast
                } else if c.ipa == "g" && self.prev.is_some_and(|p| p.ipa == "b") {
                    0.005
                } else {
                    0.
                };
                g.t0 = g.t0.max(c.t0 + lag / speed).min(g.t1);
                g.ramp_in = 0.011 / speed;
                if c.ipa == "k" && self.prev.is_some_and(|p| matches!(p.ipa.as_str(), "b" | "p")) {
                    // As the lips part in “grab coffee”, the tongue has
                    // to finish rising. A following consonant (“grab
                    // Chris”) pulls it away sooner. Limit the extra hold
                    // so even a quick “grab cookies” has an audible vowel.
                    g.t0 -= 0.017 * fast;
                    g.t1 += 0.014 * fast.min(0.5) + if self.right.is_some_and(|s| s.kind != "vowel") { 0.011 } else { 0.005 };
                }
            }
            // The long anticipatory movement for /k/ cuts off the voicing of /g/.
            "g" if g.targets.has(TbY) => {
                // After an open diphthong ("I grew"), the tongue can
                // run out of time to reach the palate before the /ɹ/.
                if self.next.is_some_and(|s| s.ipa == "ɹ")
                    && self.prev.is_some_and(|s| matches!(s.ipa.as_str(), "aɪ" | "ɔɪ" | "aʊ"))
                {
                    g.t0 -= 0.018 * fast;
                    g.t1 += 0.009 * fast;
                }
                g.t0 = (g.t0 + 0.012 / speed).min(g.t1);
                if self.g_after_ts_or_dz() {
                    // Get the back up before the tip drops at high rates.
                    let overlap = (speed - 1.4).clamp(0., 0.9);
                    g.t0 -= 0.009 * overlap;
                    g.t1 += 0.002 * overlap;
                }
                if self.front_g().is_some() {
                    g.t1 = (g.t1 - 0.010 / speed).max(g.t0);
                }
            }
            _ => {}
        }
    }

    fn aspiration(&self, g: &mut Gesture, extra: &mut Vec<Gesture>) {
        let speed = self.speed;
        let aspirated = g.label_str() == "aspiration" && g.targets.get(ControlKey::ABDUCTION).unwrap_or(0.) > 0.28;
        let c = self.current;
        if g.label_str() == "aspiration"
            && matches!(c.ipa.as_str(), "p" | "t" | "k")
            && let Some(v) = self.right
            && v.kind == "vowel"
        {
            // Protect the first vowel target, even in a glide. A full
            // aspiration and the next /k/ left only a couple of voiced
            // milliseconds in "ticket" and "pictures". Take back half
            // the time lost to shortening a full 160 ms vowel, up to
            // 30 ms. The weaker releases have less time to give back.
            let cut = if !aspirated {
                0.006
            } else if v.stress.unwrap_or(0) == 0 {
                0.017
            } else {
                (0.080 - 0.5 * (v.t1 - v.t0) * speed).clamp(0., 0.030)
            };
            // Take the hold first. Only part of the closing ramp is
            // voiceless, so shorten it a little more for the remainder.
            let hold = ((g.t1 - c.t1) * speed).max(0.).min(cut);
            g.t1 = (g.t1 - hold / speed).max(g.t0);
            g.ramp_out = (g.ramp_out - 1.14 * (cut - hold) / speed).max(0.011_f64.min(g.ramp_out));
        }
        if aspirated {
            extra.push(
                Gesture::new(
                    g.t0 - 0.009 / speed,
                    g.t1 + 0.020 / speed,
                    0.030 / speed,
                    0.030 / speed,
                    1.,
                    Targets::default().with(ControlKey::ASPIRATION, 0.87),
                )
                .label("aspiration jet"),
            );
        }
        if g.label_str() == "h" {
            // A breath between vowels can keep some voicing. Let a
            // nasal finish ringing before opening for "can hear" too.
            // An earlier cutoff sounded like the /t/ in "can't hear".
            let prev = self.left.last();
            let nasal = prev.is_some_and(|s| matches!(s.ipa.as_str(), "n" | "m" | "ŋ"));
            let ab = match prev {
                None => 0.230,
                Some(_) if nasal => 0.183,
                Some(s) if s.kind == "vowel" => {
                    // Keep the folds a little closer through the longer
                    // breath in "way home". Voicing depends on the actual
                    // gap, so undo the gesture's scaling by tract area.
                    let stressed = self.right.is_some_and(|v| v.stress == Some(1));
                    let gap = 0.145 - if stressed { 0.008 } else { 0. };
                    let scale = self.body.body().scale;
                    (gap / (scale * scale)).min(0.192)
                }
                _ => 0.25,
            };
            g.targets.set(ControlKey::ABDUCTION, ab);
            let (delay, advance) = match prev {
                // Start closing as the first breath arrives. Waiting
                // until the vowel left a separate puff before "Hey".
                None => (0.008, 0.024),
                Some(_) if nasal => (0.023, 0.004),
                // Leave a brief breath inside the glide from "way"
                // into "home". A full hold cut both vowels short.
                Some(s) if s.kind == "vowel" => {
                    g.strength = 2.;
                    g.ramp_in += 0.013 / speed;
                    g.ramp_out += 0.014 / speed;
                    (0.031, 0.023)
                }
                // After an obstruent the folds are already apart. At
                // the usual release time the first 20 ms of the vowel
                // in "right here" could come out as a separate hiss.
                Some(s) if matches!(s.kind.as_str(), "stop" | "affricate" | "fricative") => (0.008, 0.016),
                _ => (0.008, 0.004),
            };
            g.t0 = (g.t0 + delay / speed).min(g.t1);
            g.t1 = (g.t1 - advance / speed).max(g.t0);
            if prev.is_none() {
                g.ramp_out += 0.016 / speed;
            }
            extra.push(
                Gesture::new(
                    g.t0 - 0.028 / speed,
                    g.t1 + 0.030 / speed,
                    0.03 / speed,
                    0.03 / speed,
                    1.,
                    Targets::default().with(ControlKey::ASPIRATION, 1.),
                )
                .label("aspiration jet"),
            );
        }
    }

    fn adjacent_vowels(&self, g: &mut Gesture, extra: &mut Vec<Gesture>) {
        let c = self.current;
        let speed = self.speed;
        // Get the lip to the teeth before the folds part. Otherwise
        // a high offglide becomes a second hiss in "two forks" and
        // the vowel cuts out 25 ms early in "coffee" and "California".
        let high_glide = self.prev.is_some_and(|p| matches!(p.ipa.as_str(), "u̟" | "ʉ̟"));
        let between_vowels = self.left.last().is_some_and(|s| s.kind == "vowel") && self.right.is_some_and(|s| s.kind == "vowel");
        if c.ipa == "f" && (high_glide || between_vowels) {
            let (lip, spread, return_lead) = if high_glide { (0.012, 0.024, 0.) } else { (0.010, 0.022, 0.007) };
            if g.targets.has(Labiodental) {
                g.t0 -= lip / speed;
                g.speed = Some(1.67);
            } else if g.label_str() == "voiceless" {
                g.t0 = (g.t0 + spread / speed).min(g.t1);
                g.t1 = (g.t1 - return_lead / speed).max(g.t0);
            }
        }
        if self.left.last().is_some_and(|p| p.kind == "vowel") {
            if g.label_str() == "ʃ" && g.targets.has(TtY) {
                // Let the tongue body lower as the blade approaches the
                // palate. A second constriction behind the blade cut off
                // the beginning of the hiss, especially in "blue shoes".
                extra.push(
                    Gesture::new(
                        g.t0,
                        (g.t1 - 0.022 / speed).max(g.t0),
                        0.064 / speed,
                        0.042 / speed,
                        2.,
                        Targets::default().with(TbY, 7.0),
                    )
                    .label("ʃ"),
                );
                g.t0 -= 0.008 / speed;
            }
            if g.label_str() == "voiceless" && matches!(c.ipa.as_str(), "ʃ" | "s") {
                // Let the preceding vowel run up to the channel opening.
                g.t0 += 0.016 / speed;
            }
        }
        if let Some(n) = self.right {
            if g.label_str() == "voiceless"
                && hiss(&c.ipa)
                && (n.ipa == "i"
                    || n.ipa == "o" && n.stress.unwrap_or(0) > 0
                    || matches!(n.ipa.as_str(), "ɪ" | "ə" | "ʊ̟") && n.stress.unwrap_or(0) == 0 && (n.t1 - n.t0) * speed < 0.090)
            {
                // Adduct as the hiss subsides. Otherwise the folds can
                // miss the last vowel of "traffic" or meet only twice
                // before the R in a quick "California".
                g.t1 = (g.t1 - 0.012 / speed).max(g.t0);
                g.ramp_out -= 0.004 / speed;
            }
            if c.ipa == "ɹ" && matches!(n.ipa.as_str(), "i" | "ɪ" | "ɪ̞") {
                // Bunch the tongue before a high front vowel. Move the dorsum
                // ahead of the tip and start uncurling before the vowel.
                if let (Some(x), Some(y)) = (g.targets.get(TbX), g.targets.get(TbY)) {
                    g.targets.set(TbX, x + 0.65).set(TbY, y + 0.15);
                    g.t1 = (g.t1 - 0.027 / speed).max(g.t0);
                } else if g.targets.has(TtCurl) {
                    g.t1 = (g.t1 - 0.012 / speed).max(g.t0);
                    g.release_hold = Some(0.022 / speed);
                }
            }
        }
    }

    fn part_folds(&self, extra: &mut Vec<Gesture>, start: f64, end: f64) {
        // Abduction is an area, so a smaller larynx needs less opening.
        let scale = self.body.body().scale;
        let open = Targets::default().with(ControlKey::ABDUCTION, 0.16 * scale * scale);
        let ramp = 0.012 / self.speed;
        extra.push(Gesture::new(start, end, ramp, ramp, 6., open).label("release"));
    }

    fn rhotic(&self, g: &mut Gesture, extra: &mut Vec<Gesture>) {
        if !self.right.is_some_and(|s| s.kind == "vowel") {
            return;
        }
        let speed = self.speed;
        if let Some(prev) = self.left.last()
            && matches!(prev.kind.as_str(), "stop" | "affricate" | "fricative")
        {
            let (start, aperture) = match prev.ipa.as_str() {
                // In “brother” the tongue can curl while the lips are
                // still sealed. Wait for the back closure in “big bridge”
                // to part first or the curl draws a vacuum between seals.
                "b" => {
                    let (lead, rise) = if matches!(self.left, [.., s, _] if matches!(s.ipa.as_str(), "g" | "k" | "ŋ")) {
                        (0.033, 0.040)
                    } else {
                        (0.055, 0.060)
                    };
                    g.t0 = (self.current.t0 - lead / speed).max(prev.t0).min(g.t1);
                    g.ramp_in = rise / speed;
                    (self.current.t0.min(g.t1), 0.43)
                }
                // Round ahead of the curl in “drive” and “grab”. The tongue
                // has to release the stop first. Early rounding pops the P
                // in “price”, which already has a sharp burst.
                "d" | "t" | "g" | "k" => (g.t0 - 0.016 / speed, 0.32),
                _ => return,
            };
            g.targets.set(LipProt, 0.98);
            let lips = Targets::default().with(LipAp, aperture).with(Larynx, -0.51);
            extra.push(
                Gesture::new(start, g.t1 + 0.007 / speed, 0.035 / speed, 0.044 / speed, 6., lips)
                    .speed(1.67)
                    .label("ɹ"),
            );
            if prev.ipa == "b" {
                // Let the air escape quietly as the lips part, before
                // full voicing resumes through the narrow tongue channel.
                let end = self.current.t0 + 0.003 / speed;
                self.part_folds(extra, (end - 0.006 / speed).max(prev.t0).min(end), end);
            }
            return;
        }
        // The brief curl between vowels ("burrito") scarcely lowered F3
        // in shorter tracts. Lengthen the front cavity with the lips
        // while the tongue narrows the palate and pharynx together.
        // The narrower space at the faucial arches raises F3 through
        // the curl. Keep some rounding even in the longest tract.
        let amt = (0.68 + 3.4 * (1. - self.body.body().scale)).clamp(0.68, 1.02);
        for (key, delta) in [(LipProt, 0.52), (LipWidth, -0.06), (TtX, -0.07), (TtY, 0.08), (Root, -0.20)] {
            if let Some(x) = g.targets.get(key) {
                g.targets.set(key, x + amt * delta);
            }
        }
        g.t0 -= 0.006 * amt / speed;
        g.t1 += 0.004 * amt / speed;
        g.speed = Some(g.speed.unwrap_or(1.3) + 0.12 * amt);
        let rounding = Targets::default().with(LipAp, 0.38).with(Larynx, -0.52);
        extra.push(Gesture::new(g.t0 - 0.008 / speed, g.t1, 0.042 / speed, 0.034 / speed, 6. * amt, rounding).label("ɹ"));
    }

    fn sonorant(&self, g: &mut Gesture, extra: &mut Vec<Gesture>, approach: Option<f64>) {
        let speed = self.speed;
        match g.label_str() {
            // A short apical strike over a moving tongue body. A stop's 30 ms approach held
            // contact through most of the weak vowel in "pretty".
            "ɾ" if g.targets.has(TtY) => {
                // In "could always" the tip starts low after the velar
                // release and schwa. Start its rise earlier, especially
                // at speed, or it misses the ridge altogether.
                if let [.., k, v] = self.left
                    && k.ipa == "k" && v.ipa == "ə"
                {
                    g.t0 -= (0.008 * speed).min(0.012);
                } else if let Some(v) = self.left.last().filter(|v| {
                    v.ipa == "ɑ̹" || self.tap_n && matches!(v.ipa.as_str(), "æ̠" | "ʌ̟")
                }) {
                    // With the jaw wide open, a late strike touched the
                    // palate too briefly to interrupt the air. Start
                    // further forward and let go early for the vowel.
                    let fast = tap_advance(speed);
                    g.targets.set(TtX, 6.45);
                    g.t0 = (g.t0 - 0.016 - 0.015 * fast).max(v.t0 + 0.019).min(g.t1);
                    g.t1 = (g.t1 - 0.003 - 0.002 * fast).max(g.t0);
                } else {
                    // A tap after PRICE catches the rising jaw. In
                    // "would have" catch the ridge before the next V.
                    let glide = self.prev.is_some_and(|v| v.ipa == "aɪ");
                    let weak = self.prev.is_some_and(|v| v.ipa == "ʊ̟")
                        && self.next.is_some_and(|s| s.ipa == "ə" && s.word_end != Some(true));
                    // Rise sooner from the open vowel of "let him" or "get another".
                    let low = self.word_end && self.prev.is_some_and(|v| matches!(v.ipa.as_str(), "ɛ̞" | "ɛ"))
                        && (self.tap_n || self.next.is_some_and(|v| matches!(v.ipa.as_str(), "ɪ" | "ɚ")));
                    let lead = if glide || weak { 0.011 } else if low { 0.007 } else { 0. };
                    g.t0 = (g.t0 + 0.004 - lead * tap_advance(speed)).min(g.t1);
                    // The dorsum is still rising and back at the end
                    // of “how” and “go”. Reach earlier for weak “to”.
                    if let Some(prev) = self.prev.filter(|p| p.word_end == Some(true))
                        && self.next.is_some_and(|v| v.ipa == "ə" && v.word_end == Some(true))
                    {
                        g.t0 -= match prev.ipa.as_str() {
                            "aʊ" => 0.010 + 0.010 * tap_advance(speed),
                            "oʊ" | "o̟ʊ" | "u" | "u̟" | "ʉ̟" => 0.003 + 0.006 * tap_advance(speed),
                            _ => 0.,
                        };
                    }
                }
                g.ramp_in = 0.013 / speed;
                g.ramp_out = 0.009 / speed;
                g.release_hold = Some(0.012 / speed);
            }
            // The retraction for a dark L starts before the tip rises. The two gestures
            // together gave syllabic /l/ almost exactly the resonances of /ɚ/ in "water".
            "ɫ" if g.targets.has(Lateral) => {
                g.targets.remove(TbX);
                g.targets.remove(TbY);
                // Reach farther along the slope toward the incisors
                // as the back retracts. A contact high on the ridge,
                // especially with rounded lips, turns "hold" into "hoard".
                g.targets.set(TtX, 7.25).set(TtY, 8.77);
                // In “fill” retraction used to take over during the /f/,
                // leaving almost no voiced front vowel. Keep the tongue
                // high a little longer and let the tip catch up.
                let front = self.prev.is_some_and(|p| matches!(p.ipa.as_str(), "i" | "ɪ"));
                let (x, y, lead, ramp, weight) = if front {
                    (1.64, 6.68, 0.008, 0.039, 3.1)
                } else {
                    (1.23, 6.28, 0.018, 0.069, 6.0)
                };
                if let Some(next) = self.right {
                    match next.ipa.as_str() {
                        "b" => {
                            // Keep the tip up into the lip closure,
                            // including the longer /b/ in slow speech.
                            let dur = next.t1 - next.t0;
                            g.t1 = (g.t1 + 0.030 / speed + 0.84 * (dur - 0.062 / speed)).max(g.t0);
                        }
                        "d" | "t" | "n" => {
                            // Give the sides time to seal at the ridge.
                            let advance = 0.012 / speed + 0.016 * (speed - 1.).min(0.7);
                            g.t1 = (g.t1 - advance).max(g.t0);
                            g.ramp_out = 0.010 / speed;
                        }
                        _ => {}
                    }
                }
                let back = Targets::default().with(TbX, x).with(TbY, y).with(Larynx, -0.3);
                let mut start = g.t0 - lead / speed;
                let mut rise = ramp / speed;
                // In “single” the short schwa let the pull for L compress
                // air behind a still sealed G. Start moving just before the
                // release, keeping time for the dorsum to reach its target.
                if let [.., stop, vowel] = self.left
                    && matches!(stop.ipa.as_str(), "g" | "k")
                    && vowel.ipa == "ə"
                {
                    let earliest = stop.t1 - 0.012 / speed;
                    start = start.max(earliest + 0.050 / speed).min(g.t1);
                    rise = rise.min((start - earliest).max(0.001));
                }
                let end = (g.t1 - 0.012 / speed).max(start);
                extra.push(Gesture::new(start, end, rise, 0.022 / speed, weight, back).speed(1.3).label("ɫ"));
            }
            // Before a back rounded vowel, lip protrusion through the onset left /l/
            // with the low third resonance of /ɹ/. Round later, as the tip lets go.
            "l" if g.targets.has(Lateral) => {
                let after_d = self.prev.is_some_and(|s| s.ipa == "d");
                if after_d || self.prev.is_some_and(|s| s.ipa == "n") {
                    // Undo the fixed anticipation so the sides stay
                    // closed through /n/ or /d/, then part promptly.
                    g.t0 = (g.t0 + 0.013).min(g.t1);
                    g.ramp_in = (g.ramp_in - 0.017 / speed).max(0.005);
                }
                if self.aspirated_l {
                    // /kl pl/. If the blade rises while the stop is still sealed,
                    // a narrow channel two cm behind the incisors directs the
                    // aspiration at the teeth. It sounds like /ks/. Land the
                    // tip nearer the teeth, just after the release.
                    g.t0 = (g.t0 + 0.012 / speed).min(g.t1);
                    g.targets.set(TtX, 7.22).set(TtY, 8.57);
                } else {
                    g.targets.set(TtX, 6.4).set(TtY, 9.25);
                }
                // Even onset /l/ needs some retraction. The almost
                // neutral dorsum put F2 ~500 Hz above the LA readings.
                // Between stress and a weak vowel the dorsum backs a
                // little further while the tip still makes contact.
                let (x, y) = if self.medial_l { (1.13, 6.26) } else { (1.38, 6.47) };
                let tg = Targets::default().with(TbX, x).with(TbY, y).with(LipAp, 0.61).with(LipProt, 0.2);
                // Keep this later start for retraction. Pulling back
                // behind a sealed D in "red light" gave over 25 cm H₂O.
                let start = if after_d { g.t0 + 0.020 / speed } else { g.t0 };
                if let Some(b) = self.left.last().filter(|s| s.ipa == "b") {
                    // In “blue” the tip is nearly up when the lips
                    // part. Waiting for release left an extra vowel.
                    // As the tip rises, bring the body forward to make
                    // room for air or “blend” starts with a P.
                    g.t0 = (g.t0 - 0.044 / speed).max(b.t0);
                    g.t1 = (g.t1 - 0.033 / speed).max(g.t0);
                    g.ramp_in = 0.058 / speed;
                    g.speed = Some(0.96);
                    g.targets.set(TtX, 6.75).set(TtY, 8.93);
                    let forward = Targets::default().with(TbX, 3.51);
                    extra.push(Gesture::new(g.t0, self.current.t0.max(g.t0), g.ramp_in, 0.043 / speed, 6., forward).label("b"));
                }
                extra.push(
                    Gesture::new(
                        start,
                        (g.t1 - 0.014 / speed).max(start),
                        approach.unwrap_or(0.047) / speed,
                        0.034 / speed,
                        5.6,
                        tg,
                    )
                    .speed(1.3)
                    .label("l"),
                );
            }
            // A small, rounded opening at the lips lets both resonances rise as the
            // tongue and lips move into the following vowel.
            "w" if g.targets.has(LipAp) => {
                let price = self.next.is_some_and(|s| s.ipa == "aɪ");
                let face = self.next.is_some_and(|s| s.ipa == "eɪ");
                if price || face || self.right.is_some_and(|s| s.ipa == "ɒ") {
                    // Let the jaw open while the lips are still rounded.
                    // A little more room over the tongue in "way" lets
                    // the voice build before F2 rises toward the front vowel.
                    let a = g.t0;
                    let z = g.t1;
                    // After a pause or with a high tongue in "go watch",
                    // retract as well as lower the tongue. A near seal cut
                    // off the voice. Lowering alone raised F2 toward L.
                    // The glide out of "say" already leaves enough room.
                    let (x, y) = if face {
                        (2.25, 7.26)
                    } else if self.prev.is_none() {
                        (1.95, 7.32)
                    } else if self.prev.is_some_and(|s| matches!(s.ipa.as_str(), "i" | "u" | "u̟" | "ʉ̟" | "oʊ" | "o̟ʊ" | "k")) {
                        (1.95, 7.26)
                    } else {
                        (2.25, 7.49)
                    };
                    g.targets.set(LipAp, 0.134).set(LipProt, 1.39).set(TbX, x).set(TbY, y).set(Larynx, -0.21);
                    g.t1 = (z - 0.036 / speed).max(a + 0.010 / speed);
                    g.ramp_out = 0.028 / speed;
                    let round = Targets::default().with(LipProt, 1.39).with(LipWidth, 0.10);
                    // Hold rounding into the first half of PRICE to
                    // separate "white" from "light" through the glide.
                    let (hold, release) = if price {
                        (0.030, 0.088)
                    } else if face {
                        (0., 0.038)
                    } else {
                        (0.006, 0.062)
                    };
                    extra.push(Gesture::new(a, z + hold / speed, 0.047 / speed, release / speed, 6.4, round).label("w"));
                } else if self.right.is_some_and(|s| s.ipa == "o") {
                    // In "warm" /w/ can sound like an extra /u/. Part
                    // the lips early here too, with less protrusion.
                    g.targets.set(LipAp, 0.182).set(LipProt, 1.08);
                    g.t1 = (g.t1 - 0.036 / speed).max(g.t0 + 0.010 / speed);
                    g.ramp_out = 0.028 / speed;
                } else {
                    // Keep both resonances low through most of /w/, then
                    // let them rise into an unrounded vowel ("we").
                    g.targets.set(LipAp, 0.13).set(LipProt, 1.34).set(TbX, 2.34).set(TbY, 7.48);
                    g.t1 = (g.t1 - 0.015 / speed).max(g.t0);
                    g.ramp_out = 0.028 / speed;
                }
                // Keep the lip rounding but start W a little farther
                // forward. Retracting under the G in "big wave" shut
                // off its voice and made it sound like a K.
                if let [.., v, stop] = self.left
                    && stop.ipa == "g"
                    && Self::high_before_g(v)
                    && let Some(x) = g.targets.get(TbX)
                {
                    g.targets.set(TbX, x + 0.30);
                }
                // With the shorter tract the same rounding leaves a
                // wider gap. Narrow both constrictions at the onset and
                // let the vowel take over sooner. During a preceding
                // stop this would compress a sealed cavity.
                if !self.left.last().is_some_and(|s| s.kind == "stop") {
                    let w = 0.08 + 0.88 * female_weight(self.body);
                    let aperture = g.targets.get(LipAp).unwrap();
                    g.targets.set(LipAp, (aperture - 0.060 * w).max(0.020));
                    if let Some(y) = g.targets.get(TbY) {
                        g.targets.set(TbY, y + 0.064 * w);
                    }
                    let c = self.current;
                    g.t0 -= 0.006 * w / speed;
                    g.t1 = g.t1.min(c.t0 + (0.80 - 0.14 * w) * (c.t1 - c.t0)).max(g.t0);
                    g.speed = Some(g.speed.unwrap_or(1.3) + 0.06 * w);
                }
            }
            _ => {}
        }
    }

    fn dental(&self, g: &mut Gesture) {
        let speed = self.speed;
        let c = self.current;
        // A full approach to /v/ can start 45 ms before a 38 ms
        // consonant. Keep the movement short between voiced sounds and
        // carry the folds with it. In "of the" keep the lip close until
        // the tongue takes over to avoid a second release.
        let into_th = c.ipa == "v" && self.right.is_some_and(|s| s.ipa == "ð");
        let voiced_lips = self.next.is_some_and(|s| matches!(s.ipa.as_str(), "b" | "m"));
        let article = article_adjustment(speed) > 0.
            && self.prev.is_some()
            && c.ipa == "ð"
            && self.next.is_some_and(|v| v.ipa == "ə" && v.word_end == Some(true));
        let link_th = c.ipa == "ð" && self.prev.is_some_and(|p| {
            matches!(p.ipa.as_str(), "v" | "z" | "s" | "ʃ" | "ʒ" | "tʃ" | "dʒ")
        });
        let into_glide = c.ipa == "v" && self.right.is_some_and(|s| s.ipa == "j");
        let into_z = c.ipa == "v" && self.right.is_some_and(|s| s.ipa == "z");
        let double_v = c.ipa == "v" && (self.prev.is_some_and(|s| s.ipa == "v") || self.right.is_some_and(|s| s.ipa == "v"));
        let after_hiss = c.ipa == "v" && self.prev.is_some_and(|s| hiss(&s.ipa));
        let between_vowels = self.v_between_vowels();
        match g.label_str() {
            // Leave a small slit under the upper incisors. An open neighbouring
            // vowel can otherwise pull the lip twice as far down as the target.
            "v" if g.targets.has(Labiodental) => {
                g.strength = 90.0;
                let aperture = if between_vowels {
                    // A long V in "have it" can still pinch off the
                    // voice. Leave up to 0.28 mm more room as the lip
                    // has time to settle against the teeth.
                    let hold = ((c.t1 - c.t0) * speed - 0.050).clamp(0., 0.016);
                    0.045 + 1.75 * hold
                } else if double_v || into_z || self.prev.is_some_and(|s| s.ipa == "f") {
                    // In “tough vote” the lip is already against the
                    // teeth. Ease the contact so the voice can start.
                    0.045
                } else if after_hiss && into_glide {
                    // Maintain a jet at the teeth as the tongue moves
                    // from the ridge to the palate in “nice view”.
                    -0.025
                } else if into_glide {
                    0.008
                } else {
                    -0.006
                };
                g.targets.set(LipAp, aperture);
                g.t0 -= 0.005 / speed;
                g.release_hold = Some(0.035 / speed);
                g.ramp_out = 0.014 / speed;
                if between_vowels || into_z {
                    if into_z {
                        // On a long V, closing both passages too early
                        // stops the voice in "gloves". Give the lip
                        // 36 ms to approach, more in a very slow word.
                        // At speed it must still beat the tongue in "loves".
                        let wait = (c.t1 - c.t0 - 0.036).clamp(0., 0.016 / speed);
                        let fast = ((speed - 1.) / 0.7).clamp(0., 1.);
                        g.t0 += wait - 0.006 * fast;
                        g.t1 -= 0.005 * fast;
                    }
                    // At fast rates the lip needs the full interval to
                    // reach the teeth even with a faster approach.
                    let hold = 0.008 * (speed - 1.15).clamp(0., 0.8);
                    g.speed = Some((1.8 * speed).clamp(2.115, 3.35));
                    g.t1 = (g.t1 + hold - 0.006 / speed).max(g.t0);
                    g.ramp_in = 0.018 / speed;
                } else if into_th {
                    g.speed = Some(1.94);
                    g.t0 -= 0.002 / speed;
                    g.ramp_in = 0.022 / speed;
                } else {
                    g.speed = Some(1.70);
                    g.t0 -= 0.007 / speed;
                }
            }
            "ð" if g.targets.has(TtY) => {
                g.t0 -= 0.006 / speed;
                g.strength = 72.0;
                // Release promptly into the short vowel of "the".
                if article {
                    g.t1 = (g.t1 - 0.004 / speed).max(g.t0);
                    g.ramp_out = 0.014 / speed;
                }
                // At a fresh onset a tightly braced tip traps the first breath
                // and releases with the burst of a /d/. Let the tip just touch.
                if link_th {
                    // In "of the", "was the" and "reach the" a full
                    // seal cuts off the preceding fricative. Let the
                    // tip approach the teeth late and leave a channel.
                    g.targets.set(TtY, 8.47);
                    g.t0 = (g.t0 + 0.022 / speed).min(g.t1);
                    g.ramp_in = 0.018 / speed;
                } else if let Some(p) = self.prev.filter(|p| matches!(p.ipa.as_str(), "t" | "d" | "k" | "p" | "b")) {
                    // Let the first closure release as the tip meets the teeth.
                    // A second tight seal traps air behind the tip in "take the".
                    // After the lips meet ("keep the change") use a lighter
                    // contact. Let the longer voiced lip seal finish first.
                    let light = article || matches!(p.ipa.as_str(), "p" | "b");
                    g.targets.set(TtY, if light { 8.45 } else { 8.52 });
                    let delay = if p.ipa == "b" { 0.037 } else { 0.012 };
                    g.t0 = (g.t0 + delay / speed).min(g.t1);
                    g.ramp_in = 0.018 / speed;
                } else if g.t0 <= self.left.first().unwrap_or(c).t0 {
                    g.targets.set(TtY, 8.45);
                }
            }
            "voiceless" => {
                if let Some(opening) = g.targets.get(ControlKey::ABDUCTION) {
                    // Abduction scales with area, but vibration stops at
                    // an absolute gap. Keep at least 19 mm² at full
                    // spread. In the shortest tract “five” could start
                    // with a vibrating /v/ even at full spread.
                    let scale = self.body.body().scale;
                    let spread = if c.ipa == "θ" { 0.233 } else { opening };
                    g.targets.set(ControlKey::ABDUCTION, spread.max(0.19 / (scale * scale)));
                }
                // Let the murmur finish before the folds part for
                // "San Francisco". Coming out of /s/ they used to stay
                // apart through almost all of the /m/ in "that's my".
                if self.left.last().is_some_and(|s| s.kind == "nasal") {
                    g.t0 = (c.t0 + 0.008 / speed).min(g.t1);
                    g.ramp_in = 0.016 / speed;
                }
                if self.right.is_some_and(|s| s.kind == "nasal") {
                    g.t1 = (c.t1 - 0.017 / speed).max(g.t0);
                    g.ramp_out = 0.017 / speed;
                }
                if c.ipa == "f" && voiced_lips {
                    g.t1 = (g.t1 - 0.036 / speed).max(g.t0);
                }
                if let Some(v) = self.left.last().filter(|v| v.kind == "vowel") {
                    // Keep vibrating as the folds part for frication.
                    // At strength 6 the command saturates 39% into
                    // the ramp (12 ms). Allow up to 55 ms of actual
                    // opening, starting no more than 22 ms earlier.
                    // A shorter vowel needs time to get voiced first.
                    let room = v.t1 - v.t0 - 0.035 / speed;
                    if room > 0. {
                        let extra = (2. * room).min(0.110 / speed);
                        let start = g.t0 - g.ramp_in - 0.20 * extra;
                        g.t0 = (g.t0 + 0.80 * extra).min(g.t1);
                        g.ramp_in = g.t0 - start;
                    }
                }
            }
            "stop-like ð" => {
                if link_th {
                    g.t0 = (g.t0 + 0.014 / speed).min(g.t1);
                }
                // The folds are already apart for the frication. A
                // second opening under the tongue constriction lost
                // the voice in "love the" and "is that".
                let opening = if link_th {
                    0.010
                } else if article {
                    0.046
                } else {
                    0.106
                };
                g.targets.set(ControlKey::ABDUCTION, opening);
            }
            // The opening after a nasal is already smaller. Keep that distinction.
            "voiced frication" => {
                if c.ipa == "v" && voiced_lips {
                    // Bring the folds back together while air can
                    // still pass the teeth. Waiting for the seal
                    // left the start of "books" unvoiced in "of books".
                    g.targets.set(ControlKey::ABDUCTION, 0.045);
                    g.t1 = (g.t1 - 0.036 / speed).max(g.t0);
                } else if double_v || into_glide || into_z || after_hiss {
                    // "Love visiting" shares a long lip constriction.
                    // Opening the folds twice made "visiting" start with F.
                    // Before /j/ the palate also narrows. Resume voicing
                    // sooner on the longer V of "view" than in "have you".
                    g.targets.set(ControlKey::ABDUCTION, 0.045);
                    let lead = if into_glide && !self.word_end && !after_hiss { 0.042 } else { 0.024 };
                    g.t1 = (g.t1 - lead / speed).max(g.t0);
                    if into_glide || after_hiss {
                        g.ramp_out = 0.016 / speed;
                    }
                } else if c.ipa == "z" && self.left.last().is_some_and(|p| p.kind == "vowel") {
                    // In “eyes” keep the folds together through the end of the
                    // vowel, then spread them enough to let the buzz die away
                    // under the hiss. For “eyes open” bring them back together
                    // while the tongue is still up.
                    let link = self.right.is_some_and(|s| {
                        s.kind == "vowel" || matches!(s.ipa.as_str(), "m" | "n" | "ŋ" | "w" | "j" | "ɹ" | "ɫ" | "l")
                    });
                    g.targets.set(ControlKey::ABDUCTION, if link { 0.150 } else { 0.185 });
                    g.t0 = (c.t0 + 0.004 / speed).min(c.t1);
                    g.t1 = if link { (c.t1 - 0.013 / speed).max(g.t0) } else { c.t1 };
                    g.ramp_in = 0.022 / speed;
                    g.ramp_out = 0.016 / speed;
                } else if c.ipa == "z" && self.prev.is_some_and(|p| p.ipa == "v") {
                    // In "lives" the Z starts while the lip is still up.
                    // Let the tongue take over the jet without losing
                    // voicing behind the two constrictions.
                    g.targets.set(ControlKey::ABDUCTION, 0.100);
                } else if c.ipa == "v" {
                    g.targets.set(ControlKey::ABDUCTION, if into_th { 0.100 } else { 0.117 });
                    // Between vowels, adduct again while the lip is
                    // still up so voicing carries into the next vowel.
                    let (lag, lead) = if between_vowels {
                        g.ramp_out = 0.017 / speed;
                        (0.011, 0.026)
                    } else if into_th {
                        (0.005, 0.008)
                    } else {
                        (0.0, 0.008)
                    };
                    g.t0 = (g.t0 + lag / speed).min(g.t1);
                    g.t1 = (g.t1 - lead / speed).max(g.t0);
                    if between_vowels {
                        // At slow rates keep the lip up longer but
                        // start bringing the folds together promptly.
                        g.t1 = g.t1.min(g.t0 + 0.012 / speed);
                    }
                } else if g.targets.get(ControlKey::ABDUCTION) == Some(VOICED_FRICATIVE_OPENING) {
                    g.targets.set(ControlKey::ABDUCTION, if article { 0.075 } else { 0.117 });
                }
            }
            _ => {}
        }
    }

    fn sibilant(&self, g: &mut Gesture, extra: &mut Vec<Gesture>) {
        let speed = self.speed;
        let c = self.current;
        match g.label_str() {
            // Narayanan et al. (JASA 1995, tables I, II and V): 2.08–3.37 cm
            // between the constriction and the lips for /ʃ/. We measured 3.5–4.
            // Raise the blade closer to the teeth, following the palate to
            // preserve the ~0.2 cm² channel. Keep the stop part of /tʃ/ sealed.
            "ʃ" | "ʒ" | "tʃ" | "dʒ" if g.targets.has(LipProt) => {
                let after_liquid = self.prev.is_some_and(|s| matches!(s.ipa.as_str(), "ɫ" | "ɹ"));
                let before_th = self.next.is_some_and(|s| s.ipa == "ð");
                if matches!(c.ipa.as_str(), "tʃ" | "dʒ") && (after_liquid || before_th)
                    && !g.targets.has(Jaw)
                    && let Some(y) = g.targets.get(TtY)
                {
                    // The sides can still leak around the blade in
                    // "I'll just" and even through the R in "larger".
                    // Seal them until the tip releases into the hiss.
                    if after_liquid {
                        g.targets.set(Lateral, 0.);
                    }
                    let reach = (speed - 1.).clamp(0., 1.);
                    g.speed = Some(2.24);
                    g.targets.set(TtY, y + 0.24 * reach);
                    g.t1 += 0.003 * reach;
                    if before_th {
                        g.t0 -= 0.006 * reach;
                    }
                }
                // In "did you", "kitchen" and "sausage" an early
                // closure takes most of a short vowel already
                // encroached on by the preceding obstruent.
                if matches!(c.ipa.as_str(), "tʃ" | "dʒ")
                    && let [.., stop, vowel] = self.left
                    && matches!(stop.ipa.as_str(), "d" | "p" | "t" | "k" | "s" | "z" | "ʃ")
                    && vowel.kind == "vowel"
                    && (c.t0 - vowel.t0) * speed < 0.132
                    && g.t0 < c.t0
                {
                    g.t0 = (g.t0 + 0.012 / speed).min(g.t1);
                    g.ramp_in = 0.021 / speed;
                    // Meet the palate near the following groove. A larger
                    // slide used up the seal before /dʒ/ in "sausage".
                    if !g.targets.has(Jaw)
                        && let Some(x) = g.targets.get(TtX)
                    {
                        g.targets.set(TtX, x + 0.24);
                    }
                }
                let f = female_weight(self.body);
                g.targets.set(LipAp, 1.2 + 0.14 * f).set(LipProt, 0.28 + 0.14 * f).set(LipWidth, 0.2 + 0.16 * f);
                // In "chairs" the blade was already forming a groove
                // after only 18 ms of contact. Hold the tongue still
                // longer before releasing into the fricative.
                if c.ipa == "tʃ" {
                    let hold = 0.012 / speed;
                    if g.targets.has(Jaw) {
                        g.t0 = (g.t0 + hold).min(g.t1);
                    } else {
                        g.t1 = (g.t1 + hold).max(g.t0).min(c.t1);
                        g.ramp_out += 0.004 / speed;
                    }
                }
                let after_lips = self.prev.is_some_and(|s| matches!(s.ipa.as_str(), "b" | "m" | "p"));
                let before_lips = self.next.is_some_and(|s| matches!(s.ipa.as_str(), "b" | "m" | "p"));
                // Overlap the two closures at speed. The tongue can
                // reach the palate while the lips still hold the M.
                if after_lips && !g.targets.has(Jaw)
                    && let Some(y) = g.targets.get(TtY)
                {
                    let reach = (2. * (speed - 1.)).clamp(0., 1.);
                    g.targets.set(TtY, y + 0.22 * reach);
                    g.t0 -= 0.007 * reach;
                    g.t1 += 0.006 * reach;
                }
                if after_lips || before_lips {
                    // Moving only the aperture preserves both the
                    // M in "I'm just" and the /ʃ/ in "fish bowl".
                    let mut lips = *g;
                    if before_lips {
                        lips.t1 = (g.t1 - 0.022 / speed).max(g.t0);
                    }
                    if after_lips {
                        lips.t0 = (c.t0 + 0.003 / speed).clamp(g.t0, lips.t1);
                        lips.ramp_in = 0.018 / speed;
                    }
                    lips.targets = Targets::default().with(LipAp, 1.2 + 0.14 * f);
                    g.targets.remove(LipAp);
                    extra.push(lips);
                }
                if let Some(jaw) = g.targets.get(Jaw)
                    && let Some(y) = g.targets.get(TtY)
                {
                    // Leave another millimetre below the groove in the
                    // shorter adult tract. The closure has no jaw target.
                    g.targets.set(Jaw, jaw + 0.12 * f);
                    g.targets.set(TtX, 6.03 + 0.21 * f).set(TtY, y - (0.274 + 0.178 * f));
                }
            }
            // Less rounding for the alveolars. Give the following vowel
            // control of the lips again before the hiss ends, e.g. "zoo".
            "s" | "z" if g.targets.has(TtY) => {
                // At speed the next dental gesture takes over before
                // the tongue can reach the groove in "was the".
                if c.ipa == "z" && self.right.is_some_and(|s| s.ipa == "ð") {
                    let lift = 0.40 * (speed - 1.).clamp(0., 0.7);
                    g.targets.set(TtY, g.targets.get(TtY).unwrap() + lift);
                }
                let f = female_weight(self.body);
                let a = g.t0 + 0.010 / speed;
                let lips = Targets::default()
                    .with(LipProt, 0.25 - 0.14 * f)
                    .with(LipAp, 0.64 + 0.51 * f)
                    .with(LipWidth, 0.51 + 0.28 * f);
                extra.push(
                    Gesture::new(a, (g.t1 - 0.021 / speed).max(a), 0.046 / speed, 0.043 / speed, 2., lips).label(g.label_str()),
                );
            }
            _ => {}
        }
    }
}

/// American coda /t/ often has glottal reinforcement before a consonant. Close at the
/// glottis together with the tongue instead of blowing a jet across the approaching tip.
pub(super) fn reinforce(plan: &mut Plan, input: &[Segment], starts: &[usize], speed: f64) {
    let mut offset = 0;
    for (k, s) in input.iter().enumerate() {
        let i = offset;
        offset += expand(&s.ipa).map_or(1, <[_]>::len);
        if i == 0 {
            continue;
        }
        let rhotic = s.ipa == "ɝ" && matches!(input[k - 1].ipa.as_str(), "ɹ" | "ɚ" | "ɝ");
        // With the same tongue position in “me” and “eat”, the folds
        // mark the boundary even when only the second vowel is strong.
        let repeated = repeated_i(&input[k - 1], s);
        // A new stressed vowel can start with a moment of glottal constriction.
        // Check the original word end, never the two targets of a diphthong.
        if input[k - 1].word_end == Some(true)
            && s.stress == Some(1)
            && plan.segments[i].kind == "vowel"
            && (rhotic || repeated || plan.segments[i - 1].kind == "vowel" && plan.segments[i - 1].stress == Some(1))
        {
            let edge = plan.segments[i].t0;
            let closure = if rhotic { 0.88 } else if repeated { 0.80 } else { 0.63 };
            plan.gestures.push(
                Gesture::new(
                    edge - 0.012 / speed,
                    edge + 0.004 / speed,
                    0.031 / speed,
                    0.029 / speed,
                    3.0,
                    Targets::default().with(ControlKey::CLOSURE, closure),
                )
                .label("onset"),
            );
        }
        if plan.segments[i - 1].kind != "vowel" || s.ipa != "t" || s.word_end != Some(true) {
            continue;
        }
        let Some(next) = plan.segments.get(i + 1) else { continue };
        if next.kind == "vowel" {
            continue;
        }
        let t = &plan.segments[i];
        for g in &mut plan.gestures[starts[i]..starts[i + 1]] {
            if g.label_str() == "aspiration" {
                g.targets.set(ControlKey::ABDUCTION, 0.0);
            }
        }
        plan.gestures.push(
            Gesture::new(
                // Align the throat closure with tongue contact. An
                // early squeeze cut off the end of "put the".
                t.t0 + 0.004 / speed,
                t.t1 - 0.011 / speed,
                0.040 / speed,
                0.023 / speed,
                3.0,
                Targets::default().with(ControlKey::CLOSURE, 0.97),
            )
            .label("coda t"),
        );
    }
}
