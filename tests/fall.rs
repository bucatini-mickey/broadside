//! The fall of shot (GUN-19, GUN-20, SGT-18): the gun captain's preview of where his ball
//! would go, the spotter's call of where each volley fell, and the guns walking their fire
//! onto her by it.

use broadside::crew::{skill_index, Role};
use broadside::drill::READY;
use broadside::fall::{self, Splash, Verdict};
use broadside::game::{Game, Scenario};
use broadside::glass;
use broadside::ship::{Fire, Judging};
use tachyon::ballistics::V3;

/// A flight in a straight line from `from` to `to` at a height `z0` falling to `z1`, a point every few metres.
fn track(from: (f32, f32), to: (f32, f32), z0: f32, z1: f32) -> Vec<V3> {
    let n = ((to.0 - from.0).hypot(to.1 - from.1) / 4.0).ceil().max(2.0) as usize;
    (0..=n).map(|k| {
        let t = k as f32 / n as f32;
        [from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t, z0 + (z1 - z0) * t]
    }).collect()
}

/// Hold the stranger `range` metres off her starboard beam, lying still, and her own hull upright
/// on an even keel (so that what the guns do is the gun captains' doing and not the sea's).
fn hold(g: &mut Game, range: f32) {
    let (fwd, stbd) = g.ships[0].craft.axes();
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.ships[1].craft.x = x + stbd.0 * range;
    g.ships[1].craft.y = y + stbd.1 * range;
    g.ships[1].craft.heading = (fwd.0).atan2(-fwd.1);
    g.ships[1].craft.vx = 0.0;
    g.ships[1].craft.vy = 0.0;
    let c = &mut g.ships[0].craft;
    (c.roll, c.roll_v, c.pitch, c.pitch_v) = (0.0, 0.0, 0.0, 0.0);
}

/// A brace of ships lying still, the stranger `range` metres off her starboard beam, her guns manned
/// and laid on her (the battery reckoning her range `bias` too long, if said), until one gun is loaded
/// and laid.
fn laid(seed: u64, range: f32, bias: Option<f32>) -> Game {
    let mut g = Game::new(Scenario::Action, seed);
    g.captains[1] = None;
    g.ships[1].orders.sail = 0.0;
    g.ships[0].orders.quarters = true;
    g.ships[0].orders.target = Some(1);
    if let Some(bias) = bias {
        g.ships[0].judging = Some(Judging { target: 1, bias, corrections: 0 });
    }
    for _ in 0..400 {
        hold(&mut g, range);
        g.tick();
        let mark = g.mark_of(1).unwrap();
        if g.ships[0].gun_to_bear(mark).is_some() {
            return g;
        }
    }
    panic!("no gun was laid in two hundred seconds");
}

#[test]
fn the_gun_captain_will_not_answer_off_quarters_or_with_no_mark() {
    let mut g = Game::new(Scenario::Action, 3);
    assert!(fall::preview(&g).unwrap_err().contains("quarters"));
    g.ships[0].orders.quarters = true;
    assert!(fall::preview(&g).unwrap_err().contains("mark"));
    g.ships[0].orders.target = Some(1);
    // Nobody has reached the guns yet, so none is loaded and laid.
    assert!(fall::preview(&g).is_err());
}

#[test]
fn the_preview_touches_nothing_and_comes_down_where_the_ball_does() {
    let mut g = laid(11, 450.0, Some(-0.4));
    let mark = g.mark_of(1).unwrap();
    let gun = g.ships[0].gun_to_bear(mark).unwrap();
    assert!(g.ships[0].guns[gun].step >= READY);
    let (shots, x, y, heading) = (g.shots.shots.len(), g.ships[0].craft.x, g.ships[0].craft.y, g.ships[0].craft.heading);
    let p = fall::preview(&g).expect("a gun is laid");
    assert_eq!((g.shots.shots.len(), g.ships[0].craft.x, g.ships[0].craft.y, g.ships[0].craft.heading), (shots, x, y, heading), "the dry run must create nothing and move nothing");
    assert_eq!(p.gun, gun);
    assert!(p.range > 100.0 && p.range < 2500.0 && p.flight > 0.2 && p.apex >= 0.0, "{p:?}");
    assert!(p.spread > 0.05 * p.range - 0.01 && p.spread < 0.25 * p.range + 0.01, "{p:?}");
    let words = p.words(&g.ships[0]);
    assert!(words.contains("No. ") && words.contains("m (+-") && words.contains("it "), "{words}");
    // Now fire that very ball and see where it first meets the sea.
    let ball = g.ships[0].ball_for(p.gun, g.ships[0].guns[p.gun].train, g.ships[0].guns[p.gun].elevation, true);
    g.marks.clear();
    g.shots.fire(ball);
    let mut contact = None;
    for _ in 0..40 {
        g.tick();
        if let Some(m) = g.marks.iter().find(|m| m.ch == 'o' || m.ch == '^') {
            contact = Some(m.at);
            break;
        }
    }
    let at = contact.expect("the ball came down on the sea");
    let off = (at[0] - p.splash[0]).hypot(at[1] - p.splash[1]);
    // The sea is not a flat plane (waves lift or drop the surface a metre or two on a shallow descent).
    assert!(off < 20.0 + 0.1 * p.range, "the ball came down {off:.0} m from where he said, at {:.0} m", p.range);
}

#[test]
fn the_verdict_says_hull_rigging_over_short_or_wide() {
    let g = Game::new(Scenario::Action, 1805);
    let (guns, her) = (&g.ships[0], &g.ships[1]);
    let sea = g.sea.tide();
    let (deck, top) = glass::heights(her);
    let (cx, cy) = (her.craft.x, her.craft.y);
    // Fired from 400 m to the south-west of her, straight at her, at various heights over her.
    let from = (cx - 283.0, cy + 283.0);
    let past = (cx + 283.0, cy - 283.0);
    let level = |h: f32| track(from, past, sea + h, sea + h);
    assert_eq!(fall::judge(&level(0.5 * deck), sea, her), Verdict::Hull);
    match fall::judge(&level(deck + 2.0), sea, her) {
        Verdict::Rigging(h) => assert!((h - 2.0).abs() < 0.2, "{h}"),
        v => panic!("{v:?}"),
    }
    match fall::judge(&level(top + 15.0), sea, her) {
        Verdict::Over(h) => assert!((h - 15.0).abs() < 0.5, "{h}"),
        v => panic!("{v:?}"),
    }
    // Coming down 150 m before her centre.
    let short = track(from, (cx - 283.0 * 0.375, cy + 283.0 * 0.375), sea + 6.0, sea - 0.5);
    match fall::judge(&short, sea, her) {
        Verdict::Short(m) => assert!(m > 100.0 && m < 150.0, "{m}"),
        v => panic!("{v:?}"),
    }
    // Passing 60 m to one side of her.
    let side = (-0.707 * 60.0, -0.707 * 60.0);
    let wide = track((from.0 + side.0, from.1 + side.1), (past.0 + side.0, past.1 + side.1), sea + 1.0, sea + 1.0);
    match fall::judge(&wide, sea, her) {
        Verdict::Wide(m) => assert!(m.abs() > 30.0 && m.abs() < 70.0, "{m}"),
        v => panic!("{v:?}"),
    }
    assert!(Verdict::Hull.words().contains("strike her hull"));
    assert!(Verdict::Rigging(8.0).words().contains("rigging, not her hull"));
    let _ = guns;
}

#[test]
fn a_green_gun_captains_preview_is_vaguer_than_a_masters() {
    let mut g = laid(11, 450.0, None);
    let mark = g.mark_of(1).unwrap();
    let gun = g.ships[0].gun_to_bear(mark).unwrap();
    let captain = g.ships[0].gun_captain(gun).expect("a gun captain");
    let gl = skill_index("gunlaying");
    g.ships[0].people[captain].skills[gl] = 0.05;
    let green = fall::preview(&g).unwrap().spread;
    g.ships[0].people[captain].skills[gl] = 0.95;
    let master = fall::preview(&g).unwrap().spread;
    assert!(green > 3.0 * master, "green {green:.0} m, master {master:.0} m");
}

#[test]
fn the_guns_walk_their_fire_on_by_what_the_spotter_calls() {
    let mut g = Game::new(Scenario::Action, 7);
    let gl = skill_index("gunlaying");
    for p in g.ships[0].people.iter_mut().filter(|p| p.role == Role::GunCaptain) {
        p.skills[gl] = 0.8;
    }
    let s = &mut g.ships[0];
    s.orders.target = Some(1);
    s.judging = Some(Judging { target: 1, bias: 0.2, corrections: 0 });
    // A volley of four balls fell a fifth of the range over her.
    for _ in 0..4 {
        s.spotted.push(Splash { when: 100.0, target: Some(1), along: 160.0, across: 0.0, range: 800.0 });
    }
    assert!(s.call_fall(100.5).is_none(), "the spotter waits for the volley to fall");
    let call = s.call_fall(102.0).expect("a call");
    assert!(call.starts_with("Over") && call.contains("(4 balls)"), "{call}");
    let j = s.judging.unwrap();
    assert_eq!(j.corrections, 1);
    assert!(j.bias < 0.15 && j.bias > 0.0, "the battery's reckoning moved from +0.20 to {:+.2}", j.bias);
    // A call made on another mark does not change how she judges this one.
    s.judging = Some(Judging { target: 2, bias: 0.2, corrections: 0 });
    s.spotted.push(Splash { when: 110.0, target: Some(1), along: -300.0, across: 0.0, range: 800.0 });
    assert!(s.call_fall(112.0).unwrap().starts_with("Short"));
    assert_eq!(s.judging.unwrap().bias, 0.2);
    // Nothing is left to call.
    assert!(s.call_fall(200.0).is_none() && s.spotted.is_empty());
}

#[test]
fn a_new_mark_is_judged_afresh() {
    let mut g = Game::new(Scenario::Squadron, 9);
    g.ships[0].judging = Some(Judging { target: 3, bias: 0.25, corrections: 4 });
    g.ships[0].orders.quarters = true;
    g.ships[0].orders.target = Some(4);
    // Her guns lay on the new mark: they reckon it afresh, not as the last.
    for _ in 0..360 {
        g.tick();
        if g.ships[0].judging.is_some_and(|j| j.target == 4) {
            break;
        }
    }
    let j = g.ships[0].judging.unwrap();
    assert!(j.target == 4 && j.corrections == 0 && j.bias.abs() <= 0.65 * 0.25 + 1e-4, "{j:?}");
}

/// Ships lying still; a ball with a flight of the given shape is due down; what does the spotter call?
fn call_for(shape: impl Fn(&Game, (f32, f32), (f32, f32), f32, f32) -> Vec<V3>) -> Option<String> {
    let mut g = Game::new(Scenario::Action, 5);
    g.captains[1] = None;
    g.ships[1].orders.sail = 0.0;
    g.ships[0].orders.target = Some(1);
    let (me, her) = ((g.ships[0].craft.x, g.ships[0].craft.y), (g.ships[1].craft.x, g.ships[1].craft.y));
    let (sea, top) = (g.sea.tide(), glass::heights(&g.ships[1]).1);
    let track = shape(&g, me, her, sea, top);
    g.falls.push(broadside::fall::Forecast { shooter: 0, target: Some(1), track, due: g.time });
    for _ in 0..12 {
        g.tick();
        if let Some((l, _)) = g.log.lines.iter().find(|(l, _)| l.contains("Fall of shot:")) {
            return Some(l.clone());
        }
    }
    None
}

/// The point `along` metres on from `me` toward `her` and `across` metres to the right of that line.
fn on_line(me: (f32, f32), her: (f32, f32), along: f32, across: f32) -> (f32, f32) {
    let d = (her.0 - me.0).hypot(her.1 - me.1);
    let u = ((her.0 - me.0) / d, (her.1 - me.1) / d);
    (me.0 + u.0 * along - u.1 * across, me.1 + u.1 * along + u.0 * across)
}

#[test]
fn the_spotter_calls_the_balls_that_miss_and_not_the_ones_that_strike() {
    let d = |me: (f32, f32), her: (f32, f32)| (her.0 - me.0).hypot(her.1 - me.1);
    // Over her trucks and down 200 m beyond her.
    let over = call_for(|_, me, her, sea, top| {
        let (mid, end) = (on_line(me, her, d(me, her) + 100.0, 0.0), on_line(me, her, d(me, her) + 200.0, 0.0));
        track(me, mid, sea + top + 15.0, sea + top + 15.0).into_iter().chain(track(mid, end, sea + top + 15.0, sea - 0.5)).collect()
    })
    .expect("a ball over her is called");
    assert!(over.contains("Over, about 200 m"), "{over}");
    // Down 150 m before her.
    let short = call_for(|_, me, her, sea, _| track(me, on_line(me, her, d(me, her) - 150.0, 0.0), sea + 3.0, sea - 0.5)).expect("a ball short of her is called");
    assert!(short.contains("Short, about 150 m"), "{short}");
    // Passing 80 m to the right of her, over the sea.
    let wide = call_for(|_, me, her, sea, _| track(on_line(me, her, 0.0, 0.0), on_line(me, her, d(me, her) + 100.0, 80.0), sea + 1.5, sea - 0.5)).expect("a ball wide of her is called");
    assert!(wide.contains("right"), "{wide}");
    // Through her hull: the strike is told in the log, and the spotter calls no splash.
    let hit = call_for(|_, me, her, sea, _| track(me, on_line(me, her, d(me, her) + 200.0, 0.0), sea + 1.0, sea + 1.0));
    assert_eq!(hit, None);
}

#[test]
fn a_battery_laid_short_is_told_so_and_brings_her_on() {
    let mut g = laid(22, 420.0, Some(-0.6));
    g.ships[0].orders.fire = Fire::Broadside(1);
    let mut first = None;
    for _ in 0..80 {
        hold(&mut g, 420.0);
        g.tick();
        first = g.log.lines.iter().map(|(l, _)| l.clone()).find(|l| l.contains("Fall of shot:"));
        if first.is_some() {
            break;
        }
    }
    let first = first.expect("the spotter called a volley in forty seconds");
    assert!(first.contains("Short"), "{first}");
    let j = g.ships[0].judging.unwrap();
    assert!(j.corrections >= 1 && j.bias > -0.6, "the battery's reckoning went from -0.60 to {:+.2}", j.bias);
}
