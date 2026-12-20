//! Sleeping when idle: an engine with nothing to sound stops simulating, and wakes as it would have
//! sounded.
use chimera::engine::Engine;

const FS: f64 = 48000.0;

fn render(e: &mut Engine, seconds: f64) -> Vec<f32> {
    let mut out = vec![0.0f32; (seconds * FS) as usize];
    for chunk in out.chunks_mut(128) {
        e.render(chunk);
    }
    out
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
}

#[test]
fn sleeps_only_when_asked_and_idle() {
    let mut off = Engine::new(FS);
    render(&mut off, 1.0);
    assert!(!off.asleep(), "off by default: offline renders run every sample");

    let mut e = Engine::new(FS);
    e.set_sleep(true);
    render(&mut e, 0.2);
    assert!(!e.asleep(), "not before half a second of quiet");
    render(&mut e, 1.0);
    assert!(e.asleep());
    let clock = e.clock();
    assert!(render(&mut e, 0.5).iter().all(|x| *x == 0.0));
    // the clock runs on (a display following it keeps scrolling), in control steps of 64 samples
    assert!((e.clock() - clock - 0.5).abs() < 64.0 / FS + 1e-9, "the clock runs on while asleep: {} -> {}", clock, e.clock());

    // breath held keeps it awake
    e.set_gate(1.0);
    render(&mut e, 2.0);
    assert!(!e.asleep());
}

#[test]
fn a_woken_voice_sounds_as_one_that_never_slept() {
    let mut awake = Engine::new(FS);
    let mut slept = Engine::new(FS);
    slept.set_sleep(true);
    render(&mut awake, 1.5);
    render(&mut slept, 1.5);
    assert!(slept.asleep());
    awake.set_gate(1.0);
    slept.set_gate(1.0);
    let a = render(&mut awake, 1.0);
    let b = render(&mut slept, 1.0);
    assert!(!slept.asleep());
    // the same onset and level, within a few percent, window by window
    for (wa, wb) in a.chunks(4800).zip(b.chunks(4800)) {
        let (ra, rb) = (rms(wa), rms(wb));
        assert!((ra - rb).abs() <= 0.05 * ra.max(rb) + 1e-6, "{ra} vs {rb}");
    }
    assert!(rms(&b) > 1e-3, "it sounds");
    // let go: it falls asleep again once quiet
    slept.set_gate(0.0);
    render(&mut slept, 3.0);
    assert!(slept.asleep());
}

/// The waveform's period (samples), from its autocorrelation's peak between 80 and 400 Hz.
fn period(x: &[f32]) -> usize {
    let corr = |lag: usize| x.iter().zip(&x[lag..]).map(|(a, b)| (*a as f64) * (*b as f64)).sum::<f64>();
    ((FS / 400.0) as usize..(FS / 80.0) as usize).max_by(|&p, &q| corr(p).total_cmp(&corr(q))).unwrap()
}

/// Where the voice first rises above a whisper, from the start of `x`.
fn onset(x: &[f32]) -> usize {
    x.iter().position(|v| v.abs() > 1e-3).unwrap_or(usize::MAX)
}

#[test]
fn it_wakes_on_the_sample_of_the_event_not_the_next_sub_block() {
    // breath taken anywhere in a sub-block: a voice that runs on starts within its own control grid
    // (its onsets after the event spread over ~110 samples); a woken one starts inside that spread,
    // never a sub-block later (it was 127 samples late, waking only at the next sub-block)
    let onset_after = |sleep: bool, skew: usize| {
        let mut e = Engine::new(FS);
        e.set_sleep(sleep);
        render(&mut e, 1.5);
        assert_eq!(e.asleep(), sleep);
        let mut pre = vec![0.0f32; skew];
        e.render(&mut pre);
        e.set_gate(1.0);
        onset(&render(&mut e, 0.5))
    };
    let skews = [0usize, 1, 37, 64, 65, 100, 127];
    let awake: Vec<usize> = skews.iter().map(|&k| onset_after(false, k)).collect();
    let (lo, hi) = (*awake.iter().min().unwrap(), *awake.iter().max().unwrap());
    for &k in &skews {
        let slept = onset_after(true, k);
        assert!(slept + 16 >= lo && slept <= hi + 16, "skew {k}: woken onset {slept}, running on {lo}..{hi}");
    }
}

#[test]
fn a_target_set_while_asleep_is_reached_before_the_next_note() {
    use chimera::voice::human_voice::SourcePatch;
    let mut awake = Engine::new(FS);
    let mut slept = Engine::new(FS);
    slept.set_sleep(true);
    render(&mut awake, 1.5);
    render(&mut slept, 1.5);
    assert!(slept.asleep());
    // a new pitch in the pause: it wakes the engine, which stays up while the voice glides there
    for e in [&mut awake, &mut slept] {
        e.set_source(&SourcePatch::f0(330.0));
    }
    render(&mut awake, 0.05);
    render(&mut slept, 0.05);
    assert!(!slept.asleep(), "a changed target wakes it");
    render(&mut awake, 0.95);
    render(&mut slept, 0.95);
    // the note starts at the new pitch in both: the same waveform period, window by window
    for e in [&mut awake, &mut slept] {
        e.set_gate(1.0);
    }
    let (a, b) = (render(&mut awake, 0.3), render(&mut slept, 0.3));
    let crossings = |x: &[f32]| x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    let (ca, cb) = (crossings(&a[2400..]), crossings(&b[2400..]));
    assert!(ca.abs_diff(cb) <= 3, "{ca} vs {cb} upward crossings");
    // an unchanged value (a host sending the same parameters every block) doesn't keep it awake
    let mut e = Engine::new(FS);
    e.set_sleep(true);
    for _ in 0..200 {
        e.set_source(&SourcePatch::f0(110.0));
        render(&mut e, 0.01);
    }
    assert!(e.asleep());
}

#[test]
fn turning_sleep_off_resumes_at_once() {
    let mut e = Engine::new(FS);
    e.set_sleep(true);
    render(&mut e, 1.5);
    let mut pre = vec![0.0f32; 37];
    e.render(&mut pre);
    assert!(e.asleep());
    e.set_sleep(false);
    assert!(!e.asleep(), "off means awake, at once");
    // the airway runs again on the very next sample, mid sub-block. At rest it is still, so a
    // pressure put into it shows whether it runs: one that sleeps holds it until the next sub-block
    let net = &mut e.voice_mut().airway.net;
    let mid = net.p.len() / 2;
    net.p[mid] = 100.0;
    let held = net.p.clone();
    e.render(&mut [0.0f32; 1]);
    assert!(e.voice().airway.net.p != held, "the airway runs again on the next sample");
    // off stays off however long it's quiet
    render(&mut e, 1.0);
    assert!(!e.asleep());
    // on again: it starts counting the quiet from there, not from where it last slept
    e.set_sleep(true);
    render(&mut e, 0.3);
    assert!(!e.asleep(), "not before half a second of quiet");
    render(&mut e, 0.5);
    assert!(e.asleep());
}

#[test]
fn a_long_glide_keeps_it_awake_until_the_pitch_is_there() {
    use chimera::voice::human_voice::SourcePatch;
    let mut awake = Engine::new(FS);
    let mut slept = Engine::new(FS);
    slept.set_sleep(true);
    for e in [&mut awake, &mut slept] {
        e.set_source(&SourcePatch { glide: Some(0.6), ..Default::default() });
    }
    render(&mut awake, 1.5);
    render(&mut slept, 1.5);
    assert!(slept.asleep());
    for e in [&mut awake, &mut slept] {
        e.set_source(&SourcePatch::f0(330.0));
    }
    render(&mut awake, 3.0);
    render(&mut slept, 3.0);
    for e in [&mut awake, &mut slept] {
        e.set_gate(1.0);
    }
    let (a, b) = (render(&mut awake, 0.3), render(&mut slept, 0.3));
    let crossings = |x: &[f32]| x.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
    let (ca, cb) = (crossings(&a[2400..]), crossings(&b[2400..]));
    assert!(ca.abs_diff(cb) <= 3, "{ca} vs {cb} upward crossings");
}

#[test]
fn a_posture_set_while_asleep_is_in_the_next_note() {
    use chimera::phonetics::planner::vowel_table;
    let mut awake = Engine::new(FS);
    let mut slept = Engine::new(FS);
    slept.set_sleep(true);
    render(&mut awake, 1.5);
    render(&mut slept, 1.5);
    assert!(slept.asleep());
    // a host's automation in the pause: the mouth set for another vowel
    let i = vowel_table()["male"]["i"].artic;
    for e in [&mut awake, &mut slept] {
        e.set_artic(&i, None);
    }
    render(&mut awake, 1.0);
    render(&mut slept, 1.0);
    for e in [&mut awake, &mut slept] {
        e.set_gate(1.0);
    }
    let (a, b) = (render(&mut awake, 0.5), render(&mut slept, 0.5));
    // the same vowel: its level window by window, and its brightness (the slope's share)
    for (wa, wb) in a.chunks(4800).zip(b.chunks(4800)) {
        let (ra, rb) = (rms(wa), rms(wb));
        assert!((ra - rb).abs() <= 0.05 * ra.max(rb) + 1e-6, "{ra} vs {rb}");
    }
    let bright = |x: &[f32]| rms(&x.windows(2).map(|w| w[1] - w[0]).collect::<Vec<f32>>()) / rms(x);
    let (ba, bb) = (bright(&a[9600..]), bright(&b[9600..]));
    assert!((ba - bb).abs() <= 0.05 * ba, "brightness {ba} vs {bb}");
}

#[test]
fn a_bend_set_while_asleep_is_in_the_next_note() {
    let mut awake = Engine::new(FS);
    let mut slept = Engine::new(FS);
    slept.set_sleep(true);
    render(&mut awake, 1.5);
    render(&mut slept, 1.5);
    assert!(slept.asleep());
    // a pitch bend in the pause, up a fifth
    for e in [&mut awake, &mut slept] {
        e.set_bend(1.5);
    }
    render(&mut awake, 1.0);
    render(&mut slept, 1.0);
    for e in [&mut awake, &mut slept] {
        e.set_gate(1.0);
    }
    let (a, b) = (render(&mut awake, 0.5), render(&mut slept, 0.5));
    // the bent pitch (110 Hz × 1.5) in both, from the waveform's period
    let (pa, pb) = (period(&a[9600..]), period(&b[9600..]));
    assert!((FS / pa as f64 - 165.0).abs() < 5.0 && pa.abs_diff(pb) <= 2, "periods {pa} vs {pb} samples");
}

/// Commands at fixed samples (breath, a posture, breath let go; breath again 2.5 s after that, let
/// go), rendered in chunks of `chunk`. Also returns whether the engine was asleep just before each
/// breath and at the end.
fn session(sleep: bool, chunk: usize) -> (Vec<f32>, Vec<bool>) {
    use chimera::phonetics::planner::vowel_table;
    let mut e = Engine::new(FS);
    e.set_sleep(sleep);
    let i = vowel_table()["male"]["i"].artic;
    let n = (10.0 * FS) as usize;
    let mut out = vec![0.0f32; n];
    let at = [(72_001usize, 0), (96_037, 1), (120_000, 2), (240_011, 0), (264_005, 2)];
    let mut asleep = Vec::new();
    let mut pos = 0;
    while pos < n {
        let mut end = (pos + chunk).min(n);
        if let Some(&(t, _)) = at.iter().find(|(t, _)| *t > pos && *t < end) {
            end = t;
        }
        for &(t, what) in &at {
            if t == pos {
                match what {
                    0 => {
                        asleep.push(e.asleep());
                        e.set_gate(1.0)
                    }
                    1 => e.set_artic(&i, None),
                    _ => e.set_gate(0.0),
                }
            }
        }
        e.render(&mut out[pos..end]);
        pos = end;
    }
    asleep.push(e.asleep());
    (out, asleep)
}

#[test]
fn asleep_or_not_the_output_does_not_depend_on_the_block_size() {
    // two sleeps, each woken by breath: before the first and after the first release (a release
    // tail, 0.8 s of settling and 0.5 s of quiet fit in the 2.5 s pause), and a third at the end
    let (a, asleep) = session(true, 128);
    assert_eq!(asleep, [true, true, true], "asleep before each breath and at the end");
    for chunk in [1usize, 37, 100, 1000] {
        let (b, asleep) = session(true, chunk);
        assert_eq!(asleep, [true, true, true], "chunks of {chunk}");
        assert!(a == b, "chunks of {chunk} differ from chunks of 128");
    }
}

#[test]
fn sleep_cuts_nothing_off_a_release_tail() {
    // breath from the start, let go at 1 s: with and without sleep the same, bit for bit, until it
    // falls asleep, and silent after, where the one that runs on is under −100 dBFS
    let tail = |sleep: bool| {
        let mut e = Engine::new(FS);
        e.set_sleep(sleep);
        e.set_gate(1.0);
        let mut out = render(&mut e, 1.0);
        e.set_gate(0.0);
        out.extend(render(&mut e, 3.0));
        (out, e.asleep())
    };
    let ((on, asleep), (off, _)) = (tail(true), tail(false));
    assert!(asleep);
    let parted = on.iter().zip(&off).position(|(a, b)| a != b).unwrap_or(on.len());
    assert!(parted > FS as usize + (0.5 * FS) as usize, "the outputs part at {parted}, within half a second of the release");
    assert!(on[parted..].iter().all(|x| *x == 0.0));
    assert!(off[parted..].iter().all(|x| x.abs() < 1e-5), "the tail it cut was audible");
}

#[test]
fn an_empty_render_changes_nothing() {
    // a beat started and stopped on one sample while asleep, a host's empty block between: it
    // stays asleep, and the next note is the one it sings without the empty block
    let note_after = |empty: bool| {
        let mut e = Engine::new(FS);
        e.set_sleep(true);
        render(&mut e, 1.5);
        let mut pre = vec![0.0f32; 37];
        e.render(&mut pre);
        assert!(e.asleep());
        e.set_beat_playing(true);
        if empty {
            e.render(&mut []);
        }
        e.set_beat_playing(false);
        let mut out = render(&mut e, 0.2);
        let asleep = e.asleep();
        e.set_gate(1.0);
        out.extend(render(&mut e, 0.5));
        (out, asleep)
    };
    let ((a, asleep), (b, _)) = (note_after(true), note_after(false));
    assert!(asleep, "an empty block doesn't wake it");
    assert!(a == b, "the next note changed");
}

#[test]
fn breath_set_through_the_voice_wakes_it() {
    // `voice_mut().set_gate` (a caller driving the voice itself) sounds as the engine's own setter
    let mut awake = Engine::new(FS);
    let mut slept = Engine::new(FS);
    slept.set_sleep(true);
    render(&mut awake, 1.5);
    render(&mut slept, 1.5);
    assert!(slept.asleep());
    awake.voice_mut().set_gate(1.0);
    slept.voice_mut().set_gate(1.0);
    let (a, b) = (render(&mut awake, 0.5), render(&mut slept, 0.5));
    assert!(!slept.asleep());
    assert!(rms(&b) > 1e-3, "it sounds");
    for (wa, wb) in a.chunks(4800).zip(b.chunks(4800)) {
        let (ra, rb) = (rms(wa), rms(wb));
        assert!((ra - rb).abs() <= 0.05 * ra.max(rb) + 1e-6, "{ra} vs {rb}");
    }
    // and let go through it, it sleeps again
    slept.voice_mut().set_gate(0.0);
    render(&mut slept, 3.0);
    assert!(slept.asleep());
}
