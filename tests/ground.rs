//! A ship pounding on a bank (a puff drives her on, she lifts off, she strikes again) is told
//! once in the log: she takes the ground, and she floats off once she has stayed off a while
//! (`Game::news`, `OFF_THE_GROUND`). Before, every touch and every lift was a line of its own.

use broadside::data;
use broadside::game::{Game, Scenario, OFF_THE_GROUND, SECS};
use tachyon::craft::CraftEvent;

fn told(g: &Game, what: &str) -> usize {
    g.log.lines.iter().filter(|(l, _)| l.contains(what)).count()
}

#[test]
fn a_ship_pounding_on_a_bank_is_told_once_and_floats_off_when_she_stays_off() {
    let cutter = data::load_all().iter().position(|c| c.key == "cutter_8").unwrap();
    let mut g = Game::new(Scenario::FreeSailing(cutter), 3);
    let at = (g.ships[0].craft.x, g.ships[0].craft.y);
    // She strikes, lifts and strikes again, every few seconds, for half a minute.
    for k in 0..12 {
        let e = if k % 2 == 0 { CraftEvent::Grounded { speed: 0.5, at } } else { CraftEvent::Refloated };
        g.ships[0].craft.events.push(e);
        for _ in 0..5 {
            g.tick();
        }
    }
    assert_eq!(told(&g, "takes the ground"), 1, "told once while she pounds");
    assert_eq!(told(&g, "floats off"), 0, "not off yet: she keeps striking");
    // Off, and she stays off: then she floats off, once.
    for _ in 0..((OFF_THE_GROUND + 2.0) / SECS) as usize {
        g.tick();
    }
    assert_eq!(told(&g, "floats off"), 1);
    // A new grounding later is news again.
    g.ships[0].craft.events.push(CraftEvent::Grounded { speed: 1.5, at });
    g.tick();
    assert_eq!(told(&g, "takes the ground"), 2);
}
