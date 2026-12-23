//! The people's meals (LIF-05), their grog (LIF-07) and their water (LIF-09): what keeps hunger and thirst
//! from them, and a sailor content; and the two things a captain can order of the purser, short allowance
//! and the mainbrace spliced (LIF-08).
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
//! With dinner and with supper goes his grog: a quarter of a pint of rum from the puncheon, in the half
//! litre of water he drinks at table. It pleases him the more, the worse he wanted it ([`wants_drink`]).
//!
//! Between meals a thirsty man goes to the scuttlebutt, the cask of water by the mainmast that is
//! filled each morning, and dips himself half a litre; at quarters it is brought to him.
//!
//! On short allowance they are served two thirds of everything, food, water and grog, so that what is in
//! the hold lasts half as long again. A meal that is short, by order or for want of stores, or that has no
//! grog to it, is short commons, and they are angry at it until it is made good ([`minds`]). When the
//! mainbrace is spliced every man has half a pint of rum over and above: a tub is set by the mainmast and
//! the messes are called to it in turn, the watch on deck first; at quarters, and at table, it is brought
//! to them.
//!
//! No meal is served at quarters or with an enemy on her deck. It waits until they stand down, and
//! if the next one's hour comes first it is lost.
//!
//! Every ship lives so, yours and the enemy's. What is not acted: the cook's cooking and the
//! carrying up from the hold and the galley (LIF-12).
//!
//! Which watch has the deck is [`crew::starboard_has_the_deck`]'s to say, and nobody else's; the bells call
//! the hours (`bells`, LIF-02). Left for what comes next: what drink does to a man at his work, and what he
//! does to come by more of it, is not decided (DIS-03).

use crate::crew::{self, Person, Role};
use crate::hull::MessTable;
use crate::melee;
use crate::mood::{Character, Event, Feeling};
use crate::ship::{Note, Ship};
use crate::stores::{figure, Goods, Stores, AT_THE_BUTT, VICTUALS};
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
/// A man with less than this part of his allowance, of food or of grog, is on short commons.
pub const ENOUGH: f32 = 0.95;
/// The part of everything that is served out on short allowance: six men on the allowance of four.
pub const SHORT_ALLOWANCE: f32 = 2.0 / 3.0;

/// The rum in a man's grog with his dinner, and again with his supper, pints; and the water to a pint
/// of it, litres (three and a half parts to one).
pub const TOT: f32 = 0.25;
pub const WATERED: f32 = 2.0;
/// The rum each man has when the mainbrace is spliced, and the seconds before it can be done again.
pub const MAINBRACE: f32 = 0.5;
pub const AGAIN: f64 = 3600.0;
/// The most seconds between one mess called to the tub and the next, and in which all have been called;
/// and those after which whoever has still not had his has it brought to him.
const TURN: f32 = 20.0;
const TURNS: f32 = 300.0;
const LAST_CALL: f64 = 900.0;
/// Seconds a man stands over his tot: it is to be drunk at the tub, and not carried off.
const OVER_IT: f32 = 15.0;
/// How fast a man who cannot go without drink comes to want one (0..1 in an hour), and what a pint of rum
/// takes off it: the old game's, whose daily issue took off 0.7.
const CRAVES: f32 = 0.12;
const EASES: f32 = 2.8;
/// How much a man minds a meal with nothing to eat, and one with no grog when he could not want it more, as
/// weights of [`Event::ShortCommons`]: on two thirds of everything most men are vexed, and the hot-tempered
/// angry for all to see.
const MINDS_FOOD: f32 = 6.0;
const MINDS_GROG: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meal {
    Breakfast,
    Dinner,
    Supper,
}

pub const MEALS: [Meal; 3] = [Meal::Breakfast, Meal::Dinner, Meal::Supper];
/// The meals that grog is served with.
const WITH_GROG: [Meal; 2] = [Meal::Dinner, Meal::Supper];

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

/// Hours since the last of these meals, at this hour of an ordinary day. (On the stroke of a meal they
/// have not had it yet.)
fn since(meals: &[Meal], hour: f64) -> f64 {
    meals.iter().map(|m| (hour - m.hour()).rem_euclid(24.0)).filter(|&h| h > 0.0).fold(24.0, f64::min)
}

/// Hours since the people last ate, at this hour of an ordinary day.
pub fn since_a_meal(hour: f64) -> f64 {
    since(&MEALS, hour)
}

/// What one man has at a meal: so much of each ware to eat, the water he drinks with it, the water the
/// cook boils it in (litres), and the rum in his grog (pints), which is mixed with what he drinks.
#[derive(Clone, Debug, PartialEq)]
pub struct Fare {
    pub eats: Vec<(Goods, f32)>,
    pub drinks: f32,
    pub coppers: f32,
    pub rum: f32,
}

impl Fare {
    /// The hunger it takes off him.
    pub fn feeds(&self) -> f32 {
        self.eats.iter().map(|&(g, q)| q * g.ware().feeds).sum()
    }

    /// This part of it, of everything alike.
    fn part(&self, part: f32) -> Fare {
        Fare { eats: self.eats.iter().map(|&(g, q)| (g, q * part)).collect(), drinks: self.drinks * part, coppers: self.coppers * part, rum: self.rum * part }
    }

    /// What each of so many people can have of it with what is in the hold, shared out alike. Men
    /// drink before the cook has his water for the coppers.
    fn shared(&self, stores: &Stores, mouths: usize) -> Fare {
        let each = |g: Goods| stores.left(g) / mouths.max(1) as f32;
        let water = each(Goods::Water);
        let drinks = self.drinks.min(water);
        Fare { eats: self.eats.iter().map(|&(g, q)| (g, q.min(each(g)))).collect(), drinks, coppers: self.coppers.min(water - drinks), rum: self.rum.min(each(Goods::Rum)) }
    }

    /// "salt pork, pease, biscuit and grog": what there is of it.
    pub fn words(&self) -> String {
        let mut names: Vec<&str> = self.eats.iter().filter(|e| e.1 > 0.0).map(|e| if e.0 == Goods::Oatmeal { "burgoo" } else { e.0.name() }).collect();
        names.extend((self.rum > 0.0).then_some("grog"));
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
/// allowed for one (`Ware::a_week`), but for what he has at the scuttlebutt.
pub fn fare(meal: Meal, day: u64) -> Fare {
    let bread = (Goods::Biscuit, 1.0 / 3.0);
    match meal {
        Meal::Breakfast => Fare { eats: vec![(Goods::Oatmeal, 3.0 / 7.0), bread], drinks: 0.75, coppers: 0.75, rum: 0.0 },
        Meal::Dinner => {
            let mut eats = match DINNERS[(day.max(1) - 1) as usize % 7] {
                Dish::Beef => vec![(Goods::Beef, 2.0)],
                Dish::Pork => vec![(Goods::Pork, 1.0), (Goods::Pease, 0.5)],
                Dish::Banyan => vec![(Goods::Pease, 1.0 / 3.0)],
            };
            eats.push(bread);
            Fare { eats, drinks: TOT * WATERED, coppers: 1.25, rum: TOT }
        }
        Meal::Supper => Fare { eats: vec![bread, (Goods::Cheese, 1.0 / 7.0), (Goods::Butter, 1.0 / 7.0)], drinks: TOT * WATERED, coppers: 0.0, rum: TOT },
    }
}

/// The last meal a man had: which, when, what part of his full allowance of food it was, and what part of
/// his grog he had with the last that it goes with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ate {
    pub meal: Meal,
    pub at: f64,
    pub share: f32,
    pub grog: f32,
}

/// The last grog a man had: when, the rum in it (pints; none, if it was before the game began), and how
/// much he still wanted a drink after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tot {
    pub at: f64,
    pub rum: f32,
    pub wants: f32,
}

/// How much a man wants a drink, 0..1 (CRW-13): the more with every hour since his last, and the faster the
/// more he craves it. By noon, nineteen hours after his supper's, it is most of what an ordinary hand has
/// on his mind.
pub fn wants_drink(p: &Person, now: f64) -> f32 {
    p.tot.map_or(0.0, |t| (t.wants + p.cravings.drink * CRAVES * ((now - t.at).max(0.0) / 3600.0) as f32).min(1.0))
}

/// How much a man minds what he was last served, as a weight of [`Event::ShortCommons`] (LIF-06): what was
/// wanting of his food, and of his grog, and that the more the worse he wants a drink. Nothing, if he had
/// enough.
pub fn minds(p: &Person, now: f64) -> f32 {
    let wanting = |part: f32| if part < ENOUGH { 1.0 - part } else { 0.0 };
    p.ate.map_or(0.0, |a| MINDS_FOOD * wanting(a.share) + MINDS_GROG * wanting(a.grog) * wants_drink(p, now))
}

/// What a man leaves his place for: a drink at the scuttlebutt, his tot at the grog tub, to strike the bell
/// (`bells`), or a quartermaster to sleep while the other has the wheel (`Ship::share_the_wheel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Business {
    Water,
    Grog,
    Bell,
    Sleep,
    /// The braces, when she goes about (`about`).
    Braces,
}

/// He is off to the scuttlebutt, the grog tub, the bell or his hammock: what he goes back to afterwards, and how
/// long he will try to get there, or stand over his tot once he has it.
#[derive(Clone, Debug)]
pub struct Errand {
    pub on: Business,
    back_to: Routine,
    left: f32,
    served: bool,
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
    /// What part of his full allowance of grog he has (none at breakfast, when none is due to him).
    pub grog: Option<f32>,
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

/// The mainbrace being spliced (LIF-08): an extra issue of grog to all hands, out of the captain's goodwill.
#[derive(Clone, Debug)]
pub struct Splicing {
    /// When it was ordered, the rum there is for each man (pints), and what has been drunk of it so far.
    pub since: f64,
    pub rum: f32,
    pub drunk: f32,
    /// When each man is called to the tub, in seconds from the order, by his place in `Ship::people`: none
    /// once he has had his.
    pub calls: Vec<Option<f32>>,
    /// The tub it is served from, by the mainmast, and the places round it where they stand.
    pub tub: ThingId,
    round: Vec<Pos>,
}

/// A ship's meals: the one that is on, and the next.
#[derive(Clone, Debug, Default)]
pub struct Mess {
    pub on: Option<Sitting>,
    pub next: Option<(Meal, f64)>,
    /// The mainbrace being spliced, and when it last was.
    pub splicing: Option<Splicing>,
    pub spliced: Option<f64>,
    /// The purser has been told to serve short allowance.
    short: bool,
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

/// The part of the full allowance that is served out to them: all of it, or two thirds (LIF-08).
pub fn allowance(ship: &Ship) -> f32 {
    if ship.orders.short_allowance { SHORT_ALLOWANCE } else { 1.0 }
}

/// For how many days a ware will last her people, at the allowance they are on.
pub fn days(ship: &Ship, g: Goods) -> f32 {
    ship.stores.days(g, mouths(ship)) / allowance(ship)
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

/// For how many whole days there is water, and food of every kind that there is any of yet, at the
/// allowance they are on.
pub fn lasts(ship: &Ship) -> f32 {
    let food = VICTUALS.into_iter().filter(|&g| g.ware().feeds > 0.0 && ship.stores.left(g) > 0.5).map(|g| days(ship, g));
    food.reduce(f32::min).unwrap_or(0.0).min(days(ship, Goods::Water)).floor()
}

/// The captain puts the people on short allowance, or back on the full one. What the purser tells him.
pub fn order_allowance(ship: &mut Ship) -> String {
    let short = !ship.orders.short_allowance;
    ship.orders.short_allowance = short;
    if short {
        format!("Two-thirds allowance from the next meal: food and water for {} days, and the people will mind it.", lasts(ship))
    } else {
        format!("The full allowance again from the next meal: food and water for {} days.", lasts(ship))
    }
}

/// The captain orders the mainbrace spliced. What he is told: that it is being done, or why it cannot be.
pub fn order_mainbrace(ship: &mut Ship) -> String {
    let no = no_splicing(ship, ship.craft.scene.clock.seconds());
    ship.orders.mainbrace = no.is_none();
    no.unwrap_or("Splice the mainbrace: half a pint of rum for every man, and they know whose doing it is.").into()
}

/// Why the mainbrace cannot be spliced, if it cannot.
fn no_splicing(ship: &Ship, now: f64) -> Option<&'static str> {
    if ship.mess.spliced.is_some_and(|at| now - at < AGAIN) {
        Some("Once is enough: any more within the hour, and you will have a drunken ship.")
    } else if fighting(ship) {
        Some("There is boarding to be done: the mainbrace must wait.")
    } else if ship.stores.left(Goods::Rum) < 0.25 * MAINBRACE * mouths(ship) as f32 {
        Some("There is not rum enough left in the hold to serve out.")
    } else {
        None
    }
}

/// One tick of her people's eating and drinking (`dt` seconds). True if men have been called to
/// table, or from it, and everybody must be sent to his place (`Ship::assign`).
pub fn step(ship: &mut Ship, dt: f32) -> bool {
    let now = ship.craft.scene.clock.seconds();
    hear_the_captain(ship, now);
    look_round(ship, now, dt);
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
            go_without(ship, meal, None);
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
            go_without(ship, on.meal, Some(&on));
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

/// What keeps the people from a meal, if anything does: they are at quarters, or they are fighting.
fn kept_from_it(ship: &Ship) -> Option<&'static str> {
    if ship.orders.quarters {
        Some("the people are at quarters")
    } else if fighting(ship) {
        Some("there is boarding to be done")
    } else {
        None
    }
}

/// There is an enemy aboard (not in a ship that has struck, whose people have laid down their arms), or
/// boarders are going away.
fn fighting(ship: &Ship) -> bool {
    !ship.struck && (melee::mixed(ship) || ship.people.iter().any(|p| p.boarding))
}

pub(crate) fn watch_name(starboard: bool) -> &'static str {
    if starboard { "starboard" } else { "larboard" }
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// A meal is lost to those who have not had it, and there are no shorter commons than that; it had been
/// piped (`on`), or it never was.
fn go_without(ship: &mut Ship, meal: Meal, on: Option<&Sitting>) {
    ship.mess.told = false;
    ship.mess.missed += 1;
    let had: Vec<bool> = ship.people.iter().map(|p| on.is_some_and(|on| has_had(p, on))).collect();
    for i in (0..had.len()).filter(|&i| !had[i]) {
        if ship.able(&ship.people[i]) {
            ship.people[i].appraise(Event::ShortCommons, MINDS_FOOD);
        }
    }
    let who = if had.contains(&true) { "Some of the people" } else { "The people" };
    say(ship, format!("{who} have gone without their {}.", meal.name()), true);
}

/// Hands are piped to a meal: what there is for each is reckoned, and the watch below goes to it.
fn pipe(ship: &mut Ship, meal: Meal, due: f64, now: f64) {
    ship.mess.next = Some(next_from(due + 1.0));
    ship.mess.told = false;
    let full = fare(meal, (due / DAY) as u64 + 1);
    let part = allowance(ship);
    let fare = full.part(part).shared(&ship.stores, mouths(ship));
    let share = fare.feeds() / full.feeds();
    let grog = (full.rum > 0.0).then(|| fare.rum / full.rum);
    let starboard = !crew::starboard_has_the_deck(now);
    let late = if now - due > LATE { format!(", late, at {}", clock(now)) } else { String::new() };
    if share < 0.01 {
        let none = if fare.rum > 0.0 { "nothing but grog" } else { "none" };
        say(ship, format!("Hands to {}{late}, and there is {none}: the casks are empty.", meal.name()), true);
    } else {
        let short = if part < 1.0 { ", on two-thirds allowance" } else { "" };
        let banyan = if meal == Meal::Dinner && !full.eats.iter().any(|e| matches!(e.0, Goods::Beef | Goods::Pork)) { ", for it is a banyan day" } else { "" };
        say(ship, format!("Hands to {}{late}{short}: {}{banyan}. The {} watch goes first.", meal.name(), fare.words(), watch_name(starboard)), false);
    }
    if let Some(short) = short_commons(&full, part, &fare, share).filter(|_| share >= 0.01) {
        say(ship, short, true);
    }
    let mut on = Sitting { meal, piped: now, fare, share, grog, starboard, second: false, sat: now, up: now, seats: Vec::new(), tables: Vec::new(), waits: false };
    sit_down(ship, &mut on, now);
    ship.mess.on = Some(on);
}

/// What is wanting of a meal, if there is less than was to be served out (`part` of the full allowance):
/// "Short commons: no salt beef and 40% of the biscuit. Each man has 10% of his allowance of food.",
/// "Short commons: no grog."
fn short_commons(full: &Fare, part: f32, fare: &Fare, share: f32) -> Option<String> {
    let mut wants: Vec<String> = Vec::new();
    let mut look = |name: &str, all: f32, got: f32| {
        let there = got / all;
        if there < 0.01 {
            wants.push(format!("no {name}"));
        } else if there < ENOUGH * part {
            wants.push(format!("{:.0}% of the {name}", there * 100.0));
        }
    };
    for (f, g) in full.eats.iter().zip(&fare.eats) {
        look(f.0.name(), f.1, g.1);
    }
    look("water", full.drinks + full.coppers, fare.drinks + fare.coppers);
    if full.rum > 0.0 {
        look("grog", full.rum, fare.rum);
    }
    if wants.is_empty() {
        return None;
    }
    let wants: Vec<&str> = wants.iter().map(|s| s.as_str()).collect();
    let each = if share < ENOUGH { format!(" Each man has {:.0}% of his allowance of food.", share * 100.0) } else { String::new() };
    Some(format!("Short commons: {}.{each}", listed(&wants)))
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
pub(crate) fn free(p: &crew::Person) -> bool {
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

/// One man eats his share and drinks his grog: it comes out of the casks, and off his hunger and thirst.
fn eat(ship: &mut Ship, i: usize, on: &Sitting, now: f64) {
    let things = &mut ship.craft.scene.things;
    let food: f32 = on.fare.eats.iter().map(|&(g, q)| ship.stores.draw(things, g, q) * g.ware().feeds).sum();
    let drunk = ship.stores.draw(things, Goods::Water, on.fare.drinks);
    ship.stores.draw(things, Goods::Water, on.fare.coppers);
    let rum = ship.stores.draw(things, Goods::Rum, on.fare.rum);
    if let Some(c) = ship.people[i].thing.and_then(|id| ship.craft.scene.life.get_mut(id)) {
        c.needs.hunger = (c.needs.hunger - food).max(0.0);
        c.needs.thirst = (c.needs.thirst - SLAKES * drunk).max(0.0);
        c.mind.asleep = false;
    }
    let p = &mut ship.people[i];
    p.ate = Some(Ate { meal: on.meal, at: now, share: on.share, grog: on.grog.or(p.ate.map(|a| a.grog)).unwrap_or(1.0) });
    // A full belly contents him. Short commons do not, and he is angry at them before he has had his grog.
    if on.share >= ENOUGH {
        p.appraise(Event::Fed, on.share);
    }
    p.appraise(Event::ShortCommons, minds(p, now));
    grog(p, rum, now);
}

/// Men on short commons do not get over it in a few minutes, as they would a blow: their anger is stirred
/// as fast as it fades, and stays at what [`minds`] makes of it until they have a proper meal (LIF-06).
fn grumble(ship: &mut Ship, now: f64) {
    let part = LOOK_ROUND / (Feeling::Anger.nature().fades)(&Character::ORDINARY);
    for i in 0..ship.people.len() {
        let much = minds(&ship.people[i], now);
        if much > 0.0 && ship.able(&ship.people[i]) {
            ship.people[i].appraise(Event::ShortCommons, much * part);
        }
    }
}

/// A man drinks his grog, with so much rum in it (pints): it pleases him the more, the worse he wanted it,
/// and takes the edge off his want (LIF-07).
fn grog(p: &mut Person, rum: f32, now: f64) {
    if rum <= 0.0 {
        return;
    }
    let wanted = wants_drink(p, now);
    p.appraise(Event::Grog, rum / TOT * (0.5 + wanted));
    p.tot = Some(Tot { at: now, rum, wants: (wanted - EASES * rum).max(0.0) });
}

/// The purser on what is running low, once at a week and once at three days (at the allowance they are on).
fn purser(ship: &mut Ship) {
    for (k, g) in VICTUALS.into_iter().enumerate() {
        let days = days(ship, g);
        let low = LOW.iter().filter(|&&d| days < d).count() as u8;
        if low > ship.mess.low[k] {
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

/// What the captain has ordered of the purser: another allowance, and the mainbrace spliced (LIF-08).
fn hear_the_captain(ship: &mut Ship, now: f64) {
    let short = ship.orders.short_allowance;
    if std::mem::replace(&mut ship.mess.short, short) != short {
        let said = if short { "The purser is told to serve two-thirds allowance. The word goes round the messes." } else { "The purser is told to serve the full allowance again." };
        say(ship, said.into(), false);
    }
    if std::mem::take(&mut ship.orders.mainbrace) {
        match no_splicing(ship, now) {
            Some(why) => say(ship, why.into(), false),
            None => splice(ship, now),
        }
    }
}

/// "Splice the mainbrace!" What rum there is for each man is reckoned, the tub is set by the mainmast,
/// and the messes are told off to come to it in turn, those of the watch on deck before the others.
fn splice(ship: &mut Ship, now: f64) {
    let rum = MAINBRACE.min(ship.stores.left(Goods::Rum) / mouths(ship).max(1) as f32);
    let deck = ship.starboard_on_deck();
    let mess = |p: &Person| (p.starboard_watch != deck, p.ties.mess);
    let mut messes: Vec<(bool, u16)> = ship.people.iter().map(mess).collect();
    messes.sort();
    messes.dedup();
    let turn = TURN.min(TURNS / messes.len() as f32);
    let calls = ship.people.iter().map(|p| Some(turn * messes.partition_point(|&m| m < mess(p)) as f32)).collect();
    let (at, scene) = (ship.layout.tub, &mut ship.craft.scene);
    let round = DIRS8.iter().map(|&(dx, dy)| at.offset(dx, dy, 0)).filter(|&p| scene.world.standable(p) && !scene.things.blocks_move(p)).collect();
    let tub = scene.things.spawn(ship.kinds.tub, at);
    ship.mess.splicing = Some(Splicing { since: now, rum, drunk: 0.0, calls, tub, round });
    ship.mess.spliced = Some(now);
    let each = if rum < MAINBRACE { format!("{} pints of rum", figure(rum)) } else { "Half a pint of rum".into() };
    let how = if ship.orders.quarters { "brought to them at their stations" } else { "at the tub by the mainmast, by messes" };
    say(ship, format!("\"Splice the mainbrace!\" A cheer runs forward along the deck. {each} a man, {how}."), false);
}

/// The mainbrace is being spliced: whoever's turn it is goes to the tub, drinks his tot there and goes back
/// to what he was about ([`look_round`]). He has it where he is, if he is not to leave his place or
/// could not walk so far, and so in the end does anybody who has still not had it.
fn serve_out(ship: &mut Ship, now: f64) {
    let Some((since, round)) = ship.mess.splicing.as_ref().filter(|_| !fighting(ship)).map(|s| (s.since, s.round.clone())) else { return };
    let mut waiting = false;
    for i in 0..ship.people.len() {
        let call = ship.mess.splicing.as_ref().and_then(|s| s.calls.get(i).copied().flatten());
        let p = &ship.people[i];
        waiting |= p.errand.as_ref().is_some_and(|e| e.on == Business::Grog);
        let Some(call) = call.filter(|_| ship.able(p)) else { continue };
        if now - since >= call as f64 {
            // (A man too tired to stand sleeps where he drops, whatever he is sent about.)
            let walks = free(p) && p.thing.and_then(|id| ship.craft.scene.life.get(id)).is_some_and(|c| c.caps.moving > 0.3 && c.needs.fatigue < 0.7);
            let at_table = ship.mess.at_table().is_some_and(|m| m.starboard == p.starboard_watch);
            if ship.orders.quarters || !walks || at_table || served_at_his_post(p.role) || now - since >= LAST_CALL {
                tot(ship, i, now);
                continue;
            }
            if p.errand.is_none() {
                let place = round.get(i % round.len().max(1)).copied().unwrap_or(ship.layout.tub);
                send(ship, i, Task::Stay { at: place }, Business::Grog);
            }
        }
        waiting = true;
    }
    if !waiting {
        if let Some(s) = ship.mess.splicing.take() {
            ship.craft.scene.things.despawn(s.tub);
            say(ship, format!("The mainbrace is spliced, and the tub is empty: {} pints of rum.", figure(s.drunk)), false);
            purser(ship);
        }
    }
}

/// A man has his tot, if he has not had it: the rum comes out of the puncheon, and the water in it out of a
/// butt and off his thirst.
fn tot(ship: &mut Ship, i: usize, now: f64) {
    let Some(s) = ship.mess.splicing.as_mut() else { return };
    if s.calls.get_mut(i).and_then(|c| c.take()).is_none() {
        return;
    }
    let things = &mut ship.craft.scene.things;
    let rum = ship.stores.draw(things, Goods::Rum, s.rum);
    let water = ship.stores.draw(things, Goods::Water, rum * WATERED);
    s.drunk += rum;
    slake(ship, i, water);
    grog(&mut ship.people[i], rum, now);
}

/// The scuttlebutt is filled from the hold each morning at breakfast time. And every few seconds: thirsty men
/// are sent to it; those who are off to it or to the grog tub have their drink there, and go back; and those
/// on short commons grumble.
fn look_round(ship: &mut Ship, now: f64, dt: f32) {
    let (day, hour) = (ship.craft.scene.clock.day(), ship.craft.scene.clock.hour());
    let morning = hour >= Meal::Breakfast.hour();
    let filled = *ship.mess.filled.get_or_insert(if morning { day } else { day - 1 });
    if morning && filled < day {
        ship.mess.filled = Some(day);
        let litres = AT_THE_BUTT * mouths(ship) as f32 * allowance(ship);
        ship.stores.fill_scuttlebutt(&mut ship.craft.scene.things, litres);
    }
    ship.mess.look -= dt;
    if ship.mess.look > 0.0 {
        return;
    }
    ship.mess.look = LOOK_ROUND;
    let butt = ship.layout.scuttlebutt;
    for i in 0..ship.people.len() {
        let p = &ship.people[i];
        let going = p.errand.as_ref().map(|e| e.on);
        let abed = going == Some(Business::Sleep);
        let Some(c) = p.thing.and_then(|id| ship.craft.scene.life.get(id)).filter(|c| c.alive && !c.out && (abed || !c.mind.asleep) && free(p)) else {
            if going.is_some() {
                ship.people[i].errand = None;
            }
            continue;
        };
        if let Some(on) = going {
            // (Who is off to the bell, his hammock or the braces is called back by those who sent him: `bells`, `Ship`, `about`.)
            if matches!(on, Business::Bell | Business::Sleep | Business::Braces) {
                continue;
            }
            // (A mess stands two deep about the tub.)
            let grog = on == Business::Grog;
            let (to, reach) = if grog { (ship.layout.tub, 2) } else { (butt, 1) };
            let there = ship.pos_of(p).is_some_and(|at| at.z == to.z && at.dist2d(to) <= reach);
            let Some(e) = ship.people[i].errand.as_mut() else { continue };
            e.left -= LOOK_ROUND;
            if there && grog && !e.served {
                (e.served, e.left) = (true, OVER_IT);
                tot(ship, i, now);
            } else if (there && !grog) || e.left <= 0.0 {
                go_back(ship, i);
                // (His tot is brought to a man who could not get to the tub.)
                if grog {
                    tot(ship, i, now);
                } else if there {
                    drink(ship, i);
                }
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
        send(ship, i, Task::Work { at: butt, radius: 1 }, Business::Water);
    }
    serve_out(ship, now);
    grumble(ship, now);
}

/// Send a man off, to the scuttlebutt, the grog tub, the bell or his hammock, from whatever he is about.
pub(crate) fn send(ship: &mut Ship, i: usize, to: Task, on: Business) {
    let Some(c) = ship.people[i].thing.and_then(|id| ship.craft.scene.life.get(id)) else { return };
    let back_to = c.mind.routine.clone();
    ship.people[i].errand = Some(Errand { on, back_to, left: PATIENCE, served: false });
    set_about(ship, i, Routine::new().with(0.0, 24.0, to));
}

/// He goes back to what he was about when he was sent off, if he is off.
pub(crate) fn go_back(ship: &mut Ship, i: usize) {
    if let Some(e) = ship.people[i].errand.take() {
        set_about(ship, i, e.back_to);
    }
}

/// He dips himself a cup.
fn drink(ship: &mut Ship, i: usize) {
    let got = ship.stores.dip(&mut ship.craft.scene.things, CUP);
    slake(ship, i, got);
}

/// So many litres of water take their part off his thirst.
fn slake(ship: &mut Ship, i: usize, litres: f32) {
    if let Some(c) = ship.people[i].thing.and_then(|id| ship.craft.scene.life.get_mut(id)) {
        c.needs.thirst = (c.needs.thirst - SLAKES * litres).max(0.0);
    }
}

/// Send a man about something, at once, awake.
pub(crate) fn set_about(ship: &mut Ship, i: usize, routine: Routine) {
    if let Some(c) = ship.people[i].thing.and_then(|id| ship.craft.scene.life.get_mut(id)) {
        c.mind.asleep = false;
        c.mind.routine = routine;
        c.mind.next_plan = 0;
        c.mind.next_think = 0;
        c.mind.path.clear();
        c.mind.goal = Goal::Idle(0);
    }
}

/// Her people as they are at this hour of an ordinary day: as hungry and as thirsty as the time since
/// they last ate has made them, and wanting a drink by the time since their last grog.
pub fn come_aboard(ship: &mut Ship) {
    let (now, hour) = (ship.craft.scene.clock.seconds(), ship.craft.scene.clock.hour());
    let last = now - since(&WITH_GROG, hour) * 3600.0;
    for p in &mut ship.people {
        p.tot = Some(Tot { at: last, rum: 0.0, wants: 0.0 });
    }
    let days = (since_a_meal(hour) / 24.0) as f32;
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

/// How far the splicing of the mainbrace has got, or when it last was: "The mainbrace is being spliced: 31
/// of 75 have had their tot."
pub fn mainbrace(ship: &Ship) -> Option<String> {
    if let Some(s) = &ship.mess.splicing {
        let there = || ship.people.iter().enumerate().filter(|(_, p)| ship.able(p)).filter_map(|(i, _)| s.calls.get(i));
        return Some(format!("The mainbrace is being spliced: {} of {} have had their tot.", there().filter(|c| c.is_none()).count(), there().count()));
    }
    ship.mess.spliced.map(|at| format!("The mainbrace was spliced at {}.", clock(at)))
}

/// How the messes stand, for the SHIP panel: the meal that is on, or the next and what it will be.
pub fn report(ship: &Ship) -> String {
    if let Some(m) = &ship.mess.on {
        if m.waits {
            return format!("{} waits: {}.", capitalised(m.meal.name()), kept_from_it(ship).unwrap_or("they go back to it now"));
        }
        let part = if m.share < ENOUGH { format!(", {:.0}% of the allowance", m.share * 100.0) } else { String::new() };
        return format!("At {} until {}: the {} watch. {}{part}.", m.meal.name(), clock(m.up), watch_name(m.starboard), capitalised(&m.fare.words()));
    }
    let now = ship.craft.scene.clock.seconds();
    let (meal, due) = ship.mess.next.unwrap_or_else(|| next_from(now));
    let what = fare(meal, (due / DAY) as u64 + 1).part(allowance(ship)).shared(&ship.stores, mouths(ship)).words();
    let short = if ship.orders.short_allowance { ", two thirds of the allowance" } else { "" };
    let waits = kept_from_it(ship).filter(|_| now > due).map_or(String::new(), |why| format!(", but it waits: {why}"));
    format!("{} at {}: {what}{short}{waits}.", capitalised(meal.name()), clock(due))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stores::WARES;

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
        for w in WARES.iter().filter(|w| w.a_week > 0.0) {
            let mut had = if w.goods == Goods::Water { 7.0 * AT_THE_BUTT } else { 0.0 };
            for day in 1..=7 {
                for m in MEALS {
                    let f = fare(m, day);
                    had += f.eats.iter().filter(|e| e.0 == w.goods).map(|e| e.1).sum::<f32>();
                    had += match w.goods {
                        Goods::Water => f.drinks + f.coppers,
                        Goods::Rum => f.rum,
                        _ => 0.0,
                    };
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
        assert_eq!(fare(Meal::Dinner, 3).words(), "salt pork, pease, biscuit and grog");
        assert_eq!(fare(Meal::Breakfast, 3).words(), "burgoo and biscuit", "no grog with breakfast");
        // His grog is what he drinks with his meal: three and a half parts of water to one of rum.
        for m in WITH_GROG {
            assert_eq!(fare(m, 1).drinks, fare(m, 1).rum * WATERED);
        }
    }

    #[test]
    fn short_allowance_is_two_thirds_of_everything_and_the_stores_last_half_as_long_again() {
        let (full, short) = (fare(Meal::Dinner, 1), fare(Meal::Dinner, 1).part(SHORT_ALLOWANCE));
        assert_eq!((short.eats.len(), short.words()), (full.eats.len(), full.words()));
        for (a, b) in [(short.feeds(), full.feeds()), (short.drinks, full.drinks), (short.coppers, full.coppers), (short.rum, full.rum)] {
            assert!(b > 0.0 && (1.5 * a - b).abs() < 1e-5, "{a} of {b}");
        }
        assert_eq!(full.part(1.0), full);
    }

    #[test]
    fn a_man_wants_a_drink_the_more_the_longer_he_goes_without_and_the_more_he_craves_it() {
        let mut p = crew::company(&tachyon::lang::Culture::new(5), 8, 0, &[], &mut Rng::new(3)).pop().unwrap();
        let hours = |h: f64| h * 3600.0;
        assert_eq!(wants_drink(&p, hours(12.0)), 0.0, "nothing is known of it yet");
        // From supper at five to dinner at noon, and so to supper again.
        p.cravings.drink = 0.35;
        p.tot = Some(Tot { at: hours(-7.0), rum: 0.0, wants: 0.0 });
        let noon = wants_drink(&p, hours(12.0));
        assert!((noon - 0.35 * 0.12 * 19.0).abs() < 1e-4 && wants_drink(&p, hours(3.0)) < noon);
        grog(&mut p, TOT, hours(12.0));
        assert!((wants_drink(&p, hours(12.0)) - (noon - 0.7)).abs() < 1e-4, "the edge is taken off it");
        assert_eq!(p.tot.map(|t| (t.at, t.rum)), Some((hours(12.0), TOT)));
        let five = wants_drink(&p, hours(17.0));
        assert!(five > 0.2 && five < 0.4, "a little by supper: {five:.2}");
        // One who cannot do without it wants it as much as he can by the middle of the night, and a full tot
        // does not altogether content him.
        p.cravings.drink = 0.8;
        p.tot = Some(Tot { at: hours(-7.0), rum: 0.0, wants: 0.0 });
        assert_eq!(wants_drink(&p, hours(12.0)), 1.0);
        grog(&mut p, TOT, hours(12.0));
        assert!((wants_drink(&p, hours(12.0)) - 0.3).abs() < 1e-4);
        // No rum is no grog.
        let was = p.clone();
        grog(&mut p, 0.0, hours(13.0));
        assert_eq!((p.tot, p.mood), (was.tot, was.mood));
    }

    #[test]
    fn short_commons_says_what_is_wanting() {
        let full = fare(Meal::Dinner, 1);
        let mut had = full.clone();
        assert_eq!(short_commons(&full, 1.0, &had, 1.0), None);
        had.eats[0].1 = 0.0;
        had.eats[1].1 *= 0.4;
        let said = short_commons(&full, 1.0, &had, had.feeds() / full.feeds()).unwrap();
        assert_eq!(said, "Short commons: no salt beef and 40% of the biscuit. Each man has 10% of his allowance of food.");
        let dry = Fare { rum: 0.0, ..full.clone() };
        assert_eq!(short_commons(&full, 1.0, &dry, 1.0).as_deref(), Some("Short commons: no grog."));
        // On short allowance nothing is wanting of what was to be served, until there is less than that.
        let mut short = full.part(SHORT_ALLOWANCE);
        assert_eq!(short_commons(&full, SHORT_ALLOWANCE, &short, SHORT_ALLOWANCE), None);
        short.rum = 0.5 * full.rum;
        assert_eq!(short_commons(&full, SHORT_ALLOWANCE, &short, SHORT_ALLOWANCE).as_deref(), Some("Short commons: 50% of the grog. Each man has 67% of his allowance of food."));
    }
}
