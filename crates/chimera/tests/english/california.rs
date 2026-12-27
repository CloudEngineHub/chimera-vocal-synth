//! These checks use the same dictionary as the UI. Read the words before comparing
//! gestures: the transcript and the audio must agree even across a shared release.
use super::{g2p, ipa};
use chimera::anatomy::human::{ArticKey, BodyMix};
use chimera::control::score::ControlKey;
use chimera::engine::default_f0;
use chimera::phonetics::Plan;
use chimera::phonetics::california::read;
use chimera::phonetics::planner::{PlanOptions, expand};
use chimera::voice::human_voice::{HumanVoice, SourcePatch, oversample_for};

fn speech(text: &str) -> Plan {
    read(g2p(), text, &PlanOptions::default()).1
}

#[test]
fn dictionary_and_word_boundaries_survive_assimilation() {
    for text in [
        "Wait, did you just say you got a new job?",
        "I can meet you at the station in about ten minutes.",
        "I thought you were coming over after work.",
        "Get to it. We've got to go. Right to the end.",
        "The answer to 42 isn't a one-size-fits-all solution.",
        "I put the blue bag in the back of the van.",
        "Do you want to go for a walk?",
        "I'm trying to remember. Well, I was trying to.",
        "I left it for you. Is that your answer?",
        "What did you do? Did you?",
        "I, a... an? 42! Don't. ---",
        "  .. !? ",
    ] {
        let plain = g2p().to_phrases(text);
        let (spoken, plan) = read(g2p(), text, &Default::default());
        assert_eq!(spoken.len(), plain.len(), "{text}");
        let mut count = 0;
        for (ca, original) in spoken.iter().zip(&plain) {
            assert_eq!(ca.words, original.words);
            assert_eq!(ca.segments.iter().filter(|s| s.word_end == Some(true)).count(), ca.words.len(), "{text}");
            assert_eq!(ca.segments.last().and_then(|s| s.word_end), Some(true));
            for s in &ca.segments {
                count += expand(&s.ipa).map_or(1, <[_]>::len);
            }
        }
        assert_eq!(plan.segments.len(), count, "{text}");
        assert!(plan.segments.iter().all(|s| s.kind != "?" && s.t0 < s.t1), "{text}");
        assert!(plan.segments.windows(2).all(|w| w[0].t1 <= w[1].t0), "{text}");
        for (a, b) in g2p().to_phrases(text).iter().zip(&plain) {
            assert_eq!(a.segments, b.segments, "changing style must leave the dictionary alone");
        }
    }
    let (spoken, _) = read(g2p(), "Did you go? I can meet you there.", &Default::default());
    assert!(ipa(&spoken[0].segments).contains("dʒu̟"));
    assert!(ipa(&spoken[1].segments).contains("tʃu̟"));
}

#[test]
fn local_initials_are_spoken_but_still_highlight_as_one_word() {
    for (word, phones) in [
        ("LA", "ɛ̞ɫeɪ"),
        ("L.A.", "ɛ̞ɫeɪ"),
        ("SF", "ɛ̞sɛ̞f"),
        ("LAX", "ɛ̞ɫeɪɛ̞ks"),
        ("SFO", "ɛ̞sɛ̞fo̟ʊ"),
        ("UCLA", "ju̟siɛ̞ɫeɪ"),
        ("USC", "ju̟ɛ̞si"),
        ("PCH", "pisieɪtʃ"),
        ("SoCal", "so̟ʊkæ̠ɫ"),
        ("NorCal", "noɹkæ̠ɫ"),
        ("LA’s", "ɛ̞ɫeɪz"),
    ] {
        let (p, _) = read(g2p(), word, &Default::default());
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].words.len(), 1);
        assert_eq!(ipa(&p[0].segments), phones, "{word}");
        assert_eq!(p[0].segments.iter().filter(|s| s.word_end == Some(true)).count(), 1);
    }
    let (p, _) = read(g2p(), "We're in L.A. for the weekend. Then S.F. See you there?", &Default::default());
    assert_eq!(p.len(), 3);
    assert_eq!(p[0].words, ["we're", "in", "la", "for", "the", "weekend"]);
    assert_eq!(p[1].words, ["then", "sf"]);
    for (a, b) in [("La Jolla", "la jolla"), ("San José", "San Jose")] {
        assert_eq!(speech(a).segments, speech(b).segments);
    }
    assert_ne!(speech("LA").segments, speech("La").segments);
    assert_ne!(speech("LAX").segments, speech("lax").segments);
    assert_eq!(g2p().to_phrases("LA")[0].segments, g2p().to_phrases("la")[0].segments);
}

#[test]
fn local_places_keep_word_boundaries_and_personal_names() {
    for (text, expected) in [
        ("Pasadena", "pæ̠sədinə"),
        ("PASADENA’S", "pæ̠sədinəz"),
        ("Merced", "mɚsɛ̞d"),
        ("Ojai", "o̟ʊhaɪ"),
        ("La Brea", "lɑ̹bɹeɪə"),
        ("Cahuenga", "kəwɛ̞ŋgə"),
        ("La Cienega", "lɑ̹siɛ̞nəgə"),
        ("Sepulveda", "sɛ̞pʊɫvəɾə"),
        ("San Pedro", "sæ̝npidɹo̟ʊ"),
        ("Pedro", "peɪdɹo̟ʊ"),
        ("Los Feliz", "lo̟ʊsfiləs"),
        ("Feliz", "fɛ̞lɪz"),
        ("Marin County", "məɹɪ̞nkaʊni"),
    ] {
        let (phrases, _) = read(g2p(), text, &Default::default());
        let s = &phrases[0].segments;
        assert_eq!(ipa(s), expected, "{text}");
        assert_eq!(s.iter().filter(|s| s.word_end == Some(true)).count(), text.split_whitespace().count(), "{text}");
    }
    let (p, _) = read(g2p(), "I met Marin in Marin.", &Default::default());
    assert!(ipa(&p[0].segments).contains("mɛɹɪnɪnməɹɪ̞n"));
    assert_eq!(ipa(&g2p().to_phrases("San Pedro")[0].segments), "sænpeɪdɹoʊ");
}

#[test]
fn yeah_relaxes_toward_the_centre_without_backing_like_yak() {
    let (phrases, plan) = read(g2p(), "Yeah. Yak. Oh yeah?", &Default::default());
    let phones: Vec<_> = phrases.iter().map(|p| ipa(&p.segments)).collect();
    assert_eq!(phones, ["jæ̝", "jæ̠k", "o̟ʊjæ̝"]);
    let tongue: Vec<_> = plan
        .gestures
        .iter()
        .filter(|g| g.label_str() == "æ̝")
        .map(|g| g.targets.get(ArticKey::TbX).unwrap())
        .collect();
    // A front onset and a more central release for each “yeah”.
    assert_eq!(tongue.len(), 4);
    assert!(tongue[0] > tongue[1] && tongue[2] > tongue[3], "{tongue:?}");
    assert_eq!(ipa(&g2p().to_phrases("Yeah.")[0].segments), "jæ");
}

#[test]
fn car_rounds_before_the_curl_but_stays_more_open_than_core() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let opening = |text, vowel| {
            let (_, p) = read(g2p(), text, &PlanOptions { body, ..Default::default() });
            let gesture = p.gestures.iter().find(|g| g.label_str() == vowel).unwrap();
            gesture.targets.get(ArticKey::LipAp).unwrap()
        };
        let car = opening("Car.", "ɑ");
        assert_eq!(car, opening("Cot.", "ɑ̹"));
        assert_eq!(car, opening("Hard.", "ɑ"));
        assert!(car > opening("Core.", "o") + 0.5);
        let sorry = opening("Sorry.", "ɑ");
        assert!(sorry > car + 0.3);
        assert_eq!(sorry, opening("Far away.", "ɑ"));
    }
}

#[test]
fn the_tongue_moves_forward_as_the_lips_round_in_coat() {
    for body in [BodyMix::FEMALE, BodyMix::MALE, BodyMix::CHILD] {
        for text in ["Coat.", "Home.", "Cold."] {
            let (plan, mut v) = say_at(text, body, 1.);
            let vowel = plan.segments.windows(2).find(|s| s[1].ipa == "u").unwrap();
            let mut pose = |fraction: f64| {
                let time = vowel[0].t0 + fraction * (vowel[1].t1 - vowel[0].t0);
                while v.clock < time {
                    v.render(&mut [0.; 32]);
                }
                v.artic.x
            };
            let start = pose(0.20);
            let mid = pose(0.50);
            let end = pose(0.80);
            if text == "Cold." {
                assert!(mid.tb_x < 2.1, "{body:?} moved forward before L");
            } else {
                assert!(end.tb_x > start.tb_x && end.tb_y > start.tb_y, "{text} {body:?}");
                assert!(start.lip_ap - mid.lip_ap > mid.lip_ap - end.lip_ap, "{text} {body:?} rounded late");
            }
        }
    }
}

#[test]
fn rounded_glides_and_nasal_raising_are_local_to_the_word() {
    let (phrases, plan) =
        read(g2p(), "Back. Bag. Hand. Van. Two. Blue. Pool. Go. Cold. Go left. Cot. Caught.", &Default::default());
    let phones: Vec<_> = phrases.iter().map(|p| ipa(&p.segments)).collect();
    assert_eq!(phones, ["bæ̠k", "bæ̠g", "hæ̝nd", "væ̝n", "tʉ̟", "blu̟", "puɫ", "go̟ʊ", "koʊɫd", "go̟ʊlɛ̞ft", "kɑ̹t", "kɑ̹t"]);
    // A fronted nucleus moves back without creating another syllable.
    let glide: Vec<_> = plan.gestures.iter().filter(|g| g.label_str() == "ʉ̟").collect();
    assert_eq!(glide.len(), 2);
    assert!(glide[0].targets.get(ArticKey::TbX).unwrap() > glide[1].targets.get(ArticKey::TbX).unwrap());
    assert!((glide[0].t1 + glide[0].ramp_out - glide[1].t0).abs() < 1e-8);
    let original = g2p().to_phrases("Back. Van. Two. Go.");
    assert_eq!(original.iter().map(|p| ipa(&p.segments)).collect::<Vec<_>>(), ["bæk", "væn", "tu", "goʊ"]);
}

#[test]
fn a_stop_is_not_a_tap_and_an_offglide_is_not_a_new_word() {
    let read_text = |text| read(g2p(), text, &Default::default()).0;
    assert!(ipa(&read_text("Little bottle of water.")[0].segments).matches('ɾ').count() >= 3);
    assert!(ipa(&read_text("Sheet to the wall.")[0].segments).contains("itə"));
    for text in ["We could go to the beach.", "I try to do that.", "I knew how to fix it."] {
        let p = read_text(text);
        assert!(p[0].segments.windows(3).any(|s| {
            s[0].word_end == Some(true) && s[1].ipa == "ɾ" && s[2].ipa == "ə" && s[2].word_end == Some(true)
        }), "{text}");
    }
    for text in ["Go too far.", "Go two blocks.", "I want you to.", "It's up to you.", "To the beach."] {
        assert!(!ipa(&read_text(text)[0].segments).contains("ɾə"), "{text}");
    }
    let closure_count = |t| speech(t).gestures.iter().filter(|g| g.targets.has(ControlKey::CLOSURE)).count();
    assert_eq!(closure_count("I go home."), 0);
    assert!(closure_count("Way over.") > 0);
    assert!(closure_count("Put that back.") > 0);
}

#[test]
fn trying_to_shares_a_contact_and_keeps_the_nasal_missing_in_try_to() {
    let phones = |text| ipa(&read(g2p(), text, &Default::default()).0[0].segments);
    assert!(phones("Trying to think.").contains("aɪndə"));
    assert!(phones("Try to think.").contains("aɪɾə"));
    for text in ["I'm trying.", "I'm trying to.", "Trying not to laugh.", "I was trying too hard."] {
        assert!(phones(text).contains("aɪɪŋ"), "{text}");
    }
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [("Trying to think.", 1.), ("Trying to tell.", 1.7), ("Trying to decide.", 1.7)] {
            let (p, mut v) = say_at(text, body, rate);
            let link = p.segments.windows(3).find(|s| s[0].ipa == "n" && s[1].ipa == "d" && s[2].ipa == "ə").unwrap();
            let (mut nasal, mut open) = (0, 0);
            while v.clock < link[2].t1 {
                v.render(&mut [0.; 48]);
                if v.clock < link[0].t0 || v.glottis.voicing < 0.7 {
                    continue;
                }
                if v.clock < link[2].t0 {
                    nasal += usize::from(v.artic.x.velum > 0.1 && oral_gap(&v) < 0.005);
                } else {
                    open += usize::from(v.artic.x.velum <= 0.1 && oral_gap(&v) > 0.012);
                }
            }
            assert!(nasal >= 8 && open >= 10, "{text} {body:?} at {rate}×, N {nasal} ms, schwa {open} ms");
        }
    }
}

#[test]
fn a_question_rises_a_wh_question_falls_and_a_comma_leaves_room() {
    let edge = |text: &str| {
        let plan = speech(text);
        let last = plan.segments.iter().find(|s| s.ipa == "u").unwrap();
        plan.gestures.iter().rev().find_map(|g| if g.t0 <= last.t1 { g.targets.get(ControlKey::F0) } else { None }).unwrap()
    };
    let base = default_f0(PlanOptions::default().body);
    let question = edge("Can we still go?");
    let comma = edge("Can we still go, or is it late?");
    assert!(question > comma && comma > base);
    assert!(edge("We could still go.") < base);
    assert!(edge("Where should we go? Do you know?") < base);
    let pause = |text| read(g2p(), text, &Default::default()).0[0].pause;
    assert!(pause("Hi, there.") < pause("Hi. There."));
    assert!(speech("We're going home.").gestures.iter().any(|g| g.targets.has(ControlKey::CREAK)));
    assert!(!speech("Are we going home?").gestures.iter().any(|g| g.targets.has(ControlKey::CREAK)));
}

#[test]
fn the_voice_peaks_on_how_and_stays_in_register_through_the_last_vowel() {
    for female in [0., 1.] {
        for text in ["How's it going?", "How was your day?", "How are you?"] {
            let (p, mut v) = say(text, female);
            let how = p.segments.iter().find(|s| s.ipa == "ʊ").unwrap().t1;
            let mut peak = (0., 0.);
            let mut tail = Vec::new();
            while v.clock < p.end {
                v.render(&mut [0.; 48]);
                if v.glottis.voicing > 0.7 {
                    let pitch = v.glottis.f0_now;
                    if pitch > peak.1 {
                        peak = (v.clock, pitch);
                    }
                    if v.clock > p.end - 0.12 {
                        tail.push(pitch);
                    }
                }
            }
            // The crest used to land on “was”, then the voice would
            // drop more than an octave by the end of “day”.
            assert!(peak.0 <= how + 0.030, "{text} {peak:?} after {how}");
            assert!(tail.len() > 40, "{text} {} ms voiced", tail.len());
            tail.sort_unstable_by(f64::total_cmp);
            let late = tail[tail.len() / 2];
            assert!((0.53..0.80).contains(&(late / peak.1)), "{text} {peak:?} to {late}");
        }
    }
}

#[test]
fn a_hedge_before_a_direct_question_finishes_low() {
    let plan = speech("I thought you were coming over after work. Do you still want to go?");
    let endings: Vec<_> = plan
        .gestures
        .iter()
        .filter(|g| g.label_str() == "pitch" && g.t1 > g.t0)
        .filter_map(|g| g.targets.get(ControlKey::F0))
        .collect();
    let base = default_f0(PlanOptions::default().body);
    assert_eq!(endings.len(), 2);
    assert!(endings[0] < base && endings[1] > base, "{endings:?}");
}

#[test]
fn short_and_fast_phrases_keep_their_clock_and_their_pitch() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.), BodyMix::new(0.4, 0.25)] {
        let line = "I? Oh! Go, go. Wait. I put it there. We could grab a bottle of water.";
        let query = |rate, f0| read(g2p(), line, &PlanOptions { body, rate, f0, t0: 2.0, ..Default::default() }).1;
        let normal = query(None, None);
        // Absent control targets are NaN. Compare the complete wire plans.
        let invalid = query(Some(f64::NAN), Some(-1.0));
        assert!(serde_json::to_vec(&normal).unwrap() == serde_json::to_vec(&invalid).unwrap());
        let base = default_f0(body);
        for rate in [0.55, 1., 1.9, 2.5] {
            let p = query(Some(rate), Some(base));
            assert_eq!(p.segments.len(), normal.segments.len());
            assert!(p.segments[0].t0 >= 2.0 && p.end >= p.segments.last().unwrap().t1);
            assert!((p.end - normal.end) * (1. - rate) >= 0.0);
            for g in p.gestures {
                assert!(g.t0.is_finite() && g.t1.is_finite() && g.t1 >= g.t0, "{rate} {g:?}");
                assert!(g.ramp_in >= 0. && g.ramp_out >= 0.);
                if let Some(hz) = g.targets.get(ControlKey::F0) {
                    assert!((0.5 * base..1.9 * base).contains(&hz));
                }
            }
        }
    }
}

#[test]
fn the_score_speaks_on_a_headset_and_in_a_workstation() {
    for (fs, body) in [
        (16000., BodyMix::new(1., 0.)),
        (44100., BodyMix::new(0., 1.)),
        (48000., BodyMix::new(0., 0.)),
        (96000., BodyMix::new(0.7, 0.24)),
    ] {
        let (_, plan) = read(g2p(), "Go back, would you?", &PlanOptions { body, rate: Some(1.3), ..Default::default() });
        let mut v = HumanVoice::new(fs, body.body(), oversample_for(fs));
        v.set_source(&SourcePatch::f0(default_f0(body)));
        v.schedule(&plan.gestures);
        let mut samples = vec![0.; ((plan.end + 0.3) * fs) as usize];
        for block in samples.chunks_mut(127) {
            v.render(block);
        }
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.), "{fs}");
        assert!(samples.iter().filter(|s| s.abs() > 0.005).count() > samples.len() / 15, "{fs}");
    }
}

#[test]
fn the_tongue_does_not_bounce_off_the_ridge_on_a_headset() {
    let body = BodyMix::new(1., 0.);
    let opts = PlanOptions { body, t0: 0.05, rate: Some(1.7), ..Default::default() };
    let (_, p) = read(g2p(), "Only a little.", &opts);
    let n = p.segments.iter().find(|s| s.ipa == "n").unwrap();
    for fs in [8000., 16000., 22050., 24000., 32000., 48000.] {
        let mut v = HumanVoice::new(fs, body.body(), oversample_for(fs));
        v.set_source(&SourcePatch::f0(default_f0(body)));
        v.schedule(&p.gestures);
        let mut seen = 0;
        while v.clock < n.t1 {
            v.render(&mut [0.; 64]);
            if v.clock >= n.t0 + 0.012 {
                // Once the tongue seals for /n/ it should stay up as
                // the sides part for /l/. The old tip jumped 16 mm at
                // every control step, even though the audio was finite.
                let y = v.artic.x.tt_y;
                assert!((9.2..9.8).contains(&y), "{fs} Hz, tip height {y} at {}", v.clock);
                seen += 1;
            }
        }
        assert!(seen >= 2);
    }
}

#[test]
fn the_velum_opens_for_nasals_without_colouring_whole_vowels() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (p, mut v) = say_at("I remember that morning.", body, 1.);
        let (mut vowel, mut open) = (0, 0);
        for s in &p.segments {
            let (mut total, mut down) = (0, 0);
            while v.clock < s.t1 {
                v.render(&mut [0.; 48]);
                if v.clock >= s.t0 {
                    total += 1;
                    down += i32::from(v.artic.x.velum > 0.);
                }
            }
            if s.kind == "vowel" {
                vowel += total;
                open += down;
            } else if s.kind == "nasal" {
                assert!(10 * down > 9 * total, "{} port open {down}/{total} ms", s.ipa);
            }
        }
        assert!(4 * open < vowel, "port open for {open}/{vowel} ms of vowels");
    }
}

#[test]
fn the_d_in_monday_gets_a_voiced_oral_closure_even_in_a_short_syllable() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [1., 1.35] {
            let (plan, mut v) = say_at("We'll see you Monday morning.", body, rate);
            let d = plan.segments.iter().find(|s| s.ipa == "d").unwrap();
            let (mut closed, mut open, mut voiced) = (0, 0, 0);
            while v.clock < d.t1 {
                v.render(&mut [0.; 48]);
                if v.clock >= d.t0 {
                    voiced += i32::from(v.glottis.voicing > 0.8);
                    if v.artic.x.velum > 0. {
                        open += 1;
                    } else if v.airway.or_min.iter().any(|&a| a < 0.015) {
                        closed += 1;
                    }
                }
            }
            assert!(closed >= 4 && open > closed, "rate {rate}, nasal {open} ms, oral {closed} ms");
            assert!(voiced * 5 >= (closed + open) * 4, "rate {rate}, voiced {voiced} ms");
        }
    }
}

#[test]
fn the_tip_closes_and_air_flows_out_on_the_n_in_morning() {
    for female in [0., 1.] {
        let (p, mut v) = say("I remember that morning.", female);
        let n = p.segments.iter().find(|s| s.ipa == "n").unwrap();
        let (mut closed, mut total, mut flow) = (0, 0, 0.);
        while v.clock < n.t1 {
            v.render(&mut [0.; 16]);
            if v.clock >= n.t0 {
                total += 1;
                closed += i32::from(v.airway.or_min.iter().any(|&a| a < 0.035));
                flow += v.airway.net.radiated_flow(v.airway.rad_nose);
            }
        }
        let mean = flow / f64::from(total);
        assert!(closed * 4 > total * 3, "contact for {closed}/{total} blocks");
        assert!(mean > 40., "mean nasal flow {mean} cm³/s");
    }
}

#[test]
fn the_breath_carries_through_the_last_nasals() {
    for female in [0., 1.] {
        let (p, mut v) = say("I remember that morning.", female);
        let end = p.segments.iter().rposition(|s| s.ipa == "m").unwrap();
        let mut heard = 0;
        for s in &p.segments[end..] {
            if s.kind != "nasal" {
                continue;
            }
            let mut gate = 0.;
            let mut blocks = 0;
            while v.clock < s.t1 - 0.012 {
                v.render(&mut [0.; 48]);
                if v.clock >= s.t0 + 0.012 {
                    gate += v.gate;
                    blocks += 1;
                }
            }
            // Full breath on the /m/, still enough for an audible /ŋ/
            // as the speaker lets the sentence go.
            let drive = gate / f64::from(blocks);
            assert!(drive > if s.ipa == "ŋ" { 0.82 } else { 0.95 }, "{} {female} {drive}", s.ipa);
            heard += 1;
        }
        assert_eq!(heard, 3);
    }
}

#[test]
fn closing_the_lips_in_time_does_not_add_a_vowel_before_m() {
    for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD] {
        for text in ["Take your time.", "Some ice cream?", "What time are we meeting?"] {
            let (plan, mut v) = say_at(text, body, 1.);
            let m = plan.segments.windows(2).find(|s| matches!(s[0].ipa.as_str(), "i" | "ɪ") && s[1].ipa == "m").unwrap();
            let join = m[1].t0;
            let mut top = 0.0_f64;
            while v.clock < join + 0.010 {
                v.render(&mut [0.; 32]);
                if v.clock > join - 0.038 {
                    top = top.max(v.artic.x.tb_y);
                }
            }
            assert!(v.artic.x.lip_ap <= 0., "{text} lips still apart");
            assert!(v.artic.x.tb_y > top - 0.30, "{text} {body:?} tongue dropped from {top:.2} to {:.2}", v.artic.x.tb_y);
        }
    }
}

#[test]
fn a_bilabial_nasal_keeps_the_route_to_the_nose_open() {
    // After dark L the low velum and the high, retracted tongue of "morning"
    // met behind the nasal port. Flow went to zero and the M sounded like W.
    for body in [BodyMix::new(1., 0.), BodyMix::new(0., 0.)] {
        let f0 = if body.female > 0. { 205. } else { 112. };
        let (_, p) = read(
            g2p(),
            "We've been waiting for you all morning.",
            &PlanOptions { body, t0: 0.05, f0: Some(f0), ..Default::default() },
        );
        let m = p.segments.iter().find(|s| s.ipa == "m").unwrap();
        let mut v = HumanVoice::new(48_000., body.body(), 2);
        v.set_source(&SourcePatch::f0(f0));
        v.schedule(&p.gestures);
        let mut sealed = 0;
        let mut flow = 0.;
        let mut least = 1.0_f64;
        let mut block = [0.; 64];
        while v.clock < m.t1 - 0.005 {
            v.render(&mut block);
            if v.clock > m.t0 + 0.015 && v.artic.x.lip_ap < 0.0 {
                sealed += 1;
                flow += v.airway.net.u[v.airway.velum_port].abs();
                for &area in &v.airway.ph_areas {
                    least = least.min(area);
                }
            }
        }
        assert!(sealed >= 12, "the lips must meet");
        assert!(least > 0.05, "the pharynx pinched shut at {least} cm²");
        assert!(flow / (sealed as f64) > 10., "the murmur needs airflow");
    }
}

#[test]
fn a_linking_r_leaves_a_vowel_after_the_f() {
    // A 40 ms schwa was completely inside the voiceless release. "For a"
    // had no voiced nucleus before [ɹ] and sounded like "through a".
    for text in ["Go for a walk.", "This is for us."] {
        let p = speech(text);
        let syllable = p.segments.windows(3).find(|x| x[0].ipa == "f" && x[2].ipa == "ɹ").unwrap();
        let nucleus = &syllable[1];
        assert!(nucleus.t1 - nucleus.t0 > 0.065, "{text}");
        assert_eq!(nucleus.ipa, "o");
    }
    // The transcript keeps the unstressed vowel. Its physical target is [ɝ].
    let (phrases, plan) = read(g2p(), "It's for you.", &PlanOptions::default());
    assert!(ipa(&phrases[0].segments).contains("fɚ"));
    assert!(plan.segments.iter().any(|s| s.ipa == "ɝ"));
}

#[test]
fn stop_clusters_release_without_the_compressed_air_click() {
    // A premature /k/ behind the lips in "grab" pumped cells of the
    // palate to 60 cm H₂O. A /g/ sliding back from /i/ towards /ɑ/
    // compressed the whole pharynx to 50. The breath was only 7.2.
    for female in [0.0, 1.0] {
        let body = BodyMix::new(female, 0.);
        for (text, left, right, stop_index) in [
            ("We could grab coffee on the way home.", "b", "k", 1),
            ("We got coffee at the little place by the water.", "i", "g", 1),
            ("We saw the moon come up over the hills.", "n", "k", 1),
            // Moving the tongue or lips while sealed in /tw/ and /bl/ also
            // trapped air at 40 and 26 cm H₂O, respectively.
            ("It was fine.", "t", "w", 0),
            ("I put the blue bag in the back of the van.", "b", "l", 0),
            // Increasing resistance alone traps air as adjacent cells
            // close together in "and green" or reopen in "ticket".
            ("The plant grew large and green in the window.", "n", "g", 1),
            ("I found a single ticket online.", "k", "ɪ", 0),
        ] {
            let f0 = default_f0(body);
            let (_, p) = read(g2p(), text, &PlanOptions { body, t0: 0.05, f0: Some(f0), ..Default::default() });
            let pair = p.segments.windows(2).find(|s| s[0].ipa == left && s[1].ipa == right).unwrap();
            let stop = &pair[stop_index];
            let phone = &stop.ipa;
            let mut v = HumanVoice::new(48000., body.body(), 2);
            v.set_source(&SourcePatch::f0(f0));
            v.schedule(&p.gestures);
            let mut high = 0.0_f64;
            let mut closed = 0;
            let mut sound = vec![0.; ((stop.t1 + 0.14) * 48000.) as usize];
            for (n, block) in sound.chunks_mut(32).enumerate() {
                v.render(block);
                let t = n as f64 * 32. / 48000.;
                if t < stop.t0 - 0.010 || t > stop.t1 {
                    continue;
                }
                let a = &v.airway;
                let nodes = a.pharynx.first_node()..=a.oral.last_node();
                for &value in &a.net.p[nodes] {
                    high = high.max(value.abs());
                }
                if t > stop.t0 && a.net.amin()[a.oral.first_node()..=a.oral.last_node()].iter().any(|&x| x < a.net.closed_area) {
                    closed += 1;
                }
            }
            let high = high / chimera::physics::CM_H2O;
            let z = (stop.t1 * 48000.) as usize;
            let power = |s: &[f32]| s.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / s.len() as f64;
            let peak = sound[z - 480..z + 480].windows(24).map(power).fold(0.0, f64::max);
            let vowel = sound[z + 1200..].as_chunks::<960>().0.iter().map(|s| power(s)).fold(0.0, f64::max);
            println!(
                "{text} {female}: pressure {high:.1} cm H₂O, {closed} closed blocks, burst {:.1} dB",
                10. * (peak / vowel).log10()
            );
            assert!(closed >= 8, "{text} lost its {phone} closure");
            assert!(high < 3. * v.source.pressure, "{text} {high} cm H₂O");
            if phone == "k" {
                assert!(peak < 0.75 * vowel, "{text} {peak} vs {vowel}");
            }
        }
    }
}

#[test]
fn a_k_after_a_pause_bursts_only_on_release() {
    // The final trickle of air used to stop in a single sample,
    // producing a brighter tick than the release 85 ms later.
    let tick = |s: &[f32]| {
        // Energy of the second difference in overlapping 3 ms windows.
        s.windows(146)
            .step_by(24)
            .map(|w| w.windows(3).map(|u| ((u[0] - 2. * u[1] + u[2]) as f64).powi(2)).sum::<f64>() / 144.)
            .fold(0., f64::max)
    };
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let f0 = default_f0(body);
        let (_, p) = read(g2p(), "Oh, come on.", &PlanOptions { body, t0: 0.05, f0: Some(f0), ..Default::default() });
        let k = p.segments.iter().find(|s| s.ipa == "k").unwrap();
        let (a, z) = ((k.t0 * 48000.) as usize, (k.t1 * 48000.) as usize);
        let mut v = HumanVoice::new(48000., body.body(), 2);
        v.set_source(&SourcePatch::f0(f0));
        v.schedule(&p.gestures);
        let mut sound = vec![0.; z + 960];
        v.render(&mut sound);
        let prep = tick(&sound[a - 2880..a + 384]);
        let release = tick(&sound[z - 960..]);
        assert!(prep < 0.10 * release && release > 1e-6, "{f0} Hz, approach {prep:e}, release {release:e}");
    }
}

#[test]
fn the_tongue_approach_in_coming_back_is_quiet_before_the_breath_starts() {
    // The approach was audible about 80 ms before the burst. Check
    // full-band power over 3 ms, including the lower thump of air
    // displaced by the tongue before there is any lung pressure.
    let loudest = |s: &[f32]| {
        s.windows(144)
            .step_by(24)
            .map(|w| w.iter().map(|&v| (v as f64).powi(2)).sum::<f64>())
            .fold(0., f64::max)
    };
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["Coming back.", "Clear."] {
            let (p, mut v) = say_at(text, body, 1.);
            let k = &p.segments[0];
            assert_eq!(k.ipa, "k");
            let (a, z) = ((k.t0 * 48000.) as usize, (k.t1 * 48000.) as usize);
            let mut sound = vec![0.; z + 960];
            v.render(&mut sound);
            let prep = loudest(&sound[a - 2880..a + 384]);
            let burst = loudest(&sound[z - 960..]);
            assert!(prep < 0.01 * burst, "{text} {body:?} approach {prep:e}, burst {burst:e}");
        }
    }
}

#[test]
fn a_leading_k_or_d_closes_before_the_first_phone() {
    // With a late closure the tongue whistles briefly through the
    // remaining gap in "can you", especially on a fast pickup.
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, ipa, rate, t0) in [
            ("Can you meet me?", "k", 1., 0.05),
            ("Could we?", "k", 1.7, 0.),
            ("Key.", "k", 0.74, 0.),
            ("Do you still want to go?", "d", 1., 0.05),
            ("Did we?", "d", 1.7, 0.),
            ("Drew.", "d", 0.74, 0.),
        ] {
            let f0 = default_f0(body);
            let options = PlanOptions { body, rate: Some(rate), f0: Some(f0), t0, ..Default::default() };
            let (_, p) = read(g2p(), text, &options);
            let stop = &p.segments[0];
            assert_eq!(stop.ipa, ipa);
            let mut v = HumanVoice::new(48_000., body.body(), 2);
            v.set_source(&SourcePatch::f0(f0));
            v.schedule(&p.gestures);
            while v.clock < stop.t0 + 0.012 {
                v.render(&mut [0.; 32]);
                if v.clock >= stop.t0 - 0.010 {
                    assert!(oral_gap(&v) < v.airway.net.closed_area, "{text} leaks at {} s", v.clock);
                    if ipa == "k" {
                        assert!(v.glottis.voicing < 0.1, "{text} has early voicing");
                    }
                }
            }
        }
    }
}

#[test]
fn ice_and_easy_start_on_the_vowel() {
    let question = speech("Ice?");
    let onset = question.gestures.iter().find(|g| g.targets.has(ControlKey::CREAK)).unwrap();
    assert!(onset.t1 + onset.ramp_out < question.segments[0].t0 + 0.025);
    assert!(!speech("I know?").gestures.iter().any(|g| g.targets.has(ControlKey::CREAK)));
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["Ice.", "Easy.", "I know.", "Oakland."] {
            let (p, mut v) = say_at(text, body, 1.);
            let start = (p.segments[0].t0 * 48_000.).round() as usize;
            let mut sound = vec![0.; start + 35 * 48];
            v.render(&mut sound);
            let peak = |x: &[f32]| x.iter().map(|y| y.abs()).fold(0., f32::max);
            // A loud pulse during the approach sounded like an extra
            // consonant. Keep the pickup quiet and the first vowel audible.
            let approach = peak(&sound[..start - 22 * 48]);
            let vowel = peak(&sound[start - 5 * 48..]);
            assert!(vowel > 0.035 && approach < 0.08 * vowel, "{text} {body:?} {approach} → {vowel}");
        }
    }
}

#[test]
fn and_i_starts_on_a_short_vowel_before_the_n() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (p, mut v) = say_at("And I said no.", body, 1.);
        let [a, n, d, ..] = &p.segments[..] else { panic!() };
        assert_eq!((&*n.ipa, &*d.ipa), ("n", "d"));
        // The old breath started voicing a second, almost vowel-length
        // stretch before "and". Keep the N itself voiced and audible.
        let (mut early, mut open, mut nasal) = (0, 0, 0);
        while v.clock < n.t1 {
            v.render(&mut [0.; 48]);
            if v.glottis.voicing > 0.55 {
                if v.clock < a.t0 - 0.018 {
                    early += 1;
                } else if v.clock >= a.t0 && v.clock < n.t0 && oral_gap(&v) > 0.14 {
                    open += 1;
                } else if v.clock >= n.t0 && v.airway.net.radiated_flow(v.airway.rad_nose) > 10. {
                    nasal += 1;
                }
            }
        }
        assert_eq!(early, 0, "{body:?} early voicing");
        assert!(open > 20 && nasal > 15, "{body:?} vowel {open} ms, N {nasal} ms");
        assert!(a.t1 - a.t0 < 0.055);
    }
    let middle = speech("One and two.");
    assert!(middle.segments.windows(2).any(|p| p[0].ipa == "ə" && p[1].ipa == "n"));
}

#[test]
fn breath_waits_for_the_first_stop() {
    // "Take" was heard as "we take". About 25 ms of vibration and a
    // thump from the moving tongue escaped before the first closure.
    for female in [0., 1.] {
        let body = BodyMix::new(female, 0.);
        let f0 = default_f0(body);
        for text in ["Take it.", "Can I?", "Put it down.", "Check."] {
            for rate in [1., 1.75] {
                let (_, p) = read(g2p(), text, &PlanOptions { body, rate: Some(rate), f0: Some(f0), ..Default::default() });
                let stop = &p.segments[0];
                let mut v = HumanVoice::new(48000., body.body(), 2);
                v.set_source(&SourcePatch::f0(f0));
                v.schedule(&p.gestures);
                let mut voiced = 0;
                let mut y = vec![0.; ((stop.t1 + 0.14) * 48000.) as usize];
                for block in y.chunks_mut(32) {
                    v.render(block);
                    if v.clock <= stop.t0 + 0.005 && v.glottis.voicing > 0.2 {
                        voiced += 1;
                    }
                }
                assert!(voiced <= 3, "{text} voiced {voiced} blocks before closure at {rate}×");
                let energy =
                    |s: &[f32]| s.as_chunks::<240>().0.iter().map(|v| v.iter().map(|x| x * x).sum::<f32>()).fold(0., f32::max);
                let a = (stop.t0 * 48000.) as usize;
                let z = (stop.t1 * 48000.) as usize;
                let (before, after) = (energy(&y[..a]), energy(&y[z..]));
                assert!(after > 0.001 && before < 0.04 * after, "{text} {rate}× {female}: {before}/{after}");
            }
        }
    }
}

#[test]
fn a_can_of_soup_gets_a_full_vowel_but_i_can_see_gets_a_short_voiced_one() {
    assert_eq!(words("I bought a can of soup.")[3], "kæ̝n");
    assert_eq!(words("The can is empty.")[1], "kæ̝n");
    assert_eq!(words("Yes I can.")[2], "kæ̝n");
    assert_eq!(words("Can I go?")[0], "kæ̝n");
    assert_eq!(words("I can see it.")[1], "kən");
    for text in ["I can see it.", "I could see it."] {
        for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
            for rate in [0.74, 1., 1.7] {
                let (p, mut v) = say_at(text, body, rate);
                let vowel = p.segments.iter().find(|p| p.ipa == "ə").unwrap();
                if rate == 1. {
                    assert!(vowel.t1 - vowel.t0 <= 0.065);
                }
                let mut voiced = 0;
                while v.clock < vowel.t1 {
                    v.render(&mut [0.; 48]);
                    if v.clock >= vowel.t0 && v.glottis.voicing > 0.50 && v.airway.or_min.iter().all(|&a| a > 0.16) {
                        voiced += 1;
                    }
                }
                assert!(voiced >= 8, "{text} {body:?} at {rate}x, {voiced} ms voiced");
            }
        }
    }
}

#[test]
fn could_always_keeps_a_brief_tongue_contact_after_the_schwa() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [1., 1.35] {
            let (p, mut v) = say_at("We could always walk.", body, rate);
            let tap = p.segments.iter().find(|s| s.ipa == "ɾ").unwrap();
            let mut touch = 0;
            while v.clock < tap.t1 + 0.015 {
                v.render(&mut [0.; 48]);
                if v.clock >= tap.t0 - 0.010 && v.airway.or_min.iter().any(|&a| a < 0.05) {
                    touch += 1;
                }
            }
            assert!((3..=23).contains(&touch), "{body:?} at {rate}x, {touch} ms contact");
        }
    }
}

#[test]
fn the_tap_separates_two_weak_vowels() {
    // "My jacket in your car" collapsed into "my jack on your car".
    // Look for actual release and voicing before the tongue closes for /n/.
    for female in [0., 1.] {
        let body = BodyMix::new(female, 0.);
        let f0 = default_f0(body);
        let (_, p) = read(
            g2p(),
            "I think I dropped my jacket in your car.",
            &PlanOptions { body, t0: 0.05, f0: Some(f0), ..Default::default() },
        );
        let tap = p.segments.windows(3).find(|w| w[1].ipa == "ɾ" && w[2].ipa == "ɪ").unwrap();
        let mut v = HumanVoice::new(48000., body.body(), 2);
        v.set_source(&SourcePatch::f0(f0));
        v.schedule(&p.gestures);
        let mut voiced = [0, 0];
        let mut touch = 0;
        while v.clock < tap[2].t1 {
            v.render(&mut [0.; 32]);
            let t = v.clock;
            if t < tap[0].t0 {
                continue;
            }
            let a = &v.airway;
            let area = a.net.amin()[a.oral.first_node()..=a.oral.last_node()].iter().copied().fold(2., f64::min);
            if t >= tap[1].t0 && t <= tap[1].t1 + 0.010 && area < 0.04 {
                touch += 1;
            }
            if v.glottis.voicing > 0.60 && area > 0.10 {
                if t < tap[1].t0 {
                    voiced[0] += 1;
                }
                if t >= tap[2].t0 {
                    voiced[1] += 1;
                }
            }
        }
        assert!(touch >= 4 && voiced[0] >= 45 && voiced[1] >= 25, "{female} touch {touch}, voiced {voiced:?}");
    }
    let (ps, _) = read(g2p(), "Pick it up. Take the first right after the bridge. We could always walk.", &Default::default());
    assert!(ipa(&ps[0].segments).contains("ɪɾʌ̟"));
    assert!(ipa(&ps[1].segments).contains("aɪtæ̠"));
    assert!(ipa(&ps[2].segments).contains("kəɾ"));
}

#[test]
fn one_target_for_a_weak_r_two_for_a_glide() {
    let (ps, p) = read(g2p(), "Water over the road. I hear her asking for a ride.", &Default::default());
    assert!(ipa(&ps[0].segments).contains("ɚo̟ʊ"));
    assert_eq!(p.segments.iter().filter(|s| s.ipa == "o̟").count(), 2);
    for (a, b) in p.segments.iter().zip(p.segments.iter().skip(1)) {
        if a.ipa == "o̟" {
            assert_eq!(b.ipa, "u");
        }
    }
    assert!(p.gestures.iter().all(|g| g.t0 <= g.t1 && g.ramp_in >= 0. && g.ramp_out >= 0.));
}

#[test]
fn the_tongue_releases_between_two_closures() {
    // In /dɪdʒ/ and /kɪtʃ/ there used to be no vowel, or only 11 ms.
    // Listen also for a syllable after the tap in "read it" and "Rita".
    for female in [0., 1.] {
        for (text, left, right, min_voiced) in [
            ("Did you get it?", "d", "dʒ", 32),
            ("She found the red book on the kitchen table.", "k", "tʃ", 32),
            ("The sausage was cold.", "s", "dʒ", 32),
            ("Rita put a little butter on the pancakes.", "ɾ", "p", 45),
            ("Read it one more time.", "ɾ", "t", 45),
            ("I should go.", "ʃ", "d", 40),
        ] {
            let (p, mut v) = say(text, female);
            let span = p.segments.windows(3).find(|s| s[0].ipa == left && s[2].ipa == right).unwrap();
            let vowel = &span[1];
            let stop = &span[2];
            let (mut voiced, mut shut) = (0, 0);
            while v.clock < stop.t1 {
                v.render(&mut [0.; 32]);
                if v.clock < vowel.t0 {
                    continue;
                }
                let a = &v.airway;
                let gap = a.net.amin()[a.oral.first_node()..=a.oral.last_node()].iter().copied().fold(2.0, f64::min);
                if v.clock < vowel.t1 && gap > 0.105 && v.glottis.voicing > 0.35 {
                    voiced += 1;
                }
                if v.clock >= stop.t0 && gap < a.net.closed_area {
                    shut += 1;
                }
            }
            let min_shut = if text == "Did you get it?" { 15 } else { 6 };
            assert!(
                voiced >= min_voiced && shut >= min_shut,
                "{text} body {female} has {voiced} voiced and {shut} sealed blocks"
            );
        }
    }
}

#[test]
fn the_v_in_of_the_has_airflow() {
    // Closing the tongue before the lip made "of the" sound like "at the".
    for female in [0., 1.] {
        let body = BodyMix::new(female, 0.);
        let f0 = default_f0(body);
        let (_, p) =
            read(g2p(), "She took a picture of the sunset.", &PlanOptions { body, f0: Some(f0), t0: 0.05, ..Default::default() });
        let seq = p.segments.windows(2).find(|s| s[0].ipa == "v" && s[1].ipa == "ð").unwrap();
        let mut v = HumanVoice::new(48000., body.body(), 2);
        v.set_source(&SourcePatch::f0(f0));
        v.schedule(&p.gestures);
        let mut vib = 0;
        let mut touch = 0;
        while v.clock < seq[1].t1 {
            v.render(&mut [0.; 32]);
            if v.clock < seq[0].t0 {
                continue;
            }
            let a = &v.airway;
            let gap = a.net.amin()[a.oral.first_node()..=a.oral.last_node()].iter().copied().fold(2.0, f64::min);
            if v.clock < seq[0].t1 && gap > 0.01 && v.glottis.voicing > 0.55 && v.artic.x.labiodental > 0.65 {
                vib += 1;
            }
            if v.clock >= seq[1].t0 && gap < 0.085 {
                touch += 1;
            }
        }
        assert!(vib >= 29 && touch >= 9, "body {female} has {vib} voiced V and {touch} narrow TH blocks");
    }
}

#[test]
fn fricatives_flow_into_the_dental_in_love_the_and_was_that() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, consonant) in [
            ("I love the way you look at me.", "v"),
            ("I live there.", "v"),
            ("How was the drive?", "z"),
            ("Is that your car?", "z"),
            ("I miss the beach.", "s"),
        ] {
            let (plan, mut v) = say_at(text, body, 1.);
            let th = &plan.segments.windows(2).find(|s| s[0].ipa == consonant && s[1].ipa == "ð").unwrap()[1];
            let (mut total, mut count) = (0., 0);
            while v.clock < th.t1 {
                v.render(&mut [0.; 48]);
                if v.clock >= th.t0 {
                    let a = &v.airway;
                    let mouth = a.oral.first_node()..=a.oral.last_node();
                    assert!(a.net.amin()[mouth].iter().all(|&x| x > a.net.closed_area), "{body:?} {text} sealed");
                    total += v.glottis.voicing;
                    count += 1;
                }
            }
            let voiced = total / f64::from(count);
            assert_eq!(voiced > 0.45, consonant != "s", "{body:?} {text} mean voicing {voiced:.2}");
        }
    }
}

#[test]
fn fast_z_before_the_still_reaches_a_narrow_groove() {
    for female in [0., 1.] {
        let (plan, mut v) = say_at("How was the drive?", BodyMix::new(female, 0.), 1.68);
        let z = plan.segments.iter().find(|s| s.ipa == "z").unwrap();
        let mut gap = 1.0_f64;
        while v.clock < z.t1 {
            v.render(&mut [0.; 24]);
            if v.clock >= z.t0 {
                let a = &v.airway;
                for &x in &a.net.amin()[a.oral.first_node()..=a.oral.last_node()] {
                    gap = gap.min(x);
                }
            }
        }
        assert!((0.005..0.08).contains(&gap), "body {female} /z/ gap {gap} cm²");
    }
}

#[test]
fn the_l_in_california_is_darker_than_the_onset_in_live() {
    let p = speech("I live in California.");
    let back: Vec<_> = p.gestures.iter().filter(|g| g.label_str() == "l").filter_map(|g| g.targets.get(ArticKey::TbX)).collect();
    assert_eq!(back.len(), 2);
    assert!(back[1] + 0.15 < back[0], "{back:?}");
    let cal = p.segments.windows(3).find(|s| s[0].stress == Some(2) && s[1].ipa == "l").unwrap();
    assert_eq!(cal[2].stress, Some(0));
    let span = cal[1].t1 - cal[0].t0;
    assert!((0.115..0.175).contains(&span), "{span}");
}

#[test]
fn a_stop_before_a_light_l_leaves_room_for_the_lateral() {
    for text in ["A little place.", "The sky is clear."] {
        let (ps, _) = read(g2p(), text, &Default::default());
        let pl = ps[0].segments.windows(2).find(|s| matches!(s[0].ipa.as_str(), "k" | "p") && s[1].ipa == "l").unwrap();
        assert_eq!(pl[0].aspirated, Some(true));
        assert!(pl[1].dur.unwrap() - pl[0].vot.unwrap() > 0.030);
    }
    let (ps, _) = read(g2p(), "Split.", &Default::default());
    let stop = ps[0].segments.iter().find(|p| p.ipa == "p").unwrap();
    assert_ne!(stop.aspirated, Some(true));
}

#[test]
fn leave_a_voiced_channel_for_the_w_in_watch_and_white() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["Now, watch me.", "White.", "Go watch.", "She has a new watch."] {
            let (plan, mut voice) = say_at(text, body, 1.);
            let w = plan.segments.iter().find(|s| s.ipa == "w").unwrap();
            let mut gap = 1f64;
            let mut voicing = 1f64;
            while voice.clock < w.t1 {
                voice.render(&mut [0.; 48]);
                if voice.clock > (w.t0 + w.t1) * 0.5 {
                    gap = voice.airway.or_min.iter().copied().fold(gap, f64::min);
                    voicing = voicing.min(voice.glottis.voicing);
                }
            }
            let area = gap / voice.airway.body.scale.powi(2);
            assert!(area > 0.035 && voicing > 0.85, "{text} {body:?} {area} {voicing}");
        }
    }
}

#[test]
fn way_opens_before_the_lips_unround() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["Way.", "A big wave."] {
            let (plan, mut voice) = say_at(text, body, 1.);
            let w = plan.segments.iter().find(|s| s.ipa == "w").unwrap();
            while voice.clock < w.t1 + 0.020 {
                voice.render(&mut [0.; 48]);
            }
            let (opening, rounding) = (voice.artic.x.lip_ap, voice.artic.x.lip_prot);
            while voice.clock < w.t1 + 0.060 {
                voice.render(&mut [0.; 48]);
            }
            // Use this body's opening into /e/. A child's is smaller.
            let fraction = opening / voice.artic.x.lip_ap;
            assert!(fraction > 0.70 && rounding > 1., "{text} {body:?} {fraction} {rounding}");
        }
    }
}

#[test]
fn a_call_for_attention_peaks_before_the_pause() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["Wait, what?", "Look, it's right over there."] {
            let (plan, mut voice) = say_at(text, body, 1.);
            let stop = plan.segments.iter().find(|s| s.kind == "stop").unwrap();
            let mut peak = 0f64;
            let mut when = 0.;
            let mut end = 0.;
            while voice.clock < stop.t0 {
                voice.render(&mut [0.; 48]);
                if voice.glottis.voicing > 0.8 {
                    end = voice.glottis.f0_now;
                    if end > peak {
                        peak = end;
                        when = voice.clock;
                    }
                }
            }
            assert!(stop.t0 - when > 0.040 && peak > 1.15 * end, "{text} {body:?} {peak} at {when}, {end} at {}", stop.t0);
            if stop.ipa == "t" {
                let mut high = 0f64;
                let mut pressure = 0.;
                while voice.clock < stop.t1 {
                    voice.render(&mut [0.; 48]);
                    let a = &voice.airway;
                    pressure = a.net.p[a.trachea.last_node()];
                    high = high.max(pressure);
                }
                let ratio = pressure / high;
                assert!((0.60..0.85).contains(&ratio), "{text} {body:?} pressure at release {ratio}");
            }
        }
    }
}

#[test]
fn comma_groups_keep_a_shared_register_until_the_next_sentence() {
    let (phrases, p) = read(g2p(), "Okay, I know, I know, I know. I know, I know.", &Default::default());
    assert_eq!(phrases.len(), 6);
    assert!(phrases[0].pause < phrases[1].pause);
    let mut peaks = vec![0f64; phrases.len()];
    let mut i = 0;
    let mut until = 0.;
    // Only the last point extends to the end of each group. Take
    // the height at the boundary, which should step down across commas.
    for g in &p.gestures {
        if g.label_str() == "pitch" && g.t1 > g.t0 {
            assert!(g.t1 > until);
            until = g.t1;
            peaks[i] = g.targets.get(ControlKey::F0).unwrap();
            i += 1;
        }
    }
    assert_eq!(i, phrases.len());
    assert!(peaks[1] > peaks[2] && peaks[4] > peaks[1], "{peaks:?}");
    let ending = |text| speech(text).gestures.iter().rev().find_map(|g| g.targets.get(ControlKey::F0)).unwrap();
    assert!(ending("Should we sit, or should we go?") < ending("Should we go?"));
}

#[test]
fn a_light_i_dont_know_shares_one_nasal_without_losing_the_negative() {
    let words = |s| {
        let p = read(g2p(), s, &Default::default()).0.remove(0);
        p.segments.split_inclusive(|s| s.word_end == Some(true)).map(ipa).collect::<Vec<_>>()
    };
    let light = words("I don't know.");
    assert_eq!(light.len(), 3);
    assert_eq!(light[1], "dʊ̟");
    assert_eq!(light[2], "no̟ʊ");
    assert_eq!(words("I don’t know what you mean.")[1..=2], light[1..=2]);
    assert_ne!(words("I do know.")[1], light[1]);
    for (text, i) in [("I don't.", 1), ("I don't think so.", 1), ("I really don't know.", 2), ("We don't know.", 1)] {
        assert!(words(text)[i].contains('n'), "lost the full negative in {text}");
    }
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [1., 1.8] {
            let (plan, mut v) = say_at("I don't know.", body, rate);
            let d = plan.segments.iter().find(|s| s.ipa == "d").unwrap();
            let n = plan.segments.iter().find(|s| s.ipa == "n").unwrap();
            let (mut closed, mut vowel) = (0, 0);
            while v.clock < n.t0 {
                v.render(&mut [0.; 48]);
                if v.clock >= d.t0 - 0.016 && v.clock < d.t1 + 0.012 && oral_gap(&v) < 0.012 {
                    closed += 1;
                }
                if v.clock > d.t1 && v.glottis.voicing > 0.5 && oral_gap(&v) > 0.08 {
                    vowel += 1;
                }
            }
            assert!(closed >= 8, "{body:?} {rate}× only {closed} ms D closure");
            assert!(vowel >= 16, "{body:?} {rate}× only {vowel} ms of voiced vowel");
        }
    }
}

#[test]
fn the_t_in_tea_seals_in_front_of_the_sh_in_she() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let place = |word| {
            let (p, mut v) = say_at(word, body, 1.);
            let first = &p.segments[0];
            while v.clock < (first.t0 + first.t1) * 0.5 {
                v.render(&mut [0.; 48]);
            }
            let f = v.airway.frame.as_ref().unwrap();
            let roof = f.grid.iter().filter(|g| g.s > f.pharynx_length && g.s < f.teeth_s);
            // With several sections closed, use the centre of the seal.
            let narrowest = roof.clone().map(|g| g.area).fold(f64::INFINITY, f64::min);
            let neck = roof.filter(|g| g.area < narrowest + 0.02);
            neck.clone().map(|g| f.teeth_s - g.s).sum::<f64>() / neck.count() as f64
        };
        let (t, sh) = (place("Tea."), place("She."));
        assert!(t < sh, "{body:?} T {t} cm behind teeth, SH {sh}");
    }
}

#[test]
fn the_t_in_take_releases_before_the_vowel_and_keeps_its_seal_at_speed() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [1., 1.7] {
            for text in ["Take your time.", "Tickets, please.", "On time.", "My team.", "Come to work."] {
                let (p, mut voice) = say_at(text, body, rate);
                let t = p.segments.iter().find(|s| s.ipa == "t").unwrap();
                let mut sealed = 0;
                let mut release = t.t0;
                while voice.clock < t.t1 + 0.012 {
                    voice.render(&mut [0.; 24]);
                    if voice.clock < t.t0 {
                        continue;
                    }
                    let a = &voice.airway;
                    let tip = a.oral.node(a.oral.n * 45 / 100)..a.oral.last_node();
                    if a.net.amin()[tip].iter().any(|&x| x < a.net.closed_area) {
                        sealed += 1;
                        release = voice.clock;
                    }
                }
                assert!(sealed >= 12, "{text} {body:?} {rate}× only {} ms of closure", sealed as f64 / 2.);
                if rate == 1. {
                    let lead = 1000. * (t.t1 - release);
                    assert!((5.0..16.).contains(&lead), "{text} {body:?} released {lead} ms ahead of the vowel");
                }
            }
        }
    }
}

#[test]
fn the_tip_opens_gradually_into_the_air_jet_in_take() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["Take your time.", "Two tacos.", "My team."] {
            let (p, mut v) = say_at(text, body, 1.);
            let t = p.segments.iter().find(|s| s.ipa == "t").unwrap();
            let scale = body.body().scale;
            let mut jet = 0;
            while v.clock < t.t1 + 0.020 {
                v.render(&mut [0.; 24]);
                if v.clock < t.t1 - 0.020 {
                    continue;
                }
                // The seal used to open so quickly that the jet struck
                // the teeth only briefly. It must also clear the vowel.
                let gap = oral_gap(&v) / (scale * scale);
                if (0.008..0.40).contains(&gap) && v.airway.net.noise_sources().get(2).is_some_and(|s| s.level > 15.) {
                    jet += 1;
                }
            }
            assert!(jet >= 14, "{text} {body:?} only {} ms of frication", jet as f64 / 2.);
            assert!(oral_gap(&v) > 0.40 * scale * scale, "{text} {body:?} tip still up");
        }
    }
}

#[test]
fn the_tip_seals_in_my_dad_and_releases_ahead_of_the_vowel() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["My dad is here.", "How did you do that?", "We drove down to San Diego."] {
            for rate in [1., 1.7] {
                let (plan, mut v) = say_at(text, body, rate);
                let d = &plan.segments.windows(2).find(|p| p[0].ipa == "d" && p[1].kind == "vowel").unwrap()[0];
                let mut contact = 0;
                let mut release = d.t0;
                while v.clock < d.t1 {
                    v.render(&mut [0.; 24]);
                    if v.clock < d.t0 {
                        continue;
                    }
                    // Exclude the lip constriction left over from V.
                    let a = &v.airway;
                    let tip = a.oral.node(a.oral.n * 45 / 100)..a.oral.last_node();
                    let gap = a.net.amin()[tip].iter().copied().fold(2., f64::min);
                    if gap < 0.005 * a.body.scale * a.body.scale {
                        contact += 1;
                    }
                    if gap < a.net.closed_area {
                        release = v.clock;
                    }
                }
                assert!(contact >= 12, "{text} {body:?} {rate}× only {} ms of contact", contact as f64 / 2.);
                if rate == 1. {
                    let lead = 1000. * (d.t1 - release);
                    assert!((3.0..12.).contains(&lead), "{text} {body:?} released {lead} ms ahead of the vowel");
                }
            }
        }
    }
}

#[test]
fn reductions_keep_stress_and_word_ends() {
    let words = |s| read(g2p(), s, &Default::default()).0.remove(0);
    let adj = words("That's perfect.");
    let verb = words("To perfect it.");
    let stress = |p: &chimera::phonetics::english::Phrase| {
        let word = p.segments.split_inclusive(|s| s.word_end == Some(true)).nth(1).unwrap();
        word.iter().find(|s| s.stress == Some(1)).unwrap().ipa.clone()
    };
    assert_eq!(stress(&adj), "ɝ");
    assert_eq!(stress(&verb), "ɛ̞");
    let quick = words("It was actually pretty good.");
    assert_eq!(quick.words.len(), 5);
    assert_eq!(quick.segments.iter().filter(|p| p.word_end == Some(true)).count(), 5);
    assert!(ipa(&quick.segments).contains("tʃəli"));
    let they = speech("They were here.");
    let glide = they.segments.windows(2).find(|s| s[0].ipa == "e" && s[1].ipa == "i").unwrap();
    assert!(glide[1].t1 - glide[0].t0 > 0.075);
}

fn say(text: &str, female: f64) -> (Plan, HumanVoice) {
    say_at(text, BodyMix::new(female, 0.), 1.)
}

fn say_at(text: &str, body: BodyMix, rate: f64) -> (Plan, HumanVoice) {
    let f0 = default_f0(body);
    let options = PlanOptions { body, f0: Some(f0), rate: Some(rate), t0: 0.05, ..Default::default() };
    let (_, p) = read(g2p(), text, &options);
    let mut voice = HumanVoice::new(48_000., body.body(), 2);
    voice.set_source(&SourcePatch::f0(f0));
    voice.schedule(&p.gestures);
    (p, voice)
}

#[test]
fn a_lower_speaking_register_still_has_pitch_accents() {
    for (female, range) in [(0., 105.0..122.0), (1., 155.0..182.0)] {
        let (plan, mut v) = say("We could grab coffee on the way home.", female);
        let mut pitch = Vec::new();
        while v.clock < plan.end {
            v.render(&mut [0.; 48]);
            if v.glottis.voicing > 0.8 {
                pitch.push(v.glottis.f0_now);
            }
        }
        pitch.sort_unstable_by(f64::total_cmp);
        assert!(pitch.len() > 450, "{} ms strongly voiced", pitch.len());
        let centre = pitch[pitch.len() / 2];
        let top = pitch[9 * pitch.len() / 10];
        assert!(range.contains(&centre) && top > 1.1 * centre, "median {centre}, upper tenth {top} Hz");
    }
}

#[test]
fn short_adult_folds_lift_the_accent_without_pressing_as_hard() {
    for line in ["We could grab coffee on the way home.", "I put the blue bag in the back of the van."] {
        let (plan, mut v) = say(line, 1.);
        let mut pitch = Vec::new();
        let mut contact = 0.0_f64;
        while v.clock < plan.end {
            v.render(&mut [0.; 48]);
            if v.glottis.voicing > 0.8 {
                pitch.push(v.glottis.f0_now);
                contact = contact.max(v.glottis.params.contact);
            }
        }
        pitch.sort_unstable_by(f64::total_cmp);
        let low = pitch[pitch.len() / 10];
        let high = pitch[9 * pitch.len() / 10];
        assert!((130.0..170.0).contains(&low) && (218.0..260.0).contains(&high), "{line} {low}–{high} Hz");
        assert!((0.72..0.88).contains(&contact), "{line} contact {contact}");
    }
}

#[test]
fn the_shorter_adult_folds_open_for_she_and_check() {
    let (plan, mut v) = say("She should check the kitchen.", 1.);
    let mut count = 0;
    for s in &plan.segments {
        let mut spread = 0.0_f64;
        while v.clock < s.t1 {
            v.render(&mut [0.; 48]);
            if v.clock >= s.t0 {
                spread = spread.max(v.glottis.params.abduction);
            }
        }
        if matches!(s.ipa.as_str(), "ʃ" | "tʃ") {
            assert!((0.30..0.43).contains(&spread), "{} spread {spread} cm²", s.ipa);
            count += 1;
        }
    }
    assert_eq!(count, 4);
}

#[test]
fn the_high_front_posture_holds_through_see() {
    for rate in [0.8, 1., 1.7] {
        let (plan, _) = say_at("I see the view up here.", BodyMix::new(1., 0.), rate);
        let see = plan.segments.iter().find(|s| s.ipa == "i").unwrap();
        let high = plan.gestures.iter().find(|g| g.label_str() == "i").unwrap();
        // The high target formerly held for less than half of “see”.
        assert!(high.t0 <= see.t0);
        assert!(high.t1 >= see.t0 + 0.8 * (see.t1 - see.t0));
        assert!(plan.gestures.iter().all(|g| g.t0 <= g.t1));

        // Start down earlier before a pair of seals. Waiting until
        // the lips close compressed the air on the way to the G.
        let (plan, _) = say_at("Keep going.", BodyMix::new(1., 0.), rate);
        let keep = plan.segments.iter().find(|s| s.ipa == "i").unwrap();
        let high = plan.gestures.iter().find(|g| g.label_str() == "i").unwrap();
        assert!(high.t1 < keep.t0 + 0.7 * (keep.t1 - keep.t0));
    }
}

#[test]
fn the_larynx_stays_near_rest_on_the_high_vowel_in_see() {
    for female in [0., 0.5, 1.] {
        let (plan, mut v) = say("You should see the view up here.", female);
        let see = plan.segments.iter().find(|s| s.ipa == "i").unwrap();
        while v.clock < (see.t0 + see.t1) / 2. {
            v.render(&mut [0.; 48]);
        }
        // Avoid shortening the pharynx and fully retracting the lips
        // at the same time. Keep /i/ unrounded and the nasal port shut.
        let a = &v.artic.x;
        assert!(a.larynx.abs() < 0.18 && (0.045..0.20).contains(&a.lip_prot), "{female} {} {}", a.larynx, a.lip_prot);
        assert!(a.velum <= 0.);
    }
}

#[test]
fn a_long_statement_recovers_an_accent_after_the_main_peak() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (plan, mut voice) = say_at("I just got back from a weekend in LA.", body, 1.);
        let end = plan.segments.last().unwrap().t1;
        // The two letters used to come out on the same low note.
        // Listen across the E in "el", the A and its trailing glide.
        let mut pitch = [0.; 3];
        for (i, lead) in [0.320, 0.135, 0.037].into_iter().enumerate() {
            while voice.clock < end - lead {
                voice.render(&mut [0.; 48]);
            }
            for _ in 0..20 {
                voice.render(&mut [0.; 48]);
                assert!(voice.glottis.voicing > 0.5);
                pitch[i] += voice.glottis.f0_now / 20.;
            }
        }
        assert!(pitch[1] > 1.20 * pitch[0] && pitch[2] < 0.90 * pitch[1], "LA {pitch:?} Hz");
    }
}

#[test]
fn a_quick_statement_eases_down_through_the_last_vowel() {
    for (female, line) in [(0., "I'd like to go."), (1., "I did not wanna go.")] {
        let (plan, mut voice) = say(line, female);
        let end = plan.segments.last().unwrap().t1;
        let mut pitch = [0.; 2];
        for (i, lead) in [0.122, 0.045].into_iter().enumerate() {
            while voice.clock < end - lead {
                voice.render(&mut [0.; 48]);
            }
            for _ in 0..20 {
                voice.render(&mut [0.; 48]);
                assert!(voice.glottis.voicing > 0.5);
                pitch[i] += voice.glottis.f0_now;
            }
        }
        let ratio = pitch[1] / pitch[0];
        assert!((0.90..1.0).contains(&ratio), "{line} final pitch ratio {ratio}");
    }
}

#[test]
fn a_falling_phrase_changes_register_while_the_last_vowel_is_voiced() {
    for female in [0., 1.] {
        let (plan, mut v) = say("We could still go.", female);
        let end = plan.segments.last().unwrap().t1;
        let mut low = 0;
        while v.clock < end {
            v.render(&mut [0.; 48]);
            let fry = v.glottis.params.fry;
            assert!(fry < 0.30);
            if v.clock > end - 0.100 && v.glottis.voicing > 0.5 && fry > 0.08 {
                low += 1;
            }
        }
        assert!(low >= 30, "only {low} ms in the lower register");
    }
}

#[test]
fn the_end_of_a_fall_can_linger_between_pulses() {
    for female in [0., 1.] {
        for (line, falling) in [("We could still go.", true), ("We could still go?", false)] {
            let (plan, mut v) = say(line, female);
            let end = plan.segments.last().unwrap().t1;
            let mut longest = 0.0_f64;
            while v.clock < end {
                let phase = v.glottis.cycle_phase();
                v.render(&mut [0.; 48]);
                // Compare travel in a millisecond with the commanded
                // pitch. Skip the step that straddles a cycle boundary.
                let advance = v.glottis.cycle_phase() - phase;
                if v.clock > end - 0.120 && v.glottis.voicing > 0.6 && advance > 0. {
                    longest = longest.max(0.001 * v.glottis.f0_now / advance);
                }
            }
            assert!(longest > 0.9 && longest < 1.6, "{line} {female} {longest}");
            assert_eq!(longest > 1.09, falling, "{line} {female} {longest}");
        }
    }
}

#[test]
fn the_first_breath_flows_into_hey() {
    for female in [0., 1.] {
        let (plan, mut voice) = say("Hey, are you coming?", female);
        let h = &plan.segments[0];
        assert_eq!(h.ipa, "h");
        let opens = |name| plan.gestures.iter().find(|g| g.label_str() == name).unwrap();
        let outlet = |label| opens(label).targets.get(ArticKey::Epilarynx).unwrap();
        let folds = |label| opens(label).targets.get(ArticKey::Ventricular).unwrap();
        assert!(outlet("h") < outlet("breath"));
        assert!(folds("h") < folds("breath"));
        let mut breath = false;
        let mut starts = None;
        while voice.clock < h.t1 + 0.06 {
            voice.render(&mut [0.; 48]);
            if voice.clock < h.t0 {
                continue;
            }
            breath |= voice.glottis.params.abduction > 0.12 && voice.glottis.voicing < 0.5;
            if breath && voice.glottis.voicing > 0.7 {
                starts.get_or_insert(voice.clock - h.t0);
            }
        }
        assert!(starts.is_some_and(|s| s < 0.085), "first voicing after /h/ at {starts:?}");
    }
}

#[test]
fn a_greeting_crests_in_the_first_part_of_the_glide() {
    for text in ["Hey, good morning.", "Hi, how's it going?"] {
        for female in [0., 1.] {
            let (plan, mut voice) = say(text, female);
            let (a, b) = (plan.segments[1].t0, plan.segments[2].t1);
            let mut high = 0.;
            let mut peak = 0.;
            while voice.clock < b {
                voice.render(&mut [0.; 48]);
                if voice.clock >= a && voice.glottis.voicing > 0.7 && voice.glottis.f0_now > high {
                    high = voice.glottis.f0_now;
                    peak = (voice.clock - a) / (b - a);
                }
            }
            assert!((0.1..0.4).contains(&peak), "{text} body {female} peaked at {peak} ({high} Hz)");
        }
    }
}

#[test]
fn the_voice_carries_up_to_the_f_in_coffee() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (p, mut v) = say_at("We could grab coffee on the way home.", body, 1.);
        let f = p.segments.iter().find(|s| s.ipa == "f").unwrap();
        let [before, during, after] = [f.t0 - 0.012, (f.t0 + f.t1) / 2., f.t1 + 0.030].map(|t| {
            while v.clock < t {
                v.render(&mut [0.; 48]);
            }
            v.glottis.voicing
        });
        assert!(before > 0.7 && during < 0.2 && after > 0.65, "{body:?} {before} {during} {after}");
    }
}

#[test]
fn the_folds_part_gradually_before_frication() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, sound) in [("Coffee.", "f"), ("Fresh.", "ʃ"), ("That's awesome.", "s")] {
            let (p, mut v) = say_at(text, body, 1.);
            let s = p.segments.iter().rev().find(|s| s.ipa == sound).unwrap();
            // The folds used to spread from 4 to 16 mm² in 5–8 ms,
            // cutting off the buzz of the vowel over one short pulse.
            let mut opening = 0;
            let mut open = false;
            while v.clock < (s.t0 + s.t1) / 2. {
                v.render(&mut [0.; 48]);
                if v.clock >= s.t0 - 0.085 {
                    let gap = v.glottis.params.abduction;
                    if (0.04..0.16).contains(&gap) {
                        opening += 1;
                    }
                    open |= gap >= 0.16;
                }
            }
            assert!(open && opening >= 12, "{text} {body:?} opened too abruptly ({opening} ms) or never spread");
        }
    }
}

#[test]
fn the_vibration_continues_under_an_intervocalic_h() {
    for female in [0., 0.5, 1.] {
        let (p, mut v) = say("We could grab coffee on the way home.", female);
        let h = p.segments.iter().find(|s| s.ipa == "h").unwrap();
        let span = h.t1 - h.t0;
        assert!((0.095..0.115).contains(&span), "duration of H in way home {span}");
        let mut floor = 1.0_f64;
        while v.clock < h.t0 {
            v.render(&mut [0.; 48]);
        }
        assert!(v.glottis.voicing > 0.7, "female {female}, lost the end of way");
        while v.clock < h.t1 {
            floor = floor.min(v.glottis.voicing);
            v.render(&mut [0.; 48]);
        }
        // A longer breath still needs the vibration to carry through.
        // Too little leaves a hole, too much loses the H.
        assert!((0.59..0.72).contains(&floor), "female {female}, vibration {floor}");
    }
}

#[test]
fn leave_room_for_a_stressed_h_after_a_stop() {
    let duration = |text| {
        let p = speech(text);
        let h = p.segments.iter().find(|s| s.ipa == "h").unwrap();
        h.t1 - h.t0
    };
    let strong = duration("Right here.");
    let weak = duration("I found him.");
    assert!(strong > 0.080 && weak < 0.075, "{strong} {weak}");
}

#[test]
fn the_vowel_after_a_stop_or_fricative_and_h_starts_voiced() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [("We should head out early.", 1.), ("He's home.", 0.74), ("Right here.", 1.7)] {
            let (p, mut v) = say_at(text, body, rate);
            let h = p.segments.iter().skip(1).find(|s| s.ipa == "h").unwrap();
            let mut floor = 1.0_f64;
            while v.clock < h.t1 + 0.014 {
                v.render(&mut [0.; 48]);
                if (h.t0..h.t1).contains(&v.clock) {
                    floor = floor.min(v.glottis.voicing);
                }
            }
            assert!(floor < 0.4, "{text} {body:?} lost the breath in /h/: {floor}");
            assert!(v.glottis.voicing > 0.6, "{text} {body:?} late voicing: {}", v.glottis.voicing);
        }
    }
}

#[test]
fn a_low_start_leaves_room_to_rise_into_see() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (plan, mut v) = say_at("We'll see you Monday morning.", body, 1.);
        let mut vowels = plan.segments.iter().filter(|s| s.ipa == "i");
        let mut mean_pitch = || {
            let s = vowels.next().unwrap();
            let (mut total, mut count) = (0., 0);
            while v.clock < s.t1 {
                v.render(&mut [0.; 48]);
                if v.clock >= s.t0 && v.glottis.voicing > 0.6 {
                    total += v.glottis.f0_now;
                    count += 1;
                }
            }
            assert!(count > 20);
            total / f64::from(count)
        };
        let first = mean_pitch();
        let rise = mean_pitch() / first;
        assert!((1.08..1.35).contains(&rise), "pitch ratio on see / we'll {rise}");
    }
}

#[test]
fn the_short_folds_carry_pitch_from_found_to_keys() {
    let (plan, mut v) = say("I found the keys to the car.", 1.);
    let link = plan.segments.windows(4).find(|s| s[0].ipa == "ð" && s[3].ipa == "i").unwrap();
    let mut mean = |i: usize| {
        let (mut total, mut n) = (0., 0);
        while v.clock < link[i].t1 {
            v.render(&mut [0.; 48]);
            if v.clock >= link[i].t0 && v.glottis.voicing > 0.6 {
                total += v.glottis.f0_now;
                n += 1;
            }
        }
        assert!(n > 20);
        total / f64::from(n)
    };
    let the = mean(1);
    let keys = mean(3);
    // The article used to drop over four semitones below “keys”.
    // Still let the listener hear a rise into the stressed vowel.
    assert!((0.82..0.98).contains(&(the / keys)), "{the} -> {keys} Hz");
}

#[test]
fn the_larynx_carries_the_pitch_over_a_voiced_join() {
    let plan = speech("I mean, I'm not even sure anymore. The other one is mine.");
    let mut joins = Vec::new();
    for triple in plan.segments.windows(3) {
        let c = &triple[1];
        if triple[0].kind == "vowel" && triple[2].kind == "vowel" && matches!(c.ipa.as_str(), "m" | "n" | "ð") {
            joins.push(c.ipa.as_str());
            assert!(!plan.gestures.iter().any(|g| g.label_str() == "inflect" && g.t0 >= c.t0 && g.t0 < c.t1));
        }
    }
    for phone in ["m", "n", "ð"] {
        assert!(joins.contains(&phone), "{phone} missing in {joins:?}");
    }
    // The initial /m/ is still free to start a rise.
    let word = speech("Morning!");
    assert!(word.gestures.iter().any(|g| g.label_str() == "inflect" && g.t0 < word.segments[0].t1));
}

#[test]
fn the_rise_in_the_water_continues_into_the_stressed_vowel() {
    for female in [0., 1.] {
        let (plan, mut v) = say("The water was warmer than I thought.", female);
        let join = plan.segments.windows(3).find(|s| s[0].ipa == "ə" && s[1].ipa == "w").unwrap();
        let mid = |i: usize| (join[i].t0 + join[i].t1) * 0.5;
        let mut pitch_at = |t: f64| {
            while v.clock < t {
                v.render(&mut [0.; 48]);
            }
            assert!(v.glottis.voicing > 0.6);
            v.glottis.f0_now
        };
        let pickup = pitch_at(mid(0));
        let middle = pitch_at(mid(2));
        let late = pitch_at(join[2].t1 - 0.005);
        // Used to leap about five semitones by mid-vowel.
        assert!(middle < 1.20 * pickup && late > 1.08 * middle, "{pickup} {middle} {late}");
    }
}

#[test]
fn really_glad_leaves_the_pitch_accent_for_glad() {
    for female in [0., 1.] {
        let (plan, mut voice) = say("I'm really glad you made it.", female);
        let really = plan.segments.windows(4).find(|s| s[0].ipa == "ɹ" && s[2].ipa == "l").unwrap();
        let glad = plan.segments.iter().find(|s| s.ipa == "æ̠").unwrap();
        assert_eq!(really[1].stress, Some(1));
        let dt = really[3].t1 - really[0].t0;
        assert!((0.19..0.26).contains(&dt), "{dt}");
        let mut peak = |start, end| {
            let mut f0 = 0.0_f64;
            while voice.clock < end {
                voice.render(&mut [0.; 48]);
                if voice.clock >= start && voice.glottis.voicing > 0.8 {
                    f0 = f0.max(voice.glottis.f0_now);
                }
            }
            f0
        };
        let lead = peak(really[0].t0, really[3].t1);
        let main = peak(glad.t0, glad.t1);
        assert!(lead > 80. && main > 1.08 * lead, "{lead} {main}");
        let (question, _) = say("Really?", female);
        assert!(question.segments.last().unwrap().t1 - question.segments[0].t0 > dt + 0.05);
    }
}

#[test]
fn reduced_you_know_keeps_more_time_before_a_pause() {
    let lead = speech("You know they were scoring.");
    let pause = speech("You know, we should head out.");
    let question = speech("You know?");
    let duration = |p: &Plan| p.segments[4].t1 - p.segments[2].t0;
    for p in [&lead, &pause] {
        assert_eq!(p.segments[1].ipa, "ə");
        assert_eq!(p.segments[2].ipa, "n");
    }
    assert!((0.10..0.17).contains(&duration(&lead)));
    assert!((0.19..0.27).contains(&duration(&pause)));
    assert!(duration(&question) > duration(&pause));
    assert_eq!(question.segments[1].ipa, "u̟");
    assert_eq!(speech("You go first.").segments[1].ipa, "u̟");
}

#[test]
fn a_two_word_pickup_has_a_voiced_vowel_before_the_rise() {
    // "You know" began with a pinched glide straight into /n/. The
    // accent on "know" had already sunk below the pitch of "you".
    for female in [0., 1.] {
        let (plan, mut v) = say("You know, we could take the long way home.", female);
        let [y, u, n, o, tail, ..] = &plan.segments[..] else { panic!() };
        assert_eq!((y.ipa.as_str(), n.ipa.as_str()), ("j", "n"));
        let glide = plan.gestures.iter().find(|g| g.label_str() == "j" && g.targets.has(ArticKey::TbX)).unwrap();
        assert!(glide.t1 + glide.ramp_out < u.t1 - 0.025);
        let mut sounded = 0.;
        let mut first = 0.;
        let mut last: f64 = 0.;
        while v.clock < tail.t1 {
            v.render(&mut [0.; 48]);
            if v.clock >= u.t0 && v.clock < u.t1 && v.glottis.voicing > 0.7 {
                sounded += 0.001;
                first = v.glottis.f0_now;
            } else if v.clock > o.t0 && v.glottis.voicing > 0.7 {
                last = last.max(v.glottis.f0_now);
            }
        }
        assert!(sounded > 0.048, "{sounded} s of voicing on you");
        assert!(last > 1.12 * first, "you {first} Hz, know {last} Hz");
    }
}

#[test]
fn the_last_accent_in_we_should_go_settles_early() {
    for female in [0., 1.] {
        let (plan, mut v) = say("We should go.", female);
        let [.., o, tail] = &plan.segments[..] else { panic!() };
        assert_eq!((o.ipa.as_str(), tail.ipa.as_str()), ("o̟", "u"));
        let mut first: Option<f64> = None;
        let mut peak: f64 = 0.;
        let mut last = 0.;
        while v.clock < tail.t1 - 0.030 {
            v.render(&mut [0.; 48]);
            if v.clock >= o.t0 + 0.025 && v.glottis.voicing > 0.7 {
                last = v.glottis.f0_now;
                first.get_or_insert(last);
                peak = peak.max(last);
            }
        }
        let first = first.unwrap();
        // The old dip and leap through the vowel sounded sung.
        assert!(peak < 1.12 * first && last < 0.90 * peak, "{first} {peak} {last}");
    }
}

#[test]
fn the_vowel_in_van_moves_back_before_the_velum_opens() {
    use chimera::airway::frequency::{find_peaks, transfer_function};
    let freqs: Vec<_> = (1..=200).map(|i| i as f64 * 14.).collect();
    for female in [0., 1.] {
        let (p, mut v) = say("We took the van.", female);
        let vowel = p.segments.iter().find(|s| s.ipa == "æ̝").unwrap();
        let [early, late] = [0.25, 0.75].map(|fraction| {
            while v.clock < vowel.t0 + fraction * (vowel.t1 - vowel.t0) {
                v.render(&mut [0.; 32]);
            }
            assert!(v.artic.x.velum <= 0.);
            let a = &v.airway;
            let tf = transfer_function(&a.net.linear_elements(), a.pharynx.first_node(), &freqs, &[a.glottis_port]);
            find_peaks(&freqs, &tf.mag, 115.)[1].freq
        });
        assert!(early - late > 110., "{female} F2 {early} -> {late}");
    }
}

#[test]
fn malibu_keeps_a_fronted_u_and_an_audible_back_glide() {
    use chimera::airway::frequency::{find_peaks, transfer_function};
    let freqs: Vec<_> = (1..=185).map(|i| i as f64 * 12.).collect();
    for (female, floor) in [(0., 1000.), (1., 1140.)] {
        let (p, mut v) = say("Sunny in Malibu.", female);
        let u = p.segments.iter().find(|s| s.ipa == "u̟").unwrap();
        let [middle, late] = [0.5, 0.8].map(|fraction| {
            while v.clock < u.t0 + fraction * (u.t1 - u.t0) {
                v.render(&mut [0.; 32]);
            }
            let a = &v.airway;
            let tf = transfer_function(&a.net.linear_elements(), a.pharynx.first_node(), &freqs, &[a.glottis_port]);
            find_peaks(&freqs, &tf.mag, 115.)[1].freq
        });
        assert!(late > floor && middle - late > 180., "{female} F2 {middle} -> {late}");
    }
}

#[test]
fn the_vowel_in_big_sits_between_bit_and_beat() {
    use chimera::airway::frequency::{find_peaks, transfer_function};
    let freqs: Vec<_> = (1..=232).map(|i| i as f64 * 12.).collect();
    for female in [0., 1.] {
        let [big, bit, beg, beat] = ["A big deal.", "A bit dull.", "A beggar.", "A beat drops."].map(|text| {
            let (p, mut v) = say(text, female);
            let vowel = &p.segments.windows(2).find(|pair| pair[0].ipa == "b").unwrap()[1];
            while v.clock < (vowel.t0 + vowel.t1) / 2. {
                v.render(&mut [0.; 32]);
            }
            let a = &v.airway;
            let tf = transfer_function(&a.net.linear_elements(), a.pharynx.first_node(), &freqs, &[a.glottis_port]);
            find_peaks(&freqs, &tf.mag, 115.)[0].freq
        });
        // Higher tongue, lower first resonance. Keep room on both
        // sides of the short I even at conversational speed.
        assert!(beat + 25. < big && big + 20. < bit && bit + 45. < beg, "{female}: {big} {bit} {beg} {beat}");
    }
}

#[test]
fn fronting_foot_does_not_open_it_towards_strut() {
    use chimera::airway::frequency::{find_peaks, transfer_function};
    let freqs: Vec<_> = (1..=180).map(|i| i as f64 * 12.).collect();
    for (female, ceiling, floor) in [(0., 470., 1270.), (1., 535., 1470.)] {
        let (p, mut v) = say("Okay, sounds good.", female);
        let vowel = p.segments.iter().find(|s| s.ipa == "ʊ̟").unwrap();
        while v.clock < (vowel.t0 + vowel.t1) / 2. {
            v.render(&mut [0.; 32]);
        }
        let a = &v.airway;
        let tf = transfer_function(&a.net.linear_elements(), a.pharynx.first_node(), &freqs, &[a.glottis_port]);
        let peaks = find_peaks(&freqs, &tf.mag, 115.);
        let (f1, f2) = (peaks[0].freq, peaks[1].freq);
        assert!(f1 < ceiling && f2 > floor, "{female} F1 {f1}, F2 {f2}");
    }
}

#[test]
fn the_back_of_the_tongue_stays_up_as_the_blade_drops_in_bag() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (plan, mut v) = say_at("I see the bag.", body, 1.);
        for phone in ["i", "æ̠"] {
            let s = plan.segments.iter().find(|s| s.ipa == phone).unwrap();
            while v.clock < 0.5 * (s.t0 + s.t1) {
                v.render(&mut [0.; 32]);
            }
            let centre = v.airway.frame.as_ref().unwrap().tongue_center;
            let y = v.airway.tract.un_p(centre.x, centre.y).y;
            let lift = y - v.artic.x.tb_y;
            let range = if phone == "i" { -0.015..0.015 } else { 0.12..0.52 };
            assert!(range.contains(&lift), "{body:?} {phone} lift {lift} cm");
        }
    }
}

#[test]
fn the_back_of_the_tongue_flattens_on_open_vowels() {
    // Estimate the radius from three tangents spanning the back of the
    // dorsum. Their offsets cancel translation of the whole tongue.
    for female in [0., 1.] {
        let (p, mut v) = say("I see the bag.", female);
        for (phone, range) in [("i", 0.96..1.08), ("æ̠", 1.15..1.52)] {
            let s = p.segments.iter().find(|s| s.ipa == phone).unwrap();
            while v.clock < 0.5 * (s.t0 + s.t1) {
                v.render(&mut [0.; 64]);
            }
            let f = v.airway.frame.as_ref().unwrap();
            let tangent = |degrees: f64| {
                let (s, c) = degrees.to_radians().sin_cos();
                f.tongue.iter().map(|p| p.x * c + p.y * s).fold(f64::NEG_INFINITY, f64::max)
            };
            let c = 40_f64.to_radians().cos();
            let radius = (tangent(90.) + tangent(170.) - 2. * c * tangent(130.)) / (2. * (1. - c));
            let ratio = radius / f.tongue_radius;
            assert!(range.contains(&ratio), "{female} {phone} radius ratio {ratio}");
        }
    }
}

#[test]
fn a_voiced_closure_opens_the_sides_of_the_throat_without_opening_the_nose() {
    for female in [0., 1.] {
        let (mut plan, mut voice) = say("A good day.", female);
        let mut silent = voice.clone();
        silent.set_source(&SourcePatch { pressure: Some(0.), ..Default::default() });
        let mut plain = voice.clone();
        plain.cancel_score();
        for g in &mut plan.gestures {
            g.targets.remove(ControlKey::FAUCES);
        }
        plain.schedule(&plan.gestures);
        let d = plan.segments.iter().find(|s| s.ipa == "d").unwrap();
        let mut before = 1.0_f64;
        let mut during = 0.0_f64;
        let mut widening = 0.0_f64;
        while voice.clock < d.t1 {
            voice.render(&mut [0.; 64]);
            plain.render(&mut [0.; 64]);
            silent.render(&mut [0.; 64]);
            let a = voice.airway.frame.as_ref().unwrap();
            let b = plain.airway.frame.as_ref().unwrap();
            assert_eq!(a.velum_port, 0.);
            assert_eq!(a.velum_port, b.velum_port);
            let ratio = a
                .grid
                .iter()
                .zip(&b.grid)
                .filter(|(_, y)| y.area > 0.01)
                .map(|(x, y)| x.area / y.area)
                .fold(1.0, f64::min);
            if voice.clock < d.t0 {
                before = before.min(ratio);
            } else if voice.airway.or_min.iter().any(|&x| x < 0.001) {
                during = during.max(ratio);
                let c = silent.airway.frame.as_ref().unwrap();
                for (x, y) in a.grid.iter().zip(&c.grid) {
                    widening = widening.max(x.area - y.area);
                }
            }
        }
        assert!(widening > 0.15, "{female} {widening}");
        assert!(before < 0.8 && during > before + 0.10, "{female} {before} {during}");
    }
}

#[test]
fn the_lips_lead_the_tongue_in_grab_and_drove() {
    use chimera::airway::frequency::{find_peaks, transfer_function};
    let freqs: Vec<_> = (1..=260).map(|i| i as f64 * 16.).collect();
    for (female, ceiling) in [(0., 2110.), (1., 2440.)] {
        for text in ["We could grab coffee on the way home.", "I drove all the way home."] {
            let (p, mut v) = say(text, female);
            let rv = p.segments.windows(2).find(|s| s[0].ipa == "ɹ").unwrap();
            let r = &rv[0];
            let vowel = &rv[1];
            while v.clock < (r.t0 + r.t1) * 0.5 {
                v.render(&mut [0.; 32]);
            }
            // After /g/ the lips used to be nearly 15 mm apart while
            // the tip was still curled. Listen for "gab" in "grab".
            let ap = v.artic.x.lip_ap;
            assert!((0.20..0.65).contains(&ap), "{text} {female} opening {ap}");
            while v.clock < r.t0 + 0.81 * (r.t1 - r.t0) {
                v.render(&mut [0.; 32]);
            }
            let a = &v.airway;
            let tf = transfer_function(&a.net.linear_elements(), a.pharynx.first_node(), &freqs, &[a.glottis_port]);
            let f3 = find_peaks(&freqs, &tf.mag, 115.)[2].freq;
            assert!(f3 < ceiling && v.glottis.voicing > 0.9, "{text} {female} F3 {f3}");
            while v.clock < (vowel.t0 + vowel.t1) * 0.5 {
                v.render(&mut [0.; 32]);
            }
            // Even in “drove”, where the lips stay rounded for /o/,
            // the resonance has to rise as the tongue uncurls.
            let a = &v.airway;
            let tf = transfer_function(&a.net.linear_elements(), a.pharynx.first_node(), &freqs, &[a.glottis_port]);
            let released = find_peaks(&freqs, &tf.mag, 115.)[2].freq;
            assert!(released > f3 + 130., "{text} {female} F3 {f3} → {released}");
        }
    }
}

#[test]
fn the_first_resonance_in_bag_does_not_ring_like_a_single_note() {
    use chimera::airway::frequency::{find_peaks, transfer_function};
    let freq: Vec<_> = (1..=600).map(|i| i as f64 * 2.).collect();
    for female in [0., 1.] {
        let (p, mut v) = say("The blue bag.", female);
        let vowel = p.segments.iter().find(|s| s.ipa == "æ̠").unwrap();
        while v.clock < (vowel.t0 + vowel.t1) / 2. {
            v.render(&mut [0.; 32]);
        }
        let a = &v.airway;
        let mut air = a.net.linear_elements();
        let first = |air: &chimera::airway::network::LinearElements| {
            let tf = transfer_function(air, a.pharynx.first_node(), &freq, &[a.glottis_port]);
            find_peaks(&freq, &tf.mag, 300.)[0]
        };
        let speaking = first(&air);
        air.end_wall = None;
        let rigid = first(&air);
        assert!(speaking.bw > 1.7 * rigid.bw, "{female} {speaking:?}, rigid {rigid:?}");
        assert!((speaking.freq - rigid.freq).abs() < 30., "{female} {speaking:?}, rigid {rigid:?}");
    }
}

#[test]
fn intervocalic_r_lowers_the_third_resonance_before_a_high_vowel() {
    use chimera::airway::frequency::{find_peaks, transfer_function};
    // Listen for the R in "burrito". For the whole consonant the third
    // resonance used to stay above 2.5 kHz in the shorter adult tract.
    let freqs: Vec<_> = (1..=260).map(|i| i as f64 * 16.).collect();
    for (female, ceiling) in [(0., 2080.), (1., 2410.)] {
        let (p, mut v) = say("Best burrito.", female);
        let r = p.segments.iter().find(|s| s.ipa == "ɹ").unwrap();
        let mid = (r.t0 + r.t1) / 2.;
        for time in [mid - 0.016, mid, mid + 0.016] {
            while v.clock < time {
                v.render(&mut [0.; 32]);
            }
            let a = &v.airway;
            let tf = transfer_function(&a.net.linear_elements(), a.pharynx.first_node(), &freqs, &[a.glottis_port]);
            let peaks = find_peaks(&freqs, &tf.mag, 115.);
            let f3 = peaks[2].freq;
            assert!(f3 < ceiling, "at {time}, F3 {f3} Hz");
        }
    }
}

#[test]
fn opening_a_voiced_consonant_does_not_add_a_syllable() {
    for female in [0., 1.] {
        for text in ["Go back.", "Did you hear?", "Look at that.", "Ready?", "We got coffee."] {
            let (p, mut v) = say(text, female);
            let start = &p.segments[0];
            let mut before = 0.0f64;
            let mut after = 0.0f64;
            while v.clock < start.t1 + 0.085 {
                v.render(&mut [0.; 32]);
                if v.clock < start.t0 - 0.002 {
                    before = before.max(v.glottis.voicing);
                }
                if v.clock > start.t1 {
                    after = after.max(v.glottis.voicing);
                }
            }
            assert!(before < 0.2 && after > 0.55, "{text} {female} voicing {before} to {after}");
        }
    }
}

#[test]
fn a_stressed_r_has_time_to_form_in_the_last_word() {
    let span = |text: &str| {
        let p = speech(text);
        let r = p.segments.iter().rfind(|s| s.ipa == "ɝ").unwrap();
        r.t1 - r.t0
    };
    for (text, minimum) in [("Happy birthday.", 0.135), ("The weather was perfect.", 0.135), ("She'll meet you after work.", 0.165)] {
        let t = span(text);
        assert!(t >= minimum, "{text} clipped the stressed vowel at {t} s");
    }
    // The base clock already stretches a vowel before a final voiced stop.
    let word = span("This is my favorite word.");
    assert!((0.19..0.25).contains(&word), "word {word} s");
}

#[test]
fn two_rhotic_syllables_can_be_heard_separately() {
    for female in [0., 1.] {
        let (p, mut v) = say("They got there early.", female);
        let seq = p.segments.windows(3).find(|s| s[0].ipa == "ɛ" && s[1].ipa == "ɹ" && s[2].ipa == "ɝ").unwrap();
        assert!(seq[0].t1 - seq[0].t0 > 0.095);
        let edge = seq[2].t0;
        let mut low = 1.0f64;
        let mut high = 0.0f64;
        while v.clock < seq[2].t1 {
            v.render(&mut [0.; 32]);
            if (v.clock - edge).abs() < 0.025 {
                low = low.min(v.glottis.voicing);
            }
            if v.clock > edge + 0.045 {
                high = high.max(v.glottis.voicing);
            }
        }
        assert!(low < 0.5 && high > 0.65, "{female} voicing {low} to {high}");
    }
    assert!(!speech("There is a window.").gestures.iter().any(|g| g.label_str() == "onset"));
}

#[test]
fn reduced_word_pairs_still_have_two_spans() {
    let (phrases, _) = read(
        g2p(),
        "What do you want to do? You can do it if you want to. I want two of those. Do you still want to go? I'm gonna go.",
        &Default::default(),
    );
    let phones = |i: usize| phrases[i].segments.split_inclusive(|s| s.word_end == Some(true)).map(ipa).collect::<Vec<_>>();
    assert_eq!(phones(0), ["wʌ̟ɾ", "ə", "jə", "wɒn", "ə", "dʉ̟"]);
    assert_eq!(&phones(1)[6..], ["wɒnt", "u̟"]);
    assert_eq!(&phones(2)[1..3], ["wɒnt", "tʉ̟"]);
    assert_eq!(&phones(3)[..2], ["dʊ̟", "jə"]);
    assert_eq!(phones(4)[1], "gɑ̹nə");
    let gonna = speech("I'm gonna go.");
    let vowel = gonna.segments.iter().find(|s| s.ipa == "ɑ̹").unwrap();
    assert!((0.060..0.090).contains(&(vowel.t1 - vowel.t0)));
    let p = speech("What do you do for work?");
    let do_it = p.segments.iter().find(|s| s.ipa == "ʉ̟").unwrap();
    assert!(do_it.t1 - do_it.t0 > 0.112);
}

#[test]
fn a_quick_do_you_keeps_a_trace_of_rounding() {
    for body in [BodyMix::FEMALE, BodyMix::MALE] {
        let schwa = chimera::phonetics::planner::vowel_artic("ə", body).unwrap();
        for (line, start, stop) in [("Do you have a car?", 0, "d"), ("What do you want for lunch?", 2, "ɾ")] {
            let (_, p) = read(g2p(), line, &PlanOptions { body, ..Default::default() });
            let pickup = &p.segments[start..start + 4];
            assert_eq!(pickup[0].ipa, stop);
            assert_eq!(pickup[2].ipa, "j");
            assert_eq!(pickup[3].ipa, "ə");
            let span = pickup[3].t1 - pickup[1].t0;
            assert!((0.110..0.150).contains(&span), "{line} {span}");
            let you = p.gestures.iter().find(|g| g.label_str() == "ə" && g.t0 >= pickup[2].t0).unwrap();
            let lips = you.targets.get(ArticKey::LipProt).unwrap();
            assert!(lips > schwa.get(ArticKey::LipProt).unwrap() + 0.1, "{line} {lips}");
        }
        // The same /jə/ also ends “California”. Leave that vowel alone.
        let (_, p) = read(g2p(), "Do you like living in California?", &PlanOptions { body, ..Default::default() });
        let last = p.gestures.iter().rev().find(|g| g.label_str() == "ə").unwrap();
        assert!(last.targets.get(ArticKey::LipProt).unwrap() < schwa.get(ArticKey::LipProt).unwrap() + 0.1);
    }
}

#[test]
fn a_proposal_turns_up_later_and_less_than_a_question() {
    for female in [0., 1.] {
        let read_edge = |text| {
            let (_, p) = read(g2p(), text, &PlanOptions { body: BodyMix::new(female, 0.), ..Default::default() });
            let edge = p.segments.last().unwrap().t1;
            // Include the approach to /oʊ/. The question can already
            // be rising by the time either target of the diphthong starts.
            let pitch: Vec<_> = p.gestures.iter().filter(|g| g.label_str() == "pitch" && g.t0 > edge - 0.42).collect();
            let trough = pitch
                .iter()
                .min_by(|a, b| a.targets.get(ControlKey::F0).unwrap().total_cmp(&b.targets.get(ControlKey::F0).unwrap()))
                .unwrap();
            let low = trough.targets.get(ControlKey::F0).unwrap();
            let high = pitch.last().unwrap().targets.get(ControlKey::F0).unwrap();
            (edge - trough.t0, high / low)
        };
        let (late, small) = read_edge("We could grab coffee on the way home.");
        let (early, large) = read_edge("We could grab coffee on the way home?");
        assert!(late + 0.08 < early && small > 1.10 && small * 1.05 < large, "body {female}: {late} {early}, {small} {large}");
        let (_, plain) = read_edge("We took the long way home.");
        assert!(plain < small);
    }
}

#[test]
fn the_question_rises_through_go_instead_of_jumping_at_the_end() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (p, mut voice) = say_at("Do you still want to go?", body, 1.);
        let end = p.segments.last().unwrap().t1;
        let start = p.segments[p.segments.len() - 2].t0;
        let mut low = f64::INFINITY;
        let mut middle = 0.;
        let mut high: f64 = 0.;
        while voice.clock < end {
            voice.render(&mut [0.; 48]);
            if voice.clock >= start && voice.glottis.voicing > 0.6 {
                let hz = voice.glottis.f0_now;
                low = low.min(hz);
                high = high.max(hz);
                if voice.clock < (start + end) * 0.5 {
                    middle = hz;
                }
            }
        }
        assert!(middle > 1.15 * low && high > 1.025 * middle && high < 1.70 * low, "{body:?}: {low} {middle} {high}");
    }
}

fn words(text: &str) -> Vec<String> {
    read(g2p(), text, &Default::default())
        .0
        .into_iter()
        .flat_map(|p| p.segments.split_inclusive(|s| s.word_end == Some(true)).map(ipa).collect::<Vec<_>>())
        .collect()
}

#[test]
fn use_has_a_voiced_ending_as_a_verb() {
    for (text, index, ending) in [
        ("We could use a break.", 2, 'z'),
        ("They use coffee beans.", 1, 'z'),
        ("We didn't use sugar.", 2, 'z'),
        ("Use caution.", 0, 'z'),
        ("It's easy to use.", 3, 'z'),
        ("Can I use your phone?", 2, 'z'),
        ("That's a good use of time.", 3, 's'),
        ("Use of the pool is free.", 0, 's'),
        ("I put it to use.", 4, 's'),
        ("The phone is in use.", 4, 's'),
    ] {
        let spoken = words(text);
        assert!(spoken[index].ends_with(ending), "{text} {spoken:?}");
    }
}

#[test]
fn email_keeps_the_stress_of_e_mail() {
    let sounds = |text: &str| {
        read(g2p(), text, &Default::default())
            .0
            .into_iter()
            .flat_map(|p| p.segments)
            .map(|s| (s.ipa, s.stress))
            .collect::<Vec<_>>()
    };
    for text in ["I sent the email.", "Two emails.", "I emailed her.", "We're emailing him."] {
        let spoken = sounds(text);
        assert_eq!(spoken, sounds(&text.replace("email", "e-mail")), "{text}");
        assert!(spoken.windows(3).any(|w| w[0].0 == "i" && w[0].1 == Some(1) && w[1].0 == "m" && w[2].1 == Some(2)));
    }
}

#[test]
fn the_city_name_and_the_habitual_verb_depend_on_the_next_word() {
    let names = words("I moved from Los Gatos to Los Angeles.");
    assert_eq!(names[3], "lo̟ʊs");
    assert_eq!(names[6], "lɑ̹s");
    let sentence = words("We used to hang out in Santa Monica.");
    assert_eq!(&sentence[1..3], ["ju̟s", "tə"]);
    assert_eq!(sentence[6], "sæ̝nə");
    assert_eq!(words("We used the old one.")[1], "ju̟zd");
    assert_eq!(words("The key was used to open it.")[3], "ju̟zd");
    assert_eq!(words("If you want it.")[2], "wɒnt");
    assert_eq!(words("We had this amazing food.")[1], "hæ̠d");
}

#[test]
fn a_modal_can_run_into_auxiliary_have_but_not_the_main_verb() {
    // Spoken together, but still two words for the live highlight.
    assert_eq!(&words("I would have been here.")[1..3], ["wʊ̟ɾ", "əv"]);
    assert_eq!(&words("We could have walked.")[1..3], ["kʊ̟ɾ", "əv"]);
    assert_eq!(words("They should have known.")[2], "əv");
    assert_eq!(&words("I might have seen him.")[1..3], ["maɪɾ", "əv"]);
    assert_eq!(words("I would have to leave.")[2], "hæ̠v");
    assert_eq!(words("I could have coffee.")[2], "hæ̠v");
    assert_eq!(words("I would have.")[2], "hæ̠v");
    assert_eq!(words("I have been here.")[1], "hæ̠v");
}

#[test]
fn weak_pronouns_keep_their_word_boundary_and_a_light_h_after_a_cluster() {
    assert_eq!(&words("He let him in.")[1..], ["lɛ̞ɾ", "ɪm", "ɪn"]);
    assert_eq!(&words("I got her number.")[1..3], ["gɑ̹ɾ", "ɚ"]);
    assert_eq!(&words("I met his wife.")[1..3], ["mɛ̞ɾ", "ɪz"]);
    assert_eq!(words("He heard her say it.")[2], "ɦɚ");
    assert_eq!(words("He said he's sorry.")[2], "ɦiz");
    // Both edges of a phrase and unrelated H words retain /h/.
    assert_eq!(words("He met him."), ["hi", "mɛ̞t", "hɪm"]);
    assert_eq!(words("I got, he said, your message.")[2], "hi");
    assert!(words("We have a history.")[3].starts_with('h'));
}

#[test]
fn the_h_in_when_he_gets_here_can_breathe_without_breaking_the_voice() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (p, mut v) = say_at("When he gets here.", body, 1.);
        let weak = p.segments.iter().find(|s| s.ipa == "ɦ").unwrap();
        let strong = p.segments.iter().find(|s| s.ipa == "h").unwrap();
        let mut spread: f64 = 0.;
        while v.clock < weak.t1 {
            v.render(&mut [0.; 48]);
            if v.clock >= weak.t0 {
                assert!(v.glottis.voicing > 0.8, "{body:?} lost voice during he");
                spread = spread.max(v.glottis.params.abduction);
            }
        }
        assert!(spread > 0.01 && weak.t1 - weak.t0 < strong.t1 - strong.t0);
    }
}

#[test]
fn a_tap_between_words_or_in_gotta_leaves_both_vowels_audible_at_speed() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [
            ("I would have been here.", 1.),
            ("I would have been here.", 1.7),
            ("I might have seen him.", 1.8),
            ("I gotta check my calendar.", 1.),
            ("I got a new car.", 1.7),
            ("You got it?", 2.),
            ("I met him there.", 1.7),
            ("They let her know.", 1.7),
            ("I got her number.", 1.7),
            ("He made his own.", 0.74),
            ("I need an hour.", 1.),
            ("What an incredible day!", 1.8),
            ("We met an hour ago.", 1.8),
            ("We had an accident.", 1.),
            ("I heard another voice.", 0.76),
            ("The light in the window.", 1.8),
            ("Go to bed.", 0.76),
            ("We could go to the beach.", 1.),
            ("I knew how to fix it.", 1.8),
            ("I try to do that.", 1.8),
            ("I'd be happy to talk.", 1.8),
        ] {
            let (plan, mut voice) = say_at(text, body, rate);
            let idx = plan.segments.iter().position(|s| s.ipa == "ɾ").unwrap();
            let [first, tap, weak] = &plan.segments[idx - 1..=idx + 1] else { unreachable!() };
            let mut contact = 0;
            let mut vowels = [0; 2];
            while voice.clock < weak.t1 {
                voice.render(&mut [0.; 48]);
                let a = &voice.airway;
                let open = a.or_min.iter().copied().fold(f64::INFINITY, f64::min) / a.body.scale.powi(2);
                if open < 0.10 && (tap.t0 - 0.010..tap.t1 + 0.012).contains(&voice.clock) {
                    contact += 1;
                }
                for (i, vowel) in [first, weak].into_iter().enumerate() {
                    if (vowel.t0..vowel.t1).contains(&voice.clock) && open > 0.30 && voice.glottis.voicing > 0.5 {
                        vowels[i] += 1;
                    }
                }
            }
            assert!((2..32).contains(&contact), "{text} rate {rate}, tap {contact} ms");
            assert!(vowels.iter().all(|&v| v >= 7), "{text} rate {rate}, open vowels {vowels:?} ms");
        }
    }
}

#[test]
fn both_kits_sound_in_fifteen_fifty() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [1., 1.7] {
            let (p, mut v) = say_at("They charged fifteen fifty.", body, rate);
            let mut counts = Vec::new();
            for s in p.segments.windows(3).filter(|s| s[0].ipa == "f" && s[2].ipa == "f") {
                let vowel = &s[1];
                let mut ms = 0;
                while v.clock < vowel.t1 {
                    v.render(&mut [0.; 48]);
                    if v.clock >= vowel.t0 && v.glottis.voicing > 0.6 && v.artic.x.labiodental < 0.6 {
                        ms += 1;
                    }
                }
                counts.push(ms);
            }
            assert_eq!(counts.len(), 2);
            assert!(counts.iter().all(|&ms| ms >= 18), "{body:?} at {rate} gave {counts:?} ms of vowels between Fs");
        }
    }
}

#[test]
fn the_shortest_folds_part_for_think_and_come_back_for_that() {
    let (p, mut v) = say_at("I think that's the one.", BodyMix::new(0., 1.), 1.);
    let thin = p.segments.iter().find(|s| s.ipa == "θ").unwrap();
    let that = p.segments.iter().find(|s| s.ipa == "ð").unwrap();
    let mut quiet = 0;
    let mut voiced = 0;
    while v.clock < that.t1 {
        v.render(&mut [0.; 48]);
        if (thin.t0..thin.t1).contains(&v.clock) && v.glottis.voicing < 0.06 {
            quiet += 1;
        }
        if (that.t0..that.t1).contains(&v.clock) && v.glottis.voicing > 0.6 {
            voiced += 1;
        }
    }
    assert!(quiet >= 18 && voiced >= 10, "{quiet} ms unvoiced in think, {voiced} ms voiced in that");
}

#[test]
fn the_stress_in_california_has_time_to_sound_before_r() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [1., 1.7] {
            let (p, mut v) = say_at("I grew up down in Southern California.", body, rate);
            let group = p.segments.windows(3).find(|s| s[0].ipa == "f" && s[2].ipa == "ɹ").unwrap();
            let vowel = &group[1];
            let mut hiss = 0;
            let mut voiced = 0;
            let mut free = 0;
            while v.clock < vowel.t1 {
                v.render(&mut [0.; 48]);
                if v.clock >= vowel.t0 && v.glottis.voicing > 0.6 {
                    voiced += 1;
                    if v.artic.x.labiodental < 0.5 {
                        free += 1;
                    }
                } else if v.clock >= group[0].t0 && v.clock < vowel.t0 && v.artic.x.labiodental > 0.9 && v.glottis.voicing < 0.2 {
                    hiss += 1;
                }
            }
            assert!(hiss >= 12, "{body:?} at {rate} had {hiss} ms of F");
            assert!(voiced >= 32 && free >= 17, "{body:?} at {rate} had {voiced} ms voiced, {free} with the lip free");
        }
    }
}

#[test]
fn release_the_lateral_before_the_lip_touches_the_teeth() {
    for female in [0., 1.] {
        for t in ["California.", "Telephone."] {
            let (p, mut v) = say(t, female);
            let group = p.segments.windows(3).find(|w| w[0].ipa == "l" && w[2].ipa == "f").unwrap();
            let vowel = &group[1];
            assert_eq!(vowel.ipa, "ə");
            let mut free = 0;
            while v.clock < vowel.t1 {
                v.render(&mut [0.; 32]);
                if v.clock >= vowel.t0 && v.glottis.voicing > 0.35 && v.artic.x.labiodental < 0.5 {
                    free += 1;
                }
            }
            assert!(free > 63, "{t}, body {female}: {free} free voiced blocks");
        }
    }
}

#[test]
fn a_short_nucleus_between_voiceless_stops_keeps_its_vowel() {
    for female in [0., 1.] {
        for (text, key, minimum) in [
            ("Katie got a ticket.", "ɪ̞", 22),
            ("Take a couple of pictures.", "ɪ̞", 22),
            ("I put the blue bag in the back of the van.", "ʊ̟", 44),
        ] {
            let (plan, mut v) = say(text, female);
            let pair = plan.segments.windows(2).find(|s| s[1].ipa == key).unwrap();
            let mut voiced = 0;
            let mut closed = 0;
            let mut lag = 0;
            while v.clock < pair[1].t1 {
                v.render(&mut [0.; 48]);
                if v.clock < pair[0].t0 {
                    continue;
                }
                let gap = v.airway.or_min.iter().copied().fold(1., f64::min);
                if gap < 0.008 {
                    closed += 1;
                    lag = 0;
                } else if v.glottis.voicing > 0.52 && gap > 0.30 && v.clock >= pair[1].t0 {
                    voiced += 1;
                } else if voiced == 0 && closed > 0 {
                    lag += 1;
                }
            }
            assert!(closed >= 30 && lag >= 15, "{text} {closed} ms seal, {lag} ms release");
            assert!(voiced >= minimum, "{text} {female} only {voiced} ms of clear vowel");
        }
    }
}

#[test]
fn an_aspirated_stop_does_not_eat_the_first_half_of_face() {
    for female in [0., 1.] {
        for text in ["My name is Casey.", "His name is Taylor.", "The food was really tasty."] {
            let (p, mut v) = say(text, female);
            let seq = p
                .segments
                .windows(3)
                .find(|s| matches!(s[0].ipa.as_str(), "p" | "t" | "k") && s[1].ipa == "e" && s[2].ipa == "i")
                .unwrap();
            let mut voiced = [0; 2];
            while v.clock < seq[2].t1 {
                v.render(&mut [0.; 32]);
                if v.clock >= seq[1].t0 && v.glottis.voicing > 0.4 {
                    voiced[usize::from(v.clock >= seq[2].t0)] += 1;
                }
            }
            assert!(voiced[0] > 22 && voiced[1] > 47, "{text}, body {female}, voiced blocks {voiced:?}");
        }
    }
    // A single syllable already spends long enough on both targets.
    let p = speech("Keep it in the case.");
    let glide = p.segments.windows(2).find(|s| s[0].ipa == "e" && s[1].ipa == "i").unwrap();
    assert!(glide[1].t1 - glide[0].t0 > 0.165);
}

#[test]
fn the_release_in_cable_is_lower_than_in_table() {
    // Small front cavities put too much energy above 5 kHz. Locate
    // the actual contact before measuring the first 12 ms of the burst.
    use chimera::analysis::fft::{Fft, hann};

    fn centroid(text: &str, female: f64) -> f64 {
        let (plan, mut v) = say(text, female);
        let stop = plan.segments.iter().find(|s| matches!(s.ipa.as_str(), "k" | "t")).unwrap();
        let mut y = vec![0.; (48_000. * (stop.t1 + 0.066)) as usize];
        let mut release = None;
        for (i, block) in y.chunks_mut(32).enumerate() {
            v.render(block);
            let a = &v.airway;
            if v.clock >= stop.t0 && a.net.amin()[a.oral.first_node()..=a.oral.last_node()].iter().any(|&x| x < a.net.closed_area) {
                release = Some(32 * (i + 1));
            }
        }
        let start = release.expect("stop must seal") - 48;
        let mut re = [0.; 1024];
        let mut im = [0.; 1024];
        for (i, w) in hann(576).into_iter().enumerate() {
            re[i] = f64::from(y[start + i]) * w;
        }
        Fft::new(re.len()).transform(&mut re, &mut im);
        let mut sum = 0.;
        let mut moment = 0.;
        for i in 14..=213 {
            // 650 Hz to 10 kHz
            let power = re[i] * re[i] + im[i] * im[i];
            sum += power;
            moment += power * i as f64 * 48_000. / re.len() as f64;
        }
        moment / sum
    }
    for female in [0., 1.] {
        for (k, t) in [("Cable.", "Table."), ("Key.", "Tea."), ("Can.", "Tan."), ("I caught.", "I taught.")] {
            let (low, high) = (centroid(k, female), centroid(t, female));
            println!("{k} {low} / {t} {high}");
            assert!(low + 300. < high, "{k} {low} Hz, {t} {high} Hz");
        }
    }
}

#[test]
fn a_nasal_hands_off_to_the_dorsum_without_an_extra_vowel_or_a_pressure_spike() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, pair, rate) in [
            ("I'm gonna go home.", ("m", "g"), 1.),
            ("Mom got here first.", ("m", "g"), 1.),
            ("I can go.", ("n", "g"), 1.),
            ("In California.", ("n", "k"), 1.),
            ("I'm coming over now.", ("m", "k"), 1.35),
        ] {
            let (plan, mut v) = say_at(text, body, rate);
            let s = plan.segments.windows(2).find(|s| (s[0].ipa.as_str(), s[1].ipa.as_str()) == pair).unwrap();
            let stop = &s[1];
            let (mut gap, mut peak, mut closed) = (0f64, 0f64, 0);
            while v.clock < stop.t1 {
                v.render(&mut [0.; 48]);
                if v.clock < stop.t0 - 0.015 {
                    continue;
                }
                let a = &v.airway;
                let mouth = a.oral.first_node()..=a.oral.last_node();
                for p in &a.net.p[mouth] {
                    peak = peak.max(p.abs() / chimera::physics::CM_H2O);
                }
                if v.clock >= stop.t0 && v.clock < stop.t0 + 0.024 {
                    gap = gap.max(a.or_min.iter().copied().fold(f64::INFINITY, f64::min));
                }
                if v.clock >= stop.t0 && a.or_min[..a.n_or / 2].iter().any(|&x| x < 0.025) {
                    closed += 1;
                }
            }
            assert!(gap < 0.25, "{text} gap {gap} cm²");
            assert!(peak < 15., "{text} peak {peak} cm H₂O");
            assert!(closed >= 6, "{text} dorsum contact {closed} ms");
        }
    }
}

#[test]
fn a_fast_v_can_make_a_jet_and_then_a_lip_seal() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, stop) in [("Plenty of places.", "p"), ("A lot of books.", "b"), ("Give my mom a call.", "m")] {
            let (plan, mut v) = say_at(text, body, 1.7);
            let pair = plan.segments.windows(2).find(|s| s[0].ipa == "v" && s[1].ipa == stop).unwrap();
            let mut narrow = 0;
            let mut closed = 0;
            while v.clock < pair[1].t1 + 0.006 {
                v.render(&mut [0.; 32]);
                let a = &v.airway;
                let lips = a.oral.last_node() - 3..=a.oral.last_node();
                let gap = a.net.amin()[lips].iter().copied().fold(2., f64::min);
                let voiced = v.glottis.voicing > 0.55;
                if v.clock >= pair[0].t0 && v.clock < pair[1].t0 && voiced && (0.004..0.37).contains(&gap) {
                    narrow += 1;
                }
                if v.clock >= pair[1].t0 && gap < a.net.closed_area && (voiced || stop == "p") {
                    closed += 1;
                }
            }
            assert!(narrow >= 6, "{text} {body:?} had only {narrow} blocks of voiced V");
            assert!(closed >= 9, "{text} {body:?} had only {closed} blocks of {stop}");
        }
    }
}

#[test]
fn the_lips_meet_after_a_labiodental() {
    // "We've been" sounded like "we've in". The lower lip stayed
    // under the teeth, narrowing the airway but never sealing it.
    for female in [0., 1.] {
        for (text, pair) in [
            ("We've been waiting.", ("v", "b")),
            ("Five minutes.", ("v", "m")),
            ("Half past four.", ("f", "p")),
            ("Off Broadway.", ("f", "b")),
        ] {
            let (plan, mut v) = say(text, female);
            let pair = plan.segments.windows(2).find(|s| (s[0].ipa.as_str(), s[1].ipa.as_str()) == pair).unwrap();
            let mut shut = 0;
            let mut peak: f64 = 0.;
            let mut block = [0.; 32];
            while v.clock < pair[1].t1 + 0.012 {
                v.render(&mut block);
                if v.clock < pair[1].t0 {
                    continue;
                }
                let a = &v.airway;
                let mouth = a.oral.first_node()..=a.oral.last_node();
                for p in &a.net.p[mouth] {
                    peak = peak.max(p.abs());
                }
                let lips = a.oral.last_node() - 3..=a.oral.last_node();
                if a.net.amin()[lips].iter().any(|&x| x < a.net.closed_area) {
                    shut += 1;
                }
            }
            let pressure = peak / chimera::physics::CM_H2O;
            assert!(shut >= 10, "{text} {female} only {shut} closed blocks");
            assert!(pressure < 3. * v.source.pressure, "{text} {pressure} cm H₂O");
        }
    }
}

#[test]
fn the_lower_lip_stays_at_the_teeth_in_im_from() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [("I'm from California.", 1.), ("I'm very happy.", 1.7), ("Home for the weekend.", 1.7)] {
            let (p, mut v) = say_at(text, body, rate);
            let pair = p.segments.windows(2).find(|s| s[0].ipa == "m" && matches!(s[1].ipa.as_str(), "f" | "v")).unwrap();
            let (m, next) = (&pair[0], &pair[1]);
            let (mut closed, mut narrow) = (0, 0);
            while v.clock < next.t1 {
                v.render(&mut [0.; 48]);
                if v.clock < m.t0 || v.artic.x.labiodental < 0.65 {
                    continue;
                }
                let gap = oral_gap(&v);
                if v.clock < m.t1 {
                    closed += usize::from(v.artic.x.velum > 0.1 && v.glottis.voicing > 0.65 && gap < v.airway.net.closed_area);
                } else {
                    narrow += usize::from((0.02..0.35).contains(&gap));
                }
            }
            assert!(closed >= 5 && narrow >= 10, "{text} {body:?} nasal {closed} ms, fricative {narrow} ms");
        }
    }
}

#[test]
fn the_v_in_love_it_never_and_the_van_stays_voiced_into_the_next_vowel() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["We took the van.", "We vote.", "I love it here.", "I never would have guessed.", "What do you have in mind?"] {
            for rate in [0.74, 1., 1.7] {
                let (plan, mut v) = say_at(text, body, rate);
                let lip = plan.segments.iter().find(|s| s.ipa == "v").unwrap();
                let (mut release, mut samples, mut narrow) = (0., 0, 0);
                while v.clock < lip.t1 + 0.010 {
                    v.render(&mut [0.; 24]);
                    if v.clock >= lip.t1 - 0.014 {
                        release += v.glottis.voicing;
                        samples += 1;
                    }
                    if v.clock >= lip.t0 && v.artic.x.labiodental > 0.8 && v.glottis.voicing > 0.4 {
                        let a = &v.airway;
                        if a.net.amin()[a.oral.first_node()..=a.oral.last_node()].iter().any(|&area| area < 0.28) {
                            narrow += 1;
                        }
                    }
                }
                // An open mouth also preserves voicing but would lose the V.
                let voiced = release / f64::from(samples);
                assert!(voiced > 0.55 && narrow >= 8, "{text} at {rate}: {voiced:.2} voiced, {narrow} half-ms narrow");
            }
        }
    }
}

#[test]
fn the_glide_in_music_takes_some_of_the_vowel_time() {
    for text in ["Can I put some music on?", "You should see the view up here."] {
        let (plan, _) = say(text, 0.);
        let [onset, glide, vowel] = plan.segments.windows(3).find(|s| s[1].ipa == "j" && s[2].ipa == "u̟").unwrap() else {
            unreachable!()
        };
        assert!(glide.t1 - glide.t0 > 0.052, "{text} lost the glide");
        assert!(onset.t1 - onset.t0 > 0.045, "{text} rushed the onset");
        assert!(vowel.t1 - vowel.t0 > 0.075, "{text} clipped the vowel");
    }
}

#[test]
fn keep_the_lip_up_and_the_folds_vibrating_across_two_vs() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["I love visiting my family.", "The point of view is different."] {
            let (plan, mut voice) = say_at(text, body, 1.);
            let pair = plan.segments.windows(2).find(|p| p[0].ipa == "v" && p[1].ipa == "v").unwrap();
            let mut voiced_ms = 0;
            while voice.clock < pair[1].t1 {
                voice.render(&mut [0.; 48]);
                if voice.clock < pair[0].t0 {
                    continue;
                }
                let a = &voice.airway;
                let opening = a.or_min.iter().copied().fold(f64::INFINITY, f64::min) / a.body.scale.powi(2);
                if voice.artic.x.labiodental > 0.80 && opening < 0.27 && voice.glottis.voicing > 0.55 {
                    voiced_ms += 1;
                }
            }
            assert!(voiced_ms >= 45, "{text} had {voiced_ms} ms of voiced lip constriction");
        }
    }
}

#[test]
fn let_the_voice_fade_under_final_z_but_carry_into_the_next_vowel() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, link) in [("Grab my keys.", false), ("My keys are on the table.", true)] {
            let (plan, mut voice) = say_at(text, body, 1.);
            let z = plan.segments.iter().find(|s| s.ipa == "z").unwrap();
            let mut at = |t| {
                while voice.clock < t {
                    voice.render(&mut [0.; 48]);
                }
                voice.glottis.voicing
            };
            let vowel = at(z.t0 - 0.012);
            let hiss = at(z.t0 + 0.65 * (z.t1 - z.t0));
            let after = at(z.t1 + 0.023);
            assert!(vowel > 0.95, "{text} {body:?} vowel {vowel}");
            if link {
                assert!(after > 0.80, "{text} {body:?} was slow to resume voicing {after}");
            } else {
                assert!(hiss < 0.35, "{text} {body:?} buzzy release {hiss}");
            }
        }
    }
}

#[test]
fn keep_the_v_in_lives_voiced_as_the_tongue_approaches_z() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in [
            "He lives in the Valley.",
            "She loves it.",
            "The waves are huge today.",
            "I have zero change.",
            "It saves time.",
            "A pair of gloves.",
            "He loves coffee.",
        ] {
            for rate in [0.74, 1., 1.7] {
                let (plan, mut voice) = say_at(text, body, rate);
                let pair = plan.segments.windows(2).find(|p| p[0].ipa == "v" && p[1].ipa == "z").unwrap();
                let (mut voiced, mut n, mut lip, mut tip) = (0., 0, 0, 0);
                while voice.clock < pair[1].t1 {
                    voice.render(&mut [0.; 48]);
                    if voice.clock < pair[0].t0 {
                        continue;
                    }
                    let a = &voice.airway;
                    let gap = a.or_min.iter().copied().fold(f64::INFINITY, f64::min) / a.body.scale.powi(2);
                    if voice.clock < pair[1].t0 {
                        voiced += voice.glottis.voicing;
                        n += 1;
                        lip += usize::from(voice.artic.x.labiodental > 0.8 && gap < 0.28);
                    } else if voice.artic.x.labiodental < 0.6 && (0.025..0.32).contains(&gap) {
                        tip += 1;
                    }
                }
                let v = voiced / f64::from(n);
                assert!(v > 0.68 && lip >= 4 && tip >= 4, "{text} at {rate} {body:?} {v:.2} voiced, V {lip} ms, Z {tip} ms");
            }
        }
    }
}

#[test]
fn nice_view_keeps_the_hiss_and_a_voiced_lip_constriction() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [("It's a really nice view.", 1.), ("Nice video.", 1.7), ("We saw this view.", 0.74), ("Tough vote.", 1.)] {
            let (plan, mut voice) = say_at(text, body, rate);
            let sv = plan.segments.windows(2).find(|p| p[1].ipa == "v").unwrap();
            let (mut hiss, mut lip) = (0, 0);
            while voice.clock < sv[1].t1 {
                voice.render(&mut [0.; 48]);
                let a = &voice.airway;
                let gap = a.or_min.iter().copied().fold(f64::INFINITY, f64::min) / a.body.scale.powi(2);
                if voice.clock < sv[1].t0 {
                    hiss += usize::from(voice.clock > sv[0].t0 && voice.glottis.voicing < 0.2 && (0.02..0.25).contains(&gap));
                } else if voice.artic.x.labiodental > 0.8 && (0.02..0.22).contains(&gap) && voice.glottis.voicing > 0.55 {
                    lip += 1;
                }
            }
            assert!(hiss >= 12 && lip >= 20, "{text} at {rate} {body:?} hiss {hiss} ms, V {lip} ms");
        }
    }
}

#[test]
fn the_glide_in_view_does_not_devoice_the_v() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["You should see the view up here.", "Have you been?", "I love you."] {
            let (plan, mut v) = say_at(text, body, 1.);
            let glide = plan.segments.windows(2).find(|p| p[0].ipa == "v" && p[1].ipa == "j").unwrap();
            let join = glide[1].t0;
            let mut low = 1.0_f64;
            while v.clock < join + 0.018 {
                v.render(&mut [0.; 32]);
                if v.clock > join - 0.010 {
                    low = low.min(v.glottis.voicing);
                }
            }
            assert!(low > 0.7, "{text} voicing dipped to {low:.2} at /vj/");
            assert!(v.artic.x.tb_y > 7.2, "{text} lost the glide");
        }
    }
}

#[test]
fn voiceless_fricatives_leave_room_to_voice_the_nasal_on_either_side() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, left, right, rate) in [
            ("He's from San Francisco.", "n", "f", 1.),
            ("That's my jam.", "s", "m", 1.),
            ("It's me.", "s", "m", 1.65),
        ] {
            let (p, mut v) = say_at(text, body, rate);
            let pair = p.segments.windows(2).find(|a| a[0].ipa == left && a[1].ipa == right).unwrap();
            let mut voiced = [0; 2];
            let mut time = [0; 2];
            for (k, s) in pair.iter().enumerate() {
                while v.clock < s.t1 {
                    v.render(&mut [0.; 48]);
                    if v.clock > s.t0 {
                        time[k] += 1;
                        voiced[k] += usize::from(v.glottis.voicing > 0.6);
                    }
                }
            }
            let n = usize::from(pair[1].kind == "nasal");
            assert!(voiced[n] * 2 > time[n], "{text} {body:?} lost nasal voicing {voiced:?}/{time:?}");
            assert!(voiced[1 - n] * 2 < time[1 - n], "{text} {body:?} voiced fricative {voiced:?}/{time:?}");
        }
    }
}

fn oral_gap(v: &HumanVoice) -> f64 {
    let a = &v.airway;
    a.net.amin()[a.oral.first_node()..=a.oral.last_node()].iter().copied().fold(2., f64::min)
}

#[test]
fn the_vowel_before_n_survives_the_hiss_in_was_in() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [("I was in a band.", 1.), ("It's in my bag.", 1.7), ("Is this enough?", 1.7), ("Listen to the music.", 0.74)] {
            let (p, mut v) = say_at(text, body, rate);
            let trio = p.segments.windows(3).find(|w| matches!(w[0].ipa.as_str(), "z" | "s") && w[2].ipa == "n").unwrap();
            let (vowel, n) = (&trio[1], &trio[2]);
            let (mut oral, mut nasal) = (0, 0);
            while v.clock < n.t1 {
                v.render(&mut [0.; 48]);
                if v.clock < vowel.t0 || v.glottis.voicing < 0.7 {
                    continue;
                }
                let gap = oral_gap(&v);
                if v.clock < n.t0 {
                    oral += usize::from(gap > 0.20 && v.artic.x.velum <= 0.);
                } else {
                    nasal += usize::from(gap < 0.010 && v.artic.x.velum > 0.);
                }
            }
            assert!(oral >= 8 && nasal >= 5, "{text} {body:?} oral {oral} ms, nasal {nasal} ms");
        }
    }
}

#[test]
fn the_tip_leaves_room_for_the_vowel_then_seals_in_this_at_lunch() {
    for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD] {
        for (text, rate) in [
            ("We got these at the store.", 1.),
            ("Where is it?", 0.74),
            ("We saw this at lunch.", 1.72),
            ("We're always at the park.", 2.),
        ] {
            let (p, mut v) = say_at(text, body, rate);
            let trio = p.segments.windows(3).find(|w| matches!(w[0].ipa.as_str(), "s" | "z") && w[2].ipa == "t").unwrap();
            let (vowel, t) = (&trio[1], &trio[2]);
            let (mut open, mut contact) = (0, 0);
            while v.clock < t.t1 {
                v.render(&mut [0.; 48]);
                if v.clock >= t.t0 {
                    contact += usize::from(oral_gap(&v) < 0.001);
                } else if v.clock >= vowel.t0 && v.glottis.voicing > 0.65 && v.artic.x.velum <= 0. {
                    open += usize::from(oral_gap(&v) > 0.20);
                }
            }
            assert!(open >= 8 && contact >= 5, "{text} {body:?} open {open} ms, contact {contact} ms");
        }
    }
}

#[test]
fn the_sides_of_the_tongue_release_after_the_nasal_in_only() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [("You only live once.", 1.), ("I fell in love.", 0.74), ("The town looks nice.", 1.7)] {
            let (p, mut v) = say_at(text, body, rate);
            let pair = p.segments.windows(2).find(|s| s[0].ipa == "n" && s[1].ipa == "l").unwrap();
            let (n, l) = (&pair[0], &pair[1]);
            let (mut nasal, mut lateral) = (0, 0);
            while v.clock < l.t1 {
                v.render(&mut [0.; 48]);
                if v.clock < n.t0 || v.glottis.voicing < 0.7 {
                    continue;
                }
                let gap = oral_gap(&v);
                if v.clock < l.t0 {
                    nasal += usize::from(gap < 0.005 && v.artic.x.velum > 0.);
                } else {
                    lateral += usize::from(gap > 0.10 && v.artic.x.velum <= 0.);
                }
            }
            assert!(nasal >= 7 && lateral >= 8, "{text} {body:?} nasal {nasal} ms, lateral {lateral} ms");
        }
    }
}

#[test]
fn the_tip_returns_for_n_in_one_and_two_and_need_an_hour() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate, before) in [
            ("One and two.", 1., "n"),
            ("Sun and sand.", 0.74, "n"),
            ("Corn and garbage.", 1.7, "n"),
            ("I need an hour.", 1., "ɾ"),
            ("Good enough.", 1.8, "ɾ"),
            ("We need another minute.", 1.7, "ɾ"),
        ] {
            let (p, mut v) = say_at(text, body, rate);
            let trio = p.segments.windows(3)
                .find(|s| s[0].ipa == before && matches!(s[1].ipa.as_str(), "ə" | "ɪ") && s[2].ipa == "n")
                .unwrap();
            let (schwa, n) = (&trio[1], &trio[2]);
            let (mut open, mut closed) = (0, 0);
            while v.clock < n.t1 {
                v.render(&mut [0.; 48]);
                if v.clock < schwa.t0 || v.glottis.voicing < 0.6 {
                    continue;
                }
                let gap = oral_gap(&v);
                if v.clock < n.t0 {
                    // In fast speech the velum may only start to close
                    // before the tongue has to go back up for /n/.
                    open += usize::from(gap > 0.12 && (rate > 1. || v.artic.x.velum <= 0.));
                } else {
                    closed += usize::from(gap < 0.012 && v.artic.x.velum > 0.);
                }
            }
            assert!(open >= 6 && closed >= 8, "{text} {body:?} open {open} ms, nasal {closed} ms");
        }
    }
}

#[test]
fn let_me_eat_has_two_voiced_vowels_with_a_single_dip() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [0.74, 1., 1.7] {
            let (plan, mut v) = say_at("Let me eat.", body, rate);
            let pair = plan.segments.windows(2).find(|s| s[0].ipa == "i" && s[1].ipa == "i").unwrap();
            assert_eq!(plan.gestures.iter().filter(|g| g.label_str() == "onset").count(), 1);
            let mut voiced = [0; 2];
            let mut dip = 1.0_f64;
            while v.clock < pair[1].t1 {
                v.render(&mut [0.; 48]);
                if (v.clock - pair[1].t0).abs() < 0.020 {
                    dip = dip.min(v.glottis.voicing);
                }
                if v.clock >= pair[0].t0 && v.glottis.voicing > 0.6 && oral_gap(&v) > 0.17 * v.airway.body.scale.powi(2) {
                    voiced[usize::from(v.clock >= pair[1].t0)] += 1;
                }
            }
            assert!(dip < 0.5 && voiced.iter().all(|&ms| ms >= 32), "{body:?} {rate}: {dip}, {voiced:?}");
        }
    }
    for text in ["We ate.", "See it.", "Seeing.", "They eat."] {
        assert!(!speech(text).gestures.iter().any(|g| g.label_str() == "onset"), "{text}");
    }
}

#[test]
fn vocal_fold_contact_relaxes_gradually_through_voiced_consonants() {
    for female in [0., 1.] {
        let (plan, mut v) = say("The water was warmer than I thought.", female);
        let rm = plan.segments.windows(2).find(|s| s[0].ipa == "ɹ" && s[1].ipa == "m").unwrap();
        while v.clock < rm[1].t1 {
            v.render(&mut [0.; 48]);
            if v.clock >= rm[0].t0 {
                assert!(v.glottis.params.contact > 0.14, "lost the speaking stroke at {}", v.clock);
            }
        }
        while v.clock < plan.end + 0.2 {
            v.render(&mut [0.; 48]);
        }
        assert_eq!(v.glottis.params.contact, 0.);
    }
}

#[test]
fn voicing_stays_connected_through_a_short_nasal() {
    for female in [0., 1.] {
        let (plan, mut v) = say("We could grab coffee on the way home.", female);
        let n = plan.segments.iter().find(|s| s.ipa == "n").unwrap();
        while v.clock < n.t1 {
            v.render(&mut [0.; 32]);
            if v.clock >= n.t0 {
                assert!(v.glottis.voicing > 0.8);
                assert!(v.glottis.params.contact > 0.1, "lost contact at {}", v.clock);
            }
        }
    }
}

#[test]
fn the_lips_let_go_before_the_tip_reaches_the_teeth_in_keep_the_change() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [
            ("Keep the change.", 1.),
            ("Keep the dog.", 1.7),
            ("Grab the bag.", 1.7),
            ("It's a job that pays.", 0.74),
            ("I wrapped up the book.", 1.7),
        ] {
            let (p, mut v) = say_at(text, body, rate);
            let pair = p.segments.windows(2).find(|s| matches!(s[0].ipa.as_str(), "p" | "b") && s[1].ipa == "ð").unwrap();
            let (stop, th) = (&pair[0], &pair[1]);
            let (mut seal, mut slit, mut peak) = (0, 0, 0_f64);
            while v.clock < th.t1 + 0.012 {
                v.render(&mut [0.; 48]);
                if v.clock < stop.t0 {
                    continue;
                }
                let gap = oral_gap(&v);
                if v.clock < th.t0 {
                    seal += usize::from(gap < 0.012);
                } else if v.clock < th.t1 {
                    slit += usize::from((0.02..0.20).contains(&gap));
                }
                if v.clock >= th.t0 - 0.019 {
                    let a = &v.airway;
                    for p in &a.net.p[a.oral.first_node()..=a.oral.last_node()] {
                        peak = peak.max(p.abs() / chimera::physics::CM_H2O);
                    }
                }
            }
            assert!(seal >= 5 && slit >= 2, "{text} {body:?} seal {seal} ms, slit {slit} ms");
            assert!(peak < 16., "{text} {body:?} peak pressure {peak} cm H₂O");
        }
    }
}

#[test]
fn the_article_keeps_a_short_voiced_vowel_before_the_tip_rises_again() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [
            ("We could take the long way home.", 1.),
            ("We should take the train.", 1.7),
            ("Could you get the door?", 1.7),
            ("Keep the dog.", 1.7),
            ("Tell the truth.", 1.7),
        ] {
            let (p, mut v) = say_at(text, body, rate);
            let trio = p.segments.windows(3).find(|s| s[0].ipa == "ð" && s[1].ipa == "ə").unwrap();
            let (th, schwa, next) = (&trio[0], &trio[1], &trio[2]);
            let (mut audible, mut seal) = (0, 0);
            while v.clock < next.t1 {
                v.render(&mut [0.; 48]);
                if v.clock >= schwa.t0 && v.clock < next.t0 {
                    audible += usize::from(oral_gap(&v) > 0.12 && v.glottis.voicing > 0.5);
                } else if v.clock >= next.t0 && oral_gap(&v) < 0.012 {
                    seal += 1;
                }
            }
            let duration = schwa.t1 - th.t0;
            assert!(duration <= 0.092, "{text} {body:?} article took {duration} s");
            assert!(audible >= 8, "{text} {body:?} voiced vowel {audible} ms");
            assert!(next.ipa == "l" || seal >= 5, "{text} {body:?} seal after article {seal} ms");
        }
    }
}

#[test]
fn voicing_eases_at_the_release_of_d_then_returns_for_the_vowel() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["The other day.", "All done."] {
            let (p, mut v) = say_at(text, body, 1.);
            let d = p.segments.iter().find(|s| s.ipa == "d").unwrap();
            let mut strength = |offset: f64| {
                while v.clock < d.t1 + offset {
                    v.render(&mut [0.; 24]);
                }
                v.glottis.voicing
            };
            let held = strength(-0.020);
            let release = strength(0.);
            let vowel = strength(0.022);
            assert!(held > 0.85 && release < held - 0.14 && vowel > 0.85, "{text} {body:?} {held} → {release} → {vowel}");
        }
    }
}

#[test]
fn the_speaker_supports_d_and_g_through_closure() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, stop) in [("All done.", "d"), ("Like a month ago.", "g")] {
            let (p, mut v) = say_at(text, body, 1.);
            let s = p.segments.iter().find(|s| s.ipa == stop).unwrap();
            let (mut count, mut pressure) = (0, 0.);
            while v.clock < s.t1 {
                v.render(&mut [0.; 48]);
                if v.clock >= s.t0 && oral_gap(&v) < 0.012 && v.glottis.voicing > 0.7 {
                    count += 1;
                    pressure += v.gate;
                }
            }
            assert!(count >= 20, "{text} {body:?} only {count} ms of voiced closure");
            let drive = pressure / count as f64;
            assert!((0.98..1.20).contains(&drive), "{text} {body:?} mean lung pressure {drive:.2} times resting drive");
        }
    }
}

#[test]
fn told_keeps_the_third_resonance_up_as_the_tongue_retracts() {
    use chimera::airway::frequency::{find_peaks, transfer_function};
    let freqs: Vec<_> = (1..=350).map(|i| i as f64 * 12.).collect();
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (plan, mut v) = say_at("I told you.", body, 1.);
        let l = plan.segments.iter().find(|s| s.ipa == "ɫ").unwrap();
        let mut f3 = |time| {
            while v.clock < time {
                v.render(&mut [0.; 32]);
            }
            let a = &v.airway;
            let tf = transfer_function(&a.net.linear_elements(), a.pharynx.first_node(), &freqs, &[a.glottis_port]);
            find_peaks(&freqs, &tf.mag, 115.)[2].freq
        };
        // A steep fall here made "told" sound like "tore".
        let before = f3(l.t0 - 0.020);
        let into = f3(l.t0 + 0.020);
        assert!(into > 0.90 * before, "{body:?} F3 {before} → {into} Hz");
    }
}

#[test]
fn a_d_next_to_l_holds_air_until_the_next_consonant_takes_over() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, next, rate) in [
            ("Gold Line.", "l", 1.),
            ("Cold lemonade.", "l", 1.7),
            ("The red light.", "l", 1.),
            ("Good luck.", "l", 0.74),
            ("The old place.", "p", 0.74),
            ("Cold beer.", "b", 1.7),
        ] {
            let (p, mut v) = say_at(text, body, rate);
            let pair = p.segments.windows(2).find(|s| s[0].ipa == "d" && s[1].ipa == next).unwrap();
            let (mut sealed, mut following) = (0, 0);
            let mut pressure = 0_f64;
            while v.clock < pair[1].t1 {
                v.render(&mut [0.; 48]);
                if v.clock < pair[0].t0 {
                    continue;
                }
                let a = &v.airway;
                for p in &a.net.p[a.oral.first_node()..=a.oral.last_node()] {
                    pressure = pressure.max(p.abs() / chimera::physics::CM_H2O);
                }
                let voiced = v.glottis.voicing > 0.5;
                if v.clock < pair[1].t0 {
                    sealed += usize::from(oral_gap(&v) < 0.012 && voiced);
                } else if next == "l" {
                    following += usize::from(oral_gap(&v) > 0.08 && voiced);
                } else {
                    following += usize::from(v.artic.x.lip_ap < 0. && (voiced || next == "p"));
                }
            }
            assert!(sealed >= 5 && following >= 12, "{text} {body:?} voiced D {sealed} ms, {next} {following} ms");
            assert!(pressure < 16., "{text} {body:?} pressure {pressure} cm H₂O");
        }
    }
}

#[test]
fn the_tongue_backs_for_l_and_closes_the_sides_for_the_next_stop() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (p, mut v) = say_at("We love California.", body, 1.);
        let l = p.segments.iter().find(|s| s.ipa == "l").unwrap();
        while v.clock < (l.t0 + l.t1) / 2. {
            v.render(&mut [0.; 48]);
        }
        assert!(v.artic.x.tb_x < 2.1 && oral_gap(&v) > 0.10, "lost the open, backed /l/ of love");
        for (text, stop, rate) in [
            ("All done.", "d", 1.),
            ("I told you.", "d", 1.7),
            ("Cold brew.", "d", 0.74),
            ("Little blue flowers.", "b", 0.74),
            ("We'll be there.", "b", 1.),
            ("We'll be there.", "b", 1.7),
            ("I'll be right back.", "b", 1.7),
            ("Call me.", "m", 1.),
            ("All my friends.", "m", 1.7),
            ("We'll pay.", "p", 1.),
            ("We'll pay.", "p", 1.7),
            ("Real gold.", "g", 1.),
            ("I'll take it.", "t", 1.7),
            ("All night.", "n", 1.7),
        ] {
            let (p, mut v) = say_at(text, body, rate);
            let pair = p.segments.windows(2).find(|s| s[0].ipa == "ɫ" && s[1].ipa == stop).unwrap();
            let (l, s) = (&pair[0], &pair[1]);
            let (mut open, mut closed, mut voiced) = (0, 0, 0);
            let mut peak: f64 = 0.;
            while v.clock < s.t1 {
                v.render(&mut [0.; 48]);
                if v.clock < l.t0 {
                    continue;
                }
                if v.clock < s.t0 {
                    open += usize::from(oral_gap(&v) > 0.08 && v.glottis.voicing > 0.5);
                } else if oral_gap(&v) < 0.012 {
                    closed += 1;
                    voiced += usize::from(v.glottis.voicing > 0.5);
                }
                let a = &v.airway;
                for p in &a.net.p[a.oral.first_node()..=a.oral.last_node()] {
                    peak = peak.max(p.abs());
                }
            }
            let pressure = peak / chimera::physics::CM_H2O;
            assert!(open >= 12 && closed >= 5, "{text} {body:?} lateral {open} ms, seal {closed} ms");
            assert!(matches!(stop, "t" | "p") || voiced >= 5, "{text} {body:?} voiced seal {voiced} ms");
            assert!(pressure < 16., "{text} {body:?} pressure {pressure:.1} cm H₂O");
        }
    }
}

#[test]
fn short_lip_seals_leave_room_for_the_vowels() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [("You bet.", 1.), ("A baby.", 1.), ("The blue bag.", 1.), ("We bought it.", 1.7)] {
            let (p, mut v) = say_at(text, body, rate);
            let b = p.segments.iter().find(|s| s.ipa == "b").unwrap();
            let (mut seal, mut voice) = (0, 0);
            while v.clock < b.t1 + 0.030 {
                v.render(&mut [0.; 48]);
                if v.clock >= b.t0 - 0.035 && oral_gap(&v) < 0.012 {
                    seal += 1;
                    voice += usize::from(v.glottis.voicing > 0.5);
                }
            }
            let target_ms = (b.t1 - b.t0) * 1000.;
            assert!(seal as f64 <= target_ms + 16., "{text} {body:?} seal {seal} ms for a {target_ms:.0} ms /b/");
            assert!(voice >= 16, "{text} {body:?} voiced seal {voice} ms");
        }
    }
}

#[test]
fn the_back_of_the_tongue_waits_for_the_g_in_single_to_release() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [0.74, 1., 1.7] {
            let (plan, mut v) = say_at("We'd go every single day.", body, rate);
            let group = plan.segments.windows(3).find(|s| s[0].ipa == "g" && s[1].ipa == "ə" && s[2].ipa == "ɫ").unwrap();
            let mut peak: f64 = 0.;
            let mut closed = 0;
            let mut back = f64::INFINITY;
            while v.clock < group[2].t1 {
                v.render(&mut [0.; 48]);
                if v.clock < group[0].t0 {
                    continue;
                }
                if v.clock > group[2].t0 {
                    back = back.min(v.artic.x.tb_x);
                    continue;
                }
                let a = &v.airway;
                let oral = a.oral.first_node()..=a.oral.last_node();
                for p in &a.net.p[oral.clone()] {
                    peak = peak.max(p.abs());
                }
                closed += usize::from(a.net.amin()[oral].iter().any(|&x| x < a.net.closed_area));
            }
            let pressure = peak / chimera::physics::CM_H2O;
            assert!(pressure < 16., "squeezed the G to {pressure} cm H₂O at {rate}×");
            assert!(closed >= 15, "only {closed} ms of G closure at {rate}×");
            assert!(back < 1.9, "lost the retraction for L at {rate}×");
        }
    }
}

#[test]
fn the_g_in_foggy_opens_in_time_for_the_high_vowel() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for speed in [1., 1.7] {
            for text in ["It's foggy.", "The dog is back."] {
                let (p, mut voice) = say_at(text, body, speed);
                let g = p.segments.iter().find(|s| s.ipa == "g").unwrap();
                let mut seal = 0;
                let mut released = false;
                while voice.clock < g.t1 + 0.020 {
                    voice.render(&mut [0.; 48]);
                    let a = &voice.airway;
                    let gap = a.or_min.iter().copied().fold(1., f64::min) / a.body.scale.powi(2);
                    if voice.clock >= g.t0 && voice.glottis.voicing > 0.5 {
                        if voice.clock < g.t1 {
                            seal += usize::from(gap < 0.005);
                        } else {
                            released |= gap > 0.075;
                        }
                    }
                }
                assert!(seal >= 7 && released, "{text} {body:?} at {speed}, seal {seal} ms, released {released}");
            }
        }
    }
}

#[test]
fn the_g_in_thats_got_keeps_its_seal_without_squeezing_the_voice_out() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [1., 2.2] {
            let (p, mut v) = say_at("That's got to hurt.", body, rate);
            let g = p.segments.iter().find(|s| s.ipa == "g").unwrap();
            let mut peak: f64 = 0.;
            let mut sealed = 0;
            let mut voiced = 0;
            while v.clock < g.t1 + 0.012 {
                v.render(&mut [0.; 48]);
                if v.clock < g.t0 {
                    continue;
                }
                let a = &v.airway;
                for p in &a.net.p[a.oral.first_node()..=a.oral.last_node()] {
                    peak = peak.max(p.abs() / chimera::physics::CM_H2O);
                }
                // Count the back closure itself, not the preceding sibilant.
                if a.or_min[..a.n_or / 2].iter().any(|&gap| gap < 0.001) {
                    sealed += 1;
                    voiced += usize::from(v.glottis.voicing > 0.5);
                }
            }
            assert!(peak < 12., "{body:?} at {rate}, {peak} cm H₂O");
            assert!(sealed >= 6, "{body:?} at {rate}, {sealed} ms sealed");
            assert!(rate > 1. || voiced >= 8, "{body:?}, {voiced} of {sealed} ms voiced");
        }
    }
}

#[test]
fn moving_between_two_seals_does_not_overload_the_air_pocket_in_the_mouth() {
    // The tongue can move while air is trapped ahead of its seal
    // and behind the lips, in either order. Check suction too.
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["A young boy.", "Hang both of them.", "A long board.", "The soap can wait.", "A white guy.", "The job could take a couple days."] {
            let (plan, mut v) = say_at(text, body, 1.);
            let mut peak = 0_f64;
            while v.clock < plan.end {
                v.render(&mut [0.; 8]);
                let a = &v.airway;
                for p in &a.net.p[a.oral.first_node()..=a.oral.last_node()] {
                    peak = peak.max(p.abs() / chimera::physics::CM_H2O);
                }
            }
            assert!(peak < 16., "{text} {body:?} peak pressure {peak} cm H₂O");
        }
    }
}

#[test]
fn the_tongue_is_up_when_the_lips_part_in_blue() {
    for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD] {
        for (text, rate) in [("Blue.", 1.), ("I bought a black dress.", 1.), ("That's a problem.", 1.65), ("Should we grab lunch?", 1.)] {
            let (plan, mut v) = say_at(text, body, rate);
            let bl = plan.segments.windows(2).find(|p| p[0].ipa == "b" && p[1].ipa == "l").unwrap();
            let mut closed = 0;
            let mut release = None;
            let mut voiced = false;
            let mut peak = 0_f64;
            while v.clock < bl[1].t1 {
                v.render(&mut [0.; 48]);
                if v.clock < bl[0].t0 {
                    continue;
                }
                let a = &v.airway;
                for p in &a.net.p[a.oral.first_node()..=a.oral.last_node()] {
                    peak = peak.max(p.abs() / chimera::physics::CM_H2O);
                }
                if v.artic.x.lip_ap <= 0. {
                    closed += 1;
                } else if closed >= 6 {
                    let elapsed = v.clock - *release.get_or_insert(v.clock);
                    // An open tube before the tip arrives gives “buh-lue”.
                    if (0.005..0.018 / rate).contains(&elapsed) {
                        let gap = a.or_min.iter().copied().fold(1., f64::min) / a.body.scale.powi(2);
                        assert!(gap < 0.57, "{text} {body:?} gap {gap} after {elapsed} s");
                    }
                    voiced |= elapsed <= 0.013 && v.glottis.voicing > 0.5;
                }
            }
            assert!(voiced && peak < 12., "{text} {body:?} closure {closed} ms, voiced {voiced}, peak {peak} cm H₂O");
        }
    }
}

#[test]
fn prepare_the_r_behind_closed_lips_in_bridge() {
    for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD] {
        for (text, rate) in [
            ("My brother lives in Berkeley.", 1.),
            ("We need to cross that bridge.", 2.),
            ("The best breakfast burritos.", 2.),
            ("A big bridge.", 1.33),
            ("Long brown hair.", 1.33),
        ] {
            let (plan, mut v) = say_at(text, body, rate);
            let br = plan.segments.windows(2).find(|p| p[0].ipa == "b" && p[1].ipa == "ɹ").unwrap();
            let mut peak = 0_f64;
            let mut closed = 0;
            let mut tip = 0.;
            while v.clock < br[1].t1 {
                v.render(&mut [0.; 48]);
                if v.clock < br[0].t0 {
                    continue;
                }
                let a = &v.airway;
                for p in &a.net.p[a.oral.first_node()..=a.oral.last_node()] {
                    peak = peak.max(p.abs() / chimera::physics::CM_H2O);
                }
                if a.or_min[a.n_or - 3..].iter().any(|&area| area < 0.005) {
                    closed += 1;
                    tip = v.artic.x.tt_y;
                }
            }
            // The back stop in "big bridge" must vent before the tongue
            // retracts. A deep pressure dip here gives a click at release.
            assert!(peak < 16., "{text} {body:?} peak {peak} cm H₂O");
            assert!(closed >= 8 && tip > 8.9, "{text} {body:?} lip closure {closed} ms, final tip height {tip}");
        }
    }
}

#[test]
fn tongue_stop_before_hiss_in_chairs_and_watch() {
    for body in [BodyMix::FEMALE, BodyMix::MALE, BodyMix::CHILD] {
        for text in ["Chairs.", "My watch is broken.", "We should change the subject.", "The beach."] {
            let (plan, mut v) = say_at(text, body, 1.);
            let ch = plan.segments.iter().find(|s| s.ipa == "tʃ").unwrap();
            let mut seal = 0;
            let mut hiss = 0;
            while v.clock < ch.t1 {
                v.render(&mut [0.; 48]);
                if v.clock < ch.t0 {
                    continue;
                }
                let a = &v.airway;
                if a.or_min[3..a.n_or - 3].iter().any(|&area| area < 0.005) {
                    seal += 1;
                    hiss = 0;
                } else if seal > 0 {
                    hiss += 1;
                }
            }
            assert!(seal >= 23, "{text} {body:?} tip sealed {seal} ms");
            assert!(hiss >= 40, "{text} {body:?} released {hiss} ms");
        }
    }
}

#[test]
fn release_the_blade_in_reach_the_and_seal_the_sides_in_little_church() {
    for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD] {
        for (text, ipa, rate) in [
            ("Can you reach the shelf?", "tʃ", 1.),
            ("A little church.", "tʃ", 1.),
            ("We should catch the train.", "tʃ", 2.),
            ("I'll just have water.", "dʒ", 1.33),
            ("It's a little larger.", "dʒ", 2.),
            ("Charge the car.", "dʒ", 2.),
            ("Finish the book.", "ʃ", 1.),
        ] {
            let (plan, mut v) = say_at(text, body, rate);
            let ch = plan.segments.iter().find(|s| s.ipa == ipa).unwrap();
            let (mut seal, mut hiss) = (0, 0);
            while v.clock < ch.t1 {
                v.render(&mut [0.; 48]);
                if v.clock < ch.t0 || v.clock > ch.t1 {
                    continue;
                }
                let a = &v.airway;
                if a.or_min[3..a.n_or - 3].iter().any(|&area| area < 0.005) {
                    seal += 1;
                    hiss = 0;
                } else if a.or_min[3..a.n_or].iter().all(|&area| area > 0.035) && v.glottis.params.abduction > 0.11 {
                    hiss += 1;
                }
            }
            if ipa == "ʃ" {
                assert_eq!(seal, 0, "{text} {body:?} sealed {seal} ms");
            } else {
                assert!(seal >= 7, "{text} {body:?} sealed {seal} ms");
            }
            assert!(hiss >= 13, "{text} {body:?} released {hiss} ms");
        }
    }
}

#[test]
fn keep_both_closures_in_im_checking_and_grab_jenny() {
    for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD] {
        for (text, rate) in [
            ("I'm just looking.", 1.),
            ("I'm checking now.", 2.),
            ("Home shopping.", 1.7),
            ("Grab Jenny.", 1.33),
            ("A top choice.", 2.),
        ] {
            let (plan, mut v) = say_at(text, body, rate);
            let pair = plan.segments.windows(2).find(|w| {
                matches!(w[0].ipa.as_str(), "b" | "p" | "m") && matches!(w[1].ipa.as_str(), "ʃ" | "dʒ" | "tʃ")
            }).unwrap();
            let (mut lips, mut tip, mut hiss) = (0, 0, 0);
            while v.clock < pair[1].t1 {
                v.render(&mut [0.; 48]);
                if v.clock < pair[0].t0 {
                    continue;
                }
                let a = &v.airway;
                let sealed = a.or_min[a.n_or - 3..].iter().any(|&area| area < 0.005);
                if v.clock < pair[1].t0 {
                    let nasal = v.artic.x.velum > 0.1 && v.glottis.voicing > 0.65;
                    lips += usize::from(sealed && (pair[0].ipa != "m" || nasal));
                } else if a.or_min[3..a.n_or - 3].iter().any(|&area| area < 0.005) {
                    tip += 1;
                } else if !sealed {
                    hiss += 1;
                }
            }
            assert!(lips >= 8, "{text} {body:?} lips sealed {lips} ms");
            assert!(pair[1].ipa == "ʃ" || tip >= 4, "{text} {body:?} tip sealed {tip} ms");
            assert!(hiss >= 12, "{text} {body:?} released {hiss} ms");
        }
    }
}

#[test]
fn fast_lips_seal_after_the_vowel_in_grab_lunch_and_live_a_block_away() {
    for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD] {
        for (text, rate) in [("Should we grab lunch?", 2.), ("Grab lunch.", 1.7), ("We live a block away.", 2.)] {
            let (plan, mut v) = say_at(text, body, rate);
            let bl = plan.segments.windows(2).find(|w| w[0].ipa == "b" && w[1].ipa == "l").unwrap();
            let mut sealed = 0;
            let mut open = 0;
            while v.clock < bl[1].t1 {
                v.render(&mut [0.; 48]);
                if v.clock < bl[0].t0 - 0.012 {
                    continue;
                }
                // The lip target can be negative while the actual
                // passage is still open after the V in “live”.
                let a = &v.airway;
                if a.or_min[a.n_or * 3 / 4..].iter().any(|&area| area < 0.0005) {
                    sealed += 1;
                } else if sealed > 0 && v.clock >= bl[1].t0 && v.glottis.voicing > 0.6 && a.or_min.iter().all(|&area| area > 0.10) {
                    open += 1;
                }
            }
            assert!(sealed >= 6 && open >= 5, "{text} {body:?} sealed {sealed} ms, voiced L {open} ms");
        }
    }
}

#[test]
fn the_lips_and_tongue_both_seal_in_grab_coffee_at_speed() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for (text, rate) in [
            ("Grab Chris when you see him.", 1.2),
            ("It was a pop concert.", 1.5),
            ("We could grab coffee on the way home.", 1.7),
            ("I saw her grab cookies.", 1.9),
        ] {
            let (plan, mut v) = say_at(text, body, rate);
            let seq = plan.segments.windows(3).find(|s| matches!(s[0].ipa.as_str(), "p" | "b") && s[1].ipa == "k").unwrap();
            let mut lips = 0;
            let mut tongue = 0;
            let mut open = 0;
            // A minimum over the whole tube can count a long lip closure as both stops.
            while v.clock < seq[2].t1 {
                v.render(&mut [0.; 48]);
                let a = &v.airway;
                let (back, front) = a.or_min.split_at(a.n_or * 3 / 5);
                if v.clock >= seq[0].t0 - 0.012 && v.clock < seq[1].t1 {
                    lips += usize::from(front.iter().any(|&x| x < 0.0005));
                }
                if v.clock >= seq[1].t0 - 0.012 && v.clock < seq[1].t1 + 0.024 {
                    tongue += usize::from(back.iter().any(|&x| x < 0.0005));
                }
                if v.clock >= seq[2].t0 && a.or_min.iter().all(|&x| x > 0.125) {
                    open += 1;
                }
            }
            assert!(lips >= 6 && tongue >= 5, "{text} {body:?} lips {lips} ms, tongue {tongue} ms");
            if seq[2].kind == "vowel" {
                assert!(open >= 5, "{text} {body:?} vowel open for {open} ms");
            }
        }
    }
}

#[test]
fn the_tongue_keeps_the_air_behind_a_voiced_stop_near_speaking_pressure() {
    // During a lip seal, falling from /u/ into /æ/ used to suck air
    // into the mouth. Rising from /ɑ/ at rest compressed it instead.
    // Retracting too soon in "wide road" made its D sound like a T.
    for female in [0., 1.] {
        for (text, stop, after, min_voiced, rate) in [
            ("I put the blue bag in the back of the van.", "b", Some("æ̠"), 10, 1.),
            ("Wait, did you just say you got a new job?", "b", None, 10, 1.),
            ("The wide road shimmered in the hot sun.", "d", Some("ɹ"), 10, 1.),
            ("The dog is back.", "g", Some("ɪ"), 30, 1.),
            ("The big dog.", "g", None, 30, 1.),
            ("I can see the fog.", "g", None, 12, 1.7),
            ("It's her boyfriend.", "b", Some("ɔ"), 20, 1.),
            ("The door is open.", "d", Some("o"), 10, 1.),
            ("He goes that way.", "g", Some("o̟"), 15, 1.),
            ("You glow.", "g", Some("l"), 10, 1.),
            ("A glass of water.", "g", Some("l"), 10, 1.),
            ("That glass is broken.", "g", Some("l"), 10, 0.74),
            ("I got gloves.", "g", Some("l"), 5, 1.7),
            ("He grabbed the backpack.", "g", Some("ɹ"), 30, 1.),
            ("They grow really fast.", "g", Some("ɹ"), 15, 1.7),
            ("Can you grab my black bag?", "g", Some("ɹ"), 20, 1.7),
            ("Two gray whales.", "g", Some("ɹ"), 15, 1.7),
            ("It's really green.", "g", Some("ɹ"), 15, 1.7),
            ("I grew up in Sacramento.", "g", Some("ɹ"), 10, 1.7),
            ("A big wave.", "g", Some("w"), 25, 1.),
            ("It’s a big world.", "g", Some("w"), 10, 1.7),
            // Test both halves of the longer closure across words.
            ("He's a big guy.", "g", Some("g"), 30, 1.),
            ("He's a big guy.", "g", Some("a"), 15, 1.),
            ("A big game.", "g", Some("g"), 15, 1.7),
            ("A big game.", "g", Some("e"), 15, 1.7),
            ("A big deal.", "g", Some("d"), 20, 1.),
            ("It's a big job.", "g", Some("dʒ"), 12, 1.7),
            ("I picked some figs.", "g", Some("z"), 15, 1.),
            ("She always wears a wig.", "g", None, 12, 1.7),
            // After a fricative the folds can still be apart, but
            // squeezing the sealed cavity gave a ~37 cm H₂O spike.
            ("I've gotta get back to work.", "g", Some("ɑ̹"), 0, 1.),
            ("She's got a good one.", "g", Some("ɑ̹"), 0, 1.),
            ("She's great.", "g", Some("ɹ"), 0, 1.),
            ("These green ones.", "g", Some("ɹ"), 0, 1.),
            // At speed the glide can run into the following stop.
            ("We got a dog.", "g", Some("ɑ̹"), 10, 1.7),
            ("You go first.", "g", Some("o̟"), 0, 1.7),
        ] {
            let (plan, mut v) = say_at(text, BodyMix::new(female, 0.), rate);
            let seq = &plan.segments;
            let (_, s) =
                seq.iter().enumerate().find(|(j, s)| s.ipa == stop && seq.get(j + 1).map(|p| p.ipa.as_str()) == after).unwrap();
            let mut peak: f64 = 0.;
            let mut closed = 0;
            let mut voiced = 0;
            while v.clock < s.t1 {
                v.render(&mut [0.; 32]);
                if v.clock < s.t0 {
                    continue;
                }
                let a = &v.airway;
                let mouth = a.oral.first_node()..=a.oral.last_node();
                for p in &a.net.p[mouth.clone()] {
                    peak = peak.max(p.abs());
                }
                if a.net.amin()[mouth].iter().any(|&x| x < a.net.closed_area) {
                    closed += 1;
                    voiced += usize::from(v.glottis.voicing > 0.5);
                }
            }
            let pressure = peak / chimera::physics::CM_H2O;
            assert!(closed > 16, "{text} only {closed} closed blocks");
            assert!(pressure < 1.92 * v.source.pressure, "{text} {pressure} cm H₂O");
            assert!(voiced >= min_voiced, "{text} {voiced}/{closed} blocks voiced");
        }
    }
}

#[test]
fn release_one_tongue_closure_as_the_other_forms() {
    for (text, rate) in [
        ("I hate keys.", 1.),
        ("They need keys.", 0.74),
        ("Get Kelsey.", 1.24),
        ("That's a great kid.", 1.7),
        ("That can't be right.", 1.7),
        ("I should have asked.", 1.),
        ("We asked them to come.", 1.7),
        ("It's on my desktop.", 0.74),
    ] {
        for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
            let (plan, mut v) = say_at(text, body, rate);
            let pair = plan
                .segments
                .windows(2)
                .find(|p| matches!((p[0].ipa.as_str(), p[1].ipa.as_str()), ("t" | "d", "k") | ("k", "t")))
                .unwrap();
            let mut peak: f64 = 0.;
            let mut seals = [0, 0];
            while v.clock < pair[1].t1 + 0.010 {
                v.render(&mut [0.; 48]);
                if v.clock < pair[0].t0 {
                    continue;
                }
                let a = &v.airway;
                let range = a.oral.first_node()..=a.oral.last_node();
                for &p in &a.net.p[range.clone()] {
                    peak = peak.max(p.abs() / chimera::physics::CM_H2O);
                }
                if v.clock < pair[1].t1 && a.net.amin()[range].iter().any(|&x| x < a.net.closed_area) {
                    seals[usize::from(v.clock >= pair[1].t0)] += 1;
                }
            }
            assert!(peak < 16., "{text} {peak} cm H₂O");
            assert!(seals.iter().all(|&ms| ms >= 8), "{text} sealed for {seals:?} ms");
        }
    }
}

#[test]
fn consecutive_stops_share_the_closure_without_a_second_burst() {
    for female in [0., 1.] {
        for (text, before, after) in [
            ("We could grab coffee on the way home.", "d", "g"),
            ("We'd go every single day.", "d", "g"),
            ("I need glasses.", "d", "g"),
            ("The road goes down to the water.", "d", "g"),
            ("Look at that old gold watch.", "d", "g"),
            ("A cold glass of milk.", "d", "g"),
            ("Did the job go well?", "b", "g"),
            ("I like those shoes.", "k", "ð"),
            ("You know, we could always take the long way home.", "k", "ð"),
        ] {
            let (plan, mut v) = say(text, female);
            let pair = plan.segments.windows(2).find(|s| s[0].ipa == before && s[1].ipa == after).unwrap();
            let boundary = pair[1].t0;
            let mut peak: f64 = 0.;
            let mut closed = 0;
            let mut bridge = 0;
            while v.clock < pair[1].t1 {
                v.render(&mut [0.; 48]);
                if v.clock < pair[0].t0 {
                    continue;
                }
                let a = &v.airway;
                let range = a.oral.first_node()..=a.oral.last_node();
                for p in &a.net.p[range.clone()] {
                    peak = peak.max(p.abs() / chimera::physics::CM_H2O);
                }
                let gap = a.net.amin()[range].iter().copied().fold(f64::INFINITY, f64::min);
                closed += usize::from(gap < a.net.closed_area);
                if (boundary..boundary + 0.030).contains(&v.clock) && gap > 0.10 {
                    bridge += 1;
                }
            }
            assert!(peak < 16., "{text} {peak} cm H₂O");
            assert!(closed >= 20, "{text} sealed for {closed} ms");
            if before == "d" {
                assert!(bridge < 5, "{text} open for {bridge} ms at the join");
            }
        }
    }
}

#[test]
fn price_starts_farther_back_in_ride_than_in_a_quick_i() {
    for female in [0., 1.] {
        let (p, mut v) = say("I could ride my bike by the water.", female);
        let mut glides = p.segments.windows(2).filter(|s| s[0].ipa == "a" && s[1].ipa == "ɪ");
        let first = glides.next().unwrap();
        let ride = glides.next().unwrap();
        let mut position = |s: &[chimera::phonetics::PlannedSegment], part: f64| {
            let t = s[0].t0 + part * (s[1].t1 - s[0].t0);
            while v.clock < t {
                v.render(&mut [0.; 32]);
            }
            v.artic.x.tb_x
        };
        let quick = position(first, 0.40);
        let back = position(ride, 0.40);
        let front = position(ride, 0.75);
        assert!(quick - back > 0.16 && front - back > 1., "{quick} vs {back} → {front}");
    }
}

#[test]
fn a_rise_in_pitch_moves_the_front_wall_above_the_folds() {
    use chimera::control::score::{Gesture, Targets};
    for (body, hz) in [(BodyMix::new(0., 0.), 118.), (BodyMix::new(1., 0.), 176.), (BodyMix::new(0., 1.), 260.)] {
        let location = |f0, speech| {
            let mut v = HumanVoice::new(48_000., body.body(), 2);
            v.set_source(&SourcePatch::f0(f0));
            let targets = Targets::default().with(ControlKey::FAUCES, speech);
            v.schedule(&[Gesture::new(0., 0.40, 0.01, 0.01, 1., targets)]);
            for _ in 0..320 {
                v.render(&mut [0.; 48]);
            }
            v.airway.frame.as_ref().unwrap().epiglottis[0].x / body.body().scale
        };
        let span = location(hz * 1.26, 1.) - location(hz / 1.26, 1.);
        assert!((0.12..0.22).contains(&span), "movement over eight semitones {span} cm");
        assert_eq!(location(hz * 1.26, 0.), location(hz / 1.26, 0.));
    }
}

#[test]
fn the_folds_almost_meet_in_the_middle_of_see() {
    // In a fully voiced /i/ the closed part used to leave 17–30%
    // of the peak area open, even with the velum already sealed.
    for (body, limit) in [(BodyMix::new(0., 0.), 0.12), (BodyMix::new(1., 0.), 0.15), (BodyMix::new(0., 1.), 0.20)] {
        let (plan, mut v) = say_at("You should see the view up here.", body, 1.);
        let see = plan.segments.iter().find(|s| s.ipa == "i").unwrap();
        let mid = 0.5 * (see.t0 + see.t1);
        let (mut low, mut high) = (1.0_f64, 0.0_f64);
        while v.clock < mid + 0.013 {
            v.render(&mut [0.; 8]);
            if v.clock >= mid - 0.013 {
                assert!(v.glottis.voicing > 0.9);
                low = low.min(v.glottis.area);
                high = high.max(v.glottis.area);
            }
        }
        assert!(high > 0.018 && low < limit * high, "glottal area {low:.4} to {high:.4} cm²");
    }
}

#[test]
fn boy_keeps_the_lips_rounded_longer_than_bike() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (p, mut v) = say_at("A boy was riding his bike.", body, 1.);
        let mut middle = |ipa: &str| {
            let pair = p.segments.windows(3).find(|s| s[0].ipa == "b" && s[1].ipa == ipa && s[2].ipa == "ɪ").unwrap();
            while v.clock < 0.5 * (pair[1].t0 + pair[2].t1) {
                v.render(&mut [0.; 48]);
            }
            v.artic.x
        };
        let boy = middle("ɔ");
        let bike = middle("a");
        assert!(boy.lip_prot > bike.lip_prot + 0.3, "boy {:.2}, bike {:.2}", boy.lip_prot, bike.lip_prot);
        assert!(boy.tb_x + 0.3 < bike.tb_x, "the tongue moved forward too soon in boy");
    }
}

#[test]
fn the_front_vowel_in_fill_is_still_there_when_voicing_starts() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (plan, mut v) = say_at("Can you feel it? Fill it up.", body, 1.);
        for (ipa, minimum) in [("i", 75), ("ɪ", 25)] {
            let pair = plan.segments.windows(2).find(|p| p[0].ipa == ipa && p[1].ipa == "ɫ").unwrap();
            let mut front_ms = 0;
            while v.clock < pair[0].t1 {
                v.render(&mut [0.; 48]);
                if v.clock >= pair[0].t0 && v.glottis.voicing > 0.7 && v.artic.x.tb_x > 3.23 {
                    front_ms += 1;
                }
            }
            assert!(front_ms >= minimum, "{ipa} before dark L had only {front_ms} ms of voiced front vowel");
            while v.clock < pair[1].t0 + 0.024 {
                v.render(&mut [0.; 48]);
            }
            assert!(v.artic.x.tb_x < 2.6, "lost the retraction for dark L");
        }
    }
}

#[test]
fn the_tongue_moves_back_through_an_oral_trap_vowel() {
    for female in [0., 1.] {
        let (plan, mut v) = say("I put the blue bag in the back of the van.", female);
        let bag = plan.segments.iter().find(|s| s.ipa == "æ̠").unwrap();
        let mut at = |part: f64| {
            while v.clock < bag.t0 + part * (bag.t1 - bag.t0) {
                v.render(&mut [0.; 32]);
            }
            v.artic.x.tb_x
        };
        let (a, b) = (at(0.20), at(0.70));
        assert!(a - b > 0.15, "{a} → {b}");
    }
}

#[test]
fn the_release_of_d_is_brief_even_between_sentences() {
    for female in [0., 1.] {
        for text in ["I'm good.", "It was bad.", "Maybe I did. I don't remember."] {
            let (p, mut v) = say(text, female);
            let end = p
                .segments
                .iter()
                .enumerate()
                .find(|(i, x)| x.ipa == "d" && p.segments.get(i + 1).is_none_or(|next| next.t0 > x.t1 + 0.060))
                .unwrap()
                .1
                .t1;
            let mut sound = vec![0.; (48_000. * (end + 0.060)) as usize];
            v.render(&mut sound);
            let t = (48_000. * end) as usize;
            let power = |x: &[f32]| x.iter().map(|&y| f64::from(y).powi(2)).sum::<f64>() / x.len() as f64;
            let vowel = power(&sound[t - 155 * 48..t - 79 * 48]);
            let burst = power(&sound[t - 8 * 48..t + 16 * 48]);
            let tail = power(&sound[t + 19 * 48..t + 46 * 48]);
            assert!(burst > 0.001 * vowel && tail < 0.003 * vowel, "{text} {female} {vowel} {burst} {tail}");
        }
    }
}

#[test]
fn the_velum_seals_quietly_after_the_last_nasal() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["I put the blue bag in the back of the van.", "We could grab coffee on the way home.", "Is he coming?"] {
            let (p, mut v) = say_at(text, body, 1.);
            let nasal = p.segments.last().unwrap();
            let mut voiced = 0;
            let mut samples = Vec::new();
            let mut seal = None;
            while v.clock < p.end + 0.080 {
                let open = v.artic.x.velum > 0.;
                let mut block = [0.; 48];
                v.render(&mut block);
                if v.clock > nasal.t0 && v.clock < nasal.t1 && v.glottis.voicing > 0.6 && open
                    && v.airway.or_min.iter().chain(&v.airway.ph_min).any(|&a| a < 0.05)
                {
                    voiced += 1;
                }
                if v.clock > p.end && open && v.artic.x.velum <= 0. {
                    seal = Some(samples.len());
                }
                samples.extend(block);
            }
            assert!(voiced >= 45, "{text} {body:?} nasal had only {voiced} ms of voicing with the mouth shut");
            let i = seal.expect("velum must close within the pause");
            // A stop against the palate put a second, audible pulse
            // in the 10 ms around contact, after voicing had died out.
            let energy: f64 = samples[i - 240..i + 240].iter().map(|&x| f64::from(x).powi(2)).sum();
            assert!(energy / 480. < 0.000013, "{text} {body:?}, power {}", energy / 480.);
        }
    }
}

#[test]
fn the_breath_lets_go_before_the_mouth_reopens() {
    for female in [0., 1.] {
        for text in ["Go!", "Do you still want to go?", "We could grab coffee on the way home.", "Do you know what I mean?"] {
            let (p, mut v) = say(text, female);
            let mut sound = vec![0.0; ((p.end + 0.060) * 48_000.) as usize];
            v.render(&mut sound);
            let end = (p.end * 48_000.) as usize;
            let energy = |x: &[f32]| x.iter().map(|&y| f64::from(y).powi(2)).sum::<f64>();
            let last = energy(&sound[end - 60 * 48..end - 20 * 48]);
            let after = energy(&sound[end + 5 * 48..end + 45 * 48]);
            assert!(last > 0.01 && after < 0.2 * last, "{text} {female} final sound {last} then {after}");
        }
    }
}

#[test]
fn releasing_the_speaking_walls_does_not_click_in_the_pause() {
    for body in [BodyMix::FEMALE, BodyMix::MALE, BodyMix::CHILD] {
        for text in ["It's a little too late.", "Stop.", "Nice."] {
            let (p, mut voice) = say_at(text, body, 1.);
            let end = (p.end * 48_000.) as usize;
            let mut sound = vec![0.; end + 14_400];
            voice.render(&mut sound);
            // After the burst and aspiration have died away, listen
            // through the return from the speaking posture (~170 ms).
            let tail = &sound[end + 140 * 48..];
            let peak = tail.iter().map(|v| v.abs()).fold(0., f32::max);
            assert!(peak < 0.001, "{text} {body:?} late peak {peak}");
        }
    }
}

#[test]
fn there_is_no_vowel_between_the_hiss_and_the_lip_closure() {
    // "Beach before" sounded like "beachy before". The tongue was
    // already clear and the folds back in motion with the lips apart.
    for female in [0., 1.] {
        for text in ["We should go to the beach before it gets too crowded.", "Which button?", "Fish bowl."] {
            let (p, mut v) = say(text, female);
            let b = p.segments.windows(2).find(|s| matches!(s[0].ipa.as_str(), "ʃ" | "tʃ") && s[1].ipa == "b").unwrap();
            let mut open = 0;
            let mut shut = 0;
            while v.clock < b[1].t1 - 0.012 {
                v.render(&mut [0.; 48]);
                if v.clock < b[1].t0 {
                    continue;
                }
                if v.artic.x.lip_ap < 0.0 {
                    shut += 1;
                } else if v.glottis.voicing > 0.5 && v.airway.or_min.iter().all(|&a| a > 0.10) {
                    open += 1;
                }
            }
            assert!(open < 9 && shut >= 10, "{text} {female} {open} ms open, {shut} ms sealed");
        }
    }
}

#[test]
fn just_leads_straight_into_the_next_consonant_in_running_speech() {
    let (phrases, plan) = read(g2p(), "I just got back.", &Default::default());
    let words: Vec<_> = phrases[0].segments.split_inclusive(|s| s.word_end == Some(true)).map(ipa).collect();
    assert_eq!(words.len(), 4);
    assert_eq!(words[1], "dʒəs");
    let s = plan.segments.windows(4).find(|s| s[0].ipa == "dʒ" && s[3].ipa == "g").unwrap();
    let dur = s[2].t1 - s[0].t0;
    assert!((0.18..0.24).contains(&dur), "{dur}");
    for text in ["Just wait.", "It's just us.", "It was just."] {
        let p = speech(text);
        assert!(p.segments.windows(2).any(|s| s[0].ipa == "s" && s[1].ipa == "t"), "{text}");
    }
    // A shorter target ran the two hisses together at speed.
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        let (p, mut v) = say_at("I'm just heading out.", body, 1.8);
        let s = p.segments.windows(3).find(|s| s[0].ipa == "dʒ" && s[2].ipa == "s").unwrap();
        let mut voiced = 0;
        while v.clock < s[1].t1 {
            v.render(&mut [0.; 48]);
            if v.clock > s[1].t0 && v.glottis.voicing > 0.6 && v.airway.or_min.iter().all(|&a| a > 0.15) {
                voiced += 1;
            }
        }
        assert!(voiced >= 16, "{voiced} ms of open voicing");
    }
}

#[test]
fn probably_has_one_quick_closure_in_running_speech() {
    let (phrases, plan) = read(g2p(), "We should probably head out.", &Default::default());
    let words: Vec<_> = phrases[0].segments.split_inclusive(|s| s.word_end == Some(true)).map(ipa).collect();
    assert_eq!(words.len(), 5);
    assert_eq!(words[2], "pɹɑ̹bli");
    let onset = plan.segments.iter().position(|s| s.ipa == "p").unwrap();
    let dur = plan.segments[onset + 5].t1 - plan.segments[onset].t0;
    assert!((0.26..0.40).contains(&dur), "{dur}");
    let alone = speech("Probably.");
    assert_eq!(alone.segments.iter().filter(|s| s.ipa == "b").count(), 2);
}

#[test]
fn a_short_reply_can_flow_into_another_thought() {
    let timing = |text| {
        let plan = speech(text);
        let s = &plan.segments;
        let i = s.windows(3).position(|w| w[0].ipa == "d" && w[2].ipa == "d").unwrap();
        let end = s[i + 2].t1;
        (s.get(i + 3).map_or(0., |next| next.t0 - end), end - s[i].t0)
    };
    let (brief, fast) = timing("Maybe I did. I don't remember.");
    let (full, slow) = timing("Maybe I did. Are you sure?");
    assert!((0.08..0.12).contains(&brief) && brief + 0.12 < full);
    assert!(fast > 0.16 && fast + 0.035 < slow);
    assert_eq!(slow, timing("Maybe I did.").1);
}

#[test]
fn the_first_exhale_leaves_time_to_voice_the_next_i() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for rate in [0.74, 1., 1.7] {
            for text in ["Maybe I did. I don't remember.", "Look, I get it.", "Thanks, I will."] {
                let (plan, mut v) = say_at(text, body, rate);
                let i = plan.segments.windows(2).find(|w| w[1].t0 - w[0].t1 > 0.05).unwrap()[1].t0;
                while v.clock < i {
                    v.render(&mut [0.; 48]);
                }
                assert!(v.glottis.voicing > 0.9, "{text} {body:?} {rate}: {}", v.glottis.voicing);
            }
        }
    }
}

#[test]
fn the_next_sonorant_does_not_start_with_a_puff() {
    for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.), BodyMix::new(0., 1.)] {
        for text in ["Right, we can.", "Thanks, Mike.", "Nice, you're here.", "Mike, no!"] {
            let (plan, mut v) = say_at(text, body, 1.);
            let next = &plan.segments.windows(2).find(|w| w[1].t0 - w[0].t1 > 0.05).unwrap()[1];
            while v.clock < next.t0 - 0.020 {
                v.render(&mut [0.; 48]);
            }
            let spread = v.glottis.params.abduction;
            assert!(spread < 0.04, "{text} {body:?} {spread}");
        }
    }
}

#[test]
fn a_quick_answer_does_not_hold_the_floor() {
    let first = |text| {
        let plan = speech(text);
        let s = &plan.segments;
        s[1].t1 - s[0].t0
    };
    let quick = first("Yeah, I know.");
    assert!((0.17..0.26).contains(&quick), "{quick}");
    assert!(first("Yeah?") > quick + 0.050);
}

fn california_render(text: &str, body: BodyMix, fs: f64, hold: bool, chunk: usize) -> (Vec<f32>, HumanVoice) {
    let (_, plan) = read(g2p(), text, &PlanOptions { body, t0: 0.03, ..Default::default() });
    let mut v = HumanVoice::new(fs, body.body(), oversample_for(fs));
    v.airway.net.hold_geometry = hold;
    v.set_source(&SourcePatch::f0(default_f0(body)));
    v.schedule(&plan.gestures);
    let mut out = vec![0f32; ((plan.end + 0.3) * fs) as usize];
    for block in out.chunks_mut(chunk) {
        v.render(block);
    }
    (out, v)
}

#[test]
fn holding_still_geometry_changes_no_california_sample() {
    // The entrance mass above the folds was added again at every sample a node stood still,
    // so the cached (held) airway drifted from the derived one: 6% of the samples of the coffee
    // line differed, 89% of the peak on a held vowel.
    for text in ["We could grab coffee on the way home.", "Yeah."] {
        for body in [BodyMix::new(0., 0.), BodyMix::new(1., 0.)] {
            let (held, _) = california_render(text, body, 48000., true, 128);
            let (derived, _) = california_render(text, body, 48000., false, 128);
            assert!(held.iter().any(|x| x.abs() > 0.01), "{text} {body:?}: no sound");
            let first = held.iter().zip(&derived).position(|(a, b)| a.to_bits() != b.to_bits());
            assert_eq!(first, None, "{text} {body:?}: held and derived geometry differ from this sample on");
        }
    }
}

#[test]
fn a_line_with_no_vowel_still_takes_the_speaking_posture() {
    // The engine reads FAUCES as "a California line" (the lip-sealed /l/, the shorter control
    // step on a headset); a line without a nucleus returned before marking it.
    for text in ["Hmm.", "Shh!", "Psst!"] {
        let plan = speech(text);
        assert!(plan.gestures.iter().any(|g| g.targets.get(ControlKey::FAUCES).unwrap_or(0.) > 0.), "{text}: no speaking posture");
    }
}

#[test]
fn california_at_a_low_rate_ignores_the_block_size_and_rejoins_the_64_frame_grid() {
    // Below 32 kHz a California line takes shorter control steps. They must not depend on how
    // the host cuts the audio, and once the line is over the voice must step on the same
    // 64-frame grid as a voice that never spoke California (the expression and sequencer
    // blocks are 64 and 128 frames).
    let body = BodyMix::new(0., 0.);
    for fs in [8000., 16000., 24000.] {
        let (reference, mut v) = california_render("Only a little.", body, fs, true, 128);
        assert!(reference.iter().all(|x| x.is_finite()) && reference.iter().any(|x| x.abs() > 0.01), "{fs} Hz: no sound");
        for chunk in [37, 64, 512] {
            let (other, _) = california_render("Only a little.", body, fs, true, chunk);
            let first = reference.iter().zip(&other).position(|(a, b)| a.to_bits() != b.to_bits());
            assert_eq!(first, None, "{fs} Hz, blocks of {chunk}: differs from this sample on");
        }
        // The line ends where it ends; check the grid both after it and after one stopped
        // mid-word, half a 64-frame block in (a whole number of short steps).
        let (_, plan) = read(g2p(), "Only a little.", &PlanOptions { body, t0: 0.03, ..Default::default() });
        let mut stopped = HumanVoice::new(fs, body.body(), oversample_for(fs));
        stopped.set_source(&SourcePatch::f0(default_f0(body)));
        stopped.schedule(&plan.gestures);
        let cut = (plan.end * fs / 2.) as usize / 64 * 64 + 32;
        stopped.render(&mut vec![0.; cut]);
        stopped.cancel_score();
        for (what, voice, mut frames) in [("after the line", &mut v, reference.len()), ("stopped mid-word", &mut stopped, cut)] {
            // Pad to a whole number of 64-frame blocks, then render whole blocks: the control
            // step at the start of each moves the clock to its end, so clock and frames agree.
            let pad = (64 - frames % 64) % 64;
            voice.render(&mut vec![0.; pad]);
            frames += pad;
            for _ in 0..20 {
                voice.render(&mut [0.; 64]);
                frames += 64;
            }
            let steps = voice.clock * fs / 64.;
            assert!((steps - frames as f64 / 64.).abs() < 1e-6, "{fs} Hz {what}: clock at {steps} blocks after {} blocks", frames / 64);
        }
    }
}

#[test]
fn the_child_corner_of_the_body_pad_reads_like_the_child() {
    // The pad keeps `female` at 1 when dragged into the child corner; that is the same body as
    // BodyMix::CHILD (a child has no female axis), so it must be read the same way.
    let text = "We could grab coffee on the way home. She sells sea shells.";
    let plan = |body| format!("{:?}", read(g2p(), text, &PlanOptions { body, ..Default::default() }).1.gestures);
    assert_eq!(plan(BodyMix::new(1., 1.)), plan(BodyMix::new(0., 1.)));
}

#[test]
fn the_tongue_holds_across_nl_at_the_plugins_top_rate() {
    // The plugin's rate goes to 3.0 (and a conversational phrase reads 13% faster): uncapped,
    // the /n/ before /l/ drove the tip 16-20 mm up and down on alternate 2 ms control steps.
    let body = BodyMix::new(1., 0.);
    let opts = PlanOptions { body, t0: 0.05, rate: Some(3.0), ..Default::default() };
    for text in ["Only a little.", "We only like it."] {
        let (_, p) = read(g2p(), text, &opts);
        let n = p.segments.iter().find(|s| s.ipa == "n").unwrap();
        for fs in [16000., 32000.] {
            let mut v = HumanVoice::new(fs, body.body(), oversample_for(fs));
            v.set_source(&SourcePatch::f0(default_f0(body)));
            v.schedule(&p.gestures);
            let mut last: Option<f64> = None;
            let mut highest = f64::MIN;
            while v.clock < n.t1 + 0.03 {
                v.render(&mut [0.; 32]);
                let y = v.artic.x.tt_y;
                highest = highest.max(y);
                if v.clock >= n.t0 + 0.012 && let Some(prev) = last {
                    assert!((y - prev).abs() < 0.8, "{text} at {fs} Hz: tip moved {:.2} cm in 2 ms at {:.3} s", y - prev, v.clock);
                }
                last = Some(y);
            }
            // the /n/ is really there: the tip reached the ridge
            assert!(highest > 9.0, "{text} at {fs} Hz: the tip only reached {highest:.2}");
        }
    }
}

#[test]
fn a_blended_body_takes_the_jaw_half_way() {
    // female_weight already holds (1 - child); the /ʃ/ jaw lift took it twice, so a half-child
    // female lifted a quarter, not half, of the female's extra.
    let jaw = |body| {
        let (_, p) = read(g2p(), "She.", &PlanOptions { body, ..Default::default() });
        p.gestures.iter().filter(|g| g.label_str() == "ʃ").find_map(|g| g.targets.get(ArticKey::Jaw)).expect("a jaw target on ʃ")
    };
    let (female, child, half) = (jaw(BodyMix::new(1., 0.)), jaw(BodyMix::new(0., 1.)), jaw(BodyMix::new(1., 0.5)));
    assert!(female - child > 0.05, "the female and child jaws should differ: {female} {child}");
    // the lift is linear in the female weight: half way in, half the lift (0.41, not 0.38)
    assert!((half - (female + child) / 2.).abs() < 1e-9, "jaw {half}, child {child}, female {female}");
}

#[test]
fn california_leaves_nothing_denormal_in_the_silence_after() {
    // Its new state (relaxing walls, the fossa's end wall, the arches, the larynx pull) must reach
    // zero, not linger as denormals, like the rest: watched every second for 30 s, after a line and
    // after a stop mid-word, as tests/denormals.rs watches the performer's voice.
    let body = BodyMix::new(1., 0.);
    for fs in [16000., 48000.] {
        for stop in [false, true] {
            let (_, plan) = read(g2p(), "We could grab coffee on the way home.", &PlanOptions { body, t0: 0.03, ..Default::default() });
            let mut v = HumanVoice::new(fs, body.body(), oversample_for(fs));
            v.set_source(&SourcePatch::f0(default_f0(body)));
            v.schedule(&plan.gestures);
            let speak = if stop { plan.end / 2. } else { plan.end + 0.3 };
            let mut spoken = vec![0.; (speak * fs) as usize];
            v.render(&mut spoken);
            assert!(spoken.iter().any(|x| x.abs() > 0.01), "{fs} Hz: the line made no sound");
            if stop {
                v.cancel_score();
            }
            for second in 1..=30 {
                v.render(&mut vec![0.; fs as usize]);
                assert_eq!(v.denormal_states(), 0, "{fs} Hz, stopped {stop}: denormal states {second} s later");
            }
        }
    }
}
