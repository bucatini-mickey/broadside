//! The helm bug: the cutter and the gunboat (all fore-and-aft canvas) did not
//! answer the helm, or make way, on any point of sail, because the sheet of a
//! fore-and-aft sail was set from the angle of the wind's *vector* instead of
//! the angle it blows *from*: on a run the boom was hauled amidships and on
//! the beat it was veered right out. Boom and sheet now follow the old
//! seaman's rule, the boom half way between the wind and the keel line.

use broadside::data;
use broadside::game::{Game, Scenario, SECS};
use broadside::ship::wrap;
use std::f32::consts::{PI, TAU};

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / SECS as f32) as usize {
        g.tick();
    }
}

fn speed(g: &Game) -> f32 {
    g.ships[0].craft.vx.hypot(g.ships[0].craft.vy)
}

/// A ship of `key` on a course `off` radians off the wind (positive: wind
/// over her larboard side, whichever), already lying on it, at full canvas.
fn on_course(key: &str, off: f32) -> (Game, f32) {
    let i = data::load_all().iter().position(|c| c.key == key).unwrap();
    let mut g = Game::new(Scenario::FreeSailing(i), 4);
    let from = g.wind.0.atan2(-g.wind.1) + PI;
    let course = (from + off).rem_euclid(TAU);
    g.ships[0].craft.heading = course;
    g.ships[0].orders.course = Some(course);
    g.ships[0].orders.sail = 1.0;
    (g, from)
}

const CLASSES: [&str; 7] = ["cutter_8", "gunboat_24", "sloop_18", "brig_14", "frigate_38", "ship_of_the_line_74", "first_rate_100"];

#[test]
fn every_class_makes_way_on_a_reach_and_a_run() {
    for key in CLASSES {
        for off in [100f32, -150.0] {
            let (mut g, _) = on_course(key, off.to_radians());
            run(&mut g, 150.0);
            assert!(speed(&g) > 2.5, "{key}, {off} deg off the wind: only {:.2} m/s after 150 s", speed(&g));
        }
    }
}

#[test]
fn every_class_answers_the_helm_and_holds_the_new_course() {
    for key in CLASSES {
        let (mut g, from) = on_course(key, 100f32.to_radians());
        run(&mut g, 90.0);
        // Bear away onto a broad reach, fifty degrees off.
        let next = (from + 150f32.to_radians()).rem_euclid(TAU);
        g.ships[0].orders.course = Some(next);
        run(&mut g, 120.0);
        let err = wrap(next - g.ships[0].craft.heading).to_degrees();
        assert!(err.abs() < 8.0, "{key}: {err:.0} deg off the course she was given after two minutes");
        assert!(speed(&g) > 2.5, "{key}: {:.2} m/s on the new course", speed(&g));
    }
}

#[test]
fn a_cutter_does_better_than_a_walking_pace_close_hauled() {
    // Weatherly: the cutter can be held within about seven points of the wind (not in irons).
    let (mut g, from) = on_course("cutter_8", 60f32.to_radians());
    run(&mut g, 150.0);
    let err = wrap(from + 60f32.to_radians() - g.ships[0].craft.heading).to_degrees();
    assert!(err.abs() < 12.0, "the cutter fell {err:.0} deg off her close-hauled course");
    assert!(speed(&g) > 2.5, "{:.2} m/s close-hauled", speed(&g));
}
