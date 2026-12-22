//! What befalls her people, and who of them comes to know of it (PSY-05, PSY-09): what feeds their
//! feelings (`mood`) besides the guns, their meals and their orders.
//!
//! **Hurt and killed.** A man who is hurt feels that himself ([`struck`], from every wound there is:
//! `game::wound`). His shipmates feel it by what he was to them (`crew::weight`): a particular friend, a
//! messmate, any man of the ship, an officer they hate. Those who see it feel it then and there: men awake
//! and within a dozen metres of him on his own deck, with nothing in the way but clear air (the engine's
//! own sight, `life::ai::sees`, which smoke and bulkheads stop). The others do not know of it yet. Word
//! passes along the decks ([`Word`]), and reaches his friend, his messmates and whoever hates him in a
//! minute or a few, the later the further off they are; a man asleep hears it when he wakes, and those at
//! home when he fell on an enemy's deck a little after. To the rest of the ship he is one of the hurt, or
//! if they saw him die, a shipmate killed. And his friends feel it once that he is hurt, and again only if
//! he is hurt worse, not at every cut he takes: or a boarding would leave every man in the ship grieving
//! alike.
//!
//! **A soaking**, when he is wet through (the engine's `Needs::wet`): by a sea that came aboard, or by rain
//! on the open deck ([`rain_on`], ENV-21). It is told once, until he has dried. **A good sleep**, when he
//! wakes with his tiredness slept off.
//!
//! Everything here but the wounds is found by looking: every tick each man is as he is, and what has
//! changed since the last ([`Was`]) is what has happened to him. So it makes no matter who or what put a
//! man to sleep, woke him, wetted him or was the death of him.
//!
//! Every ship is the same, yours and the enemy's. Nothing here throws dice.

use crate::crew::{self, Person};
use crate::mood::Event;
use crate::ship::Ship;
use tachyon::life::ai::{sees, SIGHT};
use tachyon::prelude::*;

/// A man who is this much or more to another (`crew::weight`, whichever way) is one he will hear of.
const CARES: f32 = 0.5;
/// Seconds before word of a man gets about at all, and how many more it takes for each metre along her and
/// for each deck between.
const GETS_ABOUT: f64 = 30.0;
const A_METRE: f64 = 4.0;
const A_DECK: f64 = 45.0;
/// Seconds for it to come home from another ship's deck, or to a man below who is not embarked.
const FROM_ABROAD: f64 = 120.0;

/// So wet (0..1, the engine's) he is wet through; and so dry again that he could be once more.
const WET_THROUGH: f32 = 0.6;
const DRY: f32 = 0.2;
/// A squall's rain at its hardest soaks a dry man in this many seconds (the engine's own takes ten minutes).
const SOAKS: f32 = 120.0;

/// A man hurt again within this many seconds is hurt in the same fight: it is only news if it is worse.
const SAME_FIGHT: f64 = 600.0;

/// He has slept his fill if he wakes with no more than this left of his tiredness, after an hour at the
/// least; and a watch below, four hours, is a whole night's rest to a seaman.
const RESTED: f32 = 0.1;
const NAP: f64 = 1.0;
const WATCH_BELOW: f64 = 4.0;

/// How a man was when his ship last looked at him.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Was {
    dead: bool,
    /// When he was last hurt, and the worst of it in that fight (0..1), as far as his shipmates know.
    hurt: Option<(f64, f32)>,
    /// He has been wet through, and is not dry yet.
    soaked: bool,
    /// Since when he has been asleep.
    asleep: Option<f64>,
}

/// Word of a man, on its way to one who cares and did not see what befell him.
#[derive(Clone, Copy, Debug)]
pub struct Word {
    /// Who is to hear it (his place in `Ship::people`), and when it reaches him.
    to: usize,
    at: f64,
    /// Of whom (`Person::books`), and what he is to the one who hears it (`crew::weight`).
    of: (usize, usize),
    weight: f32,
    what: Befell,
}

/// What befell a man: he is killed, or hurt, and how much worse than he was (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Befell {
    Killed,
    Hurt(f32),
}

/// A man aboard is wounded, so badly (0..1): he feels it, and so do those who see it or hear of it, if he
/// is something to them and was not hurt so badly already.
pub fn struck(ship: &mut Ship, id: ThingId, badly: f32) {
    let now = ship.craft.scene.clock.seconds();
    let Some(i) = ship.people.iter().position(|p| p.thing == Some(id)) else { return };
    let p = &mut ship.people[i];
    p.appraise(Event::Struck, badly);
    let was = p.was.hurt.filter(|h| now - h.0 < SAME_FIGHT).map_or(0.0, |h| h.1);
    p.was.hurt = Some((now, was.max(badly)));
    if badly > was {
        befallen(ship, i, Befell::Hurt(badly - was));
    }
}

/// One tick of what the day brings her people: who has died, been soaked or slept his fill since the last,
/// and who has had word of a man he cares for.
pub fn step(ship: &mut Ship) {
    let now = ship.craft.scene.clock.seconds();
    for i in 0..ship.people.len() {
        let Some(c) = ship.people[i].thing.and_then(|id| ship.craft.scene.life.get(id)) else { continue };
        let (alive, asleep, wet, rested) = (c.alive, c.mind.asleep, c.needs.wet, c.needs.fatigue <= RESTED);
        let p = &mut ship.people[i];
        if !alive {
            if !std::mem::replace(&mut p.was.dead, true) {
                befallen(ship, i, Befell::Killed);
            }
            continue;
        }
        if asleep {
            p.was.asleep.get_or_insert(now);
        } else if let Some(since) = p.was.asleep.take() {
            let hours = (now - since) / 3600.0;
            if rested && hours >= NAP {
                p.appraise(Event::Slept, (hours / WATCH_BELOW).min(1.0) as f32);
            }
        }
        if wet >= WET_THROUGH && !p.was.soaked {
            p.was.soaked = true;
            p.appraise(Event::Soaked, 1.0);
        } else if wet < DRY {
            p.was.soaked = false;
        }
    }
    // Word reaches those it is for, if they are awake to hear it (or have come home to).
    let mut k = 0;
    while k < ship.word.len() {
        let w = ship.word[k];
        let p = &ship.people[w.to];
        if w.at > now || p.crossed.is_some() || (ship.alive(p) && !awake(ship, p)) {
            k += 1;
            continue;
        }
        ship.word.swap_remove(k);
        if ship.alive(p) {
            learns(&mut ship.people[w.to], w.of, w.weight, w.what);
        }
    }
}

/// It rains on her, so hard (0..1): whoever is under the open sky gets wet (ENV-21).
pub fn rain_on(ship: &mut Ship, hard: f32, dt: f32) {
    let scene = &mut ship.craft.scene;
    for c in scene.life.creatures.iter_mut().filter(|c| c.alive) {
        let at = scene.things.get(c.thing).and_then(|t| scene.world.index(t.pos()));
        if at.is_some_and(|i| scene.world.open_sky[i]) {
            c.needs.wet = (c.needs.wet + hard * dt / SOAKS).min(1.0);
        }
    }
}

/// Word comes over the rail of what befell her men aboard another ship: to those of them at home who care.
pub fn from_abroad(home: &mut Ship, of: (usize, usize), what: Befell) {
    let at = home.craft.scene.clock.seconds() + FROM_ABROAD;
    for k in 0..home.people.len() {
        tell(home, k, of, crew::weight(&home.people, k, of.1), what, at);
    }
}

/// Something befell one of the men aboard: those of his own ship who see it know it, word goes to those
/// who care and did not, and if he is of another ship it goes home to her as well.
fn befallen(ship: &mut Ship, i: usize, what: Befell) {
    let now = ship.craft.scene.clock.seconds();
    let (of, place) = (ship.people[i].books, ship.pos_of(&ship.people[i]));
    for k in 0..ship.people.len() {
        let weight = crew::weight(&ship.people, k, i);
        if weight == 0.0 || (weight.abs() < CARES && what != Befell::Killed) || !ship.alive(&ship.people[k]) {
            continue;
        }
        let stands = ship.pos_of(&ship.people[k]);
        if sees_it(ship, k, place) {
            ship.word.retain(|w| (w.to, w.of) != (k, of));
            learns(&mut ship.people[k], of, weight, what);
        } else {
            let far = place.zip(stands).map_or(FROM_ABROAD, |(a, b)| GETS_ABOUT + A_METRE * a.dist2d(b) as f64 + A_DECK * (a.z - b.z).abs() as f64);
            tell(ship, k, of, weight, what, now + far);
        }
    }
    if of.0 != ship.id {
        ship.abroad.push((of, what));
    }
}

/// Send word of a man to one of her people, to reach him at a time, if he cares. What was on its way to him
/// about the same man goes with it: he hears the worst of it, once.
fn tell(ship: &mut Ship, to: usize, of: (usize, usize), weight: f32, what: Befell, at: f64) {
    if weight.abs() < CARES {
        return;
    }
    match ship.word.iter_mut().find(|w| w.to == to && w.of == of) {
        Some(w) => {
            w.what = match (w.what, what) {
                (Befell::Hurt(a), Befell::Hurt(b)) => Befell::Hurt(a + b),
                _ => Befell::Killed,
            }
        }
        None => ship.word.push(Word { to, at, of, weight, what }),
    }
}

/// He comes to know what befell a man of his ship, and feels it by what the man was to him.
fn learns(p: &mut Person, of: (usize, usize), weight: f32, what: Befell) {
    let (much, event) = match (what, weight > 0.0) {
        (Befell::Killed, true) => (1.0, Event::MateKilled),
        (Befell::Killed, false) => (1.0, Event::HatedKilled),
        (Befell::Hurt(badly), true) => (badly, Event::MateHurt),
        (Befell::Hurt(badly), false) => (badly, Event::HatedHurt),
    };
    // (A man he hardly knew he puts no name to.)
    let why = if weight.abs() >= CARES { event.to(of.1) } else { event.into() };
    p.appraise(why, weight.abs() * much);
}

/// Is he awake and in his senses?
fn awake(ship: &Ship, p: &Person) -> bool {
    // (Those who are not embarked keep no hours.)
    p.thing.and_then(|id| ship.craft.scene.life.get(id)).map_or(true, |c| c.alive && !c.out && !c.mind.asleep)
}

/// Does one of the men aboard see what happens at a place in her?
fn sees_it(ship: &Ship, k: usize, place: Option<Pos>) -> bool {
    let (p, scene) = (&ship.people[k], &ship.craft.scene);
    let Some((at, from)) = place.zip(ship.pos_of(p)) else { return false };
    let eyes = p.thing.and_then(|id| scene.life.get(id)).is_some_and(|c| c.caps.sight > 0.0);
    // (The engine lets a creature see one right over it or under it, and does not ask what deck is between.)
    eyes && awake(ship, p) && from.z == at.z && from.dist2d(at) <= SIGHT && sees(&scene.world, &scene.things, from, at)
}
