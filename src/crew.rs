//! A ship's company: named men with backgrounds, skills and roles, each a
//! creature aboard with a body, needs and a station.
//!
//! Backgrounds, the crew mix, the fifteen skills and the quarter bill come
//! from the first Broadside (`docs/legacy/11_people.md`). Every man is
//! generated whole; how many are put aboard as creatures is capped for very
//! large ships (the rest are counted, not simulated, until needed).

use crate::bells;
use crate::melee::{Arms, Fray, Weapon};
use crate::mess::{Ate, Errand, Tot};
use crate::mood::{Character, Feeling, Mood, Why};
use crate::tidings::Was;
use tachyon::lang::Culture;
use tachyon::life::species;
use tachyon::prelude::*;

pub const SKILLS: [&str; 15] = [
    "seamanship", "topwork", "helm", "gunnery", "gunlaying", "musketry", "melee", "rigging", "carpentry", "sailmaking", "lookout", "navigation", "leadership", "medicine", "cooking",
];

pub fn skill_index(name: &str) -> usize {
    SKILLS.iter().position(|s| *s == name).unwrap_or(0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Captain,
    Lieutenant,
    Midshipman,
    GunCaptain,
    Gunner,
    Topman,
    Helmsman,
    BosunsMate,
    Carpenter,
    Marine,
    Boy,
    Waister,
    /// The warranted and standing officers (CRW-09): the master, boatswain, surgeon, purser and cook.
    Master,
    Boatswain,
    Surgeon,
    Purser,
    Cook,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Captain => "Captain",
            Role::Lieutenant => "Lieutenant",
            Role::Midshipman => "Midshipman",
            Role::GunCaptain => "Gun Captain",
            Role::Gunner => "Gun crew",
            Role::Topman => "Topman",
            Role::Helmsman => "Quartermaster",
            Role::BosunsMate => "Bosun's Mate",
            Role::Carpenter => "Carpenter's Mate",
            Role::Marine => "Marine",
            Role::Boy => "Ship's Boy",
            Role::Waister => "Waister",
            Role::Master => "Master",
            Role::Boatswain => "Boatswain",
            Role::Surgeon => "Surgeon",
            Role::Purser => "Purser",
            Role::Cook => "Cook",
        }
    }

    /// How he reads on deck: you are the only `@`.
    pub fn glyph(self) -> char {
        match self {
            Role::Captain => '@',
            Role::Lieutenant | Role::Midshipman => '&',
            Role::GunCaptain => 'g',
            Role::Topman => 't',
            Role::Marine => 'x',
            Role::BosunsMate | Role::Carpenter => 'b',
            Role::Boy => ',',
            Role::Master | Role::Purser => '&',
            Role::Boatswain => 'b',
            Role::Surgeon => '+',
            Role::Cook => 'c',
            _ => 'o',
        }
    }

    pub fn colour(self) -> Rgb {
        match self {
            Role::Captain => Rgb(255, 255, 255),
            Role::Lieutenant | Role::Midshipman => Rgb(120, 170, 255),
            Role::GunCaptain => Rgb(255, 196, 110),
            Role::Gunner => Rgb(220, 200, 170),
            Role::Topman => Rgb(160, 220, 160),
            Role::Marine => Rgb(236, 90, 80),
            Role::Helmsman => Rgb(200, 200, 255),
            Role::BosunsMate | Role::Carpenter => Rgb(200, 170, 120),
            Role::Boy => Rgb(220, 220, 180),
            Role::Waister => Rgb(190, 186, 176),
            Role::Master | Role::Purser => Rgb(120, 170, 255),
            Role::Boatswain => Rgb(200, 170, 120),
            Role::Surgeon => Rgb(230, 120, 150),
            Role::Cook => Rgb(230, 190, 120),
        }
    }

    /// He has the deck day and night, whichever watch it is. (The two quartermasters sleep turn about:
    /// `Ship::share_the_wheel`.)
    pub fn always_on_deck(self) -> bool {
        matches!(self, Role::Captain | Role::Lieutenant | Role::Midshipman | Role::Helmsman)
    }
}

struct Background {
    key: &'static str,
    label: &'static str,
    age: (u32, u32),
    skills: &'static [(&'static str, f32)],
    weight: u32,
}

const BACKGROUNDS: [Background; 10] = [
    Background { key: "career_seaman", label: "career man-of-war's man", age: (20, 45), skills: &[("seamanship", 0.6), ("topwork", 0.55), ("gunnery", 0.55), ("gunlaying", 0.4), ("rigging", 0.45), ("helm", 0.35), ("melee", 0.35)], weight: 22 },
    Background { key: "merchant_seaman", label: "merchant seaman", age: (20, 50), skills: &[("seamanship", 0.65), ("topwork", 0.5), ("helm", 0.45), ("rigging", 0.45), ("lookout", 0.4)], weight: 20 },
    Background { key: "pressed_landsman", label: "pressed landsman", age: (18, 40), skills: &[("seamanship", 0.1)], weight: 16 },
    Background { key: "volunteer_landsman", label: "volunteer landsman", age: (17, 30), skills: &[("seamanship", 0.15), ("musketry", 0.1)], weight: 8 },
    Background { key: "fisherman", label: "fisherman", age: (18, 45), skills: &[("seamanship", 0.45), ("helm", 0.3), ("lookout", 0.45), ("rigging", 0.3)], weight: 6 },
    Background { key: "quota_man", label: "quota man", age: (18, 45), skills: &[("seamanship", 0.05)], weight: 5 },
    Background { key: "ships_boy", label: "ship's boy", age: (11, 16), skills: &[("seamanship", 0.1), ("topwork", 0.15)], weight: 5 },
    Background { key: "foreign_seaman", label: "foreign seaman", age: (20, 45), skills: &[("seamanship", 0.55), ("topwork", 0.45), ("rigging", 0.4)], weight: 8 },
    Background { key: "marine", label: "marine", age: (18, 35), skills: &[("musketry", 0.6), ("melee", 0.5), ("seamanship", 0.1)], weight: 7 },
    Background { key: "tradesman", label: "skilled tradesman", age: (22, 50), skills: &[("seamanship", 0.2), ("carpentry", 0.3), ("sailmaking", 0.3)], weight: 3 },
];

const OFFICER: Background = Background { key: "officer", label: "officer", age: (14, 50), skills: &[("seamanship", 0.5), ("navigation", 0.55), ("leadership", 0.5), ("gunnery", 0.3), ("gunlaying", 0.35), ("melee", 0.35)], weight: 0 };

#[derive(Clone, Debug)]
pub struct Person {
    pub given: String,
    pub family: String,
    /// What his family name means ("Iron-Tide").
    pub meaning: String,
    pub background: &'static str,
    pub age: u32,
    pub years_at_sea: u32,
    pub skills: [f32; 15],
    pub bravery: f32,
    pub discipline: f32,
    pub role: Role,
    /// The gun he fights, and his number in its crew (0 = gun captain).
    pub gun: Option<(usize, usize)>,
    pub thing: Option<ThingId>,
    /// Starboard watch (true) or larboard.
    pub starboard_watch: bool,
    /// The rest of the temperament (`bravery` and `discipline` stay above).
    pub traits: Traits,
    /// Why he is here and to whom he holds.
    pub allegiance: Allegiance,
    /// Drink and tobacco.
    pub cravings: Cravings,
    /// Earned from an extreme trait, if any ("Lion", "Sly").
    pub nickname: Option<&'static str>,
    /// Aboard a ship not his own: the ship he belongs to (id), so he can
    /// go home, or be known as foreign.
    pub home: Option<usize>,
    /// Gone across to another ship (her id): his place on his own roll, kept
    /// so he can come back to it.
    pub crossed: Option<usize>,
    /// Told off to a boarding party, not to be put to other work.
    pub boarding: bool,
    /// What he fights with (`melee`).
    pub arms: Arms,
    /// The state of his fighting: timers, nerve, who hurt him (`melee`).
    pub fray: Fray,
    /// The ship on whose books he is (id), and his number on them: his place on her roll, by which his
    /// shipmates' ties know him wherever he goes.
    pub books: (usize, usize),
    /// His mess, particular friend and hated officer (`bind`).
    pub ties: Ties,
    /// What he has lost for good: hands, feet, eyes (`Losses`).
    pub lost: Losses,
    /// What he feels now, and why: fear is one of his feelings (`mood`).
    pub mood: Mood,
    /// How he was when his ship last looked at him (`tidings`): what has changed since is what has happened to him.
    pub was: Was,
    /// The last meal he had, and his last grog (`mess`).
    pub ate: Option<Ate>,
    pub tot: Option<Tot>,
    /// He is off for a drink, at the scuttlebutt or the grog tub (`mess`), or to strike the bell (`bells`).
    pub errand: Option<Errand>,
}

/// Whether it is the starboard watch that has the deck at a time (seconds from the midnight that began day 1),
/// or the larboard: watch and watch about, the starboard first (LIF-01). There are seven watches in the day
/// (`bells::WATCHES`), so that what the one has today the other has tomorrow.
pub fn starboard_has_the_deck(now: f64) -> bool {
    bells::watch_at(now).0.rem_euclid(2) == 0
}

/// The other six traits of legacy `11` (0..1, 0.5 is the common run of men).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Traits {
    pub sociability: f32,
    pub temper: f32,
    pub ambition: f32,
    pub honesty: f32,
    pub optimism: f32,
    pub resilience: f32,
}

/// What brought him aboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The King's service as a calling.
    Service,
    /// Wages and prize money.
    Pay,
    /// Taken by the press or the quota; he would be elsewhere.
    Pressed,
    /// A foreigner serving for his own reasons.
    Stranger,
}

/// Allegiance: the cause, and how firmly he holds to his captain and his ship.
/// The nation is not tracked yet: it needs a generated world (WLD-05).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Allegiance {
    pub cause: Cause,
    pub captain: f32,
    pub ship: f32,
}

/// Cravings: 0 is none, 1 cannot go without. How much he wants a drink at any time is
/// `mess::wants_drink`; nothing meets the want of tobacco yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cravings {
    pub drink: f32,
    pub tobacco: f32,
}

/// Who a man belongs with (`docs/legacy/18` s4 plan: "messmates, a particular
/// friend, a hated officer, so a shipmate killed means that shipmate"). They are
/// numbers on the books of the ship he belongs to (`Person::books`), which are places on her roll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ties {
    /// His mess: the captain dines alone (0), the officers together (1), the
    /// people in messes of eight from 2 up, each within one watch.
    pub mess: u16,
    /// His particular friend, who has him for his friend in turn.
    pub friend: Option<usize>,
    /// An officer he hates.
    pub grudge: Option<usize>,
}

/// Men to a mess (a seaman's mess at the long table between two guns).
pub const MESS_SIZE: usize = 8;

/// Number a company on the books and tell off its messes, friends and grudges. Drawn from a stream of
/// its own so nothing else about the company changes.
pub fn bind(people: &mut [Person]) {
    let mut seed = people.len() as u64 * 7919;
    for p in people.iter().take(4) {
        seed = seed.wrapping_mul(131).wrapping_add(p.family.bytes().fold(3u64, |h, b| h.wrapping_mul(257).wrapping_add(b as u64)));
    }
    let mut rng = Rng::new(seed);
    for (i, p) in people.iter_mut().enumerate() {
        (p.books.1, p.ties) = (i, Ties::default());
    }
    let officer = |p: &Person| matches!(p.role, Role::Captain | Role::Lieutenant | Role::Midshipman);
    let mut next: Vec<(bool, u16, usize)> = vec![(false, 2, 0), (true, 2, 0)];
    let (mut officers, mut messes): (Vec<usize>, Vec<Vec<usize>>) = (Vec::new(), Vec::new());
    for i in 0..people.len() {
        if officer(&people[i]) {
            people[i].ties.mess = if people[i].role == Role::Captain { 0 } else { 1 };
            if people[i].role != Role::Captain {
                officers.push(i);
            }
            continue;
        }
        // Fill this watch's open mess, then begin another. Marines and boys mess
        // with their own kind by being ordered by trade within the watch.
        let w = people[i].starboard_watch as usize;
        if next[w].2 == 0 {
            next[w].2 = MESS_SIZE;
            next[w].1 = 2 + messes.len() as u16;
            messes.push(Vec::new());
        }
        next[w].2 -= 1;
        people[i].ties.mess = next[w].1;
        messes[(next[w].1 - 2) as usize].push(i);
    }
    // A particular friend: the more sociable choose first, among their own
    // mess, and only if the friend is free and willing.
    for mess in &messes {
        let mut order = mess.clone();
        order.sort_by(|&a, &b| people[b].traits.sociability.total_cmp(&people[a].traits.sociability));
        for &a in &order {
            if people[a].ties.friend.is_some() || !rng.chance(0.25 + 0.7 * people[a].traits.sociability) {
                continue;
            }
            let free: Vec<usize> = order.iter().copied().filter(|&b| b != a && people[b].ties.friend.is_none()).collect();
            if free.is_empty() {
                continue;
            }
            // Like with like: near him in age, and an honest man wants an honest friend.
            let pick: Vec<(f32, usize)> = free.iter().map(|&b| (-(people[a].age as f32 - people[b].age as f32).abs() / 20.0 - (people[a].traits.honesty - people[b].traits.honesty).abs() + 0.5 * rng.f32(), b)).collect();
            let best = pick.into_iter().max_by(|x, y| x.0.total_cmp(&y.0)).map(|x| x.1);
            if let Some(b) = best {
                people[a].ties.friend = Some(b);
                people[b].ties.friend = Some(a);
            }
        }
    }
    // A hated officer: hot tempers, the undisciplined and the pressed hate
    // one; nobody hates an officer who is himself an officer.
    if !officers.is_empty() {
        for i in 0..people.len() {
            if officer(&people[i]) {
                continue;
            }
            let p = &people[i];
            let sore = 0.04 + 0.5 * (p.traits.temper - 0.5) + 0.4 * (0.5 - p.discipline) + if p.allegiance.cause == Cause::Pressed { 0.12 } else { 0.0 } + 0.2 * (0.5 - p.allegiance.captain);
            if rng.chance(sore.clamp(0.0, 0.6)) {
                let o = officers[rng.below(officers.len() as u32) as usize];
                people[i].ties.grudge = Some(o);
            }
        }
    }
}

/// How much what befalls `b` weighs on `a`, from his ties: a particular friend
/// 1.0, a messmate 0.5, any other shipmate 0.1, himself 0, and an officer he
/// hates -0.5 (his hurt is a satisfaction, not a grief). A man of another ship
/// is nothing to him. Both are places in `people`, all who are aboard a ship,
/// whosesoever they are.
pub fn weight(people: &[Person], a: usize, b: usize) -> f32 {
    let (Some(x), Some(y)) = (people.get(a), people.get(b)) else { return 0.0 };
    if x.books == y.books || x.books.0 != y.books.0 {
        return 0.0;
    }
    let (t, him) = (x.ties, Some(y.books.1));
    if t.friend == him {
        1.0
    } else if t.grudge == him {
        -0.5
    } else if t.mess == y.ties.mess && t.mess >= 2 {
        0.5
    } else {
        0.1
    }
}

/// What a man has lost for good: whole hands and feet (a severed forearm or
/// shin takes the hand or foot beyond it) and eyes. Read off his body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Losses {
    pub hands: u8,
    pub feet: u8,
    pub eyes: u8,
}

impl Losses {
    pub fn any(&self) -> bool {
        self.hands + self.feet + self.eyes > 0
    }

    /// The share of a skill that is left to a man who has lost these (1.0 is
    /// whole). One hand costs the topman half his work, both nearly all;
    /// an eye costs a marksman or a lookout a good deal and the blind have
    /// no marks; legs matter aloft and in a fight.
    pub fn keeps(&self, skill: &str) -> f32 {
        // What one hand, one foot, one eye costs, by skill (a share, 0..1).
        let (h, f, e) = match skill {
            "topwork" => (0.5, 0.45, 0.1),
            "rigging" | "sailmaking" | "carpentry" => (0.55, 0.15, 0.15),
            "melee" => (0.55, 0.3, 0.3),
            "gunnery" => (0.4, 0.2, 0.1),
            "gunlaying" => (0.2, 0.05, 0.4),
            "musketry" => (0.5, 0.0, 0.5),
            "helm" => (0.3, 0.1, 0.1),
            "seamanship" => (0.2, 0.2, 0.05),
            "lookout" => (0.0, 0.0, 0.4),
            "navigation" => (0.1, 0.0, 0.2),
            "cooking" => (0.4, 0.1, 0.1),
            "medicine" => (0.6, 0.0, 0.3),
            _ => (0.0, 0.0, 0.0),
        };
        let mut keep = (1.0f32 - h).powi(self.hands.min(2) as i32) * (1.0f32 - f).powi(self.feet.min(2) as i32) * (1.0f32 - e).powi(self.eyes.min(2) as i32);
        // No eyes, no marks; no hands, no handwork.
        if self.eyes >= 2 && e >= 0.2 {
            keep = keep.min(0.05);
        }
        if self.hands >= 2 && h >= 0.4 {
            keep = keep.min(0.08);
        }
        keep.max(0.02)
    }
}

impl Person {
    /// He has lost more than he had: his skills are re-weighed for good, once.
    /// A loss never grows back; what is not worse than before changes nothing.
    pub fn lose(&mut self, now: Losses) {
        let was = self.lost;
        let now = Losses { hands: now.hands.max(was.hands), feet: now.feet.max(was.feet), eyes: now.eyes.max(was.eyes) };
        if now == was {
            return;
        }
        for (i, s) in SKILLS.iter().enumerate() {
            self.skills[i] = (self.skills[i] * now.keeps(s) / was.keeps(s)).max(0.0);
        }
        self.lost = now;
    }
}

/// What a body has lost, by its plan: a hand counts as lost if it or anything
/// above it on the arm is cut off (likewise a foot, and each eye).
pub fn losses_of(body: &tachyon::life::body::Body, plan: &tachyon::life::body::BodyPlan) -> Losses {
    let gone = |mut i: usize| -> bool {
        loop {
            if body.parts[i].severed {
                return true;
            }
            match plan.parts[i].parent {
                Some(p) => i = p,
                None => return false,
            }
        }
    };
    let mut l = Losses::default();
    for (i, part) in plan.parts.iter().enumerate() {
        if part.inside {
            continue;
        }
        let n = part.name.as_str();
        if gone(i) {
            if n.ends_with(" hand") {
                l.hands += 1;
            } else if n.ends_with(" foot") {
                l.feet += 1;
            } else if n.ends_with(" eye") {
                l.eyes += 1;
            }
        }
    }
    l
}

/// A nickname from the most extreme trait, when it is extreme enough.
pub fn nickname(p: &Person) -> Option<&'static str> {
    let t = &p.traits;
    let marks: [(f32, &'static str, &'static str); 7] = [
        (p.bravery, "Lion", "Mouse"),
        (t.temper, "Hotspur", "Lamb"),
        (t.sociability, "Hearty", "Hermit"),
        (t.honesty, "Honest", "Sly"),
        (t.optimism, "Lucky", "Gloomy"),
        (t.ambition, "Striver", "Idler"),
        (p.discipline, "Steady", "Rascal"),
    ];
    marks
        .iter()
        .map(|&(v, hi, lo)| if v >= 0.5 { (v - 0.5, hi) } else { (0.5 - v, lo) })
        .filter(|(d, _)| *d >= 0.32)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, n)| n)
}

impl Person {
    pub fn name(&self) -> String {
        format!("{} {}", self.given, self.family)
    }

    pub fn skill(&self, s: &str) -> f32 {
        self.skills[skill_index(s)]
    }

    /// His character, as it bears on what he feels.
    pub fn character(&self) -> Character {
        Character { bravery: self.bravery, discipline: self.discipline, temper: self.traits.temper, optimism: self.traits.optimism, resilience: self.traits.resilience }
    }

    /// Something has happened to him or before his eyes, and he feels about it as such a man does
    /// (PSY-04). `weight` is how much of it there was: 1 is the whole of what `mood::EVENTS` says. (An
    /// `Event`, or if it befell somebody he knows, `Event::to` with the man's number.)
    pub fn appraise(&mut self, why: impl Into<Why>, weight: f32) {
        let who = self.character();
        self.mood.appraise(why, weight, &who);
    }

    /// `dt` seconds go by, and what he feels fades.
    pub fn settle(&mut self, dt: f32) {
        let who = self.character();
        self.mood.fade(dt, &who);
    }

    /// How afraid he is, 0..1.
    pub fn fear(&self) -> f32 {
        self.mood.strength(Feeling::Fear)
    }

    /// "a career man-of-war's man of 31, 14 years at sea"
    pub fn story(&self) -> String {
        match self.nickname {
            Some(n) => format!("\"{n}\", {}, {} years old, {} years at sea", self.background, self.age, self.years_at_sea),
            None => format!("{}, {} years old, {} years at sea", self.background, self.age, self.years_at_sea),
        }
    }
}

fn gauss(rng: &mut Rng) -> f32 {
    (rng.f32() + rng.f32() + rng.f32() - 1.5) / 0.5
}

/// What a man carries into a fight, by his trade: officers a cutlass and a
/// pistol, marines the bayonet, boys nothing but their fists, and the rest
/// cutlass (two in three) or boarding pike, a few with a pistol in the belt.
fn arms_for(background: &str, own: &mut Rng) -> Arms {
    let (pick, pistol) = (own.f32(), own.f32());
    match background {
        "officer" => Arms { weapon: Weapon::Cutlass, pistol: pistol < 0.9 },
        "marine" => Arms { weapon: Weapon::Bayonet, pistol: pistol < 0.15 },
        "ships_boy" => Arms { weapon: Weapon::Cuff, pistol: false },
        _ => Arms { weapon: if pick < 0.65 { Weapon::Cutlass } else { Weapon::Pike }, pistol: pistol < 0.12 },
    }
}

fn person(culture: &Culture, bg: &Background, rng: &mut Rng) -> Person {
    let (given, family) = culture.person(rng);
    let meaning = culture.meaning(&family).unwrap_or("").to_string();
    let age = rng.range(bg.age.0 as i32, bg.age.1 as i32 + 1) as u32;
    let years = (age.saturating_sub(if bg.key == "ships_boy" { 10 } else { 16 })).max(1);
    let exp = (years as f32 / 5.0).sqrt().min(1.6);
    let mut skills = [0.0f32; 15];
    for (k, base) in bg.skills {
        let i = skill_index(k);
        skills[i] = (base * exp * (1.0 + 0.25 * gauss(rng))).clamp(0.02, 0.98);
    }
    for s in skills.iter_mut() {
        if *s == 0.0 {
            *s = (0.05 * rng.f32()).max(0.01);
        }
    }
    // The new attributes come from their own stream, so the rest of a
    // company (and every scenario's dice) is unchanged by them.
    let seed = given.bytes().fold(17u64, |h, b| h.wrapping_mul(131).wrapping_add(b as u64)) ^ family.bytes().fold(5u64, |h, b| h.wrapping_mul(257).wrapping_add(b as u64)) ^ ((age as u64) << 32);
    let mut own = Rng::new(seed);
    let t = |r: &mut Rng| (0.5 + 0.18 * gauss(r)).clamp(0.02, 0.98);
    let traits = Traits { sociability: t(&mut own), temper: t(&mut own), ambition: t(&mut own), honesty: t(&mut own), optimism: t(&mut own), resilience: t(&mut own) };
    let cause = match bg.key {
        "pressed_landsman" | "quota_man" => Cause::Pressed,
        "foreign_seaman" => Cause::Stranger,
        "career_seaman" | "officer" | "marine" => Cause::Service,
        _ => Cause::Pay,
    };
    let hold = if cause == Cause::Pressed { 0.15 } else { 0.4 };
    let allegiance = Allegiance { cause, captain: (hold + 0.3 * own.f32()).clamp(0.0, 1.0), ship: (hold + 0.3 * own.f32() + if cause == Cause::Service { 0.2 } else { 0.0 }).clamp(0.0, 1.0) };
    let sea = (years as f32 / 20.0).min(1.0);
    let cravings = Cravings {
        drink: (0.15 + 0.4 * sea * own.f32() + 0.3 * (1.0 - traits.resilience) * own.f32()).clamp(0.0, 1.0),
        tobacco: if bg.key == "ships_boy" { 0.0 } else { (0.6 * own.f32() * (0.4 + sea)).clamp(0.0, 1.0) },
    };
    // Arms come last from his own stream, so nothing drawn before is changed.
    let arms = arms_for(bg.key, &mut own);
    let mut me = Person {
        given,
        family,
        meaning,
        background: bg.label,
        age,
        years_at_sea: years,
        skills,
        bravery: (0.5 + 0.18 * gauss(rng)).clamp(0.05, 0.95),
        discipline: (0.5 + 0.18 * gauss(rng)).clamp(0.05, 0.95),
        role: Role::Waister,
        gun: None,
        thing: None,
        starboard_watch: rng.chance(0.5),
        traits,
        allegiance,
        cravings,
        nickname: None,
        home: None,
        crossed: None,
        boarding: false,
        arms,
        fray: Fray::default(),
        books: (0, 0),
        ties: Ties::default(),
        lost: Losses::default(),
        mood: Mood::default(),
        was: Was::default(),
        ate: None,
        tot: None,
        errand: None,
    };
    me.nickname = nickname(&me);
    me
}

/// Generate a ship's company of `n` men: a captain, officers, and the
/// people, fitted to roles by skill as a quarter bill would.
pub fn company(culture: &Culture, n: usize, guns: usize, crew_per_gun: &[usize], rng: &mut Rng) -> Vec<Person> {
    let mut people = Vec::with_capacity(n);
    let mut cap = person(culture, &OFFICER, rng);
    cap.age = cap.age.max(28);
    cap.role = Role::Captain;
    people.push(cap);
    let officers = (n / 30).clamp(1, 6);
    for i in 0..officers {
        let mut o = person(culture, &OFFICER, rng);
        o.role = if i % 2 == 0 { Role::Lieutenant } else { Role::Midshipman };
        people.push(o);
    }
    let total: u32 = BACKGROUNDS.iter().map(|b| b.weight).sum();
    while people.len() < n {
        let mut r = rng.below(total);
        let bg = BACKGROUNDS.iter().find(|b| {
            if r < b.weight {
                true
            } else {
                r -= b.weight;
                false
            }
        });
        people.push(person(culture, bg.unwrap_or(&BACKGROUNDS[0]), rng));
    }
    // The quarter bill. Marines and boys are what they are.
    for p in people.iter_mut() {
        match p.background {
            "marine" => p.role = Role::Marine,
            "ship's boy" => p.role = Role::Boy,
            _ => {}
        }
    }
    let free = |people: &Vec<Person>| -> Vec<usize> { (0..people.len()).filter(|&i| people[i].role == Role::Waister).collect() };
    let best = |people: &Vec<Person>, skill: &str, k: usize| -> Vec<usize> {
        let mut v = free(people);
        v.sort_by(|&a, &b| people[b].skill(skill).total_cmp(&people[a].skill(skill)));
        v.truncate(k);
        v
    };
    // The warrant officers are appointed first, from the waisters, so that the guns and tops take the rest.
    appoint(&mut people);
    for i in best(&people, "helm", 2) {
        people[i].role = Role::Helmsman;
    }
    // Every gun gets a captain, the best layers first, and its crew.
    for (g, i) in best(&people, "gunlaying", guns).into_iter().enumerate() {
        people[i].role = Role::GunCaptain;
        people[i].gun = Some((g, 0));
    }
    for g in 0..guns {
        let need = crew_per_gun.get(g).copied().unwrap_or(4).saturating_sub(1);
        for (k, i) in best(&people, "gunnery", need).into_iter().enumerate() {
            people[i].role = Role::Gunner;
            people[i].gun = Some((g, k + 1));
        }
    }
    let topmen = (n as f32 * 0.18).round() as usize;
    for i in best(&people, "topwork", topmen) {
        people[i].role = Role::Topman;
    }
    for i in best(&people, "rigging", (n / 40).max(1)) {
        people[i].role = Role::BosunsMate;
    }
    for i in best(&people, "carpentry", (n / 60).max(1)) {
        people[i].role = Role::Carpenter;
    }
    bind(&mut people);
    people
}

/// The warranted and standing officers a ship of `n` men carries (CRW-09): a
/// surgeon and a cook from fifty hands, a master and a boatswain from a
/// hundred, a purser from two hundred and fifty. Each is the likeliest of the
/// waisters left (so the guns and tops are manned first) and, being warranted,
/// is trained for his trade: his skill is raised to a professional's, a little
/// more for the years he has been at sea. No dice are thrown here.
pub fn appoint(people: &mut [Person]) {
    let n = people.len();
    let mut posts: Vec<(Role, usize, &dyn Fn(&Person) -> f32, &[(&str, f32)])> = Vec::new();
    let navigator = |p: &Person| p.skill("seamanship") + 2.0 * p.skill("navigation");
    let rigger = |p: &Person| p.skill("seamanship") + p.skill("rigging") + p.skill("topwork");
    let learned = |p: &Person| -((p.age as f32) - 35.0).abs();
    let honest = |p: &Person| p.traits.honesty + 0.3 * p.discipline;
    let oldest = |p: &Person| p.age as f32 - 20.0 * p.skill("melee");
    posts.push((Role::Surgeon, 50, &learned, &[("medicine", 0.55), ("leadership", 0.3)]));
    posts.push((Role::Cook, 50, &oldest, &[("cooking", 0.5)]));
    posts.push((Role::Master, 100, &navigator, &[("navigation", 0.62), ("seamanship", 0.55), ("leadership", 0.35)]));
    posts.push((Role::Boatswain, 100, &rigger, &[("seamanship", 0.65), ("rigging", 0.65), ("topwork", 0.5), ("leadership", 0.35)]));
    posts.push((Role::Purser, 250, &honest, &[("leadership", 0.3)]));
    for (role, from, score, skills) in posts {
        if n < from {
            continue;
        }
        let pick = (0..n).filter(|&i| people[i].role == Role::Waister).max_by(|&a, &b| score(&people[a]).total_cmp(&score(&people[b])));
        let Some(i) = pick else { continue };
        let p = &mut people[i];
        p.role = role;
        let sea = ((p.years_at_sea as f32 / 5.0).sqrt().min(1.6) / 1.6).clamp(0.0, 1.0);
        for (k, level) in skills {
            let at = skill_index(k);
            p.skills[at] = p.skills[at].max((level * (0.8 + 0.2 * sea)).min(0.98));
        }
    }
}

/// Register the trade kinds in a ship's things (one per role, so each reads
/// by its own glyph), and return a lookup.
pub fn kinds(things: &mut Things) -> Vec<(Role, KindId)> {
    let roles = [
        Role::Captain, Role::Lieutenant, Role::Midshipman, Role::GunCaptain, Role::Gunner, Role::Topman, Role::Helmsman, Role::BosunsMate, Role::Carpenter, Role::Marine, Role::Boy, Role::Waister, Role::Master, Role::Boatswain, Role::Surgeon, Role::Purser, Role::Cook,
    ];
    roles.iter().map(|&r| (r, things.add_kind(ThingKind::new(r.name(), r.glyph(), r.colour(), Layer::Creature)))).collect()
}

/// "Boarders away": the quarter bill tells off the party. Marines first
/// (they fight best and shoot from the rails), then the best fighters of the
/// rest by melee skill, nerve and discipline; never the captain, the
/// quartermaster, the gun captains, officers or boys. `fit` says whether a
/// man (by place in `people`) is able to go. Best first.
pub fn boarding_party(people: &[Person], fit: &dyn Fn(usize) -> bool, n: usize) -> Vec<usize> {
    let mut cand: Vec<(f32, usize)> = Vec::new();
    for (i, p) in people.iter().enumerate() {
        if p.home.is_some() || p.crossed.is_some() || p.boarding || !fit(i) {
            continue;
        }
        let bonus = match p.role {
            Role::Marine => 1.0,
            Role::Gunner | Role::Topman | Role::Waister | Role::BosunsMate | Role::Boatswain | Role::Carpenter => 0.0,
            _ => continue,
        };
        let score = bonus + 0.6 * p.skill("melee") + 0.2 * p.bravery + 0.1 * p.discipline + 0.1 * p.skill("musketry");
        cand.push((score, i));
    }
    cand.sort_by(|a, b| b.0.total_cmp(&a.0));
    cand.into_iter().take(n).map(|c| c.1).collect()
}

/// Put a man aboard as a creature at `at`, under `control`.
pub fn embark(scene: &mut Scene, kinds: &[(Role, KindId)], p: &mut Person, at: Pos, control: Control, faction: u16) -> ThingId {
    let kind = kinds.iter().find(|(r, _)| *r == p.role).map(|(_, k)| *k).unwrap_or(kinds[0].1);
    let id = scene.things.spawn(kind, at);
    if let Some(t) = scene.things.get_mut(id) {
        t.name = Some(p.name());
    }
    let sp = match scene.life.find_species("human") {
        Some(s) => s,
        None => scene.life.add_species(species::human()),
    };
    let c = scene.life.add(id, sp, control, faction);
    // The ship sees to his meals and his water (`mess`): he does not go looking about her for them by
    // himself (he would find none, and search the whole of her each time).
    (c.mind.no_food_until, c.mind.no_water_until) = (u64::MAX, u64::MAX);
    p.thing = Some(id);
    id
}

/// Gunfire frightens men within this many metres (`docs/legacy/11`, fear).
pub const FEAR_RANGE: f32 = 400.0;

/// How much of a report of `loud` (1 = a gun, a ball striking home 1.5, a ball in the sea 0.5) reaches
/// men `dist` metres off, which is what it weighs with them as `mood::Event::Gunfire`: nothing beyond
/// [`FEAR_RANGE`], and more the nearer it is (PSY-02).
pub fn reaches(dist: f32, loud: f32) -> f32 {
    loud * (1.0 - dist / FEAR_RANGE).max(0.0)
}

/// How much fear slows and spoils a man's work, 0..1 (the steady shrug it off).
pub fn flinch(p: &Person) -> f32 {
    (p.fear() * (1.0 - 0.6 * p.discipline)).clamp(0.0, 1.0)
}

/// Practice teaches (`docs/legacy/02` s3): a man's skill creeps up the more he
/// does the work, fast while he is raw, slowly as he nears mastery, and more
/// slowly in older men. `effort` is the work done, in rough "turns of the
/// job" (one round fired, one minute at the helm of a quiet watch...).
pub fn practise(p: &mut Person, skill: &str, effort: f32) {
    let i = skill_index(skill);
    let youth = (1.3 - p.age as f32 / 60.0).clamp(0.4, 1.2);
    let gain = 0.0008 * effort.max(0.0) * youth * (1.0 - p.skills[i]);
    p.skills[i] = (p.skills[i] + gain).min(0.98);
}

/// Resting pulse is about 65. Work (fatigue 0..1), pain and blood lost quicken
/// it; very little blood left and the heart flags. Beats per minute.
pub fn pulse_bpm(fatigue: f32, pain: f32, blood: f32, pumping: f32) -> u32 {
    let lost = (1.0 - blood).clamp(0.0, 1.0);
    let mut rate = 65.0 + 45.0 * fatigue.clamp(0.0, 1.0) + 6.0 * pain.clamp(0.0, 10.0) + 150.0 * lost;
    if blood < 0.4 {
        // The heart can no longer keep up.
        rate *= (blood / 0.4).clamp(0.3, 1.0);
    }
    (rate * pumping.clamp(0.2, 1.0).sqrt()).clamp(20.0, 200.0).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn practice_teaches_with_diminishing_returns() {
        let culture = Culture::new(5);
        let mut rng = Rng::new(3);
        let mut raw = person(&culture, &BACKGROUNDS[2], &mut rng);
        let mut old_hand = raw.clone();
        raw.skills[skill_index("gunnery")] = 0.1;
        old_hand.skills[skill_index("gunnery")] = 0.9;
        let (r0, o0) = (raw.skill("gunnery"), old_hand.skill("gunnery"));
        for _ in 0..200 {
            practise(&mut raw, "gunnery", 1.0);
            practise(&mut old_hand, "gunnery", 1.0);
        }
        assert!(raw.skill("gunnery") - r0 > 5.0 * (old_hand.skill("gunnery") - o0), "the raw man learns faster");
        assert!(old_hand.skill("gunnery") <= 0.98);
        let mut p = raw.clone();
        p.age = 20;
        let mut q = raw.clone();
        q.age = 55;
        practise(&mut p, "helm", 50.0);
        practise(&mut q, "helm", 50.0);
        assert!(p.skill("helm") > q.skill("helm"), "young men learn quicker");
    }

    #[test]
    fn temperament_allegiance_cravings_and_nicknames_are_generated() {
        let culture = Culture::new(5);
        let mut rng = Rng::new(9);
        let crew = company(&culture, 200, 20, &[6; 20], &mut rng);
        for p in &crew {
            let t = p.traits;
            for v in [t.sociability, t.temper, t.ambition, t.honesty, t.optimism, t.resilience, p.cravings.drink, p.cravings.tobacco, p.allegiance.captain, p.allegiance.ship] {
                assert!((0.0..=1.0).contains(&v));
            }
            assert_eq!(p.nickname, nickname(p));
        }
        let pressed: Vec<_> = crew.iter().filter(|p| p.allegiance.cause == Cause::Pressed).collect();
        let service: Vec<_> = crew.iter().filter(|p| p.allegiance.cause == Cause::Service).collect();
        assert!(!pressed.is_empty() && !service.is_empty());
        let mean = |v: &[&Person]| v.iter().map(|p| p.allegiance.ship).sum::<f32>() / v.len() as f32;
        assert!(mean(&service) > mean(&pressed), "pressed men hold less to the ship");
        let named = crew.iter().filter(|p| p.nickname.is_some()).count();
        assert!(named > 0 && named < crew.len() / 2, "some men earn a name, most do not ({named})");
        let mut m = crew[5].clone();
        m.bravery = 0.95;
        m.discipline = 0.5;
        m.traits = Traits { sociability: 0.5, temper: 0.5, ambition: 0.5, honesty: 0.5, optimism: 0.5, resilience: 0.5 };
        assert_eq!(nickname(&m), Some("Lion"));
        m.bravery = 0.5;
        assert_eq!(nickname(&m), None);
    }

    #[test]
    fn the_pulse_quickens_with_work_and_pain_and_fails_with_blood() {
        let rest = pulse_bpm(0.0, 0.0, 1.0, 1.0);
        assert!((60..=70).contains(&rest));
        assert!(pulse_bpm(0.8, 0.0, 1.0, 1.0) > rest + 25);
        assert!(pulse_bpm(0.0, 4.0, 1.0, 1.0) > rest + 15);
        assert!(pulse_bpm(0.0, 0.0, 0.75, 1.0) > pulse_bpm(0.0, 0.0, 0.9, 1.0));
        assert!(pulse_bpm(0.0, 0.0, 0.2, 1.0) < pulse_bpm(0.0, 0.0, 0.6, 1.0), "nearly bled out: it flags");
    }
}
