//! The chart tells how she lies to the sea and to the mark (UI-18, UI-19): her fore-and-aft line,
//! her beams and the diagonals dotted out from her, the line of fire with the mark's bearing, range
//! and aspect, and what the gun captain said of his shot (GUN-19).

use broadside::fall::{self, Prediction};
use broadside::game::{Game, Scenario};
use broadside::screen::{self, guns_on, Ui};
use tachyon::prelude::*;

fn render(g: &Game, ui: &mut Ui) -> String {
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, g, ui);
    tachyon::display::Display::default().apply(&mut f);
    f.to_text()
}

fn count(text: &str, c: char) -> usize {
    text.chars().filter(|&k| k == c).count()
}

#[test]
fn the_chart_marks_the_line_ahead_and_runs_a_line_of_fire_to_her_mark() {
    let mut g = Game::new(Scenario::Action, 1805);
    for _ in 0..10 {
        g.tick();
    }
    let mut ui = Ui::new(&g);
    let before = render(&g, &mut ui);
    assert!(before.is_ascii());
    assert!(before.contains("ahead"), "no mark ahead on the chart:\n{before}");
    assert!(guns_on(&g).is_none() && !before.contains("guns on"));
    // Name her mark: a line of `+` runs out to her, and the strip says how she bears.
    g.ships[0].orders.target = Some(1);
    let after = render(&g, &mut ui);
    assert!(count(&after, '+') > count(&before, '+') + 8, "the line of fire is not drawn: {} against {}", count(&after, '+'), count(&before, '+'));
    assert!(after.contains("guns on "), "{after}");
    // The dots and the line fill only open water: not a hull, not a coast, not a word.
    for (a, b) in before.chars().zip(after.chars()) {
        if a == '#' {
            assert_eq!(b, '#', "something was painted over a ship");
        }
    }
}

#[test]
fn the_words_for_the_mark_say_how_she_bears_how_far_and_how_she_lies() {
    let mut g = Game::new(Scenario::Action, 1805);
    g.ships[0].orders.target = Some(1);
    let on = guns_on(&g).expect("a mark is named");
    assert!(on.starts_with(&g.ships[1].name), "{on}");
    assert!(on.contains(" m, "), "{on}");
    // She is to starboard and ahead of us at the start, so the bow of ours bears: "3pt stbd bow" and so on.
    assert!(on.contains("stbd") || on.contains("lbd") || on.contains("ahead") || on.contains("astern"), "{on}");
    let range: f32 = on.split(", ").nth(1).and_then(|s| s.trim_end_matches(" m").parse().ok()).expect("a range in metres");
    let (dx, dy) = (g.ships[1].craft.x - g.ships[0].craft.x, g.ships[1].craft.y - g.ships[0].craft.y);
    assert!((range - dx.hypot(dy)).abs() < 1.0, "{on} against {}", dx.hypot(dy));
}

#[test]
fn what_the_gun_captain_said_is_drawn_on_the_chart_for_a_while() {
    let mut g = Game::new(Scenario::Action, 1805);
    g.ships[0].orders.target = Some(1);
    let mut ui = Ui::new(&g);
    let bare = render(&g, &mut ui);
    assert!(!bare.contains("x 943 m"));
    // A ball laid long, over the water toward her: say so.
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    let sea = g.sea.tide();
    let track = (0..=20).map(|k| [x + 15.0 * k as f32, y - 7.5 * k as f32, sea + 3.0 - 0.17 * k as f32]).collect();
    ui.preview = Some((
        g.time,
        Prediction { gun: 0, track, splash: [x + 300.0, y - 150.0, sea - 0.5], range: 943.0, flight: 2.4, apex: 3.2, spread: 94.0, verdict: fall::Verdict::Short(120.0) },
    ));
    let said = render(&g, &mut ui);
    assert!(said.contains("x 943 m +-94"), "{said}");
    assert!(said.contains("short of her"), "{said}");
    g.time += fall::SHOWN_FOR + 1.0;
    let later = render(&g, &mut ui);
    assert!(!later.contains("+-94"), "the preview should fade after {} s", fall::SHOWN_FOR);
}
