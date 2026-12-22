//! Squalls (ENV-04): short, hard weather that comes down on the wind, to be seen coming and got
//! ready for.
//!
//! **A squall** ([`Squall`]) is a cloud a mile or two long lying across the way it travels, with a
//! wall of wind at its foot and rain behind it. Ahead of it the breeze drops. As the front goes over
//! her the wind gets up within ten seconds or so to anything from a strong breeze to a strong gale, a
//! point or three round from where the breeze was; it blows its hardest for a minute or two and then eases
//! as the rest of it goes by, two to seven minutes in all. The wind in it is part of the wind at a
//! place ([`Weather::at`](crate::weather::Weather::at)), so every ship under it sails on it by the
//! same physics as any other wind; what it does to one with too much sail set is in [`crate::rigging`].
//!
//! **The rain** under it is murk to the sight model, as fog is ([`Squalls::rain`]): discs carried with
//! it, in the thick of which one sees half a mile or a little more. Lookouts, signal readers, gun
//! captains and the glass all look through it.
//!
//! **When one comes** (`docs/legacy/18` s2): a few to a day. The air is settled or unsettled by the
//! hour, from the game's seed ([`Squalls::unsettled`]); while it is unsettled and there is a breeze,
//! one gathers to windward every so often and comes down. A scenario may lay one ([`Squalls::lay`]).
//!
//! **Seeing it.** From the deck it is a dark mass on the weather horizon miles off, for whoever looks
//! that way ([`crate::glass`]); her lookouts call it when it is a mile or two off, by the best eye
//! among them, and the officer of the watch reckons when it will strike ([`Squalls::news`]).
//!
//! Nothing here is naval but the words: a cell of wind and rain going over the sea belongs in Tachyon
//! beside the wind and the fog (noted in `docs/STATUS.md`, not built there). Not yet: the sea it raises
//! (the waves go by the general wind), rain that spoils powder (ENV-21; it wets men), lightning, and squalls
//! that belong to a stormy quarter of a wind field (ENV-02).

use crate::fog::{self, Bank};
use crate::glass::range_words;
use crate::rigging::carries;
use crate::screen::{beaufort, points, sail_words};
use crate::weather::vector;
use std::f32::consts::TAU;
use tachyon::noise::value2;
use tachyon::rng::{hash3, Rng};
use tachyon::sight::Murk;

/// The wind gets up over this many metres behind its front.
const FRONT: f32 = 120.0;
/// Ahead of it the breeze drops by as much as this part, over this distance (m).
const DROPS: f32 = 0.35;
const LULL: f32 = 600.0;
/// It blows its hardest over this part of its depth, and eases over the rest.
const HARD: f32 = 0.4;
/// It goes down the wind at this part of the speed it blows at.
const PACE: f32 = 0.55;
/// Its front is not a straight line: it runs this far ahead and behind (m), in bights about this long.
const RAGGED: f32 = 60.0;
const BIGHT: f32 = 450.0;
/// The cloud it comes out of: the height of its foot and of its top (m), and how far it leans out
/// ahead of the wind (m).
pub const CLOUD: (f32, f32) = (450.0, 2600.0);
pub const LEANS: f32 = 250.0;
/// The rain is made of discs this much bigger than a fog bank's.
const GRAIN: f32 = 2.2;

/// The air is settled or unsettled over about this many seconds, and over this (0..1) squalls gather.
pub const UNSETTLED_SECS: f64 = 3.0 * 3600.0;
pub const UNSETTLED: f32 = 0.82;
/// A squall wants a breeze to come down (m/s).
pub const LEAST: f32 = 5.5;
/// It takes this long (s) of unsettled air to make the first, so that no game sees one in its first
/// dozen minutes; after that one gathers every so many minutes (from, to).
pub const FIRST: f64 = 600.0;
pub const BETWEEN: (f64, f64) = (20.0, 50.0);
/// It takes this long to gather (s), and this long to spend itself at the end of its life.
const GATHERS: f32 = 240.0;
const SPENDS: f32 = 400.0;
/// Squalls this far from you (m) are out of the scene.
const FORGET: f32 = 12_000.0;

/// Close aboard: this many seconds before it strikes the officer of the watch looks to her canvas.
pub const CLOSE: f32 = 60.0;
/// It is on her when she feels this much of its wind, and has gone by when she feels less than this.
const ON: f32 = 0.5;
const OFF: f32 = 0.1;

/// Up from 0 to 1 as `u` goes from 0 to 1, smoothly, and level either side.
fn smooth(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// What the officer of the watch has said of a squall, in the order he says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Told {
    Nothing,
    /// Your lookouts have called it: from now on it is on your chart and in the strip.
    Sighted,
    Close,
    On,
    GoneBy,
}

/// A squall as a ship has it: how long until it strikes her (s; 0 when it is on her and blowing its
/// hardest), how far off its front is, on what bearing the middle of that lies (compass radians), and
/// how hard it blows in it (m/s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coming {
    pub secs: f32,
    pub off: f32,
    pub middle: f32,
    pub blow: f32,
}

#[derive(Clone, Debug)]
pub struct Squall {
    /// The middle of its front (sea space), where the wind strikes first.
    pub x: f32,
    pub y: f32,
    /// Whence it comes (compass radians): its front lies square across that.
    pub from: f32,
    /// How fast it travels (m/s).
    pub pace: f32,
    /// Half its length along the front, and its depth from its front to its rear (m).
    pub half: f32,
    pub deep: f32,
    /// How hard it blows at its hardest (m/s), and how far that wind is veered from the way it travels
    /// (radians, a backed one less than 0).
    pub blow: f32,
    pub veer: f32,
    /// 1 full grown, 0 not yet there or spent.
    pub strength: f32,
    /// Seconds until it begins to spend itself.
    pub life: f32,
    pub told: Told,
    seed: u32,
    /// The rain under it.
    rain: Bank,
}

impl Squall {
    /// A squall full grown, the middle of its front at `at`, coming from `from` (compass radians),
    /// `half` metres from there to its ends and `deep` from front to rear, that blows `blow` m/s. The
    /// seed gives it its ragged front, the way its wind comes in, and its rain.
    pub fn new(seed: u32, at: (f32, f32), from: f32, half: f32, deep: f32, blow: f32) -> Squall {
        // Mostly veered by a point to three, now and then backed by one.
        let (roll, much) = (hash3(1, 0, 0, seed) & 0xFF, (hash3(2, 0, 0, seed) & 0xFF) as f32 / 255.0);
        let veer = if roll < 205 { 10.0 + 25.0 * much } else { -5.0 - 8.0 * much }.to_radians();
        // In the thick of the rain one sees half a mile or a little more, the harder it blows the less.
        let sees = 1800.0 - 35.0 * blow;
        let mut s = Squall {
            x: at.0,
            y: at.1,
            from,
            pace: PACE * blow,
            half,
            deep,
            blow,
            veer,
            strength: 1.0,
            life: 3600.0,
            told: Told::Nothing,
            seed,
            rain: Bank::of_grain(seed, at, from, 0.92 * half, 0.5 * deep, CLOUD.0, sees, GRAIN),
        };
        s.carry_rain();
        s
    }

    /// Up the way it comes, and along its front.
    fn axes(&self) -> ((f32, f32), (f32, f32)) {
        let (s, c) = self.from.sin_cos();
        ((s, -c), (c, s))
    }

    /// A place as the squall has it: how far behind its front (m, less than 0 ahead of it), and how
    /// far to one side of the middle.
    pub fn place(&self, x: f32, y: f32) -> (f32, f32) {
        let (up, side) = self.axes();
        let (dx, dy) = (x - self.x, y - self.y);
        let aside = dx * side.0 + dy * side.1;
        (dx * up.0 + dy * up.1 + RAGGED * (2.0 * value2(self.seed, aside / BIGHT, 7.5) - 1.0), aside)
    }

    fn carry_rain(&mut self) {
        let (up, _) = self.axes();
        (self.rain.x, self.rain.y) = (self.x + up.0 * 0.5 * self.deep, self.y + up.1 * 0.5 * self.deep);
        self.rain.strength = self.strength;
    }

    /// `dt` seconds pass: it travels, grows to its full strength, and at the end of its life is spent.
    fn step(&mut self, dt: f32) {
        let (up, _) = self.axes();
        self.x -= up.0 * self.pace * dt;
        self.y -= up.1 * self.pace * dt;
        self.life -= dt;
        self.strength = if self.life > 0.0 { (self.strength + dt / GATHERS).min(1.0) } else { self.strength - dt / SPENDS };
        self.carry_rain();
    }

    /// How much of its wind is felt at a place, 0..1: none ahead of its front, all of it soon behind,
    /// then less toward its rear and its ends.
    pub fn gust(&self, x: f32, y: f32) -> f32 {
        let (behind, aside) = self.place(x, y);
        if behind <= 0.0 || behind >= self.deep {
            return 0.0;
        }
        self.strength * self.ends(aside) * smooth(behind / FRONT) * smooth((1.0 - behind / self.deep) / (1.0 - HARD))
    }

    /// How much of it lies over a place, wind or rain, 0..1: for drawing it.
    pub fn cover(&self, x: f32, y: f32) -> f32 {
        let (behind, aside) = self.place(x, y);
        if behind < 0.0 { 0.0 } else { self.strength * self.ends(aside) * smooth((1.0 - behind / self.deep) / 0.25) }
    }

    /// It is less toward its ends.
    fn ends(&self, aside: f32) -> f32 {
        smooth((1.0 - aside.abs() / self.half) / 0.25)
    }

    /// The wind at a place under it (m/s, the way it blows), given what blows there without it: the
    /// breeze drops ahead of it, and then its own wind comes.
    fn wind(&self, air: (f32, f32), x: f32, y: f32) -> (f32, f32) {
        let (behind, aside) = self.place(x, y);
        if behind <= -LULL || behind >= self.deep || aside.abs() >= self.half {
            return air;
        }
        let near = if behind < 0.0 { smooth((behind + LULL) / (0.6 * LULL)) } else { 1.0 - smooth(behind / FRONT) };
        let lull = 1.0 - DROPS * near * self.ends(aside) * self.strength;
        let g = self.gust(x, y);
        let own = vector(self.from + self.veer, self.blow);
        (air.0 * lull * (1.0 - g) + own.0 * g, air.1 * lull * (1.0 - g) + own.1 * g)
    }

    /// How far off its front is from a place (m, 0 once it is over it) and the bearing of the nearest
    /// of it (compass radians). One gone by is as far off as its rear.
    pub fn off(&self, at: (f32, f32)) -> (f32, f32) {
        let (behind, aside) = self.place(at.0, at.1);
        // The nearest of it, as the squall has places, and the way there from here.
        let near = (behind.clamp(0.0, self.deep), aside.clamp(-0.9 * self.half, 0.9 * self.half));
        let (b, a) = (near.0 - behind, near.1 - aside);
        let (up, side) = self.axes();
        let (dx, dy) = (up.0 * b + side.0 * a, up.1 * b + side.1 * a);
        let bearing = if b == 0.0 && a == 0.0 { self.from } else { dx.atan2(-dy) };
        (a.hypot(b), bearing.rem_euclid(TAU))
    }

    /// Seconds until it strikes a ship at `at` moving at `vel` (m/s), as they go now: 0 while it is on
    /// her and blowing its hardest, none if it passes clear of her or that is over.
    pub fn strikes_in(&self, at: (f32, f32), vel: (f32, f32)) -> Option<f32> {
        let (behind, aside) = self.place(at.0, at.1);
        let (up, side) = self.axes();
        let closing = self.pace + vel.0 * up.0 + vel.1 * up.1;
        let secs = if behind >= 0.0 {
            (behind < HARD * self.deep).then_some(0.0)?
        } else {
            (closing > 0.3).then_some(-behind / closing)?
        };
        ((aside + (vel.0 * side.0 + vel.1 * side.1) * secs).abs() < 0.92 * self.half).then_some(secs)
    }

    /// Where a line of sight from a place along a compass bearing goes into it and comes out (m), `lean`
    /// metres ahead of its front being counted as part of it.
    pub fn along(&self, at: (f32, f32), bearing: f32, lean: f32) -> Option<(f32, f32)> {
        let (up, side) = self.axes();
        let (dx, dy) = (at.0 - self.x, at.1 - self.y);
        let (b0, a0) = (dx * up.0 + dy * up.1, dx * side.0 + dy * side.1);
        let dir = (bearing.sin(), -bearing.cos());
        let (db, da) = (dir.0 * up.0 + dir.1 * up.1, dir.0 * side.0 + dir.1 * side.1);
        let (mut into, mut out) = (0.0f32, f32::INFINITY);
        for (p, d, lo, hi) in [(b0, db, -lean, self.deep), (a0, da, -self.half, self.half)] {
            if d.abs() < 1e-6 {
                if p < lo || p > hi {
                    return None;
                }
                continue;
            }
            let (t0, t1) = ((lo - p) / d, (hi - p) / d);
            into = into.max(t0.min(t1));
            out = out.min(t0.max(t1));
        }
        (out > into).then_some((into, out))
    }

    /// How far off the front of it is along a line of sight from a place ahead of it (m), if the line
    /// crosses its front at all.
    pub fn front_along(&self, at: (f32, f32), bearing: f32) -> Option<f32> {
        let (up, side) = self.axes();
        let (dx, dy) = (at.0 - self.x, at.1 - self.y);
        let dir = (bearing.sin(), -bearing.cos());
        let (behind, nearing) = (dx * up.0 + dy * up.1, dir.0 * up.0 + dir.1 * up.1);
        let d = (behind < 0.0 && nearing > 1e-3).then(|| -behind / nearing)?;
        let aside = (dx + dir.0 * d) * side.0 + (dy + dir.1 * d) * side.1;
        (aside.abs() < 0.92 * self.half).then_some(d)
    }

    /// The height of the top of its cloud over a place (m): heaped up, and lower toward its ends.
    pub fn cloud_top(&self, x: f32, y: f32) -> f32 {
        let (behind, aside) = self.place(x, y);
        let heap = 0.5 + 0.5 * value2(self.seed, aside / 600.0 + 31.0, behind / 800.0 + 17.0);
        CLOUD.0 + (CLOUD.1 - CLOUD.0) * heap * self.strength * smooth((1.0 - aside.abs() / self.half) / 0.6).sqrt()
    }

    /// "a gale" for the wind in it.
    fn blows(&self) -> String {
        format!("a {}", beaufort(self.blow))
    }
}

/// A distance to weather as it is called: metres and cables close to, then sea miles to the half.
pub fn how_far(m: f32) -> String {
    let n = (m / 1852.0 * 2.0).round() / 2.0;
    match n {
        _ if m < 1400.0 => range_words(m),
        n if n <= 1.0 => "about a mile".into(),
        n if n.fract() == 0.0 => format!("about {n:.0} miles"),
        n => format!("about {n:.1} miles"),
    }
}

/// "here in about 3 minutes"; "all but upon us".
pub fn when(secs: f32) -> String {
    if secs < 45.0 {
        return "all but upon us".into();
    }
    let m = (secs / 60.0).round().max(1.0);
    format!("here in about {m:.0} minute{}", if m == 1.0 { "" } else { "s" })
}

/// Is `set` of her canvas more than she will bear in a wind of `blow` m/s, by enough to say so?
fn too_much(set: f32, blow: f32) -> bool {
    set > 1.2 * carries(blow)
}

/// What to do about her canvas, with `set` of it set, for a wind of `blow` m/s: "we have all plain sail
/// set, and she will bear topsails in it, no more"; "she is snugged down for it".
pub fn advice(set: f32, blow: f32) -> String {
    let (have, bears) = (sail_words(set), sail_words(carries(blow)));
    if !too_much(set, blow) {
        "she is snugged down for it".into()
    } else if have == bears {
        "we have rather more sail set than she will bear in it".into()
    } else {
        format!("we have {have} set, and she will bear {bears} in it, no more")
    }
}

/// The squalls over the scene.
#[derive(Clone, Debug)]
pub struct Squalls {
    seed: u32,
    rng: Rng,
    t0: f64,
    /// The next gathers no sooner than this (game seconds).
    next: f64,
    pub all: Vec<Squall>,
    /// The rain under them as the sight model takes it.
    pub rain: Vec<Murk>,
}

impl Squalls {
    /// The squalls of a game of `seed` that begins at `t0` (game seconds) with none in sight.
    pub fn new(seed: u64, t0: f64) -> Squalls {
        Squalls { seed: hash3(seed as i32, (seed >> 32) as i32, 0x5C0A, 0xB10D_5EED), rng: Rng::new(seed ^ 0x5C0A_11B1_AC4C_10D5), t0, next: t0 + FIRST, all: Vec::new(), rain: Vec::new() }
    }

    /// None, and none to come but what is laid.
    pub fn none() -> Squalls {
        Squalls { next: f64::INFINITY, ..Squalls::new(0, 0.0) }
    }

    /// How unsettled the air is at `t` (0..1): over [`UNSETTLED`] it breeds squalls.
    pub fn unsettled(&self, t: f64) -> f32 {
        value2(self.seed, ((t - self.t0) / UNSETTLED_SECS + 0.5) as f32, 5.0)
    }

    /// Lay one down here and now (a scenario, a test).
    pub fn lay(&mut self, squall: Squall) {
        self.all.push(squall);
        self.gather_rain();
    }

    fn gather_rain(&mut self) {
        self.rain.clear();
        for s in &self.all {
            s.rain.murks(&mut self.rain);
        }
    }

    /// `dt` seconds pass: they travel, grow and are spent.
    pub fn step(&mut self, dt: f32) {
        for s in &mut self.all {
            s.step(dt);
        }
        self.all.retain(|s| s.strength > 0.0);
        self.gather_rain();
    }

    /// The time is `t` and the breeze `wind` (m/s): in unsettled air one gathers now and then to
    /// windward of `you`, and those long gone by are forgotten.
    pub fn brew(&mut self, t: f64, wind: (f32, f32), you: (f32, f32)) {
        self.all.retain(|s| s.off(you).0 < FORGET);
        if self.unsettled(t) <= UNSETTLED || wind.0.hypot(wind.1) < LEAST {
            self.next = self.next.max(t + FIRST);
        } else if t >= self.next {
            self.gather(wind, you);
            self.next = t + 60.0 * (BETWEEN.0 + (BETWEEN.1 - BETWEEN.0) * self.rng.f32() as f64);
        }
    }

    /// One begins to gather three or four miles up the wind from `you`, and not always square upon it.
    fn gather(&mut self, wind: (f32, f32), you: (f32, f32)) {
        let from = crate::weather::from_of(wind);
        let r = &mut self.rng;
        let mut between = |lo: f32, hi: f32| lo + (hi - lo) * r.f32();
        let (off, aside, slew) = (between(5500.0, 8000.0), between(-1500.0, 1500.0), between(-0.25, 0.25));
        let (half, deep) = (between(1100.0, 2300.0), between(1400.0, 3000.0));
        // The legacy squall: eight to twenty-two knots over the breeze.
        let blow = (wind.0.hypot(wind.1) + between(4.0, 11.0)).min(24.0);
        let life = between(1500.0, 3300.0);
        let at = (you.0 + from.sin() * off + from.cos() * aside, you.1 - from.cos() * off + from.sin() * aside);
        let squall = Squall { strength: 0.0, life, ..Squall::new(r.next_u32(), at, from + slew, half, deep, blow) };
        self.lay(squall);
    }

    /// The wind at a place (m/s, the way it blows), given what blows there without them.
    pub fn wind(&self, air: (f32, f32), x: f32, y: f32) -> (f32, f32) {
        self.all.iter().fold(air, |air, s| s.wind(air, x, y))
    }

    /// How much of a squall's wind is felt at a place, 0..1.
    pub fn gust(&self, x: f32, y: f32) -> f32 {
        self.all.iter().map(|s| s.gust(x, y)).fold(0.0, f32::max)
    }

    /// How hard it rains at a place, 0..1 (1 in the thick of it).
    pub fn rains(&self, x: f32, y: f32) -> f32 {
        (fog::thickness(&self.rain, x, y) / fog::sigma(900.0)).min(1.0)
    }

    /// The squall a ship at `at` moving at `vel` has to reckon with: the first to strike her of those
    /// within `sees` metres, as far as her lookouts call one, or the one that is on her.
    pub fn coming(&self, at: (f32, f32), vel: (f32, f32), sees: f32) -> Option<Coming> {
        self.all
            .iter()
            .filter_map(|s| {
                let secs = s.strikes_in(at, vel)?;
                let off = s.off(at).0;
                let middle = (s.x - at.0).atan2(at.1 - s.y).rem_euclid(TAU);
                (off <= sees && s.strength > 0.3).then_some(Coming { secs, off, middle, blow: s.blow })
            })
            .min_by(|a, b| a.secs.total_cmp(&b.secs))
    }

    /// What the officer of the watch says of them since he last looked, for a ship at `at` moving at
    /// `vel` with `set` of her canvas set, whose lookouts call one at `sees` metres: one sighted, and
    /// when it will strike; close aboard, and whether she is snugged down for it; the squall striking;
    /// and gone by. With each line, whether it cannot wait.
    pub fn news(&mut self, at: (f32, f32), vel: (f32, f32), set: f32, sees: f32) -> Vec<(String, bool)> {
        let mut out = Vec::new();
        for s in &mut self.all {
            let gust = s.gust(at.0, at.1);
            let (behind, _) = s.place(at.0, at.1);
            if s.told == Told::On {
                if gust < OFF {
                    s.told = Told::GoneBy;
                    let spent = behind < HARD * s.deep;
                    out.push((if spent { "The squall has blown itself out.".into() } else { format!("The squall has gone by to the {} of us.", points((s.from + 0.5 * TAU).rem_euclid(TAU))) }, false));
                }
                continue;
            }
            if s.told == Told::GoneBy || s.strength < 0.3 {
                continue;
            }
            let secs = s.strikes_in(at, vel);
            let (off, bearing) = s.off(at);
            let ahead = behind <= 0.0 && off <= sees;
            if gust >= ON * s.strength {
                s.told = Told::On;
                out.push((format!("The squall strikes: {} from {}, and rain behind it.", s.blows(), points(s.from + s.veer)), true));
            } else if s.told < Told::Close && ahead && secs.is_some_and(|t| t <= CLOSE) {
                s.told = Told::Close;
                out.push((format!("The squall is close aboard, {} in it: {}.", s.blows(), advice(set, s.blow)), too_much(set, s.blow)));
            } else if s.told < Told::Sighted && ahead {
                s.told = Told::Sighted;
                let coming = secs.map_or("it will pass clear of us as we go".into(), |t| format!("coming down on us, {}", when(t)));
                out.push((format!("A squall to the {}, {} off, with rain under it: {coming}.", points(bearing), how_far(off)), false));
            }
        }
        out
    }

    /// The nearest your lookouts have called that has not gone by, for the strip and the SHIP panel.
    fn called(&self, at: (f32, f32)) -> Option<&Squall> {
        self.all.iter().filter(|s| (Told::Sighted..=Told::On).contains(&s.told) && s.place(at.0, at.1).0 < s.deep).min_by(|a, b| a.off(at).0.total_cmp(&b.off(at).0))
    }

    /// The squall in the status strip's words, for a ship at `at` moving at `vel`: "a squall SSW, about
    /// 1.5 miles, here in 4 min"; nothing of one that is on her or going by.
    pub fn words(&self, at: (f32, f32), vel: (f32, f32)) -> Option<String> {
        let s = self.called(at).filter(|s| s.told != Told::On)?;
        let (off, bearing) = s.off(at);
        let how = match s.strikes_in(at, vel) {
            Some(t) if t < 60.0 => format!("here in {:.0} s", (t / 5.0).ceil() * 5.0),
            Some(t) => format!("here in {:.0} min", (t / 60.0).round()),
            None => "passing clear".into(),
        };
        Some(format!("a squall {}, {}, {how}", points(bearing), how_far(off)))
    }

    /// The same in full, for the SHIP panel, with the sail she will bear in it.
    pub fn report(&self, at: (f32, f32), vel: (f32, f32), set: f32) -> Option<String> {
        let s = self.called(at)?;
        if s.told == Told::On {
            return Some(format!("A squall is on us: {} at its hardest, from {}.", s.blows(), points(s.from + s.veer)));
        }
        let (off, bearing) = s.off(at);
        Some(match s.strikes_in(at, vel) {
            Some(t) => format!("A squall {}, {} off, {}: {} in it; {}.", points(bearing), how_far(off), when(t), s.blows(), advice(set, s.blow)),
            None => format!("A squall {}, {} off: {} in it. It will pass clear of us as we go.", points(bearing), how_far(off), s.blows()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One from the south, its front lying east and west through (0, 0).
    fn southerly() -> Squall {
        Squall::new(3, (0.0, 0.0), 0.5 * TAU, 1500.0, 2000.0, 20.0)
    }

    #[test]
    fn a_line_of_sight_goes_in_at_its_front_and_out_at_its_rear() {
        let s = southerly();
        // From a kilometre north of it, looking south: through all of it. Looking north or past its end: none.
        let (into, out) = s.along((0.0, -1000.0), 0.5 * TAU, 0.0).unwrap();
        assert!((into - 1000.0).abs() < 1.0 && (out - 3000.0).abs() < 1.0, "{into} {out}");
        assert!((s.along((0.0, -1000.0), 0.5 * TAU, LEANS).unwrap().0 - 750.0).abs() < 1.0);
        assert_eq!(s.along((0.0, -1000.0), 0.0, 0.0), None);
        assert_eq!(s.along((1600.0, -1000.0), 0.5 * TAU, 0.0), None);
        // From inside it one is in it from the first.
        assert_eq!(s.along((0.0, 500.0), 0.5 * TAU, 0.0).unwrap().0, 0.0);
    }

    #[test]
    fn how_far_and_on_what_bearing() {
        let s = southerly();
        let (off, bearing) = s.off((0.0, -2000.0));
        assert!((off - 2000.0).abs() <= RAGGED && points(bearing) == "S", "{off} {}", points(bearing));
        assert_eq!(s.off((0.0, 700.0)).0, 0.0);
        // Gone by, it lies to the north.
        assert!(points(s.off((0.0, 4000.0)).1) == "N");
        // Off its western end, it is to the eastward and south.
        assert_eq!(points(s.off((-2350.0, -1000.0)).1), "SE");
    }

    #[test]
    fn distances_and_times_in_words() {
        assert_eq!(how_far(450.0), "about 450 m");
        assert_eq!(how_far(1111.0), "about 6 cables");
        assert_eq!(how_far(1900.0), "about a mile");
        assert_eq!(how_far(2800.0), "about 1.5 miles");
        assert_eq!(how_far(7400.0), "about 4 miles");
        assert_eq!((when(30.0), when(70.0), when(200.0)), ("all but upon us".into(), "here in about 1 minute".into(), "here in about 3 minutes".into()));
        assert_eq!(advice(1.0, 20.0), "we have all plain sail set, and she will bear topsails in it, no more");
        assert_eq!(advice(0.4, 20.0), "she is snugged down for it");
        assert_eq!(advice(0.65, 17.0), "we have rather more sail set than she will bear in it");
    }
}
