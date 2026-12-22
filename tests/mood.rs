//! What men feel at what happens aboard, each by his character, for as long as it lasts (PSY-03, PSY-04),
//! and the CREW sheet that tells of it. (The tables and the arithmetic are tested in `src/mood.rs`.)

use broadside::crew::{Person, Role};
use broadside::data;
use broadside::demo::{setup, Demo};
use broadside::game::{wound, Game, Scenario, SECS};
use broadside::mess;
use broadside::mood::{Event, Feeling, Mood};
use broadside::screen::{self, Panel, Ui};
use broadside::ship::{Fire, Ship};
use broadside::stores;
use tachyon::lang::Culture;
use tachyon::life::body::DamageKind;
use tachyon::prelude::*;
use tachyon::sea::{Sea, SeaSettings};

/// A brig by herself in a flat calm from an hour of the day, stepped without the sea (so that an hour
/// aboard goes by in a second or two), a second at a time.
struct Alone {
    s: Ship,
    sea: Sea,
}

impl Alone {
    fn new(hour: f64) -> Alone {
        let mut s = Ship::new(0, &data::load("brig_14").unwrap(), &Culture::new(5), 0, 0.0, 0.0, 0.0, 9, 220, true);
        s.craft.scene.clock = Clock::new(1.0, hour);
        mess::come_aboard(&mut s);
        Alone { s, sea: Sea::new(8, 8, SeaSettings { res: 16.0, ..Default::default() }, |_, _| 60.0) }
    }

    fn run(&mut self, secs: u32) {
        for _ in 0..secs {
            self.s.step(1.0, &self.sea, (0.0, -2.0), None);
            self.s.craft.scene.tick();
        }
    }
}

/// The mean of something over some men.
fn mean<'a>(men: impl Iterator<Item = &'a Person>, of: impl Fn(&Person) -> f32) -> f32 {
    let (sum, n) = men.fold((0.0, 0), |(s, n), p| (s + of(p), n + 1));
    assert!(n > 0, "nobody to take the mean of");
    sum / n as f32
}

fn content(p: &Person) -> f32 {
    p.mood.strength(Feeling::Contentment)
}

#[test]
fn a_dinner_and_his_grog_content_a_man_the_cheerful_the_most_and_it_wears_off_by_tea_time() {
    let mut a = Alone::new(11.99);
    a.run(60 * 62);
    let now = a.s.craft.scene.clock.seconds();
    assert!(a.s.people.iter().all(|p| p.ate.is_some()), "they have all dined");
    for p in &a.s.people {
        // As much as such a man makes of a full meal, and of his grog by how much he wanted it after nineteen
        // hours without (`tests/grog.rs`), less what has faded since he had them.
        let ate = p.ate.unwrap();
        let wanted = (p.cravings.drink * 0.12 * ((ate.at + 7.0 * 3600.0) / 3600.0) as f32).min(1.0);
        let cheer = (0.6 + p.traits.optimism) / 1.1;
        let had = 1.0 - (1.0 - 0.22 * ate.share * cheer) * (1.0 - 0.38 * (0.5 + wanted) * cheer);
        let want = had * (-((now - ate.at) as f32) / 1200.0).exp();
        assert!((content(p) - want).abs() < 0.002, "{}: {:.3}, not {want:.3}", p.name(), content(p));
        assert!([Feeling::Fear, Feeling::Anger, Feeling::Grief, Feeling::Pride].iter().all(|&f| p.mood.strength(f) == 0.0), "and nothing else");
    }
    // As each man put down his cup: the same beef and the same rum, and the cheerful made more of it.
    let at_table = |p: &Person| content(p) * (((now - p.ate.unwrap().at) as f32) / 1200.0).exp();
    let (cheerful, gloomy) = (mean(a.s.people.iter().filter(|p| p.traits.optimism > 0.6), at_table), mean(a.s.people.iter().filter(|p| p.traits.optimism < 0.4), at_table));
    assert!(cheerful > 1.25 * gloomy, "cheerful men {cheerful:.2}, gloomy ones {gloomy:.2}");
    // (At four the watch below is called, and is the better for its sleep: `tests/tidings.rs`.)
    a.run(60 * 175);
    assert!(a.s.people.iter().all(|p| content(p) < 0.005), "forgotten by four o'clock");
}

#[test]
fn a_dinner_of_nothing_contents_nobody_and_they_are_angry_at_it() {
    let mut a = Alone::new(11.99);
    for g in stores::VICTUALS {
        let n = a.s.stores.left(g);
        a.s.stores.draw(&mut a.s.craft.scene.things, g, n);
    }
    a.run(60 * 62);
    assert!(a.s.people.iter().all(|p| p.ate.is_some_and(|m| m.share < 0.01) && content(p) < 0.005));
    let anger = |p: &Person| p.mood.strength(Feeling::Anger);
    assert!(a.s.people.iter().all(|p| anger(p) > 0.3), "every man of them");
    let (hot, mild) = (mean(a.s.people.iter().filter(|p| p.traits.temper > 0.6), anger), mean(a.s.people.iter().filter(|p| p.traits.temper < 0.4), anger));
    assert!(hot > mild + 0.05, "hot-tempered men {hot:.2}, mild ones {mild:.2}");
}

#[test]
fn under_the_heaviest_fire_the_brave_are_still_the_less_afraid() {
    let mut a = Alone::new(10.0);
    let (x, y) = (a.s.craft.x, a.s.craft.y);
    // Two minutes of it: a ball striking home every second.
    for _ in 0..120 {
        a.s.hear_bang(x + 60.0, y, 1.5);
        a.run(1);
    }
    let fear = |p: &Person| p.fear();
    let (brave, timid) = (mean(a.s.people.iter().filter(|p| p.bravery > 0.65), fear), mean(a.s.people.iter().filter(|p| p.bravery < 0.35), fear));
    assert!(timid > 0.6 && timid > brave + 0.15, "timid {timid:.2}, brave {brave:.2}");
    assert!(a.s.people.iter().all(|p| p.fear() < 1.0), "nobody is past all fear");
    // The fear the drill, the halliards and the fight go by is this same feeling, and there is no other.
    assert_eq!(a.s.dread(), mean(a.s.people.iter(), |p| p.mood.strength(Feeling::Fear)));
}

#[test]
fn her_own_guns_please_her_people_and_do_not_frighten_them() {
    let mut a = Alone::new(14.0);
    a.s.orders.quarters = true;
    a.run(60 * 4);
    assert!(a.s.people.iter().all(|p| p.mood == Mood::default()), "nothing has happened yet");
    let mut proud = Vec::new();
    for _ in 0..6 {
        a.s.orders.fire = Fire::Broadside(1);
        a.run(100);
        proud.push(mean(a.s.people.iter(), |p| p.mood.strength(Feeling::Pride)));
    }
    let fired: u32 = a.s.guns.iter().map(|g| g.fired).sum();
    assert!(fired >= 4 * a.s.guns.len() as u32 / 2, "she fired {fired} rounds");
    assert!((0.015..0.03).contains(&proud[0]), "one broadside: {:.3}", proud[0]);
    assert!(proud[5] > 2.0 * proud[0], "and they are the prouder for each: {proud:?}");
    assert!(a.s.people.iter().all(|p| p.fear() == 0.0 && p.mood.strength(Feeling::Hope) > 0.0));
}

#[test]
fn the_whole_company_takes_a_thing_in_but_not_the_dead_nor_strangers_aboard() {
    let mut a = Alone::new(10.0);
    let id = |s: &Ship, i: usize| s.people[i].thing.unwrap();
    let (dead, stranger) = (20, 21);
    let man = id(&a.s, dead);
    let mut rng = Rng::new(5);
    for _ in 0..12 {
        wound(&mut a.s, man, DamageKind::Point, 400.0, &mut rng);
    }
    a.run(180);
    assert!(!a.s.alive(&a.s.people[dead]));
    a.s.people[stranger].home = Some(1);
    a.s.appraise(Event::Prize, 1.0);
    let glad: Vec<usize> = (0..a.s.people.len()).filter(|&i| a.s.people[i].mood.strength(Feeling::Pride) > 0.0).collect();
    assert_eq!(glad, (0..a.s.people.len()).filter(|i| ![dead, stranger].contains(i)).collect::<Vec<_>>());
}

#[test]
fn what_a_man_feels_goes_with_him_over_the_side() {
    let mut g = Game::new(Scenario::Action, 5);
    let i = g.ships[0].people.iter().position(|p| p.role == Role::Topman).unwrap();
    g.ships[0].people[i].appraise(Event::MateKilled, 1.0);
    let mood = g.ships[0].people[i].mood;
    let at = broadside::board::landing(&g.ships[1], Pos::new(g.ships[1].layout.cx, g.ships[1].layout.helm.y, g.ships[1].layout.deck_z)).expect("room to land");
    let (a, b) = g.ships.split_at_mut(1);
    let j = broadside::board::cross(&mut a[0], i, &mut b[0], at).unwrap();
    assert!(mood.strength(Feeling::Grief) > 0.0 && g.ships[1].people[j].mood == mood);
}

#[test]
fn in_a_fight_both_ships_people_feel_it() {
    let (mut g, _ui) = setup(Demo::Combat, 1805);
    let mut most = [(0.0f32, 0.0f32); 2];
    for _ in 0..(300.0 / SECS) as usize {
        g.tick();
        for (m, s) in most.iter_mut().zip(&g.ships) {
            *m = (m.0.max(s.dread()), m.1.max(mean(s.people.iter(), |p| p.mood.strength(Feeling::Pride))));
        }
    }
    for (m, s) in most.iter().zip(&g.ships) {
        assert!(m.0 > 0.1 && m.1 > 0.02, "the {}: fear {:.2} and pride {:.2} at the most", s.name, m.0, m.1);
    }
}

fn crew_panel(g: &Game, man: usize, w: u16, h: u16) -> String {
    let mut ui = Ui::new(g);
    ui.panel = Panel::Crew;
    ui.crew.list.selected = man;
    let mut f = Frame::new(w, h);
    screen::draw(&mut f, g, &mut ui);
    tachyon::display::Display::default().apply(&mut f);
    f.to_text()
}

#[test]
fn the_crew_sheet_tells_what_he_feels_and_why_and_how_long_it_has_to_run() {
    let mut g = Game::new(Scenario::FreeSailing(2), 6);
    // (A man whose name is the same on the screen as on the roll.)
    let i = g.ships[0].people.iter().position(|p| p.role == Role::Topman && p.name().is_ascii()).unwrap();
    let sheet = |g: &Game| crew_panel(g, i, 180, 56);
    assert!(sheet(&g).contains("nothing much on his mind") && !sheet(&g).contains("spirits"));
    let p = &mut g.ships[0].people[i];
    (p.bravery, p.discipline, p.traits.optimism) = (0.2, 0.5, 0.5);
    p.appraise(Event::Fed, 1.0);
    for _ in 0..40 {
        p.appraise(Event::Gunfire, 1.0);
    }
    let text = sheet(&g);
    let line = |what: &str| text.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no {what:?} in\n{text}")).to_string();
    // 1 - (1 - 0.05)^40 of fear, a minute and a half and more of it; and a dinner he has for half an hour.
    let fear = line("gunfire");
    assert!(fear.contains("terrified =========-  87%  gunfire") && fear.contains("gone in 2 min"), "{fear}");
    let fed = line("a full belly");
    assert!(fed.contains("at ease   ==--------  22%  a full belly") && fed.contains("gone in 30 min"), "{fed}");
    let who = g.ships[0].people[i].name();
    assert!(line("in low spirits").contains(&who));
    // The strongest first; the roster says it of a man who is fit; and fear is told once.
    assert!(text.find("gunfire") < text.find("a full belly"));
    let row = text.lines().find(|l| l.contains(&who) && l.contains("Topman") && !l.contains("spirits")).unwrap();
    assert!(row.contains("terrified") && !row.contains("fit"), "{row}");
    assert!(!text.contains("Fear "));
    // The look cursor has it in a line.
    let at = g.ships[0].pos_of(&g.ships[0].people[i]).unwrap();
    assert!(screen::look_at(&g, at).iter().any(|l| l.0.contains("terrified (gunfire), at ease (a full belly)")), "{:?}", screen::look_at(&g, at));
    // In a small window there is still room for the strongest of it, and nothing of his name is cut off.
    let small = crew_panel(&g, i, 84, 30);
    assert!(small.contains("terrified =========-  87%  gunfire") && small.contains("spirits"), "{small}");
    // A minute later there is less of it.
    for _ in 0..(60.0 / SECS) as usize {
        g.tick();
    }
    assert!(!sheet(&g).contains("terrified") && sheet(&g).contains("gunfire"));
    // Nothing is said of what a man feels when he is senseless, nor when he is dead.
    let (id, mut rng) = (g.ships[0].people[i].thing.unwrap(), Rng::new(5));
    for _ in 0..12 {
        wound(&mut g.ships[0], id, DamageKind::Point, 400.0, &mut rng);
    }
    let mut told = Vec::new();
    for _ in 0..(300.0 / SECS) as usize {
        g.tick();
        let s = &g.ships[0];
        let how = if !s.alive(&s.people[i]) { "DEAD" } else if !s.able(&s.people[i]) { "unconscious" } else { continue };
        if told.contains(&how) {
            continue;
        }
        told.push(how);
        g.ships[0].people[i].appraise(Event::Fed, 1.0);
        let text = sheet(&g);
        assert!(text.contains(how) && ["a full belly", "gunfire", "on his mind", "spirits"].iter().all(|w| !text.contains(w)), "{text}");
    }
    assert_eq!(told, ["unconscious", "DEAD"]);
}
