//! Fog banks come down the wind and hide what is in them and behind them (ENV-22): from the eye and
//! the glass, from a signal midshipman (SIG-06), from the lookouts who keep each ship's contacts
//! (SGT-02) and so from her captain (CAP-07) and your chart (UI-03), and from the guns. A low bank
//! leaves a big ship's mastheads showing. Fog wants a damp quarter and a light air; a breeze tears it.

use broadside::ai::{Mission, RECKON};
use broadside::contacts::Kind;
use broadside::fog::{self, Bank, Fog, DRIFT, KOSCHMIEDER};
use broadside::game::{Game, Scenario, SECS};
use broadside::glass::{self, Glass};
use broadside::screen::{self, Mode, Panel, Ui};
use broadside::ship::Fire;
use broadside::signals::{self, Addressee, Request};
use broadside::weather::{self, Weather};
use tachyon::prelude::*;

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

/// A light steady air from the north, so that nothing is torn and little moves, and a damp day.
fn light_air(g: &mut Game, speed: f32) {
    g.weather = Weather::steady(weather::vector(0.0, speed), g.time);
    g.wind = g.weather.wind;
    g.fog.damp_until = f64::MAX;
}

/// Hold a ship still, under bare poles, at a place.
fn moor(g: &mut Game, i: usize, x: f32, y: f32) {
    let s = &mut g.ships[i];
    (s.craft.x, s.craft.y, s.craft.vx, s.craft.vy) = (x, y, 0.0, 0.0);
    s.orders.sail = 0.0;
    s.orders.course = None;
    s.set = 0.0;
}

/// A round bank `size` metres from middle to edge, over a place.
fn over(g: &mut Game, at: (f32, f32), size: f32, top: f32, visibility: f32) {
    g.fog.lay(Bank::new(7, at, 0.0, size, size, top, visibility));
}

fn frame(g: &Game, ui: &mut Ui) -> Frame {
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, g, ui);
    f
}

fn text(f: &Frame) -> String {
    let mut f = f.clone();
    tachyon::display::Display::default().apply(&mut f);
    f.to_text()
}

/// Two brigs in open water on a still day, yours at (2600, 6400) and the stranger `range` metres east.
/// Neither has a captain to move her.
fn two_brigs(range: f32) -> Game {
    let mut g = Game::new(Scenario::Action, 5);
    light_air(&mut g, 1.0);
    g.captains[1] = None;
    moor(&mut g, 0, 2600.0, 6400.0);
    moor(&mut g, 1, 2600.0 + range, 6400.0);
    g.look_out();
    g
}

// ------------------------------------------------------------ the bank itself

#[test]
fn a_bank_hides_as_much_as_its_visibility_says() {
    // Koschmieder: over the visibility a dark hull loses all but a fiftieth of its contrast (an
    // extinction of 3.9). On lines that long laid every way through the heart of banks of many shapes.
    for visibility in [60.0f32, 120.0, 250.0] {
        let (mut sum, mut least, mut most, mut n) = (0.0f32, f32::MAX, 0.0f32, 0);
        for seed in 0..12u32 {
            let mut f = Fog::new(1, 0.0);
            f.lay(Bank::new(seed, (0.0, 0.0), 0.3, 1200.0, 700.0, 30.0, visibility));
            for k in 0..60 {
                let a = k as f32 * 0.7;
                let (x, y) = (170.0 * (k as f32 * 1.3).sin(), 170.0 * (k as f32 * 2.1).cos());
                let d = fog::depth(&f.murks, [x, y, 4.0], [x + visibility * a.sin(), y + visibility * a.cos(), 4.0]);
                (sum, least, most, n) = (sum + d, least.min(d), most.max(d), n + 1);
            }
        }
        let mean = sum / n as f32;
        assert!((mean / KOSCHMIEDER - 1.0).abs() < 0.12, "seeing {visibility} m in it: extinction {mean:.2} on the average over that distance");
        assert!(least > 0.4 * KOSCHMIEDER && most < 2.2 * KOSCHMIEDER, "patchy, but fog all through: {least:.2} to {most:.2}");
    }
    // It has a top and an edge: over it, and clear of it, nothing is hidden.
    let mut f = Fog::new(1, 0.0);
    f.lay(Bank::new(3, (0.0, 0.0), 0.0, 1000.0, 400.0, 20.0, 80.0));
    assert_eq!(fog::depth(&f.murks, [-300.0, 0.0, 21.0], [300.0, 0.0, 21.0]), 0.0);
    assert_eq!(fog::depth(&f.murks, [-300.0, 700.0, 4.0], [300.0, 700.0, 4.0]), 0.0);
    assert!(fog::through(&f.murks, [-300.0, 0.0, 4.0], [300.0, 0.0, 4.0]) < 1e-6);
    // Longer across the wind than along it, and thinner at the rim than in the heart.
    let wide = f.murks.iter().map(|m| m.x.abs()).fold(0.0, f32::max);
    let deep = f.murks.iter().map(|m| m.y.abs()).fold(0.0, f32::max);
    assert!(wide > 1.8 * deep, "{wide:.0} m by {deep:.0} m");
    let heart = f.murks.iter().filter(|m| m.x.hypot(m.y) < 150.0).map(|m| m.visibility).fold(0.0, f32::max);
    let rim = f.murks.iter().filter(|m| (m.x / 1000.0).hypot(m.y / 400.0) > 0.95).map(|m| m.visibility).fold(f32::MAX, f32::min);
    assert!(rim > 1.5 * heart, "one sees {rim:.0} m at the rim against {heart:.0} m");
}

#[test]
fn a_bank_goes_down_the_wind_and_a_breeze_tears_it() {
    let bank = || Bank::new(4, (0.0, 0.0), 0.0, 900.0, 350.0, 25.0, 90.0);
    let mut f = Fog::new(1, 0.0);
    f.damp_until = f64::MAX;
    f.lay(bank());
    let blow = |f: &mut Fog, from: f64, secs: f64, wind: (f32, f32)| {
        let mut t = from;
        while t < from + secs {
            t += 0.5;
            f.step(t, 0.5, wind, (0.0, 0.0));
        }
        t
    };
    // Five minutes of a gentle breeze from W by N: carried by it, as thick as it was, all its discs with it.
    let before: Vec<(f32, f32)> = f.murks.iter().map(|m| (m.x, m.y)).collect();
    let wind = (4.0, 0.8);
    let t = blow(&mut f, 0.0, 300.0, wind);
    let (dx, dy) = (wind.0 * DRIFT * 300.0, wind.1 * DRIFT * 300.0);
    assert!((f.banks[0].x - dx).abs() < 5.0 && (f.banks[0].y - dy).abs() < 5.0);
    assert_eq!(f.banks[0].strength, 1.0);
    for (m, b) in f.murks.iter().zip(&before) {
        assert!((m.x - b.0 - dx).abs() < 5.0 && (m.y - b.1 - dy).abs() < 5.0, "a murk was left behind");
    }
    // A fresh breeze gets up: thinner within minutes, gone within a quarter of an hour.
    let t = blow(&mut f, t, 240.0, (0.0, 10.0));
    let s = f.banks[0].strength;
    assert!((0.4..0.8).contains(&s), "after four minutes of it: {s:.2}");
    blow(&mut f, t, 660.0, (0.0, 10.0));
    assert!(f.banks.is_empty() && f.murks.is_empty(), "torn to nothing");
}

// ------------------------------------------------------------ sight and the glass

#[test]
fn fog_hides_a_ship_from_the_eye_and_the_glass_until_it_has_passed() {
    let mut g = two_brigs(600.0);
    let clear = glass::look(&g, 1, glass::POWER).clarity;
    assert!(clear > 10.0 && g.in_sight(1));
    let mut gl = Glass::new(true);
    assert_eq!(gl.next(&g), Some(1));
    assert!(glass::report(&g, &gl)[0].starts_with("a brig, hull up"));
    // A bank rolls down between the two of them.
    light_air(&mut g, 5.0);
    for s in &mut g.ships {
        s.orders.heave_to = false;
    }
    g.fog.lay(Bank::new(7, (2900.0, 5900.0), 0.0, 500.0, 250.0, 30.0, 80.0));
    let still = |g: &mut Game| {
        moor(g, 0, 2600.0, 6400.0);
        moor(g, 1, 3200.0, 6400.0);
    };
    let mut was = (0.0, 0.0);
    let mut hidden = None;
    for k in 0..600 {
        still(&mut g);
        g.tick();
        let (eye, gls) = (glass::look(&g, 1, 1.0).clarity, glass::look(&g, 1, glass::POWER).clarity);
        if eye < 1.0 && gls < 1.0 && !g.in_sight(1) {
            hidden = Some(k);
            was = (eye, gls);
            break;
        }
    }
    let since = hidden.expect("the bank never hid her");
    // The glass magnifies; it does not see through fog.
    assert!(was.1 < 1.0, "{was:?}");
    assert_eq!(glass::report_one(&g, 1, glass::POWER), None);
    gl.follow(&g);
    let r = glass::report(&g, &gl);
    assert_eq!(r.len(), 1, "{r:?}");
    assert!(r[0].contains("og"), "the glass tells of the fog that way: {r:?}");
    assert!(said(&g, &format!("We lose the {} in the fog: last seen bearing E", g.ships[1].name)), "{:?}", g.log.lines.last());
    assert_eq!(Glass::new(true).next(&g), None, "Tab finds nothing to hold");
    // It passes on down the wind, and there she is again.
    let mut again = None;
    for k in since..1200 {
        still(&mut g);
        g.tick();
        if g.in_sight(1) {
            again = Some(k);
            break;
        }
    }
    let secs = (again.expect("she never came out of it") - since) as f64 * SECS;
    assert!((40.0..300.0).contains(&secs), "hidden for {secs:.0} s by a bank five hundred metres deep going at four metres a second");
    assert!(said(&g, &format!("The {} is in sight again, bearing E", g.ships[1].name)));
    run(&mut g, 60.0);
    assert!(glass::look(&g, 1, glass::POWER).clarity > 0.5 * clear);
}

#[test]
fn the_mastheads_of_a_big_ship_stand_out_of_a_low_bank_and_a_small_ones_do_not() {
    let scene = |enemy: usize| {
        let mut g = Game::new([Scenario::Action, Scenario::FrigateDuel][enemy], 5);
        light_air(&mut g, 1.0);
        g.captains[1] = None;
        moor(&mut g, 0, 2600.0, 6400.0);
        moor(&mut g, 1, 3500.0, 6400.0);
        // A bank round her alone, its top at sixteen metres: over a brig's trucks, half way up a frigate's topmasts.
        over(&mut g, (3500.0, 6400.0), 260.0, 16.0, 60.0);
        for _ in 0..8 {
            moor(&mut g, 0, 2600.0, 6400.0);
            moor(&mut g, 1, 3500.0, 6400.0);
            g.tick();
        }
        g
    };
    let brig = scene(0);
    assert!(glass::heights(&brig.ships[1]).1 < 16.0);
    assert_eq!(glass::report_one(&brig, 1, glass::POWER), None, "a brig is lost in it, trucks and all");
    assert!(!brig.in_sight(1));
    let frigate = scene(1);
    assert!(glass::heights(&frigate.ships[1]).1 > 20.0);
    let r = glass::report_one(&frigate, 1, glass::POWER).expect("her mastheads show");
    assert!(r.contains("her upper masts over the fog"), "{r}");
    assert!(!r.starts_with("a frigate"), "nobody can tell her rate by her trucks: {r}");
    assert_eq!(frigate.books[0].get(1).unwrap().kind, Kind::Topsails);
    // In the glass: her masts above, grey where her hull should be, and the sky dark over the bank.
    let mut ui = Ui::new(&frigate);
    ui.mode = Mode::Glass;
    ui.glass.hold = Some(1);
    let f = frame(&frigate, &mut ui);
    let grey = |c: Cell| c.bg.luma() > 100.0;
    let (cols, rows) = (1..88, 1..53);
    let masts = rows.clone().flat_map(|y| cols.clone().map(move |x| (x, y))).filter(|&(x, y)| f.get(x, y).ch == '|' && !grey(f.get(x, y))).count();
    assert!(masts > 3, "her masts stand clear of it ({masts} cells)");
    assert!(!rows.clone().any(|y| cols.clone().any(|x| f.get(x, y).ch == '#')), "her hull shows through it");
    let wall = rows.clone().filter(|&y| grey(f.get(45, y))).count();
    assert!((3..25).contains(&wall), "a wall of fog {wall} rows high");
    assert!(!grey(f.get(45, 2)), "with the sky over it");
    assert!(text(&f).is_ascii());
}

#[test]
fn a_clear_day_is_as_it_was_and_every_ship_sees_every_other() {
    for s in [Scenario::Action, Scenario::FrigateDuel, Scenario::Odds, Scenario::Squadron, Scenario::TheLine] {
        let mut g = Game::new(s, 1805);
        run(&mut g, 5.0);
        assert!(g.fog.murks.is_empty() && g.fog.mist == 0.0);
        assert_eq!(glass::air(&g, 1).visibility, fog::CLEAR);
        for i in 0..g.ships.len() {
            for j in (0..g.ships.len()).filter(|&j| j != i) {
                assert_eq!(g.books[i].get(j).map(|r| r.kind), Some(Kind::Hull), "{s:?}: ship {i} and ship {j}");
            }
        }
        assert!(!screen::weather_line(&g).contains("fog") && g.fog.report(0.0, 0.0) == ["The air is clear: a hull can be seen at about 13 miles."]);
    }
}

#[test]
fn a_lookout_sees_a_mile_or_two_on_a_black_night_and_leagues_by_day() {
    for hour in [12.0, 23.0] {
        let mut g = Game::new_at(Scenario::Action, 5, hour);
        g.captains[1] = None;
        // A hull under bare poles, and a ship with her canvas set, which shows further.
        for (range, set, by_night) in [(400.0, 0.0, true), (1500.0, 0.0, false), (1500.0, 0.75, true), (5000.0, 0.75, false)] {
            for _ in 0..10 {
                moor(&mut g, 0, 2600.0, 6400.0);
                moor(&mut g, 1, 2600.0 + range, 6400.0);
                g.ships[1].set = set;
                g.ships[1].orders.sail = set;
                g.tick();
            }
            assert_eq!(g.in_sight(1), hour == 12.0 || by_night, "at {hour} h, {range} m off, canvas {set}");
        }
    }
}

// ------------------------------------------------------------ signals (SIG-06)

/// Two brigs in company 700 m apart, a signal from you flying to the other: how long she takes to
/// make it out with a bank of the given top over the water between, `None` if it comes down unread.
fn read_through(top: Option<f32>) -> (Option<f64>, Game) {
    let mut g = two_brigs(700.0);
    g.ships[1].faction = 0;
    for p in g.ships[1].people.iter_mut() {
        p.skills[broadside::crew::skill_index("lookout")] = 0.8;
    }
    if let Some(top) = top {
        over(&mut g, (2950.0, 6400.0), 240.0, top, 70.0);
    }
    g.ships[0].orders.signal = Some(Request { number: 4, to: Addressee::Ship(1), reply: false });
    let up = until(&mut g, 40.0, |g| g.ships[0].flying.is_some()).expect("hoisted");
    let read = until(&mut g, 130.0, |g| !g.ships[1].made_out.is_empty() || g.ships[0].flying.is_none());
    let read = read.filter(|_| !g.ships[1].made_out.is_empty());
    assert!(up < 40.0);
    (read, g)
}

#[test]
fn flags_are_not_read_through_a_fog_bank() {
    let (clear, _) = read_through(None);
    let clear = clear.expect("read on a clear day");
    assert!((clear - signals::read_seconds(700.0, 0.8) as f64).abs() < 3.0, "in {clear:.0} s");
    let (fogged, mut g) = read_through(Some(35.0));
    assert_eq!(fogged, None, "read through a bank of fog");
    assert!(glass::look_flag(&g, 1, 0, signals::READ_POWER).clarity < signals::LEGIBLE);
    g.tick();
    assert!(said(&g, &format!("No. 4 comes down: the {} never made it out for the fog.", g.ships[1].name)), "{:?}", g.log.lines.iter().rev().take(3).map(|l| &l.0).collect::<Vec<_>>());
}

#[test]
fn fog_is_given_as_the_reason_only_when_it_lies_between() {
    let mut g = two_brigs(700.0);
    assert!(!glass::fog_between(&g, 1, 0));
    // A bank a kilometre off the line of sight, and then one across it.
    over(&mut g, (2950.0, 5400.0), 240.0, 35.0, 70.0);
    assert!(!g.fog.murks.is_empty() && !glass::fog_between(&g, 1, 0));
    over(&mut g, (2950.0, 6400.0), 240.0, 35.0, 70.0);
    assert!(glass::fog_between(&g, 1, 0) && glass::fog_between(&g, 0, 1));
}

#[test]
fn flags_are_read_over_a_bank_lower_than_the_mastheads() {
    // Ten metres of fog hides both hulls from each other's decks; the lookouts aloft look over it.
    let (read, g) = read_through(Some(10.0));
    assert!(read.is_some_and(|t| t < 15.0), "{read:?}");
    assert!(glass::weather_hides(&g, 0, 1) == Some("fog") || glass::look(&g, 1, 1.0).hull_down, "her hull is hidden from your deck all the same");
}

#[test]
fn a_hoist_still_flying_is_read_once_the_fog_has_passed() {
    let mut g = two_brigs(700.0);
    g.ships[1].faction = 0;
    light_air(&mut g, 6.0);
    // Between them now, and three hundred metres deep: gone by in a minute or so.
    g.fog.lay(Bank::new(7, (2950.0, 6330.0), 0.0, 300.0, 150.0, 30.0, 80.0));
    g.ships[0].flying = Some(signals::Flying { request: Request { number: 4, to: Addressee::Squadron, reply: false }, id: 1, age: 0.0, lower_at: 400.0, read_by: vec![], answered: vec![] });
    let mut read_at = None;
    let mut panel = String::new();
    for k in 0..600 {
        moor(&mut g, 0, 2600.0, 6400.0);
        moor(&mut g, 1, 3300.0, 6400.0);
        g.tick();
        if k == 20 {
            let mut ui = Ui::new(&g);
            ui.panel = Panel::Signals;
            panel = text(&frame(&g, &mut ui));
        }
        if !g.ships[1].made_out.is_empty() {
            read_at = Some(k as f64 * SECS);
            break;
        }
    }
    assert!(panel.contains(&format!("cannot be made out for the fog by the {}", g.ships[1].name)), "the panel says why nobody answers:\n{panel}");
    let t = read_at.expect("read in the end");
    assert!(t > 25.0, "read after {t:.0} s: not until the fog had gone by");
    assert_eq!(g.ships[1].made_out, vec![(0, 4)]);
}

// ------------------------------------------------------------ captains and guns (CAP-07)

#[test]
fn a_captain_who_loses_you_steers_by_reckoning_and_then_gives_you_up() {
    let mut g = Game::new(Scenario::FrigateDuel, 5);
    light_air(&mut g, 5.0);
    moor(&mut g, 0, 2600.0, 6400.0);
    (g.ships[1].craft.x, g.ships[1].craft.y) = (3600.0, 6400.0);
    g.captains[1].as_mut().unwrap().wit = 1.0;
    let fired = |g: &Game| g.ships[1].guns.iter().map(|x| x.fired).sum::<u32>();
    until(&mut g, 240.0, |g| fired(g) > 0).expect("she opens fire on a clear day");
    assert!(matches!(g.captains[1].as_ref().unwrap().mission, Mission::Engage(0)));
    // Fog all over the sea, thick and high: she has you no more, and you are not where you were.
    for (dx, dy) in [(0.0, 0.0), (1500.0, 0.0), (0.0, -1300.0), (1500.0, -1300.0)] {
        over(&mut g, (2700.0 + dx, 6600.0 + dy), 1100.0, 45.0, 60.0);
    }
    run(&mut g, 5.0);
    let r = *g.books[1].get(0).unwrap();
    assert_eq!(r.kind, Kind::Lost);
    let (last, shots) = ((r.x, r.y), fired(&g));
    moor(&mut g, 0, 1500.0, 7400.0);
    run(&mut g, 60.0);
    assert_eq!((r.x, r.y), last);
    let kept = g.books[1].get(0).unwrap();
    assert_eq!((kept.x, kept.y), last, "she keeps the place she last saw you, not the place you are");
    assert!(matches!(g.captains[1].as_ref().unwrap().mission, Mission::Engage(0) | Mission::Chase(0)), "still after you: {}", g.captains[1].as_ref().unwrap().describe());
    // Her course is laid for that place and not for you.
    let c = &g.ships[1].craft;
    let to = |x: f32, y: f32| (x - c.x).atan2(-(y - c.y));
    let (reckoned, true_) = (to(last.0, last.1), to(g.ships[0].craft.x, g.ships[0].craft.y));
    assert!(broadside::ship::wrap(reckoned - true_).abs() > 0.3, "the two bearings must differ to tell");
    assert!(fired(&g) <= shots + 2, "her guns have no mark: {} shots since", fired(&g) - shots);
    assert!(g.ships[1].blind);
    // Three minutes, and he gives you up.
    run(&mut g, RECKON - 40.0);
    assert!(matches!(g.captains[1].as_ref().unwrap().mission, Mission::Cruise), "{}", g.captains[1].as_ref().unwrap().describe());
    // The fog goes, and he has you again.
    g.fog.banks.clear();
    run(&mut g, 20.0);
    assert!(g.books[1].in_sight(0));
    assert!(!matches!(g.captains[1].as_ref().unwrap().mission, Mission::Cruise));
}

#[test]
fn guns_hold_their_fire_while_fog_hides_their_mark_and_open_again() {
    // Two brigs three hundred metres apart, broadside to broadside; you are at quarters with the other for your mark.
    let mut g = two_brigs(300.0);
    let you = &mut g.ships[0];
    you.orders.quarters = true;
    you.orders.target = Some(1);
    you.orders.fire = Fire::AtWill;
    let fired = |g: &Game| g.ships[0].guns.iter().map(|x| x.fired).sum::<u32>();
    let hold = |g: &mut Game, secs: f64| {
        for _ in 0..(secs / SECS) as usize {
            moor(g, 0, 2600.0, 6400.0);
            moor(g, 1, 2900.0, 6400.0);
            g.ships[0].craft.heading = 0.0;
            g.tick();
        }
    };
    hold(&mut g, 150.0);
    let before = fired(&g);
    assert!(before > 0, "they fire on a clear day");
    over(&mut g, (2750.0, 6400.0), 500.0, 40.0, 60.0);
    hold(&mut g, 2.0);
    let at_first = fired(&g);
    hold(&mut g, 200.0);
    let falls = |g: &Game| g.log.lines.iter().filter(|(l, _)| l.contains("Fall of shot")).count();
    let called = falls(&g);
    assert!(g.ships[0].blind);
    assert_eq!(fired(&g), at_first, "not a shot at a mark they cannot see");
    let waiting = g.ships[0].guns.iter().filter(|x| x.status() == "her mark is hidden").count();
    assert!(waiting > 0, "loaded and run out, with nothing to lay on: {:?}", g.ships[0].guns.iter().map(|x| x.status()).collect::<Vec<_>>());
    assert!(broadside::fall::preview(&g).is_err_and(|e| e.contains("fog hides her")));
    assert!(screen::guns_on(&g).unwrap().ends_with("lost to sight"));
    // Ordered to, they will fire a broadside into it all the same, and nobody sees where it falls.
    for x in g.ships[0].guns.iter_mut() {
        x.step = broadside::drill::READY;
    }
    g.ships[0].orders.fire = Fire::Broadside(1);
    hold(&mut g, 12.0);
    assert!(fired(&g) > at_first, "a broadside by order still goes");
    assert_eq!(falls(&g), called, "nobody can call the fall of it: {:?}", g.log.lines.iter().rev().take(8).map(|l| &l.0).collect::<Vec<_>>());
    // The fog lifts: they lay and fire again.
    g.fog.banks.clear();
    g.ships[0].orders.fire = Fire::AtWill;
    let then = fired(&g);
    hold(&mut g, 180.0);
    assert!(!g.ships[0].blind && fired(&g) > then);
}

// ------------------------------------------------------------ the chart, the strip and the log

#[test]
fn the_chart_draws_the_fog_and_puts_a_query_where_she_was_last_seen() {
    let mut g = two_brigs(500.0);
    let mut ui = Ui::new(&g);
    ui.mpc = 40.0;
    let name = g.ships[1].name.clone();
    // The chart is the right half of the screen, above the strip.
    let chart = |f: &Frame| -> Vec<String> { (1..20).map(|y| (91..179).map(|x| f.get(x, y).ch).collect()).collect() };
    let greys = |f: &Frame| (1..20).flat_map(|y| (91..179).map(move |x| (x, y))).filter(|&(x, y)| f.get(x, y).bg.luma() > 100.0).count();
    let f = frame(&g, &mut ui);
    assert_eq!(greys(&f), 0);
    assert!(chart(&f).iter().any(|l| l.contains(&name)) && !chart(&f).iter().any(|l| l.contains('?')));
    over(&mut g, (3150.0, 6400.0), 420.0, 35.0, 70.0);
    for _ in 0..12 {
        moor(&mut g, 0, 2600.0, 6400.0);
        moor(&mut g, 1, 3100.0, 6400.0);
        g.tick();
    }
    assert!(!g.in_sight(1));
    // She moves off in the fog; the chart does not give her away.
    moor(&mut g, 1, 3100.0, 6100.0);
    assert_eq!(g.place_of(1), Some((3100.0, 6400.0)));
    let f = frame(&g, &mut ui);
    assert!(greys(&f) > 60, "a grey mass on the chart: {} cells", greys(&f));
    let lines = chart(&f);
    let at = lines.iter().position(|l| l.contains('?')).expect("a query where she was last seen");
    assert!(lines[at].contains(&format!("?  {name}, 6 s ago")), "{}", lines[at]);
    let you = lines.iter().position(|l| l.contains(&g.ships[0].name)).unwrap();
    assert_eq!(at, you, "on your own parallel, where she was, and not three hundred metres north of it");
    // The ORDERS panel tells the same story of the mark.
    g.ships[0].orders.target = Some(1);
    ui.panel = Panel::Orders;
    let t = text(&frame(&g, &mut ui));
    assert!(t.contains(&format!("Mark: the {name}, lost to sight, last seen")) && t.contains(&format!("guns on {name}: lost to sight")), "{t}");
}

#[test]
fn the_strip_and_the_log_tell_of_a_bank_coming_down_closing_round_and_gone_by() {
    let mut g = Game::new(Scenario::FreeSailing(1), 5);
    light_air(&mut g, 5.0);
    (g.ships[0].craft.x, g.ships[0].craft.y) = (2600.0, 6400.0);
    g.lay_fog((2600.0, 6400.0), 500.0, 900.0, 300.0, 25.0, 80.0);
    let still = |g: &mut Game| moor(g, 0, 2600.0, 6400.0);
    still(&mut g);
    g.tick();
    assert!(said(&g, "A fog bank to the N") && said(&g, "coming down on us, here in about 2 minutes"), "{:?}", g.log.lines.last());
    let line = screen::weather_line(&g);
    assert!(line.starts_with("wind N, force 3; a fog bank N") && line.contains(" m"), "{line}");
    let clear = g.fog.sees;
    let mut least = f32::MAX;
    let mut closed = None;
    for k in 0..900 {
        still(&mut g);
        g.tick();
        if g.fog.inside {
            closed.get_or_insert(k as f64 * SECS);
            least = least.min(g.fog.sees);
            assert!(screen::weather_line(&g).contains("in the fog, we see about "), "{}", screen::weather_line(&g));
        }
    }
    let closed = closed.expect("it came down on her");
    assert!((90.0..190.0).contains(&closed), "in {closed:.0} s, as the officer of the watch reckoned");
    assert!((50.0..130.0).contains(&least), "in the thick of it one saw {least:.0} m (the bank says 80)");
    assert_eq!(g.log.lines.iter().filter(|(l, _)| l.contains("The fog closes round us: we can see about")).count(), 1);
    assert_eq!(g.log.lines.iter().filter(|(l, _)| l.contains("We are clear of the fog: it lies to the S")).count(), 1, "{:?}", g.log.lines.iter().map(|l| &l.0).collect::<Vec<_>>());
    assert!(!g.fog.inside && g.fog.sees > 0.3 * clear);
    let mut ui = Ui::new(&g);
    ui.panel = Panel::Ship;
    assert!(text(&frame(&g, &mut ui)).contains("A fog bank S"), "the SHIP panel has the air in full");
}

#[test]
fn fog_fades_the_sea_round_her_and_only_veils_her_own_decks() {
    let mut g = Game::new(Scenario::FreeSailing(1), 5);
    let mut ui = Ui::new(&g);
    let ship = |f: &Frame| -> Vec<(char, f32)> { (1..53).flat_map(|y| (1..89).map(move |x| (x, y))).map(|(x, y)| (f.get(x, y).ch, f.get(x, y).bg.luma())).collect() };
    let before = ship(&frame(&g, &mut ui));
    let at = (g.ships[0].craft.x, g.ships[0].craft.y);
    over(&mut g, at, 600.0, 30.0, 60.0);
    let after = ship(&frame(&g, &mut ui));
    let grey = |v: &[(char, f32)]| v.iter().filter(|c| c.1 > 100.0).count();
    assert!(grey(&before) < 20 && grey(&after) > 500, "the sea goes grey round her: {} cells, then {}", grey(&before), grey(&after));
    // Every man, gun, mast and plank of her is still to be made out.
    for (k, (b, a)) in before.iter().zip(&after).enumerate() {
        if b.0.is_ascii_alphabetic() || "@&#+|".contains(b.0) {
            assert_eq!(b.0, a.0, "cell {k} of her was lost in the fog");
        }
    }
}

// ------------------------------------------------------------ when it comes

/// Weather and fog alone for `hours`, on each of `seeds`: how many of them sight a bank.
fn sighted(seeds: u64, hours: f64, wind: (f32, f32)) -> usize {
    let t0 = 10.0 * 3600.0;
    (0..seeds)
        .filter(|&seed| {
            let (mut w, mut f) = (Weather::new(seed, wind, t0), Fog::new(seed, t0));
            let mut t = t0;
            let mut seen = false;
            while t < t0 + hours * 3600.0 {
                t += 2.0;
                w.step(t, 2.0);
                let was = f.banks.len();
                f.step(t, 2.0, w.wind, (3000.0, 5000.0));
                if f.banks.len() > was {
                    // Fog forms only where it is damp and blows less than fourteen knots.
                    assert!(f.damp(t) > fog::DAMP && w.speed < fog::TORN_OVER, "seed {seed}: a bank in a wind of {:.1} m/s, damp {:.2}", w.speed, f.damp(t));
                }
                seen |= f.nearest(3000.0, 5000.0).is_some();
            }
            seen
        })
        .count()
}

#[test]
fn fog_comes_seldom_in_a_fresh_breeze_and_often_in_a_light_one() {
    // The first hour of a hundred games, in the scenarios' fresh breeze and in the fog scenario's gentle one.
    let (fresh, light) = (sighted(100, 1.0, (2.0, -8.5)), sighted(100, 1.0, (0.9, 4.7)));
    assert!((1..20).contains(&fresh), "{fresh} of 100 games in a fresh breeze sight a bank within the hour");
    assert!((20..55).contains(&light), "{light} of 100 in a gentle one");
}

#[test]
fn the_same_seed_gives_the_same_fog() {
    let t0 = 0.0;
    let go = |seed: u64| {
        let mut f = Fog::new(seed, t0);
        f.damp_until = f64::MAX;
        for k in 1..7200 {
            f.step(k as f64, 1.0, (0.5, 4.0), (3000.0, 5000.0));
        }
        f.banks.iter().map(|b| (b.x, b.y, b.top, b.visibility)).collect::<Vec<_>>()
    };
    let (a, b, c) = (go(9), go(9), go(10));
    assert!(!a.is_empty() && a == b, "{a:?} {b:?}");
    assert_ne!(a, c);
}
