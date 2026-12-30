//! Going about: tacking (SAIL-08) and wearing (SAIL-09), as evolutions that hands carry out step by
//! step, that take their time, and of which the first can fail.
//!
//! After `docs/legacy/10_naval_primer.md` s2. To come onto the other tack a ship puts either her bow
//! through the wind or her stern:
//!
//! - **Tacking**: *"Ready about!"*, and the hands run to the braces while she is kept clean full to
//!   gather way. *"Helm's a-lee!"*: the head sheets fly and she comes up into the wind. *"Mainsail
//!   haul!"* a point or so from its eye: the after yards are hauled round while the fore sails still
//!   becalm them, and the fore yards, left as they were and now flat aback, push her bow on through.
//!   *"Let go and haul!"*: the fore yards follow. Little ground is lost, but her way is, and she
//!   has to gather it again on the new tack.
//! - **Wearing**: *"Up helm!"*, and she turns her stern to the wind, the long way round, the after
//!   yards edge to the wind until it is behind her. It takes her well to leeward, but it needs no way
//!   on her and does not fail.
//!
//! **Nothing here says whether she comes round.** Her rudder, her yards and the wind in them do
//! (`tachyon::craft`), and what this module adds: how fast the yards swing with the hands there are at
//! the braces and the wind there is in the sails ([`haul`]), and the seas on her bow, which stop her and
//! throw her head off ([`seas`]). So she **misses stays** for the reasons a ship did: too little way on
//! her, too much sea for her size, too few hands, or the word given too soon or too late by an officer
//! who misjudges it ([`About::new`]). If she stops with her head in the wind's eye and will turn neither
//! way she is **in irons**, and lies there, taken aback and going astern, until the head yards have
//! boxed her off on one tack or the other.
//!
//! **Who begins it.** The order ([`Orders::about`](crate::ship::Orders)), or a course ordered on the
//! other tack: no quartermaster can steer that by himself, so the hands are called and the officer of
//! the deck, or her captain, picks the way ([`choose`]). The only changes of tack made without them are
//! those of a ship running, whose yards are nearly square and hardly have to move ([`crosses`]).
//!
//! The wind and its sides: `rel` is her head from the wind's eye, + when the wind is on her larboard
//! side (the larboard tack). Within an evolution everything is told from the tack she leaves: `old` is
//! + on that side and - on the other, and a yard's place is its angle from the keel on that side, from
//! [`SHARP`] (braced sharp up on the old tack) through a right angle (square) to `PI - SHARP` (sharp up
//! on the new).

use crate::crew::{self, Role};
use crate::data::Rig;
use crate::mess::{self, Business};
use crate::ship::{wrap, Note, Ship};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tachyon::craft::{Floating, Medium};
use tachyon::life::mind::Task;
use tachyon::prelude::*;
use tachyon::sea::Sea;

/// The sharpest her yards brace up, from the keel line (radians): about five points.
pub const SHARP: f32 = 0.95;
/// Yards that have to swing further than this (radians) to bring her onto the other tack before the
/// wind are work for all the hands: less is trimmed as she goes.
const SWING: f32 = 45.0 * PI / 180.0;

/// The helm put down to tack her (radians): not hard over, which would only stop her.
const DOWN: f32 = 0.5;
/// She is kept so much off the wind (radians) while she gathers way to tack.
const CLEAN_FULL: f32 = 4.0 * PI / 180.0;
/// And on the new tack, if no course has been given, so much off the nearest she lies.
const FREE: f32 = 3.0 * PI / 180.0;
/// Where a good officer gives the word for the after yards (radians short of the wind's eye), and for the head
/// yards (radians past it that she will swing to of herself).
const HAUL_AT: f32 = 16.0 * PI / 180.0;
const LET_GO_AT: f32 = 60.0 * PI / 180.0;
/// With no way on her nothing much stops her swing: she goes on turning for about so many seconds as fast as
/// she does, and he reckons with that.
const COASTS: f32 = 20.0;
/// How far out (radians, one standard deviation) one who knows nothing would be; and how long (s) he
/// would take to see that she goes astern and have the helm shifted, over the [`SEES`] of a good one.
const MISJUDGES: f32 = 20.0 * PI / 180.0;
const SLOW_TO_SEE: f32 = 30.0;
const SEES: f32 = 3.0;

/// Square metres of canvas to a hand at the braces: with so many she is worked as she should be
/// (the sheets of a fore-and-aft rig take fewer).
const TO_A_HAND: f32 = 40.0;
const TO_A_HAND_CUTTER: f32 = 90.0;
/// How many times that number are told off when there are the men for it; and the most that a crowd of
/// them helps.
const TOLD_OFF: f32 = 2.0;
const CROWD: f32 = 1.5;
/// The wind (m/s) that makes a yard with its sail full or aback so many times heavier to haul.
const HEAVY_AT: f32 = 12.0;
const HEAVY: f32 = 3.0;

/// Seconds the hands there should be take to let the head sheets fly.
const LETS_FLY: f32 = 4.0;

/// A ship that has been on the ground must have been off it so long (s) before the hands are called: one that
/// pounds on a bank is afloat every other minute.
const OFF_THE_GROUND: f64 = 40.0;
/// With less of her canvas set than this she is not worked at all.
const NO_SAIL: f32 = 0.05;

/// The least and the most seconds before the helm goes down: for the pipe, and to wait for the hands
/// and for way on her.
const PIPED: f32 = 8.0;
const WAITS: f32 = 75.0;
/// Seconds after which it is given up for want of wind.
const GIVEN_UP: f32 = 1200.0;
/// Headway (m/s) with which her helm has hold of her again on the new tack; in light airs, half of what she can make.
const UNDER_WAY: f32 = 0.8;
/// The longest (s) she is nursed up to her course after it, before she is steered as at any other time.
const BROUGHT_TO: f32 = 120.0;
/// How long (s) her officers remember that she has missed stays, and would sooner wear.
pub const ONCE_BITTEN: f64 = 420.0;
/// The chances ([`chances`]) your own officer of the deck wants to tack her for a course you have ordered.
const OFFICER_WANTS: f32 = 1.15;

/// The seas on her bow: how they stop her, and how they throw her head off (see [`seas`]).
const STOPS: f32 = 0.7;
const THROWS: f32 = 0.015;

/// Which end of her goes through the wind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Her bow: tacking.
    Tack,
    /// Her stern: wearing.
    Wear,
}

/// How far the evolution has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The hands run to the braces. Tacking, she is kept clean full; wearing, the helm is up already.
    Ready,
    /// Tacking: the helm is down, the head sheets fly, and she comes up into the wind.
    Helm,
    /// The after yards swing.
    After,
    /// The head yards swing.
    Fore,
    /// She is about, and gathers way on the new tack: the hands go back to what they were doing.
    Fills,
    /// She lies in the wind's eye with no way on her: the head yards box her off.
    Irons,
    /// She has missed stays, or it was belayed: she falls off again on the tack she was on.
    Missed,
}

/// Whose braces a hand hauls on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gang {
    Fore,
    After,
}

/// A man told off for it (his place in `Ship::people`), and where he stands to haul (none for a man of
/// a big ship who is not embarked: he is counted where he should be, as at the guns).
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub i: usize,
    pub gang: Gang,
    pub post: Option<Pos>,
}

/// What she has done, all told: for the log, the panel and the soaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub tacked: u32,
    pub wore: u32,
    pub missed: u32,
    pub irons: u32,
}

/// What can be seen of it from another ship, for the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    Goes(Way),
    Irons,
    Missed,
}

impl Seen {
    /// "The Dexo ..."
    pub fn words(self) -> &'static str {
        match self {
            Seen::Goes(Way::Tack) => "puts her helm down: she is going about",
            Seen::Goes(Way::Wear) => "bears up: she is wearing round",
            Seen::Irons => "hangs in the wind's eye with her sails aback: she is in irons",
            Seen::Missed => "has missed stays, and falls off again",
        }
    }
}

/// Where a ship's helm was put over to go about, how she lay then, and when: what the ships in company with her go by
/// (`company`), who see it, or see it by her wake for a while after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub way: Way,
    /// The tack she left: +1 the larboard, -1 the starboard.
    pub from: f32,
    pub at: (f32, f32),
    /// Her head (compass radians), her speed (m/s) and her canvas (0..1) then, and the second of the clock.
    pub heading: f32,
    pub speed: f32,
    pub sail: f32,
    pub when: f64,
}

/// A ship going about.
#[derive(Clone, Debug)]
pub struct About {
    pub way: Way,
    pub step: Step,
    /// The tack she leaves: +1 the larboard, -1 the starboard.
    pub from: f32,
    /// How far off the wind she is to lie on the new one (radians), and how far off it she lay when it began.
    pub lie: f32,
    stood: f32,
    /// Seconds since the order, and since this step began.
    pub secs: f32,
    pub since: f32,
    pub hands: Vec<Hand>,
    /// The watch has changed, or a meal been called, or the drum beaten, while they were at the braces
    /// (`Ship::assign`): once they are let go everybody goes where he should be by now.
    pub wanted_elsewhere: bool,
    /// How the head yards and the after yards are braced (see the module).
    pub fore: f32,
    pub after: f32,
    /// Boxed off: back onto the tack she was on, not round onto the new one.
    pub back: bool,
    /// She lay in irons on the way.
    pub hung: bool,
    /// How much of her jib still draws (0..1): its sheet is let fly by the hands who are there to do it.
    jib: f32,
    /// On the new tack, she is falling off well past her course.
    falls_off: bool,
    /// The officer's judgement of this one: where he gives the two words, and how soon he sees that she goes astern.
    haul_at: f32,
    let_go_at: f32,
    sees_in: f32,
    /// How far off the wind's eye she was when the helm went down, and how near it she has come; for how long she
    /// has been falling off again, has lain dead, and has gone the other way through the water from the one the
    /// helm is put for.
    put: f32,
    nearest: f32,
    falls: f32,
    dead: f32,
    otherwise: f32,
    /// The helm is put for sternway.
    shifted: bool,
    /// She was told to belay it.
    belayed: bool,
    /// The course that was laid for her when it was ordered without one: it goes with the wind till another is given.
    laid: Option<f32>,
}

/// Compass bearing (radians) the wind blows from.
fn eye_of(wind: (f32, f32)) -> f32 {
    wind.0.atan2(-wind.1) + PI
}

/// "larboard" for +1, "starboard" for -1: the tack with the wind on that side.
pub fn tack_name(side: f32) -> &'static str {
    if side >= 0.0 { "larboard" } else { "starboard" }
}

/// How fast she goes ahead through the water (m/s; - astern).
pub fn headway(ship: &Ship, sea: &Sea) -> f32 {
    let c = &ship.craft;
    let (cur, (fwd, _)) = (sea.current(c.x, c.y), c.axes());
    (c.vx - cur.0) * fwd.0 + (c.vy - cur.1) * fwd.1
}

/// What has to go through the wind to bring her from `rel` to a course `want` off it (radians, signed),
/// the short way: her bow, her stern, or nothing. Nothing too if she is running and will be still: her
/// yards are near enough square to be trimmed as she goes.
pub fn crosses(rel: f32, want: f32) -> Option<Way> {
    if rel * want >= 0.0 {
        return None;
    }
    if rel.abs() + want.abs() < PI {
        return Some(Way::Tack);
    }
    let swings = |r: f32| FRAC_PI_2 - (r.abs() / 2.0).max(SHARP);
    (swings(rel) + swings(want) > SWING).then_some(Way::Wear)
}

/// The way she can be expected to make by the wind under the canvas she has set (m/s).
fn expects(ship: &Ship, wind: f32) -> f32 {
    makes(ship, ship.set, wind)
}

/// The way she makes by the wind with so much of her canvas set (0..1; m/s), less what the wind has taken of it
/// (`rigging`); never more than so long a hull goes through the water.
pub fn makes(ship: &Ship, set: f32, wind: f32) -> f32 {
    let k = if ship.class.rig() == Rig::Cutter { 1.06 - 0.03 * ship.class.length_m } else { 0.35 };
    let (mut all, mut draws) = (0.0, 0.0);
    for f in ship.craft.foils.iter().filter(|f| f.medium == Medium::Air) {
        all += f.area;
        draws += f.area * ship.rigging.share(&f.name);
    }
    let hull = 0.42 * (9.81 * ship.class.length_m).sqrt();
    (k * wind * (set.max(0.0) * draws / f32::max(all, 1.0)).sqrt()).min(hull)
}

/// How likely she is to stay: what her helm can do for her with the way she has, or can work up while the hands
/// run to the braces, against what the seas do to her head. Of 504 trials one in a hundred stayed under 0.8, three
/// in ten from there to 0.95, three in four about 1, and all over 1.15 (`docs/MECHANICS.md`, SAIL-08).
pub fn chances(ship: &Ship, sea: &Sea, wind: (f32, f32)) -> f32 {
    chances_under(ship, sea, wind, ship.set)
}

/// The same once she has so much sail on her (0..1).
pub fn chances_under(ship: &Ship, sea: &Sea, wind: (f32, f32), set: f32) -> f32 {
    let (now, keeps) = (headway(ship, sea), makes(ship, set, wind.0.hypot(wind.1)));
    // (More way than her canvas will keep on her is half gone before she is up to the wind.)
    let way = if now > keeps { 0.5 * (now + keeps) } else { now.max(0.85 * keeps) };
    let turns = 0.015 * way * way * ship.craft.draft();
    // (A cutter has no head yards to push her bow round.)
    let wants = if ship.class.rig() == Rig::Cutter { 4.4 } else { 3.2 };
    // In light airs there is no sea to throw her off, but she has hardly steerage way, a long ship the less.
    let steers = 1.5 * way / (0.2 + 0.012 * ship.class.length_m);
    (turns / (wants * THROWS * swell(sea)).max(1e-3)).min(steers)
}

/// g Hs^2 / 8: the sea's strength as it bears on a hull.
fn swell(sea: &Sea) -> f32 {
    let hs = sea.state().hs;
    9.81 * hs * hs / 8.0
}

/// Which way she is to go about, for a course she cannot be steered to: by the bow if her chances ([`chances`])
/// are as good as he who gives the word `wants`, or if there is no water to leeward to wear in; else by the stern.
/// After she has missed stays he wants a good deal better.
pub fn choose(ship: &Ship, sea: &Sea, wind: (f32, f32), wants: f32) -> Way {
    let now = ship.craft.scene.clock.seconds();
    let bitten = ship.missed.is_some_and(|t| now - t < ONCE_BITTEN);
    let wants = wants + if bitten { 0.5 } else { 0.0 };
    if chances(ship, sea, wind) >= wants || !room_to_wear(ship, sea, wind) { Way::Tack } else { Way::Wear }
}

/// What the officer of the deck says to tacking her now.
pub fn opinion(ship: &Ship, sea: &Sea, wind: (f32, f32)) -> &'static str {
    match chances(ship, sea, wind) {
        c if c >= OFFICER_WANTS => "she has way enough to stay",
        c if c >= 0.8 => "she may miss stays: more sail, or more way on her, would make it surer",
        _ => "she will hardly stay, with so little way on her in this sea: better wear",
    }
}

/// Why she cannot be put about at all now, if she cannot; and what would mend it, for you who can give the order.
pub fn hindered(ship: &Ship) -> Option<(&'static str, &'static str)> {
    let now = ship.craft.scene.clock.seconds();
    if ship.struck {
        Some(("Her colours are struck", ""))
    } else if ship.craft.state != Floating::Afloat || ship.touched.is_some_and(|t| now - t < OFF_THE_GROUND) {
        Some(("She is on the ground, or hardly off it", ""))
    } else if ship.fouled {
        Some(("She is fast to another ship", ": cut her free first (c)"))
    } else if ship.orders.heave_to {
        Some(("She lies hove to", ": get her under way first (H)"))
    } else if ship.set <= NO_SAIL {
        Some(("There is no sail on her to go about with", " (w)"))
    } else if !ship.people.iter().any(|p| p.role == Role::Helmsman && ship.able(p)) {
        Some(("There is nobody left to take the wheel", ""))
    } else {
        None
    }
}

/// Her helm is put over, for all to see: the tack she leaves, and where.
fn helm_over(ship: &mut Ship, way: Way, from: f32) {
    let c = &ship.craft;
    ship.turn = Some(Turn { way, from, at: (c.x, c.y), heading: c.heading, speed: c.speed(), sail: ship.set, when: c.scene.clock.seconds() });
}

/// The captain's own order to put her about (`v`, `V`), and what is answered. Given again before the helm goes
/// down it is belayed; and the other way may be ordered instead until then.
pub fn order(ship: &mut Ship, sea: &Sea, wind: (f32, f32), way: Way) -> String {
    if let Some((why, mend)) = hindered(ship) {
        return format!("{why}{mend}.");
    }
    if let Some((was, step)) = ship.about.as_ref().map(|a| (a.way, a.step)) {
        match step {
            Step::Ready if was == way => {
                ship.orders.course = Some(ship.craft.heading);
                return "Belay that: she keeps the tack she is on.".into();
            }
            Step::Ready | Step::Fills => {
                if let Some(a) = ship.about.take() {
                    stand_down(ship, &a);
                }
                if step == Step::Ready {
                    ship.orders.course = Some(ship.craft.heading);
                    ship.turn = None;
                }
            }
            Step::Irons => return "She is in irons: the hands are boxing her off already.".into(),
            Step::Missed => return "She has missed stays: let her gather way first.".into(),
            _ => return "She is in the middle of it: it must be gone through with.".into(),
        }
    }
    ship.orders.about = Some(way);
    match way {
        Way::Tack => format!("Ready about: {}.", opinion(ship, sea, wind)),
        Way::Wear if !room_to_wear(ship, sea, wind) => "Wear ship: but there is shoal water to leeward, where she will go.".into(),
        Way::Wear => "Wear ship: she comes round by the stern, and loses ground to leeward.".into(),
    }
}

/// Is there water enough to leeward to wear in: she needs about seven of her own lengths.
pub fn room_to_wear(ship: &Ship, sea: &Sea, wind: (f32, f32)) -> bool {
    let c = &ship.craft;
    let (m, needs) = (wind.0.hypot(wind.1).max(0.1), c.draft() + 1.0);
    (1..=7).all(|k| {
        let d = k as f32 * c.length;
        sea.water_depth(c.x + wind.0 / m * d, c.y + wind.1 / m * d) > needs
    })
}

/// How well it is conducted, 0..1: the best seaman of her officers who is on his feet, and how handy the
/// people are who carry out his word.
pub fn conduct(ship: &Ship) -> f32 {
    let officers = ship.people.iter().filter(|p| matches!(p.role, Role::Captain | Role::Master | Role::Lieutenant) && ship.able(p));
    let best = officers.map(|p| p.skill("seamanship")).fold(0.0, f32::max);
    let hands = ship.people.iter().filter(|p| sail_hand(p.role) && ship.able(p)).map(|p| p.skill("seamanship"));
    let (n, sum) = hands.fold((0, 0.0), |(n, s), x| (n + 1, s + x));
    0.5 * best + 0.5 * sum / n.max(1) as f32
}

/// Seamen whose work is the sails: at quarters it is they who leave their stations for the braces.
fn sail_hand(r: Role) -> bool {
    matches!(r, Role::Topman | Role::Waister | Role::BosunsMate | Role::Boatswain)
}

/// How many good hands it takes to work her yards as they should be.
pub fn wants(ship: &Ship) -> f32 {
    ship.class.canvas() / if ship.class.rig() == Rig::Cutter { TO_A_HAND_CUTTER } else { TO_A_HAND }
}

/// The station bill for going about (LIF-10): the seamen first, then the rest of the watch on deck; at
/// quarters the seamen, and as many men from the guns as it wants to make up the number. Turn about to
/// the head and the after braces.
fn bill(ship: &Ship) -> Vec<Hand> {
    let (quarters, deck) = (ship.orders.quarters, ship.starboard_on_deck());
    let wants = wants(ship);
    let rank = |r: Role| match r {
        r if sail_hand(r) => Some(0),
        Role::Marine | Role::Carpenter => Some(1),
        Role::Gunner | Role::Boy => Some(2),
        Role::GunCaptain if !quarters => Some(3),
        _ => None,
    };
    let could = |i: usize| {
        let p = &ship.people[i];
        let rank = rank(p.role)?;
        let here = match p.thing.and_then(|id| ship.craft.scene.life.get(id)) {
            Some(c) => !c.mind.asleep && c.caps.grasp > 0.3 && c.caps.moving > 0.3 && p.errand.is_none() && mess::free(p) && ship.pos_of(p).is_some_and(|at| at.z == ship.layout.deck_z),
            None => p.thing.is_none() && (quarters || p.starboard_watch == deck),
        };
        // (Of a gun's crew the last man can best be spared.)
        (here && ship.able(p)).then_some((rank, -(p.gun.map_or(0, |g| g.1 as i32)), i))
    };
    let mut men: Vec<(i32, i32, usize)> = (0..ship.people.len()).filter_map(could).collect();
    men.sort();
    let seamen = men.iter().filter(|m| m.0 == 0).count();
    let most = if quarters { seamen.max(wants.ceil() as usize) } else { (TOLD_OFF * wants).ceil() as usize };
    let mut told = [0usize; 2];
    let post = |i: usize, gang: Gang, told: &mut [usize; 2]| {
        ship.people[i].thing?;
        let posts = &ship.layout.braces[gang as usize];
        let n = &mut told[gang as usize];
        *n += 1;
        posts.get((*n - 1) % posts.len().max(1)).copied()
    };
    let gang = |k: usize| if k % 2 == 0 { Gang::After } else { Gang::Fore };
    men.into_iter().take(most).enumerate().map(|(k, m)| Hand { i: m.2, gang: gang(k), post: post(m.2, gang(k), &mut told) }).collect()
}

/// Is he at the braces?
fn there(ship: &Ship, h: &Hand) -> bool {
    let p = &ship.people[h.i];
    ship.able(p) && h.post.map_or(p.thing.is_none(), |post| ship.pos_of(p).is_some_and(|at| at.z == post.z && at.dist2d(post) <= 2))
}

/// How the hands of a gang who are at the braces do, against as many as she wants there: 1 is as it
/// should be.
pub fn haul(ship: &Ship, a: &About, gang: Gang) -> f32 {
    let one = |h: &Hand| {
        let p = &ship.people[h.i];
        let (strength, fatigue) = ship.physique(p);
        (0.4 + 0.6 * strength) * (1.0 - 0.4 * fatigue) * (0.6 + 0.8 * p.skill("seamanship")) * (1.0 - 0.5 * crew::flinch(p))
    };
    let pull: f32 = a.hands.iter().filter(|h| h.gang == gang && there(ship, h)).map(one).sum();
    (pull / (0.5 * wants(ship))).min(CROWD)
}

impl About {
    fn new(ship: &mut Ship, way: Way, from: f32, lie: f32, stood: f32) -> About {
        let out = (1.0 - conduct(ship)).max(0.0);
        // (Three throws together: mostly near the mark, now and then well out.)
        let mut error = || 2.0 * (0..3).map(|_| ship.rng.f32() - 0.5).sum::<f32>();
        let (haul, go) = (error(), error());
        About {
            way,
            step: Step::Ready,
            from,
            lie,
            stood,
            secs: 0.0,
            since: 0.0,
            hands: bill(ship),
            wanted_elsewhere: false,
            fore: SHARP,
            after: SHARP,
            back: false,
            hung: false,
            jib: 1.0,
            falls_off: false,
            haul_at: HAUL_AT + haul * out * MISJUDGES,
            let_go_at: (LET_GO_AT + go * out * MISJUDGES).max(0.0),
            sees_in: SEES + out * SLOW_TO_SEE,
            put: PI,
            nearest: PI,
            falls: 0.0,
            dead: 0.0,
            otherwise: 0.0,
            shifted: false,
            belayed: false,
            laid: None,
        }
    }

    fn go(&mut self, step: Step) {
        self.step = step;
        self.since = 0.0;
    }

    /// What she is doing, for the strip and the panels.
    pub fn words(&self) -> &'static str {
        match (self.way, self.step) {
            (_, Step::Irons) => "IN IRONS",
            (_, Step::Missed) if self.belayed => "belayed, falling off",
            (_, Step::Missed) => "MISSED STAYS, falling off",
            (Way::Tack, Step::Ready) => "READY ABOUT",
            (Way::Tack, Step::Helm) => "IN STAYS, helm a-lee",
            (Way::Tack, Step::After) => "IN STAYS, mainsail haul",
            (Way::Tack, Step::Fore) => "IN STAYS, let go and haul",
            (_, Step::Fills) => "about, gathering way",
            (Way::Wear, Step::Ready) => "WEARING, up helm",
            (Way::Wear, Step::After) => "WEARING, bearing away",
            (Way::Wear, _) => "WEARING, coming to",
        }
    }

    /// How far round the head yards and the after yards are (0..1).
    pub fn round(&self) -> (f32, f32) {
        let share = |at: f32| ((at - SHARP) / (PI - 2.0 * SHARP)).clamp(0.0, 1.0);
        (share(self.fore), share(self.after))
    }

    /// How many are told off for it, and how many of them are at the braces.
    pub fn muster(&self, ship: &Ship) -> (usize, usize) {
        (self.hands.len(), self.hands.iter().filter(|h| there(ship, h)).count())
    }

    /// The angle a yard is braced to (radians from fore and aft, as the engine has it) at a place of its swing.
    fn angle(&self, at: f32) -> f32 {
        let a = -self.from * at;
        if a > FRAC_PI_2 {
            a - PI
        } else if a <= -FRAC_PI_2 {
            a + PI
        } else {
            a
        }
    }

    /// And the place of an angle.
    fn place(&self, angle: f32) -> f32 {
        if angle * self.from <= 0.0 { angle.abs() } else { PI - angle.abs() }
    }
}

/// One tick of it, before the helm and the sails are worked: begin one if it is ordered or the course needs it,
/// and carry on the one in hand.
pub fn step(ship: &mut Ship, dt: f32, sea: &Sea, wind: (f32, f32)) {
    let eye = eye_of(wind);
    let rel = wrap(ship.craft.heading - eye);
    if ship.craft.state == Floating::Aground {
        ship.touched = Some(ship.craft.scene.clock.seconds());
    }
    if hindered(ship).is_some() {
        ship.orders.about = None;
        if let Some(a) = ship.about.take() {
            ship.turn = None;
            stand_down(ship, &a);
        }
        return;
    }
    let u = headway(ship, sea);
    if ship.about.is_none() && !begin(ship, sea, wind, eye, rel, u) {
        return;
    }
    let Some(mut a) = ship.about.take() else { return };
    a.secs += dt;
    a.since += dt;
    if a.laid.is_some() && a.laid == ship.orders.course {
        a.laid = Some((eye - a.from * a.lie).rem_euclid(TAU));
        ship.orders.course = a.laid;
    }
    // A new order in the middle of it: the course may be altered on the new tack; one on the old belays it, until
    // she is in stays.
    let on_new = |want: f32| want * a.from < 0.0;
    if let Some(want) = ship.orders.course.map(|c| wrap(c - eye)) {
        match a.step {
            _ if on_new(want) => a.lie = want.abs().max(crate::ai::pointing(ship)),
            // (She is about: from there it is a new evolution. Or she is going back there as it is.)
            Step::Fills => return,
            Step::Missed => {}
            Step::Irons => a.back = true,
            _ if a.way == Way::Wear || a.step == Step::Ready => {
                stand_down(ship, &a);
                ship.turn = None;
                ship.tell("Belay that: she stands on.", false);
                return;
            }
            Step::Helm if rel * a.from > a.haul_at => {
                a.belayed = true;
                a.go(Step::Missed);
            }
            _ => {
                a.laid = Some((eye - a.from * a.lie).rem_euclid(TAU));
                ship.orders.course = a.laid;
                ship.tell("She is in stays: it must be gone through with first.", false);
            }
        }
    }
    seas(ship, sea, dt);
    let old = rel * a.from;
    let falling = ship.craft.yaw_rate * a.from;
    // He sees that she goes astern, or has gathered headway again, in his own time, and has the helm shifted.
    a.otherwise = if (u < -0.1) != a.shifted && u.abs() > 0.1 { a.otherwise + dt } else { 0.0 };
    if a.otherwise > a.sees_in {
        (a.shifted, a.otherwise) = (!a.shifted, 0.0);
    }
    a.falls_off = COASTS * -falling - old > a.lie + 0.15;
    let over = match a.way {
        Way::Tack => tack(ship, &mut a, dt, old, falling, u, wind),
        Way::Wear => wear(ship, &mut a, old, falling),
    };
    if a.step == Step::Missed {
        ship.turn = None;
    }
    // (In a flat calm, or with nobody at the wheel, none of it may ever come to an end: then she is left as she lies.)
    if let Some(about) = over.or((a.secs > GIVEN_UP).then_some(a.step == Step::Fills)) {
        end(ship, a, about, eye);
        return;
    }
    ship.about = Some(a);
}

/// Begin one, if there is cause: the order; a course on the other tack; or she lies in the wind's eye with no way
/// on her, whatever brought her there, and has a course to be boxed off to.
fn begin(ship: &mut Ship, sea: &Sea, wind: (f32, f32), eye: f32, rel: f32, u: f32) -> bool {
    let close = crate::ai::pointing(ship);
    let course = ship.orders.course.map(|c| wrap(c - eye));
    let order = ship.orders.about.take();
    let (mut why, mut laid) = ("", None);
    // (To be boxed off to the tack of her course; or, if she has none she could lie, onto the other when it is ordered.)
    let boxed = course.filter(|w| w.abs() > close - 0.1).or(order.map(|_| if rel >= 0.0 { -close } else { close }));
    let (way, from, lie) = match (order, course) {
        _ if rel.abs() < IN_THE_EYE && u < 0.1 && boxed.is_some() => {
            let want = boxed.unwrap_or(close);
            let mut a = About::new(ship, Way::Tack, -want.signum(), want.abs(), rel.abs());
            if course != boxed {
                a.laid = Some((eye + want).rem_euclid(TAU));
                ship.orders.course = a.laid;
            }
            a.step = Step::Irons;
            a.hung = true;
            let trim = if rel * a.from >= 0.0 { SHARP } else { PI - SHARP };
            (a.fore, a.after) = (trim, trim);
            ship.gone_about.irons += 1;
            ship.seen.push(Seen::Irons);
            ship.tell("She lies in the wind's eye, all aback, with no way on her: she is in irons!", true);
            set_on(ship, a);
            return true;
        }
        (None, Some(want)) => match crosses(rel, want) {
            Some(Way::Tack) => {
                let way = choose(ship, sea, wind, OFFICER_WANTS);
                if way == Way::Wear {
                    why = "She is not likely to stay, and wears instead. ";
                }
                (way, rel.signum(), want.abs().max(close))
            }
            Some(Way::Wear) => (Way::Wear, rel.signum(), want.abs().max(close)),
            None => return false,
        },
        (Some(way), course) => {
            // Ordered: she is to lie as she lay, on the other tack, unless a course there has been given her.
            let from = if rel >= 0.0 { 1.0 } else { -1.0 };
            // (A little free of the wind, or its least shift would head her.)
            let given = course.filter(|w| w * from < 0.0);
            let lie = given.map_or(course.unwrap_or(rel).abs().max(close + FREE), |w| w.abs().max(close));
            laid = given.is_none().then_some((eye - from * lie).rem_euclid(TAU));
            ship.orders.course = laid.or(ship.orders.course);
            (way, from, lie)
        }
        (None, None) => return false,
    };
    let mut a = About::new(ship, way, from, lie, rel.abs());
    a.laid = laid;
    ship.seen.push(Seen::Goes(way));
    let onto = tack_name(-from);
    ship.tell(
        match way {
            Way::Tack => format!("\"Ready about!\" The hands run to the braces, to put her on the {onto} tack."),
            Way::Wear => format!("{why}\"Stand by to wear ship! Up helm!\" She bears away, to come round on the {onto} tack."),
        },
        false,
    );
    if way == Way::Wear {
        helm_over(ship, way, from);
    }
    set_on(ship, a);
    true
}

/// Within so much of the wind's eye (radians), with no way on her, she is in irons.
const IN_THE_EYE: f32 = 35.0 * PI / 180.0;

/// Send the hands to the braces.
fn set_on(ship: &mut Ship, a: About) {
    for h in &a.hands {
        if let Some(at) = h.post {
            mess::send(ship, h.i, Task::Stay { at }, Business::Braces);
        }
    }
    ship.about = Some(a);
}

/// Everybody back to what he was about, or to where he should be if that has changed.
fn stand_down(ship: &mut Ship, a: &About) {
    for h in &a.hands {
        if ship.people[h.i].errand.as_ref().is_some_and(|e| e.on == Business::Braces) {
            mess::go_back(ship, h.i);
        }
    }
    if a.wanted_elsewhere {
        ship.assign(ship.orders.quarters);
    }
}

/// How many of the hands told off are at the braces (0..1).
fn manned(ship: &Ship, a: &About) -> f32 {
    let (told, there) = a.muster(ship);
    there as f32 / told.max(1) as f32
}

/// Tacking, step by step. Some(true) when she is about, Some(false) when she is back where she was.
fn tack(ship: &mut Ship, a: &mut About, dt: f32, old: f32, falling: f32, u: f32, wind: (f32, f32)) -> Option<bool> {
    let close = crate::ai::pointing(ship);
    match a.step {
        Step::Ready => {
            // The word is given when the hands are there and she has gathered the way she can: but he does not wait for ever.
            let ready = manned(ship, a) >= 0.8 && u >= 0.8 * expects(ship, wind.0.hypot(wind.1));
            if (ready && a.since >= PIPED) || a.since >= WAITS {
                a.put = old;
                a.go(Step::Helm);
                helm_over(ship, Way::Tack, a.from);
                ship.tell("\"Helm's a-lee!\" The head sheets fly, and she comes up into the wind.", false);
            }
        }
        Step::Helm | Step::After => {
            a.nearest = a.nearest.min(old);
            if a.step == Step::Helm && old < a.haul_at {
                a.go(Step::After);
                ship.tell("\"Mainsail haul!\" The after yards swing round.", false);
            }
            if a.step == Step::After && old < 0.0 && COASTS * -falling - old > a.let_go_at {
                a.go(Step::Fore);
                ship.tell("\"Let go and haul!\" The head yards follow.", false);
                return None;
            }
            // Does she fall off again before she is through it? Or come up so far, and no nearer? (In light airs it
            // is long before her helm tells on her at all.)
            let came_up = a.put - a.nearest > 0.1;
            a.falls = match old > 0.0 {
                true if came_up && falling > 0.0005 && old > a.nearest + 0.05 => a.falls + dt,
                true if a.since > 60.0 && falling > -0.0005 => a.falls + 0.25 * dt,
                _ => 0.0,
            };
            if a.falls > 4.0 {
                a.go(Step::Missed);
                return None;
            }
            // Or does she lie dead in the wind's eye?
            a.dead = if u < 0.1 && old.abs() < IN_THE_EYE && falling.abs() < 0.004 { a.dead + dt } else { 0.0 };
            if a.dead > 12.0 {
                a.hung = true;
                a.back = old > 0.0 && falling > -0.001;
                a.go(Step::Irons);
                ship.gone_about.irons += 1;
                ship.seen.push(Seen::Irons);
                ship.tell("She hangs in the wind's eye, all aback, with no way on her: she is in irons!", true);
            }
        }
        Step::Fore => {
            if -old > close - 0.1 && a.after >= FRAC_PI_2 && (a.fore >= FRAC_PI_2 || a.falls_off) {
                a.go(Step::Fills);
                stand_down(ship, a);
                a.hands.clear();
                a.wanted_elsewhere = false;
                done(ship, a);
                return None;
            }
            // (Thrown back through the wind's eye; or she has swung right round, and has it on the old side from astern.)
            if old > 0.1 {
                a.go(Step::Missed);
            }
        }
        Step::Fills => {
            // (Her sails throw her head off till she has way on her: she is not left to that.)
            if u > UNDER_WAY.min(0.5 * expects(ship, wind.0.hypot(wind.1))) && (-old < a.lie + 0.25 || a.since > BROUGHT_TO) {
                return Some(true);
            }
        }
        Step::Irons => {
            // Whichever way she begins to fall off, the head yards help her.
            if old.abs() > 0.2 && old * falling > 0.0 && falling.abs() > 0.002 {
                a.back = old > 0.0;
            }
            // Boxed off far enough for her sails to fill, on one tack or the other: she can be trimmed on it.
            if old > close - 0.1 && !falling.is_sign_negative() {
                a.go(Step::Missed);
            } else if -old > IN_THE_EYE {
                a.go(Step::Fore);
            }
        }
        Step::Missed => {
            if old > close - 0.05 && u > 0.5 {
                return Some(false);
            }
            // (Her bow has fallen through the wind after all.)
            if old < 0.0 && old > -FRAC_PI_2 {
                a.go(Step::Fore);
            }
        }
    }
    None
}

/// Wearing, step by step.
fn wear(ship: &mut Ship, a: &mut About, old: f32, falling: f32) -> Option<bool> {
    match a.step {
        Step::Ready => {
            if (manned(ship, a) >= 0.8 && a.since >= 0.5 * PIPED) || a.since >= WAITS {
                a.go(Step::After);
            }
        }
        // Her stern is through the wind: she comes up on the other side of it.
        Step::After if old < 0.0 => {
            a.go(Step::Fore);
            ship.tell("Her stern is through the wind. \"Brace up the head yards!\" She comes to on the other tack.", false);
        }
        // (Or as near it as she will come: she may have lost the sail that would bring her to.)
        Step::Fore if old < 0.0 && (-old < a.lie + 0.3 || (a.since > 30.0 && -old < 2.4 && falling.abs() < 0.003)) => {
            done(ship, a);
            return Some(true);
        }
        _ => {}
    }
    None
}

/// She is about: it is put to her account, and told.
fn done(ship: &mut Ship, a: &About) {
    let took = |s: f32| if s < 90.0 { format!("{s:.0} seconds") } else { format!("{:.0} min {:02.0} s", (s / 60.0).floor(), (s % 60.0).floor()) };
    *(if a.way == Way::Tack { &mut ship.gone_about.tacked } else { &mut ship.gone_about.wore }) += 1;
    ship.missed = None;
    let how = if a.hung { "She has paid off at last, and is" } else { "She is" };
    ship.tell(format!("{how} about, on the {} tack: {} from the word.", tack_name(-a.from), took(a.secs)), false);
}

/// It is over; she is about, or she is back on the tack she was on and is steered as near the wind as she lies
/// there, until there is another order.
fn end(ship: &mut Ship, a: About, about: bool, eye: f32) {
    stand_down(ship, &a);
    if about {
        return;
    }
    ship.turn = None;
    ship.orders.course = Some((eye + a.from * crate::ai::pointing(ship)).rem_euclid(TAU));
    if a.belayed {
        return;
    }
    if a.way == Way::Wear {
        ship.tell("She does not answer her helm: she has not come round.", true);
        return;
    }
    ship.gone_about.missed += 1;
    ship.seen.push(Seen::Missed);
    ship.missed = Some(ship.craft.scene.clock.seconds());
    ship.tell(format!("She has missed stays, and is on the {} tack again (v to try once more when she has way on her, V to wear).", tack_name(a.from)), true);
}

/// The seas on her bow while she goes about: they stop her, and they throw her head off the wind. After the mean
/// force and moment of a seaway on a hull, which go by the square of its height; how strong they are was set by
/// trial (`docs/MECHANICS.md`, SAIL-08). Nothing is taken from a ship by the wind: both grow as she comes nearer
/// to it than she can lie, and her head is thrown off hardest half way. The engine has neither yet; when it has
/// (noted for Tachyon), this goes.
fn seas(ship: &mut Ship, sea: &Sea, dt: f32) {
    let close = crate::ai::pointing(ship);
    let e = swell(sea);
    let c = &mut ship.craft;
    let b = wrap(c.heading - (sea.state().dir + 1.5 * PI)) / close;
    if b.abs() >= 1.0 {
        return;
    }
    let bulk = c.mass / 1025.0;
    let (fwd, _) = c.axes();
    // (Going astern she goes with them.)
    let ahead = (1.0 + c.vx * fwd.0 + c.vy * fwd.1).clamp(0.0, 1.0);
    let slow = STOPS * e * c.beam * c.beam / c.length / bulk * (b * FRAC_PI_2).cos().powi(2) * ahead;
    c.vx -= fwd.0 * slow * dt;
    c.vy -= fwd.1 * slow * dt;
    let turns = bulk * (c.length * c.length + c.beam * c.beam) / 12.0 * 1.3;
    c.yaw_rate += THROWS * e * c.length * c.length * (b * PI).sin() / turns * dt;
}

/// Where the quartermaster is told to put the helm (radians), while she goes about.
pub fn helm(ship: &Ship, wind: (f32, f32)) -> Option<f32> {
    let a = ship.about.as_ref()?;
    let rel = wrap(ship.craft.heading - eye_of(wind));
    let old = rel * a.from;
    let close = crate::ai::pointing(ship);
    // To turn her by so much (+ away from the wind's eye on the old tack), with the helm met as she comes to it.
    let turn = |by: f32| a.from * (1.3 * by).clamp(-0.6, 0.6) - 8.0 * ship.craft.yaw_rate;
    let want = match (a.way, a.step) {
        (Way::Tack, Step::Ready) => turn((close + CLEAN_FULL).max(a.stood.min(FRAC_PI_2)) - old),
        (Way::Tack, Step::Helm | Step::After) if old > -0.15 => -a.from * DOWN,
        (Way::Tack, Step::Helm | Step::After | Step::Fore | Step::Fills) => turn(-a.lie - old),
        (Way::Tack, Step::Irons) => a.from * if a.back { 0.6 } else { -0.6 },
        (Way::Tack, Step::Missed) => turn(close + 2.0 * CLEAN_FULL - old),
        // By the stern: on past the old side of the wind to the new.
        (Way::Wear, _) => turn(if old >= 0.0 { (PI - old) + (PI - a.lie) } else { -old - a.lie }),
    };
    Some((if a.shifted { -want } else { want }).clamp(-0.6, 0.6))
}

/// The hands haul: where the head yards and the after yards are to go, and how far they get in a tick. `trim` is
/// how they would be braced for the wind she feels (`felt`, m/s, `rel` off her bow, + from starboard), as in
/// ordinary sailing. The angles they are at.
pub fn brace(ship: &mut Ship, trim: f32, felt: f32, off: f32, dt: f32) -> Option<(f32, f32)> {
    let mut a = ship.about.take()?;
    let trimmed = a.place(trim);
    let old_side = trimmed.min(PI - trimmed);
    let (sharp, round) = (SHARP, PI - SHARP);
    let (fore, after) = match (a.way, a.step) {
        // Before the word they are trimmed as she goes; and up to the wind, on the tack she is on.
        (_, Step::Ready) => {
            (a.fore, a.after) = (trimmed, trimmed);
            (trimmed, trimmed)
        }
        (Way::Tack, Step::Helm) => (old_side, old_side),
        (Way::Tack, Step::After) => (sharp, round),
        (Way::Tack, Step::Irons) if a.back => (round, sharp),
        (Way::Tack, Step::Irons) => (sharp, round),
        (Way::Tack, Step::Missed) => (old_side, old_side),
        // (If she falls off too far, the head yards are thrown edge to the wind, and the after sails bring her to.)
        (Way::Tack, Step::Fore | Step::Fills) if a.falls_off => (a.place(off).clamp(sharp, round), PI - old_side),
        (Way::Tack, Step::Fore | Step::Fills) => (PI - old_side, PI - old_side),
        // The after yards edge to the wind until it is behind her, so that they do not hold her stern.
        (Way::Wear, _) => (trimmed, if off * a.from < 0.0 { off.abs().clamp(sharp, round) } else { round }),
    };
    let rig = ship.class.rig();
    let secs = if rig == Rig::Cutter { 4.0 + 0.2 * ship.class.length_m } else { 5.0 + 0.28 * ship.class.length_m };
    let full = (round - sharp) / secs * dt;
    // A yard with the wind in its sail is heavy to haul: one that is edge to it, or becalmed by the sails before it, is not.
    let load = |angle: f32| (off.cos() * angle.sin() - off.sin() * angle.cos()).abs() * (felt / HEAVY_AT).powi(2);
    let becalmed = ((off.abs() - 0.15) / 0.4).clamp(0.1, 1.0);
    let swing = |at: f32, to: f32, hands: f32, load: f32| at + (to - at).clamp(-full * hands / (1.0 + HEAVY * load), full * hands / (1.0 + HEAVY * load));
    // (Once she is about, the watch trims them.)
    let (head, aft) = if a.step == Step::Fills { (1.0, 1.0) } else { (haul(ship, &a, Gang::Fore), haul(ship, &a, Gang::After)) };
    if a.step == Step::Helm {
        a.jib = (a.jib - head / LETS_FLY * dt).max(0.0);
    }
    a.fore = swing(a.fore, fore, head, 0.5 * load(a.angle(a.fore)));
    a.after = swing(a.after, after, aft, becalmed * load(a.angle(a.after)));
    let at = (a.angle(a.fore), a.angle(a.after));
    ship.about = Some(a);
    Some(at)
}

/// How a jib held aback to push her bow round is sheeted, and a spanker hauled aft to bring her to the wind
/// (radians from the keel line).
const JIB_ABACK: f32 = 0.6;
const HAULED_AFT: f32 = 0.1;

/// How her fore-and-aft sails are worked: how much of the jib and of the spanker (a cutter's mainsail) draws, of
/// what she has set, and where their sheets are held, if not as they would be trimmed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheets {
    pub jib: f32,
    pub jib_at: Option<f32>,
    pub spanker: f32,
    pub spanker_at: Option<f32>,
}

/// How the fore-and-aft sails are worked while she goes about; as they are trimmed if she is not.
pub fn sheets(ship: &Ship, wind: (f32, f32)) -> Sheets {
    let trimmed = Sheets { jib: 1.0, jib_at: None, spanker: 1.0, spanker_at: None };
    let Some(a) = ship.about.as_ref() else { return trimmed };
    let cutter = ship.class.rig() == Rig::Cutter;
    let past = wrap(ship.craft.heading - eye_of(wind)) * a.from < 0.0;
    // (Its old sheet is kept fast, so that the jib goes aback as her bow passes the wind's eye.)
    let over = -a.from * JIB_ABACK;
    let aft = Some(HAULED_AFT).filter(|_| !cutter);
    match (a.way, a.step) {
        (Way::Tack, Step::Helm) => Sheets { jib: a.jib, spanker_at: aft, ..trimmed },
        // (A cutter has no head yards to push her bow round.)
        (Way::Tack, Step::After) => Sheets { jib: if cutter && past { 0.6 } else { 0.0 }, jib_at: Some(over), spanker_at: aft.filter(|_| !past), ..trimmed },
        (Way::Tack, Step::Irons) => Sheets { jib: 0.6, jib_at: Some(if a.back { -over } else { over }), spanker: 0.5, spanker_at: None },
        (Way::Tack, Step::Fore | Step::Fills) => Sheets { jib: if cutter { 1.0 } else { 0.0 }, spanker_at: aft.filter(|_| a.falls_off), ..trimmed },
        (Way::Tack, _) => trimmed,
        // The spanker is brailed up, and a cutter's mainsail eased, until her stern is through.
        (Way::Wear, Step::Fore) => Sheets { jib: if cutter { 1.0 } else { 0.0 }, ..trimmed },
        (Way::Wear, _) => Sheets { spanker: if cutter { 0.4 } else { 0.0 }, ..trimmed },
    }
}

impl Ship {
    /// A word about her going about, for your own ship's log: of another, what can be seen of it is told ([`Seen`]).
    fn tell(&mut self, text: impl Into<String>, urgent: bool) {
        let text = text.into();
        if self.player {
            self.notes.push(Note { text, urgent });
        }
    }
}
