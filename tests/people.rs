//! The people's lasting marks: who they belong with (PSY-09), what they lose
//! for good (BOD-12) and the fallen who stay (BOD-06).

use broadside::crew::{self, Losses, Role, MESS_SIZE};
use broadside::game::{wound, Game, Scenario, SECS};
use tachyon::life::body::DamageKind;
use tachyon::lang::Culture;
use tachyon::prelude::*;

fn run(g: &mut Game, secs: f64) {
    for _ in 0..(secs / SECS) as usize {
        g.tick();
    }
}

#[test]
fn a_company_is_told_off_into_messes_with_friends_and_grudges() {
    let culture = Culture::new(5);
    let mut rng = Rng::new(9);
    let crew = crew::company(&culture, 200, 20, &[6; 20], &mut rng);
    // The captain dines alone, the officers together, the people in messes of eight within a watch.
    assert_eq!(crew[0].ties.mess, 0);
    assert!(crew.iter().filter(|p| p.ties.mess == 0).count() == 1);
    let mut sizes = std::collections::BTreeMap::new();
    for p in crew.iter().filter(|p| p.ties.mess >= 2) {
        sizes.entry(p.ties.mess).or_insert_with(Vec::new).push(p.starboard_watch);
    }
    assert!(sizes.len() >= 20, "{} messes", sizes.len());
    for (m, watches) in &sizes {
        assert!(watches.len() <= MESS_SIZE, "mess {m} has {}", watches.len());
        assert!(watches.iter().all(|&w| w == watches[0]), "mess {m} keeps one watch");
    }
    // Friends are mutual and mess together; no man is his own friend.
    let mut friends = 0;
    for (i, p) in crew.iter().enumerate() {
        if let Some(f) = p.ties.friend {
            friends += 1;
            assert_ne!(f, i);
            assert_eq!(crew[f].ties.friend, Some(i), "{} and {} are friends both ways", p.name(), crew[f].name());
            assert_eq!(crew[f].ties.mess, p.ties.mess, "friends mess together");
        }
    }
    assert!(friends > crew.len() / 4 && friends < crew.len(), "{friends} men have a particular friend");
    // Grudges are against officers, never the captain or another officer's own.
    let mut grudges = 0;
    for p in &crew {
        if let Some(o) = p.ties.grudge {
            grudges += 1;
            assert!(matches!(crew[o].role, Role::Lieutenant | Role::Midshipman));
            assert!(!matches!(p.role, Role::Lieutenant | Role::Midshipman | Role::Captain));
        }
    }
    assert!(grudges > 3 && grudges < crew.len() / 2, "{grudges} grudges");
    // Hot tempers and the undisciplined hold more of them than the steady.
    let sore = |hot: bool| -> f32 {
        let v: Vec<_> = crew.iter().filter(|p| p.ties.mess >= 2 && ((p.traits.temper > 0.5 && p.discipline < 0.5) == hot)).collect();
        v.iter().filter(|p| p.ties.grudge.is_some()).count() as f32 / v.len().max(1) as f32
    };
    assert!(sore(true) > sore(false), "{} against {}", sore(true), sore(false));
}

#[test]
fn what_befalls_a_shipmate_weighs_by_how_close_he_is() {
    let culture = Culture::new(5);
    let mut rng = Rng::new(9);
    let crew = crew::company(&culture, 200, 20, &[6; 20], &mut rng);
    let a = crew.iter().position(|p| p.ties.friend.is_some() && p.ties.mess >= 2).unwrap();
    let friend = crew[a].ties.friend.unwrap();
    let mate = (0..crew.len()).find(|&b| b != a && b != friend && crew[b].ties.mess == crew[a].ties.mess).unwrap();
    let stranger = (0..crew.len()).find(|&b| crew[b].ties.mess >= 2 && crew[b].ties.mess != crew[a].ties.mess).unwrap();
    assert_eq!(crew::weight(&crew, a, a), 0.0);
    assert!(crew::weight(&crew, a, friend) > crew::weight(&crew, a, mate));
    assert!(crew::weight(&crew, a, mate) > crew::weight(&crew, a, stranger));
    assert!(crew::weight(&crew, a, stranger) > 0.0);
    let h = crew.iter().position(|p| p.ties.grudge.is_some()).unwrap();
    assert!(crew::weight(&crew, h, crew[h].ties.grudge.unwrap()) < 0.0, "his hurt is no grief to the man who hates him");
    // They know each other by their numbers on the ship's books, wherever they stand; a man of the same number
    // from another ship is nothing to him.
    let mut deck = vec![crew[friend].clone(), crew[a].clone(), crew[friend].clone()];
    deck[2].books.0 = 1;
    assert_eq!((crew::weight(&deck, 1, 0), crew::weight(&deck, 1, 2)), (1.0, 0.0));
    // A different company is told off the same way again.
    let again = crew::company(&culture, 200, 20, &[6; 20], &mut Rng::new(9));
    assert!(crew.iter().zip(&again).all(|(x, y)| x.ties == y.ties));
}

#[test]
fn a_hand_lost_is_lost_for_good_and_skills_are_reweighed_once() {
    let mut g = Game::new(Scenario::FreeSailing(4), 8);
    let s = &mut g.ships[0];
    let i = (0..s.people.len()).find(|&i| s.people[i].role == Role::Topman && s.people[i].thing.is_some()).unwrap();
    let before = s.people[i].skills;
    let id = s.people[i].thing.unwrap();
    let sp = s.craft.scene.life.find_species("human").unwrap() as usize;
    let plan = s.craft.scene.life.species[sp].plan.clone();
    let cut = |s: &mut broadside::ship::Ship, part: &str| {
        let k = plan.find(part).unwrap();
        let c = s.craft.scene.life.creatures.iter_mut().find(|c| c.thing == id).unwrap();
        c.body.parts[k].severed = true;
    };
    // Whole: nothing is lost, nothing changes.
    s.take_stock();
    assert_eq!(s.people[i].lost, Losses::default());
    assert_eq!(s.people[i].skills, before);
    // A forearm cut off takes the hand with it.
    cut(s, "left forearm");
    s.take_stock();
    assert_eq!(s.people[i].lost, Losses { hands: 1, feet: 0, eyes: 0 });
    let k = |name: &str| crew::skill_index(name);
    let after = s.people[i].skills;
    assert!((after[k("topwork")] - before[k("topwork")] * 0.5).abs() < 1e-4, "half his work aloft: {} of {}", after[k("topwork")], before[k("topwork")]);
    assert!(after[k("melee")] < before[k("melee")] && after[k("leadership")] == before[k("leadership")]);
    assert!(s.notes.iter().any(|n| n.text.contains("has lost a hand")));
    // Counting again changes nothing.
    let notes = s.notes.len();
    s.take_stock();
    assert_eq!(s.people[i].skills, after);
    assert_eq!(s.notes.len(), notes);
    // The other hand, and he is good for no handwork; a foot and an eye cost him more.
    cut(s, "right hand");
    s.take_stock();
    assert_eq!(s.people[i].lost.hands, 2);
    assert!(s.people[i].skills[k("topwork")] <= before[k("topwork")] * 0.08 + 1e-4);
    cut(s, "left foot");
    cut(s, "right eye");
    cut(s, "left eye");
    s.take_stock();
    assert_eq!(s.people[i].lost, Losses { hands: 2, feet: 1, eyes: 2 });
    assert!(s.people[i].skills[k("musketry")] <= before[k("musketry")] * 0.05 + 1e-4, "the blind have no marks");
    assert!(s.people[i].skills.iter().all(|&v| v >= 0.0));
}

#[test]
fn losses_cost_by_trade() {
    let one_hand = Losses { hands: 1, feet: 0, eyes: 0 };
    let one_eye = Losses { hands: 0, feet: 0, eyes: 1 };
    let one_foot = Losses { hands: 0, feet: 1, eyes: 0 };
    assert_eq!(Losses::default().keeps("topwork"), 1.0);
    assert!(one_hand.keeps("topwork") < one_eye.keeps("topwork"), "a hand matters aloft more than an eye");
    assert!(one_eye.keeps("musketry") < one_eye.keeps("helm"), "an eye matters to a marksman more than at the wheel");
    assert!(one_foot.keeps("topwork") < one_foot.keeps("navigation"));
    assert_eq!(one_hand.keeps("leadership"), 1.0, "command is not in the hands");
}

#[test]
fn the_dead_by_shot_lie_where_they_fell() {
    let mut g = Game::new(Scenario::FreeSailing(4), 8);
    let i = (0..g.ships[0].people.len()).find(|&i| g.ships[0].people[i].role != Role::Captain && g.ships[0].people[i].thing.is_some()).unwrap();
    let id = g.ships[0].people[i].thing.unwrap();
    let mut rng = Rng::new(5);
    for _ in 0..12 {
        wound(&mut g.ships[0], id, DamageKind::Point, 400.0, &mut rng);
    }
    // He bleeds out; the moment he is dead is where he lies.
    let mut at = None;
    for _ in 0..(180.0 / SECS) as usize {
        g.tick();
        if g.ships[0].craft.scene.life.get(id).is_some_and(|c| !c.alive) {
            at = g.ships[0].craft.scene.things.get(id).map(|t| t.pos());
            break;
        }
    }
    let at = at.expect("shot kills him");
    run(&mut g, 90.0);
    let s = &g.ships[0];
    assert_eq!(s.craft.scene.things.get(id).expect("he is still aboard").pos(), at, "the dead man lies where he fell");
    assert!(!s.able(&s.people[i]));
    assert!(s.muster().2 >= 1, "and is counted among the dead");
}
