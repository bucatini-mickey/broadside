//! The ship pane in the parallax view (`P`): off by default and the flat plan untouched; on, her
//! masts and sails stand over the deck as she has them set, and the look cursor and clicks name
//! what is drawn under them.

use broadside::demo::{setup, Demo, DEMOS};
use broadside::game::{Game, Mark2, Scenario};
use broadside::rig;
use broadside::screen::{self, Mode, Ui, PARALLAX};
use tachyon::prelude::*;
use tachyon::view::Met;

const HIGHLIGHT: Rgb = Rgb(240, 210, 60);

fn frigate() -> (Game, Ui) {
    let classes = broadside::data::load_all();
    let i = classes.iter().position(|c| c.key == "frigate_38").unwrap();
    let mut g = Game::new(Scenario::FreeSailing(i), 1805);
    for _ in 0..20 {
        g.tick();
    }
    let ui = Ui::new(&g);
    (g, ui)
}

fn draw(g: &Game, ui: &mut Ui) -> Frame {
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, g, ui);
    f
}

fn cells(f: &Frame) -> Vec<Cell> {
    (0..f.height()).flat_map(|y| (0..f.width()).map(move |x| (x, y))).map(|(x, y)| f.get(x, y)).collect()
}

/// The screen cell of view cell (sx, sy) of the ship pane.
fn screen_of(ui: &Ui, sx: i32, sy: i32) -> (i32, i32) {
    (ui.pane.x + 2 * sx, ui.pane.y + sy)
}

fn view_cells(ui: &Ui) -> impl Iterator<Item = (i32, i32)> {
    let (cols, rows) = ui.view.cells_for(ui.pane);
    (0..rows).flat_map(move |sy| (0..cols).map(move |sx| (sx, sy)))
}

fn words(ui: &Ui, g: &Game) -> String {
    ui.cursor_words(g).into_iter().map(|(s, _)| s).collect::<Vec<_>>().join(" / ")
}

/// Who or what stands on top at a cell of her grid, by name.
fn named_at(g: &Game, p: Pos) -> String {
    let you = g.you();
    let things = &you.craft.scene.things;
    if let Some(man) = things.at(p).find_map(|(id, _)| you.people.iter().find(|q| q.thing == Some(id))) {
        return man.name();
    }
    things.at(p).max_by_key(|(_, t)| things.kind_of(t).layer).map(|(_, t)| things.kind_of(t).name.clone()).expect("nothing there")
}

#[test]
fn it_is_off_until_asked_for() {
    let (g, mut ui) = frigate();
    assert_eq!(ui.view.parallax, 0.0);
    draw(&g, &mut ui);
    assert!(ui.aloft.all().next().is_none() && ui.view.shown(0, 0).is_none());
    for d in DEMOS {
        let (_, ui) = setup(d, 1805);
        assert_eq!(ui.view.parallax > 0.0, matches!(d, Demo::Parallax | Demo::Tack), "{d:?}");
    }
    ui.toggle_parallax();
    assert_eq!(ui.view.parallax, PARALLAX);
    ui.toggle_parallax();
    assert_eq!(ui.view.parallax, 0.0);
}

#[test]
fn switched_off_again_the_pane_is_drawn_exactly_as_if_it_had_never_been_on() {
    // Every mode that shows her decks, every level, and the demos with effects on the ship.
    let (g, _) = frigate();
    let deck = g.you().layout.deck_z;
    let mut cases: Vec<(Game, Ui, &str)> = Vec::new();
    for (mode, level) in [(Mode::Command, deck), (Mode::Command, deck - 1), (Mode::Command, deck + 1), (Mode::Walk, deck), (Mode::Look, deck)] {
        let (g, mut ui) = frigate();
        ui.mode = mode;
        ui.level = level;
        cases.push((g, ui, "frigate"));
    }
    for d in [Demo::Combat, Demo::Boarding, Demo::Fog, Demo::Squall] {
        let (mut g, mut ui) = setup(d, 1805);
        ui.mode = Mode::Command;
        for _ in 0..240 {
            g.tick();
        }
        cases.push((g, ui, d.key()));
    }
    for (g, mut ui, name) in cases {
        let before = draw(&g, &mut ui);
        ui.toggle_parallax();
        let on = draw(&g, &mut ui);
        ui.toggle_parallax();
        let after = draw(&g, &mut ui);
        assert_eq!(cells(&before), cells(&after), "{name}: the flat plan changed");
        if ui.mode == Mode::Command && ui.level >= g.you().layout.deck_z {
            assert_ne!(cells(&before), cells(&on), "{name}: parallax drew nothing new");
        }
    }
}

#[test]
fn her_masts_and_sails_stand_over_the_deck_and_not_below_it() {
    let (g, mut ui) = frigate();
    ui.toggle_parallax();
    draw(&g, &mut ui);
    let names: std::collections::HashSet<&str> = ui.aloft.all().map(|(_, _, s)| s.name).collect();
    for want in ["foretop", "maintop", "mizzen top", "fore yard", "main yard", "crossjack yard", "foresail", "mainsail", "fore topsail", "main topsail", "mizzen topsail", "jib", "spanker gaff"] {
        assert!(names.contains(want), "no {want}: {names:?}");
    }
    assert!(!names.contains("mizzen course"));
    // On the gundeck the upper deck is overhead: nothing aloft.
    ui.level -= 1;
    draw(&g, &mut ui);
    assert!(ui.aloft.all().next().is_none(), "rigging seen through the deck");
}

#[test]
fn what_is_aloft_is_what_she_has_set_and_has_left() {
    let (mut g, _) = frigate();
    let states = |g: &Game| -> Vec<(&'static str, &'static str)> { rig::pieces(&g.ships[0], (0.0, 4.0)).iter().map(|p| (p.name, p.state)).collect() };
    let has = |v: &[(&str, &str)], name: &str, state: &str| v.iter().any(|&(n, s)| n == name && s == state);
    let none = |v: &[(&str, &str)], name: &str| v.iter().all(|&(n, _)| n != name);
    let set = |g: &mut Game, to: f32| {
        g.ships[0].set = to;
        for f in g.ships[0].craft.foils.iter_mut() {
            f.set = to;
        }
    };
    // Plain sail: the courses draw.
    set(&mut g, 0.75);
    let v = states(&g);
    assert!(has(&v, "foresail", "") && has(&v, "mainsail", "") && has(&v, "main topsail", "") && has(&v, "fore yard", ""));
    // Fighting sail: courses furled on their yards.
    set(&mut g, 0.5);
    let v = states(&g);
    assert!(none(&v, "foresail") && none(&v, "mainsail") && has(&v, "fore yard", "furled") && has(&v, "main topsail", "") && has(&v, "jib", ""));
    // Furled altogether: bare yards and the sails on them.
    set(&mut g, 0.0);
    let v = states(&g);
    assert!(none(&v, "main topsail") && none(&v, "jib") && has(&v, "main topsail yard", "furled"));
    // Split, sprung and gone over the side.
    set(&mut g, 0.75);
    let rigging = &mut g.ships[0].rigging;
    rigging.sails.iter_mut().find(|s| s.foil == "main").unwrap().canvas.strain = 1.0;
    rigging.sails.iter_mut().find(|s| s.foil == "fore").unwrap().spar.strain = 1.0;
    rigging.sails.iter_mut().find(|s| s.foil == "mizzen").unwrap().spar.strain = 0.6;
    let v = states(&g);
    assert!(has(&v, "main topsail", "split") && has(&v, "mizzen topmast", "sprung"), "{v:?}");
    assert!(none(&v, "fore topsail") && none(&v, "fore topmast") && none(&v, "fore topsail yard"));
    assert!(has(&v, "foresail", ""), "her foresail draws on under the wreck");
    assert_eq!(rig::heights(&g.ships[0], 0).1, rig::heights(&g.ships[0], 0).0);
}

#[test]
fn on_every_level_a_click_names_the_thing_drawn_under_it() {
    let deck = frigate().0.you().layout.deck_z;
    for level in [deck + 1, deck - 1, deck - 2, deck - 4] {
        let (g, mut ui) = frigate();
        ui.level = level;
        ui.toggle_parallax();
        let f = draw(&g, &mut ui);
        let things: Vec<(i32, i32, Pos)> = view_cells(&ui)
            .filter_map(|(sx, sy)| {
                let s = ui.view.shown(sx, sy)?;
                (s.met == Met::Thing && ui.aloft.at(sx, sy).is_none()).then_some((sx, sy, s.at))
            })
            .collect();
        assert!(!things.is_empty(), "level {level}: nothing to click");
        for &(sx, sy, at) in things.iter().step_by(things.len() / 12 + 1) {
            let (x, y) = screen_of(&ui, sx, sy);
            let glyph = f.get(x, y).ch;
            assert!(ui.click(&g, x, y));
            let lit = draw(&g, &mut ui).get(x, y);
            assert_eq!((lit.ch, lit.bg), (glyph, HIGHLIGHT), "level {level}");
            let w = words(&ui, &g);
            assert!(w.contains(&named_at(&g, at)), "level {level}: ({sx},{sy}) shows {glyph} at {at:?}: {w}");
            ui.mode = Mode::Command;
            draw(&g, &mut ui);
        }
    }
}

#[test]
fn a_click_names_what_is_drawn_under_it() {
    let (g, mut ui) = frigate();
    ui.toggle_parallax();
    ui.view.parallax = 0.12; // strong enough that men stand well off their planks on screen
    let f = draw(&g, &mut ui);
    // Men and fittings drawn away from the cell under them, with nothing aloft over them.
    let strays: Vec<(i32, i32, Pos)> = view_cells(&ui)
        .filter_map(|(sx, sy)| {
            let s = ui.view.shown(sx, sy)?;
            (s.met == Met::Thing && s.at != s.floor && ui.aloft.at(sx, sy).is_none()).then_some((sx, sy, s.at))
        })
        .collect();
    assert!(strays.len() > 10, "{}", strays.len());
    for &(sx, sy, at) in strays.iter().step_by(5) {
        let (x, y) = screen_of(&ui, sx, sy);
        let glyph = f.get(x, y).ch;
        assert!(ui.click(&g, x, y));
        assert_eq!(ui.mode, Mode::Look);
        let lit = draw(&g, &mut ui).get(x, y);
        assert_eq!((lit.ch, lit.bg), (glyph, HIGHLIGHT), "the cursor is not on what was clicked");
        let w = words(&ui, &g);
        assert!(w.contains(&named_at(&g, at)), "({sx},{sy}) shows {glyph} at {at:?}: {w}");
        ui.mode = Mode::Command;
        draw(&g, &mut ui);
    }
    // What the sea is painted over is not reported as anything of hers lying under it.
    for (sx, sy) in view_cells(&ui) {
        let s = ui.view.shown(sx, sy).unwrap();
        if matches!(s.met, Met::Top | Met::Side | Met::Ground) {
            assert!(g.you().craft.in_footprint(s.at.x, s.at.y), "({sx},{sy}) is outside her: {s:?}");
        }
    }
    // Something aloft: it is named first, then what is under it.
    let (sx, sy, part) = ui.aloft.all().find(|(_, _, s)| s.name == "main yard").expect("no main yard");
    let (x, y) = screen_of(&ui, sx, sy);
    assert!(ui.click(&g, x, y));
    let f = draw(&g, &mut ui);
    assert_eq!(f.get(x, y).bg, HIGHLIGHT);
    let w = words(&ui, &g);
    assert!(w.starts_with("The main yard, aloft / under it:"), "{w}");
    assert_eq!(part.words(&g), "the main yard");
}

#[test]
fn the_cursor_names_what_it_lights_wherever_it_is_walked() {
    let (g, mut ui) = frigate();
    ui.toggle_parallax();
    ui.mode = Mode::Look;
    let l = g.you().layout.clone();
    // Down her from stem to stern, along a line off her masts.
    for y in l.bow_y..=l.stern_y {
        ui.cursor = Pos::new(l.cx + 3, y, l.deck_z);
        let f = draw(&g, &mut ui);
        let (sx, sy) = view_cells(&ui).find(|&(sx, sy)| ui.view.shown(sx, sy).is_some_and(|s| s.floor == ui.cursor)).expect("the cursor is off the pane");
        let (x, y_screen) = screen_of(&ui, sx, sy);
        assert_eq!(f.get(x, y_screen).bg, HIGHLIGHT, "row {y}");
        assert_eq!(ui.cursor_words(&g), ui.seen(&g, sx, sy), "row {y}");
    }
    // Flat, the words are of the cell itself, as they always were.
    ui.toggle_parallax();
    ui.cursor = Pos::new(l.cx + 3, l.stern_y - 2, l.deck_z);
    draw(&g, &mut ui);
    assert_eq!(ui.cursor_words(&g), screen::look_at(&g, ui.cursor));
}

#[test]
fn finding_a_man_from_the_roll_lights_him_where_he_stands() {
    let (g, mut ui) = frigate();
    ui.toggle_parallax();
    ui.view.parallax = 0.12;
    draw(&g, &mut ui);
    let you = g.you();
    let mid = (you.layout.bow_y + you.layout.stern_y) / 2;
    let deck = you.layout.deck_z;
    // The man on deck furthest fore or aft.
    let (man, p) = you.people.iter().filter_map(|m| you.pos_of(m).filter(|p| p.z == deck).map(|p| (m, p))).max_by_key(|(_, p)| (p.y - mid).abs()).unwrap();
    ui.look_to(&g, p);
    draw(&g, &mut ui);
    assert_ne!(ui.cursor, p, "this test wants a man who is drawn off his plank");
    let w = words(&ui, &g);
    assert!(w.contains(&man.name()), "{}: {w}", man.name());
    // Flat, the cursor goes to the man himself.
    ui.toggle_parallax();
    ui.look_to(&g, p);
    assert_eq!(ui.cursor, p);
}

#[test]
fn clicks_in_every_mode() {
    let (g, mut ui) = frigate();
    draw(&g, &mut ui);
    // Flat: the look cursor goes to the cell under the pointer.
    let (cols, rows) = ui.view.cells_for(ui.pane);
    let (x, y) = screen_of(&ui, cols / 2 + 2, rows / 2 - 6);
    assert!(ui.click(&g, x + 1, y), "either character of a wide cell");
    assert_eq!((ui.mode, ui.cursor), (Mode::Look, Pos::new(ui.view.center.x + 2, ui.view.center.y - 6, ui.level)));
    let f = draw(&g, &mut ui);
    assert_eq!(f.get(x, y).bg, HIGHLIGHT);
    // Off her, into the sea, it says so and leaves the cursor where it was.
    let was = ui.cursor;
    let (sea_x, sea_y) = screen_of(&ui, 2, rows / 2);
    for mode in [Mode::Command, Mode::Look] {
        ui.mode = mode;
        assert!(ui.click(&g, sea_x, sea_y));
        assert_eq!((ui.mode, ui.cursor, ui.message.as_str()), (mode, was, "You see: the sea."));
    }
    // Off the pane, and with the glass up, nothing happens.
    assert!(!ui.click(&g, ui.pane.x + ui.pane.w + 5, ui.pane.y + 3));
    ui.mode = Mode::Glass;
    assert!(!ui.click(&g, x, y));
    // Walking, a click only says what is there.
    ui.mode = Mode::Walk;
    ui.toggle_parallax();
    draw(&g, &mut ui);
    let (sx, sy, _) = ui.aloft.all().find(|(_, _, s)| s.name == "maintop").expect("no maintop in walk mode");
    let (x, y) = screen_of(&ui, sx, sy);
    assert!(ui.click(&g, x, y));
    assert_eq!((ui.mode, ui.message.as_str()), (Mode::Walk, "You see: the maintop."));
}

#[test]
fn over_the_side_it_is_the_sea_or_the_ship_lying_there() {
    let (g, mut ui) = setup(Demo::Boarding, 1805);
    ui.toggle_parallax();
    ui.mode = Mode::Command;
    draw(&g, &mut ui);
    // Cells the sea (or her neighbour) was painted over, with nothing aloft.
    let clear: Vec<(i32, i32)> = view_cells(&ui)
        .filter(|&(sx, sy)| ui.aloft.at(sx, sy).is_none() && ui.view.shown(sx, sy).is_some_and(|s| s.met == Met::Nothing && !g.you().craft.in_footprint(s.floor.x, s.floor.y) && !g.you().craft.scene.things.has_any_at(s.floor)))
        .collect();
    assert!(clear.len() > 100, "{}", clear.len());
    let mut said = std::collections::HashSet::new();
    for (sx, sy) in clear {
        let (x, y) = screen_of(&ui, sx, sy);
        ui.click(&g, x, y);
        assert_eq!(ui.mode, Mode::Command);
        said.insert(ui.message.clone());
        let words: Vec<String> = ui.seen(&g, sx, sy).into_iter().map(|(s, _)| s).collect();
        assert_eq!(words.len(), 1, "{words:?}");
    }
    let enemy = format!("You see: the {}.", g.ships[1].name);
    assert!(said.contains("You see: the sea.") && said.contains(&enemy) && said.len() == 2, "{said:?}");
}

#[test]
fn another_ships_masts_stand_over_her_deck_alongside() {
    let (g, mut ui) = setup(Demo::Boarding, 1805);
    ui.toggle_parallax();
    draw(&g, &mut ui);
    assert!(g.in_sight(1));
    let ships: std::collections::HashSet<usize> = ui.aloft.all().map(|(_, _, s)| s.ship).collect();
    assert!(ships.contains(&0) && ships.contains(&1), "{ships:?}");
    let hers = ui.aloft.all().find(|(_, _, s)| s.ship == 1).unwrap().2;
    assert!(hers.words(&g).starts_with(&format!("the {}'s ", g.ships[1].name)), "{}", hers.words(&g));
}

#[test]
fn a_splinter_flies_where_the_deck_is_drawn() {
    let (mut g, mut ui) = frigate();
    let you = g.you();
    let l = you.layout.clone();
    // A mark two levels over the deck, well aft of the middle.
    let p = [l.cx as f32 + 0.5, l.stern_y as f32 - 3.5, l.deck_z as f32 + 2.0];
    let at = you.craft.placement().to_world(p);
    g.marks.push(Mark2 { at, ch: '!', fg: Rgb::WHITE, ttl: 100.0 });
    ui.toggle_parallax();
    ui.view.parallax = 0.12;
    let f = draw(&g, &mut ui);
    let (sx, sy) = ui.view.project(l.cx as f32, l.stern_y as f32 - 4.0, 2.0).unwrap();
    let (x, y) = screen_of(&ui, sx, sy);
    let (cols, rows) = ui.view.cells_for(ui.pane);
    let flat_row = rows / 2 + (l.stern_y - 4 - ui.view.center.y);
    assert!(sy > flat_row, "higher up is further from the middle: row {sy}, flat {flat_row} of {cols} x {rows}");
    // Unless the rigging covers it, the mark is drawn at its height.
    if ui.aloft.at(sx, sy).is_none() {
        assert_eq!(f.get(x, y).ch, '!', "({sx},{sy})");
    }
}
