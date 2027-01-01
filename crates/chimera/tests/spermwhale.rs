//! Measure both time scales in the rendered audio, independently of the delay line and call keys.
use chimera::creatures::{CreatureVoice, creature_by_id};

/// Require a quiet gap before counting another pulse (or, with a longer gap, another click).
fn onsets_ms(audio: &[f32], fs: usize, gap_ms: usize) -> Vec<f64> {
    let peak = audio.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    assert!(peak > 1e-4, "{fs} Hz: silent render");
    let mut onsets = Vec::new();
    let mut next = 0;
    for (i, x) in audio.iter().enumerate() {
        if x.abs() > 0.05 * peak {
            if i >= next {
                onsets.push(i as f64 * 1000.0 / fs as f64);
            }
            next = i + gap_ms * fs / 1000;
        }
    }
    onsets
}

#[test]
fn a_longer_whale_has_a_longer_round_trip_within_one_click() {
    let def = creature_by_id("spermwhale").unwrap();
    for fs in [16000, 48000] {
        // Round trip 2 L_organ / c in ms, from the small root of
        // body length (m) = 4.833 + 1.453 IPI − 0.001 IPI².
        let [short, long] = [(10.0, 3.565), (16.0, 7.727)].map(|(length, expected)| {
            let initial = [(def.param_index("bodyLength").unwrap(), length), (def.param_index("ocean").unwrap(), 0.0)];
            let mut voice = CreatureVoice::new(def, fs as f64, &initial);
            voice.set_gate(1.0);
            let mut click = vec![0.0; fs / 25]; // 40 ms, well before the next click
            voice.render(&mut click);
            let pulses = onsets_ms(&click, fs, 1);
            assert!(pulses.len() >= 3, "{fs} Hz, {length} m: pulses at {pulses:?} ms");
            let ipi = pulses[1] - pulses[0];
            println!("{fs} Hz, {length} m: IPI {ipi:.3} ms, expected {expected:.3} ms");
            for pair in pulses[..3].windows(2) {
                assert!((pair[1] - pair[0] - expected).abs() <= 0.1 * expected, "{fs} Hz, {length} m: pulses at {pulses:?} ms");
            }
            ipi
        });
        assert!(long > short);
    }
}

#[test]
fn changing_length_cannot_skip_the_pulse_already_travelling_through_the_head() {
    let def = creature_by_id("spermwhale").unwrap();
    let length = def.param_index("bodyLength").unwrap();
    // At 16.3 m the pulse reaches the frontal sac right across a 16 kHz control boundary.
    let mut voice = CreatureVoice::new(def, 16000.0, &[(length, 16.3), (def.param_index("ocean").unwrap(), 0.0)]);
    voice.set_gate(1.0);
    let mut audio = vec![0.0; 6000];
    voice.render(&mut audio[..1]);
    voice.set_params(&[(length, 8.0)]);
    voice.render(&mut audio[1..]);
    // This click still has its 7.94 ms round trip. The next has the shorter 2.18 ms one.
    for (samples, expected) in [(&audio[..640], 7.94), (&audio[5300..], 2.18)] {
        let pulses = onsets_ms(samples, 16000, 1);
        assert!(pulses.len() >= 3 && (pulses[1] - pulses[0] - expected).abs() < 0.2, "pulses at {pulses:?} ms");
    }
}

#[test]
fn growing_between_clicks_cannot_replay_pulses_that_already_left_the_head() {
    let def = creature_by_id("spermwhale").unwrap();
    let mut sim = def.create(48000.0);
    let mut params: Vec<_> = def.params.iter().map(|p| p.default).collect();
    params[def.param_index("ocean").unwrap()] = 0.0;
    let length = def.param_index("bodyLength").unwrap();
    // Sweep between two snaps 10 ms apart. Gordon's relation gives exactly 3 and 9 ms
    // round trips at the endpoints. Measure the dry wave before the voice's DC filter.
    let mut energy = [0.0; 37];
    for (ms, e) in energy.iter_mut().enumerate() {
        params[length] = 9.183 + (17.829 - 9.183) * ms.min(10) as f64 / 10.0;
        if ms == 0 || ms == 10 {
            sim.trigger(0, 1.0);
        }
        sim.control(&params, 0.0, 0.001);
        for _ in 0..48 {
            let x = sim.sample();
            *e += x * x;
        }
    }
    // At the second snap the reflection from 9 ms is already 1 ms into its trip.
    // It returns at 18 ms, then every 9 ms, just ahead of the new click's pulses.
    for (ms, e) in energy.iter().enumerate() {
        if matches!(ms, 0 | 3 | 6 | 9 | 10 | 18 | 19 | 27 | 28 | 36) {
            assert!(*e > 0.0, "missing pulse at {ms} ms");
        } else {
            assert_eq!(*e, 0.0, "ghost pulse at {ms} ms");
        }
    }
}

#[test]
fn one_plus_one_plus_three_has_five_clicks_at_the_recorded_intervals() {
    let def = creature_by_id("spermwhale").unwrap();
    for fs in [16000, 48000] {
        let render = |block| {
            let mut voice = CreatureVoice::new(def, fs as f64, &[]);
            voice.play_call_id("1+1+3", None, 1.0);
            let mut audio = vec![0.0; fs * 3 / 2];
            for chunk in audio.chunks_mut(block) {
                voice.render(chunk);
            }
            audio
        };
        let audio = render(77);
        let first = audio.iter().zip(render(audio.len())).position(|(a, b)| a.to_bits() != b.to_bits());
        assert_eq!(first, None, "{fs} Hz: host block size changed the audio");
        let clicks = onsets_ms(&audio, fs, 40);
        assert_eq!(clicks.len(), 5, "{fs} Hz: clicks at {clicks:?} ms");
        let intervals: Vec<_> = clicks.windows(2).map(|p| p[1] - p[0]).collect();
        println!("{fs} Hz, 1+1+3: intervals {intervals:.3?} ms");
        for (got, expected) in intervals.iter().zip([381.0, 363.0, 179.0, 168.0]) {
            assert!((got - expected).abs() <= 5.0, "{fs} Hz: got {got} ms, expected {expected} ms");
        }
    }
}

#[test]
fn a_held_breath_does_not_double_the_first_snap_or_add_clicks_to_a_coda() {
    let def = creature_by_id("spermwhale").unwrap();
    let render = |gate| {
        let mut voice = CreatureVoice::new(def, 48000.0, &[(def.param_index("clickRate").unwrap(), 100.0)]);
        voice.set_gate(gate);
        voice.play_call_id("1+1+3", None, 1.0);
        let mut audio = vec![0.0; 52800]; // through the last click, before the call hands back the tempo
        voice.render(&mut audio);
        audio
    };
    assert!(render(0.0) == render(1.0));
}

#[test]
fn usual_clicks_are_regular_even_after_a_fast_tempo() {
    let def = creature_by_id("spermwhale").unwrap();
    let mut voice = CreatureVoice::new(def, 48000.0, &[(def.param_index("clickRate").unwrap(), 100.0)]);
    voice.play_call_id("usual", None, 1.0);
    let mut audio = vec![0.0; 4 * 48000];
    voice.render(&mut audio);
    let clicks = onsets_ms(&audio, 48000, 40);
    assert_eq!(clicks.len(), 6);
    assert!(clicks.windows(2).all(|p| (p[1] - p[0] - 700.0).abs() < 5.0), "{clicks:?}");
}
