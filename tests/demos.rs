//! The demos build, and something worth seeing happens in each of them soon.

use broadside::demo::{setup, Demo, DEMOS};
use broadside::game::SECS;

fn run(d: Demo, secs: f64) -> broadside::game::Game {
    let (mut g, _ui) = setup(d, 1805);
    for _ in 0..(secs / SECS) as usize {
        g.tick();
    }
    g
}

#[test]
fn every_demo_has_a_key_a_title_and_says_what_to_look_at() {
    for d in DEMOS {
        assert_eq!(Demo::from_key(d.key()), Some(d));
        assert!(!d.title().is_empty() && !d.blurb().is_empty() && !d.look_at().is_empty());
        let (g, _ui) = setup(d, 7);
        assert!(g.log.lines.iter().any(|(l, _)| l.contains("DEMO.")), "{d:?} says nothing in the log");
    }
}

#[test]
fn the_combat_demos_open_fire_within_two_minutes() {
    for d in [Demo::Combat, Demo::Line] {
        let g = run(d, 120.0);
        let falls = g.log.lines.iter().filter(|(l, _)| l.contains("Fall of shot") || l.contains("is struck")).count();
        assert!(falls > 0, "{d:?}: no shot fell in two minutes");
    }
}

#[test]
fn the_boarding_demo_comes_to_blows() {
    let g = run(Demo::Boarding, 60.0);
    let blows: u32 = g.ships.iter().flat_map(|s| s.people.iter()).map(|p| p.fray.blows).sum();
    assert!(blows > 20, "only {blows} blows in a minute alongside");
}

#[test]
fn the_fog_demo_takes_the_brig_then_you_and_the_frigate_loses_you_until_it_has_passed() {
    let (mut g, ui) = setup(Demo::Fog, 1805);
    assert_eq!((g.ships[1].faction, g.ships[2].faction), (0, 1), "a consort and an enemy");
    // As it opens the bank has the brig, and is coming down on you; the frigate and you see each other.
    assert!(!g.in_sight(1) && g.in_sight(2) && g.books[2].in_sight(0) && !g.fog.inside);
    assert!(ui.mpc > 60.0 && g.fog.nearest(g.ships[0].craft.x, g.ships[0].craft.y).is_some_and(|n| n.0 < 500.0));
    let run = |g: &mut broadside::game::Game, secs: f64, done: fn(&broadside::game::Game) -> bool| {
        for k in 0..(secs / SECS) as usize {
            if done(g) {
                return Some(k as f64 * SECS);
            }
            g.tick();
        }
        None
    };
    let closed = run(&mut g, 200.0, |g| g.fog.inside).expect("the fog never reached you");
    assert!(closed > 40.0, "not at once: {closed:.0} s to look about you");
    run(&mut g, 60.0, |g| !g.books[2].in_sight(0)).expect("the frigate still has you");
    // Your signal has flown and come down, and the brig never read it.
    assert!(g.ships[1].made_out.is_empty());
    run(&mut g, 120.0, |g| g.log.lines.iter().any(|(l, _)| l.contains("never made it out for the fog"))).expect("nobody said why the signal went unanswered");
    // It goes by, and you have them both again.
    run(&mut g, 420.0, |g| !g.fog.inside && g.in_sight(1) && g.in_sight(2)).expect("the fog never cleared");
}

#[test]
fn the_crew_demo_changes_the_watch_at_noon() {
    let (mut g, _ui) = setup(Demo::Crew, 1805);
    let below = |g: &broadside::game::Game| {
        let s = g.you();
        s.people.iter().filter(|p| p.starboard_watch).filter_map(|p| s.pos_of(p)).map(|p| p.z).sum::<i32>()
    };
    for _ in 0..20 {
        g.tick();
    }
    let before = below(&g);
    for _ in 0..(360.0 / SECS) as usize {
        g.tick();
    }
    assert_ne!(before, below(&g), "the starboard watch did not move at the change of watch");
}
