//! Going about: tacking as an evolution of the hands, step by step, that can fail (SAIL-08), and
//! wearing, that does not (SAIL-09); captains who choose between them and cope when a tack fails.

use broadside::about::{self, Gang, Step, Tally, Way};
use broadside::ai::{self, Captain, Mission};
use broadside::crew::Role;
use broadside::data;
use broadside::game::{Game, Scenario, SECS};
use broadside::mess::Business;
use broadside::screen;
use broadside::ship::wrap;
use broadside::weather::Weather;
use std::f32::consts::{PI, TAU};

const CLASSES: [&str; 7] = ["gunboat_24", "cutter_8", "brig_14", "sloop_18", "frigate_38", "ship_of_the_line_74", "first_rate_100"];
const KNOT: f32 = 0.5144;

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / SECS as f32) as usize {
        g.tick();
    }
}

/// Compass bearing the wind blows from.
fn eye(g: &Game) -> f32 {
    g.wind.0.atan2(-g.wind.1) + PI
}

/// Her head from the wind's eye (degrees, + on the larboard tack).
fn rel(g: &Game, i: usize) -> f32 {
    wrap(g.ships[i].craft.heading - eye(g)).to_degrees()
}

/// A steady wind of so many knots from where it blew, and the sea it raises.
fn blow(g: &mut Game, knots: f32) {
    let k = knots * KNOT / g.wind.0.hypot(g.wind.1);
    g.weather = Weather::steady((g.wind.0 * k, g.wind.1 * k), g.time);
    g.wind = g.weather.wind;
    g.sea.settle(g.wind);
}

/// A ship of `key` by herself, close-hauled on one tack (`side` +1 larboard) with `sail` set in a steady wind of
/// `knots`, and way on her.
fn by_the_wind(key: &str, side: f32, sail: f32, knots: f32, seed: u64) -> Game {
    let i = data::load_all().iter().position(|c| c.key == key).unwrap();
    let mut g = Game::new(Scenario::FreeSailing(i), seed);
    blow(&mut g, knots);
    let course = (eye(&g) + side * ai::pointing(&g.ships[0])).rem_euclid(TAU);
    let you = &mut g.ships[0];
    you.craft.heading = course;
    (you.orders.course, you.orders.sail, you.set) = (Some(course), sail, sail);
    run(&mut g, 120.0);
    g
}

/// Give the order and see it through: every step she was in, the least and the most of |rel| (degrees) on the
/// way, and the seconds it took, till she is under way again.
fn see_through(g: &mut Game, way: Way) -> (Vec<Step>, f32, f32, f32) {
    g.ships[0].orders.about = Some(way);
    let (mut steps, mut least, mut most, mut secs) = (Vec::new(), 180f32, 0f32, 0.0);
    while secs < 900.0 {
        g.tick();
        secs += SECS as f32;
        let r = rel(g, 0).abs();
        (least, most) = (least.min(r), most.max(r));
        match &g.ships[0].about {
            Some(a) if steps.last() != Some(&a.step) => steps.push(a.step),
            Some(_) => {}
            None => return (steps, least, most, secs),
        }
    }
    panic!("still at it after {secs} s: {:?}", g.ships[0].about.as_ref().map(|a| (a.way, a.step)));
}

fn said(g: &Game) -> String {
    g.log.lines.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join("\n")
}

/// The angle a sail is held at (radians from the keel line).
fn angle(g: &Game, sail: &str) -> f32 {
    g.ships[0].craft.foils.iter().find(|f| f.name == sail).unwrap().angle
}

#[test]
fn she_goes_about_step_by_step_with_her_bow_through_the_wind() {
    let mut g = by_the_wind("sloop_18", 1.0, 1.0, 17.0, 4);
    let (steps, least, most, secs) = see_through(&mut g, Way::Tack);
    assert_eq!(steps, [Step::Ready, Step::Helm, Step::After, Step::Fore, Step::Fills]);
    assert!(least < 3.0 && most < 130.0, "her bow went through the wind and never her stern ({least:.0} to {most:.0} deg off it)");
    assert!((90.0..300.0).contains(&secs), "a matter of minutes: {secs} s");
    // She is on the other tack, by the wind, with way on her, and is steered so.
    let you = &g.ships[0];
    assert_eq!(you.gone_about, Tally { tacked: 1, ..Tally::default() });
    let course = wrap(you.orders.course.unwrap() - eye(&g)).to_degrees();
    assert!((-75.0..-66.0).contains(&course), "close-hauled on the starboard tack: {course:.0} deg off the wind");
    assert!(you.craft.speed() > 0.8);
    run(&mut g, 120.0);
    assert!((-80.0..-60.0).contains(&rel(&g, 0)), "{:.0} deg", rel(&g, 0));
    // Every word was given, in its order.
    let log = said(&g);
    let words = ["\"Ready about!\"", "\"Helm's a-lee!\"", "\"Mainsail haul!\"", "\"Let go and haul!\"", "She is about, on the starboard tack"];
    let at: Vec<usize> = words.iter().map(|w| log.find(w).unwrap_or_else(|| panic!("{w} in:\n{log}"))).collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
}

#[test]
fn the_after_yards_swing_first_and_then_the_head_yards() {
    let mut g = by_the_wind("frigate_38", -1.0, 1.0, 17.0, 5);
    let braced = |g: &Game| (angle(g, "fore"), angle(g, "main"), angle(g, "mizzen"));
    let was = braced(&g);
    g.ships[0].orders.about = Some(Way::Tack);
    let mut seen = Vec::new();
    for _ in 0..1200 {
        g.tick();
        let Some(a) = &g.ships[0].about else { break };
        let (fore, main, mizzen) = braced(&g);
        assert_eq!(main, mizzen, "the main and mizzen yards go together");
        match a.step {
            Step::Ready | Step::Helm => assert!(fore * was.0 > 0.0 && main * was.0 > 0.0, "nothing is hauled before the word"),
            // The head yards are left as they were, and now aback, while the after yards come round.
            Step::After => {
                assert!((fore - was.0).abs() < 0.02, "the head yards are fast: {fore:.2}, were {:.2}", was.0);
                seen.push(a.round().1);
            }
            Step::Fore => assert!(main * was.0 < 0.0, "the after yards are braced for the new tack"),
            _ => {}
        }
    }
    let fore = angle(&g, "fore");
    assert!(fore * was.0 < 0.0, "the head yards are round too: {fore:.2}");
    // They swing; they do not jump.
    assert!(seen.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] < 0.1) && seen.first() < Some(&0.1) && seen.last() > Some(&0.99), "{seen:?}");
}

#[test]
fn the_hands_run_to_the_braces_and_back_to_what_they_were_doing() {
    let mut g = by_the_wind("brig_14", 1.0, 1.0, 17.0, 4);
    let watch = g.ships[0].starboard_on_deck();
    g.ships[0].orders.about = Some(Way::Tack);
    g.tick();
    let you = &g.ships[0];
    let a = you.about.clone().unwrap();
    let (told, _) = a.muster(you);
    assert!(told as f32 >= about::wants(you), "{told} told off");
    for h in &a.hands {
        let p = &you.people[h.i];
        assert!(p.starboard_watch == watch, "{} is of the watch on deck", p.name());
        assert!(!matches!(p.role, Role::Captain | Role::Helmsman | Role::Lieutenant), "not {}", p.role.name());
        assert_eq!(p.errand.as_ref().map(|e| e.on), Some(Business::Braces));
        assert!(you.layout.braces[h.gang as usize].contains(&h.post.unwrap()));
    }
    let run_there = (0..60).position(|_| {
        g.tick();
        let (told, there) = g.ships[0].about.as_ref().unwrap().muster(&g.ships[0]);
        there * 10 >= told * 8
    });
    assert!(run_there.is_some(), "they are at the braces within half a minute");
    while g.ships[0].about.as_ref().is_some_and(|a| a.step != Step::Fills) {
        g.tick();
    }
    assert!(a.hands.iter().all(|h| g.ships[0].people[h.i].errand.is_none()), "once she is about they are let go");
}

#[test]
fn the_watch_is_not_relieved_nor_sent_to_dinner_in_the_middle_of_it() {
    let i = data::load_all().iter().position(|c| c.key == "brig_14").unwrap();
    let mut g = Game::new_at(Scenario::FreeSailing(i), 4, 12.0 - 150.0 / 3600.0);
    blow(&mut g, 17.0);
    let course = (eye(&g) + ai::pointing(&g.ships[0])).rem_euclid(TAU);
    g.ships[0].craft.heading = course;
    (g.ships[0].orders.course, g.ships[0].orders.sail) = (Some(course), 1.0);
    run(&mut g, 110.0);
    // Forty seconds before noon.
    let watch = g.ships[0].starboard_on_deck();
    g.ships[0].orders.about = Some(Way::Tack);
    run(&mut g, 60.0);
    let you = &g.ships[0];
    assert!(you.mess.at_table().is_some(), "hands have been piped to dinner");
    let a = you.about.clone().unwrap();
    let (told, there) = a.muster(you);
    assert!(there * 10 >= told * 9 && a.hands.iter().all(|h| you.people[h.i].starboard_watch == watch), "the old watch is still at the braces: {there} of {told}");
    while !g.ships[0].about.as_ref().map_or(true, |a| a.step == Step::Fills) {
        g.tick();
    }
    assert_eq!(g.ships[0].gone_about.tacked, 1);
    // And then each goes where he should be by now: some of them to table.
    run(&mut g, 120.0);
    let you = &g.ships[0];
    let below = a.hands.iter().filter(|h| you.pos_of(&you.people[h.i]).is_some_and(|p| p.z == you.layout.berth_z)).count();
    let diners = a.hands.iter().filter(|h| you.mess.at_table().is_some_and(|m| m.starboard == you.people[h.i].starboard_watch)).count();
    assert!(diners == 0 || below * 2 > diners, "{below} of {diners} have got to their dinner");
    assert!(a.hands.iter().all(|h| you.people[h.i].errand.as_ref().map(|e| e.on) != Some(Business::Braces)));
}

#[test]
fn every_class_has_places_at_the_braces_clear_of_her_guns() {
    for (i, class) in data::load_all().iter().enumerate() {
        let g = Game::new(Scenario::FreeSailing(i), 4);
        let l = &g.ships[0].layout;
        for posts in &l.braces {
            assert!(posts.len() >= 4, "{}: {} places", class.key, posts.len());
            for p in posts {
                assert!(p.z == l.deck_z && g.ships[0].craft.scene.world.standable(*p), "{}: {p:?} is on her open deck", class.key);
                assert!(!l.guns.iter().any(|gun| gun.crew.contains(p)), "{}: {p:?} is a gunner's place", class.key);
            }
        }
    }
}

#[test]
fn few_hands_take_long_to_swing_the_yards() {
    // Seconds from the word to the after yards being round.
    let swing = |few: bool| {
        let mut g = by_the_wind("brig_14", 1.0, 1.0, 17.0, 4);
        if few {
            // All but one in eight of them are off with a boarding party.
            for (i, p) in g.ships[0].people.iter_mut().enumerate() {
                p.boarding = i % 8 != 0;
            }
        }
        g.ships[0].orders.about = Some(Way::Tack);
        let (mut secs, mut haul) = (0.0, 0.0);
        for _ in 0..1000 {
            g.tick();
            let Some(a) = &g.ships[0].about else { break };
            if a.step == Step::After && a.round().1 < 0.99 {
                secs += SECS;
                haul = about::haul(&g.ships[0], a, Gang::After);
            }
        }
        (secs, haul)
    };
    let ((all, crowd), (few, handful)) = (swing(false), swing(true));
    assert!(crowd > 1.0 && handful < 0.5, "{crowd:.2} of what she wants at the after braces, and {handful:.2}");
    assert!(few > 2.0 * all, "{few} s with few hands, {all} s with all of them");
}

#[test]
fn at_quarters_the_seamen_do_it_and_men_from_the_guns_only_if_they_are_too_few() {
    for (key, spared) in [("sloop_18", false), ("cutter_8", true)] {
        let mut g = by_the_wind(key, 1.0, 1.0, 17.0, 4);
        g.ships[0].orders.quarters = true;
        run(&mut g, 60.0);
        g.ships[0].orders.about = Some(Way::Tack);
        g.tick();
        let you = &g.ships[0];
        let gunners = you.about.as_ref().unwrap().hands.iter().filter(|h| you.people[h.i].gun.is_some()).count();
        assert_eq!(gunners > 0, spared, "{key}: {gunners} men from the guns");
        let captains = you.about.as_ref().unwrap().hands.iter().filter(|h| you.people[h.i].role == Role::GunCaptain).count();
        assert_eq!(captains, 0, "{key}: no gun is left without its captain");
    }
}

#[test]
fn with_too_little_way_on_her_she_misses_stays_and_falls_back() {
    for (key, side) in [("brig_14", 1.0), ("cutter_8", -1.0), ("sloop_18", 1.0)] {
        // Under less than fighting sail, in a fresh breeze and the sea it raises.
        let mut g = by_the_wind(key, side, 0.4, 17.0, 4);
        assert!(about::chances(&g.ships[0], &g.sea, g.wind) < 0.95, "{key}: nobody would expect her to stay");
        let (steps, least, _, _) = see_through(&mut g, Way::Tack);
        assert!(steps.contains(&Step::Helm) && steps.last() == Some(&Step::Missed), "{key}: {steps:?}");
        assert!(least < 60.0, "{key}: she came up to it ({least:.0} deg)");
        // She is on the tack she was on, and steered so; it is remembered, and told.
        let you = &g.ships[0];
        assert_eq!((you.gone_about.missed, you.gone_about.tacked), (1, 0), "{key}");
        assert!(you.missed.is_some());
        assert!(rel(&g, 0) * side > 45.0 && wrap(you.orders.course.unwrap() - eye(&g)) * side > 0.8, "{key}: {:.0} deg", rel(&g, 0));
        assert!(said(&g).contains(&format!("She has missed stays, and is on the {} tack again", about::tack_name(side))), "{key}");
    }
}

#[test]
fn canvas_and_sea_make_the_difference_and_the_officer_knows_it() {
    // (Her sail, the wind in knots, whether she stays.)
    for (sail, knots, stays) in [(1.0, 17.0, true), (0.4, 17.0, false), (0.6, 24.0, false)] {
        let mut g = by_the_wind("brig_14", 1.0, sail, knots, 4);
        let chances = about::chances(&g.ships[0], &g.sea, g.wind);
        assert_eq!(chances > 1.0, stays, "sail {sail}, {knots} knots: {chances:.2}");
        see_through(&mut g, Way::Tack);
        assert_eq!(g.ships[0].gone_about.tacked > 0, stays, "sail {sail}, {knots} knots");
    }
}

#[test]
fn in_irons_she_is_boxed_off_onto_the_tack_of_her_course() {
    for key in ["sloop_18", "frigate_38", "cutter_8"] {
        for side in [1.0f32, -1.0] {
            // Head to wind, no way on her: whatever brought her there.
            let mut g = by_the_wind(key, side, 0.75, 17.0, 4);
            let (from, close) = (eye(&g), ai::pointing(&g.ships[0]));
            let drift = g.sea.current(g.ships[0].craft.x, g.ships[0].craft.y);
            let you = &mut g.ships[0];
            you.craft.heading = (from - side * 0.05).rem_euclid(TAU);
            (you.craft.vx, you.craft.vy, you.craft.yaw_rate) = (drift.0, drift.1, 0.0);
            you.orders.course = Some((from + side * close).rem_euclid(TAU));
            g.tick();
            assert_eq!(g.ships[0].about.as_ref().map(|a| a.step), Some(Step::Irons), "{key}");
            assert!(screen::conning_line(&g).contains("IN IRONS"));
            let mut secs = 0.0;
            while g.ships[0].about.is_some() && secs < 600.0 {
                g.tick();
                secs += SECS;
            }
            assert!(secs < 600.0 && rel(&g, 0) * side > 45.0, "{key}, side {side}: {:.0} deg off the wind after {secs} s", rel(&g, 0));
            assert!(g.ships[0].craft.speed() > 0.5);
            assert!(said(&g).contains("she is in irons!"));
        }
    }
}

#[test]
fn wearing_does_not_fail_where_tacking_would() {
    for key in CLASSES {
        let mut g = by_the_wind(key, -1.0, 0.4, 20.0, 5);
        let (steps, least, most, secs) = see_through(&mut g, Way::Wear);
        assert_eq!(steps, [Step::Ready, Step::After, Step::Fore], "{key}");
        assert!(most > 177.0 && least > 40.0, "{key}: her stern went through the wind and never her bow ({least:.0} to {most:.0} deg)");
        assert!((40.0..420.0).contains(&secs), "{key}: {secs} s");
        assert_eq!(g.ships[0].gone_about, Tally { wore: 1, ..Tally::default() }, "{key}");
        assert!(rel(&g, 0) > 40.0, "{key}: on the larboard tack, {:.0} deg off the wind", rel(&g, 0));
    }
}

#[test]
fn wearing_costs_her_ground_to_leeward_that_tacking_does_not() {
    let leeway = |way: Way| {
        let mut g = by_the_wind("frigate_38", 1.0, 1.0, 17.0, 4);
        let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
        see_through(&mut g, way);
        let c = &g.ships[0].craft;
        ((c.x - x) * g.wind.0 + (c.y - y) * g.wind.1) / g.wind.0.hypot(g.wind.1)
    };
    let (tacked, wore) = (leeway(Way::Tack), leeway(Way::Wear));
    assert!(wore > tacked + 100.0, "{wore:.0} m to leeward wearing, {tacked:.0} m tacking");
}

#[test]
fn what_has_to_go_through_the_wind_between_two_courses() {
    let crosses = |a: f32, b: f32| about::crosses(a.to_radians(), b.to_radians());
    assert_eq!(crosses(67.0, 120.0), None, "the same tack");
    assert_eq!(crosses(67.0, -67.0), Some(Way::Tack), "by the wind on the one to by the wind on the other");
    assert_eq!(crosses(-90.0, 80.0), Some(Way::Tack));
    assert_eq!(crosses(100.0, -100.0), Some(Way::Wear), "the short way is by the stern");
    assert_eq!(crosses(160.0, -165.0), None, "running, the yards are square and hardly have to move");
    assert_eq!(crosses(-140.0, 70.0), Some(Way::Wear));
}

#[test]
fn a_course_on_the_other_tack_calls_the_hands_by_itself() {
    // With all her canvas she is tacked; with little of it her officers would sooner wear.
    for (sail, way) in [(1.0, Way::Tack), (0.4, Way::Wear)] {
        let mut g = by_the_wind("sloop_18", 1.0, sail, 17.0, 4);
        g.tick();
        assert!(g.ships[0].about.is_none());
        let course = (eye(&g) - 80f32.to_radians()).rem_euclid(TAU);
        g.ships[0].orders.course = Some(course);
        g.tick();
        assert_eq!(g.ships[0].about.as_ref().map(|a| a.way), Some(way), "sail {sail}");
        run(&mut g, 420.0);
        let you = &g.ships[0];
        assert!(you.about.is_none() && you.orders.course == Some(course), "the course is as it was ordered");
        assert!(wrap(you.craft.heading - course).abs() < 0.2, "and she is on it: {:.0} deg off", wrap(you.craft.heading - course).to_degrees());
    }
    // A course on the same tack is only steered.
    let mut g = by_the_wind("sloop_18", 1.0, 1.0, 17.0, 4);
    g.ships[0].orders.course = Some((eye(&g) + 2.0).rem_euclid(TAU));
    for _ in 0..200 {
        g.tick();
        assert!(g.ships[0].about.is_none());
    }
}

#[test]
fn it_can_be_belayed_until_the_helm_goes_down() {
    let mut g = by_the_wind("sloop_18", 1.0, 1.0, 17.0, 4);
    let order = |g: &mut Game, way| {
        let wind = g.wind;
        about::order(&mut g.ships[0], &g.sea, wind, way)
    };
    assert_eq!(order(&mut g, Way::Tack), "Ready about: she has way enough to stay.");
    run(&mut g, 3.0);
    let hands = g.ships[0].about.as_ref().unwrap().hands.clone();
    assert!(order(&mut g, Way::Tack).starts_with("Belay that"));
    run(&mut g, 60.0);
    assert!(g.ships[0].about.is_none() && rel(&g, 0) > 55.0, "she stands on: {:.0} deg", rel(&g, 0));
    assert!(hands.iter().all(|h| g.ships[0].people[h.i].errand.is_none()), "and the hands are let go");
    assert_eq!(g.ships[0].gone_about, Tally::default());
    // Told to wear while the hands run to tack her, she wears.
    order(&mut g, Way::Tack);
    run(&mut g, 3.0);
    assert!(order(&mut g, Way::Wear).starts_with("Wear ship"));
    g.tick();
    assert_eq!(g.ships[0].about.as_ref().map(|a| a.way), Some(Way::Wear));
    // Once she is swinging it must be gone through with.
    run(&mut g, 40.0);
    assert!(order(&mut g, Way::Tack).contains("gone through with"));
    run(&mut g, 200.0);
    assert_eq!(g.ships[0].gone_about, Tally { wore: 1, ..Tally::default() });
}

#[test]
fn a_course_back_on_her_old_tack_belays_it_but_not_once_she_is_in_stays() {
    // "Steady as she goes" with the helm just down: she falls off again, and nobody calls it missing stays.
    let mut g = by_the_wind("sloop_18", 1.0, 1.0, 17.0, 4);
    let until = |g: &mut Game, step: Step| {
        while g.ships[0].about.as_ref().unwrap().step != step {
            g.tick();
        }
    };
    g.ships[0].orders.about = Some(Way::Tack);
    g.tick();
    until(&mut g, Step::Helm);
    run(&mut g, 6.0);
    g.ships[0].orders.course = Some(g.ships[0].craft.heading);
    run(&mut g, 90.0);
    assert!(g.ships[0].about.is_none() && rel(&g, 0) > 45.0, "{:.0} deg", rel(&g, 0));
    assert_eq!(g.ships[0].gone_about, Tally::default());
    // The same with the after yards swinging: it is too late, and she goes about.
    run(&mut g, 60.0);
    g.ships[0].orders.about = Some(Way::Tack);
    g.tick();
    until(&mut g, Step::After);
    g.ships[0].orders.course = Some(g.ships[0].craft.heading);
    run(&mut g, 400.0);
    assert!(said(&g).contains("it must be gone through with first"));
    assert_eq!(g.ships[0].gone_about, Tally { tacked: 1, ..Tally::default() });
    assert!(rel(&g, 0) < -55.0, "and she stays there: {:.0} deg", rel(&g, 0));
}

#[test]
fn what_cannot_be_done_is_said() {
    let refused = |change: fn(&mut Game)| {
        let mut g = by_the_wind("brig_14", 1.0, 1.0, 17.0, 4);
        change(&mut g);
        let wind = g.wind;
        let answer = about::order(&mut g.ships[0], &g.sea, wind, Way::Tack);
        g.tick();
        assert!(g.ships[0].about.is_none(), "{answer}");
        answer
    };
    assert!(refused(|g| g.ships[0].orders.heave_to = true).contains("hove to"));
    assert!(refused(|g| (g.ships[0].set, g.ships[0].orders.sail) = (0.0, 0.0)).contains("no sail"));
    assert!(refused(|g| g.ships[0].struck = true).contains("struck"));
    assert!(refused(|g| g.ships[0].craft.state = tachyon::craft::Floating::Aground).contains("on the ground"));
    assert!(refused(|g| g.ships[0].people.iter_mut().filter(|p| p.role == Role::Helmsman).for_each(|p| p.crossed = Some(9))).contains("nobody left to take the wheel"));
}

#[test]
fn with_nobody_at_the_wheel_she_does_not_go_about() {
    let mut g = by_the_wind("sloop_18", 1.0, 1.0, 17.0, 4);
    g.ships[0].orders.about = Some(Way::Tack);
    g.tick();
    for p in g.ships[0].people.iter_mut().filter(|p| p.role == Role::Helmsman) {
        // (They are gone in a boat.)
        p.crossed = Some(9);
    }
    run(&mut g, 400.0);
    assert_eq!(g.ships[0].gone_about.tacked, 0, "{:.0} deg off the wind", rel(&g, 0));
}

#[test]
fn a_ship_pounding_on_a_bank_does_not_call_the_hands_each_time_she_lifts() {
    let mut g = by_the_wind("brig_14", 1.0, 1.0, 17.0, 4);
    g.ships[0].orders.course = Some((eye(&g) - 1.4).rem_euclid(TAU));
    let mut called = 0;
    for k in 0..240 {
        // She strikes every ten seconds, for two minutes.
        if k % 20 == 0 {
            g.ships[0].craft.state = tachyon::craft::Floating::Aground;
        }
        let was = g.ships[0].about.is_some();
        g.tick();
        called += (g.ships[0].about.is_some() && !was) as u32;
    }
    assert_eq!(called, 0);
    run(&mut g, 60.0);
    assert!(g.ships[0].about.is_some(), "clear of it, she goes about");
}

#[test]
fn heaving_to_in_the_middle_of_it_drops_it() {
    let mut g = by_the_wind("sloop_18", 1.0, 1.0, 17.0, 4);
    g.ships[0].orders.about = Some(Way::Tack);
    run(&mut g, 25.0);
    assert!(g.ships[0].about.is_some());
    let hands = g.ships[0].about.as_ref().unwrap().hands.clone();
    g.ships[0].orders.heave_to = true;
    g.tick();
    assert!(g.ships[0].about.is_none() && hands.iter().all(|h| g.ships[0].people[h.i].errand.is_none()));
}

#[test]
fn the_strip_and_the_orders_panel_say_how_far_she_has_got() {
    let mut g = by_the_wind("sloop_18", 1.0, 1.0, 17.0, 4);
    let theme = Default::default();
    assert!(screen::stays_line(&g, &theme).0.contains("v tacks, V wears; she has way enough to stay"));
    g.ships[0].orders.about = Some(Way::Tack);
    let mut strip: Vec<String> = Vec::new();
    let mut panel = String::new();
    for _ in 0..800 {
        g.tick();
        let Some(a) = &g.ships[0].about else { break };
        let line = screen::conning_line(&g);
        assert!(line.contains(a.words()), "{line}");
        if strip.last().map(|s| s.as_str()) != Some(a.words()) {
            strip.push(a.words().into());
        }
        if a.step == Step::After && a.round().1 > 0.4 && panel.is_empty() {
            panel = screen::stays_line(&g, &theme).0;
        }
    }
    assert_eq!(strip, ["READY ABOUT", "IN STAYS, helm a-lee", "IN STAYS, mainsail haul", "IN STAYS, let go and haul", "about, gathering way"]);
    assert!(panel.contains("hands at the braces") && panel.contains("% round, head yards 0%"), "{panel}");
    assert!(screen::stays_line(&g, &theme).0.contains("(tacked 1, wore 0, missed stays 0)"));
}

/// An enemy under her own captain, close-hauled on the starboard tack in a wind of `knots`, and you so far off
/// (metres) on a bearing `off` degrees from the wind's eye (+ to the right of it), lying still for a mark.
fn a_captain(off: f32, range: f32, knots: f32, seed: u64) -> Game {
    let mut g = Game::new(Scenario::Action, seed);
    blow(&mut g, knots);
    let from = eye(&g);
    let (x, y) = (g.ships[1].craft.x, g.ships[1].craft.y);
    let b = from + off.to_radians();
    let you = &mut g.ships[0];
    (you.craft.x, you.craft.y) = (x + b.sin() * range, y - b.cos() * range);
    (you.craft.vx, you.craft.vy, you.orders.sail, you.set, you.orders.course) = (0.0, 0.0, 0.0, 0.0, None);
    let her = &mut g.ships[1];
    her.craft.heading = (from - ai::pointing(her)).rem_euclid(TAU);
    (her.orders.course, her.set) = (Some(her.craft.heading), 0.8);
    let (vx, vy) = (her.craft.heading.sin() * 2.0, -her.craft.heading.cos() * 2.0);
    (her.craft.vx, her.craft.vy) = (vx, vy);
    if let Some(c) = g.captains[1].as_mut() {
        (c.wit, c.caution) = (1.0, 0.5);
        c.mission = Mission::Engage(0);
    }
    g
}

#[test]
fn a_captain_keeps_his_tack_until_the_other_is_a_good_deal_better() {
    let g = a_captain(0.0, 2500.0, 17.0, 3);
    let her = &g.ships[1];
    let lays = |off: f32| wrap(ai::sailable(eye(&g) + off.to_radians(), her, &g.sea, g.wind) - eye(&g)).to_degrees();
    // She is on the starboard tack (- off the wind). A mark dead to windward, or a little on the other side of
    // it, is not worth going about for.
    assert!(lays(0.0) < 0.0 && lays(20.0) < 0.0, "{:.0}, {:.0}", lays(0.0), lays(20.0));
    // One she can lay on the other tack is.
    assert!(lays(70.0) > 60.0, "{:.0}", lays(70.0));
    // And a course on her own tack costs her nothing.
    assert!((lays(-90.0) + 90.0).abs() < 1.0);
}

#[test]
fn a_captain_works_up_to_a_mark_to_windward() {
    let mut g = a_captain(5.0, 2600.0, 17.0, 3);
    let range = |g: &Game| (g.ships[0].craft.x - g.ships[1].craft.x).hypot(g.ships[0].craft.y - g.ships[1].craft.y);
    let before = range(&g);
    run(&mut g, 45.0 * 60.0);
    let (after, n) = (range(&g), g.ships[1].gone_about);
    // (Slow work: a square-rigger makes good about eight points off the wind.)
    assert!(after < before - 500.0, "{before:.0} m to windward, and {after:.0} m after 45 minutes, {n:?}");
    assert!(n.tacked + n.wore >= 1 && n.tacked + n.wore <= 6, "in boards, not by flying from tack to tack: {n:?}");
    // It is seen from your deck.
    let log = said(&g);
    assert!(log.contains("she is going about") || log.contains("she is wearing round"), "{log}");
}

#[test]
fn a_captain_whose_ship_has_missed_stays_wears_her_and_gets_there() {
    // It blows too hard for a brig to stay, and he is made to try it.
    let mut g = a_captain(75.0, 1200.0, 24.0, 3);
    (g.ships[1].set, g.ships[1].orders.sail) = (0.6, 0.6);
    g.ships[1].orders.about = Some(Way::Tack);
    g.ships[1].orders.course = Some((eye(&g) + 75f32.to_radians()).rem_euclid(TAU));
    let mut ways = Vec::new();
    let (mut missed_at, mut about_at) = (None, None);
    for k in 0..(20.0 * 60.0 / SECS) as usize {
        g.tick();
        let her = &g.ships[1];
        if let Some(a) = her.about.as_ref().filter(|a| a.secs <= SECS as f32) {
            ways.push(a.way);
        }
        if her.gone_about.missed > 0 && missed_at.is_none() {
            missed_at = Some(k);
        }
        if her.gone_about.wore + her.gone_about.tacked > 0 {
            about_at = Some(k);
            break;
        }
    }
    assert!(missed_at.is_some(), "she missed stays: {ways:?}");
    assert_eq!(ways, [Way::Tack, Way::Wear], "and the next time he wore her");
    assert!(about_at.is_some() && rel(&g, 1) > 40.0, "she is on the other tack: {:.0} deg", rel(&g, 1));
    assert!(said(&g).contains("has missed stays, and falls off again!"));
}

#[test]
fn a_bold_captain_tacks_where_a_careful_one_wears() {
    let way = |caution: f32| {
        let mut g = a_captain(75.0, 1200.0, 17.0, 3);
        let mut c = Captain::from(&g.ships[1].people[0]);
        (c.caution, c.wit, c.mission) = (caution, 1.0, Mission::Engage(0));
        g.captains[1] = Some(c);
        // Under this much sail she may stay, or may not.
        (g.ships[1].set, g.ships[1].orders.sail) = (0.9, 0.9);
        let chances = about::chances(&g.ships[1], &g.sea, g.wind);
        assert!((1.05..1.35).contains(&chances), "{chances:.2}");
        g.tick();
        g.ships[1].about.as_ref().map(|a| a.way)
    };
    assert_eq!((way(0.05), way(0.95)), (Some(Way::Tack), Some(Way::Wear)));
}

/// Not a check but a table: how often each class stays, by her sail and the wind, how long she takes, and how good
/// the officer's guess is (`docs/MECHANICS.md`, SAIL-08). Run it again after changing what helps or hinders her:
/// `cargo test --release --test about trials -- --ignored --nocapture` (some minutes).
#[test]
#[ignore]
fn trials() {
    use std::sync::{atomic::AtomicUsize, atomic::Ordering::Relaxed, Mutex};
    const SAILS: [f32; 3] = [1.0, 0.75, 0.5];
    const WINDS: [f32; 3] = [9.0, 17.0, 24.0];
    const EACH: u64 = 6;
    let mut jobs = Vec::new();
    for class in 0..CLASSES.len() {
        for cell in 0..9 {
            jobs.extend((1..=EACH).map(|seed| (class, cell, seed)));
        }
    }
    let (next, all) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(1)) {
            s.spawn(|| {
                while let Some(&(class, cell, seed)) = jobs.get(next.fetch_add(1, Relaxed)) {
                    let mut g = by_the_wind(CLASSES[class], if seed % 2 == 0 { 1.0 } else { -1.0 }, SAILS[cell / 3], WINDS[cell % 3], seed);
                    let guess = about::chances(&g.ships[0], &g.sea, g.wind);
                    g.ships[0].orders.about = Some(Way::Tack);
                    g.tick();
                    let mut secs = 0.0;
                    while g.ships[0].about.is_some() && secs < 1500.0 {
                        g.tick();
                        secs += SECS;
                    }
                    all.lock().unwrap().push((class, cell, guess, g.ships[0].gone_about.tacked > 0, secs));
                }
            });
        }
    });
    let all = all.into_inner().unwrap();
    println!("{:22}{}", "stayed %, seconds", WINDS.map(|w| format!("{:>14}", format!("{w} knots"))).concat());
    for (class, key) in CLASSES.iter().enumerate() {
        for (row, sail) in SAILS.iter().enumerate() {
            let cells = (0..3).map(|k| {
                let of: Vec<_> = all.iter().filter(|t| t.0 == class && t.1 == 3 * row + k).collect();
                let stayed: Vec<_> = of.iter().filter(|t| t.3).collect();
                format!("{:>7.0}{:>5.0} s", 100.0 * stayed.len() as f32 / of.len() as f32, stayed.iter().map(|t| t.4).sum::<f64>() / stayed.len().max(1) as f64)
            });
            println!("{key:18} {sail:<4}{}", cells.collect::<String>());
        }
    }
    for (from, to) in [(0.0, 0.8), (0.8, 0.95), (0.95, 1.15), (1.15, 99.0)] {
        let of: Vec<_> = all.iter().filter(|t| t.2 >= from && t.2 < to).collect();
        println!("guessed at {from} to {to}: {} of {} stayed", of.iter().filter(|t| t.3).count(), of.len());
    }
}
