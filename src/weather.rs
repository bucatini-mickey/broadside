//! The weather over the sea: the wind (ENV-01, ENV-08), and the squalls that come
//! down it (ENV-04, in `squall`). The fog that comes down it is in `fog` (ENV-22).
//!
//! The wind is no longer a constant vector. It is a function of the game's seed
//! and the time (the same seed gives the same wind at the same minute, so tests
//! and benches repeat), with three motions laid over each other:
//!
//! - **drift** (ENV-01): its direction swings a few degrees either way, slowly
//!   over about five minutes and quickly over about one, and its strength rises
//!   and falls by up to a seventh over about seven, around the wind the scenario
//!   set (the wind at the start is exactly that wind);
//! - **shifts as weather passes** (ENV-08): now and then (the first between 8 and
//!   25 minutes in, then every 35 to 110 minutes) the wind comes round by one and
//!   a half to four points over 6 to 15 minutes, mostly veering (going round with
//!   the sun), sometimes backing, freshening or moderating as it does; afterwards
//!   it eases back toward its old quarter over hours, so that a day's wind keeps
//!   to its quarter rather than wandering round the compass;
//! - **puffs and lulls**: patches about 400 m across, each lasting about 40 s,
//!   carried downwind by the wind, so that ships a few cables apart feel
//!   different winds and a puff to windward comes down on you; a puff comes in a
//!   little veered and a lull a little backed, as they do.
//!
//! Over all of them comes a **squall** now and then ([`Weather::squalls`]), with a
//! wind of its own.
//!
//! [`Game::wind`](crate::game::Game::wind) is the general wind (drift and shifts,
//! no puffs or squalls): the sea is raised by it, shot flies in it and captains plan
//! by it. Each ship sails on the wind where she is ([`Weather::at`], puffs, squalls and all), and
//! powder smoke drifts on the wind where it hangs. The status strip and the log
//! say what it is doing, in the officer of the watch's words.
//!
//! Cheap: the general wind is a handful of noise lookups and a sum over the
//! shifts so far, once a tick; the wind at a place is two more lookups.
//!
//! Not to be confused with `tachyon::weather::Weather`, the gusting wind inside
//! one scene (a ship's deck, for her smoke), which `Craft::step` sets from the
//! wind she feels. Nothing here is naval but the words: a wind as a function of
//! seed, time and place belongs in Tachyon (noted in `docs/STATUS.md`). Not yet:
//! a wind that differs from region to region (ENV-02), wind shadow (ENV-05), the
//! land and sea breezes (ENV-06).

use crate::screen::{beaufort, points};
use crate::ship::wrap;
use crate::squall::Squalls;
use std::f32::consts::TAU;
use tachyon::noise::value2;
use tachyon::prelude::Rgb;
use tachyon::rng::{hash3, Rng};

/// The wind's direction wanders: (seconds between swings, the most it swings either way, degrees).
pub const WANDER: [(f64, f32); 2] = [(300.0, 7.0), (80.0, 2.5)];
/// Its strength rises and falls: (seconds between swings, the most it changes, a fraction).
pub const BREATHE: (f64, f32) = (420.0, 0.15);
/// Puffs and lulls: about this many metres across, each lasting about this many seconds.
pub const PUFF_SIZE: f32 = 400.0;
pub const PUFF_LIFE: f64 = 40.0;
/// At its strongest a puff adds this much to the breeze (a lull takes it away), and comes in
/// this many degrees veered (a lull backed).
pub const PUFF: f32 = 0.22;
pub const PUFF_VEER: f32 = 5.0;
/// When the first shift comes (minutes after the start, from and to), and the next after one is over.
pub const FIRST: (f64, f64) = (8.0, 25.0);
pub const BETWEEN: (f64, f64) = (35.0, 110.0);
/// How long a shift takes to come round (minutes), and how far it turns the wind (degrees).
pub const SPAN: (f64, f64) = (6.0, 15.0);
pub const TURN: (f32, f32) = (15.0, 45.0);
/// The chance a shift veers rather than backs, unless the wind is already far round.
pub const VEERS: f32 = 0.7;
/// After a shift has come round, the wind eases back toward its old quarter over this many seconds.
pub const RELAX: f64 = 2.5 * 3600.0;
/// The shifts are planned this far ahead of the clock (seconds).
const PLAN_AHEAD: f64 = 6.0 * 3600.0;
/// The trend is judged over the last few minutes (seconds): so many degrees round is "veering" or
/// "backing", so much change in strength (a fraction) "freshening" or "moderating".
pub const TREND: f64 = 240.0;
pub const TURNING: f32 = 8.0;
pub const GROWING: f32 = 0.10;
/// A puff or a lull is said when the wind at her is this much above or below the breeze.
pub const PUFF_SAID: f32 = 0.08;
/// The colour the weather is written in, in the strip and the log.
pub const SKY: Rgb = Rgb(160, 196, 226);

/// Beaufort's scale (1805-06): the upper bound of each force (m/s) and its words.
pub const BEAUFORT: [(f32, &str); 13] = [
    (0.5, "calm"),
    (1.6, "light air"),
    (3.4, "light breeze"),
    (5.5, "gentle breeze"),
    (8.0, "moderate breeze"),
    (10.8, "fresh breeze"),
    (13.9, "strong breeze"),
    (17.2, "near gale"),
    (20.8, "gale"),
    (24.5, "strong gale"),
    (28.5, "storm"),
    (32.7, "violent storm"),
    (f32::INFINITY, "hurricane"),
];

/// Beaufort's force for a wind of `ms` metres a second (0 calm .. 12 hurricane).
pub fn force(ms: f32) -> u8 {
    BEAUFORT.iter().position(|(v, _)| ms < *v).unwrap_or(12) as u8
}

/// Whence a wind blows (m/s, the way it blows; x east, y south), as a compass bearing in radians.
pub fn from_of(wind: (f32, f32)) -> f32 {
    (-wind.0).atan2(wind.1).rem_euclid(TAU)
}

/// The wind (m/s, the way it blows) that blows from compass bearing `from` (radians) at `speed`.
pub fn vector(from: f32, speed: f32) -> (f32, f32) {
    let (s, c) = from.sin_cos();
    (-s * speed, c * speed)
}

/// Game seconds as the ship's clock has them: "10:14".
pub fn clock(t: f64) -> String {
    let m = (t / 60.0).floor() as i64;
    format!("{:02}:{:02}", (m / 60).rem_euclid(24), m.rem_euclid(60))
}

/// A change of wind as weather passes (ENV-08).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    /// When the wind begins to come round (game seconds), and how long it takes (s).
    pub start: f64,
    pub span: f64,
    /// How far it comes round (radians): + veering (clockwise, with the sun), - backing.
    pub turn: f32,
    /// What it does to the strength of the breeze: the log of the factor (+ freshening).
    pub gain: f32,
}

impl Shift {
    pub fn end(&self) -> f64 {
        self.start + self.span
    }

    /// How much of it is felt at `t`, 0..1: nothing before it, coming round smoothly over its
    /// span, then easing away over hours as the wind goes back toward its old quarter.
    pub fn weight(&self, t: f64) -> f32 {
        if t <= self.start {
            return 0.0;
        }
        let u = ((t - self.start) / self.span).min(1.0) as f32;
        let ramp = u * u * (3.0 - 2.0 * u);
        ramp * (-(t - self.end()).max(0.0) / RELAX).exp() as f32
    }

    /// "veering three points over 9 minutes, freshening", for the bench and the log.
    pub fn words(&self) -> String {
        let pts = (self.turn.abs() / (TAU / 32.0)).round() as u32;
        let how = if self.turn > 0.0 { "veering" } else { "backing" };
        let strength = if self.gain > 0.05 {
            ", freshening"
        } else if self.gain < -0.05 {
            ", moderating"
        } else {
            ""
        };
        format!("{how} {} over {:.0} minutes{strength}", count_points(pts), self.span / 60.0)
    }
}

/// "a point", "two points", ...
fn count_points(n: u32) -> String {
    const WORDS: [&str; 9] = ["no points", "a point", "two points", "three points", "four points", "five points", "six points", "seven points", "eight points"];
    WORDS.get(n as usize).map(|s| s.to_string()).unwrap_or_else(|| format!("{n} points"))
}

/// The weather over the sea: the wind as it drifts, gusts and comes round.
#[derive(Clone, Debug)]
pub struct Weather {
    seed: u32,
    rng: Rng,
    /// When the scenario began (game seconds): the wind then is the wind it set.
    pub t0: f64,
    /// The wind the scenario set: whence it blows (compass radians) and how hard (m/s).
    pub from0: f32,
    pub speed0: f32,
    /// The shifts so far and those to come, in order (planned a few hours ahead of the clock).
    pub shifts: Vec<Shift>,
    /// Held steady: no drift, no shifts, no puffs (for a test or a scenario that wants it so).
    pub steady: bool,
    /// The time last stepped to, and the general wind then: the way it blows (m/s), whence it
    /// blows (compass radians) and its speed (m/s).
    pub now: f64,
    pub wind: (f32, f32),
    pub from: f32,
    pub speed: f32,
    /// The squalls over the scene, whose wind is part of the wind at a place (ENV-04).
    pub squalls: Squalls,
    /// How far the pattern of puffs has been carried downwind since the start (m).
    drift: (f32, f32),
    /// The force the officer of the watch last gave for it, and when.
    told_force: u8,
    told_at: f64,
}

impl Weather {
    /// The weather for a game of `seed`, beginning at `t0` (game seconds) with `wind` (m/s, the
    /// way it blows), which drifts, gusts and comes round from then on, and brings squalls.
    pub fn new(seed: u64, wind: (f32, f32), t0: f64) -> Weather {
        let mut w = Weather::steady(wind, t0);
        w.steady = false;
        w.squalls = Squalls::new(seed, t0);
        w.seed = hash3(seed as i32, (seed >> 32) as i32, 0x57EA, 0xB10D_5EED);
        w.rng = Rng::new(seed ^ 0x5EA5_0FA1_D50B_1E00);
        w.plan(t0 + PLAN_AHEAD);
        w
    }

    /// A wind that never changes, as the game had before (ENV-01 left as it was), with no squalls
    /// but what is laid.
    pub fn steady(wind: (f32, f32), t0: f64) -> Weather {
        let (from, speed) = (from_of(wind), wind.0.hypot(wind.1));
        Weather {
            seed: 0,
            rng: Rng::new(0),
            t0,
            from0: from,
            speed0: speed,
            shifts: Vec::new(),
            steady: true,
            now: t0,
            wind,
            from,
            speed,
            squalls: Squalls::none(),
            drift: (0.0, 0.0),
            told_force: force(speed),
            told_at: t0,
        }
    }

    /// Plan the shifts until one begins after `until`. Each is drawn in turn from the weather's
    /// own dice, so the list is the same however far ahead it is made.
    fn plan(&mut self, until: f64) {
        while self.shifts.last().is_none_or(|s| s.start < until) {
            let r = &mut self.rng;
            let start = match self.shifts.last() {
                None => self.t0 + 60.0 * (FIRST.0 + (FIRST.1 - FIRST.0) * r.f32() as f64),
                Some(s) => s.end() + 60.0 * (BETWEEN.0 + (BETWEEN.1 - BETWEEN.0) * r.f32() as f64),
            };
            let span = 60.0 * (SPAN.0 + (SPAN.1 - SPAN.0) * r.f32() as f64);
            let size = (TURN.0 + (TURN.1 - TURN.0) * r.f32()).to_radians();
            let veer_roll = r.f32();
            let gain_size = 0.28 * r.f32();
            let gain_roll = r.f32();
            // Where the shifts before have left it by then: one far round goes back the other way,
            // and a breeze already much freshened moderates.
            let (mut off, mut lift) = (0.0f32, 0.0f32);
            for s in &self.shifts {
                let w = s.weight(start);
                off += s.turn * w;
                lift += s.gain * w;
            }
            let veers = if off > 35f32.to_radians() {
                0.15
            } else if off < -35f32.to_radians() {
                0.9
            } else {
                VEERS
            };
            let turn = if veer_roll < veers { size } else { -size };
            let gain = if lift > 0.2 || (lift >= -0.2 && gain_roll < 0.5) { -gain_size } else { gain_size };
            self.shifts.push(Shift { start, span, turn, gain });
        }
    }

    /// Smooth noise in time on one lane, -1..1, swinging about once in `period` seconds; nothing at
    /// the start (the wind then is the wind the scenario set), and free of the start a few swings on.
    fn swing(&self, t: f64, period: f64, lane: f32) -> f32 {
        let n = |t: f64| value2(self.seed, ((t - self.t0) / period) as f32, lane) * 2.0 - 1.0;
        n(t) - n(self.t0) * (-(t - self.t0).max(0.0) / period).exp() as f32
    }

    /// The general wind at time `t` (game seconds, from the start on): whence it blows (compass
    /// radians) and its speed (m/s). Drift and shifts; no puffs.
    pub fn from_and_speed(&self, t: f64) -> (f32, f32) {
        if self.steady {
            return (self.from0, self.speed0);
        }
        let (mut turn, mut gain) = (0.0f32, 0.0f32);
        for s in self.shifts.iter().take_while(|s| s.start < t) {
            let w = s.weight(t);
            turn += s.turn * w;
            gain += s.gain * w;
        }
        let wander: f32 = WANDER.iter().enumerate().map(|(k, &(period, deg))| self.swing(t, period, 3.0 + 4.0 * k as f32) * deg.to_radians()).sum();
        let breathe = self.swing(t, BREATHE.0, 11.0) * BREATHE.1;
        ((self.from0 + turn + wander).rem_euclid(TAU), (self.speed0 * gain.exp() * (1.0 + breathe)).max(0.0))
    }

    /// The general wind at time `t` (m/s, the way it blows).
    pub fn general(&self, t: f64) -> (f32, f32) {
        let (from, speed) = self.from_and_speed(t);
        vector(from, speed)
    }

    /// Move the weather on to time `t`, `dt` seconds after the last step: the general wind then,
    /// the puffs carried downwind on it, and the squalls as they travel.
    pub fn step(&mut self, t: f64, dt: f32) {
        self.squalls.step(dt);
        if self.steady {
            self.now = t;
            return;
        }
        if self.shifts.last().is_none_or(|s| s.start < t + PLAN_AHEAD / 2.0) {
            self.plan(t + PLAN_AHEAD);
        }
        self.now = t;
        (self.from, self.speed) = self.from_and_speed(t);
        self.wind = vector(self.from, self.speed);
        self.drift.0 += self.wind.0 * dt;
        self.drift.1 += self.wind.1 * dt;
    }

    /// Puff (+) or lull (-) at a place now, -1..1: patches carried downwind, each living a short while.
    pub fn puff(&self, x: f32, y: f32) -> f32 {
        if self.steady {
            return 0.0;
        }
        let (px, py) = ((x - self.drift.0) / PUFF_SIZE, (y - self.drift.1) / PUFF_SIZE);
        let age = (self.now - self.t0) / PUFF_LIFE;
        let k = age.floor();
        let f = (age - k) as f32;
        let f = f * f * (3.0 - 2.0 * f);
        let lattice = |k: f64| hash3(k as i32, 0x0B0F, 0, self.seed);
        let (a, b) = (value2(lattice(k), px, py), value2(lattice(k + 1.0), px, py));
        (a + (b - a) * f) * 2.0 - 1.0
    }

    /// In unsettled air a squall gathers now and then to windward of `you` (ENV-04).
    pub fn brew(&mut self, you: (f32, f32)) {
        self.squalls.brew(self.now, self.wind, you);
    }

    /// The wind at a place now (m/s, the way it blows): the general wind with the puff or lull there,
    /// and the squall over it if there is one.
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let air = if self.steady {
            self.wind
        } else {
            let p = self.puff(x, y);
            vector(self.from + p * PUFF_VEER.to_radians(), self.speed * (1.0 + p * PUFF))
        };
        self.squalls.wind(air, x, y)
    }

    /// How the general wind has changed over the last few minutes ([`TREND`]): how far it has come
    /// round (radians, + veered) and the factor on its strength.
    pub fn trend(&self) -> (f32, f32) {
        if self.steady {
            return (0.0, 1.0);
        }
        let (from, speed) = self.from_and_speed((self.now - TREND).max(self.t0));
        (wrap(self.from - from), self.speed / speed.max(0.1))
    }

    /// What it is doing, in a word or two: "veering", "freshening"; none when it holds steady.
    /// While weather is passing and the wind coming round (after the first tenth of the shift and
    /// before the last twentieth), it is veering or backing as the shift goes, whatever the
    /// minutes' swing does meanwhile (so the strip and the log agree); otherwise it is said to
    /// veer or back when it has come round [`TURNING`] degrees in the last few minutes.
    pub fn trend_words(&self) -> Vec<&'static str> {
        let (turned, grown) = self.trend();
        let mut out = Vec::new();
        let passing = self.shifting().filter(|s| (0.1..0.95).contains(&((self.now - s.start) / s.span)));
        if let Some(s) = passing {
            out.push(if s.turn > 0.0 { "veering" } else { "backing" });
        } else if turned >= TURNING.to_radians() {
            out.push("veering");
        } else if turned <= -TURNING.to_radians() {
            out.push("backing");
        }
        if grown >= 1.0 + GROWING {
            out.push("freshening");
        } else if grown <= 1.0 - GROWING {
            out.push("moderating");
        }
        out
    }

    /// The weather as the status strip has it, given the wind `here` (at her): "wind S by W,
    /// force 5, veering; a puff".
    pub fn words(&self, here: (f32, f32)) -> String {
        let mut s = format!("wind {}, force {}", points(self.from), force(self.speed));
        for w in self.trend_words() {
            s += ", ";
            s += w;
        }
        let at = here.0.hypot(here.1) / self.speed.max(0.1) - 1.0;
        if at >= PUFF_SAID {
            s += "; a puff";
        } else if at <= -PUFF_SAID {
            s += "; a lull";
        }
        s
    }

    /// The shift under way now, if one is coming round.
    pub fn shifting(&self) -> Option<&Shift> {
        self.shifts.iter().find(|s| s.start <= self.now && self.now < s.end())
    }

    /// The shifts that have begun by now.
    pub fn begun(&self) -> impl Iterator<Item = &Shift> {
        self.shifts.iter().take_while(move |s| s.start <= self.now)
    }

    /// What the officer of the watch reports of the wind since the last step (`dt` s ago): a shift
    /// half way round and come round (ENV-08), and the breeze gone into another of Beaufort's
    /// forces and stayed there a while.
    pub fn news(&mut self, dt: f32) -> Vec<String> {
        let mut out = Vec::new();
        if self.steady {
            return out;
        }
        let (now, before) = (self.now, self.now - dt as f64);
        let mut come_round = false;
        for s in self.shifts.iter().take_while(|s| s.start <= now) {
            let mid = s.start + 0.5 * s.span;
            if before < mid && mid <= now {
                let how = if s.turn > 0.0 { "veering" } else { "backing" };
                out.push(format!("The wind is {how}: {} now, and still coming round.", points(self.from)));
            }
            if before < s.end() && s.end() <= now {
                let turned = wrap(self.from - self.from_and_speed(s.start).0);
                let pts = (turned.abs() / (TAU / 32.0)).round() as u32;
                let how = if turned > 0.0 { "veered" } else { "backed" };
                let blow = beaufort(self.speed);
                out.push(if pts == 0 {
                    format!("The wind has settled at {}: a {blow}.", points(self.from))
                } else {
                    format!("The wind has {how} {}, to {}: a {blow}.", count_points(pts), points(self.from))
                });
                come_round = true;
            }
        }
        // The strength: given with a shift once it has come round (not while it is coming round);
        // otherwise said once the breeze is well into another force (clear of its edges by a tenth),
        // and not within ten minutes of the last time it was said.
        let f = force(self.speed);
        if come_round {
            self.told_force = f;
            self.told_at = now;
            return out;
        }
        let clear = force(self.speed * 0.9) == f && force(self.speed * 1.1) == f;
        if f != self.told_force && clear && now - self.told_at >= 600.0 && self.shifting().is_none() {
            let how = if f > self.told_force { "freshens" } else { "moderates" };
            out.push(format!("The wind {how}: a {} (force {f}).", beaufort(self.speed)));
            self.told_force = f;
            self.told_at = now;
        }
        out
    }
}
