//! A captain gives chase to a ship that runs from him, holding her on the
//! bow so that his chasers bear (CAP-11).

use broadside::ai::{Captain, Mission};
use broadside::game::{Game, Scenario, SECS};

/// Ship 0 under an AI captain, 1100 m behind a ship running north under a
/// quarter of her canvas (so she can be caught), both under way.
fn stern_chase(seed: u64, running: bool) -> Game {
    let mut g = Game::new(Scenario::Action, seed);
    g.ships[0].player = false;
    g.captains[0] = Some(Captain::from(&g.ships[0].people[0]));
    g.captains[1] = None;
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.ships[1].craft.x = x;
    g.ships[1].craft.y = y - 1100.0;
    for i in 0..2 {
        g.ships[i].craft.heading = 0.0;
        g.ships[i].orders.course = Some(0.0);
        g.ships[i].orders.sail = if i == 0 || !running { 1.0 } else { 0.3 };
        g.ships[i].set = g.ships[i].orders.sail;
        g.ships[i].craft.vy = -5.0;
    }
    if !running {
        g.ships[1].craft.vy = 0.0;
        g.ships[1].orders.sail = 0.0;
        g.ships[1].set = 0.0;
    }
    g
}

#[test]
fn a_faster_ship_gives_chase_to_one_that_runs_and_fires_her_bow_chasers() {
    let mut g = stern_chase(5, true);
    let r0 = (g.ships[1].craft.y - g.ships[0].craft.y).abs();
    let (mut chased, mut asked) = (false, false);
    // Which guns fired while the chase was on (he turns broadside when he closes).
    let mut in_chase: Vec<usize> = Vec::new();
    for _ in 0..(420.0 / SECS) as usize {
        let before: Vec<u32> = g.ships[0].guns.iter().map(|s| s.fired).collect();
        let was_chasing = matches!(g.captains[0].as_ref().unwrap().mission, Mission::Chase(1));
        g.tick();
        chased |= matches!(g.captains[0].as_ref().unwrap().mission, Mission::Chase(1));
        asked |= g.ships[0].orders.quarters;
        if was_chasing {
            for (i, s) in g.ships[0].guns.iter().enumerate() {
                if s.fired > before[i] && !in_chase.contains(&i) {
                    in_chase.push(i);
                }
            }
        }
    }
    assert!(chased, "he never gave chase: {}", g.captains[0].as_ref().unwrap().describe());
    assert!(asked, "he beat to quarters as he closed");
    let s = &g.ships[0];
    let fired = in_chase;
    assert!(!fired.is_empty(), "no chaser fired; range {:.0} m (was {r0:.0})", (g.ships[1].craft.y - s.craft.y).hypot(g.ships[1].craft.x - s.craft.x));
    for i in fired {
        assert!(s.layout.guns[i].arc.chaser(), "gun {i} is no chaser");
    }
}

#[test]
fn he_does_not_chase_a_ship_that_lies_still() {
    let mut g = stern_chase(5, false);
    let mut chased = false;
    for _ in 0..(60.0 / SECS) as usize {
        g.tick();
        chased |= matches!(g.captains[0].as_ref().unwrap().mission, Mission::Chase(_));
    }
    assert!(!chased, "a ship lying to is engaged, not chased");
    assert!(matches!(g.captains[0].as_ref().unwrap().mission, Mission::Engage(1)));
}
