//! The people's meals (LIF-05) and their water (LIF-09): what keeps hunger and thirst from them.
//!
//! Breakfast is at eight, dinner at noon and supper at five (`docs/legacy/18` s1). They eat by
//! watches: the watch below goes to table first, and then has the deck while the other eats. A man
//! goes to his mess's place at the tables slung on the berth deck; the captain, the men at the wheel
//! and the cook have it where they are, and so has a man too hurt to walk. When he eats, his
//! allowance is drawn from the casks in the hold (`stores`): so much salt beef from the one that is
//! broached, so much biscuit from the bag that is open, and water for the coppers and to drink. What
//! he has eaten and drunk is what comes off his hunger and thirst, and he is the better content for it
//! for half an hour (`mood`). If there is not enough for everybody, everybody has the less, alike.
//!
//! Between meals a thirsty man goes to the scuttlebutt, the cask of water by the mainmast that is
//! filled each morning, and dips himself half a litre; at quarters it is brought to him.
//!
//! No meal is served at quarters or with an enemy on her deck. It waits until they stand down, and
//! if the next one's hour comes first it is lost.
//!
//! Every ship lives so, yours and the enemy's. What is not acted: the cook's cooking and the
//! carrying up from the hold and the galley (LIF-12).
//!
//! Places left for what comes next: grog goes out with dinner and supper ([`fare`], [`eat`]; the rum
//! is in the hold; LIF-07); short allowance is a part of the full fare, to be taken where [`pipe`]
//! has it from [`fare`] (LIF-08); the dog watches change which watch has the deck in
//! [`crew::starboard_has_the_deck`] and nowhere else, and the bells may call the hours (LIF-02).

use crate::crew::{self, Role};
use crate::hull::MessTable;
use crate::melee;
use crate::mood::Event;
use crate::ship::{Note, Ship};
use crate::stores::{Goods, Stores, VICTUALS};
use crate::weather::clock;
use tachyon::life::mind::{Goal, Routine, Task};
use tachyon::prelude::*;
use tachyon::rng::hash3;

const DAY: f64 = 86400.0;
/// Thirst a litre of water takes off a man: the engine's own half litre takes off 0.35.
pub const SLAKES: f32 = 0.7;
/// What he dips from the scuttlebutt at a time, litres.
const CUP: f32 = 0.5;
/// Seconds between one look round for thirsty men and the next, and between one mouthful and the
/// next at table.
const LOOK_ROUND: f32 = 5.0;
const MOUTHFUL: f32 = 2.0;
/// Seconds a man may take to get to the scuttlebutt before he thinks better of it.
const PATIENCE: f32 = 240.0;
/// Seconds before the first man at table has his plate, and before the watch's time is up that the
/// last has it.
const GRACE: f64 = 180.0;
/// A meal this many seconds behind its hour is late.
const LATE: f64 = 600.0;
/// The purser speaks up when there is no more than this many days of something left.
const LOW: [f32; 2] = [7.0, 3.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meal {
    Breakfast,
    Dinner,
    Supper,
}

pub const MEALS: [Meal; 3] = [Meal::Breakfast, Meal::Dinner, Meal::Supper];

impl Meal {
    /// The hour hands are piped to it.
    pub fn hour(self) -> f64 {
        match self {
            Meal::Breakfast => 8.0,
            Meal::Dinner => 12.0,
            Meal::Supper => 17.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Meal::Breakfast => "breakfast",
            Meal::Dinner => "dinner",
            Meal::Supper => "supper",
        }
    }

    /// How long each watch has at table, minutes.
    pub fn minutes(self) -> f64 {
        if self == Meal::Dinner { 30.0 } else { 20.0 }
    }
}

/// The meal at or next after a time (seconds from the midnight that began day 1), and when it is.
pub fn next_from(now: f64) -> (Meal, f64) {
    let today = (now / DAY).floor() * DAY;
    let hours = [0.0, DAY].into_iter().flat_map(|d| MEALS.map(|m| (m, today + d + m.hour() * 3600.0)));
    hours.into_iter().find(|&(_, at)| at >= now).unwrap_or((Meal::Breakfast, now))
}

/// Hours since the people last ate, at this hour of an ordinary day. (On the stroke of a meal they have
/// not had it yet.)
pub fn since_a_meal(hour: f64) -> f64 {
    MEALS.iter().map(|m| (hour - m.hour()).rem_euclid(24.0)).filter(|&h| h > 0.0).fold(24.0, f64::min)
}

/// What one man has at a meal: so much of each ware to eat, the water he drinks with it, and the
/// water the cook boils it in (litres).
#[derive(Clone, Debug, PartialEq)]
pub struct Fare {
    pub eats: Vec<(Goods, f32)>,
    pub drinks: f32,
    pub coppers: f32,
}

impl Fare {
    /// The hunger it takes off him.
    pub fn feeds(&self) -> f32 {
        self.eats.iter().map(|&(g, q)| q * g.ware().feeds).sum()
    }

    /// What each of so many people can have of it with what is in the hold, shared out alike. Men
    /// drink before the cook has his water for the coppers.
    fn shared(&self, stores: &Stores, mouths: usize) -> Fare {
        let each = |g: Goods| stores.left(g) / mouths.max(1) as f32;
        let water = each(Goods::Water);
        let drinks = self.drinks.min(water);
        Fare { eats: self.eats.iter().map(|&(g, q)| (g, q.min(each(g)))).collect(), drinks, coppers: self.coppers.min(water - drinks) }
    }

    /// "salt pork, pease and biscuit": what there is of it.
    pub fn words(&self) -> String {
        let names: Vec<&str> = self.eats.iter().filter(|e| e.1 > 0.0).map(|e| if e.0 == Goods::Oatmeal { "burgoo" } else { e.0.name() }).collect();
        listed(&names)
    }
}

/// "a, b and c".
fn listed(v: &[&str]) -> String {
    match v {
        [] => "nothing".into(),
        [a] => a.to_string(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// What dinner is, by the day. Day 1 is a Tuesday: beef on Tuesday and Saturday, pork with pease on
/// Thursday and Sunday, and the other three are banyan days, with no meat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dish {
    Beef,
    Pork,
    Banyan,
}

const DINNERS: [Dish; 7] = [Dish::Beef, Dish::Banyan, Dish::Pork, Dish::Banyan, Dish::Beef, Dish::Pork, Dish::Banyan];

/// The full allowance of one man at a meal on a day (from 1). Over a week it comes to what he is
/// allowed for one (`Ware::a_week`), but for the rum and what he has at the scuttlebutt.
pub fn fare(meal: Meal, day: u64) -> Fare {
    let bread = (Goods::Biscuit, 1.0 / 3.0);
    match meal {
        Meal::Breakfast => Fare { eats: vec![(Goods::Oatmeal, 3.0 / 7.0), bread], drinks: 0.75, coppers: 0.75 },
        Meal::Dinner => {
            let mut eats = match DINNERS[(day.max(1) - 1) as usize % 7] {
                Dish::Beef => vec![(Goods::Beef, 2.0)],
                Dish::Pork => vec![(Goods::Pork, 1.0), (Goods::Pease, 0.5)],
                Dish::Banyan => vec![(Goods::Pease, 1.0 / 3.0)],
            };
            eats.push(bread);
            Fare { eats, drinks: 0.5, coppers: 1.25 }
        }
        Meal::Supper => Fare { eats: vec![bread, (Goods::Cheese, 1.0 / 7.0), (Goods::Butter, 1.0 / 7.0)], drinks: 0.5, coppers: 0.0 },
    }
}

/// The last meal a man had: which, when, and what part of his full allowance it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ate {
    pub meal: Meal,
    pub at: f64,
    pub share: f32,
}

/// He is off to the scuttlebutt: what he goes back to afterwards, and how long he will try to get there.
#[derive(Clone, Debug)]
pub struct Errand {
    back_to: Routine,
    left: f32,
}

/// A meal that is on.
#[derive(Clone, Debug)]
pub struct Sitting {
    pub meal: Meal,
    /// When hands were piped to it.
    pub piped: f64,
    /// What each man has: the full allowance, or his share of what there is; and what part of the
    /// full allowance of food that is.
    pub fare: Fare,
    pub share: f32,
    /// The watch at table (starboard or larboard; the other has the deck), and whether it is the
    /// second to go.
    pub starboard: bool,
    pub second: bool,
    /// When this watch went to it, and when its time is up.
    pub sat: f64,
    pub up: f64,
    /// Each man's place at table, by his place in `Ship::people`: none for the other watch, and for
    /// those who have theirs where they are.
    pub seats: Vec<Option<Pos>>,
    /// The tables slung for it, and the candles on them.
    pub tables: Vec<ThingId>,
    /// They have been called away from it, and it waits for them.
    pub waits: bool,
}

/// A ship's meals: the one that is on, and the next.
#[derive(Clone, Debug, Default)]
pub struct Mess {
    pub on: Option<Sitting>,
    pub next: Option<(Meal, f64)>,
    /// Meals served, and meals that never were.
    pub served: u32,
    pub missed: u32,
    /// It has been said that the next one waits.
    told: bool,
    /// The day the scuttlebutt was last filled.
    filled: Option<u64>,
    /// How low the purser has said each victual is (`LOW`).
    low: [u8; VICTUALS.len()],
    /// Seconds until thirsty men are next looked for, and until those at table next eat.
    look: f32,
    chew: f32,
}

impl Mess {
    /// The meal the people are at now, if they are not called away from it.
    pub fn at_table(&self) -> Option<&Sitting> {
        self.on.as_ref().filter(|m| !m.waits)
    }
}

/// How many there are to feed: everyone alive aboard, those below who are not embarked with the rest.
pub fn mouths(ship: &Ship) -> usize {
    ship.people.iter().filter(|p| ship.alive(p)).count()
}

/// Something of a man's own between 0 and 1, so that they do not all do a thing at once.
fn his_own(i: usize, salt: i32) -> f32 {
    (hash3(i as i32, salt, 7, 0x3E55) & 0xFFFF) as f32 / 65535.0
}

/// He has his meal where he is: he cannot leave his post, or it is not for him to go to a table.
fn served_at_his_post(r: Role) -> bool {
    matches!(r, Role::Captain | Role::Helmsman | Role::Cook)
}

fn say(ship: &mut Ship, text: String, urgent: bool) {
    // What is urgent in another ship is told in yours; her dinner is not.
    let urgent = urgent && ship.player;
    ship.notes.push(Note { text, urgent });
}

/// One tick of her people's eating and drinking (`dt` seconds). True if men have been called to
/// table, or from it, and everybody must be sent to his place (`Ship::assign`).
pub fn step(ship: &mut Ship, dt: f32) -> bool {
    let now = ship.craft.scene.clock.seconds();
    scuttlebutt(ship, dt);
    let (meal, due) = *ship.mess.next.get_or_insert_with(|| next_from(now));
    if ship.mess.on.is_none() && now < due {
        return false;
    }
    let kept = kept_from_it(ship);
    let Some(mut on) = ship.mess.on.take() else {
        let Some(why) = kept else {
            pipe(ship, meal, due, now);
            return true;
        };
        if now >= next_from(due + 1.0).1 {
            go_without(ship, meal, "The people");
            ship.mess.next = Some(next_from(due + 1.0));
        } else if !std::mem::replace(&mut ship.mess.told, true) {
            say(ship, format!("It is time for {}, and {why}: it must wait.", meal.name()), false);
        }
        return false;
    };
    if kept.is_some() {
        let called = !std::mem::replace(&mut on.waits, true);
        if called {
            trice_up(ship, &mut on);
            say(ship, format!("The people are called from their {}: the tables are struck down.", on.meal.name()), false);
        }
        // The next meal's hour has come: this one is lost to those who have not had it.
        if now >= due {
            let some = ship.people.iter().any(|p| has_had(p, &on));
            go_without(ship, on.meal, if some { "Some of the people" } else { "The people" });
        } else {
            ship.mess.on = Some(on);
        }
        return called;
    }
    if std::mem::replace(&mut on.waits, false) {
        say(ship, format!("The people go back to their {}.", on.meal.name()), false);
        sit_down(ship, &mut on, now);
        ship.mess.on = Some(on);
        return true;
    }
    ship.mess.chew -= dt;
    if ship.mess.chew <= 0.0 {
        ship.mess.chew = MOUTHFUL;
        serve(ship, &on, now, false);
    }
    if now < on.up {
        ship.mess.on = Some(on);
        return false;
    }
    // Their time is up: whoever has not got to it yet has it now, where he is.
    serve(ship, &on, now, true);
    trice_up(ship, &mut on);
    if on.second {
        ship.mess.served += 1;
        say(ship, format!("{} is over: the tables are triced up.", capitalised(on.meal.name())), false);
        purser(ship);
    } else {
        (on.second, on.starboard) = (true, !on.starboard);
        say(ship, format!("The {} watch goes to {}, and the other has the deck.", watch_name(on.starboard), on.meal.name()), false);
        sit_down(ship, &mut on, now);
        ship.mess.on = Some(on);
    }
    true
}

/// What keeps the people from a meal, if anything does: they are at quarters, there is an enemy aboard
/// (not in a ship that has struck, whose people have laid down their arms), or boarders are going away.
fn kept_from_it(ship: &Ship) -> Option<&'static str> {
    if ship.orders.quarters {
        Some("the people are at quarters")
    } else if !ship.struck && (melee::mixed(ship) || ship.people.iter().any(|p| p.boarding)) {
        Some("there is boarding to be done")
    } else {
        None
    }
}

fn watch_name(starboard: bool) -> &'static str {
    if starboard { "starboard" } else { "larboard" }
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// A meal is lost to `who` have not had it.
fn go_without(ship: &mut Ship, meal: Meal, who: &str) {
    ship.mess.told = false;
    ship.mess.missed += 1;
    say(ship, format!("{who} have gone without their {}.", meal.name()), true);
}

/// Hands are piped to a meal: what there is for each is reckoned, and the watch below goes to it.
fn pipe(ship: &mut Ship, meal: Meal, due: f64, now: f64) {
    ship.mess.next = Some(next_from(due + 1.0));
    ship.mess.told = false;
    let full = fare(meal, (due / DAY) as u64 + 1);
    let fare = full.shared(&ship.stores, mouths(ship));
    let share = fare.feeds() / full.feeds();
    let starboard = !crew::starboard_has_the_deck(ship.craft.scene.clock.hour());
    let late = if now - due > LATE { format!(", late, at {}", clock(now)) } else { String::new() };
    if share < 0.01 {
        say(ship, format!("Hands to {}{late}, and there is none: the casks are empty.", meal.name()), true);
    } else {
        let banyan = if meal == Meal::Dinner && !full.eats.iter().any(|e| matches!(e.0, Goods::Beef | Goods::Pork)) { ", for it is a banyan day" } else { "" };
        say(ship, format!("Hands to {}{late}: {}{banyan}. The {} watch goes first.", meal.name(), fare.words(), watch_name(starboard)), false);
    }
    if let Some(short) = short_commons(&full, &fare, share).filter(|_| share >= 0.01) {
        say(ship, short, true);
    }
    let mut on = Sitting { meal, piped: now, fare, share, starboard, second: false, sat: now, up: now, seats: Vec::new(), tables: Vec::new(), waits: false };
    sit_down(ship, &mut on, now);
    ship.mess.on = Some(on);
}

/// What is wanting of a meal, if anything is: "Short commons: no salt beef and 40% of the biscuit.
/// Each man has 10% of his allowance of food."
fn short_commons(full: &Fare, fare: &Fare, share: f32) -> Option<String> {
    let mut wants: Vec<String> = Vec::new();
    for (f, g) in full.eats.iter().zip(&fare.eats) {
        let part = g.1 / f.1;
        if part < 0.01 {
            wants.push(format!("no {}", f.0.name()));
        } else if part < 0.95 {
            wants.push(format!("{:.0}% of the {}", part * 100.0, f.0.name()));
        }
    }
    let water = (fare.drinks + fare.coppers) / (full.drinks + full.coppers);
    if water < 0.95 {
        wants.push(if water < 0.01 { "no water".into() } else { format!("{:.0}% of the water", water * 100.0) });
    }
    if wants.is_empty() {
        return None;
    }
    let wants: Vec<&str> = wants.iter().map(|s| s.as_str()).collect();
    Some(format!("Short commons: {}. Each man has {:.0}% of his allowance of food.", listed(&wants), share * 100.0))
}

/// The watch whose turn it is goes to table: every man of it who can walk and has not had this meal
/// yet has a place, the officers at theirs and the people by messes, and the tables are slung for them.
fn sit_down(ship: &mut Ship, on: &mut Sitting, now: f64) {
    // (Nobody of this watch may be left to eat, if they were called away from it near its end.)
    let left = ship.people.iter().any(|p| p.starboard_watch == on.starboard && ship.able(p) && !has_had(p, on));
    (on.sat, on.up) = (now, if left { now + on.meal.minutes() * 60.0 } else { now });
    on.seats = vec![None; ship.people.len()];
    let life = &ship.craft.scene.life;
    let (mut officers, mut people): (Vec<usize>, Vec<usize>) = (0..ship.people.len())
        .filter(|&i| {
            let p = &ship.people[i];
            let walks = p.thing.and_then(|id| life.get(id)).is_some_and(|c| c.alive && !c.out && c.caps.moving > 0.3);
            walks && p.starboard_watch == on.starboard && !served_at_his_post(p.role) && free(p) && !has_had(p, on)
        })
        .partition(|&i| ship.people[i].ties.mess < 2);
    people.sort_by_key(|&i| (ship.people[i].ties.mess, i));
    let tables = std::mem::take(&mut ship.layout.tables);
    let mut slung = seat(&mut officers, tables.iter().filter(|t| t.officers), &mut on.seats);
    // Officers there is no room for sit down with the people; people there is no room for eat on deck.
    officers.append(&mut people);
    let mut people = officers;
    slung.extend(seat(&mut people, tables.iter().filter(|t| !t.officers), &mut on.seats));
    for (k, i) in people.into_iter().enumerate() {
        on.seats[i] = ship.layout.waist.get(k % ship.layout.waist.len().max(1)).copied();
    }
    // A candle to each table.
    let (things, kinds) = (&mut ship.craft.scene.things, &ship.kinds);
    for t in slung {
        on.tables.extend(t.top.iter().map(|&p| things.spawn(kinds.table, p)));
        on.tables.push(things.spawn(kinds.dip, t.top[t.top.len() / 2]));
    }
    ship.layout.tables = tables;
}

/// Give these hands places at the tables, one table after another, for as long as there are both.
/// The tables that are wanted for them.
fn seat<'a>(hands: &mut Vec<usize>, tables: impl Iterator<Item = &'a MessTable>, seats: &mut [Option<Pos>]) -> Vec<&'a MessTable> {
    let mut slung = Vec::new();
    for t in tables {
        let n = hands.len().min(t.seats.len());
        if n == 0 {
            break;
        }
        for (i, &at) in hands.drain(..n).zip(&t.seats) {
            seats[i] = Some(at);
        }
        slung.push(t);
    }
    slung
}

/// The tables are triced up to the beams, out of the way.
fn trice_up(ship: &mut Ship, on: &mut Sitting) {
    for t in on.tables.drain(..) {
        ship.craft.scene.things.despawn(t);
    }
    on.seats.clear();
}

/// He has had this meal already.
fn has_had(p: &crew::Person, on: &Sitting) -> bool {
    p.ate.is_some_and(|a| a.at >= on.piped)
}

/// He is about his ordinary duties: not in a boarding party or a fight, nor of another ship.
fn free(p: &crew::Person) -> bool {
    p.home.is_none() && p.crossed.is_none() && !p.boarding && !p.fray.engaged && !p.fray.turned_out
}

/// The men of the watch at table eat, each when his plate has come to him and he has got to his
/// place; `all` of those who have not yet, when the time is up.
fn serve(ship: &mut Ship, on: &Sitting, now: f64, all: bool) {
    for i in 0..ship.people.len() {
        let p = &ship.people[i];
        if p.starboard_watch != on.starboard || has_had(p, on) || !ship.able(p) {
            continue;
        }
        let plate = on.sat + GRACE + his_own(i, on.meal as i32) as f64 * (on.up - on.sat - 2.0 * GRACE);
        let there = match (on.seats.get(i).copied().flatten(), ship.pos_of(p)) {
            (Some(seat), Some(at)) => at.z == seat.z && at.dist2d(seat) <= 1,
            // Where he is: at his post, or below with those who are not embarked.
            _ => true,
        };
        if all || (there && now >= plate) {
            eat(ship, i, on, now);
        }
    }
}

/// One man eats his share: it comes out of the casks, and off his hunger and thirst.
fn eat(ship: &mut Ship, i: usize, on: &Sitting, now: f64) {
    let things = &mut ship.craft.scene.things;
    let food: f32 = on.fare.eats.iter().map(|&(g, q)| ship.stores.draw(things, g, q) * g.ware().feeds).sum();
    let drunk = ship.stores.draw(things, Goods::Water, on.fare.drinks);
    ship.stores.draw(things, Goods::Water, on.fare.coppers);
    if let Some(c) = ship.people[i].thing.and_then(|id| ship.craft.scene.life.get_mut(id)) {
        c.needs.hunger = (c.needs.hunger - food).max(0.0);
        c.needs.thirst = (c.needs.thirst - SLAKES * drunk).max(0.0);
        c.mind.asleep = false;
    }
    ship.people[i].ate = Some(Ate { meal: on.meal, at: now, share: on.share });
    ship.people[i].appraise(Event::Fed, on.share);
}

/// The purser on what is running low, once at a week and once at three days.
fn purser(ship: &mut Ship) {
    let n = mouths(ship);
    for (k, g) in VICTUALS.into_iter().enumerate() {
        let days = ship.stores.days(g, n);
        let low = LOW.iter().filter(|&&d| days < d).count() as u8;
        if low > ship.mess.low[k] && g != Goods::Rum {
            let said = match days {
                d if d < 0.05 => format!("The purser reports that the {} is all gone.", g.name()),
                d if d < 1.0 => format!("The purser reports {} for less than a day, and no more.", g.name()),
                d => format!("The purser reports {} for {} day{}, and no more.", g.name(), d.floor(), if d < 2.0 { "" } else { "s" }),
            };
            say(ship, said, true);
        }
        ship.mess.low[k] = low;
    }
}

/// The scuttlebutt: filled from the hold each morning at breakfast time, and thirsty men come to it.
fn scuttlebutt(ship: &mut Ship, dt: f32) {
    let (day, hour) = (ship.craft.scene.clock.day(), ship.craft.scene.clock.hour());
    let morning = hour >= Meal::Breakfast.hour();
    let filled = *ship.mess.filled.get_or_insert(if morning { day } else { day - 1 });
    if morning && filled < day {
        ship.mess.filled = Some(day);
        let n = mouths(ship);
        ship.stores.fill_scuttlebutt(&mut ship.craft.scene.things, n);
    }
    ship.mess.look -= dt;
    if ship.mess.look > 0.0 {
        return;
    }
    ship.mess.look = LOOK_ROUND;
    let butt = ship.layout.scuttlebutt;
    for i in 0..ship.people.len() {
        let p = &ship.people[i];
        let going = p.errand.is_some();
        let Some(c) = p.thing.and_then(|id| ship.craft.scene.life.get(id)).filter(|c| c.alive && !c.out && !c.mind.asleep && free(p)) else {
            if going {
                ship.people[i].errand = None;
            }
            continue;
        };
        if going {
            let there = ship.pos_of(p).is_some_and(|at| at.z == butt.z && at.dist2d(butt) <= 1);
            if there {
                drink(ship, i);
            }
            let Some(e) = ship.people[i].errand.as_mut() else { continue };
            e.left -= LOOK_ROUND;
            if there || e.left <= 0.0 {
                let back = std::mem::take(&mut e.back_to);
                ship.people[i].errand = None;
                set_about(ship, i, back);
            }
            continue;
        }
        let (thirst, walks) = (c.needs.thirst, c.caps.moving > 0.3);
        if thirst < 0.35 + 0.2 * his_own(i, 11) || ship.stores.scuttlebutt.as_ref().map_or(true, |b| b.empty()) {
            continue;
        }
        // At table he drinks with his meal; at quarters, or if he cannot leave his post, it is brought to him.
        if ship.mess.at_table().is_some_and(|m| m.starboard == p.starboard_watch) {
            continue;
        }
        if ship.orders.quarters || !walks || served_at_his_post(p.role) {
            drink(ship, i);
            continue;
        }
        let back_to = c.mind.routine.clone();
        ship.people[i].errand = Some(Errand { back_to, left: PATIENCE });
        set_about(ship, i, Routine::new().with(0.0, 24.0, Task::Work { at: butt, radius: 1 }));
    }
}

/// He dips himself a cup.
fn drink(ship: &mut Ship, i: usize) {
    let got = ship.stores.dip(&mut ship.craft.scene.things, CUP);
    if let Some(c) = ship.people[i].thing.and_then(|id| ship.craft.scene.life.get_mut(id)) {
        c.needs.thirst = (c.needs.thirst - SLAKES * got).max(0.0);
    }
}

/// Send a man about something, at once.
fn set_about(ship: &mut Ship, i: usize, routine: Routine) {
    if let Some(c) = ship.people[i].thing.and_then(|id| ship.craft.scene.life.get_mut(id)) {
        c.mind.routine = routine;
        c.mind.next_plan = 0;
        c.mind.next_think = 0;
        c.mind.path.clear();
        c.mind.goal = Goal::Idle(0);
    }
}

/// Her people as they are at this hour of an ordinary day: as hungry and as thirsty as the time since
/// they last ate has made them.
pub fn come_aboard(ship: &mut Ship) {
    let days = (since_a_meal(ship.craft.scene.clock.hour()) / 24.0) as f32;
    let life = &mut ship.craft.scene.life;
    for c in &mut life.creatures {
        let r = life.species[c.species as usize].needs;
        (c.needs.hunger, c.needs.thirst) = ((r.hunger * days).min(1.0), (r.thirst * days).min(1.0));
    }
}

/// What the people are at, for the status strip: "at dinner".
pub fn words(ship: &Ship) -> Option<String> {
    ship.mess.at_table().map(|m| format!("at {}", m.meal.name()))
}

/// How the messes stand, for the SHIP panel: the meal that is on, or the next and what it will be.
pub fn report(ship: &Ship) -> String {
    if let Some(m) = &ship.mess.on {
        if m.waits {
            return format!("{} waits: {}.", capitalised(m.meal.name()), kept_from_it(ship).unwrap_or("they go back to it now"));
        }
        let part = if m.share < 0.95 { format!(", {:.0}% of the allowance", m.share * 100.0) } else { String::new() };
        return format!("At {} until {}: the {} watch. {}{part}.", m.meal.name(), clock(m.up), watch_name(m.starboard), capitalised(&m.fare.words()));
    }
    let now = ship.craft.scene.clock.seconds();
    let (meal, due) = ship.mess.next.unwrap_or_else(|| next_from(now));
    let what = fare(meal, (due / DAY) as u64 + 1).shared(&ship.stores, mouths(ship)).words();
    let waits = kept_from_it(ship).filter(|_| now > due).map_or(String::new(), |why| format!(", but it waits: {why}"));
    format!("{} at {}: {what}{waits}.", capitalised(meal.name()), clock(due))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stores::{AT_THE_BUTT, WARES};

    #[test]
    fn meals_are_at_eight_noon_and_five() {
        let h = 3600.0;
        assert_eq!(next_from(10.0 * h), (Meal::Dinner, 12.0 * h));
        assert_eq!(next_from(12.0 * h), (Meal::Dinner, 12.0 * h), "on the stroke of noon it is dinner now");
        assert_eq!(next_from(12.0 * h + 1.0), (Meal::Supper, 17.0 * h));
        assert_eq!(next_from(DAY + 20.0 * h), (Meal::Breakfast, 2.0 * DAY + 8.0 * h), "and tomorrow's breakfast after supper");
        assert_eq!((since_a_meal(10.0), since_a_meal(3.0), since_a_meal(12.0)), (2.0, 10.0, 4.0));
    }

    #[test]
    fn a_weeks_fare_is_a_weeks_allowance() {
        for w in WARES.iter().filter(|w| w.a_week > 0.0 && w.goods != Goods::Rum) {
            let mut had = if w.goods == Goods::Water { 7.0 * AT_THE_BUTT } else { 0.0 };
            for day in 1..=7 {
                for m in MEALS {
                    let f = fare(m, day);
                    had += f.eats.iter().filter(|e| e.0 == w.goods).map(|e| e.1).sum::<f32>();
                    had += if w.goods == Goods::Water { f.drinks + f.coppers } else { 0.0 };
                }
            }
            assert!((had - w.a_week).abs() < 0.01, "{}: {had} in a week, and {} allowed", w.name, w.a_week);
        }
    }

    #[test]
    fn every_day_feeds_a_man_and_a_banyan_day_least() {
        let day = |d: u64| MEALS.iter().map(|&m| fare(m, d).feeds()).sum::<f32>();
        for d in 1..=7 {
            assert!(day(d) > 0.95, "day {d} feeds only {:.2} of a day's hunger", day(d));
            assert!(MEALS.iter().map(|&m| fare(m, d).drinks).sum::<f32>() * SLAKES > 1.1, "day {d}: thirsty");
        }
        assert!(day(2) < day(1) && day(2) < day(3), "no meat on day 2");
        assert_eq!(fare(Meal::Dinner, 3).words(), "salt pork, pease and biscuit");
        assert_eq!(fare(Meal::Breakfast, 3).words(), "burgoo and biscuit");
    }

    #[test]
    fn short_commons_says_what_is_wanting() {
        let full = fare(Meal::Dinner, 1);
        let mut had = full.clone();
        assert_eq!(short_commons(&full, &had, 1.0), None);
        had.eats[0].1 = 0.0;
        had.eats[1].1 *= 0.4;
        let said = short_commons(&full, &had, had.feeds() / full.feeds()).unwrap();
        assert_eq!(said, "Short commons: no salt beef and 40% of the biscuit. Each man has 10% of his allowance of food.");
    }
}
