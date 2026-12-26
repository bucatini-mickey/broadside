//! Fog (ENV-22): banks of it that come down on the wind, and the mist they
//! gather in.
//!
//! Everything here is in the terms a forecaster uses: how far one can see.
//! Koschmieder's law ties that to the air itself: where a dark hull is just lost
//! against the sky at `v` metres, light loses `3.912 / v` of itself a metre
//! ([`sigma`]). A clear day is 25 km, mist a few miles, fog less than one, and
//! the heart of a thick bank fifty to two hundred metres.
//!
//! **A bank** ([`Bank`], after the legacy `FogBank`) is a ragged ellipse lying
//! across the wind, thick in its heart and thinning over its outer third. Its
//! top is a dozen to forty metres above the sea and lower toward its edges, so
//! the mastheads of a big ship stand out of a low one. It is air, and goes down
//! the wind, a little slower than the wind blows ([`DRIFT`]). For the sight
//! model it is a set of [`Murk`]s, discs 230 m across laid over the ellipse and
//! carried with it ([`Fog::murks`], made anew every step). Everybody who looks
//! (lookouts, the glass and the eye, a midshipman reading flags, a gun captain
//! finding his mark) looks through those discs, and they are what is drawn: what
//! you see is what hides.
//!
//! **When it comes** (`docs/legacy/09` s6): fog wants a damp quarter and a light
//! air, and a breeze tears it. Damp comes and goes over hours, from the game's
//! seed ([`Fog::damp`]); while it is damp and blows less than fourteen knots
//! ([`TORN_OVER`]) mist gathers and banks form to windward of your ship now and
//! then ([`BETWEEN`]). The scenarios begin in a fresh breeze, which is too much
//! for fog, so it comes seldom and only once the wind has moderated; the fog
//! scenario begins in a light one with a bank already coming down.
//!
//! Nothing here is naval but the words: a bank as a seeded set of moving murks,
//! and how much light gets through murks along a line ([`through`]), belong in
//! Tachyon beside `sight` (noted in `docs/STATUS.md`, not built there). The rain
//! under a squall is made of the same discs ([`crate::squall`]). Not yet:
//! fog that differs from quarter to quarter (it wants the wind field, ENV-02),
//! the sun burning it off, bells and guns heard in it.

use crate::glass::range_words;
use crate::screen::points;
use std::f32::consts::{PI, TAU};
use tachyon::ballistics::V3;
use tachyon::noise::value2;
use tachyon::rng::{hash3, Rng};
use tachyon::sight::Murk;

/// Koschmieder's constant: contrast falls to a fiftieth over the visibility.
pub const KOSCHMIEDER: f32 = 3.912;
/// How far one sees on a clear day (m).
pub const CLEAR: f32 = 25_000.0;
/// Mist takes at most this part of that away (the legacy figure).
const MIST_TAKES: f32 = 0.85;
/// Mist gathers and clears over about this many seconds.
const MIST_SECS: f32 = 240.0;

/// A bank goes down the wind at this part of its speed: the air near the sea is slower than the
/// air aloft, and a bank wastes at its lee edge as fast as it makes at its weather one.
pub const DRIFT: f32 = 0.8;
/// The breeze (m/s, fourteen knots) that is too much for fog: over it banks are torn, under it they lie.
pub const TORN_OVER: f32 = 7.2;
/// Damp comes and goes over about this many seconds, and over this (0..1) the quarter holds fog.
pub const DAMP_SECS: f64 = 2.5 * 3600.0;
pub const DAMP: f32 = 0.68;
/// While fog can form, a bank forms every so many minutes (from, to).
pub const BETWEEN: (f64, f64) = (10.0, 22.0);
/// A bank takes this long to form (s), and this long to waste away once the damp has gone.
const FORMS: f32 = 180.0;
const WASTES: f32 = 1800.0;
/// Banks this far from you (m) are out of the scene.
const FORGET: f32 = 8000.0;

/// The outer part of a bank over which it thins.
const EDGE: f32 = 0.35;
/// The discs a bank is made of: how far apart, and their radius (m): enough that nudged a little off
/// their places they still leave no hole between them.
const APART: f32 = 160.0;
const DISC: f32 = 115.0;
const NUDGE: f32 = 0.24;
/// How many of those discs lie over any one place, on the average (their area over the area each has to itself).
const LAP: f32 = PI * DISC * DISC / (0.866 * APART * APART);

/// You are in fog when you see less than a kilometre (the forecaster's line), and clear of it when
/// you see half as far again.
pub const IN_FOG: f32 = 1000.0;
const OUT_OF_FOG: f32 = 1500.0;
/// Thick fog: a cable or so (m).
const THICK: f32 = 200.0;
/// A bank is reported and shown in the strip within this distance (m).
pub const REPORTED: f32 = 3000.0;

/// What the air takes from the light a metre, where one sees `visibility` metres.
#[inline]
pub fn sigma(visibility: f32) -> f32 {
    KOSCHMIEDER / visibility.max(1.0)
}

/// How much murk the straight line from `a` to `b` passes through (heights above the sea): the
/// extinction along it, 0 for none, 3.9 for as much as hides a dark hull. A line that goes over a
/// murk's top is not in it there.
pub fn depth<'a>(murks: impl IntoIterator<Item = &'a Murk>, a: V3, b: V3) -> f32 {
    let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let len = dx.hypot(dy).max(0.01);
    murks.into_iter().filter_map(|m| chord(m, a, (dx / len, dy / len), dz / len, len).map(|(lo, hi)| sigma(m.visibility) * (hi - lo))).sum()
}

/// How much of the light gets through that: 1 all of it, 0 none.
pub fn through<'a>(murks: impl IntoIterator<Item = &'a Murk>, a: V3, b: V3) -> f32 {
    (-depth(murks, a, b)).exp()
}

/// How thick the murk is at a place, for drawing it: what it takes from the light a metre. The same
/// discs that hide, each softened toward its rim so that no rims show (heaped so, and laid as far
/// apart as a bank's are, they add up level to a few parts in a hundred).
pub fn thickness(murks: &[Murk], x: f32, y: f32) -> f32 {
    const SOFT: f32 = 0.7 * APART / DISC;
    murks
        .iter()
        .filter_map(|m| {
            let soft = SOFT * m.radius;
            let q = ((m.x - x).powi(2) + (m.y - y).powi(2)) / (soft * soft);
            (q < 1.0).then(|| 2.0 / (SOFT * SOFT) * (1.0 - q) * sigma(m.visibility))
        })
        .sum()
}

/// How far one sees along a compass bearing from an eye (height above the sea) before a dark hull is
/// lost, through these murks and air in which one sees `far` metres (m).
pub fn reach(murks: &[Murk], far: f32, eye: V3, bearing: f32) -> f32 {
    let dir = (bearing.sin(), -bearing.cos());
    let hits: Vec<(f32, f32, f32)> = murks.iter().filter_map(|m| chord(m, eye, dir, 0.0, far).map(|(a, b)| (a, b, sigma(m.visibility)))).collect();
    if hits.is_empty() {
        return far;
    }
    let taken = |d: f32| sigma(far) * d + hits.iter().map(|&(a, b, s)| s * (b.min(d) - a).max(0.0)).sum::<f32>();
    // It only ever grows with the distance: halve the bracket.
    let (mut lo, mut hi) = (0.0, far);
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        if taken(mid) < KOSCHMIEDER { lo = mid } else { hi = mid }
    }
    hi
}

/// How far one sees all round from an eye, on the average of eight bearings (their geometric mean).
pub fn all_round(murks: &[Murk], far: f32, eye: V3) -> f32 {
    if murks.is_empty() {
        return far;
    }
    ((0..8).map(|k| reach(murks, far, eye, k as f32 * TAU / 8.0).ln()).sum::<f32>() / 8.0).exp()
}

/// The stretch of a line (metres along it, from and to) that lies inside a murk and under its top:
/// from `a`, along the unit vector `dir`, rising `climb` a metre, `len` metres long.
#[inline]
pub fn chord(m: &Murk, a: V3, dir: (f32, f32), climb: f32, len: f32) -> Option<(f32, f32)> {
    let (mx, my) = (m.x - a[0], m.y - a[1]);
    let mid = mx * dir.0 + my * dir.1;
    let off2 = mx * mx + my * my - mid * mid;
    if off2 >= m.radius * m.radius {
        return None;
    }
    let half = (m.radius * m.radius - off2).sqrt();
    let (mut lo, mut hi) = ((mid - half).max(0.0), (mid + half).min(len));
    if climb.abs() < 1e-6 {
        if a[2] > m.top {
            return None;
        }
    } else if climb > 0.0 {
        hi = hi.min((m.top - a[2]) / climb);
    } else {
        lo = lo.max((m.top - a[2]) / climb);
    }
    (hi > lo).then_some((lo, hi))
}

/// One disc of a bank: where it lies from the middle of it, how thick it is (0..1) and its top (m).
#[derive(Clone, Copy, Debug)]
struct Wisp {
    dx: f32,
    dy: f32,
    thick: f32,
    top: f32,
}

/// A bank of fog.
#[derive(Clone, Debug)]
pub struct Bank {
    /// Its middle (sea space).
    pub x: f32,
    pub y: f32,
    /// Half its length across the wind it came on, and half its depth along it (m).
    pub across: f32,
    pub along: f32,
    /// Whence it came (compass radians): its long side faces that way.
    pub from: f32,
    /// The height of its top above the sea in its heart (m).
    pub top: f32,
    /// How far one sees in its heart (m).
    pub visibility: f32,
    /// 1 as thick as it was born, 0 gone.
    pub strength: f32,
    /// It is still forming.
    forming: bool,
    /// The officer of the watch has reported it.
    pub told: bool,
    /// How big its discs are, and how far apart: 1 for fog, more for something coarser (a squall's rain).
    grain: f32,
    wisps: Vec<Wisp>,
}

impl Bank {
    /// A bank with its middle at `at`, lying across a wind from `from` (compass radians), `across`
    /// and `along` metres from its middle to its ends and to its faces, its top `top` metres up, in
    /// whose heart one sees `visibility` metres. The seed draws its ragged edge.
    pub fn new(seed: u32, at: (f32, f32), from: f32, across: f32, along: f32, top: f32, visibility: f32) -> Bank {
        Bank::of_grain(seed, at, from, across, along, top, visibility, 1.0)
    }

    /// The same made of discs `grain` times as big, and so of fewer of them.
    #[allow(clippy::too_many_arguments)]
    pub fn of_grain(seed: u32, at: (f32, f32), from: f32, across: f32, along: f32, top: f32, visibility: f32, grain: f32) -> Bank {
        // Up the wind, and along its face.
        let (up, side) = ((from.sin(), -from.cos()), (from.cos(), from.sin()));
        let wisp = 0.25 * across.max(along);
        let mut wisps = Vec::new();
        let apart = APART * grain;
        let row = apart * 0.866;
        let (rows, cols) = ((1.2 * along / row).ceil() as i32, (1.2 * across / apart).ceil() as i32);
        for j in -rows..=rows {
            for i in -cols..=cols {
                // A lattice with every disc nudged off its place, so that no pattern shows.
                let h = hash3(i, j, 0x0F06, seed);
                let nudge = |k: u32| ((h >> k) & 0xFFFF) as f32 / 65535.0 - 0.5;
                let u = (i as f32 + if j & 1 == 0 { 0.0 } else { 0.5 } + NUDGE * nudge(0)) * apart;
                let v = (j as f32 + NUDGE * nudge(16)) * row;
                // The legacy bank: an ellipse whose edge wanders in and out, thinning over its outer part.
                let q = (u / across).hypot(v / along) * (0.8 + 0.4 * value2(seed, u / wisp + 57.0, v / wisp + 91.0));
                let t = ((1.0 - q) / EDGE).clamp(0.0, 1.0);
                let thick = t * t * (3.0 - 2.0 * t);
                if thick > 0.04 {
                    wisps.push(Wisp { dx: side.0 * u + up.0 * v, dy: side.1 * u + up.1 * v, thick, top: top * (0.6 + 0.4 * thick) });
                }
            }
        }
        Bank { x: at.0, y: at.1, across, along, from, top, visibility, strength: 1.0, forming: false, told: false, grain, wisps }
    }

    /// The bank as the sight model takes it, added to `out`.
    pub(crate) fn murks(&self, out: &mut Vec<Murk>) {
        for w in &self.wisps {
            let s = sigma(self.visibility) * w.thick * self.strength / LAP;
            // Thinner than mist is not worth looking through.
            if s > sigma(6000.0) {
                out.push(Murk { x: self.x + w.dx, y: self.y + w.dy, radius: DISC * self.grain, top: w.top, visibility: KOSCHMIEDER / s });
            }
        }
    }

    /// How far off the nearest of it lies from a place (m, 0 inside it), and on what bearing (compass radians).
    pub fn nearest(&self, x: f32, y: f32) -> (f32, f32) {
        self.wisps
            .iter()
            .filter(|w| w.thick > 0.3)
            .map(|w| {
                let (dx, dy) = (self.x + w.dx - x, self.y + w.dy - y);
                ((dx.hypot(dy) - DISC * self.grain).max(0.0), dx.atan2(-dy).rem_euclid(TAU))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f32::INFINITY, 0.0))
    }

    /// Seconds until it is on a ship at `at` moving at `vel` (m/s), as things go now with the wind
    /// `wind`; none if it will not be within a quarter of an hour.
    pub fn on_her_in(&self, at: (f32, f32), vel: (f32, f32), wind: (f32, f32)) -> Option<f32> {
        let rel = (vel.0 - wind.0 * DRIFT, vel.1 - wind.1 * DRIFT);
        (0..=90).map(|k| k as f32 * 10.0).find(|t| self.nearest(at.0 + rel.0 * t, at.1 + rel.1 * t).0 <= 0.0)
    }
}

/// The fog and mist over the scene.
#[derive(Clone, Debug)]
pub struct Fog {
    seed: u32,
    rng: Rng,
    t0: f64,
    pub banks: Vec<Bank>,
    /// How far mist has gathered (0 a clear day .. 1).
    pub mist: f32,
    /// Until this time (game seconds) the quarter is damp whatever the seed says: a foggy forenoon.
    pub damp_until: f64,
    /// The quarter stays dry whatever the seed says: no mist gathers and no bank forms.
    dry: bool,
    /// The next bank forms no sooner than this.
    next: f64,
    /// Every bank as the sight model takes it.
    pub murks: Vec<Murk>,
    /// How far one sees from your ship's deck (m), on the average all round, eased over a few seconds.
    pub sees: f32,
    /// Your ship is in fog; for how long (s), and whether the officer of the watch has said so.
    pub inside: bool,
    inside_for: f32,
    said_inside: bool,
}

impl Fog {
    /// The fog of a game of `seed` that begins at `t0` (game seconds) on a clear day.
    pub fn new(seed: u64, t0: f64) -> Fog {
        Fog {
            seed: hash3(seed as i32, (seed >> 32) as i32, 0x0F06, 0xB10D_5EED),
            rng: Rng::new(seed ^ 0x0F06_BA4C_5EA5_1DE5),
            t0,
            banks: Vec::new(),
            mist: 0.0,
            damp_until: f64::MIN,
            dry: false,
            next: t0,
            murks: Vec::new(),
            sees: CLEAR,
            inside: false,
            inside_for: 0.0,
            said_inside: false,
        }
    }

    /// The fog of a day that stays clear (the tutorial).
    pub fn dry(seed: u64, t0: f64) -> Fog {
        Fog { dry: true, ..Fog::new(seed, t0) }
    }

    /// How damp the quarter is at `t` (0..1): over [`DAMP`] it holds fog.
    pub fn damp(&self, t: f64) -> f32 {
        let d = value2(self.seed, ((t - self.t0) / DAMP_SECS) as f32, 5.0);
        if self.dry {
            0.0
        } else if t < self.damp_until {
            1.0
        } else {
            d
        }
    }

    /// How thick mist would gather in air so `damp` with a wind of `speed` m/s (the legacy
    /// `fogginess`): only in a damp quarter, and the less it blows the thicker.
    pub fn gathers(damp: f32, speed: f32) -> f32 {
        ((damp - DAMP) / (1.0 - DAMP)).clamp(0.0, 1.0) * (1.0 - speed / TORN_OVER).clamp(0.0, 1.0)
    }

    /// How far one sees in the air between the banks (m).
    pub fn visibility(&self) -> f32 {
        CLEAR * (1.0 - MIST_TAKES * self.mist)
    }

    /// Lay a bank down here and now (a scenario, a test).
    pub fn lay(&mut self, bank: Bank) {
        self.banks.push(bank);
        self.gather_murks();
    }

    fn gather_murks(&mut self) {
        self.murks.clear();
        for b in &self.banks {
            b.murks(&mut self.murks);
        }
    }

    /// `dt` seconds pass, to time `t`: mist gathers or clears, the banks go down the wind (the
    /// general wind, m/s) and are torn if it blows, and in a damp light air a new one forms now and
    /// then to windward of `you`.
    pub fn step(&mut self, t: f64, dt: f32, wind: (f32, f32), you: (f32, f32)) {
        let speed = wind.0.hypot(wind.1);
        let damp = self.damp(t);
        self.mist += (Fog::gathers(damp, speed) - self.mist) * (dt / MIST_SECS).min(1.0);
        let forms = damp > DAMP && speed < TORN_OVER;
        if forms && t >= self.next {
            if self.next > self.t0 {
                self.form(wind, you);
            }
            self.next = t + 60.0 * (BETWEEN.0 + (BETWEEN.1 - BETWEEN.0) * self.rng.f32() as f64);
        } else if !forms {
            // It takes a few minutes of damp calm to make the first.
            self.next = self.next.max(t + 240.0);
        }
        if self.banks.is_empty() {
            self.murks.clear();
            return;
        }
        let torn = (speed / TORN_OVER - 1.0).max(0.0);
        for b in &mut self.banks {
            b.x += wind.0 * DRIFT * dt;
            b.y += wind.1 * DRIFT * dt;
            if torn > 0.0 {
                b.forming = false;
                b.strength -= dt * torn / 240.0;
            } else if damp <= DAMP {
                b.forming = false;
                b.strength -= dt / WASTES;
            } else if b.forming {
                b.strength = (b.strength + dt / FORMS).min(1.0);
                b.forming = b.strength < 1.0;
            }
        }
        self.banks.retain(|b| (b.forming || b.strength > 0.03) && (b.x - you.0).hypot(b.y - you.1) < FORGET);
        self.gather_murks();
    }

    /// A new bank to windward of `you`, a mile or two up the wind and not always square upon it.
    fn form(&mut self, wind: (f32, f32), you: (f32, f32)) {
        let from = crate::weather::from_of(wind);
        let r = &mut self.rng;
        let mut between = |lo: f32, hi: f32| lo + (hi - lo) * r.f32();
        let (off, aside) = (between(1800.0, 3000.0), between(-900.0, 900.0));
        let (across, along) = (between(600.0, 1400.0), between(220.0, 480.0));
        let (top, visibility, slew) = (between(12.0, 40.0), between(50.0, 200.0), between(-0.4, 0.4));
        let at = (you.0 + from.sin() * off + from.cos() * aside, you.1 - from.cos() * off + from.sin() * aside);
        let mut bank = Bank::new(r.next_u64() as u32, at, from + slew, across, along, top, visibility);
        bank.strength = 0.0;
        bank.forming = true;
        self.banks.push(bank);
    }

    /// How thick the fog is at a place, for drawing it ([`thickness`]).
    pub fn thickness(&self, x: f32, y: f32) -> f32 {
        thickness(&self.murks, x, y)
    }

    /// How far one sees along a compass bearing from an eye (height above the sea) before a dark
    /// hull is lost, through mist and fog (m).
    pub fn reach(&self, eye: V3, bearing: f32) -> f32 {
        reach(&self.murks, self.visibility(), eye, bearing)
    }

    /// Look round from your deck (`dt` seconds after the last look): how far one sees, eased so that
    /// a rift in the fog is not a clearance, and whether she is in it.
    pub fn look_round(&mut self, eye: V3, dt: f32) {
        let now = all_round(&self.murks, self.visibility(), eye);
        self.sees = (self.sees.ln() + (now.ln() - self.sees.ln()) * (dt / 6.0).min(1.0)).exp();
    }

    /// The nearest bank worth a word from a place: how far off, on what bearing, and which.
    pub fn nearest(&self, x: f32, y: f32) -> Option<(f32, f32, usize)> {
        let within = REPORTED.min(self.visibility());
        self.banks
            .iter()
            .enumerate()
            .filter(|(_, b)| b.strength > 0.3)
            .map(|(i, b)| {
                let (d, bearing) = b.nearest(x, y);
                (d, bearing, i)
            })
            .filter(|n| n.0 < within)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// What the officer of the watch says of the fog since the last step (`dt` s ago), for a ship at
    /// `at` moving at `vel` in the wind `wind`: a bank in sight and whether it is coming down on her,
    /// the fog closing round her (once it is thick about her, or she has been in it half a minute),
    /// and clear of it again.
    pub fn news(&mut self, at: (f32, f32), vel: (f32, f32), wind: (f32, f32), dt: f32) -> Vec<String> {
        let mut out = Vec::new();
        if !self.inside && self.sees < IN_FOG {
            self.inside = true;
            self.inside_for = 0.0;
            // She is in it: there is no need to report it as well.
            for b in self.banks.iter_mut().filter(|b| b.nearest(at.0, at.1).0 <= 0.0) {
                b.told = true;
            }
        } else if self.inside && self.sees > OUT_OF_FOG {
            self.inside = false;
            if std::mem::take(&mut self.said_inside) {
                out.push(match self.nearest(at.0, at.1) {
                    Some((_, bearing, _)) => format!("We are clear of the fog: it lies to the {} of us now.", points(bearing)),
                    None => "The fog has thinned away: we are clear of it.".into(),
                });
            }
        }
        if self.inside && !self.said_inside {
            self.inside_for += dt;
            if self.sees < THICK || self.inside_for >= 30.0 {
                self.said_inside = true;
                out.push(format!("The fog closes round us: we can see {}.", range_words(self.sees)));
            }
        }
        let within = REPORTED.min(self.visibility());
        if !self.inside {
            for b in self.banks.iter_mut().filter(|b| !b.told && b.strength > 0.4) {
                let (d, bearing) = b.nearest(at.0, at.1);
                if d > within {
                    continue;
                }
                b.told = true;
                // She is in the skirts of it already: that it closes round her will be said when it does.
                if d <= 0.0 {
                    continue;
                }
                let coming = match b.on_her_in(at, vel, wind) {
                    Some(t) if t < 45.0 => "it is all but upon us".to_string(),
                    Some(t) => {
                        let m = (t / 60.0).round() as u32;
                        format!("coming down on us, here in about {m} minute{}", if m == 1 { "" } else { "s" })
                    }
                    None => "it will pass clear of us as we go".to_string(),
                };
                out.push(format!("A fog bank to the {}, {} off: {coming}.", points(bearing), range_words(d)));
            }
        }
        out
    }

    /// The air in the status strip's words, for a ship at a place: "in the fog, we see about 90 m";
    /// "a fog bank NNW, about 450 m"; "misty"; nothing on a clear day.
    pub fn words(&self, x: f32, y: f32) -> Option<String> {
        if self.inside {
            return Some(format!("in the fog, we see {}", range_words(self.sees)));
        }
        if let Some((d, bearing, _)) = self.nearest(x, y) {
            return Some(format!("a fog bank {}, {}", points(bearing), range_words(d)));
        }
        (self.visibility() < 0.75 * CLEAR).then(|| format!("misty, we see {}", miles(self.visibility())))
    }

    /// The air in full, for the SHIP panel, a line to each thing: how far one sees, and the nearest bank.
    pub fn report(&self, x: f32, y: f32) -> Vec<String> {
        if self.inside {
            let top = self.murks.iter().filter(|m| (m.x - x).hypot(m.y - y) < m.radius).map(|m| m.top).fold(0.0, f32::max);
            let over = if top > 0.0 { format!(" Its top is about {top:.0} m above the sea.") } else { String::new() };
            return vec![format!("In the fog: we can see {}.{over}", range_words(self.sees))];
        }
        let air = if self.visibility() < 0.75 * CLEAR { "Misty" } else { "The air is clear" };
        let mut out = vec![format!("{air}: a hull can be seen at {}.", miles(self.visibility()))];
        if let Some((d, bearing, i)) = self.nearest(x, y) {
            let b = &self.banks[i];
            out.push(format!("A fog bank {}, {} off, about {:.0} m high; in it one would see {}.", points(bearing), range_words(d), b.top, range_words(b.visibility / b.strength.max(0.1))));
        }
        out
    }
}

/// A long distance as a seaman gives it: "about 13 miles" (sea miles of 1852 m).
pub fn miles(m: f32) -> String {
    let n = m / 1852.0;
    if n < 1.5 { "about a mile".into() } else { format!("about {n:.0} miles") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_in_a_murk_only_inside_its_disc_and_under_its_top() {
        let m = [Murk { x: 100.0, y: 0.0, radius: 50.0, top: 20.0, visibility: 100.0 }];
        let full = sigma(100.0) * 100.0;
        // Through the middle, level and low: the whole width of it.
        assert!((depth(&m, [0.0, 0.0, 4.0], [200.0, 0.0, 4.0]) - full).abs() < 1e-3);
        // Over its top, beside it, or short of it: none.
        assert_eq!(depth(&m, [0.0, 0.0, 21.0], [200.0, 0.0, 21.0]), 0.0);
        assert_eq!(depth(&m, [0.0, 60.0, 4.0], [200.0, 60.0, 4.0]), 0.0);
        assert_eq!(depth(&m, [0.0, 0.0, 4.0], [49.0, 0.0, 4.0]), 0.0);
        // From inside it: half its width.
        assert!((depth(&m, [100.0, 0.0, 4.0], [200.0, 0.0, 4.0]) - 0.5 * full).abs() < 1e-3);
        // Climbing out of it (or coming down into it) half way across: half as well.
        assert!((depth(&m, [0.0, 0.0, 0.0], [200.0, 0.0, 40.0]) - 0.5 * full).abs() < 1e-3);
        assert!((depth(&m, [0.0, 0.0, 40.0], [200.0, 0.0, 0.0]) - 0.5 * full).abs() < 1e-3);
        assert!((through(&m, [0.0, 0.0, 4.0], [200.0, 0.0, 4.0]) - (-full).exp()).abs() < 1e-4);
    }

    #[test]
    fn mist_wants_a_damp_quarter_and_a_light_air() {
        assert_eq!(Fog::gathers(0.6, 2.0), 0.0, "a dry quarter holds none");
        assert_eq!(Fog::gathers(1.0, 8.0), 0.0, "a breeze blows it away");
        assert!(Fog::gathers(1.0, 1.0) > Fog::gathers(1.0, 5.0) && Fog::gathers(1.0, 5.0) > 0.2);
        assert!(Fog::gathers(0.95, 3.0) > Fog::gathers(0.75, 3.0));
    }

    #[test]
    fn a_long_distance_is_given_in_miles() {
        assert_eq!(miles(CLEAR), "about 13 miles");
        assert_eq!(miles(1900.0), "about a mile");
    }
}
