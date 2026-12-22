//! What befalls the people, and who of them comes to know of it: a wound, a friend or a messmate hurt or
//! killed, an officer they hate, a soaking, a good sleep, and their shot striking home (PSY-05, PSY-09,
//! ENV-21). (The tables are tested in `src/mood.rs`; praise and prizes in `tests/signals.rs` and `tests/prize.rs`.)

use broadside::board;
use broadside::crew::{Person, Role};
use broadside::data;
use broadside::demo::{setup, Demo};
use broadside::game::{wound, Game, Scenario, SECS};
use broadside::mess;
use broadside::mood::{Character, Event, Feeling, Mood};
use broadside::screen::{self, Panel, Ui};
use broadside::ship::{Fire, Ship};
use tachyon::lang::Culture;
use tachyon::life::body::DamageKind;
use tachyon::life::Creature;
use tachyon::prelude::*;
use tachyon::sea::{Sea, SeaSettings};

/// A ship by herself in a flat calm from an hour of the day, stepped without the sea, a second at a time.
struct Alone {
    s: Ship,
    sea: Sea,
}

impl Alone {
    fn new(class: &str, hour: f64) -> Alone {
        let mut s = Ship::new(0, &data::load(class).unwrap(), &Culture::new(5), 0, 0.0, 0.0, 0.0, 9, 220, true);
        s.craft.scene.clock = Clock::new(1.0, hour);
        mess::come_aboard(&mut s);
        Alone { s, sea: Sea::new(8, 8, SeaSettings { res: 16.0, ..Default::default() }, |_, _| 60.0) }
    }

    fn run(&mut self, secs: u32) {
        for _ in 0..secs {
            self.s.step(1.0, &self.sea, (0.0, -2.0), None);
            self.s.craft.scene.tick();
        }
    }

    /// Her people ordinary men, nobody anything to anybody, and nothing on their minds.
    fn strangers(&mut self) {
        for p in &mut self.s.people {
            plain(p);
        }
    }

    /// Stand a man at a place.
    fn put(&mut self, i: usize, at: Pos) {
        let id = self.s.people[i].thing.unwrap();
        self.s.craft.scene.things.move_to(id, at);
        assert_eq!(self.s.pos_of(&self.s.people[i]), Some(at));
    }

    /// The hands who are aboard to be put anywhere: not the officers, nor those below who are not embarked.
    fn hands(&self) -> Vec<usize> {
        (0..self.s.people.len()).filter(|&i| self.s.people[i].thing.is_some() && !matches!(self.s.people[i].role, Role::Captain | Role::Lieutenant | Role::Midshipman)).collect()
    }

    fn creature(&mut self, i: usize) -> &mut Creature {
        self.s.craft.scene.life.get_mut(self.s.people[i].thing.unwrap()).unwrap()
    }

    /// He dies where he stands, whatever of.
    fn dies(&mut self, i: usize) {
        self.creature(i).alive = false;
    }

    /// Clear places on the open deck in a row fore and aft, one to a man, near enough to see each other.
    fn row(&self, n: usize) -> Vec<Pos> {
        let (l, scene) = (&self.s.layout, &self.s.craft.scene);
        let line = |x: i32| (l.bow_y..=l.stern_y).map(|y| Pos::new(x, y, l.deck_z)).filter(|&p| scene.world.standable(p) && !scene.things.blocks_move(p)).collect::<Vec<_>>();
        let row = line(l.cx - 2);
        let from = row.len() / 2 - n / 2;
        let row = row[from..from + n].to_vec();
        assert!(row[0].dist2d(row[n - 1]) <= 11);
        row
    }
}

fn plain(p: &mut Person) {
    let c = Character::ORDINARY;
    (p.bravery, p.discipline, p.traits.temper, p.traits.optimism, p.traits.resilience) = (c.bravery, c.discipline, c.temper, c.optimism, c.resilience);
    (p.ties.friend, p.ties.grudge, p.ties.mess, p.mood) = (None, None, 100 + p.books.1 as u16, Mood::default());
}

fn feels(p: &Person, what: Feeling) -> f32 {
    p.mood.strength(what)
}

fn grief(p: &Person) -> f32 {
    feels(p, Feeling::Grief)
}

/// What he puts his strongest feeling down to, and to whom it happened.
fn why(p: &Person) -> Option<(Event, Option<usize>)> {
    p.mood.told(&p.character()).first().and_then(|t| Some((t.event?, t.who)))
}

fn puts_it_down_to(p: &Person, what: Event) -> bool {
    p.mood.told(&p.character()).iter().any(|t| t.event == Some(what))
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.012
}

#[test]
fn a_man_who_is_hit_is_afraid_and_angry_by_how_badly_he_is_hurt() {
    let mut rng = Rng::new(3);
    let mut hit = |kind: DamageKind, force: f32, change: fn(&mut Person)| {
        // The mean over some men: a splinter does not find the same place in each.
        let mut a = Alone::new("brig_14", 10.0);
        a.strangers();
        let (mut fear, mut anger) = (0.0, 0.0);
        for i in 20..60 {
            change(&mut a.s.people[i]);
            let id = a.s.people[i].thing.unwrap();
            wound(&mut a.s, id, kind, force, &mut rng);
            let p = &a.s.people[i];
            assert!(p.fear() > 0.0 && feels(p, Feeling::Anger) > 0.0 && why(p) == Some((Event::Struck, None)), "{:?}", why(p));
            assert!(feels(p, Feeling::Fear) <= 0.2001 * (1.2 - p.bravery) / 0.7);
            (fear, anger) = (fear + p.fear() / 40.0, anger + feels(p, Feeling::Anger) / 40.0);
        }
        (fear, anger)
    };
    // A knock, and a thrust that goes right through him: that is the whole of it.
    let (knock, through) = (hit(DamageKind::Blunt, 8.0, |_| ()), hit(DamageKind::Point, 400.0, |_| ()));
    assert!(knock.0 < 0.08 && through.0 > 0.17 && through.0 < 0.201, "{knock:?}, {through:?}");
    assert!(knock.1 < 0.05 && through.1 > 0.11 && through.1 < 0.131);
    // The brave are the less afraid of it, and no less angry; the hot-tempered are the angrier.
    let (brave, hot) = (hit(DamageKind::Point, 400.0, |p| p.bravery = 0.9), hit(DamageKind::Point, 400.0, |p| p.traits.temper = 0.9));
    assert!(brave.0 < 0.5 * through.0 && near(brave.1, through.1), "{brave:?}");
    assert!(hot.1 > 1.25 * through.1 && near(hot.0, through.0), "{hot:?}");
}

#[test]
fn a_fall_through_the_decks_hurts_as_a_wound_does() {
    let i = data::load_all().iter().position(|c| c.key == "ship_of_the_line_74").unwrap();
    let mut g = Game::new(Scenario::FreeSailing(i), 4);
    for _ in 0..(30.0 / SECS) as usize {
        g.tick();
    }
    g.ships[0].people.iter_mut().for_each(plain);
    // A hole in the deck under a man, and another in the one below it. (He is asleep on his feet, or he would
    // step off it on his way down.)
    let s = &mut g.ships[0];
    let holes = |at: Pos| [at, at.offset(0, 0, -1)];
    let (man, at) = (20..s.people.len())
        .filter_map(|i| s.pos_of(&s.people[i]).map(|at| (i, at)))
        .find(|&(_, at)| at.z == s.layout.deck_z && holes(at).iter().all(|&p| s.craft.scene.world.tile(p) == Tile::Floor && !s.craft.scene.things.blocks_move(p)))
        .unwrap();
    let c = s.craft.scene.life.get_mut(s.people[man].thing.unwrap()).unwrap();
    (c.mind.asleep, c.mind.routine) = (true, Routine::new().with(0.0, 24.0, Task::Sleep { at: None }));
    for p in holes(at) {
        s.craft.scene.world.set_tile(p, Tile::Open, AIR);
    }
    for _ in 0..12 {
        g.tick();
    }
    let s = &g.ships[0];
    assert!(s.pos_of(&s.people[man]).unwrap().z <= at.z - 2, "he fell two decks");
    assert!(puts_it_down_to(&s.people[man], Event::Struck));
}

#[test]
fn a_death_is_felt_by_those_who_see_it_as_the_man_was_to_them() {
    let mut a = Alone::new("frigate_38", 10.0);
    a.strangers();
    // One man, and about him his friend, a messmate, a man of the ship, and one who hates him; and another friend
    // of his (which he could not have) under the deck they stand on.
    let hands = a.hands();
    let (dead, friend, mate, shipmate, foe, below) = (hands[60], hands[61], hands[62], hands[63], hands[64], hands[65]);
    for (i, at) in [dead, friend, mate, shipmate, foe].into_iter().zip(a.row(5)) {
        a.put(i, at);
    }
    let under = a.s.pos_of(&a.s.people[dead]).unwrap().offset(0, 0, -2);
    a.put(below, under);
    a.s.people[friend].ties.friend = Some(dead);
    a.s.people[below].ties.friend = Some(dead);
    a.s.people[mate].ties.mess = a.s.people[dead].ties.mess;
    a.s.people[foe].ties.grudge = Some(dead);
    a.dies(dead);
    a.s.step(1.0, &a.sea, (0.0, -2.0), None);
    let p = |i: usize| &a.s.people[i];
    assert!(near(grief(p(friend)), 0.45) && near(grief(p(mate)), 0.225) && near(grief(p(shipmate)), 0.045), "{:.3}, {:.3}, {:.3}", grief(p(friend)), grief(p(mate)), grief(p(shipmate)));
    // It frightens them too. His enemy has the satisfaction of it, and no grief.
    assert!(p(friend).fear() > 0.1 && p(friend).fear() > p(mate).fear() && p(mate).fear() > p(shipmate).fear());
    assert!(near(feels(p(foe), Feeling::Contentment), 0.25) && grief(p(foe)) == 0.0 && p(foe).fear() == 0.0);
    // The one below knows nothing of it.
    assert_eq!(p(below).mood, Mood::default());
    // They know who it was; a man he hardly knew puts no name to him.
    assert_eq!(why(p(friend)), Some((Event::MateKilled, Some(dead))));
    assert_eq!(why(p(foe)), Some((Event::HatedKilled, Some(dead))));
    let mut m = p(shipmate).mood;
    m.appraise(Event::MateKilled, 0.1, &Character::ORDINARY);
    assert_eq!(m.told(&Character::ORDINARY).first().map(|t| (t.event, t.who)), Some((Some(Event::MateKilled), None)));
    // It is felt once.
    let before = grief(p(friend));
    a.run(5);
    assert!(grief(&a.s.people[friend]) < before);
}

#[test]
fn he_sees_it_only_awake_with_his_eyes_and_with_nothing_in_the_way() {
    // His friend, on the same deck a few metres off, but for one thing.
    let sees = |change: fn(&mut Alone, usize, Pos)| {
        let mut a = Alone::new("frigate_38", 10.0);
        a.strangers();
        let (hands, row) = (a.hands(), a.row(8));
        let (dead, friend) = (hands[60], hands[61]);
        a.put(dead, row[0]);
        a.put(friend, row[4]);
        a.s.people[friend].ties.friend = Some(dead);
        change(&mut a, friend, row[2]);
        a.dies(dead);
        a.s.step(1.0, &a.sea, (0.0, -2.0), None);
        grief(&a.s.people[friend]) > 0.4
    };
    assert!(sees(|_, _, _| ()));
    assert!(!sees(|a, i, _| a.creature(i).mind.asleep = true), "asleep");
    assert!(!sees(|a, i, _| a.creature(i).caps.sight = 0.0), "blind");
    assert!(!sees(|a, i, _| a.creature(i).out = true), "senseless");
    assert!(!sees(|a, _, between| {
        let oak = a.s.craft.scene.world.mats.id("oak");
        a.s.craft.scene.world.set_tile(between, Tile::Wall, oak);
    }), "a bulkhead between them");
    assert!(!sees(|a, _, between| {
        let smoke = a.s.craft.scene.world.mats.id("smoke");
        a.s.craft.scene.world.add_gas(between, smoke, 230);
    }), "the smoke of a gun between them");
}

#[test]
fn word_of_a_friend_goes_along_the_decks_and_reaches_the_nearer_the_sooner() {
    let mut a = Alone::new("ship_of_the_line_74", 10.0);
    a.s.orders.quarters = true;
    a.run(240);
    a.strangers();
    let z = a.s.layout.deck_z;
    let at = |a: &Alone, i: usize| a.s.pos_of(&a.s.people[i]).unwrap();
    let gun = |a: &Alone, level: i32| (0..a.s.people.len()).filter(|&i| a.s.people[i].gun.is_some() && a.s.people[i].thing.is_some() && at(a, i).z == level).collect::<Vec<_>>();
    // A man at a gun of the upper gundeck; two friends of his on the deck below, one under him and one at the
    // far end of her; a third asleep below; and a messmate, a shipmate and an enemy who are not by.
    let (upper, lower) = (gun(&a, z - 1), gun(&a, z - 2));
    let dead = upper[0];
    let far = |a: &Alone, i: usize| at(a, i).dist2d(at(a, dead));
    let mut others = lower.clone();
    others.sort_by_key(|&i| far(&a, i));
    let (close, end) = (others[0], *others.last().unwrap());
    let (sleeper, mate, shipmate, foe) = (others[1], others[2], others[3], others[4]);
    for i in [close, end, sleeper] {
        a.s.people[i].ties.friend = Some(dead);
    }
    a.s.people[mate].ties.mess = a.s.people[dead].ties.mess;
    a.s.people[foe].ties.grudge = Some(dead);
    assert!(far(&a, end) > 20 && far(&a, close) < 8, "{} and {} m", far(&a, end), far(&a, close));
    a.dies(dead);
    let mut heard = vec![None; a.s.people.len()];
    for t in 1..=600 {
        a.creature(sleeper).mind.asleep = t < 400;
        a.run(1);
        for (h, p) in heard.iter_mut().zip(&a.s.people) {
            if h.is_none() && p.mood.told(&p.character()).iter().any(|t| t.who == Some(dead)) {
                *h = Some(t);
            }
        }
    }
    // Half a minute to get about, four seconds a metre and three quarters of a minute a deck.
    let due = |i: usize| (30 + 4 * at(&a, i).dist2d(at(&a, dead)) + 45) as i64;
    for i in [close, end, mate, foe] {
        let t = heard[i].unwrap_or_else(|| panic!("{i} never heard of it")) as i64;
        assert!((t - due(i)).abs() <= 3, "{i} heard after {t} s, not {}", due(i));
    }
    assert!(heard[end].unwrap() > heard[close].unwrap() + 60);
    // The sleeper hears of it when he wakes; and to a man he hardly knew it is no news.
    assert!((400..=402).contains(&heard[sleeper].unwrap()), "{:?}", heard[sleeper]);
    assert_eq!((heard[shipmate], a.s.people[shipmate].mood), (None, Mood::default()));
    assert!(puts_it_down_to(&a.s.people[foe], Event::HatedKilled));
}

#[test]
fn a_man_is_hurt_once_in_a_fight_however_often_he_is_cut() {
    let mut a = Alone::new("frigate_38", 10.0);
    a.s.orders.quarters = true;
    a.run(5);
    a.strangers();
    let hands = a.hands();
    let (hurt, friend, shipmate, below) = (hands[60], hands[61], hands[62], hands[63]);
    for (i, at) in [hurt, friend, shipmate].into_iter().zip(a.row(3)) {
        a.put(i, at);
    }
    let under = a.s.pos_of(&a.s.people[hurt]).unwrap().offset(0, 0, -2);
    a.put(below, under);
    for i in [friend, below] {
        a.s.people[i].ties.friend = Some(hurt);
    }
    let (id, mut rng) = (a.s.people[hurt].thing.unwrap(), Rng::new(5));
    let mut worst = 0.0f32;
    for _ in 0..8 {
        wound(&mut a.s, id, DamageKind::Point, 60.0, &mut rng);
        let now = grief(&a.s.people[friend]);
        assert!(now >= worst && now <= 0.1201, "{now:.3}");
        worst = now;
    }
    // That a friend is hurt as badly as can be is 0.12 of grief, and eight wounds are no more than that.
    assert!(near(worst, 0.12), "{worst:.3}");
    assert_eq!(why(&a.s.people[friend]), Some((Event::MateHurt, Some(hurt))));
    // The man himself feels every one of them. A shipmate he hardly knew does not take it to heart.
    assert!(a.s.people[hurt].fear() > 0.5 && grief(&a.s.people[shipmate]) == 0.0);
    // Word of it is on its way to his other friend, once, when he dies: and what he hears is that he is dead.
    a.dies(hurt);
    a.run(125);
    assert!(near(grief(&a.s.people[below]), 0.45) && why(&a.s.people[below]) == Some((Event::MateKilled, Some(hurt))), "{:.3}", grief(&a.s.people[below]));
    a.run(300);
    assert!(grief(&a.s.people[below]) < 0.45, "and he hears it once");
}

#[test]
fn word_comes_home_of_a_man_who_falls_on_the_enemys_deck() {
    let mut g = Game::new(Scenario::Action, 5);
    g.captains[1] = None;
    for s in &mut g.ships {
        s.people.iter_mut().for_each(plain);
    }
    // Two of yours go over the side to her, and one of them has a friend left at home.
    let (gone, with, home) = (30, 31, 32);
    for i in [gone, with] {
        let l = &g.ships[1].layout;
        let at = board::landing(&g.ships[1], Pos::new(l.cx, l.helm.y, l.deck_z)).unwrap();
        let (a, b) = g.ships.split_at_mut(1);
        board::cross(&mut a[0], i, &mut b[0], at).unwrap();
    }
    // (Hers have a man of the same number, whose friend is of the same number as yours.)
    for s in &mut g.ships {
        s.people[home].ties.friend = Some(gone);
        s.orders.quarters = true;
    }
    let there = |g: &Game, n: usize| g.ships[1].people.iter().position(|p| p.books == (0, n)).unwrap();
    let (fallen, by) = (there(&g, gone), there(&g, with));
    g.ships[1].people[by].ties.friend = Some(gone);
    let id = g.ships[1].people[fallen].thing.unwrap();
    g.ships[1].craft.scene.life.get_mut(id).unwrap().alive = false;
    g.tick();
    assert!(near(grief(&g.ships[1].people[by]), 0.45), "the man beside him: {:.3}", grief(&g.ships[1].people[by]));
    assert_eq!(grief(&g.ships[0].people[home]), 0.0);
    let hers = |g: &Game| g.ships[1].people.iter().filter(|p| p.books.0 == 1 && p.mood != Mood::default()).count();
    assert_eq!(hers(&g), 0, "he is nothing to her people");
    for _ in 0..(130.0 / SECS) as usize {
        g.tick();
    }
    assert!(near(grief(&g.ships[0].people[home]), 0.45), "{:.3}", grief(&g.ships[0].people[home]));
    assert_eq!((hers(&g), g.ships[0].people.iter().filter(|p| grief(p) > 0.0).count()), (0, 1));
}

#[test]
fn a_squalls_rain_soaks_the_men_on_deck_and_not_those_below() {
    let i = data::load_all().iter().position(|c| c.key == "ship_of_the_line_74").unwrap();
    let mut g = Game::new(Scenario::FreeSailing(i), 4);
    g.ships[0].orders.sail = 0.0;
    g.ships[0].set = 0.0;
    for _ in 0..(60.0 / SECS) as usize {
        g.tick();
    }
    let you = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.lay_squall(you, 300.0, 1800.0, 2400.0, 18.0);
    g.ships[0].people.iter_mut().for_each(plain);
    // Until it has rained on her for a while.
    let mut rained = 0.0;
    while rained < 150.0 {
        g.tick();
        rained += g.weather.squalls.rains(g.ships[0].craft.x, g.ships[0].craft.y) * SECS as f32;
        assert!(g.time < 11.0 * 3600.0, "no rain");
    }
    let s = &g.ships[0];
    let wet = |p: &Person| s.craft.scene.life.get(p.thing.unwrap()).unwrap().needs.wet;
    let aboard: Vec<&Person> = s.people.iter().filter(|p| p.thing.is_some()).collect();
    let (up, down): (Vec<&Person>, Vec<&Person>) = aboard.into_iter().partition(|p| s.pos_of(p).unwrap().z == s.layout.deck_z);
    assert!(up.len() > 20 && down.len() > 20, "{} on deck, {} below", up.len(), down.len());
    let soaked = |v: &[&Person]| v.iter().filter(|p| wet(p) > 0.6 && puts_it_down_to(p, Event::Soaked) && feels(p, Feeling::Anger) > 0.05).count();
    assert!(soaked(&up) * 10 >= up.len() * 9, "{} of {} on deck are vexed at it", soaked(&up), up.len());
    assert_eq!(down.iter().filter(|p| puts_it_down_to(p, Event::Soaked)).count(), 0, "it does not rain below");
    // It says so on his sheet.
    let k = s.people.iter().position(|p| p.books == up[0].books).unwrap();
    assert!(sheet(&g, k).contains("a soaking, gone in"));
}

#[test]
fn a_sea_that_comes_aboard_soaks_a_man_at_once_and_only_when_he_has_dried_again() {
    let mut a = Alone::new("brig_14", 10.0);
    a.run(30);
    a.strangers();
    let i = 40;
    let wet = |a: &mut Alone, to: f32| a.creature(i).needs.wet = to;
    wet(&mut a, 1.0);
    a.run(1);
    let anger = |a: &Alone| feels(&a.s.people[i], Feeling::Anger);
    assert!(near(anger(&a), 0.15) && puts_it_down_to(&a.s.people[i], Event::Soaked));
    // Wet still, and wet again, he is over it in some minutes.
    for _ in 0..12 {
        a.run(60);
        wet(&mut a, 1.0);
    }
    assert!(anger(&a) < 0.02, "{:.3}", anger(&a));
    // Damp, it is nothing to him. Dried, and wet through once more, it is.
    wet(&mut a, 0.4);
    a.run(5);
    wet(&mut a, 1.0);
    a.run(5);
    assert!(anger(&a) < 0.02);
    wet(&mut a, 0.1);
    a.run(1);
    wet(&mut a, 1.0);
    a.run(1);
    assert!(anger(&a) > 0.13);
}

#[test]
fn a_watch_below_slept_through_is_a_good_sleep_and_half_an_hour_of_it_is_none() {
    // From eight in the evening the watch below has the four hours to midnight.
    let mut a = Alone::new("brig_14", 20.0);
    a.strangers();
    a.run(4 * 3600 - 60);
    let asleep = |a: &Alone, p: &Person| a.s.craft.scene.life.get(p.thing.unwrap()).unwrap().mind.asleep;
    let slept: Vec<bool> = a.s.people.iter().map(|p| asleep(&a, p)).collect();
    assert!(slept.iter().filter(|s| **s).count() > 25);
    assert!(a.s.people.iter().all(|p| p.mood == Mood::default()), "nobody has woken yet");
    a.run(120);
    for (p, slept) in a.s.people.iter().zip(&slept) {
        let c = feels(p, Feeling::Contentment);
        assert!(if *slept { (0.11..0.131).contains(&c) && puts_it_down_to(p, Event::Slept) } else { c == 0.0 }, "{}: {slept}, {c:.3}", p.name());
    }
    // The drum an hour and a half into it leaves them less of that; at half an hour, nothing, and nor does a
    // man who is tired yet when he is called.
    let called_after = |secs: u32, tired: f32| {
        let mut a = Alone::new("brig_14", 20.0);
        a.strangers();
        a.run(secs);
        let ids: Vec<usize> = (0..a.s.people.len()).filter(|&i| asleep(&a, &a.s.people[i])).collect();
        assert!(ids.len() > 25);
        for i in ids {
            let n = &mut a.creature(i).needs;
            n.fatigue = n.fatigue.max(tired);
        }
        a.s.orders.quarters = true;
        a.run(3);
        a.s.people.iter().map(|p| feels(p, Feeling::Contentment)).fold(0.0, f32::max)
    };
    let (long, short, tired) = (called_after(5400, 0.0), called_after(1800, 0.0), called_after(5400, 0.4));
    assert!((0.04..0.055).contains(&long) && short == 0.0 && tired == 0.0, "{long:.3}, {short:.3}, {tired:.3}");
}

/// A brig firing at another 250 m off her beam, who lies still and does nothing, for some seconds; a third, of
/// the first one's side, lies by.
fn target_practice(secs: f64) -> Game {
    let mut g = Game::new(Scenario::Squadron, 5);
    g.captains.iter_mut().for_each(|c| *c = None);
    g.ships.truncate(4);
    g.captains.truncate(4);
    let (x, y) = (g.ships[1].craft.x, g.ships[1].craft.y);
    let places = [(-900.0, 0.0), (0.0, 0.0), (-300.0, 0.0), (250.0, 0.0)];
    for s in &mut g.ships {
        s.orders.quarters = true;
        s.people.iter_mut().for_each(plain);
    }
    g.ships[1].orders.target = Some(3);
    g.ships[1].orders.fire = Fire::AtWill;
    for _ in 0..(secs / SECS) as usize {
        for (s, p) in g.ships.iter_mut().zip(places) {
            (s.orders.sail, s.orders.course, s.set) = (0.0, None, 0.0);
            (s.craft.x, s.craft.y, s.craft.vx, s.craft.vy, s.craft.heading, s.craft.yaw_rate) = (x + p.0, y + p.1, 0.0, 0.0, 0.0, 0.0);
        }
        g.tick();
    }
    g
}

#[test]
fn her_shot_striking_home_does_those_good_who_sent_it_and_can_see() {
    let g = target_practice(240.0);
    let strikes: usize = g.log.lines.iter().filter(|(l, _)| l.contains(&format!("The {} is struck", g.ships[3].name))).count();
    let fired: u32 = g.ships[1].guns.iter().map(|s| s.fired).sum();
    assert!(fired > 10 && strikes > 3, "{fired} fired, she was struck in {strikes} ticks");
    let s = &g.ships[1];
    let (see, not): (Vec<&Person>, Vec<&Person>) = s.people.iter().filter(|p| s.able(p)).partition(|p| s.sees_out(p));
    assert!(see.len() > 50 && see.iter().all(|p| puts_it_down_to(p, Event::ShotHome)), "those on deck and at the guns are the prouder");
    let pride = |v: &[&Person]| v.iter().map(|p| feels(p, Feeling::Pride)).sum::<f32>() / v.len().max(1) as f32;
    // A ball of hers in fourteen guns is a seventh of a broadside, and no ball counts twice.
    let most = 1.0 - (1.0 - 0.19f32 / 7.0).powi(fired as i32) + 1.0 - (1.0 - 0.022f32 / 7.0).powi(fired as i32);
    assert!(pride(&see) > 0.05 && pride(&see) < most, "{:.3}, and at the most {most:.3}", pride(&see));
    // Nor is any ball that struck her passed over: there was one at the least in every tick she was struck in
    // (but for a ball that went into her in one and out of her in the next, and what has faded since).
    let hope = see.iter().map(|p| feels(p, Feeling::Hope)).sum::<f32>() / see.len() as f32;
    let least = 0.8 * (1.0 - (1.0 - 0.115f32 / 7.0).powi(strikes as i32));
    assert!(hope > least, "{hope:.3}, and at the least {least:.3}");
    // Whoever is under the gundecks hears her guns, and sees nothing of what they do.
    assert!(not.iter().all(|p| !puts_it_down_to(p, Event::ShotHome)));
    // Nor is it anything to the ship lying by, or to her who is struck.
    for i in [0, 2, 3] {
        assert!(g.ships[i].people.iter().all(|p| !puts_it_down_to(p, Event::ShotHome)), "the {}", g.ships[i].name);
    }
}

#[test]
fn a_bloody_fight_leaves_each_man_as_he_has_cause() {
    // Two brigs rail to rail, until half a dozen are dead.
    let (mut g, _ui) = setup(Demo::Boarding, 1805);
    let dead = |g: &Game| g.ships.iter().map(|s| s.muster().2).sum::<usize>();
    for _ in 0..(1200.0 / SECS) as usize {
        g.tick();
        if dead(&g) >= 6 {
            break;
        }
    }
    let everyone: Vec<(&Ship, &Person)> = g.ships.iter().flat_map(|s| s.people.iter().filter(|p| s.able(p)).map(move |p| (s, p))).collect();
    let part = |what: Feeling, much: f32| everyone.iter().filter(|(_, p)| feels(p, what) >= much).count() as f32 / everyone.len() as f32;
    assert!(dead(&g) >= 6 && everyone.len() > 80, "{} dead, {} on their feet", dead(&g), everyone.len());
    // Some grieve for all to see, most do not, hardly any are past consoling; and nobody is out of his mind with fear.
    let (sad, stricken) = (part(Feeling::Grief, 0.25), part(Feeling::Grief, 0.6));
    assert!((0.03..0.6).contains(&sad) && stricken < 0.1, "{:.0}% grieve, {:.0}% are stricken", 100.0 * sad, 100.0 * stricken);
    assert!(part(Feeling::Fear, 0.6) < 0.1);
    // Those who have lost a friend or a messmate, and know it, are the ones who do.
    let of = |bereaved: bool| {
        let v: Vec<f32> = everyone.iter().filter(|(_, p)| p.mood.told(&p.character()).iter().any(|t| t.event == Some(Event::MateKilled) && t.who.is_some()) == bereaved).map(|(_, p)| grief(p)).collect();
        assert!(v.len() > 3, "{} of them", v.len());
        v.iter().sum::<f32>() / v.len() as f32
    };
    assert!(of(true) > 1.8 * of(false), "{:.2} and {:.2}", of(true), of(false));
}

fn sheet(g: &Game, man: usize) -> String {
    let mut ui = Ui::new(g);
    ui.panel = Panel::Crew;
    ui.crew.list.selected = man;
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, g, &mut ui);
    tachyon::display::Display::default().apply(&mut f);
    f.to_text()
}

#[test]
fn his_sheet_names_the_man_he_grieves_for() {
    let mut g = Game::new(Scenario::FreeSailing(2), 6);
    g.ships[0].people.iter_mut().for_each(plain);
    // (Men whose names are the same on the screen as on the roll.)
    let ascii: Vec<usize> = (10..g.ships[0].people.len()).filter(|&i| g.ships[0].people[i].name().is_ascii()).collect();
    let (dead, friend, mate, foe) = (ascii[0], ascii[1], ascii[2], ascii[3]);
    let s = &mut g.ships[0];
    s.people[friend].ties.friend = Some(dead);
    s.people[mate].ties.mess = s.people[dead].ties.mess;
    s.people[foe].ties.grudge = Some(dead);
    let him = s.people[dead].name();
    assert!(sheet(&g, friend).contains(&format!("friend {him} (")) && !sheet(&g, friend).contains(", dead)"));
    let has = |g: &Game, i: usize, line: &str| {
        let text = sheet(g, i);
        assert!(text.contains(line), "no {line:?} in\n{text}");
    };
    for i in [friend, mate, foe] {
        let p = &mut g.ships[0].people[i];
        let event = if i == foe { Event::HatedHurt } else { Event::MateHurt };
        p.appraise(event.to(dead), 1.0);
    }
    has(&g, friend, &format!("sad       =---------  12%  his friend {him} hurt, gone in 35 min"));
    has(&g, mate, &format!("his messmate {him} hurt, gone in"));
    has(&g, foe, &format!("at ease   ==--------  20%  {him}, whom he hates, hurt, gone in"));
    let id = g.ships[0].people[dead].thing.unwrap();
    g.ships[0].craft.scene.life.get_mut(id).unwrap().alive = false;
    for i in [friend, mate, foe] {
        let p = &mut g.ships[0].people[i];
        p.appraise(if i == foe { Event::HatedKilled } else { Event::MateKilled }.to(dead), 1.0);
    }
    has(&g, friend, &format!("52%  his friend {him} killed, gone in 1.6 h"));
    has(&g, mate, &format!("his messmate {him} killed, gone in 1.6 h"));
    has(&g, foe, &format!("60%  {him}, whom he hated, killed, gone in 50 min"));
    // The roster has it in place of "fit", the sheet that his friend is dead, and the look cursor both.
    let who = g.ships[0].people[friend].name();
    assert!(sheet(&g, friend).lines().any(|l| l.contains(&who) && l.contains("grieving")));
    assert!(sheet(&g, friend).contains(", dead)"));
    let at = g.ships[0].pos_of(&g.ships[0].people[friend]).unwrap();
    let look = screen::look_at(&g, at);
    assert!(look.iter().any(|l| l.0.contains(&format!("grieving (his friend {him} killed)"))), "{look:?}");
}
