//! Signals: a hand bends on and hoists them (SIG-02), they are made to one
//! ship or the squadron (SIG-04), made out after a delay set by the range and
//! the lookout (SIG-05), and mean orders to the captains of your own side
//! (SIG-03), for a time his discipline sets (SIG-09); the enemy makes them out
//! and does nothing (SIG-11). The SIGNALS panel makes and shows them (UI-06).

use broadside::ai::{Captain, Mission};
use broadside::crew::{skill_index, Role};
use broadside::game::{Game, Scenario, SECS};
use broadside::mood::{Event, Feeling, Mood};
use broadside::screen::{self, Panel, Ui};
use broadside::signals::{self, Addressee, Request};
use tachyon::prelude::*;
use tachyon::sight::Murk;

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / SECS as f32) as usize {
        g.tick();
    }
}

/// Run on, keeping the last of what ship 0 had flying (a hoist comes down soon after it is answered).
fn run_watching(g: &mut Game, secs: f32) -> Option<signals::Flying> {
    let mut last = None;
    for _ in 0..(secs / SECS as f32) as usize {
        g.tick();
        if let Some(f) = &g.ships[0].flying {
            last = Some(f.clone());
        }
    }
    last
}

fn ask(g: &mut Game, number: u8, to: Addressee) {
    g.ships[0].orders.signal = Some(Request { number, to, reply: false });
}

/// Your sloop (0) with two brigs (1, 2) in company; the two enemy
/// brigs have struck, so nobody fights and the captains are at peace. Every
/// captain thinks every three seconds.
fn squadron(seed: u64) -> Game {
    let mut g = Game::new(Scenario::Squadron, seed);
    for i in [3, 4] {
        g.ships[i].struck = true;
    }
    for c in g.captains.iter_mut().flatten() {
        c.wit = 1.0;
    }
    g
}

fn held(g: &Game, i: usize) -> Option<signals::Signal> {
    g.captains[i].as_ref().and_then(|c| c.held).and_then(|h| signals::by_number(h.number).copied())
}

fn log_has(g: &Game, text: &str) -> bool {
    g.log.lines.iter().any(|(l, _)| l.contains(text))
}

/// Hold every ship still and a given distance apart: ship `a` due west of `b`.
fn moor(g: &mut Game, i: usize, x: f32, y: f32) {
    let s = &mut g.ships[i];
    s.craft.x = x;
    s.craft.y = y;
    s.craft.vx = 0.0;
    s.craft.vy = 0.0;
    s.orders.sail = 0.0;
    s.set = 0.0;
}

// ------------------------------------------------------------ SIG-02

#[test]
fn a_hand_takes_eight_to_twenty_seconds_by_his_seamanship() {
    for seamanship in [0.95f32, 0.05] {
        let mut g = squadron(5);
        for p in g.ships[0].people.iter_mut() {
            p.skills[skill_index("seamanship")] = seamanship;
            p.mood = Mood::default();
        }
        ask(&mut g, 3, Addressee::Squadron);
        g.tick();
        let h = g.ships[0].hoisting.expect("a hand is bending on the flags");
        assert_eq!(g.ships[0].people[h.hand].role, Role::Midshipman, "a midshipman for choice");
        assert!(g.ships[0].flying.is_none() && g.ships[0].orders.signal.is_none());
        let mut secs = SECS as f32;
        while g.ships[0].flying.is_none() && secs < 40.0 {
            g.tick();
            secs += SECS as f32;
        }
        let want = signals::hoist_seconds(seamanship);
        assert!((secs - want).abs() <= 1.0, "seamanship {seamanship}: hoisted in {secs} s, wanted {want:.1}");
        assert!((8.0..=21.0).contains(&secs), "{secs}");
        let f = g.ships[0].flying.as_ref().unwrap();
        assert_eq!((f.request.number, f.request.to), (3, Addressee::Squadron));
    }
    // The men and the log tell of it.
    let mut g = squadron(5);
    ask(&mut g, 3, Addressee::Squadron);
    run(&mut g, 25.0);
    assert!(log_has(&g, "bends on the flags: No. 3, \"Make all sail\"") && log_has(&g, "is flying"), "{:?}", g.log.lines.iter().map(|l| &l.0).collect::<Vec<_>>());
}

#[test]
fn a_man_afraid_is_slower_at_the_halliards() {
    let time = |fear: f32| {
        let mut g = squadron(5);
        for p in g.ships[0].people.iter_mut() {
            p.skills[skill_index("seamanship")] = 0.6;
            p.discipline = 0.0;
            p.mood = Mood::default();
            p.mood.feel(Feeling::Fear, fear, Event::Gunfire);
        }
        g.ships[0].orders.signal = Some(Request { number: 1, to: Addressee::Squadron, reply: false });
        g.tick();
        g.ships[0].hoisting.unwrap().left
    };
    assert!(time(1.0) > time(0.0) + 2.0, "{} vs {}", time(1.0), time(0.0));
}

#[test]
fn if_the_hand_falls_the_next_man_begins_it_again() {
    let mut g = squadron(5);
    for p in g.ships[0].people.iter_mut() {
        p.skills[skill_index("seamanship")] = 0.5;
        p.mood = Mood::default();
    }
    ask(&mut g, 2, Addressee::Squadron);
    run(&mut g, 7.0);
    let first = g.ships[0].hoisting.expect("hoisting").hand;
    assert!(g.ships[0].hoisting.unwrap().left < 8.0);
    let id = g.ships[0].people[first].thing.unwrap();
    g.ships[0].craft.scene.life.get_mut(id).unwrap().alive = false;
    g.tick();
    let next = g.ships[0].hoisting.expect("another hand takes it up");
    assert_ne!(next.hand, first);
    assert!(next.left > signals::hoist_seconds(0.5) - 1.0, "begun again from the start: {:.1} s left", next.left);
    run(&mut g, 20.0);
    assert!(g.ships[0].flying.is_some(), "and it is flown");

    // With nobody fit to do it, it waits.
    let mut g = squadron(5);
    let hands: Vec<_> = (0..g.ships[0].people.len()).filter(|&i| g.ships[0].people[i].role != Role::Captain).filter_map(|i| g.ships[0].people[i].thing).collect();
    for id in hands {
        g.ships[0].craft.scene.life.get_mut(id).unwrap().alive = false;
    }
    ask(&mut g, 2, Addressee::Squadron);
    run(&mut g, 30.0);
    assert!(g.ships[0].hoisting.is_none() && g.ships[0].flying.is_none() && g.ships[0].asked.is_some());
}

#[test]
fn a_ship_that_has_struck_makes_no_signals() {
    let mut g = squadron(5);
    g.ships[0].struck = true;
    ask(&mut g, 3, Addressee::Squadron);
    run(&mut g, 30.0);
    assert!(g.ships[0].hoisting.is_none() && g.ships[0].flying.is_none());
}

// ------------------------------------------------------------ SIG-04

#[test]
fn a_signal_to_one_ship_is_answered_by_that_ship_alone() {
    let mut g = squadron(5);
    ask(&mut g, 3, Addressee::Ship(2));
    let f = run_watching(&mut g, 50.0).expect("it flew");
    assert_eq!(f.answered, vec![2], "ship 2 answered; ship 1 read it, and it was not for her");
    assert!(f.read_by.contains(&1) && f.read_by.contains(&2));
    assert_eq!(held(&g, 2).map(|s| s.number), Some(3));
    assert!(held(&g, 1).is_none(), "the other brig's captain is not held by it");
    assert_eq!(g.ships[2].orders.sail, 1.0);
    assert!(g.ships[1].orders.sail < 0.9);
    assert!(log_has(&g, "has made out your signal"));
}

#[test]
fn a_signal_to_the_squadron_is_answered_by_all_of_it_and_then_comes_down() {
    let mut g = squadron(5);
    ask(&mut g, 3, Addressee::Squadron);
    run(&mut g, 50.0);
    assert_eq!(held(&g, 1).map(|s| s.number), Some(3));
    assert_eq!(held(&g, 2).map(|s| s.number), Some(3));
    run(&mut g, 30.0);
    assert!(g.ships[0].flying.is_none(), "answered by both, the flags come down");
    assert_eq!(g.ships[0].hoists, 1);
}

// ------------------------------------------------------------ SIG-05

/// Seconds from the flags going up until ship 1 has made them out.
fn time_to_read(range: f32, lookout: f32, smoke: bool) -> Option<f32> {
    let mut g = squadron(5);
    g.captains[1] = None;
    let (x, y) = (1000.0, 6500.0);
    moor(&mut g, 0, x, y);
    moor(&mut g, 1, x + range, y);
    moor(&mut g, 2, x, y - 3000.0);
    g.captains[2] = None;
    for p in g.ships[1].people.iter_mut() {
        p.skills[skill_index("lookout")] = lookout;
    }
    ask(&mut g, 4, Addressee::Ship(1));
    let mut up = None;
    for k in 0..(400.0 / SECS) as usize {
        if smoke {
            // A bank of powder smoke between them, kept where it is.
            g.smoke.clear();
            g.smoke.push((Murk { x: x + range / 2.0, y, radius: 150.0, top: 80.0, visibility: 30.0 }, 100.0));
        }
        g.tick();
        if up.is_none() && g.ships[0].flying.is_some() {
            up = Some(k);
        }
        if let Some(u) = up {
            match &g.ships[0].flying {
                Some(f) if f.read_by.contains(&1) => return Some((k - u) as f32 * SECS as f32),
                Some(_) => {}
                None => return None,
            }
        }
    }
    None
}

#[test]
fn flags_are_read_after_a_time_set_by_the_range_and_the_lookout() {
    for (range, lookout) in [(500.0, 0.9), (2500.0, 0.9), (2500.0, 0.1), (6000.0, 0.1)] {
        let t = time_to_read(range, lookout, false).expect("read");
        let want = signals::read_seconds(range, lookout);
        assert!((t - want).abs() <= 3.0, "{range} m, lookout {lookout}: read in {t} s, wanted {want:.1}");
    }
    assert!(time_to_read(6000.0, 0.1, false).unwrap() > time_to_read(2500.0, 0.1, false).unwrap() + 20.0, "further takes longer");
    assert!(time_to_read(2500.0, 0.1, false).unwrap() > time_to_read(2500.0, 0.9, false).unwrap() + 15.0, "a poor lookout is slower");
}

#[test]
fn smoke_across_the_line_stops_the_flags_being_read() {
    assert!(time_to_read(1500.0, 0.8, false).is_some());
    assert!(time_to_read(1500.0, 0.8, true).is_none(), "no ship reads flags through a bank of powder smoke");
}

// ------------------------------------------------------------ SIG-03, SIG-09

#[test]
fn an_order_holds_a_captain_for_as_long_as_his_discipline_says_and_then_lapses() {
    for (discipline, still_at, gone_at) in [(0.0f32, 40.0f32, 120.0f32), (1.0, 300.0, 460.0)] {
        let mut g = squadron(5);
        g.captains[1].as_mut().unwrap().discipline = discipline;
        g.captains[1].as_mut().unwrap().aggression = 0.4;
        ask(&mut g, 1, Addressee::Ship(1));
        // Heard at about thirty seconds; the clock on it runs from then.
        run(&mut g, 30.0 + still_at);
        let c = g.captains[1].as_ref().unwrap();
        let h = c.held.unwrap_or_else(|| panic!("discipline {discipline}: not held at {still_at} s"));
        assert!(h.understood && h.left > 0.0 && h.left <= signals::hold_seconds(discipline));
        assert!((c.dash() - 0.65).abs() < 1e-4, "his dash {:.2}: 0.4 and the signal's quarter", c.dash());
        run(&mut g, gone_at - still_at);
        let c = g.captains[1].as_ref().unwrap();
        assert!(c.held.is_none(), "discipline {discipline}: still held at {gone_at} s");
        assert!((c.dash() - 0.4).abs() < 1e-4, "his own man again: {:.2}", c.dash());
    }
}

#[test]
fn make_all_sail_sets_every_stitch_and_it_lapses() {
    let mut g = squadron(5);
    g.captains[1].as_mut().unwrap().discipline = 0.0;
    ask(&mut g, 3, Addressee::Ship(1));
    run(&mut g, 45.0);
    assert_eq!(g.ships[1].orders.sail, 1.0);
    run(&mut g, 90.0);
    assert!(held(&g, 1).is_none());
    assert!((g.ships[1].orders.sail - 0.75).abs() < 1e-4, "back to her cruising canvas: {}", g.ships[1].orders.sail);
}

/// Put ships 0, 1 and 2 on a beam reach with the wind on the larboard beam, the flagship under
/// easy sail, and the other two `(ahead, to windward)` metres of her. (She cannot be followed
/// to windward without tacking, which the captains do not do yet, so they start on the weather side.)
fn on_a_reach(g: &mut Game, places: [(f32, f32); 2]) {
    let from = g.wind.0.atan2(-g.wind.1) + std::f32::consts::PI;
    let reach = (from + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU);
    for i in 0..3 {
        g.ships[i].craft.heading = reach;
        g.ships[i].orders.course = Some(reach);
    }
    g.ships[0].orders.sail = 0.4;
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    let (fwd, stbd) = ((reach.sin(), -reach.cos()), (reach.cos(), reach.sin()));
    for (k, (ahead, windward)) in places.into_iter().enumerate() {
        g.ships[k + 1].craft.x = x + fwd.0 * ahead - stbd.0 * windward;
        g.ships[k + 1].craft.y = y + fwd.1 * ahead - stbd.1 * windward;
    }
}

/// How far ship `i` is from the place `gap` metres astern of ship 0.
fn off_station(g: &Game, i: usize, gap: f32) -> f32 {
    let lead = &g.ships[0].craft;
    let (sx, sy) = (lead.heading.sin(), -lead.heading.cos());
    let (px, py) = (lead.x - sx * gap, lead.y - sy * gap);
    (g.ships[i].craft.x - px).hypot(g.ships[i].craft.y - py)
}

#[test]
fn form_line_of_battle_puts_the_consorts_astern_of_her_that_signalled() {
    let mut g = squadron(5);
    for i in [1, 2] {
        g.captains[i].as_mut().unwrap().discipline = 1.0;
        g.captains[i].as_mut().unwrap().skill = 1.0;
    }
    // The flagship holds her course under easy sail; the consorts begin abreast of her to windward.
    on_a_reach(&mut g, [(100.0, 250.0), (0.0, 450.0)]);
    let start = (off_station(&g, 1, 200.0), off_station(&g, 2, 400.0));
    ask(&mut g, 2, Addressee::Squadron);
    run(&mut g, 330.0);
    let on = (off_station(&g, 1, 200.0), off_station(&g, 2, 400.0));
    assert!(on.0 < 0.4 * start.0 && on.1 < 0.4 * start.1, "from {start:?} to {on:?}");
    assert!(on.0 < 120.0 && on.1 < 150.0, "on station: {on:?}");
    for i in [1, 2] {
        assert!(matches!(g.captains[i].as_ref().unwrap().mission, Mission::Station(0, _)), "ship {i}: {}", g.captains[i].as_ref().unwrap().describe());
    }
    assert!(g.fouls.is_empty());
}

#[test]
fn come_within_hail_closes_the_ship_and_keeps_her_there() {
    let mut g = squadron(5);
    g.captains[1].as_mut().unwrap().discipline = 1.0;
    g.captains[1].as_mut().unwrap().skill = 1.0;
    on_a_reach(&mut g, [(50.0, 400.0), (400.0, 800.0)]);
    let dist = |g: &Game| (g.ships[1].craft.x - g.ships[0].craft.x).hypot(g.ships[1].craft.y - g.ships[0].craft.y);
    let start = dist(&g);
    ask(&mut g, 7, Addressee::Ship(1));
    run(&mut g, 300.0);
    assert!(start > 350.0 && (60.0..170.0).contains(&dist(&g)), "{start:.0} m to {:.0} m: within hail, and not alongside", dist(&g));
    assert!(matches!(g.captains[1].as_ref().unwrap().mission, Mission::Station(0, gap) if (gap - broadside::ai::HAIL_GAP).abs() < 1e-3));
    assert!(g.fouls.is_empty(), "within hail is not alongside");
}

/// Your brig 1 engaged with an enemy that lies 1.5 km off and does nothing.
fn engaged() -> Game {
    let mut g = squadron(5);
    g.ships[3].struck = false;
    g.captains[3] = None;
    g.captains[2] = None;
    g.captains[1].as_mut().unwrap().discipline = 0.0;
    let (x, y) = (g.ships[1].craft.x, g.ships[1].craft.y);
    g.ships[3].craft.x = x + 1000.0;
    g.ships[3].craft.y = y - 1100.0;
    g.ships[3].orders.sail = 0.0;
    g.ships[3].set = 0.0;
    g.ships[3].orders.fire = broadside::ship::Fire::Hold;
    g
}

#[test]
fn discontinue_the_action_breaks_off_and_the_order_lapses() {
    let mut g = engaged();
    run(&mut g, 20.0);
    assert!(matches!(g.captains[1].as_ref().unwrap().mission, Mission::Engage(3)), "{}", g.captains[1].as_ref().unwrap().describe());
    ask(&mut g, 9, Addressee::Ship(1));
    run(&mut g, 50.0);
    assert!(matches!(g.captains[1].as_ref().unwrap().mission, Mission::Flee(3)), "{}", g.captains[1].as_ref().unwrap().describe());
    run(&mut g, 120.0);
    assert!(matches!(g.captains[1].as_ref().unwrap().mission, Mission::Engage(3) | Mission::Chase(3)), "his own man again: {}", g.captains[1].as_ref().unwrap().describe());
}

#[test]
fn prepare_to_board_sends_a_captain_at_the_enemy_with_more_nerve() {
    let mut g = engaged();
    g.captains[1].as_mut().unwrap().aggression = 0.2;
    run(&mut g, 20.0);
    assert!(matches!(g.captains[1].as_ref().unwrap().mission, Mission::Engage(3)));
    ask(&mut g, 11, Addressee::Ship(1));
    run(&mut g, 50.0);
    let c = g.captains[1].as_ref().unwrap();
    assert!(matches!(c.mission, Mission::Board(3)), "{}", c.describe());
    assert!((c.dash() - 0.5).abs() < 1e-4, "{}", c.dash());
    assert!(g.ships[1].orders.quarters);
}

#[test]
fn anchor_has_her_lie_hove_to_with_her_guns_quiet_and_she_gets_under_way_after() {
    let mut g = squadron(5);
    g.captains[1].as_mut().unwrap().discipline = 0.0;
    ask(&mut g, 10, Addressee::Ship(1));
    run(&mut g, 50.0);
    assert!(g.ships[1].orders.heave_to);
    run(&mut g, 100.0);
    assert!(held(&g, 1).is_none() && !g.ships[1].orders.heave_to, "under way again");
}

#[test]
fn report_your_damage_is_answered_in_the_log_and_by_flags_that_nobody_obeys() {
    let mut g = squadron(5);
    // She has been hurt: water in her.
    g.ships[1].craft.water_inside = 0.1 * g.ships[1].craft.mass;
    for gun in g.ships[1].guns.iter_mut() {
        gun.disabled = true;
    }
    // The flagship's captain is an AI too, to show that two cannot signal each other for ever.
    g.ships[0].player = false;
    g.captains[0] = Some(Captain::from(&g.ships[0].people[0]));
    ask(&mut g, 8, Addressee::Ship(1));
    let mut replied = None;
    for _ in 0..(150.0 / SECS) as usize {
        g.tick();
        if let Some(f) = &g.ships[1].flying {
            replied = Some((f.request.number, f.request.to, f.request.reply));
        }
    }
    assert!(log_has(&g, "reports:") && log_has(&g, "t of water in her"), "{:?}", g.log.lines.iter().map(|l| &l.0).collect::<Vec<_>>());
    assert_eq!(replied, Some((8, Addressee::Ship(0), true)), "hurt, she flies 8 back");
    assert!(log_has(&g, &format!("The {} answers with No. 8", g.ships[1].name)), "the flagship reads her answer");
    assert!(g.captains[0].as_ref().unwrap().held.is_none(), "an answer is read, not obeyed");
    assert_eq!(g.ships[0].hoists, 1, "the flagship made one signal");
    assert_eq!(g.ships[1].hoists, 1, "and the brig one in reply, no more");
}

#[test]
fn well_done_heartens_the_company() {
    let company = |signal: bool| {
        let mut g = squadron(5);
        for p in g.ships[1].people.iter_mut() {
            p.mood = Mood::default();
            p.mood.feel(Feeling::Fear, 0.6, Event::Gunfire);
            p.discipline = 0.0;
        }
        if signal {
            ask(&mut g, 12, Addressee::Ship(1));
        }
        run(&mut g, 60.0);
        g
    };
    let (with, without) = (company(true), company(false));
    let (a, b) = (with.ships[1].dread(), without.ships[1].dread());
    assert!(a < b - 0.06, "{a:.2} with it, {b:.2} without");
    // It is an event like the rest (PSY-05): they are proud of it, and hopeful, and put it down to the signal;
    // nobody is but those it was made to.
    let why = |g: &Game, i: usize| g.ships[i].people.iter().filter(|p| p.mood.told(&p.character()).iter().any(|t| t.nature.feeling == Feeling::Pride && t.why == "a signal of praise")).count();
    assert_eq!((why(&with, 1), why(&with, 2), why(&without, 1)), (with.ships[1].people.len(), 0, 0));
    let hope = |g: &Game| g.ships[1].people.iter().map(|p| p.mood.strength(Feeling::Hope)).sum::<f32>() / g.ships[1].people.len() as f32;
    assert!(hope(&with) > 0.09 && hope(&without) == 0.0);
}

// ------------------------------------------------------------ SIG-11

#[test]
fn the_enemy_makes_out_your_flags_and_does_nothing_about_them() {
    let mut g = squadron(5);
    // A live enemy 700 m off with lookouts as sharp as can be; yours are poor.
    g.ships[3].struck = false;
    g.captains[3] = None;
    for p in g.ships[3].people.iter_mut() {
        p.skills[skill_index("lookout")] = 1.0;
    }
    for i in [1, 2] {
        g.captains[i].as_mut().unwrap().discipline = 1.0;
        for p in g.ships[i].people.iter_mut() {
            p.skills[skill_index("lookout")] = 0.0;
        }
    }
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.ships[3].craft.x = x + 700.0;
    g.ships[3].craft.y = y;
    g.ships[3].orders.sail = 0.0;
    g.ships[3].set = 0.0;
    let sail = g.ships[3].orders.sail;
    ask(&mut g, 1, Addressee::Squadron);
    let (mut enemy_read, mut friends_answered) = (false, false);
    for _ in 0..(90.0 / SECS) as usize {
        g.tick();
        if let Some(f) = &g.ships[0].flying {
            enemy_read |= f.read_by.contains(&3);
            friends_answered |= f.answered.contains(&1) && f.answered.contains(&2);
        }
    }
    assert!(enemy_read, "the enemy made it out");
    assert!(friends_answered, "and so did ours, who answered");
    assert!(held(&g, 1).is_some() && held(&g, 2).is_some());
    assert_eq!(g.ships[3].orders.sail, sail, "the enemy does not crack on");
    assert_eq!(g.ships[3].faction, 1);
    // And only the ships it was made to, of her own side, ever answer.
    assert!(g.ships[0].flying.as_ref().is_none_or(|f| !f.answered.contains(&3)));
}

// ------------------------------------------------------------ UI-06

fn frame(g: &Game, ui: &mut Ui) -> String {
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, g, ui);
    tachyon::display::Display::default().apply(&mut f);
    f.to_text()
}

#[test]
fn the_panels_are_numbered_one_to_six_with_the_signals_fourth() {
    assert_eq!(screen::PANELS, ["LOG", "CREW", "ORDERS", "SIGNALS", "SHIP", "KEYS"]);
    for (i, c) in "123456".chars().enumerate() {
        assert_eq!(screen::PANELS[i], format!("{:?}", Panel::on_key(c).unwrap()).to_uppercase());
    }
    assert_eq!(Panel::on_key('7'), None);
    let mut p = Panel::Log;
    for _ in 0..6 {
        p = p.next();
    }
    assert_eq!(p, Panel::Log, "Tab goes round all six");
}

#[test]
fn the_signals_panel_makes_a_signal_and_shows_it_flying_and_answered() {
    let mut g = squadron(5);
    let mut ui = Ui::new(&g);
    ui.panel = Panel::Signals;
    let text = frame(&g, &mut ui);
    assert!(text.is_ascii());
    for s in signals::BOOK.iter() {
        assert!(text.contains(s.text), "the book lists \"{}\"", s.text);
    }
    assert!(text.contains("Made to: the squadron") && text.contains("Your squadron:") && text.contains("obedience"), "{text}");
    assert!(text.contains("Flying: nothing."));
    // Down twice (No. 3), right once (the first ship in company), Enter.
    for k in [Key::Down, Key::Down, Key::Right] {
        assert!(ui.signal_key(&mut g, k).is_some());
    }
    assert_eq!(ui.addressee(&g), Addressee::Ship(1));
    let said = ui.signal_key(&mut g, Key::Enter).unwrap();
    assert!(said.contains("No. 3, \"Make all sail\"") && said.contains(&g.ships[1].name), "{said}");
    assert!(ui.signal_key(&mut g, Key::Char('z')).is_none(), "other keys are not the panel's");
    run(&mut g, 4.0);
    let text = frame(&g, &mut ui);
    assert!(text.contains("Hoisting: No. 3, \"Make all sail\"") && text.contains("s to go"), "{text}");
    while g.ships[0].flying.is_none() {
        g.tick();
    }
    let text = frame(&g, &mut ui);
    assert!(text.contains("Flying:") && text.contains("No. 3, \"Make all sail\" to the "), "{text}");
    assert!(text.contains("[No. 3]"), "the chart marks her with the flags she flies");
    while g.ships[0].flying.as_ref().is_some_and(|f| f.answered.is_empty()) {
        g.tick();
    }
    let text = frame(&g, &mut ui);
    assert!(text.contains(&format!("answered by the {}", g.ships[1].name)), "{text}");
    assert!(text.contains("holds to No. 3, \"Make all sail\""), "your captain's order is shown: {text}");
    // The ORDERS panel tells of a flying signal too.
    ui.panel = Panel::Orders;
    g.ships[0].flying = Some(signals::Flying { request: Request { number: 7, to: Addressee::Squadron, reply: false }, id: 9, age: 0.0, lower_at: 120.0, read_by: vec![], answered: vec![] });
    assert!(frame(&g, &mut ui).contains("Signal flying: No. 7, \"Come within hail\", to the squadron"));
}

#[test]
fn the_player_reads_the_flags_his_consorts_fly() {
    let mut g = squadron(5);
    // The brig makes a signal to you; your lookouts read it and the log says so.
    g.ships[1].orders.signal = Some(Request { number: 4, to: Addressee::Ship(0), reply: false });
    run(&mut g, 60.0);
    assert!(log_has(&g, &format!("The {} makes No. 4, \"Enemy in sight\".", g.ships[1].name)));
    assert_eq!(g.ships[0].made_out.last(), Some(&(1, 4)));
    let mut ui = Ui::new(&g);
    ui.panel = Panel::Signals;
    assert!(frame(&g, &mut ui).contains("made out: the "));
}

// ------------------------------------------------------------ the squadron

#[test]
fn the_squadron_scenario_has_consorts_under_captains_of_their_own() {
    let g = Game::new(Scenario::Squadron, 1);
    assert_eq!(g.ships.len(), 5);
    assert_eq!(g.ships.iter().map(|s| s.faction).collect::<Vec<_>>(), vec![0, 0, 0, 1, 1]);
    assert!(g.ships[0].player && g.captains[0].is_none());
    for i in 1..5 {
        assert!(!g.ships[i].player && g.captains[i].is_some(), "ship {i}");
    }
    assert_eq!(screen::consorts(&g), vec![1, 2]);
    assert!(log_has(&g, "In company:") && log_has(&g, "in sight to the north-east"));
}

#[test]
fn the_game_is_won_when_the_enemy_has_struck_not_when_all_but_you_have() {
    let mut g = Game::new(Scenario::Squadron, 1);
    g.ships[3].struck = true;
    g.tick();
    assert!(g.over.is_none(), "one brig still fights");
    g.ships[4].struck = true;
    g.tick();
    assert!(g.over.as_deref().is_some_and(|o| o.contains("victory")), "{:?}", g.over);
    // Your consorts' fate is not yours.
    let mut g = Game::new(Scenario::Squadron, 1);
    g.ships[1].struck = true;
    g.ships[2].struck = true;
    g.tick();
    assert!(g.over.is_none());
}

// ------------------------------------------------------------ SIG-07

/// How many of the two consorts took a hoist of No. `number` for something else, over `seeds`
/// squadrons whose signal midshipmen all have `lookout` skill; and how many readings were made.
fn misreadings(seeds: std::ops::Range<u64>, number: u8, lookout: f32) -> (usize, usize) {
    let (mut wrong, mut total) = (0, 0);
    for seed in seeds {
        let mut g = squadron(seed);
        for i in [1, 2] {
            for p in g.ships[i].people.iter_mut() {
                p.skills[skill_index("lookout")] = lookout;
            }
            let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
            moor(&mut g, i, x + 150.0 * i as f32, y);
        }
        ask(&mut g, number, Addressee::Squadron);
        for _ in 0..(60.0 / SECS) as usize {
            g.tick();
            if [1, 2].iter().all(|&i| !g.ships[i].made_out.is_empty()) {
                break;
            }
        }
        for i in [1, 2] {
            for &(from, read) in &g.ships[i].made_out {
                if from == 0 {
                    total += 1;
                    wrong += (read != number) as usize;
                }
            }
        }
    }
    (wrong, total)
}

#[test]
fn a_dull_signal_midshipman_sometimes_takes_the_wrong_flag_and_a_keen_one_never_does() {
    let (wrong, total) = misreadings(1..13, 3, 0.0);
    assert!(total >= 20, "only {total} readings made");
    assert!(wrong >= 1, "a dull reader misread none of {total} hoists");
    assert!(wrong * 2 < total, "a dull reader misread {wrong} of {total}: too many");
    let (wrong, total) = misreadings(1..7, 3, 1.0);
    assert!(total >= 10 && wrong == 0, "a keen reader misread {wrong} of {total}");
}

#[test]
fn a_captain_acts_on_the_flag_his_ship_read_not_the_one_that_was_hoisted() {
    // Hunt a seed in which a dull reader took No. 3 (make all sail) for its look-alike, No. 8 (report damage).
    for seed in 1..40u64 {
        let mut g = squadron(seed);
        for p in g.ships[1].people.iter_mut() {
            p.skills[skill_index("lookout")] = 0.0;
        }
        let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
        moor(&mut g, 1, x + 150.0, y);
        moor(&mut g, 2, x - 150.0, y);
        ask(&mut g, 3, Addressee::Ship(1));
        run(&mut g, 45.0);
        let read = g.ships[1].made_out.iter().find(|&&(from, _)| from == 0).map(|&(_, n)| n);
        if read == Some(8) {
            let h = g.captains[1].as_ref().and_then(|c| c.held);
            assert!(h.is_none_or(|h| h.number == 8), "he holds to {h:?}, but the flag he read was No. 8");
            assert!(log_has(&g, &format!("The {} reports:", g.ships[1].name)), "she should have made the damage report that No. 8 asks for");
            return;
        }
    }
    panic!("no dull reader took No. 3 for No. 8 in forty squadrons");
}
