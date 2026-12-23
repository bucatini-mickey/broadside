//! The watches of the day, the half-hour glass and the ship's bell: turned and struck by her people, and shown in
//! the strip (LIF-01, LIF-02). (The tables of watches and bells are tested in `src/bells.rs`.)

use broadside::bells::{self, WATCHES};
use broadside::crew::{starboard_has_the_deck, Person, Role};
use broadside::data;
use broadside::demo::{setup, Demo};
use broadside::game::{Game, Scenario, SECS};
use broadside::hull;
use broadside::mess::{self, Business, TOT};
use broadside::screen::{self, Panel, Ui};
use broadside::ship::Ship;
use broadside::stores::Goods;
use tachyon::lang::Culture;
use tachyon::prelude::*;
use tachyon::sea::{Sea, SeaSettings};

const H: f64 = 3600.0;

/// A ship by herself, lying in a flat calm, from an hour of the day: her own life and nothing else.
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

    fn now(&self) -> f64 {
        self.s.craft.scene.clock.seconds()
    }

    fn said(&self, what: &str) -> usize {
        self.s.notes.iter().filter(|n| n.text.contains(what)).count()
    }

    /// Of the hands of a watch who keep it: how many are on deck, how many in their hammocks' deck asleep, and all.
    fn where_are(&self, starboard: bool) -> (usize, usize, usize) {
        let (l, life) = (&self.s.layout, &self.s.craft.scene.life);
        let hands = self.s.people.iter().filter(|p| p.starboard_watch == starboard && !p.role.always_on_deck());
        hands.fold((0, 0, 0), |n, p| {
            let at = self.s.pos_of(p).unwrap();
            let asleep = life.get(p.thing.unwrap()).unwrap().mind.asleep;
            // (The surgeon and the cook have the deck in their own places below it.)
            let up = at.z == l.deck_z || matches!(p.role, Role::Surgeon | Role::Cook | Role::Purser);
            (n.0 + (up && !asleep) as usize, n.1 + (at.z == l.berth_z && asleep) as usize, n.2 + 1)
        })
    }

    /// Who has gone forward to strike the bell.
    fn ringer(&self) -> Option<usize> {
        self.s.people.iter().position(|p| off_to_the_bell(p))
    }
}

fn off_to_the_bell(p: &Person) -> bool {
    p.errand.as_ref().is_some_and(|e| e.on == Business::Bell)
}

#[test]
fn every_ship_has_a_half_hour_glass_by_the_wheel_and_a_bell_forward() {
    for class in data::load_all() {
        let b = hull::build(&class, 0.0, 0.0, 0.0, 1);
        let (l, s) = (&b.layout, &b.craft.scene);
        for (what, at, by) in [(bells::THINGS[0], l.glass, l.wheel), (bells::THINGS[1], l.bell, l.masts[0])] {
            let here: Vec<&str> = s.things.at(at).map(|(_, t)| s.things.kind_of(t).name.as_str()).collect();
            assert_eq!(here, [what], "{}: at {at:?}", class.key);
            assert!(at.z == l.deck_z && s.world.standable(at) && !s.things.blocks_move(at) && at.dist2d(by) <= 4, "{}: her {what} is at {at:?}", class.key);
            let posts = l.waist.iter().chain(&l.topmen).chain(&l.officers).chain(&l.marines).chain([&l.captain, &l.helm, &l.scuttlebutt, &l.tub]).chain(l.guns.iter().flat_map(|g| &g.crew));
            assert!(!posts.into_iter().any(|p| *p == at) || class.key == "gunboat_24", "{}: her {what} is where somebody stands", class.key);
        }
        assert!(l.bell.y < l.glass.y, "{}: the bell is forward of the glass", class.key);
    }
}

#[test]
fn a_boy_goes_forward_strikes_the_bell_as_the_glass_is_turned_and_goes_back() {
    // A sloop at twenty-seven minutes past ten, the starboard watch on deck.
    let mut a = Alone::new("sloop_18", 10.45, 0.5);
    a.run(1.5);
    assert!(a.ringer().is_none() && a.s.bell.times == 0 && bells::last_struck(&a.s) == 4, "two hours are gone of the forenoon watch");
    a.run(1.0);
    let i = a.ringer().expect("somebody has gone forward");
    let (p, bell) = (&a.s.people[i], a.s.layout.bell);
    assert!(p.role == Role::Boy && p.starboard_watch && a.s.people.iter().filter(|p| off_to_the_bell(p)).count() == 1, "{:?}", p.role);
    let was_at = a.s.station_of(p, false).unwrap();
    // He is by it before the glass has run out.
    a.run(0.45);
    assert!(a.s.pos_of(&a.s.people[i]).unwrap().dist2d(bell) <= 1 && a.s.bell.times == 0 && bells::to_run(&a.s).unwrap() <= 4.0);
    // It is turned, by the quartermaster, and he strikes five bells: two, two and one.
    while a.s.bell.times == 0 {
        a.tick();
    }
    assert!((a.now() - 10.5 * H - a.secs).abs() < 0.01, "on the half hour");
    let him = format!("{}, ship's boy", a.s.people[i].name());
    assert_eq!(a.s.bell.struck_by.as_deref(), Some(him.as_str()));
    assert!(a.s.bell.turned_by.as_ref().is_some_and(|w| w.ends_with(", quartermaster")), "{:?}", a.s.bell.turned_by);
    assert!(bells::last_struck(&a.s) == 5 && bells::to_run(&a.s).unwrap() > 1799.0);
    let mut heard = vec![bells::striking(&a.s)];
    while let Some(n) = heard.last().copied().flatten() {
        assert!(n <= 5 && off_to_the_bell(&a.s.people[i]), "he stands by it until he has done");
        a.tick();
        heard.push(bells::striking(&a.s));
    }
    let heard: Vec<u8> = heard.into_iter().flatten().collect();
    assert!((1..=5).all(|n| heard.contains(&n)) && heard.windows(2).all(|w| w[0] <= w[1]), "{heard:?}");
    // And back to his place, and to what he was about.
    a.run(1.0);
    assert!(a.ringer().is_none() && a.s.pos_of(&a.s.people[i]).unwrap().dist2d(was_at) <= 2, "back in the waist");
    // Nothing is said of it: it is no change of the watch.
    assert!(a.s.notes.iter().all(|n| !n.text.contains("bell")), "{:?}", a.s.notes);
}

/// Two days aboard from ten in the forenoon, at twice the game's seconds to a tick.
fn two_days_aboard(class: &str) {
    let mut a = Alone::new(class, 10.0, 1.0);
    let rum = a.s.stores.left(Goods::Rum);
    let (mut hungriest, mut most_tired, mut nights) = (0.0f32, 0.0f32, Vec::new());
    // A quarter of an hour after each half hour, 96 times over.
    a.run(15.0);
    for k in 0..96 {
        let (now, watch) = (a.now(), bells::watch_at(a.now()).1);
        assert_eq!(a.s.bell.times, k, "a bell every half hour, at {:.2}", now / H);
        let into = now.rem_euclid(24.0 * H) / H - watch.from;
        let struck = if into > 0.5 { watch.bells[(into * 2.0) as usize - 1] } else if watch.from == 18.0 { 4 } else { 8 };
        assert_eq!(bells::last_struck(&a.s), struck, "at {:.2}", now / H);
        assert!(k == 0 || a.s.bell.turned_by.as_ref().is_some_and(|w| w.ends_with(", quartermaster")), "at {:.2}, by {:?}", now / H, a.s.bell.turned_by);
        // While no meal is on, the watch whose turn it is has the deck, and the other is in its hammocks.
        if a.s.mess.at_table().is_none() {
            let up = starboard_has_the_deck(now);
            assert_eq!(a.s.starboard_on_deck(), up);
            let ((on, _, all), (_, abed, others)) = (a.where_are(up), a.where_are(!up));
            assert!(on * 10 >= all * 9 && abed * 10 >= others * 8, "at {:.2}: {on} of {all} of the watch are on deck, and {abed} of {others} of the other asleep", now / H);
        }
        if watch.name == "middle watch" && into < 0.5 {
            nights.push(starboard_has_the_deck(now));
        }
        for p in a.s.people.iter().filter(|p| !p.role.always_on_deck()) {
            let n = &a.s.craft.scene.life.get(p.thing.unwrap()).unwrap().needs;
            (hungriest, most_tired) = (hungriest.max(n.hunger), most_tired.max(n.fatigue));
        }
        a.run(30.0);
    }
    // Fourteen changes of the watch are told, and none of the other bells.
    assert_eq!(a.said("bells, and the "), 14, "{:?}", a.s.notes.iter().map(|n| &n.text).collect::<Vec<_>>());
    assert_eq!((a.said("Eight bells, and the "), a.said("Four bells, and the last dog watch: the ")), (12, 2));
    assert_eq!((a.said("Four bells, and the last dog watch: the larboard watch has the deck."), a.said("Four bells, and the last dog watch: the starboard watch has the deck.")), (1, 1), "the one today and the other tomorrow");
    assert_eq!(nights.len(), 2);
    assert_ne!(nights[0], nights[1], "who had the middle watch one night has the next in his hammock");
    // Six meals and four issues of grog, and nobody hungry or worn out.
    assert_eq!((a.s.mess.served, a.s.mess.missed), (6, 0));
    assert!((rum - a.s.stores.left(Goods::Rum) - 4.0 * TOT * a.s.people.len() as f32).abs() < 0.1);
    assert!(a.s.people.iter().all(|p| p.ate.is_some_and(|x| x.share >= 1.0) && a.s.alive(p)));
    assert!(hungriest < 0.7 && most_tired < 0.35, "hunger reached {hungriest:.2} and weariness {most_tired:.2}");
}

#[test]
fn two_days_in_a_cutter_the_watches_change_about_and_everybody_is_fed_and_rested() {
    two_days_aboard("cutter_8");
}

#[test]
fn two_days_in_a_brig_the_watches_change_about_and_everybody_is_fed_and_rested() {
    two_days_aboard("brig_14");
}

#[test]
fn the_two_quartermasters_sleep_turn_about_and_one_of_them_is_always_awake_at_the_wheel() {
    let mut a = Alone::new("brig_14", 10.0, 1.0);
    let two: Vec<usize> = (0..a.s.people.len()).filter(|&i| a.s.people[i].role == Role::Helmsman).collect();
    assert_eq!(two.len(), 2);
    // How each of them is: asleep, and at the wheel.
    let how = |a: &Alone, i: usize| {
        let (p, helm) = (&a.s.people[i], a.s.layout.helm);
        let at = a.s.pos_of(p).unwrap();
        (a.s.craft.scene.life.get(p.thing.unwrap()).unwrap().mind.asleep, at.z == helm.z && at.dist2d(helm) <= 1)
    };
    let (mut slept, mut left) = ([0u32; 2], 0);
    for s in 0..2 * 86400 {
        a.tick();
        let both = [how(&a, two[0]), how(&a, two[1])];
        // (They may be a minute getting there as the game begins.)
        left += (s > 60 && !both.iter().any(|&(asleep, there)| there && !asleep)) as u32;
        (0..2).for_each(|k| slept[k] += both[k].0 as u32);
    }
    assert!(left <= 10, "nobody was awake at the wheel for {left} s in two days");
    assert!(slept.iter().all(|&s| s > 2 * 4 * 3600 && s < 2 * 8 * 3600), "hours of sleep in two days: {:?}", slept.map(|s| s / 3600));
    // The drum in the night brings them both to it, and nobody goes below for a sleep while it lasts.
    while !two.iter().any(|&i| a.s.people[i].errand.as_ref().is_some_and(|e| e.on == Business::Sleep) && how(&a, i).0) {
        a.tick();
    }
    a.s.orders.quarters = true;
    a.run(3.0);
    assert!(two.iter().all(|&i| how(&a, i) == (false, true) && a.s.people[i].errand.is_none()));
    let tired = |a: &mut Alone, i: usize, how: f32| a.s.craft.scene.life.get_mut(a.s.people[i].thing.unwrap()).unwrap().needs.fatigue = how;
    tired(&mut a, two[0], 0.6);
    a.run(1.0);
    assert!(a.s.people[two[0]].errand.is_none());
    // Stood down, the tired one goes; and if the other falls he is called up again at once.
    a.s.orders.quarters = false;
    a.run(3.0);
    assert!(a.s.people[two[0]].errand.as_ref().is_some_and(|e| e.on == Business::Sleep) && how(&a, two[1]) == (false, true));
    let id = a.s.people[two[1]].thing.unwrap();
    a.s.craft.scene.life.get_mut(id).unwrap().alive = false;
    a.run(3.0);
    assert!(a.s.people[two[0]].errand.is_none() && how(&a, two[0]) == (false, true), "he has it alone now");
}

#[test]
fn at_quarters_the_bell_is_struck_and_no_watch_is_relieved() {
    // A brig cleared for action at one minute to four: the larboard watch had the deck.
    let mut a = Alone::new("brig_14", 15.95, 0.5);
    a.run(1.0);
    a.s.orders.quarters = true;
    a.run(6.0);
    assert!(a.s.bell.times == 1 && bells::last_struck(&a.s) == 8 && a.s.bell.struck_by.is_some());
    assert_eq!(a.said("bells, and the"), 0, "nobody is relieved, so nothing is said");
    assert!(a.s.people.iter().all(|p| p.errand.is_none()), "and nobody leaves his gun for it");
    let at_station = |a: &Alone| a.s.people.iter().filter(|p| matches!((a.s.pos_of(p), a.s.station_of(p, true)), (Some(at), Some(post)) if at.z == post.z && at.dist2d(post) <= 1)).count();
    assert!(at_station(&a) >= 70, "{}", at_station(&a));
    assert!(screen::watch_line(&a.s).starts_with("First dog watch, all at quarters   eight bells  oo oo oo oo"), "{}", screen::watch_line(&a.s));
    // They stand down, and it is the starboard watch's turn on deck.
    a.s.orders.quarters = false;
    a.run(6.0);
    let (up, below) = (a.where_are(true), a.where_are(false));
    assert!(up.0 * 10 >= up.2 * 9 && below.1 * 10 >= below.2 * 8, "{up:?}, {below:?}");
    // The drum when a hand has gone forward to the bell: he is at his station when it is struck, by another.
    let mut a = Alone::new("brig_14", 10.48, 0.5);
    a.run(0.7);
    let i = a.ringer().expect("off to the bell");
    a.s.orders.quarters = true;
    a.run(3.0);
    assert!(a.ringer().is_none() && a.s.bell.times == 1);
    let (p, post) = (&a.s.people[i], a.s.station_of(&a.s.people[i], true).unwrap());
    assert!(a.s.pos_of(p).unwrap().dist2d(post) <= 1, "he is at quarters, and does not go back to the bell or the waist");
}

#[test]
fn with_nobody_left_by_the_wheel_the_glass_runs_out_and_no_bell_is_struck() {
    let mut a = Alone::new("brig_14", 10.4, 0.5);
    a.s.orders.quarters = true;
    a.run(5.8);
    // A broadside sweeps the quarterdeck: nobody within half a dozen cells of the wheel is left alive but you.
    let (glass, mut swept) = (a.s.layout.glass, 0);
    for i in 1..a.s.people.len() {
        if a.s.pos_of(&a.s.people[i]).is_some_and(|at| at.z == glass.z && at.dist2d(glass) <= 6) {
            let id = a.s.people[i].thing.unwrap();
            a.s.craft.scene.life.get_mut(id).unwrap().alive = false;
            swept += 1;
        }
    }
    assert!(swept > 3 && a.s.pos_of(a.s.captain()).unwrap().dist2d(glass) <= 4, "{swept} are down, and you are by it");
    a.run(5.0);
    assert!(a.s.bell.times == 0 && bells::to_run(&a.s).is_none() && bells::last_struck(&a.s) == 4, "it is not for the captain to turn it");
    assert_eq!(a.said("The half-hour glass has run out, and there is nobody by it to turn it."), 1, "and it is said once");
    assert!(screen::watch_line(&a.s).ends_with("four bells  oo oo .. ..   the glass has run out"), "{}", screen::watch_line(&a.s));
    let look = |a: &Alone| bells::look(&a.s, glass).unwrap().0;
    assert_eq!(look(&a), "half-hour glass: run out, and nobody has turned it; turned at 10:00");
    // Somebody comes aft to the wheel; he turns it, late, and five bells are struck.
    let id = a.s.people.iter().find(|p| p.role == Role::Topman && a.s.alive(p)).and_then(|p| p.thing).unwrap();
    a.s.craft.scene.things.move_to(id, a.s.layout.helm);
    a.run(0.2);
    assert!(a.s.bell.times == 1 && bells::last_struck(&a.s) == 5 && bells::to_run(&a.s).is_some());
    assert!(look(&a).contains(" to run; turned at 10:30 by ") && look(&a).ends_with(", topman"), "{}", look(&a));
}

#[test]
fn a_meal_that_runs_over_a_change_of_the_watch_is_finished_first() {
    // At quarters from before noon until ten minutes to four: they dine late, the watch below first.
    let mut a = Alone::new("brig_14", 11.98, 0.5);
    a.s.orders.quarters = true;
    a.run(2.0);
    a.s.craft.scene.clock.skip(15.84 * H - a.now());
    a.run(0.5);
    a.s.orders.quarters = false;
    a.run(15.0);
    // At four it is the starboard watch's turn on deck, but they are at table.
    let on = a.s.mess.at_table().expect("at dinner").clone();
    assert!(on.starboard && !on.second && a.now() > 16.0 * H && starboard_has_the_deck(a.now()) && !a.s.starboard_on_deck());
    assert_eq!((a.said("Eight bells, and the first dog watch."), a.said("has the deck.")), (1, 0));
    assert!(screen::watch_line(&a.s).starts_with("First dog watch, larboard on deck"));
    a.run(46.0);
    assert!(a.s.mess.at_table().is_none() && a.s.mess.served == 1);
    a.run(4.0);
    let (up, below) = (a.where_are(true), a.where_are(false));
    assert!(a.now() < 17.0 * H, "supper is not yet");
    assert!(up.0 * 10 >= up.2 * 9 && below.1 * 10 >= below.2 * 8, "then the starboard watch has the deck: {up:?}, {below:?}");
}

#[test]
fn every_ship_keeps_the_same_time_and_the_log_has_only_the_change_of_your_watch() {
    let mut g = Game::new_at(Scenario::Action, 1805, 15.0 + 29.0 / 60.0);
    g.ships[1].craft.x = g.ships[0].craft.x + 7400.0;
    g.ships[0].orders.sail = 0.0;
    let run = |g: &mut Game, minutes: f64| {
        for _ in 0..(minutes * 60.0 / SECS) as usize {
            g.tick();
        }
    };
    let said = |g: &Game| g.log.lines.iter().filter(|l| l.0.contains("bells") || l.0.contains("watch has the deck")).map(|l| l.0.clone()).collect::<Vec<_>>();
    run(&mut g, 2.0);
    assert!(g.ships.iter().all(|s| s.bell.times == 1 && bells::last_struck(s) == 7 && s.bell.struck_by.is_some()), "seven bells in both of them");
    assert!(said(&g).is_empty(), "{:?}", said(&g));
    run(&mut g, 30.0);
    assert!(g.ships.iter().all(|s| s.bell.times == 2 && bells::last_struck(s) == 8));
    assert_eq!(said(&g), ["16:00 Eight bells, and the first dog watch: the starboard watch has the deck."], "yours, and not hers");
}

#[test]
fn the_strip_has_the_watch_the_bells_and_the_glass_at_every_hour_and_width() {
    let mut a = Alone::new("brig_14", 0.0, 1.0);
    // (The sand falling through the neck comes and goes with the seconds.)
    let text = |s: &Ship, w: i32| screen::watch_row(s, w).into_iter().map(|p| p.0).collect::<String>().replace(">.<", ">:<");
    let at = |a: &mut Alone, hour: f64| {
        a.s.craft.scene.clock = Clock::new(1.0, hour);
        (a.s.bell, a.s.mess) = Default::default();
        a.tick();
    };
    let mut show = |hour: f64, w: i32| {
        at(&mut a, hour);
        text(&a.s, w)
    };
    assert_eq!(show(10.8, 89), "Forenoon watch, starboard on deck   five bells  oo oo o. ..   (    :::>:<   ::::) 12 min");
    assert_eq!(show(13.0, 89), "Afternoon watch, larboard on deck   two bells  oo .. .. ..   (::::::::>:<        ) 30 min");
    assert_eq!(show(17.99, 89), "First dog watch, starboard on deck   three bells  oo o.   (         :>:< :::::::::) 35 s");
    assert_eq!(show(18.2, 80), "Last dog watch, larboard on deck   four bells  oo oo   glass 18 min");
    assert_eq!(show(20.2, 59), "First watch, starboard  eight bells oo oo oo oo  18 min");
    let names: Vec<String> = WATCHES.iter().map(|w| show(w.from + 0.3, 89)).collect();
    assert!(names.iter().zip(&WATCHES).all(|(row, w)| row.to_lowercase().starts_with(w.name)), "{names:?}");
    // It is not cut off, in a window of a hundred and twenty columns or any wider, at quarters or not.
    for quarters in [false, true] {
        a.s.orders.quarters = quarters;
        for k in 0..48 {
            let hour = 0.5 * k as f64 + 0.01;
            at(&mut a, hour);
            for w in 59..=130 {
                let row = text(&a.s, w);
                assert!(row.chars().count() as i32 <= w && row.ends_with(" 30 min"), "{w} cells at {hour}: {row}");
                assert!(row.contains(">") == (w >= 82) && row.contains("quarters") == quarters, "{w}: {row}");
            }
        }
    }
}

#[test]
fn the_strip_strikes_the_bell_stroke_by_stroke() {
    // The dinner demo opens a minute and a half before noon.
    let (mut g, _ui) = setup(Demo::Dinner, 1805);
    let line = |g: &Game| screen::watch_line(g.you());
    assert!(line(&g).starts_with("Forenoon watch, starboard on deck   seven bells  oo oo oo o.   (         :>") && line(&g).ends_with(" 2 min"), "{}", line(&g));
    let mut rows: Vec<String> = Vec::new();
    for _ in 0..(105.0 / SECS) as usize {
        g.tick();
        let l = line(&g);
        assert!(!l.contains("run out"), "at {}: {l}", g.time);
        let lit = l[..l.find("  (").unwrap()].trim().to_string();
        if rows.last() != Some(&lit) {
            rows.push(lit);
        }
    }
    let eight = |b: &str| format!("Afternoon watch, larboard on deck   eight bells  {b}");
    // (On the very stroke of noon the last bell heard is still the seventh.)
    let noon = rows.iter().position(|r| *r == eight("o. .. .. ..")).expect("struck");
    assert_eq!(rows[0], "Forenoon watch, starboard on deck   seven bells  oo oo oo o.");
    assert_eq!(rows[noon..], ["o. .. .. ..", "oo .. .. ..", "oo o. .. ..", "oo oo .. ..", "oo oo o. ..", "oo oo oo ..", "oo oo oo o.", "oo oo oo oo"].map(eight), "{rows:?}");
}

#[test]
fn the_bell_shines_out_on_deck_as_it_is_struck_with_nobody_in_front_of_it() {
    let brig = data::load_all().iter().position(|c| c.key == "brig_14").unwrap();
    for parallax in [false, true] {
        let mut g = Game::new_at(Scenario::FreeSailing(brig), 1805, 10.0 + 29.0 / 60.0);
        let mut ui = Ui::new(&g);
        if parallax {
            ui.toggle_parallax();
        }
        // Everything in the ship pane that reads as a bell, with what is behind it.
        let mut seen = |g: &Game, level: i32| -> Vec<Rgb> {
            let mut f = Frame::new(180, 56);
            ui.level = level;
            screen::draw(&mut f, g, &mut ui);
            let r = ui.pane;
            (r.y..r.bottom()).flat_map(|y| (r.x..r.right()).map(move |x| (x, y))).map(|(x, y)| f.get(x, y)).filter(|c| c.ch == 'A').map(|c| c.bg).collect()
        };
        let aside = |g: &mut Game| {
            let (bell, scene) = (g.ships[0].layout.bell, &mut g.ships[0].craft.scene);
            let there: Vec<ThingId> = scene.things.at(bell).map(|(id, _)| id).filter(|&id| scene.life.get(id).is_some()).collect();
            there.into_iter().for_each(|id| scene.things.move_to(id, bell.offset(1, 0, 0)));
        };
        g.tick();
        aside(&mut g);
        let deck = g.ships[0].layout.deck_z;
        let quiet = seen(&g, deck);
        assert_eq!(quiet.len(), 1, "her bell is to be seen on deck");
        while g.ships[0].bell.times == 0 {
            g.tick();
        }
        let mut lit = Vec::new();
        while bells::striking(g.you()).is_some() {
            aside(&mut g);
            lit.extend(seen(&g, deck));
            assert!(seen(&g, deck - 1).is_empty(), "nor is it seen from below");
            g.tick();
        }
        assert!(lit.len() >= 10 && lit.iter().all(|&bg| bg != quiet[0] && bg.0 > 200), "{lit:?}");
        assert!(lit.windows(2).filter(|w| w[0] != w[1]).count() >= 4, "stroke by stroke: {lit:?}");
        aside(&mut g);
        assert_eq!(seen(&g, deck), quiet, "and then it is as it was");
    }
}

#[test]
fn the_panels_and_the_look_cursor_tell_of_the_watch_and_the_glass() {
    let (mut g, mut ui) = setup(Demo::Crew, 1805);
    for _ in 0..(30.0 / SECS) as usize {
        g.tick();
    }
    // ORDERS has it whole.
    ui.panel = Panel::Orders;
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, &g, &mut ui);
    assert!(f.to_text().contains("Quarters: stood down; starboard on deck until eight bells (12:00), larboard below "), "{}", f.to_text());
    let you = g.you();
    let look = |g: &Game, at: Pos| screen::look_at(g, at).into_iter().map(|l| l.0).collect::<Vec<_>>();
    // (Turned before the game began, by nobody in particular.)
    let glass = look(&g, you.layout.glass);
    assert!(glass.contains(&"half-hour glass: 3 min to run; turned at 11:30".to_string()) && !glass.contains(&"half-hour glass".to_string()), "{glass:?}");
    assert!(look(&g, you.layout.bell).contains(&"ship's bell: seven bells, struck at 11:30".to_string()), "{:?}", look(&g, you.layout.bell));
    let hand = |s: &Ship, starboard: bool| s.people.iter().find(|p| p.starboard_watch == starboard && !p.role.always_on_deck()).unwrap().clone();
    assert_eq!(screen::watch_of(you, &hand(you, true)), "starboard watch, on deck until 12:00");
    assert_eq!(screen::watch_of(you, &hand(you, false)), "larboard watch, below until 12:00");
    assert_eq!(screen::watch_of(you, you.captain()), "on deck in both watches");
    let quartermaster = you.people.iter().find(|p| p.role == Role::Helmsman).unwrap();
    assert_eq!(screen::watch_of(you, quartermaster), "has the wheel turn about, day and night");
    // At noon it changes; and while they dine the sheet says no more than his watch.
    for _ in 0..(180.0 / SECS) as usize {
        g.tick();
    }
    let you = g.you();
    let bell = look(&g, you.layout.bell);
    // (By a topman: of her two hundred and eighty people the boys are among those who are not embarked.)
    assert!(bell.iter().any(|l| l.starts_with("ship's bell: eight bells, struck at 12:00 by ") && l.ends_with(", topman")), "{bell:?}");
    assert_eq!(screen::watch_of(you, &hand(you, true)), "starboard watch");
}
