//! Sperm whale. The phonic lips at the tip of the nose snap once per click. The much faster
//! pulses *within* a click come from the bent horn, a pair of travelling waves in the head.

use super::types::{CallDef, CallKey, CreatureDef, CreatureGroup, CreatureSim, Curve, GateTimes, ParamDef};
use crate::airway::network::{AirwayNetwork, Tube, tiny};
use crate::math::{PI, TAU, exp, js_round, sqrt};
use crate::sources::valves::ClickTrain;

const LENGTH: usize = 0;
const RATE: usize = 1;
const PRESSURE: usize = 2;
const BRIGHT: usize = 3;
const REFLECTIVITY: usize = 4;
const OCEAN: usize = 5;

const MAX_BODY: f64 = 18.0;

/// One leg takes half the inter-pulse interval. Take the small root of Gordon (1991),
/// body_m = 4.833 + 1.453 IPI_ms − 0.001 IPI_ms², then convert to seconds.
fn leg_seconds(body_m: f64) -> f64 {
    let d = body_m - 4.833;
    let ipi_ms = 2.0 * d / (1.453 + sqrt(1.453 * 1.453 - 0.004 * d));
    ipi_ms / 2000.0
}

/// A travelling wave. Moving the read tap changes length without resizing the line.
struct Delay {
    samples: Vec<f64>,
    pos: usize,
}

impl Delay {
    fn new(n: usize) -> Self {
        Self { samples: vec![0.0; n.max(1)], pos: 0 }
    }

    fn index(&self, n: usize) -> usize {
        if self.pos >= n { self.pos - n } else { self.samples.len() + self.pos - n }
    }

    fn read(&self, n: usize) -> f64 {
        self.samples[self.index(n)]
    }

    fn clear_extension(&mut self, old: usize, new: usize) {
        // The old tap is still in flight. Anything older has already been read.
        for n in old + 1..=new {
            let i = self.index(n);
            self.samples[i] = 0.0;
        }
    }

    fn push(&mut self, mut x: f64) {
        tiny(&mut x);
        self.samples[self.pos] = x;
        self.pos += 1;
        if self.pos == self.samples.len() {
            self.pos = 0;
        }
    }

    /// Schroeder all-pass. Cascading short, unequal paths scatters the underwater tail.
    fn diffuse(&mut self, x: f64) -> f64 {
        let y = self.samples[self.pos] - 0.65 * x;
        self.push(x + 0.65 * y);
        y
    }
}

pub struct SpermWhale {
    fs: f64,
    lips: ClickTrain,
    pressure: f64,
    reserve: f64,
    refill: f64,
    flow: f64,
    strike: Option<f64>,
    phase: f64,
    step: f64,
    gate: f64,
    spermaceti: Delay,
    junk: Delay,
    leg_seconds: f64,
    travel: usize,
    distal: f64,
    transmit: f64,
    ocean: f64,
    low: f64,
    loss: f64,
    scatter: [Delay; 3],
    lips_peak: f64,
    junk_peak: f64,
}

fn create(fs: f64) -> Box<dyn CreatureSim> {
    let n = (fs * leg_seconds(MAX_BODY)).ceil() as usize;
    Box::new(SpermWhale {
        fs,
        lips: ClickTrain::new(fs),
        pressure: 0.0,
        reserve: 1.0,
        refill: 1.0 - exp(-1.0 / (0.012 * fs)),
        flow: 0.0,
        strike: None,
        phase: 0.0,
        step: 0.0,
        gate: 0.0,
        spermaceti: Delay::new(n),
        junk: Delay::new(n),
        leg_seconds: 0.0,
        travel: n,
        distal: 0.0,
        transmit: 0.0,
        ocean: 0.0,
        low: 0.0,
        loss: 1.0 - exp(-TAU * 3600.0 / fs),
        scatter: [0.0037, 0.0083, 0.0137].map(|s| Delay::new(js_round(fs * s) as usize)),
        lips_peak: 0.0,
        junk_peak: 0.0,
    })
}

impl SpermWhale {
    fn snap(&mut self, amount: f64) {
        // Latch the length at the snap. Moving a tap every control step can jump right over
        // a sub-ms pulse in flight. Even at 100 clicks/s the first round trip fits.
        let travel = (js_round(self.fs * self.leg_seconds) as usize).max(1);
        if travel > self.travel {
            self.spermaceti.clear_extension(self.travel, travel);
            self.junk.clear_extension(self.travel, travel);
        }
        self.travel = travel;
        self.lips.click(0.0, amount);
    }
}

impl CreatureSim for SpermWhale {
    // The oil-filled horn has its own waveguide. The airway solver uses air's sound speed.
    fn net(&self) -> Option<&AirwayNetwork> {
        None
    }
    fn net_mut(&mut self) -> Option<&mut AirwayNetwork> {
        None
    }
    fn tubes(&self) -> &[(&'static str, Tube)] {
        &[]
    }
    fn gain(&self) -> f64 {
        1.2
    }
    fn trigger(&mut self, _event: usize, amount: f64) {
        self.strike = Some(amount);
    }
    fn control(&mut self, p: &[f64], gate: f64, dt: f64) {
        self.leg_seconds = leg_seconds(p[LENGTH]);
        self.distal = 0.9 * p[REFLECTIVITY];
        self.transmit = sqrt(1.0 - self.distal * self.distal);
        self.ocean = p[OCEAN];
        self.pressure = p[PRESSURE];
        self.lips.width = (0.00026 - 0.00016 * p[BRIGHT]).max(3.0 / self.fs);
        self.step = p[RATE] / self.fs;
        // A call always starts with a snap, even over a held key. A simultaneous key press
        // and call must open the valve only once.
        let attack = (gate > 0.01 && self.gate <= 0.01).then_some(gate);
        if let Some(amount) = self.strike.take().or(attack) {
            self.snap(amount);
            self.phase = 0.0;
        }
        self.gate = gate;
        let decay = exp(-dt / 0.045);
        self.lips_peak *= decay;
        self.junk_peak *= decay;
    }
    #[inline]
    fn sample(&mut self) -> f64 {
        if self.gate > 0.01 {
            self.phase += self.step;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                self.snap(self.gate);
            }
        }
        // ClickTrain supplies just the valve aperture. Flow through the phonic ("monkey")
        // lips scales with sqrt(Δp). The right nasal passage recycles air between snaps.
        let aperture = self.lips.next();
        let flow = aperture * sqrt(self.pressure * self.reserve);
        self.reserve += self.refill * (1.0 - self.reserve);
        self.reserve = (self.reserve - 3800.0 * flow / self.fs).max(0.0);
        // Radiated pressure follows the rate of change of flow. Normalise by snap width.
        let snap = (flow - self.flow) * (self.fs * self.lips.width / PI);
        self.flow = flow;

        // Both air sacs invert pressure. P0 leaks directly out of the nose. The rest travels
        // back to the frontal sac, then forward through the junk. At the distal sac part
        // radiates (P1, P2, …) and part sets off on another round trip.
        let back = self.spermaceti.read(self.travel);
        let front = self.junk.read(self.travel);
        self.junk.push(-0.92 * back);
        self.spermaceti.push(0.94 * snap - self.distal * front);
        let radiated = self.transmit * front;
        self.lips_peak = self.lips_peak.max(flow.abs());
        self.junk_peak = self.junk_peak.max(radiated.abs());
        let direct = 0.34 * snap + radiated;

        self.low += self.loss * (direct - self.low);
        let mut tail = self.low;
        for path in &mut self.scatter {
            tail = path.diffuse(tail);
        }
        direct + self.ocean * (self.low - direct + 0.32 * tail)
    }
    fn flush_tiny(&mut self) {
        tiny(&mut self.low);
        tiny(&mut self.lips_peak);
        tiny(&mut self.junk_peak);
    }
    fn source_state(&self, out: &mut Vec<(&'static str, f64)>) {
        out.clear();
        out.push(("lips", self.lips_peak.min(1.0)));
        out.push(("junk", self.junk_peak.min(1.0)));
    }
}

fn clicks(intervals: &[f64]) -> Vec<CallKey> {
    // Hand the tempo back to the player after the last click. A held breath would otherwise
    // add a regular train of its own between the coda's clicks.
    let mut keys = vec![CallKey::new(0.0, &[("clickRate", 0.0), ("!click", 1.0)])];
    let mut t = 0.0;
    for &interval in intervals {
        t += interval;
        keys.push(CallKey::new(t, &[("!click", 1.0)]));
    }
    keys
}

pub fn def() -> CreatureDef {
    let k = CallKey::new;
    let coda = |name, hint, intervals: &[f64]| CallDef::new(name, name, hint, None, clicks(intervals));
    let mut usual = clicks(&[0.7; 5]);
    usual.push(k(4.0, &[])); // listen after the last click
    CreatureDef {
        id: "spermwhale",
        name: "Sperm whale",
        latin: "Physeter macrocephalus",
        group: CreatureGroup::Marine,
        blurb: "Phonic lips snap in the nose. Each click rings between two air sacs, with wider gaps between pulses in a longer head.",
        role: "Percussive knocks, coda rhythms and accelerating buzzes",
        oversample: 2,
        min_rate: None,
        gate_times: Some(GateTimes { attack: 0.0001, release: 0.0001 }),
        params: vec![
            ParamDef::new("bodyLength", "Body length", 8.0, MAX_BODY, 12.0).unit("m").digits(1),
            ParamDef::new("clickRate", "Click rate", 0.0, 100.0, 3.0).unit("Hz").digits(1).smooth(0.001),
            ParamDef::new("pressure", "Lip pressure", 0.0, 1.0, 0.85),
            ParamDef::new("bright", "Brightness", 0.0, 1.0, 0.7),
            ParamDef::new("reflectivity", "Sac reflectivity", 0.0, 1.0, 0.62),
            ParamDef::new("ocean", "Ocean", 0.0, 1.0, 0.25),
        ],
        calls: vec![
            // Median of each inter-click interval by CodaType, in seconds rounded to 1 ms.
            // Project-CETI/sw-combinatoriality, data/DominicaCodas.csv (8,719 codas),
            // Sharma et al. (2024), doi:10.1038/s41467-024-47221-8.
            coda("1+1+3", "EC1 clan identity coda. Median gaps from 3,589 Dominica codas (Sharma et al., 2024)", &[0.381, 0.363, 0.179, 0.168]),
            coda("5R1", "Five quick clicks. Median gaps from 1,510 Dominica codas (Sharma et al., 2024)", &[0.094, 0.092, 0.074, 0.068]),
            coda("5R3", "EC2 clan identity coda. Median gaps from 642 Dominica codas (Sharma et al., 2024)", &[0.280, 0.280, 0.286, 0.294]),
            coda("4R2", "Four evenly spaced clicks. Median gaps from 340 Dominica codas (Sharma et al., 2024)", &[0.328, 0.319, 0.314]),
            coda("4D", "Four clicks getting closer together. Median gaps from 219 Dominica codas (Sharma et al., 2024)", &[0.250, 0.159, 0.110]),
            coda("7D1", "Seven clicks speeding up. Median gaps from 177 Dominica codas (Sharma et al., 2024)", &[0.410, 0.217, 0.184, 0.160, 0.125, 0.118]),
            coda("8i", "Eight rapid clicks. Median gaps from 178 Dominica codas (Sharma et al., 2024)", &[0.042, 0.048, 0.050, 0.049, 0.048, 0.049, 0.059]),
            CallDef::new(
                "creak", "Creak", "A buzz closing in on prey", None,
                vec![k(0.0, &[("!click", 1.0), ("gate", 1.0), ("clickRate", 20.0)]), k(1.5, &[("clickRate", 100.0)]), k(1.5, &[("gate", 0.0)]).curve(Curve::Step)],
            ),
            CallDef::new("usual", "Usual clicks", "Echolocation every 0.7 seconds", None, usual),
        ],
        events: vec!["click"],
        create,
    }
    .resolved()
}
