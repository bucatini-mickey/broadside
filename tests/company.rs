//! Ships in company (`company`): tacking in succession (signal 5) and wearing together (signal 6) (SIG-03); a place
//! to windward beaten up to, and a place kept when no signal holds a captain to it any more (CAP-10); and ships that
//! keep clear of each other while they do it.

use broadside::about::{Tally, Way};
use broadside::ai::{Mission, LINE_GAP};
use broadside::company::{Line, Place};
use broadside::game::{Game, Scenario, SECS};
use broadside::ship::wrap;
use broadside::signals::{Addressee, Request};
use broadside::weather::Weather;
use std::f32::consts::PI;

const KNOT: f32 = 0.5144;

/// Your sloop (0) by the wind on the starboard tack with two brigs (1, 2) in line astern of her, a steady wind of so
/// many knots, and captains who think every three seconds and hold an order for six minutes.
fn line(seed: u64, knots: f32) -> Game {
    let mut g = Game::new(Scenario::Company(None), seed);
    let k = knots * KNOT / g.wind.0.hypot(g.wind.1);
    g.weather = Weather::steady((g.wind.0 * k, g.wind.1 * k), g.time);
    g.wind = g.weather.wind;
    g.sea.settle(g.wind);
    for c in g.captains.iter_mut().flatten() {
        (c.wit, c.discipline) = (1.0, 1.0);
    }
    g
}

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / SECS as f32) as usize {
        g.tick();
    }
}

/// Run on until something has happened; how long it took (s).
fn until(g: &mut Game, most: f32, what: &str, mut done: impl FnMut(&Game) -> bool) -> f32 {
    for k in 0..(most / SECS as f32) as usize {
        if done(g) {
            return k as f32 * SECS as f32;
        }
        g.tick();
    }
    panic!("{what}: not in {most} s\n{}", said(g));
}

fn ask(g: &mut Game, number: u8, to: Addressee) {
    g.ships[0].orders.signal = Some(Request { number, to, reply: false });
}

/// Make a signal to the squadron, and run on until it has come down.
fn made(g: &mut Game, number: u8) {
    let hoists = g.ships[0].hoists;
    ask(g, number, Addressee::Squadron);
    until(g, 200.0, "the signal is made and comes down", |g| g.ships[0].hoists > hoists && g.ships[0].flying.is_none());
}

fn said(g: &Game) -> String {
    g.log.lines.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join("\n")
}

fn eye(g: &Game) -> f32 {
    g.wind.0.atan2(-g.wind.1) + PI
}

/// The tack ship `i` is on: +1 the larboard, -1 the starboard.
fn tack(g: &Game, i: usize) -> f32 {
    wrap(g.ships[i].craft.heading - eye(g)).signum()
}

fn apart(g: &Game, i: usize, j: usize) -> f32 {
    (g.ships[i].craft.x - g.ships[j].craft.x).hypot(g.ships[i].craft.y - g.ships[j].craft.y)
}

/// The nearest any two of the three are to each other (m, centre to centre).
fn nearest(g: &Game) -> f32 {
    apart(g, 0, 1).min(apart(g, 0, 2)).min(apart(g, 1, 2))
}

/// Where ship `i` is from the flagship: so many metres ahead of her, along her course, and on her starboard hand.
fn from_flagship(g: &Game, i: usize) -> (f32, f32) {
    let (l, c) = (&g.ships[0].craft, &g.ships[i].craft);
    let (dx, dy) = (c.x - l.x, c.y - l.y);
    (dx * l.heading.sin() - dy * l.heading.cos(), dx * l.heading.cos() + dy * l.heading.sin())
}

// ------------------------------------------------------------ No. 5, tack in succession

#[test]
fn a_line_tacks_in_succession_each_about_where_the_flagship_did() {
    for seed in [1, 2] {
        let mut g = line(seed, 17.0);
        run(&mut g, 60.0);
        made(&mut g, 5);
        assert!([1, 2].iter().all(|&i| matches!(g.captains[i].as_ref().unwrap().mission, Mission::Succession(0))));
        // They have read it, and stand on in the line: it is the flagship that begins.
        run(&mut g, 40.0);
        assert!([1, 2].iter().all(|&i| g.ships[i].about.is_none() && g.ships[i].turn.is_none()), "seed {seed}: nobody goes before her");
        g.ships[0].orders.about = Some(Way::Tack);
        let (mut near, mut through) = (f32::MAX, None);
        for _ in 0..(480.0 / SECS) as usize {
            g.tick();
            near = near.min(nearest(&g));
            if tack(&g, 0) > 0.0 {
                through.get_or_insert(g.time);
            }
        }
        // Each of them tacked, once, after the one ahead of her, when the flagship was through the wind; and within a
        // cable and a half of where she put her helm down.
        let turns: Vec<_> = (0..3).map(|i| g.ships[i].turn.unwrap_or_else(|| panic!("seed {seed}: ship {i} has not gone about\n{}", said(&g)))).collect();
        for i in [1, 2] {
            assert_eq!(g.ships[i].gone_about, Tally { tacked: 1, ..Tally::default() }, "seed {seed}, ship {i}");
            let off = (turns[i].at.0 - turns[0].at.0).hypot(turns[i].at.1 - turns[0].at.1);
            assert!(turns[i].when > turns[i - 1].when + 20.0 && turns[i].when > through.unwrap(), "seed {seed}: in succession: {turns:?}");
            assert!(off < 280.0, "seed {seed}: ship {i} went about {off:.0} m from where the flagship did");
        }
        assert!(near > 32.0 && g.fouls.is_empty() && g.parted.is_empty(), "seed {seed}: they went clear of each other, {near:.0} m at the nearest");
        // And they are in line again on the other tack, in the order they had.
        let (one, two) = (from_flagship(&g, 1), from_flagship(&g, 2));
        assert!((0..3).all(|i| tack(&g, i) > 0.0 && g.ships[i].about.is_none()));
        assert!(two.0 < one.0 - 60.0 && one.0 < -100.0 && one.1.abs() < 150.0 && two.1.abs() < 300.0, "seed {seed}: {one:?}, {two:?} from the flagship");
        let log = said(&g);
        for i in [1, 2] {
            let name = &g.ships[i].name;
            assert!(log.contains(&format!("The {name} puts her helm down")) && log.contains(&format!("The {name} is about, on the larboard tack.")), "{log}");
        }
        assert!(matches!(g.captains[2].as_ref().unwrap().mission, Mission::Station(0, gap) if gap == 2.0 * LINE_GAP));
    }
}

#[test]
fn if_the_flagship_misses_stays_they_stand_on_and_if_she_wears_they_wear_after_her() {
    let mut g = line(4, 17.0);
    // Under so little sail she will not stay.
    g.ships[0].orders.sail = 0.35;
    run(&mut g, 120.0);
    made(&mut g, 5);
    g.ships[0].orders.about = Some(Way::Tack);
    until(&mut g, 400.0, "she misses stays", |g| g.ships[0].gone_about.missed > 0);
    for i in [1, 2] {
        assert!(tack(&g, i) < 0.0 && g.ships[i].turn.is_none() && g.ships[i].gone_about == Tally::default(), "ship {i} stands on after her");
    }
    assert!(g.fouls.is_empty());
    // She wears instead, and each of them does so where she did.
    g.ships[0].orders.sail = 0.75;
    g.ships[0].orders.about = Some(Way::Wear);
    until(&mut g, 600.0, "they are all about", |g| (0..3).all(|i| tack(g, i) > 0.0 && g.ships[i].about.is_none()));
    for i in [1, 2] {
        assert_eq!(g.ships[i].gone_about, Tally { wore: 1, ..Tally::default() }, "ship {i}");
    }
    assert!(g.fouls.is_empty() && g.parted.is_empty());
}

#[test]
fn a_consort_who_misses_stays_wears_and_the_ship_astern_goes_about_clear_of_her() {
    let mut g = line(3, 17.0);
    run(&mut g, 60.0);
    made(&mut g, 5);
    g.ships[0].orders.about = Some(Way::Tack);
    let mut near = f32::MAX;
    until(&mut g, 1200.0, "they are all about", |g| {
        near = near.min(nearest(g));
        (0..3).all(|i| tack(g, i) > 0.0 && g.ships[i].about.is_none())
    });
    assert_eq!(g.ships[1].gone_about.missed, 0, "(left to herself she stays)");
    // Again; but the first brig loses her way and most of her canvas as her helm goes down, and cannot get through the
    // wind.
    let mut g = line(3, 17.0);
    run(&mut g, 60.0);
    made(&mut g, 5);
    g.ships[0].orders.about = Some(Way::Tack);
    until(&mut g, 400.0, "her helm goes down", |g| g.ships[1].turn.is_some());
    g.ships[1].craft.vx *= 0.3;
    g.ships[1].craft.vy *= 0.3;
    for _ in 0..(400.0 / SECS) as usize {
        if g.ships[1].gone_about.missed > 0 {
            break;
        }
        g.ships[1].set = g.ships[1].set.min(0.1);
        g.tick();
    }
    assert_eq!(g.ships[1].gone_about.missed, 1, "she misses stays\n{}", said(&g));
    let mut near = near;
    until(&mut g, 1200.0, "they are all about", |g| {
        near = near.min(nearest(g));
        (0..3).all(|i| tack(g, i) > 0.0 && g.ships[i].about.is_none())
    });
    assert_eq!((g.ships[1].gone_about.wore, g.ships[1].gone_about.tacked), (1, 0), "she wears instead");
    assert!(near > 32.0 && g.fouls.is_empty() && g.parted.is_empty(), "{near:.0} m at the nearest");
}

// ------------------------------------------------------------ No. 6, wear together

#[test]
fn they_wear_together_as_the_flags_come_down_and_keep_their_places_on_her() {
    for seed in [1, 2] {
        let mut g = line(seed, 17.0);
        run(&mut g, 60.0);
        ask(&mut g, 6, Addressee::Squadron);
        until(&mut g, 120.0, "both have answered", |g| g.ships[0].flying.as_ref().is_some_and(|f| f.answered.len() == 2));
        // While it flies nobody stirs.
        until(&mut g, 200.0, "it comes down", |g| {
            assert!([1, 2].iter().all(|&i| g.ships[i].about.is_none() && tack(g, i) < 0.0), "seed {seed}: not before the flags come down");
            g.ships[0].flying.is_none()
        });
        let (down, was) = (g.time, [1, 2].map(|i| (g.ships[i].craft.x - g.ships[0].craft.x, g.ships[i].craft.y - g.ships[0].craft.y)));
        g.ships[0].orders.about = Some(Way::Wear);
        let mut near = f32::MAX;
        until(&mut g, 600.0, "they are all about", |g| {
            near = near.min(nearest(g));
            (0..3).all(|i| tack(g, i) > 0.0 && g.ships[i].about.is_none())
        });
        for i in [1, 2] {
            assert_eq!(g.ships[i].gone_about, Tally { wore: 1, ..Tally::default() }, "seed {seed}, ship {i}");
            let when = g.ships[i].turn.unwrap().when;
            assert!(when - down < 20.0, "seed {seed}: ship {i} bore up {:.0} s after the flags came down", when - down);
            assert!(matches!(g.captains[i].as_ref().unwrap().line, Some(Line { on: 0, place: Place::Off(..) })));
        }
        assert!(near > 32.0 && g.fouls.is_empty() && g.parted.is_empty(), "seed {seed}: {near:.0} m at the nearest");
        // A while after, each has the bearing and the distance of her that he had.
        run(&mut g, 420.0);
        for i in [1, 2] {
            let now = (g.ships[i].craft.x - g.ships[0].craft.x, g.ships[i].craft.y - g.ships[0].craft.y);
            let off = (now.0 - was[i - 1].0).hypot(now.1 - was[i - 1].1);
            assert!(off < 200.0 && tack(&g, i) > 0.0, "seed {seed}: ship {i} is {off:.0} m from her place");
        }
    }
}

#[test]
fn a_signal_to_one_ship_puts_her_about_alone_and_at_once() {
    for (number, tacked, wore) in [(5, 1, 0), (6, 0, 1)] {
        let mut g = line(2, 17.0);
        run(&mut g, 60.0);
        ask(&mut g, number, Addressee::Ship(2));
        until(&mut g, 500.0, "she is about", |g| tack(g, 2) > 0.0 && g.ships[2].about.is_none());
        assert_eq!(g.ships[2].gone_about, Tally { tacked, wore, ..Tally::default() }, "No. {number}");
        assert!([0, 1].iter().all(|&i| tack(&g, i) < 0.0 && g.ships[i].gone_about == Tally::default()), "No. {number}: the others stand on");
        assert!(g.fouls.is_empty());
    }
}

// ------------------------------------------------------------ station

#[test]
fn a_captain_beats_up_to_a_place_to_windward_and_lies_to_there() {
    let mut g = line(1, 17.0);
    // The flagship is hove to, and the first brig half a mile to leeward of her.
    g.ships[0].orders.heave_to = true;
    let e = eye(&g);
    g.ships[1].craft.x -= 900.0 * e.sin();
    g.ships[1].craft.y += 900.0 * e.cos();
    let up = |g: &Game| (g.ships[1].craft.x - g.ships[0].craft.x) * e.sin() - (g.ships[1].craft.y - g.ships[0].craft.y) * e.cos();
    let from = up(&g);
    let took = until(&mut g, 2400.0, "he is up with her and lies to", |g| g.ships[1].orders.heave_to);
    let c = &g.ships[1].gone_about;
    assert!(c.tacked + c.wore >= 2, "he makes boards for it: {c:?} in {took:.0} s");
    assert!(up(&g) > from + 600.0 && apart(&g, 0, 1) < 450.0, "from {from:.0} m to {:.0} m up the wind of her, {:.0} m off", up(&g), apart(&g, 0, 1));
    // She gets under way again, and so does he.
    g.ships[0].orders.heave_to = false;
    until(&mut g, 300.0, "he gets under way after her", |g| !g.ships[1].orders.heave_to);
    assert!(g.fouls.is_empty());
}

#[test]
fn he_keeps_his_place_in_the_line_when_the_signal_no_longer_holds_him() {
    let mut g = line(2, 17.0);
    for c in g.captains.iter_mut().flatten() {
        (c.discipline, c.line, c.mission) = (0.0, None, Mission::Cruise);
    }
    run(&mut g, 10.0);
    assert!(matches!(g.captains[1].as_ref().unwrap().mission, Mission::Cruise), "(nobody has given him one)");
    ask(&mut g, 2, Addressee::Squadron);
    until(&mut g, 200.0, "he has read it", |g| g.captains[1].as_ref().unwrap().held.is_some_and(|h| h.understood));
    until(&mut g, 400.0, "it lapses", |g| g.captains[1].as_ref().unwrap().held.is_none());
    run(&mut g, 30.0);
    let c = g.captains[1].as_ref().unwrap();
    assert!(matches!(c.mission, Mission::Station(0, gap) if gap == LINE_GAP), "{}", c.describe());
}
