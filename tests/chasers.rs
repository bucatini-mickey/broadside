//! Bow and stern chasers (GUN-27): guns at the ends of her can be trained
//! well toward her head or her wake; the broadside guns cannot.

use broadside::drill::{Arc, CHASE_TRAIN, MAX_TRAIN};
use broadside::game::{Game, Scenario, SECS};
use broadside::ship::Fire;

#[test]
fn the_arc_widens_only_at_her_ends() {
    let bow = Arc::at(0.05);
    assert_eq!((bow.fore, bow.aft), (CHASE_TRAIN, MAX_TRAIN));
    assert!(bow.chaser());
    let stern = Arc::at(0.95);
    assert_eq!((stern.fore, stern.aft), (MAX_TRAIN, CHASE_TRAIN));
    assert!(stern.chaser());
    let waist = Arc::at(0.5);
    assert_eq!(waist, Arc::BROADSIDE);
    assert!(!waist.chaser());
    // Toward the bow is positive; the bow chaser reaches well forward but not far aft.
    assert!(bow.contains(0.9 * CHASE_TRAIN) && !bow.contains(-1.5 * MAX_TRAIN));
    assert!(!waist.contains(2.0 * MAX_TRAIN));
    assert_eq!(bow.clamp(3.0), CHASE_TRAIN);
    assert_eq!(stern.clamp(-3.0), -CHASE_TRAIN);
}

#[test]
fn every_class_with_a_broadside_has_chasers_at_her_ends_and_none_amidships() {
    for i in 0..7 {
        let g = Game::new(Scenario::FreeSailing(i), 2);
        let s = &g.ships[0];
        let (bow_y, len) = (s.layout.bow_y as f32, s.layout.length as f32);
        let mut chasers = 0;
        for slot in &s.layout.guns {
            let frac = (slot.pos.y as f32 - bow_y) / (len - 1.0).max(1.0);
            if (0.3..0.7).contains(&frac) {
                assert!(!slot.arc.chaser(), "{}: a gun at {frac:.2} of her length is no chaser", s.class.key);
            }
            chasers += slot.arc.chaser() as usize;
        }
        if s.layout.guns.len() >= 6 {
            assert!(chasers >= 2, "{}: {chasers} chasers", s.class.key);
        }
    }
}

/// Lay a stranger `rel` radians off her head (positive to starboard) and fire
/// at will; say which guns fired.
fn fire_at(rel: f32) -> (Game, Vec<usize>) {
    let mut g = Game::new(Scenario::Action, 5);
    g.captains[1] = None;
    // She keeps way on, so the stranger is held `rel` off her head every tick.
    let hold = |g: &mut Game| {
        let (fwd, stbd) = g.ships[0].craft.axes();
        let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
        g.ships[1].craft.x = x + (fwd.0 * rel.cos() + stbd.0 * rel.sin()) * 450.0;
        g.ships[1].craft.y = y + (fwd.1 * rel.cos() + stbd.1 * rel.sin()) * 450.0;
    };
    g.ships[0].orders.quarters = true;
    g.ships[0].orders.target = Some(1);
    g.ships[0].orders.fire = Fire::AtWill;
    for _ in 0..(240.0 / SECS) as usize {
        hold(&mut g);
        g.tick();
    }
    let fired = (0..g.ships[0].guns.len()).filter(|&i| g.ships[0].guns[i].fired > 0).collect();
    (g, fired)
}

#[test]
fn only_the_chasers_bear_on_a_stranger_fine_on_the_bow_or_quarter() {
    for (rel_deg, side, name) in [(50.0f32, 1, "starboard bow"), (-50.0, -1, "larboard bow"), (130.0, 1, "starboard quarter"), (-130.0, -1, "larboard quarter")] {
        let (g, fired) = fire_at(rel_deg.to_radians());
        let s = &g.ships[0];
        assert!(!fired.is_empty(), "{name}: no chaser fired");
        for &i in &fired {
            let slot = &s.layout.guns[i];
            assert!(slot.arc.chaser(), "{name}: gun {i} is no chaser");
            assert_eq!(slot.side, side, "{name}: gun {i} is on the wrong side");
        }
        assert!(s.craft.holes.is_empty(), "{name}: she shot her own hull");
    }
}

#[test]
fn a_stranger_on_the_beam_is_the_broadsides_and_one_dead_ahead_is_nobodys() {
    let (g, fired) = fire_at(90.0f32.to_radians());
    let s = &g.ships[0];
    let on_beam = fired.iter().filter(|&&i| !s.layout.guns[i].arc.chaser()).count();
    assert!(on_beam >= 2, "the beam guns fired: {on_beam}");
    let (_, fired) = fire_at(0.0);
    assert!(fired.is_empty(), "a mark dead ahead is outside every arc: {fired:?} fired");
}
