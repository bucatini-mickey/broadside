//! Squalls come down the wind (ENV-04) and strike ships that carry too much sail (SAIL-12): the wind
//! at each ship under one, canvas split and spars gone, the wreck alongside, a ship held down until she
//! fills; captains who take in sail for it by their seamanship; rain that hides ships and flags; and
//! the glass that shows it coming to windward (SGT-14) long before the lookouts call it.

use broadside::ai::Captain;
use broadside::contacts::Kind;
use broadside::crew::{skill_index, Role};
use broadside::data;
use broadside::game::{Game, Scenario, SECS};
use broadside::glass::{self, Glass};
use broadside::rigging::{self, CUT_SECS};
use broadside::screen::{self, Mode, Panel, Ui};
use broadside::ship::wrap;
use broadside::squall::{Squall, Told, FIRST};
use broadside::weather::{self, Weather};
use std::f32::consts::{PI, TAU};
use tachyon::craft::Floating;
use tachyon::prelude::*;

/// The breeze of these tests: a moderate one from the south (m/s), and it does not change.
const BREEZE: f32 = 7.5;
/// Open water, and room to leeward.
const HERE: (f32, f32) = (1500.0, 6400.0);

fn run(g: &mut Game, secs: f64) {
    for _ in 0..(secs / SECS) as usize {
        g.tick();
    }
}

/// Run until `done`, for at most `secs`; says how long it took.
fn until(g: &mut Game, secs: f64, mut done: impl FnMut(&Game) -> bool) -> Option<f64> {
    let t = g.time;
    for _ in 0..(secs / SECS) as usize {
        if done(g) {
            return Some(g.time - t);
        }
        g.tick();
    }
    None
}

fn said(g: &Game, text: &str) -> bool {
    g.log.lines.iter().any(|(l, _)| l.contains(text))
}

fn steady(g: &mut Game) {
    g.weather = Weather::steady(weather::vector(PI, BREEZE), g.time);
    g.wind = g.weather.wind;
}

/// A squall from the south that blows `blow`, its front `off` metres to windward of `HERE`.
fn southerly(off: f32, blow: f32) -> Squall {
    Squall::new(3, (HERE.0, HERE.1 + off), PI, 2500.0, 2000.0, blow)
}

/// A ship of `class` alone in a steady breeze, under way with `sail` set, the wind `off` degrees off
/// her bow on the starboard side.
fn alone(class: &str, sail: f32, off: f32) -> Game {
    let i = data::load_all().iter().position(|c| c.key == class).unwrap();
    let mut g = Game::new(Scenario::FreeSailing(i), 4);
    steady(&mut g);
    let s = &mut g.ships[0];
    (s.craft.x, s.craft.y) = HERE;
    let course = (PI - off.to_radians()).rem_euclid(TAU);
    s.craft.heading = course;
    (s.craft.vx, s.craft.vy) = (4.0 * course.sin(), -4.0 * course.cos());
    s.orders.course = Some(course);
    s.orders.sail = sail;
    s.set = sail;
    g
}

/// Rigging that nothing will carry away.
fn unbreakable(g: &mut Game) {
    for s in &mut g.ships[0].rigging.sails {
        (s.canvas.bears, s.spar.bears) = (1e6, 1e6);
    }
}

fn screen_of(g: &Game, ui: &mut Ui) -> Frame {
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, g, ui);
    f
}

fn text(f: &Frame) -> String {
    let mut f = f.clone();
    tachyon::display::Display::default().apply(&mut f);
    f.to_text()
}

/// Hold a ship still, under bare poles, at a place.
fn moor(g: &mut Game, i: usize, x: f32, y: f32) {
    let s = &mut g.ships[i];
    (s.craft.x, s.craft.y, s.craft.vx, s.craft.vy) = (x, y, 0.0, 0.0);
    s.orders.sail = 0.0;
    s.orders.course = None;
    s.set = 0.0;
}

// ------------------------------------------------------------ the squall itself

#[test]
fn a_squall_strikes_with_its_front_blows_hard_and_goes_by() {
    let mut w = Weather::steady(weather::vector(PI, BREEZE), 0.0);
    let s = southerly(1500.0, 20.0);
    let (pace, veer, deep) = (s.pace, s.veer, s.deep);
    w.squalls.lay(s);
    let speed = |v: (f32, f32)| v.0.hypot(v.1);
    let at = |w: &Weather| speed(w.at(HERE.0, HERE.1));
    // Far ahead of it, and past its end, the breeze is the breeze.
    assert_eq!(w.at(HERE.0, HERE.1), w.wind);
    let (mut lulled, mut up, mut full, mut down) = (f32::MAX, None, None, None);
    let mut t = 0.0f64;
    while t < 600.0 {
        t += 0.5;
        w.step(t, 0.5);
        assert_eq!(w.at(HERE.0 + 4000.0, HERE.1), w.wind, "off its end it is not felt");
        let v = at(&w);
        if up.is_none() {
            lulled = lulled.min(v);
            assert!(w.squalls.rains(HERE.0, HERE.1) < 0.15, "no rain before the wind");
            if v > BREEZE + 1.0 {
                up = Some(t);
            }
        } else if full.is_none() && v > 0.97 * 20.0 {
            full = Some(t);
            // It comes in from its own quarter, a little round from the breeze.
            let from = weather::from_of(w.at(HERE.0, HERE.1));
            assert!(wrap(from - PI - veer).abs() < 0.05 && veer != 0.0, "from {:.0} deg", from.to_degrees());
        } else if full.is_some() && down.is_none() && v < BREEZE + 0.5 {
            down = Some(t);
        }
    }
    let (up, full, down) = (up.expect("it never struck"), full.expect("it never blew its hardest"), down.expect("it never went by"));
    assert!(lulled < 0.75 * BREEZE, "the breeze drops ahead of it: {lulled:.1} m/s");
    assert!((up - (1500.0 / pace) as f64).abs() < 12.0, "struck after {up} s");
    assert!(full - up < 15.0, "it gets up in {} s", full - up);
    assert!((60.0..(deep / pace) as f64).contains(&(down - up)), "it blows for {} s", down - up);
    assert_eq!(at(&w), BREEZE, "and then the breeze is back");
    // Gone far enough it is forgotten, and leaves no rain standing on the sea behind it.
    assert!(!w.squalls.rain.is_empty());
    w.brew((HERE.0, HERE.1 + 20_000.0));
    w.step(t + 0.5, 0.5);
    assert!(w.squalls.all.is_empty() && w.squalls.rain.is_empty());
}

#[test]
fn rain_falls_behind_its_front_and_shuts_the_horizon_in_to_a_mile() {
    let mut g = alone("cutter_8", 0.0, 90.0);
    g.weather.squalls.lay(southerly(600.0, 20.0));
    let mut least = f32::MAX;
    let mut line = String::new();
    for _ in 0..500 {
        moor(&mut g, 0, HERE.0, HERE.1);
        g.tick();
        let l = screen::weather_line(&g);
        if let Some(m) = l.split("rain, we see about ").nth(1) {
            let eye = glass::above_sea(glass::deck_eye(g.you()), g.sea.tide());
            let sees = broadside::fog::all_round(&g.weather.squalls.rain, 25_000.0, eye);
            if sees < least {
                (least, line) = (sees, l.clone());
            }
            assert!(!m.is_empty());
        }
    }
    assert!((900.0..1900.0).contains(&least), "in the thick of it one saw {least:.0} m all round");
    assert!(line.starts_with("a squall on us, S") && line.contains("force 8"), "the strip has the squall's wind, not the breeze's: {line}");
    assert_eq!(screen::weather_line(&g), "wind S, force 4", "and it goes by");
}

#[test]
fn squalls_come_seldom_never_at_the_start_and_only_with_a_breeze() {
    // The first two hours of two hundred games in the scenarios' breeze, and in a light one.
    let sighted = |speed: f32| -> Vec<f64> {
        (0..200u64)
            .filter_map(|seed| {
                let mut w = Weather::new(seed, weather::vector(3.3, speed), 0.0);
                (1..3600).map(|k| k as f64 * 2.0).find(|&t| {
                    w.step(t, 2.0);
                    w.brew(HERE);
                    w.squalls.all.iter().any(|s| s.strength > 0.3 && s.off(HERE).0 < 3000.0)
                })
            })
            .collect()
    };
    let (fresh, light) = (sighted(8.7), sighted(3.5));
    assert!((10..70).contains(&fresh.len()), "{} of 200 games sight one in two hours", fresh.len());
    assert!(fresh.iter().all(|&t| t > FIRST), "none in the first minutes: {:?}", fresh.iter().cloned().fold(f64::MAX, f64::min));
    assert!(light.is_empty(), "none in a light breeze: {light:?}");
    // The same seed gives the same squalls.
    let go = |seed: u64| {
        let mut w = Weather::new(seed, (2.0, -8.5), 0.0);
        let mut seen = Vec::new();
        for k in 1..21_600 {
            w.step(k as f64, 1.0);
            w.brew(HERE);
            if k % 600 == 0 {
                seen.extend(w.squalls.all.iter().map(|s| (s.x, s.y, s.blow)));
            }
        }
        seen
    };
    let seed = (0..200).find(|&s| !go(s).is_empty()).expect("a squally seed");
    assert_eq!(go(seed), go(seed));
}

// ------------------------------------------------------------ too much sail (SAIL-12)

#[test]
fn a_ship_with_all_plain_sail_is_laid_over_and_loses_it_and_one_under_topsails_is_not() {
    for class in ["cutter_8", "sloop_18", "brig_14", "frigate_38"] {
        let blown = |sail: f32| {
            let mut g = alone(class, sail, 80.0);
            g.weather.squalls.lay(southerly(300.0, 21.0));
            let (mut heel, mut pressed) = (0.0f32, false);
            for _ in 0..300 {
                g.tick();
                heel = heel.max(g.ships[0].heel.abs());
                pressed |= screen::conning_line(&g).ends_with("OVER-PRESSED");
            }
            (g, heel.to_degrees(), pressed)
        };
        let (g, heel, pressed) = blown(1.0);
        let aloft = g.ships[0].rigging.amiss();
        assert!(aloft.len() >= 2, "{class}: all plain sail in a strong gale, and only {aloft:?} gave");
        assert!(pressed && said(&g, "She is over-pressed! In this wind she will bear topsails, no more."), "{class}: {:?}", g.log.lines.iter().map(|l| &l.0).collect::<Vec<_>>());
        assert!(said(&g, "splits!") || said(&g, "over the side") || said(&g, "carries away"), "{class}: the log says what went");
        let (snug, less, eased) = blown(0.25);
        assert!(snug.ships[0].rigging.amiss().is_empty(), "{class}, topsails: {:?}", snug.ships[0].rigging.amiss());
        assert!(!eased && !said(&snug, "over-pressed"), "{class} under topsails is not over-pressed");
        assert!(less < 0.8 * heel, "{class}: she heels {less:.0} deg under topsails, {heel:.0} under all plain sail");
    }
}

#[test]
fn to_run_before_it_eases_her() {
    let worst = |off: f32| {
        let mut g = alone("frigate_38", 1.0, off);
        unbreakable(&mut g);
        g.weather.squalls.lay(southerly(100.0, 21.0));
        let mut press = 0.0f32;
        // Once she has gathered the way the squall gives her.
        for k in 0..160 {
            g.tick();
            if k > 100 {
                press = press.max(g.ships[0].press);
            }
        }
        press
    };
    let (abeam, before) = (worst(90.0), worst(175.0));
    assert!(before < 0.65 * abeam, "a load of {before:.1} running before it, {abeam:.1} with it on the beam");
}

#[test]
fn held_down_too_long_she_fills_and_founders() {
    // With rigging that will not go, nothing takes the weight off her; that is what losing a topmast saves her from.
    let blown = |sail: f32| {
        let mut g = alone("sloop_18", sail, 85.0);
        unbreakable(&mut g);
        g.weather.squalls.lay(Squall::new(3, (HERE.0, HERE.1 + 50.0), PI, 6000.0, 9000.0, 27.0));
        until(&mut g, 300.0, |g| g.ships[0].craft.state == Floating::Foundered);
        g
    };
    let g = blown(1.0);
    assert_eq!(g.ships[0].craft.state, Floating::Foundered, "{:.0} t in her", g.ships[0].craft.water_inside / 1000.0);
    assert!(said(&g, "She is laid over, her lee rail under!") && said(&g, "is going down!"), "{:?}", g.log.lines.iter().map(|l| &l.0).collect::<Vec<_>>());
    let snug = blown(0.15);
    assert_eq!(snug.ships[0].craft.state, Floating::Afloat, "the same squall under a rag of sail");
}

#[test]
fn sail_is_taken_in_slowly_once_the_squall_has_it() {
    // Seconds from all plain sail to topsails, in the breeze and with a gale in it.
    let takes = |squall: bool| {
        let mut g = alone("frigate_38", 1.0, 90.0);
        unbreakable(&mut g);
        if squall {
            g.weather.squalls.lay(southerly(1.0, 21.0));
            // (Until it blows its hardest.)
            run(&mut g, 25.0);
        }
        g.ships[0].orders.sail = 0.25;
        until(&mut g, 200.0, |g| g.ships[0].set < 0.35).expect("taken in at last")
    };
    let (breeze, gale) = (takes(false), takes(true));
    assert!(breeze < 25.0, "{breeze} s in a breeze");
    assert!(gale > 1.8 * breeze, "{gale} s in the squall against {breeze} s before it");
}

#[test]
fn a_topmast_gone_tows_alongside_until_it_is_cut_away() {
    let mut g = alone("frigate_38", 0.75, 100.0);
    run(&mut g, 60.0);
    let (way, trucks) = (g.ships[0].craft.speed(), glass::heights(&g.ships[0]).1);
    // Her main topmast was rotten: it goes in a mere breeze.
    let main = g.ships[0].rigging.sails.iter_mut().find(|s| s.mast == Some(1)).unwrap();
    (main.spar.bears, main.spar.strain) = (0.01, 0.99);
    run(&mut g, 1.0);
    assert!(said(&g, "The main topmast goes over the side, and all it carried! The wreck tows alongside: cut it away!"));
    assert_eq!(g.ships[0].rigging.amiss(), vec!["main topmast gone", "the wreck alongside, being cut away"]);
    run(&mut g, 60.0);
    let towing = g.ships[0].craft.speed();
    assert!(towing < 0.7 * way, "{towing:.1} m/s dragging it, {way:.1} before");
    let cut = 61.0 + until(&mut g, 300.0, |g| g.ships[0].rigging.wreck == 0.0).expect("cut away");
    assert!((0.6 * CUT_SECS as f64..2.5 * CUT_SECS as f64).contains(&cut), "cut away in {cut} s");
    run(&mut g, 150.0);
    let free = g.ships[0].craft.speed();
    assert!(said(&g, "The wreck is cut away.") && free > 1.3 * towing && free < way, "{free:.1} m/s clear of it, {towing:.1} towing it");
    // The other two still stand, so her trucks are as high as ever; with all three gone they are not.
    assert!((glass::heights(&g.ships[0]).1 - trucks).abs() < 1.0);
    for s in g.ships[0].rigging.sails.iter_mut().filter(|s| s.mast.is_some()) {
        s.spar.strain = 1.0;
    }
    assert!(glass::heights(&g.ships[0]).1 < 0.7 * trucks);
    // The ORDERS and SHIP panels have it.
    let mut ui = Ui::new(&g);
    for (panel, what) in [(Panel::Orders, "Aloft: fore topmast gone, main topmast gone"), (Panel::Ship, "aloft: fore topmast gone, main topmast gone")] {
        ui.panel = panel;
        let t = text(&screen_of(&g, &mut ui));
        assert!(t.contains(what), "{t}");
    }
}

#[test]
fn a_topmast_that_falls_hurts_men_under_it() {
    let mut struck = 0;
    for seed in 0..6 {
        let i = data::load_all().iter().position(|c| c.key == "sloop_18").unwrap();
        let mut g = Game::new(Scenario::FreeSailing(i), seed);
        run(&mut g, 20.0);
        for s in g.ships[0].rigging.sails.iter_mut().filter(|s| s.mast.is_some()) {
            (s.spar.bears, s.spar.strain) = (0.001, 0.99);
        }
        run(&mut g, 2.0);
        let lines = g.log.lines.iter().filter(|(l, _)| l.contains("is struck by the") && l.contains("topmast as it falls")).count();
        let (_, hurt, dead) = g.ships[0].muster();
        assert!(lines <= 10, "seed {seed}: {lines} men under three topmasts");
        assert!(hurt + dead <= lines, "seed {seed}: {hurt} hurt, {dead} dead, {lines} struck");
        struck += lines;
    }
    assert!((3..40).contains(&struck), "{struck} men struck by eighteen topmasts");
}

#[test]
fn a_cutter_with_no_topmen_still_works_her_canvas() {
    let mut g = alone("cutter_8", 0.75, 100.0);
    for p in g.ships[0].people.iter_mut().filter(|p| p.role == Role::Topman) {
        p.role = Role::Waister;
    }
    g.ships[0].orders.sail = 0.25;
    let slow = until(&mut g, 200.0, |g| g.ships[0].set <= 0.25).expect("all hands haul");
    let mut h = alone("cutter_8", 0.75, 100.0);
    for p in h.ships[0].people.iter_mut().filter(|p| p.role == Role::Waister || p.role == Role::Gunner).take(6) {
        p.role = Role::Topman;
    }
    h.ships[0].orders.sail = 0.25;
    let quick = until(&mut h, 200.0, |g| g.ships[0].set <= 0.25).unwrap();
    assert!(slow < 60.0 && quick < slow, "{slow} s by all hands, {quick} s with topmen");
}

// ------------------------------------------------------------ captains (every one by the same rules)

/// Two brigs standing for each other under all sail, a mile and more apart, with a squall coming down
/// on both, and the second under a captain of this skill, caution and boldness.
fn under(skill: f32, caution: f32, dash: f32) -> Game {
    let mut g = Game::new(Scenario::Action, 5);
    steady(&mut g);
    for (i, x) in [(0, 0.0), (1, 2800.0)] {
        let s = &mut g.ships[i];
        (s.craft.x, s.craft.y) = (HERE.0 + x, HERE.1);
        (s.orders.sail, s.set) = (1.0, 1.0);
        for p in s.people.iter_mut() {
            p.skills[skill_index("lookout")] = 0.6;
        }
    }
    let c = g.captains[1].as_mut().unwrap();
    (c.skill, c.caution, c.aggression, c.wit) = (skill, caution, dash, 0.9);
    g.weather.squalls.lay(Squall::new(3, (HERE.0 + 2000.0, HERE.1 + 2600.0), PI, 3500.0, 1800.0, 21.0));
    g
}

#[test]
fn a_seaman_shortens_sail_in_time_and_a_rash_man_holds_on() {
    let through = |mut g: Game| {
        let gust = |g: &Game| g.weather.squalls.gust(g.ships[1].craft.x, g.ships[1].craft.y);
        run(&mut g, 60.0);
        assert!(g.ships[1].set > 0.95, "under all sail before it comes: {:.2}", g.ships[1].set);
        until(&mut g, 400.0, |g| gust(g) > 0.3).expect("it struck");
        let at_strike = g.ships[1].set;
        until(&mut g, 400.0, |g| gust(g) < 0.02).expect("it went by");
        (at_strike, g)
    };
    let (snug, mut g) = through(under(0.9, 0.7, 0.4));
    assert!(snug < 0.55, "a good seaman has {snug:.2} of his canvas set when it strikes");
    assert!(g.ships[1].rigging.amiss().is_empty(), "{:?}", g.ships[1].rigging.amiss());
    // It has gone by: he makes what sail he wants again.
    run(&mut g, 60.0);
    assert!(g.ships[1].set > snug + 0.1, "{:.2}", g.ships[1].set);
    let (rash, g) = through(under(0.15, 0.05, 0.95));
    assert!(rash > 0.8, "a rash one has {rash:.2}");
    assert!(!g.ships[1].rigging.amiss().is_empty(), "and pays for it");
    // He feels it all the same, and takes some in too late.
    assert!(g.log.lines.iter().any(|(l, _)| l.contains(&format!("The {} has ", g.ships[1].name))), "you see what she has lost: {:?}", g.log.lines.iter().rev().take(6).map(|l| &l.0).collect::<Vec<_>>());
}

#[test]
fn a_captain_knows_of_a_squall_only_what_his_own_lookouts_see() {
    let called = |lookout: f32, hour: f64| {
        let mut g = Game::new_at(Scenario::Action, 5, hour);
        steady(&mut g);
        for p in g.ships[1].people.iter_mut() {
            p.skills[skill_index("lookout")] = lookout;
        }
        let at = (g.ships[1].craft.x, g.ships[1].craft.y);
        g.weather.squalls.lay(Squall::new(3, (at.0, at.1 + 4500.0), PI, 3500.0, 1800.0, 20.0));
        until(&mut g, 500.0, |g| g.ships[1].coming.is_some()).expect("called in the end");
        g.ships[1].coming.unwrap().off
    };
    let (sharp, dull, night) = (called(0.9, 11.0), called(0.1, 11.0), called(0.9, 23.0));
    assert!(sharp > 3500.0 && dull < 0.5 * sharp, "sharp eyes call it at {sharp:.0} m, dull ones at {dull:.0} m");
    assert!(night < 0.4 * sharp, "and at night at {night:.0} m");
    // Off the end of it he has nothing to reckon with, and an ordinary day changes no captain's sail.
    let g = Game::new(Scenario::Action, 5);
    assert!(g.ships.iter().all(|s| s.coming.is_none()));
    let c = Captain::from(&g.ships[1].people[0]);
    assert!(c.carries_on() / rigging::load(1.0, 11.8) > 1.0, "all sail in a fresh breeze, whoever he is");
}

// ------------------------------------------------------------ the officer of the watch

#[test]
fn the_officer_of_the_watch_calls_it_reckons_when_it_will_strike_and_says_what_she_will_bear() {
    let mut g = alone("sloop_18", 1.0, 100.0);
    for p in g.ships[0].people.iter_mut() {
        p.skills[skill_index("lookout")] = 0.5;
    }
    g.weather.squalls.lay(southerly(4000.0, 21.0));
    let line = |g: &Game, what: &str| g.log.lines.iter().find(|(l, _)| l.contains(what)).map(|(l, _)| l.clone());
    run(&mut g, 5.0);
    assert!(!said(&g, "A squall") && !screen::weather_line(&g).contains("squall"), "not yet called");
    until(&mut g, 300.0, |g| said(g, "A squall to the")).expect("called");
    let (t, l) = (g.time, line(&g, "A squall to the").unwrap());
    assert!(l.contains("A squall to the S") && l.contains("about 1.5 miles off, with rain under it: coming down on us, here in about"), "{l}");
    let minutes: f64 = l.split("here in about ").nth(1).and_then(|s| s.split(' ').next()).and_then(|s| s.parse().ok()).unwrap();
    let strip = screen::weather_line(&g);
    assert!(strip.starts_with("a squall S") && strip.ends_with(&format!("here in {minutes:.0} min; wind S, force 4")), "{strip}");
    until(&mut g, 400.0, |g| said(g, "The squall is close aboard")).expect("close aboard");
    let l = line(&g, "The squall is close aboard").unwrap();
    assert!(l.ends_with("a strong gale in it: we have all plain sail set, and she will bear topsails in it, no more."), "{l}");
    g.ships[0].orders.sail = 0.25;
    until(&mut g, 100.0, |g| said(g, "The squall strikes: a strong gale from ")).expect("strikes");
    assert!(((g.time - t) / 60.0 - minutes).abs() < 0.8, "he said {minutes} minutes, and it was {:.1}", (g.time - t) / 60.0);
    let mut ui = Ui::new(&g);
    ui.panel = Panel::Ship;
    assert!(text(&screen_of(&g, &mut ui)).contains("A squall is on us: a strong gale at its hardest"));
    until(&mut g, 400.0, |g| said(g, "The squall has gone by to the N of us.")).expect("gone by");
    // Each thing once.
    for what in ["A squall to the", "close aboard", "The squall strikes", "gone by"] {
        assert_eq!(g.log.lines.iter().filter(|(l, _)| l.contains(what)).count(), 1, "{what}");
    }
    run(&mut g, 30.0);
    assert!(!screen::weather_line(&g).contains("squall"));
    // Topsails set in time: nothing gave, and he said nothing of a press of sail.
    assert!(g.ships[0].rigging.amiss().is_empty() && !said(&g, "over-pressed"));
}

#[test]
fn one_that_will_pass_clear_is_said_to_and_does() {
    let mut g = alone("sloop_18", 0.75, 90.0);
    // Its western end is a kilometre to the east of her, and she stands away to the westward.
    let s = &mut g.ships[0];
    let west = 1.5 * PI;
    (s.craft.heading, s.orders.course) = (west, Some(west));
    (s.craft.vx, s.craft.vy) = (-4.0, 0.0);
    g.weather.squalls.lay(Squall::new(3, (HERE.0 + 3500.0, HERE.1 + 1500.0), PI, 2500.0, 2000.0, 20.0));
    run(&mut g, 2.0);
    assert!(said(&g, "with rain under it: it will pass clear of us as we go."), "{:?}", g.log.lines.last());
    assert!(screen::weather_line(&g).contains("passing clear; wind S") && g.ships[0].coming.is_none());
    let mut most = 0.0f32;
    for _ in 0..800 {
        g.tick();
        most = most.max(g.weather.squalls.gust(g.ships[0].craft.x, g.ships[0].craft.y));
    }
    assert_eq!(most, 0.0);
    assert!(!said(&g, "The squall strikes") && !said(&g, "gone by"));
}

// ------------------------------------------------------------ rain hides

#[test]
fn rain_hides_a_ship_from_the_lookouts_the_guns_and_the_signal_readers() {
    // Two brigs in company thirteen hundred metres apart, and a squall going over them both.
    let mut g = Game::new(Scenario::Action, 5);
    steady(&mut g);
    g.captains[1] = None;
    let still = |g: &mut Game| {
        moor(g, 0, HERE.0, HERE.1);
        moor(g, 1, HERE.0 + 1300.0, HERE.1);
    };
    still(&mut g);
    g.look_out();
    assert!(g.in_sight(1) && glass::weather_hides(&g, 0, 1).is_none() && glass::why_unread(&g, &[1], 0).is_empty());
    g.weather.squalls.lay(southerly(400.0, 21.0));
    g.ships[0].orders.target = Some(1);
    let mut hidden = None;
    for k in 0..400 {
        still(&mut g);
        g.tick();
        if !g.in_sight(1) {
            hidden = Some(k);
            break;
        }
    }
    hidden.expect("the rain never hid her");
    assert!(said(&g, &format!("We lose the {} in the rain: last seen bearing E", g.ships[1].name)), "{:?}", g.log.lines.last());
    assert_eq!(glass::weather_hides(&g, 0, 1), Some("rain"));
    assert_eq!(glass::why_unread(&g, &[1], 0), " for the rain");
    assert_eq!(g.books[0].get(1).unwrap().kind, Kind::Lost);
    g.tick();
    assert!(g.ships[0].blind, "her guns have no mark");
    let mut again = false;
    for _ in 0..900 {
        still(&mut g);
        g.tick();
        again |= g.in_sight(1);
    }
    assert!(again && g.in_sight(1) && said(&g, "is in sight again"), "and there she is when it has gone by");
}

// ------------------------------------------------------------ the glass to windward (SGT-14)

#[test]
fn the_glass_shows_a_squall_to_windward_long_before_the_lookouts_call_it() {
    let mut g = alone("sloop_18", 1.0, 100.0);
    // Square across where she will be when it gets there.
    g.weather.squalls.lay(Squall::new(3, (HERE.0 + 1500.0, HERE.1 + 6500.0), PI, 2500.0, 2000.0, 18.5));
    run(&mut g, 5.0);
    assert!(g.ships[0].coming.is_none() && !said(&g, "A squall"), "nobody has called it");
    // By eye: that there is one. By the glass: how hard it blows in it, when it will be here, what she will bear.
    let mut gl = Glass::new(false);
    gl.to_windward(&g);
    assert!(wrap(gl.bearing(&g) - PI).abs() < 0.01, "into the eye of the wind");
    let by_eye = glass::report(&g, &gl);
    assert_eq!(by_eye, vec!["A dark squall that way, about 3.5 miles off, with rain under it, coming down on us."]);
    let mut gl = Glass::new(true);
    gl.to_windward(&g);
    let by_glass = glass::report(&g, &gl);
    assert_eq!(by_glass.len(), 1, "{by_glass:?}");
    let l = &by_glass[0];
    assert!(l.starts_with("A squall that way, about 3.5 miles off: rain under it, white water at its foot, a gale in it. It is coming down on us, here in about 11 minutes:"), "{l}");
    assert!(l.ends_with("we have all plain sail set, and she will bear fighting sail in it, no more."), "{l}");
    // To leeward there is nothing.
    gl.rel = wrap(gl.rel + PI);
    assert_eq!(glass::report(&g, &gl), vec!["Nothing to be made out that way.".to_string()]);
    // Once her lookouts have called it, to windward is at the middle of it.
    until(&mut g, 600.0, |g| g.ships[0].coming.is_some()).expect("called");
    gl.to_windward(&g);
    let (s, c) = (&g.weather.squalls.all[0], &g.ships[0].craft);
    assert!(wrap(gl.bearing(&g) - (s.x - c.x).atan2(c.y - s.y)).abs() < 0.01);
    // It strikes: nothing that way but itself; and when it has gone by, there it goes to leeward.
    g.ships[0].orders.sail = 0.25;
    until(&mut g, 700.0, |g| g.weather.squalls.gust(g.ships[0].craft.x, g.ships[0].craft.y) > 0.6).expect("it struck");
    let r = glass::report(&g, &gl);
    assert!(r.len() == 1 && (r[0].starts_with("We are in the squall") || r[0].starts_with("Rain: nothing to be made out")), "{r:?}");
    until(&mut g, 400.0, |g| said(g, "The squall has gone by")).expect("gone by");
    run(&mut g, 60.0);
    gl.rel = wrap(-g.ships[0].craft.heading);
    let r = glass::report(&g, &gl);
    assert!(r.len() == 1 && r[0].contains("going away from us with its rain"), "{r:?}");
}

#[test]
fn the_picture_has_the_cloud_the_rain_under_it_and_the_white_water_at_its_foot() {
    let mut g = alone("sloop_18", 0.75, 100.0);
    let mut ui = Ui::new(&g);
    ui.mode = Mode::Glass;
    ui.glass = Glass::new(false);
    ui.glass.to_windward(&g);
    let (cols, rows) = (1..89, 1..52);
    let clear = screen_of(&g, &mut ui);
    let blank = |c: Cell| c.ch == ' ' && c.bg.luma() < 20.0;
    let hz = rows.clone().find(|&y| !blank(clear.get(45, y)) && clear.get(45, y).ch != '|' && clear.get(45, y).ch != '+').unwrap();
    assert!(cols.clone().all(|x| (1..hz - 4).all(|y| blank(clear.get(x, y)))), "a clear sky over the horizon");
    g.weather.squalls.lay(Squall::new(3, (HERE.0, HERE.1 + 3500.0), PI, 1300.0, 1800.0, 20.0));
    let f = screen_of(&g, &mut ui);
    let slate = |c: Cell| c.bg.luma() > 60.0 && c.bg.luma() < 100.0;
    // Up the middle of it: white water, then rain, then the dark foot of the cloud, then its face, and the sky over all.
    let column = |x: i32| -> Vec<Cell> { rows.clone().map(|y| f.get(x, y)).collect() };
    let white = cols.clone().filter(|&x| rows.clone().any(|y| f.get(x, y).ch == '^')).count();
    assert!((25..60).contains(&white), "a line of white water {white} columns long");
    let mid = column(40);
    let streaks = rows.clone().flat_map(|y| cols.clone().map(move |x| (x, y))).filter(|&(x, y)| "|:".contains(f.get(x, y).ch) && slate(f.get(x, y)) && y < hz).count();
    assert!(streaks > 20, "rain in streaks ({streaks})");
    assert!(mid.iter().filter(|c| slate(**c)).count() > 8, "a dark mass over the horizon");
    assert!(blank(f.get(40, 1)), "with the sky over it");
    assert!(blank(f.get(1, hz - 3)) && blank(f.get(88, hz - 3)), "and to either side");
    assert!(text(&f).is_ascii());
    // Seen from the other side of the ship there is nothing.
    ui.glass.rel = wrap(ui.glass.rel + PI);
    let f = screen_of(&g, &mut ui);
    assert!(cols.clone().all(|x| rows.clone().all(|y| f.get(x, y).ch != '^')));
}

#[test]
fn a_ship_that_has_lost_a_topmast_shows_it_in_the_glass() {
    let mut g = Game::new(Scenario::FrigateDuel, 5);
    steady(&mut g);
    g.captains[1] = None;
    for (i, x) in [(0, 0.0), (1, 500.0)] {
        let s = &mut g.ships[i];
        (s.craft.x, s.craft.y, s.craft.heading) = (HERE.0 + x, HERE.1, 0.0);
    }
    g.look_out();
    let mut ui = Ui::new(&g);
    ui.mode = Mode::Glass;
    ui.glass.hold = Some(1);
    let whole = screen_of(&g, &mut ui);
    assert!(!glass::report_one(&g, 1, glass::POWER).unwrap().contains("gone"));
    let main = g.ships[1].rigging.sails.iter_mut().find(|s| s.mast == Some(1)).unwrap();
    main.spar.strain = 1.0;
    assert!(glass::report_one(&g, 1, glass::POWER).unwrap().contains("; her main topmast gone"));
    let hurt = screen_of(&g, &mut ui);
    // Her canvas is lower in the middle, and as high as it was before and abaft it.
    let high = |f: &Frame, lo: i32, hi: i32| (lo..hi).flat_map(|x| (1..52).filter(move |&y| "=%".contains(f.get(x, y).ch)).take(1)).min();
    let (l, r) = ((1..89).find(|&x| high(&whole, x, x + 1).is_some()).unwrap(), (1..89).rev().find(|&x| high(&whole, x, x + 1).is_some()).unwrap());
    let third = (r - l) / 3;
    let (a, b) = (l + third + 2, r - third - 2);
    assert!(high(&hurt, a, b) > high(&whole, a, b), "her main is cut down: {:?} against {:?}", high(&hurt, a, b), high(&whole, a, b));
    assert_eq!((high(&hurt, l, l + third - 2), high(&hurt, r - third + 2, r)), (high(&whole, l, l + third - 2), high(&whole, r - third + 2, r)));
    // The next look at her tells the log of it.
    g.tick();
    assert!(said(&g, &format!("The {} has lost her main topmast!", g.ships[1].name)), "{:?}", g.log.lines.last());
}

#[test]
fn the_chart_draws_a_squall_once_it_is_called_and_not_before() {
    let mut g = alone("sloop_18", 0.75, 100.0);
    let mut ui = Ui::new(&g);
    ui.mpc = 140.0;
    let lay = |g: &mut Game, told: Told| {
        g.weather.squalls.all.clear();
        let mut s = southerly(500.0, 20.0);
        s.told = told;
        g.weather.squalls.lay(s);
    };
    let chart = |f: &Frame| (1..20).flat_map(|y| (91..179).map(move |x| (x, y))).filter(|&(x, y)| f.get(x, y).ch == '^').count();
    lay(&mut g, Told::Nothing);
    assert!(chart(&screen_of(&g, &mut ui)) <= 1, "(your own ship may be drawn so)");
    lay(&mut g, Told::Sighted);
    let f = screen_of(&g, &mut ui);
    assert!(chart(&f) > 20, "a line of white water to the south: {}", chart(&f));
    // It lies to the south of you, dark, and your ship and her name are not painted over.
    let you = (1..20).find(|&y| (91..179).map(|x| f.get(x, y).ch).collect::<String>().contains(&g.ships[0].name)).expect("her name on the chart");
    let dark = |y: i32| (91..179).filter(|&x| f.get(x, y).bg.luma() > 60.0).count();
    assert!(dark(you) == 0 && dark(you + 6) > 40, "{} and {}", dark(you), dark(you + 6));
    assert!(text(&f).is_ascii());
}

#[test]
fn in_a_squall_the_sea_goes_white_round_her_and_nobody_aboard_is_painted_over() {
    let mut g = alone("sloop_18", 0.25, 90.0);
    let mut ui = Ui::new(&g);
    let ship = |f: &Frame| -> Vec<char> { (1..53).flat_map(|y| (1..89).map(move |x| (x, y))).map(|(x, y)| f.get(x, y).ch).collect() };
    let before = ship(&screen_of(&g, &mut ui));
    // The same moment, with one over her.
    g.weather.squalls.lay(southerly(-900.0, 21.0));
    let after = ship(&screen_of(&g, &mut ui));
    let white = |v: &[char]| v.iter().filter(|c| "~*".contains(**c)).count();
    assert!(white(&after) > white(&before) + 300, "{} marks on the sea, then {}", white(&before), white(&after));
    assert!(after.iter().filter(|c| "',".contains(**c)).count() > 60, "and rain");
    for (k, (b, a)) in before.iter().zip(&after).enumerate() {
        if b.is_ascii_alphabetic() || "@&#+|=0".contains(*b) {
            assert_eq!(b, a, "cell {k} of her was painted over");
        }
    }
}
