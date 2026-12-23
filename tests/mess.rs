//! Meals at fixed hours out of the casks in the hold, and water between them (LIF-05, LIF-09, SHP-11).

use broadside::crew::{starboard_has_the_deck, Role};
use broadside::data;
use broadside::demo::{setup, Demo};
use broadside::game::{Game, Scenario, SECS};
use broadside::hull;
use broadside::mess::{self, Meal};
use broadside::screen;
use broadside::ship::{Fire, Ship};
use broadside::stores::{self, Goods, ROUNDS_A_GUN, WARES};
use std::collections::HashMap;
use tachyon::craft::Floating;
use tachyon::lang::Culture;
use tachyon::prelude::*;
use tachyon::sea::{Sea, SeaSettings};

/// A ship by herself, lying in a flat calm, from an hour of the day: her own life and nothing else.
/// (So a day can be lived in a few seconds, and no small ship fills and founders before dinner.)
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
        let sea = Sea::new(8, 8, SeaSettings { res: 16.0, ..Default::default() }, |_, _| 60.0);
        Alone { s, sea, secs }
    }

    fn tick(&mut self) {
        self.s.step(self.secs as f32, &self.sea, (0.0, -2.0), None);
        self.s.craft.scene.tick();
    }

    fn run(&mut self, minutes: f64) {
        for _ in 0..(minutes * 60.0 / self.secs).round() as usize {
            self.tick();
        }
    }

    fn said(&self, what: &str) -> usize {
        self.s.notes.iter().filter(|n| n.text.contains(what)).count()
    }

    /// Hunger and thirst of every man alive.
    fn needs(&self) -> Vec<(f32, f32)> {
        self.s.craft.scene.life.creatures.iter().filter(|c| c.alive).map(|c| (c.needs.hunger, c.needs.thirst)).collect()
    }

    fn at_the_wheel(&self) -> bool {
        self.s.people.iter().any(|p| p.role == Role::Helmsman && self.s.able(p) && self.s.pos_of(p).is_some_and(|at| at.z == self.s.layout.helm.z && at.dist2d(self.s.layout.helm) <= 1))
    }
}

fn fed(s: &Ship, meal: Meal) -> usize {
    s.people.iter().filter(|p| p.ate.is_some_and(|a| a.meal == meal)).count()
}

fn left(s: &Ship) -> Vec<f32> {
    WARES.iter().map(|w| s.stores.left(w.goods)).collect()
}

#[test]
fn every_ship_is_victualled_for_her_days_and_every_cask_stands_in_her_hold() {
    for class in data::load_all() {
        let s = Ship::new(0, &class, &Culture::new(5), 0, 0.0, 0.0, 0.0, 9, 60, false);
        let (l, scene) = (&s.layout, &s.craft.scene);
        for w in WARES.iter().filter(|w| w.a_week > 0.0) {
            let days = s.stores.days(w.goods, class.max_crew as usize);
            assert!((days - class.victual_days).abs() < 0.05, "{}: {} for {days:.2} days, not {}", class.key, w.name, class.victual_days);
        }
        assert_eq!(s.stores.left(Goods::Shot) as u32, s.guns.len() as u32 * ROUNDS_A_GUN, "{}: forty rounds a gun", class.key);
        let mut butts: HashMap<Pos, u32> = HashMap::new();
        for c in &s.stores.casks {
            let at = scene.things.get(c.thing).expect("a cask is a thing").pos();
            assert!(c.left > 0.0 && c.left == c.holds && !c.broached(), "{}: {:?} is full", class.key, c.goods);
            assert!(s.craft.in_hull(at) && scene.world.standable(at) && at.z <= l.berth_z && !l.hatches.contains(&(at.x, at.y)), "{}: {:?} stands at {at:?}", class.key, c.goods);
            assert!(at.z < l.berth_z || class.key == "gunboat_24", "{}: {:?} is in the hold, not where the people live", class.key, c.goods);
            assert!(!scene.things.blocks_move(at), "nobody is stopped by a cask");
            if c.goods == Goods::Water {
                *butts.entry(at).or_default() += 1;
            }
        }
        assert!(butts.values().all(|&n| n == 1) || class.key == "gunboat_24", "{}: a butt of water takes up a cubic metre", class.key);
        let butt = scene.things.get(s.stores.scuttlebutt.as_ref().unwrap().thing).unwrap().pos();
        assert!(butt.z == l.deck_z && scene.world.standable(butt), "{}: the scuttlebutt is on deck", class.key);
        // As many men as eat at a sitting have somewhere to sit, but in a boat, where they eat on deck.
        let seats: usize = l.tables.iter().filter(|t| !t.officers).map(|t| t.seats.len()).sum();
        assert!(seats >= 220.min(class.max_crew as usize) * 45 / 100 || class.key == "gunboat_24", "{}: {seats} places at table", class.key);
        for t in &l.tables {
            assert!(t.top.iter().chain(&t.seats).all(|&p| scene.world.standable(p) && !scene.things.blocks_move(p)), "{}: a table is laid through something", class.key);
        }
    }
}

#[test]
fn nobody_is_sent_where_he_cannot_stand_and_no_ladder_comes_up_under_a_mast() {
    for class in data::load_all() {
        let b = hull::build(&class, 0.0, 0.0, 0.0, 1);
        let (l, s) = (&b.layout, &b.craft.scene);
        for p in l.waist.iter().chain(&l.topmen).chain(&l.officers) {
            assert!(s.world.standable(*p) && !s.things.blocks_move(*p), "{}: a man's place is at {p:?}", class.key);
        }
        for &(x, y) in &l.hatches {
            assert!(!s.things.blocks_move(Pos::new(x, y, l.deck_z)), "{}: her hatch at {y} is stopped by a mast", class.key);
        }
        assert!(!l.waist.is_empty() && !l.officers.is_empty() && !l.topmen.is_empty());
    }
    // So a brig's people come up from below at the drum, even those who went below at noon.
    let mut a = Alone::new("brig_14", 11.99, 0.5);
    a.run(75.0);
    a.s.orders.quarters = true;
    a.run(4.0);
    let there = a.s.people.iter().filter(|p| matches!((a.s.pos_of(p), a.s.station_of(p, true)), (Some(at), Some(post)) if at.z == post.z && at.dist2d(post) <= 1)).count();
    assert!(there >= 73, "{there} of 75 are at quarters four minutes after the drum");
}

#[test]
fn dinner_is_eaten_by_watches_at_the_tables_out_of_the_casks() {
    let mut a = Alone::new("sloop_18", 11.98, 0.5);
    let before = left(&a.s);
    a.run(1.0);
    assert!(a.s.mess.at_table().is_none() && a.s.mess.next == Some((Meal::Dinner, 43200.0)), "it is not noon yet");
    a.run(12.0);
    // The watch below is at table: the men in their places, on the deck they live on, and the tables slung.
    let on = a.s.mess.at_table().expect("dinner at noon").clone();
    assert!(on.meal == Meal::Dinner && !on.second && on.starboard, "at noon the larboard watch has come on deck, and the starboard eats first");
    let (mut seated, mut places) = (0, 0);
    for (p, seat) in a.s.people.iter().zip(&on.seats) {
        if let Some(seat) = seat {
            assert!(p.starboard_watch && p.role != Role::Helmsman && p.role != Role::Captain);
            places += 1;
            seated += (a.s.pos_of(p) == Some(*seat)) as usize;
        }
    }
    assert!(places > 45 && seated * 100 >= places * 95, "{seated} of {places} are in their places after ten minutes");
    // (A sloop is crowded: the few there is no room for below eat on deck.)
    let below = on.seats.iter().flatten().filter(|p| p.z == a.s.layout.berth_z).count();
    assert!(below * 100 >= places * 85, "{below} of {places} eat between decks");
    let tables = on.tables.len();
    assert!(tables > 15 && on.tables.iter().all(|&t| a.s.craft.scene.things.get(t).is_some()));
    // The other watch has the deck, and somebody the wheel.
    let deck = a.s.layout.deck_z;
    let (up, all) = a.s.people.iter().filter(|p| !p.starboard_watch).fold((0, 0), |n, p| (n.0 + a.s.pos_of(p).is_some_and(|at| at.z == deck) as usize, n.1 + 1));
    assert!(up * 10 >= all * 9, "{up} of {all} of the watch on deck are on deck");
    assert!(a.at_the_wheel());
    // Some have eaten and some have not; and what they have had is out of the casks.
    let n = fed(&a.s, Meal::Dinner);
    assert!(n > 10 && n < 70, "{n} have had it");
    // At half past they change over.
    a.run(22.0);
    let on = a.s.mess.at_table().unwrap();
    assert!(on.second && !on.starboard);
    assert!(a.s.people.iter().filter(|p| p.starboard_watch).all(|p| p.ate.is_some()), "the first watch has all been fed");
    assert!(a.at_the_wheel());
    a.run(28.0);
    // It is over: everybody has eaten, nobody is hungry, and exactly so much is gone.
    assert!(a.s.mess.on.is_none() && a.s.mess.served == 1 && a.s.mess.missed == 0);
    assert_eq!(fed(&a.s, Meal::Dinner), a.s.people.len());
    assert!(!a.s.craft.scene.things.iter().any(|(_, t)| t.kind == a.s.kinds.table || t.kind == a.s.kinds.dip), "the tables are triced up");
    assert!(a.needs().iter().all(|n| n.0 < 0.05 && n.1 < 0.07), "hungry or thirsty after dinner: {:?}", a.needs().iter().fold((0.0f32, 0.0f32), |m, n| (m.0.max(n.0), m.1.max(n.1))));
    let men = a.s.people.len() as f32;
    for (w, (was, now)) in WARES.iter().zip(before.iter().zip(left(&a.s))) {
        let each = match w.goods {
            Goods::Beef => 2.0,
            Goods::Biscuit => 1.0 / 3.0,
            Goods::Water => 1.75,
            Goods::Rum => 0.25,
            _ => 0.0,
        };
        assert!((was - now - each * men).abs() < 0.5, "{}: {:.1} gone, and {:.1} eaten", w.name, was - now, each * men);
    }
    // From one cask after another: two hundred and forty-two pounds of beef is most of one, broached.
    assert_eq!(a.s.stores.count(Goods::Beef).1, 1);
    assert_eq!((a.said("Hands to dinner: salt beef, biscuit and grog. The starboard watch goes first."), a.said("Dinner is over")), (1, 1));
}

#[test]
fn a_day_aboard_leaves_nobody_hungry_or_parched() {
    // From ten in the forenoon to the same hour next day. (Seconds twice as long as the game's: they
    // walk at half their pace, and are fed all the same.)
    let mut a = Alone::new("cutter_8", 10.0, 1.0);
    let before = left(&a.s);
    let mut worst = (0.0f32, 0.0f32);
    let mut meals = Vec::new();
    for _ in 0..96 {
        a.run(15.0);
        for n in a.needs() {
            worst = (worst.0.max(n.0), worst.1.max(n.1));
        }
        if let Some(on) = a.s.mess.at_table().filter(|m| meals.last() != Some(&m.meal)) {
            meals.push(on.meal);
        }
    }
    assert_eq!(meals, [Meal::Dinner, Meal::Supper, Meal::Breakfast]);
    assert_eq!((a.s.mess.served, a.s.mess.missed), (3, 0));
    // Before breakfast they are hungry, but nobody is ever starving or dying of thirst (0.9).
    assert!(worst.0 > 0.4 && worst.0 < 0.7, "hunger reached {:.2}", worst.0);
    assert!(worst.1 > 0.3 && worst.1 < 0.7, "thirst reached {:.2}", worst.1);
    // They have drunk at the scuttlebutt in the night, and it was filled again at breakfast time.
    let gone = |g: Goods| before[WARES.iter().position(|w| w.goods == g).unwrap()] - a.s.stores.left(g);
    let men = a.s.people.len() as f32;
    let butt = gone(Goods::Water) - men * (1.5 + 1.75 + 0.5);
    assert!(butt > 0.15 * men, "{butt:.1} l went to fill the scuttlebutt");
    assert!((gone(Goods::Biscuit) - men).abs() < 0.5, "a pound of biscuit a man");
    assert!((gone(Goods::Oatmeal) - men * 3.0 / 7.0).abs() < 0.5 && (gone(Goods::Cheese) - men / 7.0).abs() < 0.5);
    assert!((gone(Goods::Rum) - 0.5 * men).abs() < 0.01, "half a pint of rum a man, with dinner and supper: {:.2}", gone(Goods::Rum));
}

#[test]
fn dinner_waits_while_she_is_at_quarters() {
    let mut a = Alone::new("brig_14", 11.98, 0.5);
    let before = left(&a.s);
    a.s.orders.quarters = true;
    a.run(20.0);
    assert!(a.s.mess.on.is_none() && fed(&a.s, Meal::Dinner) == 0 && left(&a.s) == before, "nothing is served at quarters");
    assert_eq!(a.said("It is time for dinner, and the people are at quarters: it must wait."), 1, "and it is said once");
    assert_eq!(mess::report(&a.s), "Dinner at 12:00: salt beef, biscuit and grog, but it waits: the people are at quarters.");
    // They stand down, and are piped to it.
    a.s.orders.quarters = false;
    a.run(33.0);
    assert_eq!(a.said("Hands to dinner, late, at 12:18: salt beef, biscuit and grog."), 1);
    let first = fed(&a.s, Meal::Dinner);
    assert!(first > 30 && a.s.mess.at_table().is_some_and(|m| m.second), "{first} fed in the first half hour");
    // The drum in the middle of it: the tables are struck down, and every man goes to his gun.
    a.s.orders.quarters = true;
    a.run(4.0);
    let had = fed(&a.s, Meal::Dinner);
    assert!(a.s.mess.at_table().is_none() && a.s.mess.on.is_some());
    assert!(!a.s.craft.scene.things.iter().any(|(_, t)| t.kind == a.s.kinds.table));
    assert!(had >= first && had < a.s.people.len());
    assert_eq!(a.said("The people are called from their dinner"), 1);
    // And afterwards those who had not had theirs go back to it.
    a.s.orders.quarters = false;
    a.run(32.0);
    assert_eq!((fed(&a.s, Meal::Dinner), a.said("The people go back to their dinner")), (a.s.people.len(), 1));
    assert!(a.s.mess.on.is_none() && a.s.mess.served == 1);
    // At quarters all the afternoon and evening, supper's hour comes, and then breakfast's: supper is lost.
    a.s.orders.quarters = true;
    a.s.craft.scene.clock.skip(6.0 * 3600.0);
    a.run(1.0);
    assert_eq!((a.said("It is time for supper"), a.said("gone without")), (1, 0));
    a.s.craft.scene.clock.skip(13.0 * 3600.0);
    a.run(1.0);
    assert_eq!((a.said("The people have gone without their supper."), a.said("It is time for breakfast"), a.s.mess.missed), (1, 1, 1));
}

#[test]
fn dinner_is_not_broken_off_for_nothing_and_a_prize_feeds_her_people() {
    // `B` or `c` pressed when she is foul of nobody means nothing, and does not call them from table.
    let mut g = Game::new_at(Scenario::Action, 1805, 11.0 + 59.0 / 60.0);
    g.ships[1].craft.x += 7000.0;
    let run = |g: &mut Game, minutes: f64| {
        for _ in 0..(minutes * 60.0 / SECS) as usize {
            g.tick();
        }
    };
    run(&mut g, 4.0);
    let up = g.ships[0].mess.at_table().expect("at dinner").up;
    g.ships[0].orders.boarders_away = true;
    g.ships[0].orders.cut_free = true;
    run(&mut g, 0.5);
    assert_eq!(g.ships[0].mess.at_table().map(|m| m.up), Some(up));
    // With an enemy on her deck there is no dinner; in a ship that has struck, with the captor's men
    // in charge of her, there is.
    let mut a = Alone::new("brig_14", 11.99, 0.5);
    let id = a.s.people[20].thing.unwrap();
    a.s.craft.scene.life.get_mut(id).unwrap().mind.faction = 1;
    a.run(3.0);
    assert!(a.s.mess.at_table().is_none() && a.said("It is time for dinner, and there is boarding to be done: it must wait.") == 1);
    a.s.struck = true;
    a.run(1.0);
    assert!(a.s.mess.at_table().is_some());
}

#[test]
fn when_there_is_not_enough_everybody_has_the_less_alike() {
    let mut a = Alone::new("brig_14", 11.98, 0.5);
    // Beef for a quarter of the ration, and no biscuit at all.
    let men = a.s.people.len() as f32;
    let things = &mut a.s.craft.scene.things;
    let (beef, bread) = (a.s.stores.left(Goods::Beef), a.s.stores.left(Goods::Biscuit));
    a.s.stores.draw(things, Goods::Beef, beef - 0.5 * men);
    a.s.stores.draw(things, Goods::Biscuit, bread);
    a.run(64.0);
    assert_eq!(a.said("Short commons: 25% of the salt beef and no biscuit. Each man has 19% of his allowance of food."), 1);
    let shares: Vec<f32> = a.s.people.iter().map(|p| p.ate.expect("everybody had something").share).collect();
    assert!(shares.iter().all(|s| (s - 0.1875).abs() < 0.01), "{shares:?}");
    assert!(a.s.stores.left(Goods::Beef) < 0.1, "and all of it is gone");
    assert_eq!(a.s.stores.count(Goods::Beef), (0, 0, a.s.stores.casks.iter().filter(|c| c.goods == Goods::Beef).count()));
    // It leaves them hungrier than a full dinner would.
    let hunger = a.needs().iter().map(|n| n.0).sum::<f32>() / men;
    assert!(hunger > 0.05, "{hunger:.2}");
    assert!(a.said("The purser reports that the salt beef is all gone.") == 1 && a.said("The purser reports that the biscuit is all gone.") == 1);
    // With nothing left at all there is no meal, and in the end they starve by the engine's own rules.
    for g in stores::VICTUALS {
        let n = a.s.stores.left(g);
        a.s.stores.draw(&mut a.s.craft.scene.things, g, n);
    }
    a.s.stores.dip(&mut a.s.craft.scene.things, 1000.0);
    a.s.craft.scene.clock.skip(17.0 * 3600.0 - a.s.craft.scene.clock.seconds());
    a.run(42.0);
    assert_eq!(a.said("Hands to supper, and there is none: the casks are empty."), 1);
    a.s.craft.scene.clock.skip(36.0 * 3600.0);
    a.run(1.0);
    assert!(a.needs().iter().all(|n| n.0 >= 1.0 && n.1 >= 1.0), "a day and a half without food or water");
}

#[test]
fn a_thirsty_man_goes_to_the_scuttlebutt_and_back_to_his_place() {
    let mut a = Alone::new("sloop_18", 13.5, 0.5);
    a.run(3.0);
    // The watch on deck is made thirsty: six of them, and one of the watch below, asleep.
    let up = starboard_has_the_deck(a.s.craft.scene.clock.seconds());
    let hand = |p: &broadside::crew::Person| !matches!(p.role, Role::Captain | Role::Helmsman | Role::Cook | Role::Lieutenant | Role::Midshipman);
    let six: Vec<usize> = (0..a.s.people.len()).filter(|&i| a.s.people[i].starboard_watch == up && hand(&a.s.people[i])).take(6).collect();
    let asleep = (0..a.s.people.len()).find(|&i| a.s.people[i].starboard_watch != up && hand(&a.s.people[i])).unwrap();
    let parch = |s: &mut Ship, i: usize| {
        let id = s.people[i].thing.unwrap();
        s.craft.scene.life.get_mut(id).unwrap().needs.thirst = 0.6;
    };
    let thirst = |s: &Ship, i: usize| s.craft.scene.life.get(s.people[i].thing.unwrap()).unwrap().needs.thirst;
    for &i in six.iter().chain(&[asleep]) {
        parch(&mut a.s, i);
    }
    let butt = |s: &Ship| s.stores.scuttlebutt.as_ref().unwrap().left;
    let was = butt(&a.s);
    // (He looks to it at the next look round, within five seconds.)
    while a.s.people.iter().all(|p| p.errand.is_none()) {
        a.tick();
    }
    assert!(six.iter().all(|&i| a.s.people[i].errand.is_some()) && a.s.people.iter().filter(|p| p.errand.is_some()).count() == 6, "they are off to it");
    a.run(3.0);
    assert!(six.iter().all(|&i| thirst(&a.s, i) < 0.3 && a.s.people[i].errand.is_none()), "they have drunk");
    assert!((was - butt(&a.s) - 3.0).abs() < 0.01, "half a litre each");
    assert!(thirst(&a.s, asleep) > 0.55, "and he sleeps on");
    let deck = a.s.layout.deck_z;
    assert!(six.iter().all(|&i| matches!((a.s.pos_of(&a.s.people[i]), a.s.station_of(&a.s.people[i], false)), (Some(at), Some(post)) if at.z == deck && at.dist2d(post) <= 2)), "back at their places");
    // At quarters nobody leaves his gun: it is brought to him. From a dry butt nobody drinks.
    a.s.orders.quarters = true;
    a.run(3.0);
    parch(&mut a.s, six[0]);
    a.run(0.2);
    assert!(thirst(&a.s, six[0]) < 0.3 && a.s.people[six[0]].errand.is_none());
    let n = butt(&a.s);
    a.s.stores.dip(&mut a.s.craft.scene.things, n);
    parch(&mut a.s, six[1]);
    a.run(0.5);
    assert!(thirst(&a.s, six[1]) > 0.55);
}

#[test]
fn other_ships_eat_out_of_their_own_casks_and_say_nothing_of_it_to_you() {
    // Your brig and an enemy's in sight of each other, too far off to be at quarters. (Only as long as
    // it takes: from two minutes before noon.)
    let mut g = Game::new_at(Scenario::Action, 1805, 11.0 + 58.0 / 60.0);
    g.ships[1].craft.x = g.ships[0].craft.x + 7400.0;
    g.ships[1].craft.y = g.ships[0].craft.y + 1500.0;
    g.ships[0].orders.sail = 0.0;
    let beef: Vec<f32> = g.ships.iter().map(|s| s.stores.left(Goods::Beef)).collect();
    for _ in 0..(14.0 * 60.0 / SECS) as usize {
        g.tick();
    }
    let her = &g.ships[1];
    assert!(!her.orders.quarters && her.mess.at_table().is_some_and(|m| m.meal == Meal::Dinner), "she is at dinner too");
    assert!(fed(her, Meal::Dinner) > 5 && her.stores.left(Goods::Beef) < beef[1] - 10.0);
    let said: Vec<&str> = g.log.lines.iter().map(|l| l.0.as_str()).filter(|l| l.contains("dinner")).collect();
    assert_eq!(said.len(), 1, "{said:?}");
}

#[test]
fn the_guns_are_served_from_the_magazine_and_the_shot_lockers() {
    let mut a = Alone::new("brig_14", 14.0, 0.5);
    let guns = a.s.guns.len();
    let (powder, shot) = (a.s.stores.left(Goods::Powder), a.s.stores.left(Goods::Shot));
    // Her guns are kept loaded at sea: the first round of each is out of the hold already.
    a.s.orders.quarters = true;
    a.run(4.0);
    let ready = |s: &Ship| s.guns.iter().filter(|g| g.ready()).count();
    assert_eq!((ready(&a.s), a.s.stores.left(Goods::Powder), a.s.stores.left(Goods::Shot)), (guns, powder, shot));
    // Both broadsides, and every gun loaded again: a cartridge and a ball to each, by her weight of metal.
    let broadsides = |a: &mut Alone| {
        for side in [1, -1] {
            a.s.orders.fire = Fire::Broadside(side);
            a.run(0.3);
        }
        a.run(5.0);
    };
    broadsides(&mut a);
    assert_eq!(ready(&a.s), guns);
    let charges: f32 = a.s.layout.guns.iter().map(|g| stores::charge(hull::battery(&a.s.class, g))).sum();
    assert_eq!((shot - a.s.stores.left(Goods::Shot)).round() as usize, guns);
    assert!((powder - a.s.stores.left(Goods::Powder) - charges).abs() < 0.05, "{:.1} lb of powder gone, and {charges:.1} fired", powder - a.s.stores.left(Goods::Powder));
    assert_eq!(a.s.ammunition(), (39 * guns as u32, 39 * guns as u32));
    // With the magazine empty no gun is loaded, and her crew say why.
    a.s.stores.draw(&mut a.s.craft.scene.things, Goods::Powder, powder);
    broadsides(&mut a);
    assert_eq!((ready(&a.s), a.s.guns.iter().filter(|g| g.waiting == "no powder").count()), (0, guns));
}

#[test]
fn the_panels_tell_what_is_in_the_hold_and_in_a_cask_and_how_a_man_does() {
    let (mut g, ui) = setup(Demo::Dinner, 1805);
    assert_eq!((ui.level, g.ships[0].class.key.as_str()), (g.ships[0].layout.berth_z, "brig_14"));
    let report = |g: &Game| screen::stores_report(&g.ships[0], 88).into_iter().map(|l| l.0).collect::<Vec<_>>();
    let r = report(&g);
    assert!(r[0].contains("In the hold") && r[0].contains("(scuttlebutt 56 l)"), "{r:?}");
    assert!(r.iter().any(|l| l.contains("water") && l.contains("20,250 l") && l.contains("60")), "{r:?}");
    assert_eq!(r.last().unwrap().trim(), "Dinner at 12:00: salt beef, biscuit and grog.");
    for _ in 0..(14.0 * 60.0 / SECS) as usize {
        g.tick();
    }
    assert_eq!(report(&g).last().unwrap().trim(), "At dinner until 12:30: the starboard watch. Salt beef, biscuit and grog.");
    let s = &g.ships[0];
    assert_eq!(mess::words(s).as_deref(), Some("at dinner"));
    // The cask that is broached, under the look cursor; and a stack of bags.
    let open = s.stores.casks.iter().find(|c| c.goods == Goods::Beef && c.broached()).expect("one is broached");
    let at = s.craft.scene.things.get(open.thing).unwrap().pos();
    let look: Vec<String> = screen::look_at(&g, at).into_iter().map(|l| l.0).collect();
    assert!(look.iter().any(|l| l.contains("of beef") || l.contains("salt beef")) && !look.iter().any(|l| l == "cask of salt beef"), "{look:?}");
    let bags = s.stores.casks.iter().find(|c| c.goods == Goods::Biscuit).unwrap();
    let at = s.craft.scene.things.get(bags.thing).unwrap().pos();
    assert!(screen::look_at(&g, at).iter().any(|l| l.0 == "6 bags of biscuit: 672 lb"), "{:?}", screen::look_at(&g, at));
    // A man who has eaten, on his sheet.
    let p = s.people.iter().find(|p| p.ate.is_some()).unwrap();
    let (line, want) = screen::needs_line(s, p).unwrap();
    assert!(line.starts_with("Hunger ") && line.contains("; had his dinner and his grog at 12:") && !want, "{line}");
}

#[test]
fn in_the_dinner_demo_the_whole_company_dines_and_she_stays_afloat_and_off_the_ground() {
    let (mut g, _ui) = setup(Demo::Dinner, 1805);
    for _ in 0..(64.0 * 60.0 / SECS) as usize {
        g.tick();
    }
    let s = &g.ships[0];
    assert_eq!((fed(s, Meal::Dinner), s.mess.served), (s.people.len(), 1));
    assert!(s.craft.state == Floating::Afloat && s.craft.water_inside < 20_000.0, "{:?}, {:.0} kg of water in her", s.craft.state, s.craft.water_inside);
}
