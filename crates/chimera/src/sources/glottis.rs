//! Parametric vocal-fold source: generates the glottal *area* waveform, which drives the
//! interactive glottal port of the airway network. Flow is computed by the network
//! (Bernoulli + inertance), so pulse skewing, F1 ripple and devoicing under oral closure
//! emerge from the physics.
//!
//! Voicing is gated physiologically:
//!  - transglottal pressure must exceed the phonation threshold (≈2–3 cmH₂O),
//!  - wide abduction (voiceless consonants, /h/) stops vibration.

use crate::math::{Drift, PI, Rng, TAU, clamp, cos, exp, js_max, js_min, pow, sin, smoothstep};
use crate::physics::CM_H2O;

#[derive(Clone, Copy, Debug)]
pub struct GlottisParams {
    /// fundamental frequency (Hz)
    pub f0: f64,
    /// peak vibratory area (cm²) at full effort
    pub amplitude: f64,
    /// abduction: static opening between the vocal processes (cm²)
    pub abduction: f64,
    /// posterior chink leakage (cm²), always open
    pub chink: f64,
    /// open quotient 0..1
    pub open_quotient: f64,
    /// how much of the cycle folds held apart lose of their closed phase, per cm² of abduction
    pub open_with_abduction: f64,
    /// fraction of the open phase spent opening (0.5 symmetric, larger = faster closing)
    pub skew: f64,
    /// 0 = smooth (raised-cosine) closure, 1 = abrupt slope at closure
    pub closure_sharpness: f64,
    /// Contribution of the smooth, pressure-dependent speaking stroke (0..1).
    pub contact: f64,
    /// Creak gesture depth (0..1), mapped to pulse parameters by the voice.
    pub creak: f64,
    /// vocal effort 0..1 (scales amplitude; pressed voice lowers OQ)
    pub effort: f64,
    /// cycle-to-cycle period perturbation (fraction, e.g. 0.006)
    pub jitter: f64,
    /// cycle-to-cycle amplitude perturbation (fraction, e.g. 0.04)
    pub shimmer: f64,
    /// vibrato depth (cents) and rate (Hz)
    pub vibrato_depth: f64,
    pub vibrato_rate: f64,
    /// slow random pitch drift (cents)
    pub drift: f64,
    /// vocal fry 0..1: low-frequency double-pulsing with short open phase
    pub fry: f64,
    /// diplophonia / period doubling 0..1 (alternating amplitude & period)
    pub diplophonia: f64,
    /// extra glottal closure force 0..1 (glottal stop / ejective: holds the folds shut)
    pub closure: f64,
    /// bifurcation 0..1: a logistic map drives per-cycle period and amplitude. Rising values walk
    /// through period doubling (subharmonics, ~0.3), period four (~0.55) into deterministic chaos (>0.62).
    pub chaos: f64,
}

pub const DEFAULT_GLOTTIS: GlottisParams = GlottisParams {
    f0: 110.0,
    amplitude: 0.16,
    abduction: 0.0,
    chink: 0.006,
    open_quotient: 0.62,
    open_with_abduction: 0.0,
    skew: 0.62,
    closure_sharpness: 0.6,
    contact: 0.0,
    creak: 0.0,
    effort: 0.7,
    jitter: 0.004,
    shimmer: 0.03,
    vibrato_depth: 0.0,
    vibrato_rate: 6.0,
    drift: 6.0,
    fry: 0.0,
    diplophonia: 0.0,
    closure: 0.0,
    chaos: 0.0,
};

/// The parameters of the speaking stroke stay fixed until the folds meet again.
#[derive(Clone, Copy, Debug)]
struct Stroke {
    open: f64,
    skew: f64,
    sharp: f64,
    contact: f64,
    closing: f64,
    norm: f64,
    impact: f64,
}

#[derive(Clone, Debug)]
pub struct ParametricGlottis {
    pub fs: f64,
    pub params: GlottisParams,
    /// Reference period of the speaking folds in seconds, set by the body.
    pub(crate) modal_period: f64,
    /// Share of the short adult stroke, set by the body.
    pub(crate) short_adult: f64,
    phase: f64,
    stroke: Option<Stroke>,
    cycle_amp: f64,
    jitter: f64,
    shimmer: f64,
    cycle_period_scale: f64,
    cycle_index: u64,
    chaos_x: f64,
    vib_phase: f64,
    rng: Rng,
    drift: Drift,
    drift_value: f64,
    drift_counter: i32,
    pitch_factor: f64,
    /// smoothed voicing gate 0..1 (telemetry)
    pub voicing: f64,
    voicing_sm: f64,
    /// smoothed transglottal pressure (dyn/cm²)
    dp_sm: f64,
    dp_coef: f64,
    voice_coef: f64,
    /// last area (telemetry)
    pub area: f64,
    /// instantaneous f0 actually used (telemetry)
    pub f0_now: f64,
    /// phonation threshold pressure (dyn/cm²)
    pub threshold: f64,
    // per-sample smoothing of control-rate parameters (steps in the glottal area at high airflow
    // radiate as clicks, because the output is the derivative of flow)
    static_sm: f64,
    closure_sm: f64,
    amp_sm: f64,
    sm_coef: f64,
}

impl ParametricGlottis {
    pub fn new(fs: f64) -> Self {
        ParametricGlottis {
            fs,
            params: DEFAULT_GLOTTIS,
            modal_period: 1.0 / 118.0,
            short_adult: 0.,
            phase: 0.0,
            stroke: None,
            cycle_amp: 1.0,
            jitter: 0.0,
            shimmer: 0.0,
            cycle_period_scale: 1.0,
            cycle_index: 0,
            chaos_x: 0.37,
            vib_phase: 0.0,
            rng: Rng::new(777),
            drift: Drift::new(fs / 32.0, 0.3, 4242),
            drift_value: 0.0,
            drift_counter: 0,
            pitch_factor: 1.0,
            voicing: 0.0,
            voicing_sm: 0.0,
            dp_sm: 0.0,
            dp_coef: 1.0 - exp(-TAU * 30.0 / fs),
            voice_coef: 1.0 - exp(-TAU * 25.0 / fs),
            area: 0.0,
            f0_now: 110.0,
            threshold: 2.5 * CM_H2O,
            static_sm: 0.0,
            closure_sm: 0.0,
            amp_sm: 0.0,
            sm_coef: 1.0 - exp(-1.0 / (0.004 * fs)),
        }
    }

    /// Reset phase etc.
    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.stroke = None;
        self.jitter = 0.0;
        self.shimmer = 0.0;
        self.voicing_sm = 0.0;
        self.dp_sm = 0.0;
    }

    /// This sample's rate (Hz): the pitch with its drift and vibrato, evaluated at a decimated rate
    /// (pitch modulation is slow), and fry.
    #[inline]
    fn modulated_f0(&mut self) -> f64 {
        let p = self.params;
        self.drift_counter -= 1;
        if self.drift_counter <= 0 {
            self.drift_counter = 32;
            self.drift_value = self.drift.step();
            self.vib_phase += ((p.vibrato_rate * 32.0) / self.fs) * (1.0 + 0.04 * self.drift_value);
            if self.vib_phase > 1.0 {
                self.vib_phase -= 1.0;
            }
            let cents = p.vibrato_depth * sin(TAU * self.vib_phase) + p.drift * self.drift_value;
            self.pitch_factor = pow(2.0, cents / 1200.0);
        }
        let mut f0 = p.f0 * self.pitch_factor;
        // fry pulls the rate down toward ~45 Hz
        if p.fry > 0.0 {
            f0 = f0 * (1.0 - p.fry) + js_min(f0, 48.0) * p.fry;
        }
        // During contact, a change in driving pressure also changes the
        // repetition rate. ~3.7 Hz/cm H₂O at 165 Hz, about normal speaking
        // pressure. Bound the effect of stop closures and their releases.
        if p.contact > 0.0 {
            let shift = clamp((self.dp_sm / CM_H2O - 6.55) * (3.7 / 165.0), -0.13, 0.13);
            f0 *= 1.0 + shift * js_min(1.0, p.contact / 0.65);
        }
        self.f0_now = f0;
        f0
    }

    /// The cycle's phase advance with per-cycle perturbations, at most half a cycle a sample (a
    /// plugin's bends can ask for more than the rate): a cycle is paid back one a sample, so a
    /// faster phase ran up a debt that kept the folds silent long after the pitch came down. A new
    /// cycle also begins its speaking stroke, whose creak delay can lengthen the cycle.
    #[inline]
    fn advance_phase(&mut self, f0: f64) {
        let p = self.params;
        self.phase += js_min((f0 / self.fs) / self.cycle_period_scale, 0.5);
        let next_cycle = self.phase >= 1.0;
        let previous_jitter = self.jitter;
        let previous_shimmer = self.shimmer;
        if next_cycle {
            self.phase -= 1.0;
            self.cycle_index += 1;
            let alt = if self.cycle_index & 1 == 1 { 1.0 } else { -1.0 };
            let mut chaos_p = 0.0;
            let mut chaos_a = 0.0;
            if p.chaos > 0.0 {
                let r = 2.9 + 1.1 * js_min(1.0, p.chaos);
                self.chaos_x = r * self.chaos_x * (1.0 - self.chaos_x);
                if !(self.chaos_x > 0.0 && self.chaos_x < 1.0) {
                    self.chaos_x = 0.37;
                }
                let dev = self.chaos_x - 0.5;
                chaos_p = 0.45 * p.chaos * dev;
                chaos_a = 1.1 * p.chaos * dev;
            }
            // Adjacent speaking strokes share a small displacement.
            // Carry only the perturbation across the join. Accumulating
            // the alternating or chaotic part can drive the cycle away.
            let mut jitter = p.jitter * self.rng.gauss();
            let mut shimmer = p.shimmer * self.rng.gauss();
            if p.contact > 0.0 {
                let mix = js_min(1.0, p.contact / 0.74);
                jitter += mix * (0.83 * self.jitter - 0.57 * jitter);
                shimmer += mix * (0.83 * self.shimmer - 0.45 * shimmer);
            }
            self.jitter = jitter;
            self.shimmer = shimmer;
            self.cycle_period_scale = 1.0 + jitter + p.diplophonia * 0.08 * alt + chaos_p;
            self.cycle_period_scale = clamp(self.cycle_period_scale, 0.55, 1.8);
            self.cycle_amp = js_max(0.12, 1.0 + shimmer - p.diplophonia * 0.35 * (if alt > 0.0 { 1.0 } else { 0.0 }) + chaos_a);
        }
        // Changing the closing time at a control tick can take an open glottis
        // straight to zero. Begin a new shape only on the next opening. Airflow,
        // abduction, voicing and phase still respond on every sample.
        if next_cycle {
            let oq = self.open_quotient();
            self.stroke = (p.contact > 0.0).then(|| {
                let excursion = clamp(0.04 * (self.cycle_amp - 1.0), -0.02, 0.02);
                let period = clamp(0.29 * (self.cycle_period_scale - 1.0), -0.02, 0.02);
                // Extra driving pressure and adduction shorten the opening
                // and steepen the return. Use the pressure across the folds
                // here, so oral occlusion takes effect even at steady effort.
                let drive = clamp((self.dp_sm / CM_H2O - 6.3) / 1.12, -1., 1.);
                let effort = clamp((p.effort - 0.47) / 0.082, -1., 1.);
                let contact = clamp((p.contact - 0.75) / 0.22, -1., 1.);
                let load = p.contact * clamp(0.50 * drive + 0.10 * effort + 0.60 * contact, -1., 1.);
                let recoil = p.contact * (1. - p.creak) * self.voicing_sm;
                // A larger swing gives a faster approach to contact.
                // Changing the entire return as much made the low
                // harmonics flutter. Vary the end most, easing off as the
                // folds separate or start to creak.
                let change = clamp((self.shimmer - previous_shimmer) * 58., -2.4, 2.4);
                let closing = -2.42 - 1.5 * load - recoil * (0.06 * change);
                let touch = js_min(1.0, p.contact / 0.74);
                let together = 1.0 - smoothstep(0.014, 0.10, self.static_sm - p.chink);
                let firm = touch * (1. - p.creak) * self.voicing_sm * together;
                let impact = js_max(0., 0.24 + 0.16 * change) * firm;
                let open = clamp(oq - 0.04 * load + p.contact * (period - excursion), 0.25, 0.98);
                let skew = clamp(p.skew + 0.02 * load + p.contact * (excursion + 0.004 * self.drift_value + period), 0.3, 0.9);
                // The return takes time. Scaling it in exact proportion
                // to a shorter period made a pitch accent turn into a
                // burst of energy. Preserve part of its duration in
                // seconds, mostly by letting the folds meet later.
                let span = open * (1.0 - skew);
                let pitch = clamp(f0 * self.modal_period - 1.0, -0.37, 0.45);
                let extra = span * recoil * (pitch * 0.58);
                let mut open = clamp(open + extra * 0.75, 0.25, 0.98);
                let skew = if extra == 0.0 { skew } else { clamp(1.0 - (span + extra) / open, 0.3, 0.9) };

                // In a low, creaky fall the folds can stay together
                // longer between pulses. Weak pressure and slack folds
                // favour this. Let the existing cycle perturbations vary
                // the delay, without stretching the open pulse with it.
                if p.creak > 0.0 {
                    let pressure = self.dp_sm / CM_H2O;
                    let slack = p.creak + 0.5 * (0.82 - f0 * self.modal_period) + 0.08 * (5.7 - pressure);
                    let grip = together * self.voicing_sm * smoothstep(0.15, 0.60, slack) * smoothstep(0., 0.22, p.creak);
                    let delay = 12.0 * (self.jitter - previous_jitter) + 1.4 * (self.shimmer - previous_shimmer);
                    let normal = self.cycle_period_scale;
                    self.cycle_period_scale = normal + grip * clamp(delay, 0., 0.42);
                    open *= normal / self.cycle_period_scale;
                }
                // At higher pitch an unchanged swing drives the edge
                // faster. Keep its speed nearer constant on the thinner
                // adult folds so a pitch accent needn't get loud too.
                // Do this after the shape has read the cycle variation.
                let ratio = p.f0 * self.modal_period;
                if ratio > 1. && self.short_adult > 0. {
                    let reduction = js_min(0.45, 1. - 1. / ratio);
                    self.cycle_amp *= 1. - reduction * (p.contact * (1. - p.creak)) * self.short_adult;
                }
                Stroke {
                    impact,
                    closing,
                    norm: 1.0 / (1.0 + exp(closing)),
                    open,
                    skew,
                    sharp: p.closure_sharpness,
                    contact: touch,
                }
            });
        }
    }

    /// The open quotient of the plain pulse, before a speaking stroke adjusts it.
    #[inline]
    fn open_quotient(&self) -> f64 {
        let p = self.params;
        let mut oq = clamp(p.open_quotient - 0.18 * (p.effort - 0.5), 0.25, 0.98);
        // the chink is left out: it's a gap behind folds that still meet
        oq = js_min(0.98, oq + p.open_with_abduction * js_max(0.0, self.static_sm - p.chink));
        if p.fry > 0.0 {
            oq = oq * (1.0 - p.fry) + 0.28 * p.fry;
        }
        oq
    }

    /// Let `n` samples pass with the folds at rest (the voice asleep): the cycle, vibrato, drift and
    /// their random draws and each new cycle's stroke move on as `next` would move them, so a woken
    /// voice starts in step with one that ran on. The smoothed pressure, voicing and area, settled at
    /// rest, stay where they are.
    pub fn skip(&mut self, n: usize) {
        for _ in 0..n {
            let f0 = self.modulated_f0();
            self.advance_phase(f0);
        }
    }

    /// Advance one sample. `dp` is the instantaneous transglottal pressure (p_sub − p_supra).
    /// Returns the glottal area (cm²).
    #[inline]
    pub fn next(&mut self, dp: f64) -> f64 {
        let p = self.params;
        self.dp_sm += self.dp_coef * (dp - self.dp_sm);

        let f0 = self.modulated_f0();

        // voicing gate: pressure above threshold, adduction sufficient, not forcibly closed
        let pressure_gate = smoothstep(self.threshold * 0.8, self.threshold * 1.6, self.dp_sm);
        let adduct_gate = 1.0 - smoothstep(0.08, 0.22, self.static_sm - p.chink);
        let target = pressure_gate * adduct_gate * (1.0 - self.closure_sm);
        self.voicing_sm += self.voice_coef * (target - self.voicing_sm);
        self.voicing = self.voicing_sm;

        self.advance_phase(f0);

        // pulse shape within the cycle
        let oq = self.open_quotient();
        let mut pulse = if let Some(s) = self.stroke {
            s.area(self.phase)
        } else {
            shape(self.phase, oq, p.skew, p.closure_sharpness)
        };
        if p.fry > 0.3 {
            // second, weaker pulse shortly after the first (double pulsing typical of fry)
            let ph2 = self.phase - 0.38;
            if ph2 > 0.0 {
                pulse += 0.55 * smoothstep(0.3, 0.8, p.fry) * shape(ph2, oq * 0.8, p.skew, p.closure_sharpness);
            }
        }
        let effort_scale = 0.45 + 0.75 * p.effort;
        let sc = self.sm_coef;
        self.amp_sm += sc * (p.amplitude * effort_scale - self.amp_sm);
        self.closure_sm += sc * (p.closure - self.closure_sm);
        self.static_sm += sc * (p.abduction + p.chink - self.static_sm);
        let vib = self.amp_sm * self.cycle_amp * self.voicing_sm * pulse;
        let statics = self.static_sm * (1.0 - 0.92 * self.closure_sm);
        let a = js_max(0.0, vib + statics);
        self.area = a;
        a
    }

    pub fn cycle_phase(&self) -> f64 {
        self.phase
    }

    /// How many of the smoothed values are denormal (for tests: none should be).
    pub fn denormal_states(&self) -> usize {
        [self.dp_sm, self.voicing_sm, self.amp_sm, self.closure_sm, self.static_sm, self.jitter, self.shimmer]
            .iter()
            .filter(|x| crate::airway::network::is_denormal(**x))
            .count()
    }

    /// Zero the smoothed values that have decayed to nothing (see `AirwayNetwork::flush_tiny`):
    /// with the breath off or the folds apart each of them heads for zero and would otherwise
    /// stall among the denormals. Called at control rate.
    pub fn flush_tiny(&mut self) {
        use crate::airway::network::tiny;
        tiny(&mut self.dp_sm);
        tiny(&mut self.voicing_sm);
        tiny(&mut self.amp_sm);
        tiny(&mut self.closure_sm);
        tiny(&mut self.static_sm);
        tiny(&mut self.jitter);
        tiny(&mut self.shimmer);
    }
}

/// Normalised area pulse (0..1) at cycle phase ph.
#[inline]
fn shape(ph: f64, oq: f64, skew: f64, sharp: f64) -> f64 {
    if ph >= oq {
        return 0.0;
    }
    let t = ph / oq;
    let s = clamp(skew, 0.3, 0.9);
    if t < s {
        return 0.5 - 0.5 * cos((PI * t) / s);
    }
    let u = (t - s) / (1.0 - s);
    let soft = 0.5 + 0.5 * cos(PI * u);
    let hard = cos(0.5 * PI * u);
    soft + (hard - soft) * sharp
}

impl Stroke {
    /// Shue (2010), eq. 2.4. Integrate exp(λu) sin(πu), normalised
    /// from zero to one. Both halves have zero slope at their join.
    /// This gives fractional *area*. The airway still solves for
    /// pressure and flow on every sample.
    #[inline]
    fn area(self, phase: f64) -> f64 {
        if phase >= self.open {
            return 0.0;
        }
        let x = phase / self.open;
        let (u, rate, norm) = if x < self.skew {
            // The folds part slowly at first, then open faster. Slowing
            // the return as well keeps the earlier peak from sharpening
            // the high harmonics in a short, firmly voiced vowel.
            (x / self.skew, 1.9, 1.0 / (1.0 + exp(1.9)))
        } else {
            ((1.0 - x) / (1.0 - self.skew), self.closing, self.norm)
        };
        let t = PI * u;
        let area = (1.0 + exp(rate * u) * (rate / PI * sin(t) - cos(t))) * norm;
        // u counts down to zero on the return. Leave a little more
        // area to close near the end so the folds meet at finite
        // speed. The correction vanishes at both ends of the arc.
        let area = if x > self.skew {
            let t = (1. - u) * (1. - u);
            area + self.impact * u * (1. - area) * t
        } else {
            area
        };
        if self.contact >= 1.0 {
            return area;
        }
        let base = shape(phase, self.open, self.skew, self.sharp);
        base + self.contact * (area - base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_larger_swing_changes_the_final_approach_to_contact() {
        // Start just before a wrap. With no new random displacement
        // the next stroke recovers partway from the previous one.
        let stroke = |previous: f64, gap: f64| {
            let mut g = ParametricGlottis::new(48_000.);
            g.params.contact = 0.88;
            g.params.shimmer = 0.;
            g.shimmer = previous;
            g.phase = 0.9999;
            g.voicing_sm = 1.;
            g.static_sm = g.params.chink + gap;
            g.dp_sm = 6.55 * CM_H2O;
            g.next(g.dp_sm);
            g.stroke.unwrap()
        };
        let closing = |s: Stroke, remaining: f64| s.area(s.open * (1. - (1. - s.skew) * remaining));
        let larger = stroke(-0.25, 0.);
        let smaller = stroke(0.25, 0.);
        // In the last thousandth of the return a smooth landing
        // alone would leave almost no motion on either stroke.
        assert!(closing(larger, 0.001) > 0.0003);
        assert!(closing(smaller, 0.001) < 0.00005);
        assert!(closing(stroke(-0.25, 0.13), 0.001) < 0.00005);
        for s in [larger, smaller] {
            let mut area = closing(s, 0.);
            assert_eq!(area, 0.);
            for i in 1..=256 {
                let next = closing(s, i as f64 / 256.);
                assert!(next >= area && next <= 1. + 1e-12, "{i} {area} {next}");
                area = next;
            }
        }
    }

    #[test]
    fn raising_pitch_does_not_shorten_the_return_in_proportion() {
        let return_time = |hz| {
            let mut g = ParametricGlottis::new(96_000.);
            g.params.f0 = hz;
            g.params.contact = 0.88;
            g.params.jitter = 0.;
            g.params.shimmer = 0.;
            g.params.drift = 0.;
            for _ in 0..24_000 {
                g.next(6.55 * CM_H2O);
            }
            let s = g.stroke.unwrap();
            s.open * (1. - s.skew) / g.f0_now
        };
        // With no time for the tissue to recoil, a pitch ratio of 1.5
        // cut the return time to two thirds and made accents ring out.
        let ratio = return_time(144.) / return_time(96.);
        assert!((0.74..0.90).contains(&ratio), "{ratio}");
    }

    #[test]
    fn creak_can_extend_contact_without_stretching_the_open_pulse() {
        let mut g = ParametricGlottis::new(48_000.);
        let pressure = 6.55 * CM_H2O;
        g.dp_sm = pressure;
        g.params.f0 = 118.;
        g.params.contact = 0.8;
        g.params.drift = 0.;
        g.params.vibrato_depth = 0.;
        g.params.jitter = 0.03;
        g.params.shimmer = 0.1;
        g.params.creak = 0.85;
        let mut delayed = 0;
        for _ in 0..48_000 {
            let cycle = g.cycle_index;
            g.next(pressure);
            if cycle == g.cycle_index {
                continue;
            }
            let normal = 1. + g.jitter;
            let wait = g.cycle_period_scale - normal;
            assert!((0.0..=0.421).contains(&wait));
            if wait > 0.10 {
                delayed += 1;
            }
        }
        assert!((6..60).contains(&delayed), "{delayed}");

        // At the reference pitch there is no correction to the
        // return time. Compare the very same cycle with and without
        // creak, then while holding the folds apart.
        let cycle = |creak: f64, gap: f64| {
            let mut x = g.clone();
            x.params.creak = creak;
            x.params.jitter = 0.;
            x.params.shimmer = 0.;
            x.static_sm = x.params.chink + gap;
            x.jitter = -0.08;
            x.shimmer = -0.15;
            x.phase = 1.;
            x.next(pressure);
            (x.cycle_period_scale, x.stroke.unwrap().open * x.cycle_period_scale)
        };
        let plain = cycle(0., 0.);
        let held = cycle(0.85, 0.);
        assert!(held.0 > plain.0 + 0.15);
        assert!((held.1 - plain.1).abs() < 1e-10);
        assert_eq!(cycle(0.85, 0.12).0, plain.0);
    }
}
