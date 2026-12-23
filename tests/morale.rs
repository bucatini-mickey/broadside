//! A ship's morale: what each of her people feels, added up, and told of on the SHIP panel (PSY-06); and
//! captains who break off by it (CAP-09). (What the men feel, and why, is tested in `tests/mood.rs` and
//! `tests/tidings.rs`.)

use broadside::ai::{hurt, Captain, Mission};
use broadside::board;
use broadside::data;
use broadside::game::{Game, Scenario, SECS};
use broadside::mess;
use broadside::mood::{Event, Feeling, Mood, NATURES};
use broadside::screen::{self, Panel, Ui};
use broadside::ship::{Fire, Prize, Ship};
use broadside::signals::{Addressee, Request};
use tachyon::lang::Culture;
use tachyon::prelude::*;
use tachyon::sea::{Sea, SeaSettings};

/// A brig by herself in a flat calm from an hour of the day, stepped without the sea, a second at a time.
struct Alone {
    s: Ship,
    sea: Sea,
}

impl Alone {
    fn new(hour: f64) -> Alone {
        let mut s = Ship::new(0, &data::load("brig_14").unwrap(), &Culture::new(5), 0, 0.0, 0.0, 0.0, 9, 220, true);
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
}

/// All of a ship's people feel just this, and nothing else.
fn all_feel(s: &mut Ship, what: &[(Feeling, f32, Event)]) {
    for p in &mut s.people {
        p.mood = Mood::default();
        what.iter().for_each(|&(f, much, why)| p.mood.feel(f, much, why));
    }
}

const PROUD: [(Feeling, f32, Event); 1] = [(Feeling::Pride, 0.3, Event::ShotHome)];
const GRIEVED: [(Feeling, f32, Event); 1] = [(Feeling::Grief, 0.36, Event::MateKilled)];

// ------------------------------------------------------------ made of her men

#[test]
fn her_morale_is_what_each_of_her_men_feels_and_nothing_else() {
    let mut a = Alone::new(10.0);
    let n = a.s.people.len();
    let m = a.s.morale();
    assert_eq!((m.men, m.spirits, m.good, m.low, m.word(), m.told()), (n, 0.0, 0, 0, "steady", vec![]), "nothing has happened to anybody");
    // A third of them grieve, two in five are proud, and the rest feel too little for anybody to notice.
    let of = |i: usize| i * 15 / n;
    for (i, p) in a.s.people.iter_mut().enumerate() {
        match of(i) {
            0..=4 => p.mood.feel(Feeling::Grief, 0.3, if i % 5 == 0 { Event::MateHurt } else { Event::MateKilled }),
            5..=10 => p.mood.feel(Feeling::Pride, 0.6, Event::ShotHome),
            _ => p.mood.feel(Feeling::Fear, 0.04, Event::Gunfire),
        }
    }
    let count = |from: usize, to: usize| (0..n).filter(|&i| (from..=to).contains(&of(i))).count();
    let (sad, proud, rest) = (count(0, 4), count(5, 10), count(11, 14));
    let m = a.s.morale();
    let mean = a.s.people.iter().map(|p| p.mood.spirits()).sum::<f32>() / n as f32;
    assert!((m.spirits - mean).abs() < 1e-6 && m.spirits == a.s.spirits());
    assert!((mean - (0.2 * proud as f32 - 0.1 * sad as f32 - 0.04 / 3.0 * rest as f32) / n as f32).abs() < 1e-5);
    assert_eq!((m.men, m.good, m.low), (n, proud, sad));
    assert_eq!(m.told(), [(Feeling::Pride, proud, "our shot striking home"), (Feeling::Grief, sad, "a shipmate killed")], "the commonest first, and what most of them put it down to");
    // One man cheers up, and it is the better by his share of it and no more.
    a.s.people[n - 1].mood.feel(Feeling::Contentment, 0.6, Event::Grog);
    assert!((a.s.spirits() - mean - 0.2 / n as f32).abs() < 1e-6);
    // And there is no other number behind it: they forget it all, and it is gone.
    all_feel(&mut a.s, &[]);
    assert_eq!(a.s.spirits(), 0.0);
}

#[test]
fn only_her_own_people_who_are_aboard_and_in_their_senses_are_counted() {
    let mut a = Alone::new(10.0);
    let n = a.s.people.len();
    all_feel(&mut a.s, &PROUD);
    let grieve = |a: &mut Alone, i: usize| a.s.people[i].mood.feel(Feeling::Grief, 1.0, Event::MateKilled);
    let creature = |a: &mut Alone, i: usize, change: fn(&mut tachyon::life::Creature)| change(a.s.craft.scene.life.get_mut(a.s.people[i].thing.unwrap()).unwrap());
    // One is dead, one is senseless, one is a boarder of another ship's, and one is away on her deck.
    (20..24).for_each(|i| grieve(&mut a, i));
    let with_them = a.s.morale();
    assert_eq!((with_them.men, with_them.low), (n, 4));
    creature(&mut a, 20, |c| c.alive = false);
    creature(&mut a, 21, |c| c.out = true);
    a.s.people[22].home = Some(1);
    a.s.people[23].crossed = Some(1);
    let m = a.s.morale();
    assert_eq!((m.men, m.good, m.low), (n - 4, n - 4, 0));
    assert!((m.spirits - 0.1).abs() < 1e-5 && (a.s.spirits() - 0.1).abs() < 1e-5);
    // Taken, her people are the prize crew's few hands, whatever the prisoners feel.
    a.s.prize = Some(Prize { captor: 1, crew: vec![30, 31, 20], taken: 0.0 });
    grieve(&mut a, 40);
    assert_eq!((a.s.morale().men, a.s.morale().low), (2, 0), "two of the three, for one is dead");
    // A ship with nobody left on his feet has none, and nothing is divided by nought.
    a.s.prize = Some(Prize { captor: 1, crew: vec![20, 21], taken: 0.0 });
    assert!(a.s.morale().men == 0 && a.s.spirits() == 0.0);
    assert_eq!(screen::morale_report(&a.s.morale(), 60).0, "Morale: none, for nobody is on his feet");
}

#[test]
fn what_befalls_them_moves_it_and_it_comes_round_as_they_do() {
    // A minute of heavy fire, and she says nothing to it.
    let mut a = Alone::new(10.0);
    let (x, y) = (a.s.craft.x, a.s.craft.y);
    for _ in 0..12 {
        a.s.hear_bang(x, y, 1.5);
        a.run(4);
    }
    let m = a.s.morale();
    assert!(m.spirits < -0.06 && m.low > m.men / 2 && matches!(m.word(), "low" | "very low"), "{m:?}");
    assert_eq!((m.told()[0].0, m.told()[0].2), (Feeling::Fear, "gunfire"));
    // It is the timid who drag it down: the brave are not two thirds as low.
    let of = |brave: bool| {
        let v: Vec<f32> = a.s.people.iter().filter(|p| if brave { p.bravery > 0.65 } else { p.bravery < 0.35 }).map(|p| p.mood.spirits()).collect();
        v.iter().sum::<f32>() / v.len() as f32
    };
    assert!(of(true) > 0.6 * of(false), "the brave {:.3}, the timid {:.3}", of(true), of(false));
    // Five quiet minutes, and they are steady again.
    a.run(300);
    assert!((-0.02..=0.0).contains(&a.s.spirits()) && a.s.morale().low == 0, "{:.3}", a.s.spirits());
    // Dinner and grog do them good, and that wears off too.
    let mut b = Alone::new(11.99);
    b.run(60 * 62);
    let dined = b.s.morale();
    assert!(dined.spirits > 0.04 && dined.good > 15 && dined.low == 0 && dined.told()[0].0 == Feeling::Contentment, "{dined:?}");
    b.run(3600 * 2);
    assert!(b.s.spirits() < 0.3 * dined.spirits);
}

#[test]
fn in_a_fight_the_ship_that_hits_and_is_not_hit_has_the_better_of_it() {
    // Two brigs lying two cables apart: one fires into the other, whose guns are gone.
    let mut g = Game::new(Scenario::Action, 5);
    g.captains[1] = None;
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.ships[0].orders.quarters = true;
    g.ships[0].orders.target = Some(1);
    g.ships[0].orders.fire = Fire::AtWill;
    g.ships[1].guns.iter_mut().for_each(|s| s.disabled = true);
    for _ in 0..(480.0 / SECS) as usize {
        for (i, s) in g.ships.iter_mut().enumerate() {
            (s.orders.sail, s.orders.course, s.set) = (0.0, None, 0.0);
            (s.craft.x, s.craft.y, s.craft.vx, s.craft.vy, s.craft.heading, s.craft.yaw_rate) = (x + 300.0 * i as f32, y, 0.0, 0.0, 0.0, 0.0);
        }
        g.tick();
    }
    let (us, them) = (g.ships[0].morale(), g.ships[1].morale());
    assert!(g.ships[1].craft.holes.len() + g.ships[1].muster().1 > 3, "she was hit");
    assert!(us.spirits > 0.06 && us.good > us.men / 2 && us.told()[0].0 == Feeling::Pride, "{us:?}");
    assert!(them.spirits < 0.0 && them.good == 0 && !NATURES[them.told()[0].0 as usize].good, "{them:?}");
}

// ------------------------------------------------------------ the SHIP panel

fn ship_panel(g: &Game) -> (Frame, String) {
    let mut ui = Ui::new(g);
    ui.panel = Panel::Ship;
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, g, &mut ui);
    let text = f.to_text();
    (f, text)
}

#[test]
fn the_ship_panel_tells_of_each_ships_morale_and_what_it_is_made_of() {
    let mut g = Game::new(Scenario::Action, 5);
    let n = g.ships[0].people.len();
    let (_, text) = ship_panel(&g);
    let calm = format!("Morale: steady. Of the {n} on their feet none are in good spirits, none in low.");
    assert_eq!(text.matches(&calm).count(), 2, "both ships, and nothing has happened yet:\n{text}");
    assert_eq!(text.matches("nothing much on their minds").count(), 2);
    // Two thirds of yours grieve for a man killed, the rest are proud; hers are all proud.
    for (i, p) in g.ships[0].people.iter_mut().enumerate() {
        if i % 3 < 2 { p.mood.feel(Feeling::Grief, 0.6, Event::MateKilled) } else { p.mood.feel(Feeling::Pride, 0.3, Event::Broadside) }
    }
    all_feel(&mut g.ships[1], &[(Feeling::Pride, 0.6, Event::ShotHome)]);
    let (sad, proud) = ((0..n).filter(|i| i % 3 < 2).count(), (0..n).filter(|i| i % 3 == 2).count());
    let (f, text) = ship_panel(&g);
    let line = |what: &str| text.lines().position(|l| l.contains(what)).unwrap_or_else(|| panic!("no {what:?} in\n{text}"));
    let yours = line(&format!("Morale: low. Of the {n} on their feet {proud} are in good spirits, {sad} in low."));
    let hers = line(&format!("Morale: high. Of the {n} on their feet {n} are in good spirits, none in low."));
    assert!(line("Yours: the ") < yours && yours < hers && line(&g.ships[1].name) < hers, "each under her own name");
    assert_eq!(line(&format!("grief {sad} (a shipmate killed), pride {proud} (our own guns)")), yours + 1);
    assert_eq!(line(&format!("pride {n} (our shot striking home)")), hers + 1);
    // Under it her people stand in a row, each man in the colour of what is uppermost in him.
    let row = |y: usize| -> Vec<Rgb> { (0..180).filter(|&x| f.get(x, y as i32).ch == '=').map(|x| f.get(x, y as i32).fg).collect() };
    let of = |v: &[Rgb], what: Feeling| v.iter().filter(|c| **c == what.nature().colour).count();
    let (us, them) = (row(yours + 1), row(hers + 1));
    assert_eq!((us.len(), of(&us, Feeling::Grief), of(&us, Feeling::Pride)), (24, 16, 8), "of four and twenty, two thirds and one");
    assert_eq!((them.len(), of(&them, Feeling::Pride)), (24, 24));
    assert_eq!(us[0], Feeling::Grief.nature().colour, "what weighs on them from the left");
    // In a narrow window it is said in fewer words.
    let m = g.ships[0].morale();
    assert_eq!(screen::morale_report(&m, 70), (format!("Morale: low; {proud} of {n} in good spirits, {sad} in low"), format!("grief {sad} (a shipmate killed), pride {proud}")));
    assert_eq!(screen::morale_report(&m, 40).1, format!("grief {sad}, pride {proud}"));
}

#[test]
fn with_more_ships_than_the_panel_holds_they_are_closed_up_and_then_told_in_a_line() {
    // Three ships go in once there is nothing between them, each with her people in a row.
    let (_, text) = ship_panel(&Game::new(Scenario::Odds, 5));
    assert_eq!((text.matches("on their feet").count(), text.matches("nothing much on their minds").count()), (3, 3), "{text}");
    // Five do not: yours is told in full, and the others in a line, as many as there is room for.
    let mut g = Game::new(Scenario::Squadron, 5);
    all_feel(&mut g.ships[1], &GRIEVED);
    let (_, text) = ship_panel(&g);
    let shown: Vec<&str> = text.lines().filter(|l| l.contains("Morale: ")).collect();
    assert!(shown.len() >= 3 && text.matches("on their feet").count() == 1, "yours, and two more at the least:\n{text}");
    let n = g.ships[1].people.len();
    assert!(shown[0].contains("none in low.") && shown[1].contains(&format!("Morale: low; 0 of {n} in good spirits, {n} in low: grief {n}")), "{shown:#?}");
}

// ------------------------------------------------------------ captains break off by it

#[test]
fn the_lower_her_peoples_spirits_the_less_he_will_see_her_hurt() {
    let g = Game::new(Scenario::Action, 5);
    let stands = |heart: f32, caution: f32, discipline: f32| {
        let mut c = Captain::from(&g.ships[1].people[0]);
        (c.heart, c.caution, c.discipline) = (heart, caution, discipline);
        c.stands()
    };
    let at = |heart: f32| stands(heart, 0.6, 0.5);
    // With her people in good spirits it is as it was: 0.55 less 0.3 of his caution.
    assert!((at(0.06) - 0.37).abs() < 1e-5 && at(0.3) == at(0.06));
    // Then less and less, half as much for every 0.1 they fall, down to a tenth: a ship hardly hurt is never given up.
    assert!((at(-0.04) - 0.185).abs() < 1e-4 && at(-0.2) == 0.1 && at(-1.0) == 0.1);
    assert!([0.06, 0.03, 0.0, -0.05, -0.1].windows(2).all(|w| at(w[1]) < 0.95 * at(w[0])));
    // The careful break off sooner than the bold, and the slack sooner than the strict, who hold their people to it.
    assert!(stands(-0.05, 0.8, 0.5) < stands(-0.05, 0.4, 0.5) && stands(-0.05, 0.6, 0.1) < 0.8 * stands(-0.05, 0.6, 0.9));
    assert_eq!(stands(0.06, 0.6, 0.1), stands(0.06, 0.6, 0.9), "whose people do not want holding while they are in good spirits");
}

/// A brig lying to with her guns quiet (0, yours) and, half a mile from her, another under an ordinary captain
/// who looks about him every three seconds (1). All that is the matter with her is that she has not a gun
/// left: a quarter of all that could be (`ai::hurt`).
fn against_a_brig_without_guns() -> Game {
    let mut g = Game::new(Scenario::Action, 5);
    g.ships[1].guns.iter_mut().for_each(|s| s.disabled = true);
    let c = g.captains[1].as_mut().unwrap();
    (c.wit, c.caution, c.discipline, c.aggression) = (1.0, 0.4, 0.5, 0.5);
    g.ships[0].orders.sail = 0.0;
    g.ships[0].set = 0.0;
    g
}

fn captain(g: &Game) -> &Captain {
    g.captains[1].as_ref().unwrap()
}

fn breaks_off(g: &Game) -> bool {
    matches!(captain(g).mission, Mission::Flee(0))
}

fn said(g: &Game, what: &str) -> usize {
    g.log.lines.iter().filter(|(l, _)| l.contains(what)).count()
}

/// Run on, her people feeling just this all the time (or left to themselves), until something is so. How long it took.
fn until(g: &mut Game, secs: f64, feel: Option<&[(Feeling, f32, Event)]>, so: fn(&Game) -> bool) -> Option<f64> {
    for k in 0..(secs / SECS) as usize {
        if so(g) {
            return Some(k as f64 * SECS);
        }
        if let Some(what) = feel {
            all_feel(&mut g.ships[1], what);
        }
        g.tick();
    }
    None
}

#[test]
fn a_captain_whose_people_lose_heart_breaks_off_and_comes_back_when_they_take_it_again() {
    let mut g = against_a_brig_without_guns();
    let gap = |g: &Game| (g.ships[0].craft.x - g.ships[1].craft.x).hypot(g.ships[0].craft.y - g.ships[1].craft.y);
    // Five minutes in good heart: hurt as she is, he fights on.
    assert_eq!(until(&mut g, 300.0, Some(&PROUD), breaks_off), None, "{}", captain(&g).describe());
    let h = hurt(&g.ships[1]);
    assert!((0.24..0.3).contains(&h) && matches!(captain(&g).mission, Mission::Engage(0)), "hurt {h:.2}: {}", captain(&g).describe());
    // They lose heart. She is no worse hurt than she was, and he does not go the moment they do; but he goes.
    let took = until(&mut g, 300.0, Some(&GRIEVED), breaks_off).expect("he never broke off");
    assert!((30.0..150.0).contains(&took), "after {took:.0} s");
    assert!((hurt(&g.ships[1]) - h).abs() < 0.03);
    let off = format!("The {} breaks off the action: her people have lost heart.", g.ships[1].name);
    assert_eq!(said(&g, &off), 1, "{:?}", g.log.lines.iter().map(|l| &l.0).collect::<Vec<_>>());
    assert!(captain(&g).describe().starts_with("breaking off, her people have lost heart; skill"), "{}", captain(&g).describe());
    assert!(ship_panel(&g).1.contains("breaking off, her people have lost heart"));
    // He makes all sail, away from you, and holds to it while they are as they are.
    let (was, sail) = (gap(&g), g.ships[1].orders.sail);
    assert_eq!(until(&mut g, 240.0, Some(&GRIEVED), |g| !breaks_off(g)), None);
    assert!(sail > 0.9 && gap(&g) > was + 300.0, "from {was:.0} m to {:.0}", gap(&g));
    // They take heart, and he comes back.
    until(&mut g, 480.0, Some(&PROUD), |g| !breaks_off(g)).expect("he never came back");
    assert!(matches!(captain(&g).mission, Mission::Engage(0) | Mission::Chase(0)) && captain(&g).enough.is_none());
    assert_eq!((said(&g, &format!("The {} comes back into the action", g.ships[1].name)), said(&g, &off)), (1, 1), "each told once");
}

#[test]
fn he_does_not_go_by_one_broadside() {
    let mut g = against_a_brig_without_guns();
    assert_eq!(until(&mut g, 120.0, Some(&PROUD), breaks_off), None);
    // It strikes home, and there is not a man aboard who is not terrified. It passes off, and he has held on.
    for p in &mut g.ships[1].people {
        p.mood.feel(Feeling::Fear, 0.85, Event::Gunfire);
    }
    assert_eq!(g.ships[1].morale().word(), "very low");
    let held = until(&mut g, 240.0, None, breaks_off);
    assert_eq!(held, None, "{}", captain(&g).describe());
    assert!(g.ships[1].spirits() > 0.0);
    // Nor does one who is given the deck as it strikes (`L`) take that for all there is to know of them.
    for p in &mut g.ships[1].people {
        p.mood.feel(Feeling::Fear, 0.85, Event::Gunfire);
    }
    let fresh = Captain::from(&g.ships[1].people[0]);
    g.captains[1].as_mut().unwrap().heart = fresh.heart;
    assert_eq!(until(&mut g, 15.0, None, breaks_off), None, "{}", captain(&g).describe());
}

#[test]
fn a_sound_ship_is_not_given_up_for_a_fright() {
    let mut g = against_a_brig_without_guns();
    g.ships[1].guns.iter_mut().for_each(|s| s.disabled = false);
    let terror = [(Feeling::Fear, 0.9, Event::Gunfire)];
    assert_eq!(until(&mut g, 600.0, Some(&terror), breaks_off), None, "hurt {:.2}: {}", hurt(&g.ships[1]), captain(&g).describe());
    assert!(captain(&g).heart < -0.25, "though they have been so for ten minutes: {:.2}", captain(&g).heart);
}

#[test]
fn a_ship_badly_hurt_breaks_off_whatever_her_people_feel_and_the_log_says_which_it_was() {
    let mut g = against_a_brig_without_guns();
    g.captains[1].as_mut().unwrap().caution = 1.0;
    // (Under a captain as careful as they come, a quarter is all he will bear.)
    until(&mut g, 60.0, Some(&PROUD), breaks_off).expect("he never broke off");
    assert_eq!(said(&g, &format!("The {} breaks off the action: she is badly hurt.", g.ships[1].name)), 1, "{:?}", g.log.lines.iter().map(|l| &l.0).collect::<Vec<_>>());
    // Nor does he come back for their being in good heart.
    assert_eq!(until(&mut g, 300.0, Some(&PROUD), |g| !breaks_off(g)), None);
}

#[test]
fn what_you_cannot_see_the_log_does_not_tell_you() {
    let mut g = against_a_brig_without_guns();
    // Her people have been losing heart for a while when a deep bank comes down on you both.
    assert_eq!(until(&mut g, 60.0, Some(&PROUD), breaks_off), None);
    assert_eq!(until(&mut g, 20.0, Some(&GRIEVED), breaks_off), None);
    g.lay_fog((g.ships[1].craft.x, g.ships[1].craft.y), -1000.0, 1500.0, 1500.0, 60.0, 60.0);
    until(&mut g, 60.0, Some(&GRIEVED), |g| !g.in_sight(1)).expect("the fog hides her");
    until(&mut g, 300.0, Some(&GRIEVED), breaks_off).expect("he never broke off");
    assert!(!g.in_sight(1) && captain(&g).enough.is_some(), "{}", captain(&g).describe());
    assert_eq!(said(&g, "breaks off the action"), 0);
}

/// A boarding is fought out, whatever they feel in the midst of it; once she is cut free of you he goes.
#[test]
fn fast_alongside_he_fights_it_out_and_breaks_off_when_she_is_clear() {
    let mut g = against_a_brig_without_guns();
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    for (i, s) in g.ships.iter_mut().enumerate() {
        (s.orders.sail, s.orders.course, s.set) = (0.0, None, 0.0);
        (s.craft.x, s.craft.y, s.craft.vx, s.craft.vy, s.craft.heading, s.craft.yaw_rate) = (x + 11.0 * i as f32, y, -0.5 * i as f32, 0.0, 0.0, 0.0);
    }
    until(&mut g, 40.0, Some(&PROUD), |g| !g.fouls.is_empty()).expect("they foul");
    // He has the numbers, and sends his people over; and he does not call them back when those at home lose heart.
    until(&mut g, 120.0, Some(&GRIEVED), |g| board::foreigners(&g.ships[0], 1).len() >= 3).expect("his boarders cross");
    until(&mut g, 480.0, Some(&GRIEVED), |g| g.fouls.is_empty() || captain(g).enough.is_some()).expect("they never part");
    assert!(g.fouls.is_empty() && said(&g, "breaks off the action") == 0, "{}", captain(&g).describe());
    assert!(captain(&g).heart < -0.05, "he has known it for a while: {:.2}", captain(&g).heart);
    until(&mut g, 20.0, Some(&GRIEVED), breaks_off).expect("he never broke off");
}

/// A word of praise in time (No. 12) keeps a consort in the fight whose people were losing heart.
#[test]
fn well_done_keeps_a_wavering_consort_in_action() {
    let consort = |praise: bool| {
        let mut g = Game::new(Scenario::Squadron, 5);
        // The one enemy left lies to, half a mile from her, and does nothing; the consort has no guns left.
        for i in [2, 3, 4] {
            g.captains[i] = None;
            (g.ships[i].orders.sail, g.ships[i].set, g.ships[i].orders.fire) = (0.0, 0.0, Fire::Hold);
        }
        g.ships[4].struck = true;
        g.ships[1].guns.iter_mut().for_each(|s| s.disabled = true);
        let c = g.captains[1].as_mut().unwrap();
        (c.wit, c.caution, c.discipline, c.aggression) = (1.0, 0.4, 0.5, 0.5);
        c.heart = 0.1;
        let (x, y) = (g.ships[1].craft.x, g.ships[1].craft.y);
        (g.ships[3].craft.x, g.ships[3].craft.y) = (x + 650.0, y - 650.0);
        // They were in good heart till now, but they have lost some shipmates. (It wears off by itself.)
        all_feel(&mut g.ships[1], &[(Feeling::Grief, 0.22, Event::MateKilled)]);
        if praise {
            g.ships[0].orders.signal = Some(Request { number: 12, to: Addressee::Ship(1), reply: false });
        }
        let mut off = false;
        for _ in 0..(480.0 / SECS) as usize {
            g.tick();
            off |= g.captains[1].as_ref().unwrap().enough.is_some();
        }
        (off, g)
    };
    let ((off, _), (praised, g)) = (consort(false), consort(true));
    assert!(off, "without it he breaks off");
    assert!(!praised, "with it he holds on: {}", g.captains[1].as_ref().unwrap().describe());
    assert_eq!(said(&g, "company are heartened by the signal"), 1);
}

/// Real fights, start to finish, no hand on anybody's feelings: a sloop that takes on a 74 is beaten off,
/// and the 74, whose people she frightens too, is not.
#[test]
fn the_weaker_ship_breaks_off_and_the_stronger_does_not() {
    let fight = |seed: u64| {
        let mut g = Game::new(Scenario::Action, seed);
        for (i, key) in ["sloop_18", "ship_of_the_line_74"].into_iter().enumerate() {
            let (class, (x, y)) = (data::load(key).unwrap(), (g.ships[0].craft.x, g.ships[0].craft.y));
            let mut s = Ship::new(i, &class, &g.cultures[i], i as u16, x + 345.0 * i as f32, y - 360.0 * i as f32, 0.4, 7919 * seed + i as u64, 130, false);
            s.craft.z = g.sea.tide();
            s.craft.scene.clock = Clock::new(SECS, 10.0);
            s.craft.scene.clock.start_secs = g.time;
            mess::come_aboard(&mut s);
            g.captains[i] = Some(Captain::from(&s.people[0]));
            g.ships[i] = s;
        }
        let mut off = [false; 2];
        for _ in 0..(1080.0 / SECS) as usize {
            g.tick();
            for (o, c) in off.iter_mut().zip(&g.captains) {
                *o |= c.as_ref().unwrap().enough.is_some();
            }
            if g.over.is_some() {
                break;
            }
        }
        off
    };
    let all: Vec<[bool; 2]> = std::thread::scope(|s| (1..=5).map(|seed| s.spawn(move || fight(seed))).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).collect());
    let count = |i: usize| all.iter().filter(|o| o[i]).count();
    assert!(count(0) >= 3, "the sloop broke off in {} of {}", count(0), all.len());
    assert_eq!(count(1), 0, "and the 74 in none");
}
