//! A gun captain takes time to understand a new mark (GUN-15): six seconds
//! and up to twenty-six more the less he knows his laying; until then his
//! gun does not fire at it.

use broadside::crew::skill_index;
use broadside::drill::{heed_time, HEED_BASE, HEED_SPAN};
use broadside::game::{Game, Scenario, SECS};
use broadside::ship::Fire;

#[test]
fn the_time_to_understand_follows_the_old_rule() {
    assert_eq!(heed_time(1.0), HEED_BASE);
    assert_eq!(heed_time(0.0), HEED_BASE + HEED_SPAN);
    assert!((heed_time(0.5) - 19.0).abs() < 1e-4);
    assert!(heed_time(0.8) < heed_time(0.3));
}

fn ready_ship_with_a_stranger_on_the_beam() -> Game {
    let mut g = Game::new(Scenario::Action, 5);
    g.captains[1] = None;
    g.ships[0].orders.quarters = true;
    g.ships[0].orders.fire = Fire::Hold;
    // Let her guns come to the ready with no mark named.
    for _ in 0..(150.0 / SECS) as usize {
        g.tick();
    }
    g
}

fn hold_abeam(g: &mut Game) {
    let (_, stbd) = g.ships[0].craft.axes();
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.ships[1].craft.x = x + stbd.0 * 450.0;
    g.ships[1].craft.y = y + stbd.1 * 450.0;
}

#[test]
fn a_new_mark_is_not_fired_on_until_her_gun_captain_has_understood() {
    let mut g = ready_ship_with_a_stranger_on_the_beam();
    let ready = g.ships[0].guns.iter().filter(|s| s.ready()).count();
    assert!(ready >= 2, "{ready} guns ready");
    // The best and the worst layer of her gun captains.
    let caps: Vec<usize> = (0..g.ships[0].guns.len()).filter_map(|i| g.ships[0].gun_captain(i)).collect();
    let k = skill_index("gunlaying");
    g.ships[0].people[caps[0]].skills[k] = 0.95;
    g.ships[0].people[caps[1]].skills[k] = 0.05;
    let (fast, slow) = (g.ships[0].people[caps[0]].gun.unwrap().0, g.ships[0].people[caps[1]].gun.unwrap().0);

    hold_abeam(&mut g);
    g.ships[0].orders.target = Some(1);
    g.ships[0].orders.fire = Fire::AtWill;
    g.tick();
    let (hf, hs) = (g.ships[0].guns[fast].heed, g.ships[0].guns[slow].heed);
    assert!(hf < hs, "a skilled captain understands sooner: {hf:.1} vs {hs:.1}");
    assert!((HEED_BASE - 1.0..=HEED_BASE + 3.0).contains(&hf), "{hf}");
    assert!(hs > 25.0 && hs <= HEED_BASE + HEED_SPAN, "{hs}");

    // Nothing is fired at the new mark inside the first five seconds.
    let before: u32 = g.ships[0].guns.iter().map(|s| s.fired).sum();
    for _ in 0..(4.5 / SECS) as usize {
        hold_abeam(&mut g);
        g.tick();
    }
    let after: u32 = g.ships[0].guns.iter().map(|s| s.fired).sum();
    assert_eq!(before, after, "a gun fired before anyone had understood the mark");

    // The quick one is firing on her well before the slow one has understood.
    for _ in 0..(12.0 / SECS) as usize {
        hold_abeam(&mut g);
        g.tick();
    }
    assert!(g.ships[0].guns[slow].heed > 5.0, "the dull one is still puzzling it out");
    assert_eq!(g.ships[0].guns[slow].fired, 0, "the dull one has not fired yet");

    // In the end they all hear it.
    for _ in 0..(40.0 / SECS) as usize {
        hold_abeam(&mut g);
        g.tick();
    }
    assert_eq!(g.ships[0].guns[slow].heed, 0.0);
    assert!(g.ships[0].guns.iter().map(|s| s.fired).sum::<u32>() > before, "she fired once they understood");
}

#[test]
fn naming_the_same_mark_again_costs_nothing() {
    let mut g = ready_ship_with_a_stranger_on_the_beam();
    g.ships[0].orders.target = Some(1);
    g.tick();
    for _ in 0..(40.0 / SECS) as usize {
        g.tick();
    }
    assert!(g.ships[0].guns.iter().all(|s| s.heed == 0.0));
    g.ships[0].orders.target = Some(1);
    g.tick();
    assert!(g.ships[0].guns.iter().all(|s| s.heed == 0.0), "the same mark is not news");
}
