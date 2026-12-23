//! Grog with dinner and supper out of the puncheon (LIF-07), short allowance and the mainbrace spliced
//! (LIF-08), and what the people make of them (PSY-05, LIF-06). (Meals and the hold: `tests/mess.rs`.)

use broadside::crew::{starboard_has_the_deck, Person, Role};
use broadside::data;
use broadside::demo::{setup, Demo};
use broadside::game::{Game, Scenario, SECS};
use broadside::mess::{self, Business, Meal, AGAIN, MAINBRACE, SHORT_ALLOWANCE, TOT, WATERED};
use broadside::mood::Feeling;
use broadside::screen::{self, Panel, Ui};
use broadside::ship::Ship;
use broadside::stores::{Goods, VICTUALS};
use tachyon::lang::Culture;
use tachyon::life::mind::Task;
use tachyon::life::needs::Needs;
use tachyon::prelude::*;
use tachyon::sea::{Sea, SeaSettings};

/// A ship by herself in a flat calm from an hour of the day, stepped without the sea.
struct Alone {
    s: Ship,
    sea: Sea,
    secs: f64,
}

impl Alone {
    fn new(class: &str, hour: f64, secs: f64) -> Alone {
        let mut s = Ship::new(0, &data::load(class).unwrap(), &Culture::new(5), 0, 0.0, 0.0, 0.0, 9, 220, true);
        s.craft.scene.clock = Clock::new(secs, hour);
        mess::come_aboard(&mut s);
        Alone { s, sea: Sea::new(8, 8, SeaSettings { res: 16.0, ..Default::default() }, |_, _| 60.0), secs }
    }

    fn run(&mut self, minutes: f64) {
        for _ in 0..(minutes * 60.0 / self.secs).round() as usize {
            self.s.step(self.secs as f32, &self.sea, (0.0, -2.0), None);
            self.s.craft.scene.tick();
        }
    }

    /// Run on until it is this hour of the day (24 and more: of the days after).
    fn until(&mut self, hour: f64) {
        let left = hour * 3600.0 - self.now();
        self.run(left / 60.0);
    }

    fn now(&self) -> f64 {
        self.s.craft.scene.clock.seconds()
    }

    fn men(&self) -> f32 {
        self.s.people.len() as f32
    }

    fn left(&self, g: Goods) -> f32 {
        self.s.stores.left(g)
    }

    /// Leave no more than this of something in the hold.
    fn leave(&mut self, g: Goods, much: f32) {
        let n = self.left(g) - much;
        self.s.stores.draw(&mut self.s.craft.scene.things, g, n);
    }

    fn said(&self, what: &str) -> usize {
        self.s.notes.iter().filter(|n| n.text.contains(what)).count()
    }

    fn needs(&self, p: &Person) -> Needs {
        self.s.craft.scene.life.get(p.thing.unwrap()).unwrap().needs.clone()
    }

    /// How many of her people are where the quarter bill has them.
    fn at_quarters(&self) -> usize {
        let there = |p: &&Person| matches!((self.s.pos_of(p), self.s.station_of(p, true)), (Some(at), Some(post)) if at.z == post.z && at.dist2d(post) <= 1);
        self.s.people.iter().filter(there).count()
    }
}

fn mean<'a>(men: impl Iterator<Item = &'a Person>, of: impl Fn(&Person) -> f32) -> f32 {
    let (sum, n) = men.fold((0.0, 0), |(s, n), p| (s + of(p), n + 1));
    assert!(n > 0, "nobody to take the mean of");
    sum / n as f32
}

fn content(p: &Person) -> f32 {
    p.mood.strength(Feeling::Contentment)
}

fn anger(p: &Person) -> f32 {
    p.mood.strength(Feeling::Anger)
}

#[test]
fn grog_goes_out_with_dinner_and_supper_from_the_puncheon_and_none_with_breakfast() {
    let mut a = Alone::new("brig_14", 7.98, 1.0);
    let (rum, men) = (a.left(Goods::Rum), a.men());
    let gone = |a: &Alone| rum - a.left(Goods::Rum);
    a.until(8.8);
    assert_eq!((a.s.mess.served, gone(&a)), (1, 0.0));
    a.until(13.1);
    assert!((gone(&a) - TOT * men).abs() < 0.01, "a quarter of a pint a man: {:.2}", gone(&a));
    // It came out of one puncheon, which stands broached, and no other was touched.
    let (full, broached, empty) = a.s.stores.count(Goods::Rum);
    assert!(broached == 1 && empty == 0 && full + 1 == a.s.stores.casks.iter().filter(|c| c.goods == Goods::Rum).count());
    // Every man had his with his dinner, and it has taken most of his want of it off him.
    for p in &a.s.people {
        let (ate, tot) = (p.ate.unwrap(), p.tot.unwrap());
        assert!(ate.meal == Meal::Dinner && tot.at == ate.at && tot.rum == TOT, "{}: {tot:?}", p.name());
        assert!(mess::wants_drink(p, a.now()) < 0.45);
    }
    a.until(17.8);
    assert!((gone(&a) - 2.0 * TOT * men).abs() < 0.01, "and as much again with supper: {:.2}", gone(&a));
    assert_eq!(a.said("Hands to supper: biscuit, cheese, butter and grog."), 1);
}

#[test]
fn the_worse_a_man_wanted_his_grog_the_better_it_pleases_him() {
    let mut a = Alone::new("brig_14", 11.98, 1.0);
    // Alike in all but this: every other man craves drink, and the rest care little for it.
    for (i, p) in a.s.people.iter_mut().enumerate() {
        (p.traits.optimism, p.traits.temper, p.cravings.drink) = (0.5, 0.5, if i % 2 == 0 { 0.7 } else { 0.1 });
    }
    a.until(13.05);
    // As each of them put down his cup.
    let now = a.now();
    let then = |p: &Person| content(p) * (((now - p.ate.unwrap().at) as f32) / 1200.0).exp();
    let of = |k: usize| mean(a.s.people.iter().skip(k).step_by(2), then);
    let (craves, not) = (of(0), of(1));
    // 1 - (1 - 0.22)(1 - 0.38 x 1.5), and the same with 0.38 x 0.73.
    assert!((craves - 0.665).abs() < 0.01 && (not - 0.436).abs() < 0.015, "{craves:.3} and {not:.3}");
    let wants = |k: usize| mean(a.s.people.iter().skip(k).step_by(2), |p| mess::wants_drink(p, now));
    assert!(wants(0) > 0.3 && wants(1) < 0.02, "and he is the first to want another: {:.2}, {:.2}", wants(0), wants(1));
}

#[test]
fn on_short_allowance_the_stores_last_half_as_long_again_and_the_people_mind_it() {
    let mut a = Alone::new("brig_14", 11.9, 1.0);
    let days = |a: &Alone| VICTUALS.map(|g| mess::days(&a.s, g));
    let before = days(&a);
    assert_eq!(mess::order_allowance(&mut a.s), "Two-thirds allowance from the next meal: food and water for 90 days, and the people will mind it.");
    for (was, now) in before.into_iter().zip(days(&a)) {
        assert!((now - 1.5 * was).abs() < 0.01, "{was:.1} days, and now {now:.1}");
    }
    let left = VICTUALS.map(|g| a.left(g));
    a.until(13.05);
    assert_eq!((a.said("The purser is told to serve two-thirds allowance."), a.said("Hands to dinner, on two-thirds allowance: salt beef, biscuit and grog.")), (1, 1));
    assert_eq!(a.said("Short commons"), 0, "nothing is wanting of what was to be served");
    // Two thirds of the beef, of the biscuit, of the water and of the rum are gone, and nothing else.
    for (g, was) in VICTUALS.into_iter().zip(left) {
        let full = match g {
            Goods::Beef => 2.0,
            Goods::Biscuit => 1.0 / 3.0,
            Goods::Water => 1.75,
            Goods::Rum => TOT,
            _ => 0.0,
        };
        let each = (was - a.left(g)) / a.men();
        assert!((each - SHORT_ALLOWANCE * full).abs() < 0.01, "{g:?}: {each:.3} a man");
    }
    // Nobody's belly is full, and they are angry at it, the hot-tempered for all to see, and are so still an
    // hour later; his grog pleases a man all the same.
    let vexed = |a: &Alone| a.s.people.iter().filter(|p| anger(p) > 0.05).count();
    assert!(a.s.people.iter().all(|p| (p.ate.unwrap().share - SHORT_ALLOWANCE).abs() < 0.01 && p.tot.unwrap().rum > 0.16 && content(p) > 0.0));
    assert_eq!(vexed(&a), a.s.people.len());
    a.until(14.0);
    assert_eq!(vexed(&a), a.s.people.len());
    let (hot, mild) = (mean(a.s.people.iter().filter(|p| p.traits.temper > 0.65), anger), mean(a.s.people.iter().filter(|p| p.traits.temper < 0.35), anger));
    assert!(hot > 0.23 && hot > mild + 0.05, "hot-tempered men {hot:.2}, mild ones {mild:.2}");
    // On the full allowance again: it holds from the next meal, and with that they have got over it.
    // (Of beef there was a dinner for every man, which is more than two days' allowance of it.)
    assert_eq!(mess::order_allowance(&mut a.s), "The full allowance again from the next meal: food and water for 57 days.");
    a.until(16.9);
    assert_eq!(vexed(&a), a.s.people.len());
    a.until(18.2);
    assert_eq!((vexed(&a), a.said("The purser is told to serve the full allowance again."), a.said("Hands to supper: ")), (0, 1, 1));
}

#[test]
fn an_order_given_at_dinner_holds_from_the_next_meal_so_that_both_watches_have_the_same() {
    let mut a = Alone::new("brig_14", 11.98, 1.0);
    a.until(12.2);
    mess::order_allowance(&mut a.s);
    a.until(13.05);
    assert!(a.s.mess.served == 1 && a.s.people.iter().all(|p| p.ate.unwrap().share > 0.99 && anger(p) == 0.0));
    // The scuttlebutt has two thirds of the water in it too, from the next morning.
    a.until(24.0 + 7.99);
    let butt = |a: &Alone| a.s.stores.scuttlebutt.as_ref().unwrap().left;
    let men = a.men();
    assert!(butt(&a) < 0.45 * men, "drunk down in the night: {:.1}", butt(&a));
    let mut most = 0.0f32;
    for _ in 0..60 {
        a.run(a.secs / 60.0);
        most = most.max(butt(&a));
    }
    assert!((most - SHORT_ALLOWANCE * 0.75 * men).abs() < 0.6, "filled to {most:.1} l for {men} men");
}

#[test]
fn on_two_thirds_allowance_they_are_hungry_and_do_not_starve() {
    let mut a = Alone::new("cutter_8", 10.0, 1.0);
    a.s.orders.short_allowance = true;
    let rum = a.left(Goods::Rum);
    let (mut worst, mut thirst) = (0.0f32, 0.0f32);
    for _ in 0..3 * 48 {
        a.run(30.0);
        // (Not the captain, who is you, and never sleeps.)
        for p in a.s.people.iter().filter(|p| p.role != Role::Captain) {
            let n = a.needs(p);
            (worst, thirst) = (worst.max(n.hunger), thirst.max(n.thirst));
        }
    }
    assert_eq!((a.s.mess.served, a.s.mess.missed), (9, 0));
    assert!(worst > 0.62 && worst < 0.85, "three days of it, and the hungriest was at {worst:.2}");
    assert!(thirst < 0.8, "and the thirstiest at {thirst:.2}");
    assert!((rum - a.left(Goods::Rum) - 3.0 * SHORT_ALLOWANCE * 2.0 * TOT * a.men()).abs() < 0.1);
    assert!(a.s.people.iter().all(|p| a.s.alive(p)));
}

#[test]
fn the_mainbrace_is_spliced_at_the_tub_by_messes_and_every_man_goes_back_to_his_place() {
    let mut a = Alone::new("sloop_18", 14.0, 0.5);
    a.run(4.0);
    let up = starboard_has_the_deck(14.0 * 3600.0);
    let places: Vec<Pos> = a.s.people.iter().map(|p| a.s.pos_of(p).unwrap()).collect();
    let (rum, water, men) = (a.left(Goods::Rum), a.left(Goods::Water), a.men());
    let spirits = mean(a.s.people.iter(), |p| p.mood.spirits());
    assert!(mess::order_mainbrace(&mut a.s).starts_with("Splice the mainbrace"));
    a.run(0.8);
    // The tub stands by the mainmast, and the men of the watch on deck come to it a mess at a time.
    let tub = a.s.mess.splicing.as_ref().expect("it is being done").tub;
    let at = a.s.craft.scene.things.get(tub).unwrap().pos();
    assert!(at == a.s.layout.tub && at != a.s.layout.scuttlebutt && at.dist2d(a.s.layout.masts[1]) <= 4 && a.s.craft.scene.world.standable(at));
    assert_eq!(a.said("\"Splice the mainbrace!\" A cheer runs forward along the deck. Half a pint of rum a man, at the tub by the mainmast, by messes."), 1);
    let (mut most, mut gathered) = (0, 0);
    let mut below = Vec::new();
    for _ in 0..40 {
        a.run(0.1);
        let off: Vec<&Person> = a.s.people.iter().filter(|p| p.errand.as_ref().is_some_and(|e| e.on == Business::Grog)).collect();
        most = most.max(off.len());
        gathered = gathered.max(off.iter().filter(|p| a.s.pos_of(p).is_some_and(|q| q.z == at.z && q.dist2d(at) <= 2)).count());
        below.push(off.iter().any(|p| p.starboard_watch != up));
    }
    assert!(most < 20 && gathered >= 6, "{most} of them off to it at once, and {gathered} of them round it");
    assert!(!below[0] && below.contains(&true), "the watch on deck first, and then the others are called up");
    a.run(4.0);
    // It is over: half a pint a man is gone, with the water in it; everybody has had it and nobody twice.
    assert!(a.s.mess.splicing.is_none() && a.s.craft.scene.things.get(tub).is_none());
    assert!((rum - a.left(Goods::Rum) - MAINBRACE * men).abs() < 0.05, "{:.1} pints", rum - a.left(Goods::Rum));
    assert!((water - a.left(Goods::Water) - MAINBRACE * WATERED * men).abs() < 0.5);
    assert_eq!(a.said("The mainbrace is spliced, and the tub is empty: 61 pints of rum."), 1);
    assert!(a.s.people.iter().all(|p| p.tot.is_some_and(|t| t.rum == MAINBRACE) && content(p) > 0.15 && p.errand.is_none()));
    let now = mean(a.s.people.iter(), |p| p.mood.spirits());
    assert!(now > spirits + 0.1, "their spirits were {spirits:.2} and are {now:.2}");
    // The watch on deck is at its work again, and the watch below in its hammocks.
    a.run(3.0);
    let back = a.s.people.iter().zip(&places).filter(|(p, was)| a.s.pos_of(p).is_some_and(|at| at.z == was.z && at.dist2d(**was) <= 3)).count();
    assert!(back * 100 >= places.len() * 95, "{back} of {} are back where they were", places.len());
    let asleep = |p: &&Person| matches!(a.s.craft.scene.life.get(p.thing.unwrap()).unwrap().mind.routine.now(14.0), Some(Task::Sleep { .. }));
    assert_eq!(a.s.people.iter().filter(asleep).count(), a.s.people.iter().filter(|p| p.starboard_watch != up && !matches!(p.role, Role::Captain | Role::Lieutenant | Role::Midshipman | Role::Helmsman)).count());
}

#[test]
fn it_is_not_spliced_twice_in_an_hour_nor_from_a_dry_hold_nor_with_an_enemy_aboard() {
    let mut a = Alone::new("cutter_8", 14.0, 1.0);
    mess::order_mainbrace(&mut a.s);
    a.run(6.0);
    let rum = a.left(Goods::Rum);
    assert_eq!(mess::order_mainbrace(&mut a.s), "Once is enough: any more within the hour, and you will have a drunken ship.");
    assert!(!a.s.orders.mainbrace);
    // Nor for the captain who gives the order over the purser's head.
    a.s.orders.mainbrace = true;
    a.run(1.0);
    assert!(a.s.mess.splicing.is_none() && !a.s.orders.mainbrace && a.left(Goods::Rum) == rum);
    a.run(AGAIN / 60.0 - 6.0);
    // With an enemy on her deck they have something else to do.
    let id = a.s.people[20].thing.unwrap();
    a.s.craft.scene.life.get_mut(id).unwrap().mind.faction = 1;
    assert_eq!(mess::order_mainbrace(&mut a.s), "There is boarding to be done: the mainbrace must wait.");
    a.s.craft.scene.life.get_mut(id).unwrap().mind.faction = 0;
    // With rum for half of it, every man has the half.
    let men = a.men();
    a.leave(Goods::Rum, 0.25 * men);
    assert!(mess::order_mainbrace(&mut a.s).starts_with("Splice the mainbrace"));
    a.run(6.0);
    assert!(a.left(Goods::Rum) < 0.01 && a.s.people.iter().all(|p| p.tot.is_some_and(|t| (t.rum - 0.25).abs() < 0.001)));
    assert_eq!((a.said("0.2 pints of rum a man") + a.said("0.3 pints of rum a man"), a.said("The purser reports that the rum is all gone.")), (1, 1));
    a.run(AGAIN / 60.0);
    assert_eq!(mess::order_mainbrace(&mut a.s), "There is not rum enough left in the hold to serve out.");
}

#[test]
fn how_long_the_stores_last_goes_by_the_first_thing_to_run_out_of_what_there_still_is() {
    let mut a = Alone::new("cutter_8", 14.0, 1.0);
    let of = |g: Goods, days: f32| days * g.ware().a_day() * 34.0;
    a.leave(Goods::Pork, of(Goods::Pork, 12.5));
    assert_eq!(mess::lasts(&a.s), 12.0, "thirty days of the rest");
    // What is all gone is no longer reckoned with; the rum is not food; and without water nothing lasts.
    a.leave(Goods::Pork, 0.0);
    a.leave(Goods::Rum, 0.0);
    assert_eq!((mess::lasts(&a.s), mess::days(&a.s, Goods::Rum)), (30.0, 0.0));
    a.s.orders.short_allowance = true;
    assert_eq!(mess::lasts(&a.s), 45.0);
    a.leave(Goods::Water, of(Goods::Water, 2.0));
    assert_eq!(mess::lasts(&a.s), 3.0);
    for g in VICTUALS.into_iter().filter(|&g| g != Goods::Water) {
        a.leave(g, 0.0);
    }
    assert_eq!(mess::lasts(&a.s), 0.0, "there is water, and nothing to eat");
}

#[test]
fn at_quarters_and_at_table_it_is_brought_to_them() {
    // At quarters nobody leaves his gun for it.
    let mut a = Alone::new("brig_14", 14.0, 0.5);
    a.s.orders.quarters = true;
    a.run(4.0);
    let there = a.at_quarters();
    assert!(there >= 73);
    mess::order_mainbrace(&mut a.s);
    for _ in 0..12 {
        a.run(0.5);
        assert!(a.at_quarters() >= there - 1 && a.s.people.iter().all(|p| p.errand.is_none()));
    }
    assert!(a.said("brought to them at their stations") == 1 && a.s.mess.splicing.is_none());
    assert!(a.s.people.iter().all(|p| p.tot.is_some_and(|t| t.rum == MAINBRACE)));
    // The drum in the middle of it: they leave the tub for their guns, and those who had not had theirs have it there.
    let mut a = Alone::new("brig_14", 14.0, 0.5);
    a.run(1.0);
    mess::order_mainbrace(&mut a.s);
    a.run(1.5);
    let had = |a: &Alone| a.s.people.iter().filter(|p| p.tot.is_some_and(|t| t.rum == MAINBRACE)).count();
    let first = had(&a);
    assert!(first > 10 && first < 60, "{first} have had it");
    a.s.orders.quarters = true;
    a.run(4.0);
    assert_eq!((had(&a), a.s.mess.splicing.is_none(), a.at_quarters() >= 73), (75, true, true));
    // At noon the watch at table keeps its places, and the watch on deck comes to the tub.
    let mut a = Alone::new("brig_14", 11.99, 0.5);
    a.run(12.0);
    mess::order_mainbrace(&mut a.s);
    let on = a.s.mess.at_table().expect("at dinner").clone();
    for _ in 0..8 {
        a.run(0.5);
        let away = a.s.people.iter().zip(&on.seats).filter(|(p, seat)| seat.is_some_and(|s| a.s.pos_of(p).map_or(true, |at| at.z != s.z || at.dist2d(s) > 1))).count();
        assert!(away <= 1, "{away} have left the table");
    }
    a.until(13.1);
    // And everybody had his dinner, and his grog with it, as well.
    assert!(a.s.people.iter().all(|p| p.ate.is_some_and(|m| m.share > 0.99)) && a.s.mess.served == 1);
    assert!(a.s.mess.splicing.is_none());
}

#[test]
fn a_dinner_without_grog_is_short_commons_and_the_hard_drinkers_mind_it_most() {
    let mut a = Alone::new("brig_14", 11.98, 1.0);
    a.leave(Goods::Rum, 0.0);
    for (i, p) in a.s.people.iter_mut().enumerate() {
        (p.traits.temper, p.cravings.drink) = (0.5, if i % 2 == 0 { 0.6 } else { 0.1 });
    }
    a.until(13.05);
    assert_eq!((a.said("Short commons: no grog."), a.said("Hands to dinner: salt beef and biscuit.")), (1, 1));
    let of = |k: usize| mean(a.s.people.iter().skip(k).step_by(2), anger);
    assert!(of(0) > 0.25 && of(1) > 0.0 && of(0) > 2.5 * of(1), "{:.2} and {:.2}", of(0), of(1));
    // The food was all there, and contented them.
    assert!(a.s.people.iter().all(|p| p.ate.unwrap().share > 0.99 && content(p) > 0.0));
    // Two thirds of a tot is a third of it wanting. A drink takes his mind off it for a while.
    let mut b = Alone::new("brig_14", 11.98, 1.0);
    let men = b.men();
    b.leave(Goods::Rum, (TOT * SHORT_ALLOWANCE + MAINBRACE) * men);
    b.s.orders.short_allowance = true;
    b.until(13.05);
    let before = mean(b.s.people.iter(), |p| mess::minds(p, b.now()));
    mess::order_mainbrace(&mut b.s);
    b.run(5.0);
    let after = mean(b.s.people.iter(), |p| mess::minds(p, b.now()));
    assert!(after < before && after > 1.9, "he minds his empty belly still: {before:.2}, then {after:.2}");
}

#[test]
fn a_meal_lost_at_quarters_angers_those_who_went_without() {
    let mut a = Alone::new("brig_14", 11.98, 0.5);
    a.s.orders.quarters = true;
    a.run(2.0);
    assert!(a.s.people.iter().all(|p| anger(p) == 0.0), "it waits, and nobody has lost it yet");
    a.s.craft.scene.clock.skip(5.0 * 3600.0);
    a.run(0.2);
    assert_eq!(a.said("The people have gone without their dinner."), 1);
    assert!(a.s.people.iter().all(|p| anger(p) > 0.2));
}

#[test]
fn other_ships_have_their_grog_too_and_obey_the_same_orders_and_you_hear_nothing_of_it() {
    // Your brig and an enemy's, too far off each other to be at quarters.
    let mut g = Game::new_at(Scenario::Action, 1805, 11.0 + 58.0 / 60.0);
    g.ships[1].craft.x = g.ships[0].craft.x + 7400.0;
    g.ships[1].craft.y = g.ships[0].craft.y + 1500.0;
    g.ships[0].orders.sail = 0.0;
    g.ships[1].orders.short_allowance = true;
    g.ships[1].orders.mainbrace = true;
    let rum: Vec<f32> = g.ships.iter().map(|s| s.stores.left(Goods::Rum)).collect();
    for _ in 0..(12.0 * 60.0 / SECS) as usize {
        g.tick();
    }
    let gone: Vec<f32> = g.ships.iter().zip(&rum).map(|(s, was)| was - s.stores.left(Goods::Rum)).collect();
    let fed = |s: &Ship| s.people.iter().filter(|p| p.ate.is_some()).count() as f32;
    assert!(fed(&g.ships[0]) > 5.0 && (gone[0] - TOT * fed(&g.ships[0])).abs() < 0.05, "yours: {:.2}", gone[0]);
    let her = &g.ships[1];
    let men = her.people.len() as f32;
    assert!(her.mess.splicing.is_none() && (gone[1] - MAINBRACE * men - SHORT_ALLOWANCE * TOT * fed(her)).abs() < 0.05, "hers: {:.2}", gone[1]);
    assert!(her.mess.at_table().is_some_and(|m| (m.share - SHORT_ALLOWANCE).abs() < 0.01));
    assert!(!g.log.lines.iter().any(|(l, _)| l.contains("mainbrace") || l.contains("allowance")));
}

fn drawn(g: &Game, panel: Panel, man: usize) -> String {
    let mut ui = Ui::new(g);
    ui.panel = panel;
    ui.crew.list.selected = man;
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, g, &mut ui);
    tachyon::display::Display::default().apply(&mut f);
    f.to_text()
}

#[test]
fn the_strip_the_panels_and_his_sheet_tell_of_it() {
    let (mut g, _ui) = setup(Demo::Dinner, 1805);
    let run = |g: &mut Game, minutes: f64| {
        for _ in 0..(minutes * 60.0 / SECS) as usize {
            g.tick();
        }
    };
    assert_eq!(screen::people_line(&g.ships[0]), "stood down");
    assert!(!drawn(&g, Panel::Orders, 0).contains("llowance") && !drawn(&g, Panel::Ship, 0).contains("mainbrace"));
    // `r` and `G`, a minute before noon.
    mess::order_allowance(&mut g.ships[0]);
    mess::order_mainbrace(&mut g.ships[0]);
    run(&mut g, 1.0);
    assert_eq!(screen::people_line(&g.ships[0]), "splicing the mainbrace, short allowance");
    let orders = drawn(&g, Panel::Orders, 0);
    assert!(orders.contains("Allowance: two thirds of everything; food and water for 89 days"), "{orders}");
    assert!(orders.contains("The mainbrace is being spliced: ") && orders.contains(" of 75 have had their tot."), "{orders}");
    run(&mut g, 14.0);
    assert_eq!(screen::people_line(&g.ships[0]), "at dinner, short allowance");
    let ship = drawn(&g, Panel::Ship, 0);
    assert!(ship.contains("In the hold, and for how many days at two-thirds allowance") && ship.contains("The mainbrace was spliced at 11:58."), "{ship}");
    assert!(ship.contains("Salt beef, biscuit and grog, 67% of the"), "{ship}");
    // A man who has dined on it: he is angry, and why, and until when; and what he has had.
    let s = &g.ships[0];
    let i = s.people.iter().position(|p| p.role == Role::Gunner && p.ate.is_some() && p.name().is_ascii()).unwrap();
    let sheet = drawn(&g, Panel::Crew, i);
    assert!(sheet.contains("short commons, until it is made good") && sheet.contains("his grog, gone in"), "{sheet}");
    let (line, want) = screen::needs_line(s, &s.people[i]).unwrap();
    assert!(line.contains(", wants a drink ") && line.contains("; had 67% of his dinner and his grog at 12:") && !want, "{line}");
    // One of the other watch has had only his tot at the tub.
    let j = s.people.iter().position(|p| p.ate.is_none()).unwrap();
    let (line, _) = screen::needs_line(s, &s.people[j]).unwrap();
    assert!(line.contains("; had a tot of grog at 1") && !line.contains("dinner"), "{line}");
    // At quarters.
    g.ships[0].orders.quarters = true;
    assert_eq!(screen::people_line(&g.ships[0]), "AT QUARTERS, short allowance");
}
