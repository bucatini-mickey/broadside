//! Ships in company: a captain keeps his station on another ship, beats up to it when it lies to windward, keeps
//! clear of the rest, and goes about by signal with them, in succession (No. 5) or together (No. 6) (SIG-03, CAP-10).
//!
//! After `docs/legacy/19_fleet_and_captains.md` s2 and s3. The legacy captain only put his helm over for either signal.
//! Here the hands put her about (`about`), and what this module adds is when and where he gives the word for it:
//!
//! - **Tack in succession** ([`in_succession`]). He stands on in the line until the ship that leads it has gone about,
//!   and then on to the place where her helm went down; there, or as soon after as he will go clear of the ships ahead
//!   of him, he puts down his own ([`View::plan`]). So the line comes out on the other tack in the order it had. If she
//!   wore, he wears there. If she has missed stays he stands on after her; if he misses them himself he wears.
//! - **Wear together** ([`word`], [`go_about`]). Everybody who has read it bears up as the flags come down, so that all
//!   do it at once, and then keeps the bearing and the distance he has of the flagship.
//! - **Station** ([`keep`]). Near his place he takes her course, and keeps his luff if it lies to windward. Far from it
//!   he steers to meet it, for it moves as she does. If that is nearer the wind than his ship will lie he works up to it
//!   in two boards ([`make_for`]); but if she gets to windward nearly as fast as he does he never would, and only keeps
//!   to her tack. If she lies to he does the same, once he is there.
//!
//! **Keeping clear.** Ships in line 200 m apart that go about one after another come within a couple of lengths of each
//! other: one that is in stays lies nearly still for two minutes, falls to leeward, and comes back through the line. So
//! each captain reckons where the others will be in the next minutes ([`View::whereabouts`]): on, as they go now; or,
//! going about, as ships do ([`TACKING`], [`WEARING`]). A course that brings him too near one of them he likes the less,
//! by how near ([`View::steer`]), and he does not go about while there is no room for it. A ship right astern of him has
//! to look out for herself. All of it goes by what his own lookouts see (CAP-07), so in fog they may run foul of each
//! other yet.

use crate::about::{self, Turn, Way};
use crate::ai::{self, Captain, Contact, Held, Mission, HAIL_GAP, LINE_GAP};
use crate::ship::{wrap, Fire, Note, Ship};
use crate::signals::{self, Effect};
use std::f32::consts::{FRAC_PI_2, PI};
use tachyon::sea::Sea;

// ------------------------------------------------------------ his place in the squadron

/// Her place in the squadron, as the last signal to give her one has left it: whom she keeps station on, and where. A
/// captain left to his own judgement goes on keeping it while there is no enemy to think of (`docs/legacy/19` s2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub on: usize,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// In the line astern of her, by ship number (No. 2, No. 5).
    InLine,
    /// Close astern of her (No. 7).
    Hail,
    /// Where he had her when they wore together (No. 6): so many metres east and south of her.
    Off(f32, f32),
}

impl Line {
    /// The mission that keeps it: none if he does not know where she is, or she has struck.
    pub fn mission(self, ship: &Ship, others: &[Contact]) -> Option<Mission> {
        others.iter().find(|c| c.id == self.on && c.faction == ship.faction && !c.struck)?;
        Some(match self.place {
            Place::InLine => Mission::Station(self.on, LINE_GAP * number(ship, self.on, others) as f32),
            Place::Hail => Mission::Station(self.on, HAIL_GAP),
            Place::Off(x, y) => Mission::Company(self.on, (x, y)),
        })
    }
}

/// Which she is in the line astern of ship `on`: by ship number, and closed up over one that has struck, is on the
/// ground or is going down.
fn number(ship: &Ship, on: usize, others: &[Contact]) -> usize {
    1 + others.iter().filter(|c| c.faction == ship.faction && c.id != on && c.id < ship.id && !c.struck && !c.helpless).count()
}

/// What a signal has him do that gives him his place in the squadron, or puts her about, once he has thought about it:
/// the mission, and the place he will go on keeping. None if it is another signal, or he waits for the word.
pub fn by_signal(cap: &mut Captain, h: Held, ship: &Ship, lead: &Contact, others: &[Contact]) -> Option<Mission> {
    match h.effect {
        Effect::ComeWithinHail => cap.line = Some(Line { on: lead.id, place: Place::Hail }),
        Effect::TackInSuccession if h.alone => {}
        Effect::FormLine | Effect::TackInSuccession => cap.line = Some(Line { on: lead.id, place: Place::InLine }),
        Effect::WearTogether => {}
        _ => return None,
    }
    let keeps = cap.line.and_then(|l| l.mission(ship, others));
    match h.effect.goes_about() {
        None => keeps,
        Some(way) if h.alone && !h.acted => Some(Mission::GoAbout(way)),
        // (Sent about by herself, she stays as she then lies.)
        Some(_) if h.alone => Some(Mission::Company(lead.id, (ship.craft.x - lead.x, ship.craft.y - lead.y))),
        Some(_) if h.acted => keeps,
        Some(Way::Tack) => Some(Mission::Succession(lead.id)),
        Some(Way::Wear) => h.in_hand().then_some(Mission::GoAbout(Way::Wear)),
    }
}

/// The time an order holds him does not run while he is carrying it out, his ship half about (so long as she can be put
/// about at all); nor while the flags are still up that are to come down for a signal to wear.
pub fn busy(h: &Held, mission: Mission, ship: &Ship, others: &[Contact]) -> bool {
    let at_it = h.in_hand() && matches!(mission, Mission::Succession(_) | Mission::GoAbout(_)) && about::hindered(ship).is_none();
    let waits = h.effect == Effect::WearTogether && !h.alone && h.hoist.is_some() && h.tack.is_none();
    at_it || (waits && others.iter().any(|c| c.id == h.from && c.seen && c.flies == h.hoist))
}

// ------------------------------------------------------------ where the others will be

/// How a square-rigger goes about, as a seaman carries it in his head: from where her helm is put over, how many of her
/// own lengths ahead she is along her old course by the wind, and to windward of it. The first figure is the time,
/// counted in what she takes to sail a length ([`Going::length_in`]). They are the mean of some fifty trials each, from
/// brig to 74, in 13 to 22 knots, with three quarters of her sail or all of it: right to half a length or so while she
/// is in stays, and to a length or two after. (A cutter is round in half the time.)
const TACKING: [(f32, f32, f32); 12] = [
    (0.0, 0.0, 0.0),
    (2.0, 1.7, -0.1),
    (4.0, 2.4, 0.1),
    (6.0, 2.5, -0.2),
    (8.0, 2.6, -1.0),
    (10.0, 2.7, -1.6),
    (12.0, 2.7, -2.0),
    (14.0, 2.4, -2.3),
    (16.0, 1.8, -2.3),
    (18.0, 0.8, -2.1),
    (20.0, -0.4, -1.6),
    (22.0, -1.7, -1.0),
];
const WEARING: [(f32, f32, f32); 10] = [
    (0.0, 0.0, 0.0),
    (2.0, 1.7, -0.6),
    (4.0, 2.7, -2.0),
    (6.0, 2.4, -3.8),
    (8.0, 1.0, -5.0),
    (10.0, -0.9, -5.2),
    (12.0, -2.8, -4.4),
    (14.0, -4.6, -3.1),
    (16.0, -6.3, -1.8),
    (18.0, -7.8, -0.6),
];
/// Her head is through the wind, tacking, by this time (the same measure); by this she makes way on the new tack; by this
/// she goes on as she goes; and by this she has all her way again.
const THROUGH_IT: f32 = 6.0;
const TAKES: f32 = 15.0;
const SAILS_ON: f32 = 18.0;
const ALL_HER_WAY: f32 = 36.0;
/// Wearing, she swings so far (radians) in the time she takes to sail a length.
const WEARS_A_LENGTH: f32 = 0.25;
/// What a ship makes by the wind under all plain sail, for its strength (x1), as others reckon it who look at her: a
/// square-rigger, and one that lies nearer the wind than any of those.
const MAKES: f32 = 0.32;
const MAKES_CUTTER: f32 = 0.42;
/// Way that she has over that is off her in about so long (s), and carries her up so far toward the wind from her course
/// as she comes up to it (radians).
const CARRIES: f32 = 15.0;
const SHOOTS_UP: f32 = 0.55;

/// Where she is by then (lengths ahead, and to windward).
fn gone(way: Way, u: f32) -> (f32, f32) {
    let table = if way == Way::Tack { &TACKING[..] } else { &WEARING };
    let k = table.iter().rposition(|p| p.0 <= u).unwrap_or(0).min(table.len() - 2);
    let (a, b) = (table[k], table[k + 1]);
    let t = (u - a.0) / (b.0 - a.0);
    (a.1 + t * (b.1 - a.1), a.2 + t * (b.2 - a.2))
}

/// The same in metres east and south, for a ship of `length` that headed so, with the wind on her `from` side.
fn laid_out(heading: f32, from: f32, length: f32, (ahead, windward): (f32, f32)) -> (f32, f32) {
    let up = heading - from * FRAC_PI_2;
    (length * (ahead * heading.sin() + windward * up.sin()), -length * (ahead * heading.cos() + windward * up.cos()))
}

/// A ship going about, from the moment her helm goes over: how long she is, and how near the wind she lies (radians); and
/// the wind.
struct Going {
    turn: Turn,
    length: f32,
    close: f32,
    wind: (f32, f32),
}

impl Going {
    /// What she makes by the wind (m/s).
    fn makes(&self) -> f32 {
        let best = if self.close < 1.0 { MAKES_CUTTER } else { MAKES };
        (best * self.wind.0.hypot(self.wind.1) * self.turn.sail.max(0.2).sqrt()).max(0.3)
    }

    /// Seconds she takes to sail a length.
    fn length_in(&self) -> f32 {
        self.length / self.makes()
    }

    /// Where she is after so many seconds: metres east and south of where her helm went over, through the water.
    fn after(&self, t: f32) -> (f32, f32) {
        let (eye, from, t) = (eye_of(self.wind), self.turn.from, t.max(0.0));
        let (old, u) = (eye + from * self.close, t / self.length_in());
        if self.turn.way == Way::Wear {
            // (A ship that was sailing free has so much of it behind her.)
            let u0 = (wrap(self.turn.heading - eye) * from - self.close).max(0.0) / WEARS_A_LENGTH;
            let (a, b) = (gone(Way::Wear, u0), gone(Way::Wear, u0 + u));
            return laid_out(old, from, self.length, (b.0 - a.0, b.1 - a.1));
        }
        let to = laid_out(old, from, self.length, gone(Way::Tack, u));
        let (on, h) = ((self.turn.speed - self.makes()) * CARRIES * (1.0 - (-t / CARRIES).exp()), old - from * SHOOTS_UP);
        (to.0 + on * h.sin(), to.1 - on * h.cos())
    }
}

/// Compass bearing (radians) the wind blows from.
fn eye_of(wind: (f32, f32)) -> f32 {
    wind.0.atan2(-wind.1) + PI
}

/// A ship under helm swings so far (radians) in each of her own lengths that she sails.
const SWINGS: f32 = 0.35;

/// Where a ship is after so many seconds if she turns `by` radians from `heading` (+ to starboard) and goes on so:
/// metres east and south.
fn turning(heading: f32, by: f32, length: f32, speed: f32, t: f32) -> (f32, f32) {
    let by = if by.abs() < 1e-3 { 1e-3 } else { by };
    let swing = by.signum() * SWINGS * speed / length;
    let (turned, r) = ((by / swing).min(t), speed / swing);
    let (h, on) = (heading + swing * turned, speed * (t - turned));
    (r * (heading.cos() - h.cos()) + on * h.sin(), r * (heading.sin() - h.sin()) - on * h.cos())
}

// ------------------------------------------------------------ keeping clear of them

/// The berth he likes to give another ship, centre to centre: so much of the lengths of the two of them, and so many
/// metres. (Two brigs, 60 m.)
const BERTH: (f32, f32) = (0.9, 10.0);
/// He looks so far ahead (s) for ships in his way, or twice as far if he is to go about, and asks himself where they
/// will be so often (s); and gives no thought to one further off than this (m).
const LOOKS_AHEAD: f32 = 120.0;
const EVERY: f32 = 6.0;
const NEAR: f32 = 800.0;
/// Abaft this (radians off her bow) another ship of the squadron has to keep clear of her, not she of it.
const ASTERN: f32 = 110.0 * PI / 180.0;
/// She does not go about on her own account if it would bring her nearer another ship than this leaves of that berth
/// ([`crowding`]); nor, all together, if she is as close to one as this.
const TOO_CLOSE: f32 = 0.15;
const ON_TOP_OF: f32 = 0.5;
/// What he would go out of his way for a clear berth (by the square of what is wanting to it): so many radians off his
/// course for one that is no berth at all; and, tacking in succession, so many metres from the place where he should.
const SHEERS_OFF: f32 = 10.0;
const STANDS_ON: f32 = 9000.0;
/// Every ten degrees that he sheers off from the line on the way there are worth so many metres of that to him.
const LEAVES_LINE: f32 = 15.0;
/// The hands take so long (s) to get to the braces, and she stands on meanwhile.
const TO_THE_BRACES: f32 = 10.0;

/// A ship he has to look out for: the berth he likes to give her (m), and where she will be every [`EVERY`] seconds
/// from now.
struct Track {
    berth: f32,
    at: Vec<(f32, f32)>,
}

/// How much too near another ship she comes in the next `secs` if she goes `along` (where she is after so many
/// seconds): 0 if she gives them all the berth he likes, 1 if she goes through one.
fn crowding(tracks: &[Track], secs: f32, along: impl Fn(f32) -> (f32, f32)) -> f32 {
    let mut worst = 0f32;
    for k in 0..=(secs / EVERY) as usize {
        let me = along(k as f32 * EVERY);
        for t in tracks {
            worst = t.at.get(k).map_or(worst, |c| worst.max(1.0 - (me.0 - c.0).hypot(me.1 - c.1) / t.berth));
        }
    }
    worst
}

/// What a captain has to go by as he works his ship among others: what he knows of them, the sea and the wind.
pub struct View<'a> {
    pub others: &'a [Contact],
    pub sea: &'a Sea,
    pub wind: (f32, f32),
    pub dt: f32,
}

impl View<'_> {
    fn eye(&self) -> f32 {
        eye_of(self.wind)
    }

    /// The tack a ship heading so is on: +1 the larboard, -1 the starboard.
    fn tack(&self, heading: f32) -> f32 {
        if wrap(heading - self.eye()) >= 0.0 { 1.0 } else { -1.0 }
    }

    /// How fast she goes through the water (m/s), and how it carries her.
    fn way(&self, ship: &Ship) -> (f32, (f32, f32)) {
        let (c, set) = (&ship.craft, self.sea.current(ship.craft.x, ship.craft.y));
        ((c.vx - set.0).hypot(c.vy - set.1).max(0.5), set)
    }

    /// A ship he sees that has put her helm over to go about not so long ago (`within`, counted as in [`TACKING`]), and
    /// how long ago (s).
    fn going(&self, c: &Contact, now: f64, within: f32) -> Option<(Going, f32)> {
        let turn = c.turn.filter(|_| c.seen)?;
        let (going, since) = (Going { turn, length: c.length, close: c.close, wind: self.wind }, (now - turn.when) as f32);
        (since < within * going.length_in()).then_some((going, since))
    }

    /// Where a ship will be `t` seconds from now (m), as far as one can tell by looking at her.
    fn whereabouts(&self, c: &Contact, now: f64, t: f32) -> (f32, f32) {
        let Some((going, since)) = self.going(c, now, SAILS_ON) else { return (c.x + c.vx * t, c.y + c.vy * t) };
        let (at, then, set) = (going.after(since), going.after(since + t), self.sea.current(c.x, c.y));
        (c.x + then.0 - at.0 + set.0 * t, c.y + then.1 - at.1 + set.1 * t)
    }

    /// The ships he has to look out for in the next `secs`.
    fn tracks(&self, ship: &Ship, secs: f32) -> Vec<Track> {
        let (me, now) = (&ship.craft, ship.craft.scene.clock.seconds());
        let minds = |c: &&Contact| {
            let (dx, dy) = (c.x - me.x, c.y - me.y);
            let astern = wrap(dx.atan2(-dy) - me.heading).abs() > ASTERN;
            c.id != ship.id && dx.hypot(dy) < NEAR && !(astern && c.faction == ship.faction && !c.leads)
        };
        let track = |c: &Contact| Track {
            berth: BERTH.0 * (me.length + c.length) + BERTH.1,
            at: (0..=(secs / EVERY) as usize).map(|k| self.whereabouts(c, now, k as f32 * EVERY)).collect(),
        };
        self.others.iter().filter(minds).map(track).collect()
    }

    /// How much too near one of them she comes ([`crowding`]) if she is steered so from now on (compass radians).
    fn crowds_on(&self, ship: &Ship, tracks: &[Track], course: f32) -> f32 {
        let (c, (speed, set)) = (&ship.craft, self.way(ship));
        crowding(tracks, LOOKS_AHEAD, |t| {
            let to = turning(c.heading, wrap(course - c.heading), c.length, speed, t);
            (c.x + to.0 + set.0 * t, c.y + to.1 + set.1 * t)
        })
    }

    /// The same if she is steered so and the word is given in `wait` seconds to put her about; and where her helm goes
    /// over.
    fn crowds_about(&self, ship: &Ship, tracks: &[Track], way: Way, course: f32, wait: f32) -> (f32, (f32, f32)) {
        let (c, (speed, set)) = (&ship.craft, self.way(ship));
        let first = wait + if way == Way::Tack { TO_THE_BRACES } else { 0.0 };
        let on = |t: f32| {
            let to = turning(c.heading, wrap(course - c.heading), c.length, speed, t);
            (c.x + to.0 + set.0 * t, c.y + to.1 + set.1 * t)
        };
        let over = on(first);
        let turn = Turn { way, from: self.tack(course), at: over, heading: course, speed, sail: ship.set.max(ship.orders.sail), when: 0.0 };
        let going = Going { turn, length: c.length, close: ai::pointing(ship), wind: self.wind };
        let crowds = crowding(tracks, first + SAILS_ON * going.length_in(), |t| {
            if t <= first {
                return on(t);
            }
            let to = going.after(t - first);
            (over.0 + to.0 + set.0 * (t - first), over.1 + to.1 + set.1 * (t - first))
        });
        (crowds, over)
    }

    /// Steer her for `want`, or as near it as the wind, the water ahead and the ships about her allow. What lies on the
    /// other tack she goes about for, if there is room to and the sail to tack with is on her; if not she stands on by
    /// the wind until there is.
    fn steer(&self, ship: &mut Ship, want: f32) {
        let eye = self.eye();
        let rel = ai::lies(ship, eye);
        let across = |h: f32| about::crosses(rel, wrap(h - eye));
        // (She cannot be steered clear of anybody while she goes about.)
        let tracks = if ship.about.is_some() { Vec::new() } else { self.tracks(ship, 2.0 * LOOKS_AHEAD) };
        let about = |way: Way| self.crowds_about(ship, &tracks, way, ship.craft.heading, 0.0).0;
        let not_yet = |way: Way| ship.about.is_none() && (about(way) > TOO_CLOSE || (way == Way::Tack && ship.set < ship.orders.sail - 0.05));
        let want = if across(want).is_some_and(not_yet) { eye + rel.signum() * by_the_wind(ship).max(rel.abs()) } else { want };
        let against = |h: f32| SHEERS_OFF * across(h).map_or_else(|| self.crowds_on(ship, &tracks, h), about).powi(2);
        ship.orders.course = Some(ai::lay(want, ship, self.sea, self.wind, against));
    }

    /// How she is to go about after a ship that put her helm over at `place` on the course `was`: the course to steer
    /// till then, on her old tack, and the seconds until he gives the word (none before `not_before`; a poor seaman is
    /// `late` with it). He wants to do it as near that place as may be, once she is up with it, going clear of the
    /// others.
    fn plan(&self, ship: &Ship, place: (f32, f32), was: f32, way: Way, not_before: f32, late: f32) -> (f32, f32) {
        let (c, eye) = (&ship.craft, self.eye());
        let (old, close, speed) = (self.tack(was), by_the_wind(ship), self.way(ship).0);
        let first = if way == Way::Tack { TO_THE_BRACES } else { 0.0 };
        let ahead = (place.0 - c.x) * was.sin() - (place.1 - c.y) * was.cos();
        let tracks = self.tracks(ship, 3.0 * LOOKS_AHEAD);
        let mut best = (f32::MAX, was, 0.0);
        for sheer in -2..=4i32 {
            let off = (wrap(was - eye) * old).max(close) + 10f32.to_radians() * sheer as f32;
            if off < close || off > 2.6 {
                continue;
            }
            let course = eye + old * off;
            let there = (ahead / (speed * (course - was).cos().max(0.3)) - first + late).max(not_before).max(0.0);
            for longer in [0.0, 20.0, 40.0, 70.0, 100.0] {
                let (crowds, at) = self.crowds_about(ship, &tracks, way, course, there + longer);
                let costs = (at.0 - place.0).hypot(at.1 - place.1) + STANDS_ON * crowds.powi(2) + LEAVES_LINE * sheer.abs() as f32;
                if costs < best.0 {
                    best = (costs, course, there + longer);
                }
            }
        }
        (best.1, best.2)
    }

    /// Her guns are fought as they bear: the nearest enemy in range is the mark.
    fn fight(&self, ship: &mut Ship) {
        let me = (ship.craft.x, ship.craft.y);
        let foe = self.others.iter().filter(|c| c.faction != ship.faction && !c.struck).map(|c| (c.id, (c.x - me.0).hypot(c.y - me.1))).min_by(|a, b| a.1.total_cmp(&b.1));
        match foe {
            Some((id, r)) if r < 2500.0 => {
                ship.orders.quarters = true;
                ship.orders.target = Some(id);
                ship.orders.fire = if r < 1500.0 { Fire::AtWill } else { Fire::Hold };
            }
            _ => {
                ship.orders.quarters = false;
                ship.orders.fire = Fire::Hold;
            }
        }
    }
}

// ------------------------------------------------------------ keeping station

/// As near the wind as she will lie, and a hair more, so that rounding does not take it for nearer (radians).
fn by_the_wind(ship: &Ship) -> f32 {
    ai::pointing(ship) + 0.005
}

/// How far off the wind's eye (radians) the way lies that she makes good by the wind: by trial, some four degrees more
/// than she is told to lie, all told.
fn makes_good(ship: &Ship) -> f32 {
    ai::pointing(ship) + 0.07
}

/// He reckons no further ahead than this (s) where he will meet a place that moves.
const MEETS: f32 = 300.0;
/// What he counts on her making by the wind, of what she can at her best (`about::makes`): on one tack or the other the
/// stream takes some of it from her.
const COUNTS_ON: f32 = 0.8;
/// A board shorter than this (s) is not worth going about for, nor a place that takes longer than this to work up to.
/// (By the wind she gains a metre or less to windward in a second, and going about twice costs her a hundred and more.)
const SHORT_BOARD: f32 = 150.0;
const LONG_BEAT: f32 = 1800.0;

/// The course that brings her to a place `to` metres east and south of her that moves over the ground at `moves` (m/s):
/// where she can meet it. If that is nearer the wind than she will lie she works up to it in two boards: the first on
/// the tack that is not that of the ship she follows (`keeps`), until she can lay the place on the other, so that she
/// comes up to it from astern. None if that would take her too long, because the place gets to windward nearly as fast
/// as she does; or if she is on her last board already, and has only to stand on.
fn make_for(cap: &Captain, ship: &Ship, to: (f32, f32), moves: (f32, f32), keeps: f32, v: &View) -> Option<f32> {
    let c = &ship.craft;
    let set = v.sea.current(c.x, c.y);
    let w = (moves.0 - set.0, moves.1 - set.1);
    let best = about::makes(ship, 1.0, v.wind.0.hypot(v.wind.1)).max(0.5);
    let mut t = 0.0;
    for _ in 0..4 {
        t = ((to.0 + w.0 * t).hypot(to.1 + w.1 * t) / best).min(MEETS);
    }
    let want = (to.0 + w.0 * t).atan2(-(to.1 + w.1 * t));
    let (eye, close) = (v.eye(), by_the_wind(ship));
    if wrap(want - eye).abs() >= close {
        return Some(want);
    }
    // What she gains on the place in a second on either tack, and so how long she needs on each to get there.
    let (here, speed) = (ai::lies(ship, eye).signum(), COUNTS_ON * best);
    let gains = |side: f32| {
        let h = eye + side * makes_good(ship);
        (speed * h.sin() - w.0, -speed * h.cos() - w.1)
    };
    let (this, other) = (gains(here), gains(-here));
    let det = this.0 * other.1 - this.1 * other.0;
    let boards = |d: (f32, f32)| ((d.0 * other.1 - d.1 * other.0) / det, (this.0 * d.1 - this.1 * d.0) / det);
    // Each time she goes about the place moves on, and she falls to leeward: much further if she will have to wear.
    let way = if about::chances_under(ship, v.sea, v.wind, 1.0) >= cap.wants_to_stay() { Way::Tack } else { Way::Wear };
    let takes = TAKES * c.length / speed;
    let going = |side: f32, d: (f32, f32)| {
        let by = laid_out(eye + side * makes_good(ship), side, c.length, gone(way, TAKES));
        (d.0 + w.0 * takes - by.0, d.1 + w.1 * takes - by.1)
    };
    let back = going(-keeps, to);
    if here != keeps {
        // On the board that takes her away from him: about, as soon as she can lay the place on the other tack.
        return Some(eye + close * if boards(back).0 <= 0.0 { keeps } else { here });
    }
    // (Not so soon after the last time that she has not her way again.)
    let ready = ship.turn.map_or(true, |t| c.scene.clock.seconds() - t.when > (ALL_HER_WAY * c.length / best) as f64);
    let (off, both) = (boards(back).1, boards(going(keeps, back)));
    let all = 2.0 * takes + both.0.max(0.0) + both.1;
    (ready && off > SHORT_BOARD && both.0 > -takes && all < LONG_BEAT).then_some(eye - close * keeps)
}

/// How far a captain lets her stray from her place (m): the legacy 40 for the best of them and 160 for the worst.
fn slack(cap: &Captain) -> f32 {
    40.0 + 120.0 * (1.0 - cap.skill)
}

/// Her place must lie so much further to windward than that (m) before he makes a board for it: she loses as much by
/// going about twice.
const WORTH_A_BOARD: f32 = 100.0;
/// A place so far astern of her (m) comes up to her by itself; to one further off she turns back.
const LETS_COME_UP: f32 = 700.0;
/// A ship that goes slower than this through the water (m/s) is not going to come up to anybody; and one slower than
/// this lies to, or is as good as stopped, and those who keep station on her lie to as well.
const COMES_UP: f32 = 1.7;
const LIES_TO: f32 = 1.3;
/// Within so many times the slack he allows himself he takes the way off her for his place, if it is not to windward:
/// with all her sail on her she would run through it.
const EASES_FOR_IT: f32 = 4.0;
/// The wind is well aft of a ship that has her head so far from it (radians).
const WELL_AFT: f32 = 2.0;
/// She goes past it, and does not only drive along with the other, if she has so much way that the other has not (m/s).
const PASSES: f32 = 1.0;
/// He edges into his leader's wake as if to be in it so far ahead (m).
const EASES_IN: f32 = 250.0;

/// The course another ship is on: her head; or, until it is through the wind when she goes about, her head as she put
/// her helm over.
fn course_of(c: &Contact, v: &View) -> f32 {
    let off = wrap(c.heading - v.eye());
    let still = |t: &Turn| off * t.from >= 0.0 || if t.way == Way::Tack { off.abs() < 1.0 } else { off.abs() > 2.0 };
    c.turn.filter(|t| c.seen && still(t)).map_or(c.heading, |t| t.heading)
}

/// Keep station so many metres astern of `lead` (SIG-03: "form line", "come within hail"; a prize on her captor).
pub fn keep_station(cap: &mut Captain, ship: &mut Ship, lead: &Contact, gap: f32, v: &View) {
    let on = course_of(lead, v);
    keep(cap, ship, lead, on, (-gap * on.sin(), gap * on.cos()), v);
}

/// Keep the bearing and the distance he had of `lead` when they wore together. While a signal to go about holds him he
/// stands on on the new tack, whether she is on it or not.
pub fn keep_company(cap: &mut Captain, ship: &mut Ship, lead: &Contact, off: (f32, f32), v: &View) {
    let on = course_of(lead, v);
    let ordered = cap.held.is_some_and(|h| h.effect.goes_about().is_some() && h.acted);
    if ordered && v.tack(on) != ai::lies(ship, v.eye()).signum() {
        ship.orders.sail = 0.75;
        v.steer(ship, ship.orders.course.unwrap_or(ship.craft.heading));
        v.fight(ship);
        return;
    }
    keep(cap, ship, lead, on, off, v);
}

/// Keep her place, `off` metres east and south of `lead`, who is on the course `on`. Near it he takes that course, edges
/// into the place from the side, and eases her sheets or cracks on to match the other's speed and close the distance
/// along her wake; if it is astern of her he lets it come up. From further off she makes for it under all sail
/// ([`make_for`]). How far he lets her stray goes by his skill. If the other lies to, so does he, once he is there. Her
/// guns are fought as they bear.
fn keep(cap: &mut Captain, ship: &mut Ship, lead: &Contact, on: f32, off: (f32, f32), v: &View) {
    v.fight(ship);
    let (c, slack, eye) = (&ship.craft, slack(cap), v.eye());
    let to = (lead.x + off.0 - c.x, lead.y + off.1 - c.y);
    let (ahead, right) = (to.0 * on.sin() - to.1 * on.cos(), to.0 * on.cos() + to.1 * on.sin());
    let (dist, up) = (to.0.hypot(to.1), to.0 * eye.sin() - to.1 * eye.cos());
    // How fast the other goes; or will, if she has been about lately and has not her way again.
    let set = v.sea.current(lead.x, lead.y);
    let gathers = v.going(lead, c.scene.clock.seconds(), ALL_HER_WAY).map(|(g, _)| g.makes());
    let hers = (lead.vx - set.0).hypot(lead.vy - set.1).max(gathers.unwrap_or(0.0));
    let moves = if gathers.is_some() { (hers * on.sin() + set.0, -hers * on.cos() + set.1) } else { (lead.vx, lead.vy) };
    // (Going past it, with the rest of the way to windward and not worth another board: that is as near as he will come.)
    let by = (c.vx - lead.vx, c.vy - lead.vy);
    let passes = by.0.hypot(by.1) > PASSES && by.0 * to.0 + by.1 * to.1 < 0.0;
    let there = match cap.heaved {
        true => 2.0 * slack + WORTH_A_BOARD,
        false if up > 0.0 && passes => slack + WORTH_A_BOARD,
        false => slack,
    };
    if hers < LIES_TO && dist < there && ship.about.is_none() {
        (ship.orders.heave_to, cap.heaved) = (true, true);
        return;
    }
    cap.gets_under_way(ship);
    // (Running down to her, with the wind well aft, he has only to put his helm over to be on her tack.)
    let rel = ai::lies(ship, eye);
    let across = about::crosses(rel, wrap(on - eye));
    let same = across.is_none();
    let runs_down = across == Some(Way::Wear) && rel.abs() > WELL_AFT && ship.about.is_none();
    let comes_up = ahead < 0.0 && ahead > -LETS_COME_UP && right.abs() < LETS_COME_UP && hers > COMES_UP;
    // (He begins to round up for it while there is room to: coming down on it across her course, he would be past it
    // and to leeward before his ship had swung.)
    let rounds_in = ship.craft.length / SWINGS * (1.0 - (on - ship.craft.heading).cos());
    let near = up < slack + WORTH_A_BOARD && ((same || runs_down) && dist <= 2.0 * slack + rounds_in || same && comes_up);
    let far = if near { None } else { make_for(cap, ship, to, moves, v.tack(on), v) };
    let want = far.unwrap_or_else(|| {
        let side = if right.abs() > 0.25 * slack { right } else { 0.0 };
        let want = on + (side / EASES_IN).atan();
        // (No nearer the wind than she will lie: she keeps her luff, and does not go about for it.)
        let (tack, close) = (v.tack(on), by_the_wind(ship));
        if wrap(want - eye) * tack < close { eye + tack * close } else { want }
    });
    let want_speed = (lead.vx.hypot(lead.vy) + 0.02 * ahead).clamp(0.0, 12.0);
    let all_sail = far.is_some() && (up > slack || dist > EASES_FOR_IT * slack);
    ship.orders.sail = if all_sail { 1.0 } else { (ship.orders.sail + 0.03 * (want_speed - ship.craft.speed()) * v.dt).clamp(0.1, 1.0) };
    v.steer(ship, want);
}

// ------------------------------------------------------------ going about by signal

/// The poorest seaman is so late with the word (s).
const LATE: f32 = 15.0;
/// Told to tack her, he does if he gives her these chances (`about::chances`), and otherwise wears. With these she is
/// sure to stay, and wants no more sail for it.
const TOLD_TO_TACK: f32 = 1.0;
const SURE_TO_STAY: f32 = 1.25;
/// A ship's head is through the wind, by the bow or by the stern, once it is so far past it (radians).
const THROUGH: f32 = 0.35;

/// "Tack in succession" (No. 5) after ship `on`, until it is done.
pub fn in_succession(cap: &mut Captain, ship: &mut Ship, on: usize, v: &View) {
    let Some(lead) = v.others.iter().find(|c| c.id == on).copied() else { return };
    let eye = v.eye();
    let rel = ai::lies(ship, eye);
    let old = cap.held.and_then(|h| h.tack).unwrap_or(rel.signum());
    // Her helm is over, or she is about: he sets about it. (If she comes to nothing he is in the line again.)
    let hers = wrap(lead.heading - eye);
    let through = hers * old < 0.0 && (THROUGH..PI - THROUGH).contains(&hers.abs());
    let turn = lead.turn.filter(|t| t.from == old);
    // (If he is going about on his own account, to get to his place, that says nothing of her.)
    let his_own = ship.about.is_some() && cap.held.map_or(true, |h| h.tack.is_none());
    let begun = !his_own && (through || turn.is_some());
    if let Some(h) = cap.held.as_mut() {
        h.tack = begun.then_some(old);
    }
    if !begun {
        keep_station(cap, ship, &lead, LINE_GAP * number(ship, on, v.others) as f32, v);
        // (On her tack he waits there for her to begin, and makes no board of his own for his place meanwhile.)
        if ship.about.is_none() && rel * hers > 0.0 && ship.orders.course.is_some_and(|c| about::crosses(rel, wrap(c - eye)).is_some()) {
            v.steer(ship, eye + rel.signum() * by_the_wind(ship).max(rel.abs()));
        }
        return;
    }
    v.fight(ship);
    if ship.about.is_some() {
        return;
    }
    // (Running, a ship is on the other tack with hardly a yard to move: then he only follows her.)
    let across = about::crosses(rel, hers);
    if rel * old < 0.0 || (through && across.is_none()) {
        return done(cap, ship, &lead);
    }
    if cannot(cap, ship, &lead) {
        return;
    }
    // (No more sail than she wants to stay: he has to keep off the ships ahead of him.)
    ship.orders.sail = if about::chances(ship, v.sea, v.wind) > SURE_TO_STAY { ship.orders.sail.max(0.75) } else { 1.0 };
    let c = &ship.craft;
    let (place, was) = turn.map_or(((c.x, c.y), c.heading), |t| (t.at, t.heading));
    let wore = turn.map_or(across == Some(Way::Wear), |t| t.way == Way::Wear);
    let way = if wore { Way::Wear } else { about::choose(ship, v.sea, v.wind, TOLD_TO_TACK) };
    // (Not before she is through the wind: she may miss stays yet.)
    let not_before = match v.going(&lead, c.scene.clock.seconds(), SAILS_ON) {
        _ if through => 0.0,
        going => going.map_or(0.0, |(g, since)| THROUGH_IT * g.length_in() - since).max(1.0),
    };
    let (course, wait) = v.plan(ship, place, was, way, not_before, LATE * (1.0 - cap.skill));
    if wait <= 0.0 {
        ship.orders.about = Some(way);
    } else {
        ship.orders.course = Some(ai::sailable(course, ship, v.sea, v.wind));
    }
}

/// Seconds after which he takes it that the flags of a ship he cannot see any more are down.
const DOWN_BY_NOW: f32 = signals::FLY_SECONDS;

/// "Wear together" (No. 6) is carried out by all who have read it as the flags come down, for that is what makes it
/// together: the moment he sees them go he gives the word. Made to him alone it is done at once. A captain who has not
/// taken it in by then is late.
pub fn word(cap: &mut Captain, ship: &Ship, others: &[Contact]) {
    let Some(h) = cap.held.filter(|h| h.effect == Effect::WearTogether && h.understood && !h.acted && h.tack.is_none()) else { return };
    let Some(lead) = others.iter().find(|c| c.id == h.from && c.faction == ship.faction && !c.struck) else { return };
    let flying = if lead.seen { h.hoist.is_some() && lead.flies == h.hoist } else { signals::hold_seconds(cap.discipline) - h.left < DOWN_BY_NOW };
    if (flying && !h.alone) || matches!(cap.mission, Mission::Struck | Mission::Repel) {
        return;
    }
    cap.mission = Mission::GoAbout(Way::Wear);
    if !h.alone {
        cap.line = Some(Line { on: lead.id, place: Place::Off(ship.craft.x - lead.x, ship.craft.y - lead.y) });
    }
}

/// Put her about where she is, by signal: all together as the flags come down (No. 6), or she alone.
pub fn go_about(cap: &mut Captain, ship: &mut Ship, way: Way, v: &View) {
    let mine = ai::lies(ship, v.eye()).signum();
    let Some(h) = cap.held.as_mut() else { return };
    let Some(lead) = v.others.iter().find(|c| c.id == h.from) else { return };
    let old = *h.tack.get_or_insert(mine);
    v.fight(ship);
    if ship.about.is_some() {
        return;
    }
    if mine != old {
        return done(cap, ship, lead);
    }
    if cannot(cap, ship, lead) {
        return;
    }
    ship.orders.sail = ship.orders.sail.max(0.75);
    let way = match way {
        Way::Tack => about::choose(ship, v.sea, v.wind, TOLD_TO_TACK),
        Way::Wear if about::room_to_wear(ship, v.sea, v.wind) => Way::Wear,
        Way::Wear => Way::Tack,
    };
    // (The others do the same at the same time: he looks only that he is not right on top of one.)
    if v.crowds_about(ship, &v.tracks(ship, 2.0 * LOOKS_AHEAD), way, ship.craft.heading, 0.0).0 < ON_TOP_OF {
        ship.orders.about = Some(way);
    } else {
        v.steer(ship, ship.craft.heading);
    }
}

/// She is about: the signal is carried out, and for what is left of its time he keeps his place on the new tack.
fn done(cap: &mut Captain, ship: &mut Ship, lead: &Contact) {
    let Some(h) = cap.held.as_mut().filter(|h| !h.acted) else { return };
    h.acted = true;
    if lead.seen {
        let onto = about::tack_name(-h.tack.unwrap_or(1.0));
        ship.notes.push(Note { text: format!("The {} is about, on the {onto} tack.", ship.name), urgent: h.from == 0 });
    }
    cap.thinks_again();
}

/// She cannot be put about at all: it is plain to the ship that signalled, and is said once.
fn cannot(cap: &mut Captain, ship: &mut Ship, lead: &Contact) -> bool {
    let Some((why, _)) = about::hindered(ship) else { return false };
    if let Some(h) = cap.held.as_mut().filter(|h| !h.told && lead.seen) {
        h.told = true;
        let why = why[..1].to_lowercase() + &why[1..];
        ship.notes.push(Note { text: format!("The {} does not go about: {why}.", ship.name), urgent: h.from == 0 });
    }
    true
}
