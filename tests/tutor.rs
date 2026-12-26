//! The tutorial (TUT-01): a lesson passes only on the state of the ship and on what you look at, and hints if
//! you are long about it. Mission 3, ship against ship (TUT-04); mission 5, stores and your people (TUT-06);
//! mission 2, a squadron (TUT-03). The scripted student who works them by the keys (TUT-07) is tried in
//! `src/main.rs`.

use broadside::ai::Mission;
use broadside::fall;
use broadside::game::{Game, SECS};
use broadside::glass::Glass;
use broadside::mess;
use broadside::screen::{self, Mode, Panel, Ui};
use broadside::ship::Fire;
use broadside::signals::{Addressee, Request};
use broadside::tutor::{setup, Course, Tutor, COURSES, HINT_AFTER, PROVISIONED};
use tachyon::prelude::Frame;

/// Run `secs` of game time, the tutor looking on after every tick as the game has him do.
fn run(g: &mut Game, ui: &Ui, t: &mut Tutor, secs: f64) {
    for _ in 0..(secs / SECS) as usize {
        g.tick();
        t.check(g, ui);
    }
}

/// Run until the lesson open is no longer `at`, for no more than `secs`; the seconds it took.
fn until_passed(g: &mut Game, ui: &Ui, t: &mut Tutor, secs: f64) -> Option<f64> {
    let at = t.at;
    for k in 0..(secs / SECS) as usize {
        t.check(g, ui);
        if t.at != at {
            return Some(k as f64 * SECS);
        }
        g.tick();
    }
    None
}

fn said(g: &Game, what: &str) -> usize {
    g.log.lines.iter().filter(|(l, _)| l.contains(what)).count()
}

fn key(t: &Tutor) -> &'static str {
    t.lesson().map_or("done", |l| l.key)
}

#[test]
fn every_course_has_a_key_a_title_and_lessons_that_say_what_to_do() {
    for c in COURSES {
        assert_eq!(Course::from_key(c.key()), Some(c));
        assert!(!c.title().is_empty() && !c.blurb().is_empty() && !c.closing().is_empty() && c.lessons().len() >= 5);
        let keys: std::collections::BTreeSet<&str> = c.lessons().iter().map(|l| l.key).collect();
        assert_eq!(keys.len(), c.lessons().len(), "{c:?}: two lessons of one key");
        for l in c.lessons() {
            assert!(!l.title.is_empty() && !l.tell.is_empty() && !l.task.is_empty() && !l.hint.is_empty() && !l.praise.is_empty(), "{c:?} {}", l.key);
        }
    }
    assert!(Course::from_key("handling").is_none(), "mission 1 wants an anchor and a port");
}

/// The first lesson is said as the course opens, on a quiet day, and nothing is passed that you did not do.
#[test]
fn a_course_opens_on_its_first_lesson_and_passes_nothing_by_itself() {
    for c in COURSES {
        let (mut g, ui, mut t) = setup(c, 1805);
        assert!(t.at == 0 && !t.finished());
        assert_eq!(said(&g, "Lesson 1 of"), 1, "{c:?}");
        assert!(ui.lesson.as_ref().is_some_and(|l| l.starts_with("Lesson 1/")), "{c:?}: {:?}", ui.lesson);
        let wind = g.wind;
        // Three minutes of doing nothing.
        run(&mut g, &ui, &mut t, 180.0);
        assert_eq!(t.at, 0, "{c:?}: the first lesson passed by itself");
        assert!(g.wind == wind && g.fog.banks.is_empty() && g.fog.mist < 1e-3 && g.weather.squalls.all.is_empty(), "{c:?}: the day is not quiet");
        assert_eq!(said(&g, "Lesson "), 1);
    }
}

#[test]
fn a_lesson_long_about_is_hinted_once() {
    let (mut g, ui, mut t) = setup(Course::Supplies, 1805);
    let hint = "r puts them on short allowance";
    run(&mut g, &ui, &mut t, HINT_AFTER - 2.0);
    assert_eq!(said(&g, hint), 0);
    run(&mut g, &ui, &mut t, 4.0);
    assert_eq!(said(&g, hint), 1);
    run(&mut g, &ui, &mut t, 3.0 * HINT_AFTER);
    assert_eq!(said(&g, hint), 1, "once is enough");
}

#[test]
fn the_line_under_the_screen_names_the_lesson() {
    let (g, mut ui, _t) = setup(Course::Duel, 1805);
    let draw = |g: &Game, ui: &mut Ui| {
        let mut f = Frame::new(160, 50);
        screen::draw(&mut f, g, ui);
        f.to_text()
    };
    let with = draw(&g, &mut ui);
    let line = with.lines().rev().nth(1).unwrap_or("");
    assert!(line.contains("Lesson 1/7, Know what you are looking at: Press t, then Tab"), "{line:?}");
    assert!(with.lines().last().is_some_and(|l| l.contains("[a/d]")), "and the keys under it");
    // Outside a tutorial the two rows are the keys' as they were.
    ui.lesson = None;
    let without = draw(&g, &mut ui);
    assert!(!without.contains("Lesson 1/7") && without.lines().rev().nth(1).is_some_and(|l| l.contains("[a/d]")));
}

// ------------------------------------------------------------ TUT-04: ship against ship

/// The two brigs lie still, the enemy `ahead` metres ahead of you and `abeam` metres out to starboard, and
/// nobody commands her: the lessons are tried one at a time.
fn lie_still(g: &mut Game, ahead: f32, abeam: f32) {
    g.captains[1] = None;
    let h = g.ships[0].craft.heading;
    let (x, y) = (g.ships[0].craft.x + ahead * h.sin() + abeam * h.cos(), g.ships[0].craft.y - ahead * h.cos() + abeam * h.sin());
    (g.ships[1].craft.x, g.ships[1].craft.y) = (x, y);
    for s in &mut g.ships {
        (s.craft.vx, s.craft.vy, s.craft.yaw_rate) = (0.0, 0.0, 0.0);
        (s.orders.sail, s.set, s.orders.course) = (0.0, 0.0, Some(s.craft.heading));
    }
}

#[test]
fn ship_against_ship_passes_each_lesson_on_the_ships_state_and_on_what_you_look_at() {
    let (mut g, mut ui, mut t) = setup(Course::Duel, 1805);
    lie_still(&mut g, 700.0, 0.0);
    // To know what she is, the glass: not the naked eye, and it must be on her.
    assert_eq!(key(&t), "sight");
    ui.mode = Mode::Glass;
    ui.glass = Glass::new(false);
    ui.glass.hold = Some(1);
    t.check(&mut g, &ui);
    assert_eq!(key(&t), "sight", "the eye will not do");
    ui.glass = Glass::new(true);
    t.check(&mut g, &ui);
    assert_eq!(key(&t), "sight", "nor a glass pointed anywhere");
    ui.glass.hold = Some(1);
    t.check(&mut g, &ui);
    assert_eq!(key(&t), "approach");
    ui.mode = Mode::Command;
    // Dead ahead she is not abeam; abeam at a mile she is too far.
    run(&mut g, &ui, &mut t, 5.0);
    assert_eq!(key(&t), "approach", "dead ahead");
    lie_still(&mut g, 0.0, 1100.0);
    run(&mut g, &ui, &mut t, 2.0);
    assert_eq!(key(&t), "approach", "abeam, but too far");
    lie_still(&mut g, 0.0, 700.0);
    run(&mut g, &ui, &mut t, 2.0);
    assert_eq!(key(&t), "quarters");
    // The drum is not enough: men must reach their guns.
    g.ships[0].orders.quarters = true;
    t.check(&mut g, &ui);
    assert_eq!(key(&t), "quarters", "nobody has got there yet");
    let took = until_passed(&mut g, &ui, &mut t, 180.0).expect("the guns were never manned");
    assert!(took > 1.0, "{took} s");
    assert_eq!(key(&t), "mark");
    g.ships[0].orders.target = Some(1);
    t.check(&mut g, &ui);
    assert_eq!(key(&t), "estimate");
    // The gun captain can say nothing until a gun that bears is loaded and laid on her; then he is asked (`p`).
    lie_still(&mut g, 0.0, 600.0);
    run(&mut g, &ui, &mut t, 45.0);
    assert_eq!(key(&t), "estimate", "nobody has asked him");
    ui.preview = Some((g.time, fall::preview(&g).expect("a gun bears")));
    t.check(&mut g, &ui);
    assert_eq!(key(&t), "fire");
    assert_eq!(g.ships[0].guns.iter().map(|x| x.fired).sum::<u32>(), 0);
    g.ships[0].orders.fire = Fire::Broadside(1);
    until_passed(&mut g, &ui, &mut t, 10.0).expect("the broadside did not go");
    assert_eq!(key(&t), "hurt");
    g.ships[0].orders.fire = Fire::AtWill;
    until_passed(&mut g, &ui, &mut t, 600.0).expect("she was never hurt");
    assert!(t.finished());
    assert_eq!(said(&g, "That is a single ship's action"), 1);
    assert_eq!(said(&g, "Lesson "), 7);
}

// ------------------------------------------------------------ TUT-06: stores and your people

#[test]
fn stores_and_your_people_pass_on_the_hold_the_table_and_the_people() {
    let (mut g, mut ui, mut t) = setup(Course::Supplies, 1805);
    let days = mess::lasts(&g.ships[0]);
    assert!((PROVISIONED - 2.0..=PROVISIONED).contains(&days), "a fortnight of provisions: {days}");
    assert_eq!(key(&t), "stores");
    mess::order_allowance(&mut g.ships[0]);
    t.check(&mut g, &ui);
    assert_eq!(key(&t), "stretch");
    assert!(mess::lasts(&g.ships[0]) >= 20.0, "two thirds goes half as far again: {}", mess::lasts(&g.ships[0]));
    run(&mut g, &ui, &mut t, 5.0);
    assert_eq!(key(&t), "stretch", "you have not looked");
    ui.panel = Panel::Ship;
    t.check(&mut g, &ui);
    assert_eq!(key(&t), "mind");
    // Nobody minds what he has not yet been given: dinner is at noon, three minutes from the start.
    assert!(g.time < 12.0 * 3600.0);
    let to_noon = 12.0 * 3600.0 - g.time;
    run(&mut g, &ui, &mut t, to_noon);
    assert_eq!(key(&t), "mind", "not before dinner");
    let took = until_passed(&mut g, &ui, &mut t, 1500.0).expect("nobody minded two thirds of a dinner");
    assert!(said(&g, "Hands to dinner, on two-thirds allowance") == 1 && took > 60.0, "{took} s");
    assert_eq!(key(&t), "mainbrace");
    mess::order_mainbrace(&mut g.ships[0]);
    until_passed(&mut g, &ui, &mut t, 10.0).expect("the mainbrace was not spliced");
    assert_eq!(key(&t), "full");
    mess::order_allowance(&mut g.ships[0]);
    t.check(&mut g, &ui);
    assert!(t.finished() && t.line().contains("the course is done"));
    assert_eq!(said(&g, "That is the course."), 1);
}

// ------------------------------------------------------------ TUT-03: a squadron

/// Make a signal and let it be hoisted, read and obeyed.
fn signal(g: &mut Game, ui: &Ui, t: &mut Tutor, number: u8) {
    g.ships[0].orders.signal = Some(Request { number, to: Addressee::Squadron, reply: false });
    run(g, ui, t, 45.0);
}

#[test]
fn a_squadron_passes_on_what_the_consorts_do() {
    let (mut g, ui, mut t) = setup(Course::Squadron, 1805);
    assert_eq!(g.ships.len(), 3);
    assert!(g.ships.iter().all(|s| s.faction == 0), "no enemy");
    assert_eq!(key(&t), "book");
    signal(&mut g, &ui, &mut t, 4);
    assert_eq!(key(&t), "line");
    signal(&mut g, &ui, &mut t, 2);
    assert!(g.captains[1].as_ref().is_some_and(|c| matches!(c.mission, Mission::Station(0, _))));
    assert!(key(&t) == "station" || key(&t) == "course", "{}", key(&t));
    // She comes up into her station by herself.
    if key(&t) == "station" {
        until_passed(&mut g, &ui, &mut t, 600.0).expect("she never came up");
    }
    assert_eq!(key(&t), "course");
    // South-east, but not yet under all plain sail; then under it.
    g.ships[0].orders.course = Some(135f32.to_radians());
    run(&mut g, &ui, &mut t, 120.0);
    assert_eq!(key(&t), "course", "under half her canvas");
    g.ships[0].orders.sail = 1.0;
    until_passed(&mut g, &ui, &mut t, 300.0).expect("she never gathered way to the south-east");
    assert_eq!(key(&t), "all-sail");
    signal(&mut g, &ui, &mut t, 3);
    if key(&t) == "all-sail" {
        // A dull reader may take No. 3 for No. 8: it is made again.
        signal(&mut g, &ui, &mut t, 3);
    }
    assert!(t.finished(), "{}: {:?}", key(&t), g.ships[1].made_out);
}

/// The consorts, cruising as they like until you signal, are faster than you: they must pass wide of you.
#[test]
fn consorts_left_to_themselves_do_not_run_you_down() {
    let (mut g, ui, mut t) = setup(Course::Squadron, 1805);
    run(&mut g, &ui, &mut t, 20.0 * 60.0);
    assert_eq!(said(&g, "runs aboard"), 0);
    assert!(g.fouls.is_empty() && g.ships.iter().all(|s| s.craft.state == tachyon::craft::Floating::Afloat));
}
