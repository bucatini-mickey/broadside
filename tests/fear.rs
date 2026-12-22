//! Fear from gunfire within 400 m, scaled by bravery (PSY-02): one of a man's feelings (PSY-03).

use broadside::crew::{self, flinch, reaches, FEAR_RANGE};
use broadside::game::{Game, Scenario, SECS};
use broadside::mood::{Event, Feeling, Mood};
use broadside::ship::Fire;

fn man(bravery: f32, discipline: f32) -> crew::Person {
    let mut g = Game::new(Scenario::FreeSailing(0), 2);
    let mut p = g.ships.remove(0).people.remove(3);
    p.bravery = bravery;
    p.discipline = discipline;
    p.mood = Mood::default();
    p
}

/// How much a report of `loud` at `dist` metres frightens a man who was easy before it.
fn fright(p: &crew::Person, dist: f32, loud: f32) -> f32 {
    let mut p = p.clone();
    p.appraise(Event::Gunfire, reaches(dist, loud));
    p.fear()
}

/// How afraid a man this much afraid still is some seconds later.
fn fear_after(p: &crew::Person, fear: f32, secs: f32) -> f32 {
    let mut p = p.clone();
    p.mood.feel(Feeling::Fear, fear, Event::Gunfire);
    p.settle(secs);
    p.fear()
}

#[test]
fn a_bang_frightens_near_more_than_far_and_the_brave_less() {
    let timid = man(0.1, 0.5);
    let bold = man(0.9, 0.5);
    assert_eq!(fright(&timid, FEAR_RANGE, 1.0), 0.0, "nothing at 400 m");
    assert_eq!(fright(&timid, 900.0, 1.0), 0.0);
    assert!(fright(&timid, 100.0, 1.0) > fright(&timid, 300.0, 1.0));
    assert!(fright(&timid, 100.0, 1.0) > 3.0 * fright(&bold, 100.0, 1.0), "bravery scales it");
    assert!(fright(&timid, 100.0, 1.5) > fright(&timid, 100.0, 0.5), "a ball striking home is louder than one in the sea");
}

#[test]
fn fear_fades_the_quicker_the_steadier_the_man() {
    let loose = man(0.5, 0.1);
    let steady = man(0.5, 0.9);
    assert!(fear_after(&steady, 0.8, 10.0) < fear_after(&loose, 0.8, 10.0));
    assert!(fear_after(&loose, 0.8, 10.0) < 0.8);
    assert_eq!(fear_after(&loose, 0.8, 1000.0), 0.0);
}

#[test]
fn fear_spoils_a_mans_work_unless_he_is_steady() {
    let mut loose = man(0.5, 0.1);
    let mut steady = man(0.5, 0.9);
    assert_eq!(flinch(&loose), 0.0);
    for p in [&mut loose, &mut steady] {
        p.mood.feel(Feeling::Fear, 0.9, Event::Gunfire);
    }
    assert!(flinch(&loose) > flinch(&steady));
    assert!(flinch(&loose) > 0.5);
}

#[test]
fn a_ship_hears_gunfire_within_400_m_only_and_it_fades() {
    let mut g = Game::new(Scenario::FreeSailing(2), 6);
    let s = &mut g.ships[0];
    let (x, y) = (s.craft.x, s.craft.y);
    s.hear_bang(x + 900.0, y, 1.0);
    assert_eq!(s.dread(), 0.0, "far off, she hears nothing that matters");
    for _ in 0..8 {
        s.hear_bang(x + 250.0, y, 1.0);
    }
    let after = s.dread();
    assert!(after > 0.05, "dread {after}");
    // The braver half of her people are the less afraid.
    let mut by_nerve: Vec<(f32, f32)> = s.people.iter().map(|p| (p.bravery, p.fear())).collect();
    by_nerve.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = by_nerve.len() / 2;
    let mean = |v: &[(f32, f32)]| v.iter().map(|x| x.1).sum::<f32>() / v.len() as f32;
    assert!(mean(&by_nerve[..half]) > mean(&by_nerve[half..]), "the timid half is the more afraid");
    // Quiet again, it passes.
    for _ in 0..(150.0 / SECS) as usize {
        g.tick();
    }
    assert!(g.ships[0].dread() < 0.2 * after, "dread {} after the guns stopped", g.ships[0].dread());
}

#[test]
fn an_enemys_guns_frighten_her_men_and_her_own_do_not() {
    let mut g = Game::new(Scenario::Action, 5);
    // Bring them to 300 m, her people at quarters, his guns firing; hers hold.
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.ships[1].craft.x = x + 300.0;
    g.ships[1].craft.y = y;
    g.captains[1] = None;
    // He lies with her on his starboard beam (heading south, she to the west of him).
    g.ships[1].craft.heading = std::f32::consts::PI;
    g.ships[1].orders.course = Some(std::f32::consts::PI);
    g.ships[1].orders.sail = 0.0;
    g.ships[1].orders.quarters = true;
    g.ships[1].orders.target = Some(0);
    g.ships[1].orders.fire = Fire::AtWill;
    g.ships[0].orders.quarters = true;
    g.ships[0].orders.fire = Fire::Hold;
    let mut peak = 0.0f32;
    for _ in 0..(150.0 / SECS) as usize {
        // They keep station so the range holds.
        g.ships[1].craft.x = g.ships[0].craft.x + 300.0;
        g.ships[1].craft.y = g.ships[0].craft.y;
        g.tick();
        peak = peak.max(g.ships[0].dread());
    }
    let fired: u32 = g.ships[1].guns.iter().map(|s| s.fired).sum();
    assert!(fired > 0, "the stranger fired");
    assert!(peak > 0.03, "her men grew afraid: peak dread {peak}");
    assert!(g.ships[0].guns.iter().all(|s| s.fired == 0));
}

#[test]
fn her_own_broadside_does_not_frighten_her() {
    let mut g = Game::new(Scenario::Action, 5);
    g.captains[1] = None;
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.ships[1].craft.x = x + 300.0;
    g.ships[1].craft.y = y;
    g.ships[0].orders.quarters = true;
    g.ships[0].orders.target = Some(1);
    g.ships[0].orders.fire = Fire::AtWill;
    for _ in 0..(120.0 / SECS) as usize {
        g.ships[1].craft.x = g.ships[0].craft.x + 300.0;
        g.ships[1].craft.y = g.ships[0].craft.y;
        g.tick();
    }
    assert!(g.ships[0].guns.iter().any(|s| s.fired > 0), "she fired");
    let theirs: u32 = g.ships[1].guns.iter().map(|s| s.fired).sum();
    assert_eq!(theirs, 0);
    // Only splashes and strikes of her own shot near her can touch her people.
    assert!(g.ships[0].dread() < 0.1, "dread {}", g.ships[0].dread());
}
