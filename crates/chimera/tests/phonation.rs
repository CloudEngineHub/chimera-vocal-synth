//! A scored change in vocal-fold contact must leave manual control and later notes alone.
use chimera::anatomy::human::BODY_FEMALE;
use chimera::control::score::{ControlKey, Gesture, Targets};
use chimera::voice::human_voice::{HumanVoice, SourcePatch};

fn voice() -> HumanVoice {
    let mut v = HumanVoice::new(48000.0, BODY_FEMALE, 2);
    v.set_source(&SourcePatch::f0(185.0));
    v
}

fn gestures() -> [Gesture; 2] {
    let tg = Targets::default().with(ControlKey::BREATH, 1.0);
    [
        Gesture::new(0.02, 0.24, 0.02, 0.04, 1.0, tg.with(ControlKey::CONTACT, 1.0)),
        Gesture::new(0.18, 0.24, 0.09, 0.04, 1.0, Targets::default().with(ControlKey::CREAK, 0.8)),
    ]
}

#[test]
fn short_adult_folds_take_a_shorter_stroke_on_a_high_accent() {
    use chimera::physics::CM_H2O;
    // Fix the effort, pressure and pitch. In speech the upper note
    // used to have the same excursion for a much faster return.
    let swing = |hz, contact| {
        let mut g = voice().glottis;
        g.params.f0 = hz;
        g.params.contact = contact;
        g.params.chink = 0.;
        g.params.jitter = 0.;
        g.params.shimmer = 0.;
        g.params.drift = 0.;
        for _ in 0..9_600 {
            g.next(6.55 * CM_H2O);
        }
        (0..2_400).map(|_| g.next(6.55 * CM_H2O)).fold(0.0, f64::max)
    };
    let ratio = swing(264., 0.8) / swing(176., 0.8);
    assert!((0.68..0.81).contains(&ratio), "high / low stroke = {ratio}");
    let manual = swing(264., 0.) / swing(176., 0.);
    assert!((manual - 1.).abs() < 0.01, "manual control = {manual}");
}

#[test]
fn firm_contact_shortens_the_open_phase_without_widening_the_gap_at_equal_breathiness() {
    let mut scored = voice();
    let mut reference = voice();
    // At the upper limit the score can't increase breathiness. This
    // isolates any additional leak due to the contact control alone.
    let airy = SourcePatch { breathiness: Some(1.0), ..Default::default() };
    scored.set_source(&airy);
    reference.set_source(&airy);
    scored.schedule(&gestures()[..1]);
    scored.render(&mut [0.0; 4800]);
    reference.render(&mut [0.0; 4800]);
    let (firm, relaxed) = (scored.glottis.params, reference.glottis.params);
    assert_eq!((firm.contact, firm.creak), (1.0, 0.0));
    assert!(firm.open_quotient < relaxed.open_quotient);
    assert!(firm.skew * firm.open_quotient < relaxed.skew * relaxed.open_quotient);
    assert!(firm.chink <= relaxed.chink);
}

#[test]
fn edits_during_a_creaky_phrase_survive_the_release_and_cancellation() {
    for cancel in [true, false] {
        let mut v = voice();
        let mut reference = voice();
        let edit = SourcePatch {
            breathiness: Some(0.28),
            roughness: Some(0.17),
            tension: Some(0.63),
            fry: Some(0.13),
            ..Default::default()
        };
        v.schedule(&gestures());
        v.render(&mut [0.0; 9600]);
        v.set_source(&edit);
        reference.set_source(&edit);
        assert_eq!(v.source, reference.source);
        assert_eq!(v.glottis.params.contact, 1.0);
        assert!(v.glottis.params.jitter > reference.glottis.params.jitter);
        if cancel {
            v.cancel_score();
            v.render(&mut [0.0; 128]);
        } else {
            v.render(&mut [0.0; 6400]);
        }
        let (g, old) = (v.glottis.params, reference.glottis.params);
        assert_eq!((g.contact, g.creak), (0.0, 0.0));
        assert_eq!(g.jitter, old.jitter);
        assert_eq!(g.shimmer, old.shimmer);
        assert_eq!(g.skew, old.skew);
        assert_eq!(g.fry, old.fry);
        assert_eq!(g.chink, old.chink);
        assert_eq!(g.open_quotient, old.open_quotient);
        assert_eq!(g.amplitude, old.amplitude);
        assert_eq!(g.abduction, old.abduction);
    }
}

#[test]
fn phonation_is_audible_and_independent_of_render_block_size() {
    let run = |amount, chunk| {
        let mut v = voice();
        let mut gs = gestures();
        gs[0].targets.set(ControlKey::CONTACT, amount);
        v.schedule(&gs);
        let mut y = vec![0.0; 16000];
        for b in y.chunks_mut(chunk) {
            v.render(b);
        }
        assert!(y.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        y
    };
    let a = run(1.0, 127);
    assert_eq!(a, run(1.0, 512));
    let b = run(0.0, 127);
    assert!(a.iter().zip(b).any(|(&x, y)| (x - y).abs() > 0.01));
}

#[test]
fn a_control_tick_cannot_cut_a_speaking_pulse_in_half() {
    use chimera::sources::glottis::ParametricGlottis;
    let mut g = ParametricGlottis::new(96_000.);
    g.params.f0 = 120.;
    g.params.contact = 1.;
    g.params.open_quotient = 0.61;
    for _ in 0..9600 {
        g.next(7000.);
    }
    while g.cycle_phase() > 0.44 {
        g.next(7000.);
    }
    while g.cycle_phase() < 0.43 {
        g.next(7000.);
    }
    assert!(g.voicing > 0.98);
    let mut reference = g.clone();
    g.params.open_quotient = 0.42;
    g.params.closure_sharpness = 0.75;
    assert_eq!(g.next(7000.), reference.next(7000.));
    let mut changed = false;
    for _ in 0..1200 {
        if (g.next(7000.) - reference.next(7000.)).abs() > 0.01 {
            changed = true;
        }
    }
    assert!(changed);
}

#[test]
fn the_return_of_a_speaking_stroke_changes_with_the_pressure_across_the_folds() {
    use chimera::physics::CM_H2O;
    use chimera::sources::glottis::ParametricGlottis;
    // On either side of a voiced obstruction the driver can change
    // substantially while the gesture and the nominal note stay put.
    // Measure in fractions of a period, independent of the pitch shift.
    let open = |contact, pressure| {
        let mut g = ParametricGlottis::new(96_000.);
        g.params.contact = contact;
        g.params.chink = 0.;
        g.params.jitter = 0.;
        g.params.shimmer = 0.;
        let mut end: f64 = 0.;
        for i in 0..19200 {
            let a = g.next(pressure * CM_H2O);
            if i > 9600 && a > 1e-8 {
                end = end.max(g.cycle_phase());
            }
        }
        end
    };
    let (soft, firm) = (open(0.75, 5.0), open(0.75, 7.6));
    assert!((0.015..0.06).contains(&(soft - firm)), "{soft} vs {firm}");
    assert_eq!(open(0.0, 5.0), open(0.0, 7.6));
}

#[test]
fn a_larger_speaking_stroke_closes_more_steeply_than_a_smaller_one() {
    use chimera::physics::CM_H2O;
    use chimera::sources::glottis::ParametricGlottis;
    let mut g = ParametricGlottis::new(48_000.);
    g.params.contact = 0.85;
    g.params.chink = 0.;
    g.params.f0 = 120.;
    g.params.jitter = 0.;
    g.params.drift = 0.;
    g.params.shimmer = 0.032;
    // Hold pressure, period and posture steady. Compare the fraction
    // of peak area left midway through the return, not absolute area.
    let mut peak = 0.0_f64;
    let mut last = 0.;
    let mut larger = Vec::new();
    let mut smaller = Vec::new();
    for i in 0..48_000 {
        let before = g.cycle_phase();
        let area = g.next(6.55 * CM_H2O);
        peak = if g.cycle_phase() < before { area } else { peak.max(area) };
        if before < 0.48 && g.cycle_phase() >= 0.48 {
            if i > 9600 {
                if peak > 1.015 * last {
                    larger.push(area / peak);
                } else if peak < 0.985 * last {
                    smaller.push(area / peak);
                }
            }
            last = peak;
        }
    }
    let mean = |samples: &[f64]| {
        assert!(samples.len() > 5);
        samples.iter().sum::<f64>() / samples.len() as f64
    };
    let difference = mean(&larger) - mean(&smaller);
    assert!((0.02..0.12).contains(&difference), "{difference}");
}
