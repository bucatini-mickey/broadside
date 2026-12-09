//! The rooms below her decks (SHP-10).

use broadside::data;
use broadside::game::{Game, Scenario};
use tachyon::prelude::*;

fn standable_cells(g: &Game, name: &str) -> usize {
    let s = &g.ships[0];
    let r = s.layout.room(name).unwrap();
    let w = &s.craft.scene.world;
    let mut n = 0;
    for y in r.y0..=r.y1 {
        for x in r.x0..=r.x1 {
            n += w.standable(Pos::new(x, y, r.z)) as usize;
        }
    }
    n
}

#[test]
fn ships_of_size_have_their_rooms_where_the_primer_puts_them() {
    for (i, class) in data::load_all().iter().enumerate() {
        let g = Game::new(Scenario::FreeSailing(i), 3);
        let l = &g.ships[0].layout;
        if class.length_m < 25.0 {
            assert!(l.rooms.is_empty(), "{}: a boat has no rooms", class.key);
            continue;
        }
        for name in ["captain's cabin", "galley", "sick berth", "cockpit"] {
            assert!(l.room(name).is_some(), "{}: no {name}", class.key);
            assert!(standable_cells(&g, name) >= 6, "{}: the {name} has floor to stand on ({})", class.key, standable_cells(&g, name));
        }
        assert_eq!(l.room("wardroom").is_some(), !class.gundecks().is_empty(), "{}: wardroom only where there is a gundeck", class.key);
        let (cabin, galley, cockpit, sick) = (l.room("captain's cabin").unwrap(), l.room("galley").unwrap(), l.room("cockpit").unwrap(), l.room("sick berth").unwrap());
        assert_eq!(cabin.y1, l.stern_y, "{}: the cabin is right aft", class.key);
        assert!(galley.y1 < cabin.y0, "{}: the galley is forward of the cabin", class.key);
        assert!(sick.y1 < cockpit.y0, "{}: the sick berth lies forward of the cockpit", class.key);
        assert!(cabin.z < l.deck_z && cockpit.z <= cabin.z, "{}: below her weather deck, the cockpit no higher than the cabin", class.key);
        // No two rooms on one deck share a cell.
        for (a, ra) in l.rooms.iter().enumerate() {
            for rb in l.rooms.iter().skip(a + 1) {
                let clash = ra.z == rb.z && ra.y0 <= rb.y1 && rb.y0 <= ra.y1;
                assert!(!clash, "{}: the {} and the {} overlap", class.key, ra.name, rb.name);
            }
        }
    }
}

#[test]
fn a_place_knows_which_room_it_is_in() {
    let g = Game::new(Scenario::FreeSailing(4), 3);
    let l = &g.ships[0].layout;
    let cabin = l.room("captain's cabin").unwrap();
    let inside = Pos::new(l.cx, (cabin.y0 + cabin.y1) / 2, cabin.z);
    assert_eq!(l.room_at(inside).map(|r| r.name), Some("captain's cabin"));
    assert!(l.room_at(Pos::new(l.cx, cabin.y0, l.deck_z)).is_none(), "the weather deck is no room");
    assert!(l.room_at(Pos::new(l.cx, l.bow_y, 1)).is_none());
}
