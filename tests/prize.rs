//! A ship that has struck, with boarders of the ship she struck to on her deck, is taken as a
//! prize (BRD-09): the best seamen of the boarders are put aboard her to sail her, the rest come
//! home, and she follows her captor under a prize master. And an AI captain does not cut free and
//! leave his own boarders on the other ship's deck.

use broadside::ai::{Mission, PRIZE_GAP};
use broadside::board;
use broadside::game::{Game, Scenario, SECS};
use broadside::ship::{prize_crew_size, Fire};

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / SECS as f32) as usize {
        g.tick();
    }
}

fn log_has(g: &Game, text: &str) -> bool {
    g.log.lines.iter().any(|(l, _)| l.contains(text))
}

/// Two brigs rail to rail and fouled, ship 0 (yours) sending boarders over, until some stand on
/// ship 1's deck. Ship 1 has no captain of her own, so nothing she does is an AI's doing.
fn boarded(seed: u64) -> Game {
    let mut g = Game::new(Scenario::Action, seed);
    g.captains[1] = None;
    for s in g.ships.iter_mut() {
        s.orders.sail = 0.0;
        s.orders.course = None;
        s.craft.heading = 0.0;
        s.craft.vx = 0.0;
        s.craft.vy = 0.0;
        s.craft.yaw_rate = 0.0;
    }
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.ships[1].craft.x = x + 11.0;
    g.ships[1].craft.y = y;
    g.ships[1].craft.vx = -0.5;
    for _ in 0..(40.0 / SECS) as usize {
        g.tick();
        if !g.fouls.is_empty() {
            break;
        }
    }
    assert!(!g.fouls.is_empty(), "fouled");
    g.ships[0].orders.boarders_away = true;
    for _ in 0..(150.0 / SECS) as usize {
        g.tick();
        if board::foreigners(&g.ships[1], 0).len() >= 5 {
            return g;
        }
    }
    panic!("no boarders reached her deck: {} foreign", board::foreigners(&g.ships[1], 0).len());
}

#[test]
fn a_ship_that_has_struck_is_taken_by_the_boarders_on_her_deck() {
    let mut g = boarded(21);
    let aboard = board::foreigners(&g.ships[1], 0).len();
    assert!(g.ships[1].prize.is_none() && g.ships[1].faction == 1);
    g.ships[1].struck = true;
    run(&mut g, 1.0);
    let prize = g.ships[1].prize.clone().expect("taken as a prize");
    assert_eq!(prize.captor, 0);
    let want = prize_crew_size(&g.ships[1].class).min(aboard);
    assert_eq!(prize.crew.len(), want, "{aboard} boarders aboard, a crew of {want} put in charge");
    assert!(g.ships[1].faction == g.ships[0].faction, "she flies the captor's colours");
    for &i in &prize.crew {
        let p = &g.ships[1].people[i];
        assert!(p.home.is_none() && p.crossed.is_none() && g.ships[1].able(p), "{} is her crew, not a foreigner", p.name());
    }
    assert!(log_has(&g, "as a prize"), "{:?}", g.log.lines.iter().map(|l| &l.0).collect::<Vec<_>>());
    // It does the captor's people good, at home and aboard the prize (PSY-05), and hers none.
    let proud = |s: &broadside::ship::Ship, i: usize| s.people[i].mood.told(&s.people[i].character()).iter().any(|t| t.why == "a prize taken");
    let own: Vec<usize> = (0..g.ships[0].people.len()).filter(|&i| g.ships[0].alive(&g.ships[0].people[i])).collect();
    assert!(own.len() > 40 && own.iter().all(|&i| proud(&g.ships[0], i)));
    assert!((0..g.ships[1].people.len()).all(|i| proud(&g.ships[1], i) == (g.ships[1].people[i].books.0 == 0)));
    assert!(prize.crew.iter().all(|&i| g.ships[1].people[i].books.0 == 0));
    // The rest of the boarders come back aboard their own ship; the prize crew stay.
    run(&mut g, 90.0);
    assert!(board::foreigners(&g.ships[1], 0).is_empty(), "the other boarders are home");
    assert!(prize.crew.iter().all(|&i| g.ships[1].able(&g.ships[1].people[i])), "the prize crew are still aboard her");
    // She is no longer a stranger's: her master commands her, and she keeps station on her captor, not fighting.
    let cap = g.captains[1].as_ref().expect("a prize master commands her");
    assert!(matches!(cap.mission, Mission::Station(0, gap) if gap == PRIZE_GAP), "{:?}", cap.mission);
    assert_eq!(g.ships[1].orders.fire, Fire::Hold);
    assert!(!g.ships[1].orders.quarters);
}

#[test]
fn a_prize_follows_her_captor_when_cut_free() {
    let mut g = boarded(21);
    g.ships[1].struck = true;
    run(&mut g, 60.0);
    assert!(g.ships[1].prize.is_some());
    // The captor's people cut her free and she, under her prize crew, keeps station on her captor.
    g.ships[0].orders.cut_free = true;
    run(&mut g, 120.0);
    assert!(g.fouls.is_empty(), "the pair has parted");
    assert!(g.ships[1].orders.sail > 0.0, "she is under way under her prize crew");
    let d = (g.ships[1].craft.x - g.ships[0].craft.x).hypot(g.ships[1].craft.y - g.ships[0].craft.y);
    assert!(d < 400.0, "she keeps within hail of her captor: {d:.0} m");
}

#[test]
fn a_struck_ship_with_no_boarders_aboard_is_not_taken_yet() {
    let mut g = Game::new(Scenario::Action, 3);
    g.captains[1] = None;
    g.ships[1].struck = true;
    run(&mut g, 20.0);
    assert!(g.ships[1].prize.is_none() && g.ships[1].faction == 1, "nobody is aboard her to take her");
}

#[test]
fn an_ai_captain_does_not_cut_free_while_one_of_his_men_is_on_her_deck() {
    let mut g = Game::new(Scenario::Action, 5);
    for s in g.ships.iter_mut() {
        s.orders.sail = 0.0;
        s.orders.course = None;
        s.craft.heading = 0.0;
        s.craft.vx = 0.0;
        s.craft.vy = 0.0;
        s.craft.yaw_rate = 0.0;
    }
    let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.ships[1].craft.x = x + 11.0;
    g.ships[1].craft.y = y;
    g.ships[1].craft.vx = -0.5;
    for _ in 0..(40.0 / SECS) as usize {
        g.tick();
        if !g.fouls.is_empty() {
            break;
        }
    }
    assert!(!g.fouls.is_empty(), "fouled");
    // Her deck is calm (she has struck), and one of his topmen stands on it.
    g.ships[0].struck = true;
    let rail = g.fouls[0].rails[0];
    let (a, b) = g.ships.split_at_mut(1);
    let man = b[0].people.iter().position(|p| p.role == broadside::crew::Role::Topman && b[0].able(p)).expect("a topman");
    let at = board::landing(&a[0], rail).expect("room on her deck");
    board::cross(&mut b[0], man, &mut a[0], at).expect("across");
    assert_eq!(board::foreigners(&g.ships[0], 1).len(), 1);
    // He would have had enough in forty-five seconds; he is not leaving his man behind.
    run(&mut g, 120.0);
    assert!(!g.ships[1].orders.cut_free, "he ordered his ship cut free with a man of his on her deck");
    assert!(!g.fouls.is_empty(), "the pair is still fast");
}
