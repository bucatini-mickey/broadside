//! The ship's day, by her half-hour glass and her bell (LIF-02; `docs/legacy/18` s1, `08`, `10` s3).
//!
//! The day has seven watches ([`WATCHES`]): five of four hours, and between four in the afternoon and eight
//! in the evening the two dog watches, of two. Her people have the deck watch and watch about, starboard and
//! larboard ([`crate::crew::starboard_has_the_deck`]). Seven is an odd number, and that is what the dog
//! watches are for: whoever has the middle watch tonight sleeps through it tomorrow.
//!
//! Time is kept by a sand-glass that runs half an hour. It stands before the wheel, and the quartermaster
//! turns it when it has run out: he, or if there is none awake there, whoever is nearest of the watch on deck.
//! At that the bell is struck, forward, once for every half hour of the watch that is gone, in pairs:
//! eight bells end a watch. Four end the first dog watch; and in the last they are one, two, three and eight,
//! for since the mutiny at the Nore no captain cares to hear five bells in a dog watch. A minute before, a
//! ship's boy of the watch on deck (or another hand, where there is no boy up) goes forward to the bell, and
//! when he has struck it he goes back to where he was.
//!
//! At quarters nobody leaves his place: whoever is nearest strikes the bell, and only somebody who is close by
//! turns the glass. If nobody is left near the wheel it runs out and stays so, and no bell is struck, until
//! somebody comes there.
//!
//! Every ship has a glass, a bell and people to see to them, yours and the enemy's. The bell is struck
//! forty-eight times a day, so the log tells only of those that change the watch, and not at quarters, where
//! no watch is relieved. The status strip shows it all, all the time (`screen::watch_row`).

use crate::crew::{self, Person, Role};
use crate::mess::{self, Business};
use crate::ship::{Note, Ship};
use tachyon::life::mind::Task;
use tachyon::prelude::*;

/// Seconds the glass takes to run out.
pub const GLASS: f64 = 1800.0;
const DAY: f64 = 86400.0;
/// Seconds from one stroke of a pair to the other (and from the turn of the glass to the first), and from one
/// pair to the next.
const STROKE: f64 = 0.5;
const PAIR: f64 = 2.0;
/// Seconds before the glass runs out that a hand goes to the bell.
const GOES_FORWARD: f64 = 60.0;
/// At quarters the glass is turned by somebody who is within this many cells of it; and a hand who has gone
/// forward to the bell is by it within this many.
const BY_THE_GLASS: i32 = 4;
const BY_THE_BELL: i32 = 2;
/// Seconds it may stand run out before anybody would remark on it.
const A_MOMENT: f64 = 2.0;

/// The glass and the bell, as things aboard; and their colours, on deck and in the strip.
pub const THINGS: [&str; 2] = ["half-hour glass", "ship's bell"];
pub const SAND: Rgb = Rgb(232, 206, 146);
pub const BRASS: Rgb = Rgb(255, 206, 96);

/// One of the watches the day is divided into.
#[derive(Debug, PartialEq)]
pub struct Watch {
    pub name: &'static str,
    /// The hour it begins.
    pub from: f64,
    /// The bells struck at each of its half hours; the last as it ends.
    pub bells: &'static [u8],
}

const FOUR_HOURS: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

pub const WATCHES: [Watch; 7] = [
    Watch { name: "middle watch", from: 0.0, bells: &FOUR_HOURS },
    Watch { name: "morning watch", from: 4.0, bells: &FOUR_HOURS },
    Watch { name: "forenoon watch", from: 8.0, bells: &FOUR_HOURS },
    Watch { name: "afternoon watch", from: 12.0, bells: &FOUR_HOURS },
    Watch { name: "first dog watch", from: 16.0, bells: &[1, 2, 3, 4] },
    Watch { name: "last dog watch", from: 18.0, bells: &[1, 2, 3, 8] },
    Watch { name: "first watch", from: 20.0, bells: &FOUR_HOURS },
];

impl Watch {
    /// The hour it ends.
    pub fn to(&self) -> f64 {
        self.from + 0.5 * self.bells.len() as f64
    }
}

/// The watch it is at a time (seconds from the midnight that began day 1), and its number, counted from the
/// middle watch of that day.
pub fn watch_at(now: f64) -> (i64, &'static Watch) {
    let hour = now.rem_euclid(DAY) / 3600.0;
    let k = WATCHES.iter().rposition(|w| w.from <= hour).unwrap_or(0);
    ((now / DAY).floor() as i64 * WATCHES.len() as i64 + k as i64, &WATCHES[k])
}

/// When the watch it is now will end.
pub fn relief(now: f64) -> f64 {
    (now / DAY).floor() * DAY + watch_at(now).1.to() * 3600.0
}

/// The half hour it is, counted from the midnight that began day 1.
fn half_hour(now: f64) -> i64 {
    (now / GLASS).floor() as i64
}

/// The bells that are struck as a half hour begins: how much is gone of the watch that was on till then.
pub fn struck_at(half: i64) -> u8 {
    let before = (half as f64 - 0.5) * GLASS;
    let watch = watch_at(before).1;
    watch.bells[((before.rem_euclid(DAY) / 3600.0 - watch.from) * 2.0) as usize]
}

/// How many of so many strokes have sounded, some seconds after the first.
fn sounded(strokes: u8, secs: f64) -> u8 {
    (0..strokes).take_while(|&k| (k / 2) as f64 * PAIR + (k % 2) as f64 * STROKE <= secs).count() as u8
}

/// "one bell", "eight bells".
pub fn words(bells: u8) -> String {
    const NUMBERS: [&str; 9] = ["no", "one", "two", "three", "four", "five", "six", "seven", "eight"];
    format!("{} bell{}", NUMBERS[bells.min(8) as usize], if bells == 1 { "" } else { "s" })
}

/// How a ship keeps her time: how her glass stands, and who last saw to it and to the bell.
#[derive(Clone, Debug, Default)]
pub struct Bell {
    /// The half hour it was last turned for (none until she is first looked to: it is running then).
    turned: Option<i64>,
    /// Who turned it, and who struck the bell (nobody yet, as a game begins); and when the first stroke fell.
    pub turned_by: Option<String>,
    pub struck_by: Option<String>,
    rung: Option<f64>,
    /// How often it has been struck.
    pub times: u32,
    /// The hand who has gone forward to strike it next (his place in `Ship::people`), and for which half hour.
    hand: Option<(usize, i64)>,
    /// It has been said that there is nobody to turn it.
    told: bool,
}

/// Seconds her glass has yet to run: none, if it has run out and nobody has turned it.
pub fn to_run(ship: &Ship) -> Option<f64> {
    let now = ship.craft.scene.clock.seconds();
    let left = (ship.bell.turned.unwrap_or(half_hour(now)) + 1) as f64 * GLASS - now;
    (left > -A_MOMENT).then_some(left.max(0.0))
}

/// The bells that were last struck in her.
pub fn last_struck(ship: &Ship) -> u8 {
    struck_at(ship.bell.turned.unwrap_or(half_hour(ship.craft.scene.clock.seconds())))
}

/// While her bell is being struck: how many strokes have sounded.
pub fn striking(ship: &Ship) -> Option<u8> {
    let since = ship.craft.scene.clock.seconds() - ship.bell.rung?;
    let (strokes, so_far) = (last_struck(ship), sounded(last_struck(ship), since));
    (so_far < strokes || sounded(strokes, since - PAIR) < strokes).then_some(so_far)
}

/// One tick of her time: a hand goes forward to the bell in good time, the glass is turned as it runs out and the
/// bell struck, and he goes back.
pub fn step(ship: &mut Ship) {
    let now = ship.craft.scene.clock.seconds();
    let half = half_hour(now);
    if *ship.bell.turned.get_or_insert(half) != half {
        turn(ship, half, now);
    }
    match ship.bell.hand {
        None if (half + 1) as f64 * GLASS - now <= GOES_FORWARD && !ship.orders.quarters => go_forward(ship, half + 1),
        Some((i, for_)) if half >= for_ && ship.bell.turned == Some(half) && striking(ship).is_none() => {
            ship.bell.hand = None;
            if ship.people[i].errand.as_ref().is_some_and(|e| e.on == Business::Bell) {
                mess::go_back(ship, i);
            }
        }
        _ => {}
    }
}

/// The glass has run out: whoever is by it turns it, and the bell is struck.
fn turn(ship: &mut Ship, half: i64, now: f64) {
    let quartermaster = somebody(ship, ship.layout.glass, |p, far| match p.role {
        Role::Captain => None,
        _ if far > BY_THE_GLASS => (!ship.orders.quarters).then_some(4),
        Role::Helmsman => Some(0),
        Role::Midshipman | Role::Boy => Some(1),
        Role::Lieutenant | Role::Master => Some(3),
        _ => Some(2),
    });
    let Some(q) = quartermaster else {
        if !std::mem::replace(&mut ship.bell.told, true) {
            ship.notes.push(Note { text: "The half-hour glass has run out, and there is nobody by it to turn it.".into(), urgent: false });
        }
        return;
    };
    // The boy who went forward for it; or if he did not get there, or nobody did, whoever is nearest.
    let ringer = somebody(ship, ship.layout.bell, |p, far| match p.role {
        Role::Captain | Role::Helmsman => None,
        _ => Some(!(far <= BY_THE_BELL && p.errand.as_ref().is_some_and(|e| e.on == Business::Bell)) as u8),
    });
    let who = |i: usize| format!("{}, {}", ship.people[i].name(), ship.people[i].role.name().to_lowercase());
    let (turned_by, struck_by) = (Some(who(q)), Some(who(ringer.unwrap_or(q))));
    ship.bell = Bell { turned: Some(half), turned_by, struck_by, rung: Some(now + STROKE), times: ship.bell.times + 1, hand: ship.bell.hand, told: false };
    // A change of the watch, and who has the deck now: but while a meal is on it is the watch that is not at
    // table, until the meal is over; and at quarters it is everybody.
    let ((n, watch), last) = (watch_at(now), watch_at((half as f64 - 0.5) * GLASS).0);
    if n == last || ship.orders.quarters {
        return;
    }
    let deck = if ship.mess.at_table().is_some() { String::new() } else { format!(": the {} watch has the deck", mess::watch_name(crew::starboard_has_the_deck(now))) };
    let bells = words(struck_at(half));
    let text = format!("{}{}, and the {}{deck}.", bells[..1].to_uppercase(), &bells[1..], watch.name);
    ship.notes.push(Note { text, urgent: false });
}

/// A ship's boy of the watch on deck, or any other hand if there is no boy, leaves what he is about and goes
/// to stand by the bell.
fn go_forward(ship: &mut Ship, for_: i64) {
    let at = ship.layout.bell;
    let hand = somebody(ship, at, |p, _| match p.role {
        _ if p.errand.is_some() => None,
        Role::Boy => Some(0),
        Role::Waister => Some(1),
        Role::Gunner | Role::Topman | Role::Marine => Some(2),
        _ => None,
    });
    let Some((i, from)) = hand.and_then(|i| Some((i, ship.pos_of(&ship.people[i])?))) else { return };
    let scene = &ship.craft.scene;
    let by_it = DIRS8.iter().map(|&(dx, dy)| at.offset(dx, dy, 0)).filter(|&p| scene.world.standable(p) && !scene.things.blocks_move(p));
    if let Some(place) = by_it.min_by_key(|p| (p.dist2d(from), p.y, p.x)) {
        ship.bell.hand = Some((i, for_));
        mess::send(ship, i, Task::Stay { at: place }, Business::Bell);
    }
}

/// Who of her people puts his hand to something on deck: of those who are up there, awake, on their feet and not
/// in a fight, the first by `rank` (given how far off he is; none, if it is not for him), and of equals the
/// nearest.
fn somebody(ship: &Ship, to: Pos, rank: impl Fn(&Person, i32) -> Option<u8>) -> Option<usize> {
    let life = &ship.craft.scene.life;
    let could = |i: usize| {
        let p = &ship.people[i];
        let c = p.thing.and_then(|id| life.get(id)).filter(|c| c.alive && !c.out && !c.mind.asleep && c.caps.moving > 0.3 && c.caps.grasp > 0.3)?;
        let far = ship.pos_of(p).filter(|at| at.z == to.z && c.mind.control != Control::Player && mess::free(p))?.dist2d(to);
        Some((rank(p, far)?, far, i))
    };
    (0..ship.people.len()).filter_map(could).min().map(|x| x.2)
}

/// What the glass and the bell have to tell at a place in her, for the look cursor: "half-hour glass: 12 min to
/// run; turned at 10:30 by Moro Kal, quartermaster".
pub fn look(ship: &Ship, at: Pos) -> Option<(String, Rgb)> {
    let clock = |half: i64| crate::weather::clock(half as f64 * GLASS);
    let turned = clock(ship.bell.turned.unwrap_or(half_hour(ship.craft.scene.clock.seconds())));
    let by = |who: &Option<String>| who.as_ref().map(|w| format!(" by {w}")).unwrap_or_default();
    if at == ship.layout.glass {
        let sand = to_run(ship).map_or("run out, and nobody has turned it".into(), |s| format!("{} to run", minutes(s)));
        Some((format!("{}: {sand}; turned at {turned}{}", THINGS[0], by(&ship.bell.turned_by)), SAND))
    } else if at == ship.layout.bell {
        Some((format!("{}: {}, struck at {turned}{}", THINGS[1], words(last_struck(ship)), by(&ship.bell.struck_by)), BRASS))
    } else {
        None
    }
}

/// "12 min", of sand; in the last minute "40 s".
pub fn minutes(secs: f64) -> String {
    // (To the half second: the clock is not exact in its last figures.)
    let secs = (secs * 2.0).round() / 2.0;
    if secs < 60.0 { format!("{:.0} s", secs.ceil()) } else { format!("{:.0} min", (secs / 60.0).ceil()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::starboard_has_the_deck;

    const H: f64 = 3600.0;

    #[test]
    fn the_day_has_seven_watches_and_the_dog_watches_are_two_hours() {
        for (k, w) in WATCHES.iter().enumerate() {
            assert_eq!(w.to(), WATCHES.get(k + 1).map_or(24.0, |n| n.from), "{}: one watch ends as the next begins", w.name);
            assert_eq!(w.to() - w.from, if w.name.contains("dog") { 2.0 } else { 4.0 }, "{}", w.name);
        }
        let at = |h: f64| (watch_at(h * H).0, watch_at(h * H).1.name, relief(h * H) / H);
        assert_eq!(at(0.0), (0, "middle watch", 4.0));
        assert_eq!(at(10.0), (2, "forenoon watch", 12.0));
        assert_eq!(at(12.0), (3, "afternoon watch", 16.0), "on the stroke of noon the afternoon watch is on");
        assert_eq!(at(15.999), (3, "afternoon watch", 16.0));
        assert_eq!((at(17.0).1, at(18.0).1, at(20.0).1), ("first dog watch", "last dog watch", "first watch"));
        assert_eq!(at(24.0), (7, "middle watch", 28.0));
        assert_eq!(at(47.5), (13, "first watch", 48.0));
    }

    #[test]
    fn eight_bells_end_a_watch_four_the_first_dog_and_nobody_hears_five_in_a_dog_watch() {
        let day: Vec<u8> = (1..=48).map(struck_at).collect();
        let four_hours = [1, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(day[..32], four_hours.repeat(4)[..], "from midnight to four in the afternoon");
        assert_eq!(day[32..40], [1, 2, 3, 4, 1, 2, 3, 8], "half past four to eight in the evening");
        assert_eq!(day[40..], four_hours);
        assert_eq!((struck_at(24), struck_at(25), struck_at(48 + 24), struck_at(0)), (8, 1, 8, 8), "noon, and half past; noon tomorrow; midnight");
        assert_eq!((words(1), words(8)), ("one bell".into(), "eight bells".into()));
    }

    #[test]
    fn the_watches_have_the_deck_about_and_the_day_after_the_other_way_round() {
        let up = |h: f64| starboard_has_the_deck(h * H);
        let day: Vec<bool> = WATCHES.iter().map(|w| up(w.from)).collect();
        assert_eq!(day, [true, false, true, false, true, false, true]);
        for d in 0..4 {
            for (k, w) in WATCHES.iter().enumerate() {
                let (from, to) = (24.0 * d as f64 + w.from, 24.0 * d as f64 + w.to());
                assert_eq!(up(from), day[k] == (d % 2 == 0), "day {}, the {}", d + 1, w.name);
                assert!(up(from) == up(to - 0.001) && up(from) != up(to), "day {}: the {} is stood by one watch, and the next by the other", d + 1, w.name);
            }
        }
        // Over two days each has the deck for twenty-four hours.
        assert_eq!((0..96).filter(|&k| up(0.5 * k as f64 + 0.25)).count(), 48);
    }

    #[test]
    fn the_strokes_are_struck_in_pairs() {
        let five: Vec<u8> = (0..12).map(|k| sounded(5, 0.5 * k as f64)).collect();
        assert_eq!(five, [1, 2, 2, 2, 3, 4, 4, 4, 5, 5, 5, 5]);
        assert_eq!((sounded(8, 6.0), sounded(8, 6.5), sounded(1, 0.0)), (7, 8, 1));
    }

    #[test]
    fn the_sand_is_told_in_minutes_and_at_the_last_in_seconds() {
        assert_eq!([1800.0, 720.0, 719.5, 61.0, 60.0, 59.5, 1.0].map(minutes), ["30 min", "12 min", "12 min", "2 min", "1 min", "60 s", "1 s"]);
    }
}
