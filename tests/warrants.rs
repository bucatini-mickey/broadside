//! The warranted and standing officers (CRW-09): surgeon, cook, master,
//! boatswain, purser, carried by size of ship and standing where their trade
//! is.

use broadside::crew::Role;
use broadside::data;
use broadside::game::{Game, Scenario, SECS};

fn count(g: &Game, r: Role) -> usize {
    g.ships[0].people.iter().filter(|p| p.role == r).count()
}

#[test]
fn ships_carry_their_warrant_officers_by_size() {
    for (i, class) in data::load_all().iter().enumerate() {
        let g = Game::new(Scenario::FreeSailing(i), 7);
        let n = class.max_crew;
        for (role, from) in [(Role::Surgeon, 50), (Role::Cook, 50), (Role::Master, 100), (Role::Boatswain, 100), (Role::Purser, 250)] {
            let want = (n >= from) as usize;
            assert_eq!(count(&g, role), want, "{} ({n} men): {} of {}", class.key, count(&g, role), role.name());
        }
        // The men who have the post are trained for it.
        let s = &g.ships[0];
        for p in &s.people {
            match p.role {
                Role::Surgeon => assert!(p.skill("medicine") >= 0.4, "{}: surgeon {:.2}", class.key, p.skill("medicine")),
                Role::Cook => assert!(p.skill("cooking") >= 0.35),
                Role::Master => assert!(p.skill("navigation") >= 0.45),
                Role::Boatswain => assert!(p.skill("rigging") >= 0.5 && p.skill("seamanship") >= 0.5),
                _ => {}
            }
        }
        assert_eq!(s.people.len(), n as usize, "her whole company is still there");
    }
}

#[test]
fn the_gun_crews_and_tops_are_still_manned_first() {
    let g = Game::new(Scenario::TheLine, 7);
    let s = &g.ships[0];
    let captains = s.people.iter().filter(|p| p.role == Role::GunCaptain).count();
    assert_eq!(captains, s.guns.len(), "every gun has her captain");
    assert!(count(&g, Role::Topman) >= 80, "{} topmen", count(&g, Role::Topman));
}

#[test]
fn the_surgeon_and_cook_keep_to_their_rooms() {
    let mut g = Game::new(Scenario::FreeSailing(3), 7);
    // Never the captain's watch below: work in the day, stand to at quarters.
    for _ in 0..(120.0 / SECS) as usize {
        g.tick();
    }
    let s = &g.ships[0];
    let mut seen = 0;
    for (role, room) in [(Role::Surgeon, "cockpit"), (Role::Cook, "galley")] {
        let p = s.people.iter().find(|p| p.role == role).unwrap();
        let at = s.station_of(p, false).unwrap();
        assert!(s.layout.room(room).unwrap().holds(at), "{}'s place is in the {room}", role.name());
        let at = s.station_of(p, true).unwrap();
        assert!(s.layout.room(room).unwrap().holds(at), "{} at quarters is in the {room}", role.name());
        if let Some(pos) = s.pos_of(p) {
            // He is on his way, asleep below, or there.
            seen += 1;
            assert!(pos.z <= s.layout.deck_z, "{}", role.name());
        }
    }
    assert!(seen >= 1, "they are aboard as creatures");
}

#[test]
fn at_quarters_the_surgeon_goes_down_to_the_cockpit_and_the_purser_to_help() {
    let frigate = data::load_all().iter().position(|c| c.key == "frigate_38").unwrap();
    let mut g = Game::new(Scenario::FreeSailing(frigate), 7);
    g.ships[0].orders.quarters = true;
    for _ in 0..(120.0 / SECS) as usize {
        g.tick();
    }
    let s = &g.ships[0];
    let cockpit = s.layout.room("cockpit").unwrap();
    for role in [Role::Surgeon, Role::Purser] {
        let p = s.people.iter().find(|p| p.role == role).unwrap();
        let pos = s.pos_of(p).expect("embarked");
        assert!(cockpit.holds(pos) || (pos.z == cockpit.z && pos.dist2d(s.station_of(p, true).unwrap()) <= 2), "{} is at {pos:?}, cockpit {cockpit:?}", role.name());
    }
}
