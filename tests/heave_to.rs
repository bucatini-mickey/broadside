//! Heaving to (SAIL-10): the foretopsail laid aback against the main and the
//! helm kept to windward, so that she lies with little way, her head about
//! five points off the wind, until she is ordered under way again.

use broadside::data;
use broadside::game::{Game, Scenario, SECS};
use broadside::ship::{wrap, HOVE_TO_SAIL};
use std::f32::consts::{PI, TAU};

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / SECS as f32) as usize {
        g.tick();
    }
}

fn speed(g: &Game) -> f32 {
    g.ships[0].craft.vx.hypot(g.ships[0].craft.vy)
}

/// Sail a ship on a reach (`side` = +1 with the wind on the larboard beam
/// ... whichever), then heave her to; say what happened.
fn heave(class_key: &str, side: f32) -> (f32, f32, f32, f32, Game) {
    let i = data::load_all().iter().position(|c| c.key == class_key).unwrap();
    let mut g = Game::new(Scenario::FreeSailing(i), 4);
    let from = g.wind.0.atan2(-g.wind.1) + PI;
    g.ships[0].orders.course = Some((from + side * 100f32.to_radians()).rem_euclid(TAU));
    g.ships[0].orders.sail = 1.0;
    run(&mut g, 180.0);
    let before = speed(&g);
    g.ships[0].orders.heave_to = true;
    run(&mut g, 240.0);
    let rel = wrap(g.ships[0].craft.heading - from);
    (before, speed(&g), rel, g.ships[0].set, g)
}

#[test]
fn a_big_ship_hove_to_loses_most_of_her_way_and_lies_off_the_wind_on_her_tack() {
    for key in ["frigate_38", "ship_of_the_line_74"] {
        for side in [1.0f32, -1.0] {
            let (before, after, rel, set, _) = heave(key, side);
            assert!(before > 2.5, "{key}: she was under way ({before:.1} m/s)");
            assert!(after < 0.45 * before, "{key} tack {side}: {after:.2} m/s hove to, was {before:.2}");
            assert!(rel * side > 40f32.to_radians() && rel * side < 90f32.to_radians(), "{key} tack {side}: head {:.0} deg off the wind", rel.to_degrees());
            assert!(set <= HOVE_TO_SAIL + 0.02, "{key}: {set:.2} of her canvas still set");
        }
    }
}

#[test]
fn ordered_under_way_again_she_gathers_way() {
    let (_, hove, _, _, mut g) = heave("frigate_38", 1.0);
    g.ships[0].orders.heave_to = false;
    let from = g.wind.0.atan2(-g.wind.1) + PI;
    g.ships[0].orders.course = Some((from + 100f32.to_radians()).rem_euclid(TAU));
    g.ships[0].orders.sail = 1.0;
    run(&mut g, 200.0);
    assert!(speed(&g) > 2.0 * hove, "{:.2} m/s after, {hove:.2} hove to", speed(&g));
    assert!(g.ships[0].set > 0.9, "all sail set again");
}

#[test]
fn the_fore_sail_is_laid_aback_against_the_rest() {
    let (_, _, _, _, g) = heave("frigate_38", 1.0);
    let foils: Vec<(String, f32, f32)> = g.ships[0].craft.foils.iter().filter(|f| f.medium == tachyon::craft::Medium::Air).map(|f| (f.name.clone(), f.angle, f.set)).collect();
    let fore = foils.iter().find(|f| f.0 == "fore").unwrap();
    let main = foils.iter().find(|f| f.0 == "main").unwrap();
    assert!(fore.1 * main.1 < 0.0, "fore {:.2} and main {:.2} are braced opposite ways", fore.1, main.1);
    assert!(foils.iter().filter(|f| f.0 == "jib" || f.0 == "spanker").all(|f| f.2 == 0.0), "headsails and spanker are in");
}

#[test]
fn a_cutter_and_a_gunboat_hove_to_spill_their_mains_slow_down_and_lie_off_the_wind() {
    // Once the helm bug was fixed (tests/helm.rs) they sailed, so they can be hove to: the jib laid aback,
    // the main let fly. They lose most of their way, and head up to the wind's quarter, then fall off as
    // the helm loses way (as the brigs and sloops do; not tuned).
    for key in ["cutter_8", "gunboat_24"] {
        for side in [1.0f32, -1.0] {
            let i = data::load_all().iter().position(|c| c.key == key).unwrap();
            let mut g = Game::new(Scenario::FreeSailing(i), 4);
            let from = g.wind.0.atan2(-g.wind.1) + PI;
            let course = (from + side * 100f32.to_radians()).rem_euclid(TAU);
            g.ships[0].craft.heading = course;
            g.ships[0].orders.course = Some(course);
            g.ships[0].orders.sail = 1.0;
            run(&mut g, 180.0);
            let before = speed(&g);
            assert!(before > 3.0, "{key}: under way at {before:.1} m/s");
            g.ships[0].orders.heave_to = true;
            run(&mut g, 120.0);
            let rel = wrap(g.ships[0].craft.heading - from) * side;
            assert!(speed(&g) < 0.6 * before, "{key} tack {side}: {:.2} m/s hove to, was {before:.2}", speed(&g));
            assert!(rel > 40f32.to_radians() && rel < 125f32.to_radians(), "{key} tack {side}: head {:.0} deg off the wind", rel.to_degrees());
            let main = g.ships[0].craft.foils.iter().find(|f| f.name == "mainsail").unwrap();
            assert!(main.set < 0.2 * g.ships[0].set.max(0.1) + 0.06, "{key}: her main is let fly ({:.2} set)", main.set);
        }
    }
}
