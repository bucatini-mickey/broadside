//! What a man feels, how strongly, and for how long (PSY-03, PSY-04; `docs/legacy/18` s4).
//!
//! Something happens to him: an [`Event`], with a weight (1 is the whole of it: a full meal, a whole
//! broadside, a gun let off beside him). [`Mood::appraise`] is the one way an event becomes a feeling.
//! [`EVENTS`] has what an ordinary man feels at it, and his [`Character`] how much of that is his
//! ([`NATURES`]): the brave fear less, the hot-tempered are sooner angry, the resilient grieve less,
//! the cheerful are easily pleased. It is added to what he feels already with diminishing returns
//! ([`Mood::feel`]), so that the twentieth gun does not frighten him twenty times as much as the first,
//! and nothing ever fills him altogether. Then each feeling fades at a rate of its own: fear in a
//! minute or two, anger in some minutes, contentment in half an hour, grief in an hour and more.
//!
//! Fear is one of them, and the only one that tells on his own work: it slows the drill and saps the will
//! to fight (PSY-02). The balance of them all is his spirits ([`Mood::spirits`]), and those of all her
//! people together are the ship's morale (`morale`, PSY-06), which her captain goes by.
//!
//! What feeds them (PSY-05): gunfire near him (`Ship::hear_bang`), his own ship's guns (`Ship::step`) and
//! her shot striking home (`Game::hits`); a wound of his own, what befalls his friend, his messmates and
//! the officer he hates, a soaking and a good sleep (`tidings`); his meals, his grog and short commons
//! (`mess`); a signal of praise (`ai`) and a prize taken (`Game::take_prize`). A flogging waits for there
//! to be any (DIS-01). To feed them something else is a row of [`EVENTS`] and one line to call it:
//! `Person::appraise` for one man, `Ship::appraise` for all her people.
//!
//! A stand-in. Nothing here is naval but the words of [`EVENTS`], and it belongs on the engine's `Mind`
//! (`docs/STATUS.md`, "For Tachyon"). The game touches it in four places: `Person` (`character`,
//! `appraise`, `fear`, `settle`), the CREW sheet ([`Mood::told`], [`Mood::spirits`]), `morale`
//! ([`Mood::spirits`], [`Mood::uppermost`]) and `mess::grumble` (how fast anger fades). With a mood in the
//! engine those are what changes, and the two tables are what stays.

use tachyon::prelude::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feeling {
    Fear,
    Anger,
    Grief,
    Shame,
    Pride,
    Hope,
    Contentment,
}

/// The sides of a man's character that bear on what he feels (0..1; 0.5 is the common run of men).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Character {
    pub bravery: f32,
    pub discipline: f32,
    pub temper: f32,
    pub optimism: f32,
    pub resilience: f32,
}

impl Character {
    pub const ORDINARY: Character = Character { bravery: 0.5, discipline: 0.5, temper: 0.5, optimism: 0.5, resilience: 0.5 };
}

/// What a feeling is like.
pub struct Nature {
    pub feeling: Feeling,
    /// The word for it.
    pub name: &'static str,
    /// Whether it lifts his spirits or lowers them.
    pub good: bool,
    /// Seconds in which it fades to about a third of what it was.
    pub fades: fn(&Character) -> f32,
    /// How much of it he feels where an ordinary man feels 1.
    pub share: fn(&Character) -> f32,
    /// What he is with a little of it, with a good deal, and with more than he can hide.
    pub words: [&'static str; 3],
    pub colour: Rgb,
}

/// How many feelings there are.
pub const KINDS: usize = 7;

/// The feelings, by their number. How long they last and what makes more or less of them is the old
/// game's (`legacy/src/broadside/sim/people`), but for fear, which is PSY-02's: it leaves a steady man
/// sooner than a loose one.
pub static NATURES: [Nature; KINDS] = [
    Nature { feeling: Feeling::Fear, name: "fear", good: false, fades: |c| 1.0 / (0.015 + 0.017 * c.discipline), share: |c| (1.2 - c.bravery) / 0.7, words: ["uneasy", "afraid", "terrified"], colour: Rgb(96, 150, 230) },
    Nature { feeling: Feeling::Anger, name: "anger", good: false, fades: |_| 240.0, share: |c| (0.6 + c.temper) / 1.1, words: ["vexed", "angry", "furious"], colour: Rgb(232, 96, 80) },
    Nature { feeling: Feeling::Grief, name: "grief", good: false, fades: |_| 2400.0, share: |c| (1.3 - c.resilience) / 0.8, words: ["sad", "grieving", "stricken"], colour: Rgb(160, 100, 190) },
    Nature { feeling: Feeling::Shame, name: "shame", good: false, fades: |_| 1200.0, share: |c| (1.3 - c.resilience) / 0.8, words: ["abashed", "ashamed", "mortified"], colour: Rgb(230, 140, 60) },
    Nature { feeling: Feeling::Pride, name: "pride", good: true, fades: |_| 900.0, share: |c| (0.6 + c.optimism) / 1.1, words: ["pleased", "proud", "exultant"], colour: Rgb(232, 196, 96) },
    Nature { feeling: Feeling::Hope, name: "hope", good: true, fades: |_| 1800.0, share: |c| (0.6 + c.optimism) / 1.1, words: ["hopeful", "confident", "elated"], colour: Rgb(140, 200, 120) },
    Nature { feeling: Feeling::Contentment, name: "contentment", good: true, fades: |_| 1200.0, share: |c| (0.6 + c.optimism) / 1.1, words: ["at ease", "content", "happy"], colour: Rgb(255, 240, 190) },
];

impl Feeling {
    pub fn nature(self) -> &'static Nature {
        &NATURES[self as usize]
    }
}

/// What can happen to a man, or before his eyes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A gun, a ball striking home or a ball in the sea near him, by how loud and how near (PSY-02).
    Gunfire,
    /// He is hurt, by how badly.
    Struck,
    /// A shipmate is killed, or hurt (by how badly): by what the man was to him (`crew::weight`).
    MateKilled,
    MateHurt,
    /// An officer he hates is killed, or hurt: by the same.
    HatedKilled,
    HatedHurt,
    /// His own ship's guns: a whole broadside of them is 1.
    Broadside,
    /// Her shot strikes home: a whole broadside of it is 1.
    ShotHome,
    /// His grog, by the rum in it (a quarter of a pint is 1) and by how much he wanted it.
    Grog,
    /// A meal, if he had enough of it.
    Fed,
    /// A meal he had not enough of, or that had no grog to it (`mess::minds`): then, and for as long as it
    /// is not made good.
    ShortCommons,
    /// He is wet through, by rain or by a sea that came aboard.
    Soaked,
    /// He has slept his fill: four hours of it, a watch below, is 1.
    Slept,
    /// A signal of praise from the flagship: "Well done" (SIG-03).
    WellDone,
    /// A flogging he was made to watch.
    Flogging,
    /// A prize taken.
    Prize,
}

/// What a man puts a feeling down to: what happened, and to whom, if it was somebody to him (the man's
/// number on the ship's books, `crew::Person::books`; kept small, for every man has fourteen of these and
/// they are gone through at every tick).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Why {
    pub event: Event,
    pub who: Option<u16>,
}

impl From<Event> for Why {
    fn from(event: Event) -> Why {
        Why { event, who: None }
    }
}

/// What an event stirs in an ordinary man (0..1, of a weight of 1; what it takes off him is less than 0),
/// and what he puts it down to.
pub struct Row {
    pub event: Event,
    pub why: &'static str,
    pub stirs: &'static [(Feeling, f32)],
}

/// The events, by their number. A thing that comes again and again counts for little each time: a crew
/// that fires briskly should end an action in good heart, not in ecstasy after two minutes. The figures
/// are the old game's for a man of ordinary character, but for these. Gunfire is PSY-02's. A shipmate
/// killed or hurt was the same to every man on deck there; here it is all in what he was to them, and a
/// friend's death is to be plain to see. Her shot striking home was reckoned by the ball, and is by the
/// broadside here, or a 74's people would be five times as proud as a brig's who hit as often gun for gun.
/// A soaking was too faint for anybody to notice. And the satisfactions of a hated officer's fall and of a
/// signal of praise are new.
pub static EVENTS: [Row; 16] = [
    Row { event: Event::Gunfire, why: "gunfire", stirs: &[(Feeling::Fear, 0.035)] },
    Row { event: Event::Struck, why: "his wound", stirs: &[(Feeling::Fear, 0.2), (Feeling::Anger, 0.13)] },
    Row { event: Event::MateKilled, why: "a shipmate killed", stirs: &[(Feeling::Grief, 0.45), (Feeling::Fear, 0.11)] },
    Row { event: Event::MateHurt, why: "a shipmate hurt", stirs: &[(Feeling::Grief, 0.12), (Feeling::Fear, 0.045)] },
    Row { event: Event::HatedKilled, why: "an officer he hated killed", stirs: &[(Feeling::Contentment, 0.5)] },
    Row { event: Event::HatedHurt, why: "an officer he hates hurt", stirs: &[(Feeling::Contentment, 0.2)] },
    Row { event: Event::Broadside, why: "our own guns", stirs: &[(Feeling::Pride, 0.022), (Feeling::Hope, 0.013)] },
    Row { event: Event::ShotHome, why: "our shot striking home", stirs: &[(Feeling::Pride, 0.19), (Feeling::Hope, 0.115)] },
    Row { event: Event::Grog, why: "his grog", stirs: &[(Feeling::Contentment, 0.38)] },
    Row { event: Event::Fed, why: "a full belly", stirs: &[(Feeling::Contentment, 0.22)] },
    Row { event: Event::ShortCommons, why: "short commons", stirs: &[(Feeling::Anger, 0.13)] },
    Row { event: Event::Soaked, why: "a soaking", stirs: &[(Feeling::Anger, 0.15)] },
    Row { event: Event::Slept, why: "a good sleep", stirs: &[(Feeling::Contentment, 0.13)] },
    Row { event: Event::WellDone, why: "a signal of praise", stirs: &[(Feeling::Pride, 0.13), (Feeling::Hope, 0.11), (Feeling::Fear, -0.15)] },
    Row { event: Event::Flogging, why: "a flogging", stirs: &[(Feeling::Fear, 0.18), (Feeling::Anger, 0.2), (Feeling::Shame, 0.065)] },
    Row { event: Event::Prize, why: "a prize taken", stirs: &[(Feeling::Pride, 0.44), (Feeling::Hope, 0.38)] },
];

impl Event {
    pub fn row(self) -> &'static Row {
        &EVENTS[self as usize]
    }

    /// The event, and the man it befell (his number on the books).
    pub fn to(self, who: usize) -> Why {
        Why { event: self, who: Some(who as u16) }
    }
}

/// A feeling fainter than this is gone.
const FAINTEST: f32 = 0.002;
/// How strong a feeling is before anybody would notice it in him; before there is a good deal of it;
/// and before it is more than he can hide.
pub const NOTICED: f32 = 0.05;
pub const PLAIN: f32 = 0.25;
pub const STRONG: f32 = 0.6;
/// The balance of what a man feels ([`Mood::spirits`]) that puts him in good spirits; as much the other
/// way, and he is in low ones.
pub const LIFTED: f32 = 0.06;

/// One feeling as he has it: how strong (0..1), and the two things that have most to do with it, the
/// first of them first, each with how much of it is theirs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Felt {
    much: f32,
    why: [(Option<Why>, f32); 2],
}

impl Felt {
    /// Only this part of it is left.
    fn keep(&mut self, part: f32) {
        self.much *= part;
        self.why.iter_mut().for_each(|w| w.1 *= part);
    }
}

/// All that a man feels now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mood {
    felt: [Felt; KINDS],
}

/// A feeling as it is told on his sheet: "afraid", 0.47, "gunfire", 96 seconds. If it was somebody it
/// befell, `who` he is on the books (`screen::reason` puts a name to him).
pub struct Told {
    pub nature: &'static Nature,
    pub much: f32,
    pub word: &'static str,
    pub event: Option<Event>,
    pub who: Option<usize>,
    pub why: &'static str,
    /// Seconds until nobody would notice it any more, if nothing stirs it again.
    pub lasts: f32,
}

impl Mood {
    /// How strongly he feels something, 0..1.
    pub fn strength(&self, what: Feeling) -> f32 {
        self.felt[what as usize].much
    }

    /// Something has happened, and he feels about it as such a man does.
    pub fn appraise(&mut self, why: impl Into<Why>, weight: f32, who: &Character) {
        let why = why.into();
        for &(what, much) in why.event.row().stirs {
            let much = much * weight * (what.nature().share)(who);
            if much < 0.0 {
                self.ease(what, -much);
            } else {
                self.feel(what, much, why);
            }
        }
    }

    /// So much more of a feeling, for a reason. It takes up a part of the room that is left in him, so
    /// the more he feels already the less it adds.
    pub fn feel(&mut self, what: Feeling, more: f32, why: impl Into<Why>) {
        let why = why.into();
        let f = &mut self.felt[what as usize];
        let more = more.clamp(0.0, 1.0) * (1.0 - f.much);
        f.much += more;
        // He puts it down to whatever has most to do with it: the last great thing, or many small ones.
        match f.why.iter().position(|w| w.0 == Some(why)) {
            Some(k) => f.why[k].1 += more,
            None if more > f.why[1].1 => f.why[1] = (Some(why), more),
            None => {}
        }
        if f.why[1].1 > f.why[0].1 {
            f.why.swap(0, 1);
        }
    }

    /// So much of a feeling is taken off him.
    pub fn ease(&mut self, what: Feeling, less: f32) {
        let f = &mut self.felt[what as usize];
        if f.much > 0.0 {
            f.keep((1.0 - less / f.much).max(0.0));
        }
    }

    /// `dt` seconds go by, and what he feels fades.
    pub fn fade(&mut self, dt: f32, who: &Character) {
        for (f, n) in self.felt.iter_mut().zip(&NATURES).filter(|(f, _)| f.much > 0.0) {
            f.keep((-dt / (n.fades)(who)).exp());
            if f.much < FAINTEST {
                *f = Felt::default();
            }
        }
    }

    /// The balance of what he feels, from -1 (wretched) to 1 (in the highest spirits).
    pub fn spirits(&self) -> f32 {
        let sum: f32 = self.felt.iter().zip(&NATURES).map(|(f, n)| if n.good { f.much } else { -f.much }).sum();
        (sum / 3.0).clamp(-1.0, 1.0)
    }

    /// What he feels most strongly, if it is strong enough to show, and what he puts it down to.
    pub fn uppermost(&self) -> Option<(Feeling, Option<Event>)> {
        let (f, n) = self.felt.iter().zip(&NATURES).max_by(|a, b| a.0.much.total_cmp(&b.0.much))?;
        (f.much >= NOTICED).then(|| (n.feeling, f.why[0].0.map(|w| w.event)))
    }

    /// What he feels strongly enough for it to show, the strongest first.
    pub fn told(&self, who: &Character) -> Vec<Told> {
        let shows = self.felt.iter().zip(&NATURES).filter(|(f, _)| f.much >= NOTICED);
        let mut told: Vec<Told> = shows
            .map(|(f, n)| Told {
                nature: n,
                much: f.much,
                word: n.words[(f.much >= PLAIN) as usize + (f.much >= STRONG) as usize],
                event: f.why[0].0.map(|w| w.event),
                who: f.why[0].0.and_then(|w| w.who).map(|n| n as usize),
                why: f.why[0].0.map_or("", |w| w.event.row().why),
                lasts: (n.fades)(who) * (f.much / NOTICED).ln(),
            })
            .collect();
        told.sort_by(|a, b| b.much.total_cmp(&a.much));
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Feeling; KINDS] = [Feeling::Fear, Feeling::Anger, Feeling::Grief, Feeling::Shame, Feeling::Pride, Feeling::Hope, Feeling::Contentment];

    /// A man of ordinary character but for one side of it.
    fn man(change: impl Fn(&mut Character)) -> Character {
        let mut c = Character::ORDINARY;
        change(&mut c);
        c
    }

    fn after(event: Event, weight: f32, who: &Character) -> Mood {
        let mut m = Mood::default();
        m.appraise(event, weight, who);
        m
    }

    #[test]
    fn the_tables_are_in_order_and_hold_for_an_ordinary_man() {
        for (i, n) in NATURES.iter().enumerate() {
            assert_eq!((n.feeling as usize, ALL[i]), (i, n.feeling));
            assert!(((n.share)(&Character::ORDINARY) - 1.0).abs() < 1e-5, "{:?}: an ordinary man feels what the table says", n.feeling);
            assert!(n.words.iter().all(|w| w.len() <= 9), "{:?}: its words fit the roster", n.feeling);
        }
        for (i, r) in EVENTS.iter().enumerate() {
            assert_eq!(r.event as usize, i, "{:?} is out of its place", r.event);
            let m = after(r.event, 1.0, &Character::ORDINARY);
            for f in ALL {
                let much = r.stirs.iter().find(|s| s.0 == f).map_or(0.0, |s| s.1.max(0.0));
                assert!((m.strength(f) - much).abs() < 1e-5, "{:?} stirs {} of {f:?}", r.event, m.strength(f));
            }
        }
    }

    #[test]
    fn each_feeling_fades_at_its_own_rate_and_is_gone_in_the_end() {
        let who = Character::ORDINARY;
        let mut m = Mood::default();
        for f in ALL {
            m.feel(f, 0.5, Event::Struck);
        }
        m.fade(180.0, &who);
        let left = |f: Feeling| m.strength(f) / 0.5;
        assert!(left(Feeling::Fear) < 0.02, "fear is gone in three minutes: {:.3}", left(Feeling::Fear));
        assert!((0.4..0.6).contains(&left(Feeling::Anger)), "anger half gone: {:.2}", left(Feeling::Anger));
        assert!(left(Feeling::Pride) > 0.8 && left(Feeling::Contentment) > 0.85, "pride and contentment hardly touched");
        assert!(left(Feeling::Grief) > 0.92 && left(Feeling::Grief) > left(Feeling::Hope), "and grief lasts the longest");
        // In one step or in many it comes to the same.
        let mut by_ticks = Mood::default();
        by_ticks.feel(Feeling::Anger, 0.5, Event::Struck);
        for _ in 0..360 {
            by_ticks.fade(0.5, &who);
        }
        assert!((by_ticks.strength(Feeling::Anger) - m.strength(Feeling::Anger)).abs() < 1e-3);
        m.fade(86400.0, &who);
        assert_eq!(m, Mood::default(), "a day later he has forgotten all of it");
        // Fear leaves a steady man sooner than a loose one.
        let fear = |discipline: f32| {
            let who = man(|c| c.discipline = discipline);
            let mut m = Mood::default();
            m.feel(Feeling::Fear, 0.8, Event::Gunfire);
            m.fade(20.0, &who);
            m.strength(Feeling::Fear)
        };
        assert!(fear(0.9) < fear(0.1));
    }

    #[test]
    fn twenty_broadsides_do_not_make_a_man_twenty_times_as_proud() {
        let who = Character::ORDINARY;
        let mut m = Mood::default();
        let mut gains = Vec::new();
        for _ in 0..200 {
            let before = m.strength(Feeling::Pride);
            m.appraise(Event::Broadside, 1.0, &who);
            gains.push(m.strength(Feeling::Pride) - before);
        }
        assert!(gains.windows(2).all(|g| g[1] < g[0]), "each adds less than the last");
        let twenty: f32 = gains[..20].iter().sum();
        assert!(twenty > 10.0 * gains[0] && twenty < 17.0 * gains[0], "twenty are worth {:.1}", twenty / gains[0]);
        assert!(m.strength(Feeling::Pride) < 1.0, "and nothing fills him altogether");
        // Nor does the greatest thing that could happen to him take him past the whole.
        m.appraise(Event::Prize, 50.0, &who);
        assert!(m.strength(Feeling::Pride) <= 1.0);
    }

    #[test]
    fn his_character_says_how_much_of_it_is_his() {
        // (what happens, what is felt, the side of him that bears on it, and whether that makes more of it)
        type Side = fn(&mut Character, f32);
        let cases: [(Event, Feeling, Side, bool); 9] = [
            (Event::Gunfire, Feeling::Fear, |c, v| c.bravery = v, false),
            (Event::Struck, Feeling::Fear, |c, v| c.bravery = v, false),
            (Event::Struck, Feeling::Anger, |c, v| c.temper = v, true),
            (Event::ShortCommons, Feeling::Anger, |c, v| c.temper = v, true),
            (Event::MateKilled, Feeling::Grief, |c, v| c.resilience = v, false),
            (Event::Flogging, Feeling::Shame, |c, v| c.resilience = v, false),
            (Event::Prize, Feeling::Hope, |c, v| c.optimism = v, true),
            (Event::Broadside, Feeling::Pride, |c, v| c.optimism = v, true),
            (Event::Fed, Feeling::Contentment, |c, v| c.optimism = v, true),
        ];
        for (event, what, side, more) in cases {
            let much = |v: f32| after(event, 1.0, &man(|c| side(c, v))).strength(what);
            let (low, high) = (much(0.1), much(0.9));
            let (most, least) = if more { (high, low) } else { (low, high) };
            assert!(least > 0.0 && most > 1.8 * least, "{event:?}, {what:?}: {least:.3} to {most:.3}");
        }
        // It bears on nothing else: a brave man is no less angry when he is hit.
        assert_eq!(after(Event::Struck, 1.0, &man(|c| c.bravery = 0.9)).strength(Feeling::Anger), after(Event::Struck, 1.0, &Character::ORDINARY).strength(Feeling::Anger));
        // And half of a thing is half as much felt.
        let fed = |w: f32| after(Event::Fed, w, &Character::ORDINARY).strength(Feeling::Contentment);
        assert!((fed(0.5) - 0.5 * fed(1.0)).abs() < 1e-5);
    }

    #[test]
    fn he_puts_it_down_to_what_has_most_to_do_with_it() {
        let who = Character::ORDINARY;
        let mut m = Mood::default();
        let why = |m: &Mood| m.told(&who).first().map_or("", |t| t.why);
        assert_eq!(why(&m), "", "nothing yet");
        m.appraise(Event::Struck, 1.0, &who);
        m.appraise(Event::Gunfire, 1.0, &who);
        assert_eq!(why(&m), "his wound", "one gun does not put it out of his head");
        for _ in 0..10 {
            m.fade(2.0, &who);
            m.appraise(Event::Gunfire, 1.0, &who);
        }
        assert_eq!(why(&m), "gunfire", "ten more of them do");
        m.appraise(Event::MateHurt, 1.0, &who);
        assert_eq!(why(&m), "gunfire", "and he is still thinking of them");
        // What is taken off him is taken off the whole of it.
        let (before, fear) = (m.strength(Feeling::Fear), |m: &Mood| m.strength(Feeling::Fear));
        m.ease(Feeling::Fear, 0.1);
        assert!((before - 0.1 - fear(&m)).abs() < 1e-5 && why(&m) == "gunfire");
        m.ease(Feeling::Fear, 1.0);
        assert!(fear(&m) == 0.0 && m.told(&who).iter().all(|t| t.nature.feeling != Feeling::Fear));
    }

    #[test]
    fn praise_lifts_him_and_takes_something_off_his_fear() {
        let who = Character::ORDINARY;
        let mut m = Mood::default();
        m.feel(Feeling::Fear, 0.4, Event::Gunfire);
        m.appraise(Event::WellDone, 1.0, &who);
        assert!((m.strength(Feeling::Fear) - 0.25).abs() < 1e-5 && (m.strength(Feeling::Pride) - 0.13).abs() < 1e-5);
        assert_eq!(m.told(&who).iter().find(|t| t.nature.feeling == Feeling::Fear).map(|t| t.why), Some("gunfire"), "what is left of it is still the guns' doing");
        // It does not take off more than there is.
        for _ in 0..3 {
            m.appraise(Event::WellDone, 1.0, &who);
        }
        assert_eq!(m.strength(Feeling::Fear), 0.0);
    }

    #[test]
    fn he_knows_whom_he_grieves_for() {
        let who = Character::ORDINARY;
        let mut m = Mood::default();
        let first = |m: &Mood| m.told(&who).first().map(|t| (t.event.unwrap(), t.who)).unwrap();
        // Of men he hardly knew it is all one to him who they were.
        for _ in 0..4 {
            m.appraise(Event::MateKilled, 0.1, &who);
        }
        assert_eq!(first(&m), (Event::MateKilled, None));
        assert!((m.strength(Feeling::Grief) - (1.0 - 0.955f32.powi(4))).abs() < 1e-5);
        // His messmate hurt, and his friend killed: each is a grief of its own, and the friend's the greater.
        m.appraise(Event::MateHurt.to(7), 0.5, &who);
        m.appraise(Event::MateKilled.to(12), 1.0, &who);
        assert_eq!(first(&m), (Event::MateKilled, Some(12)));
        m.fade(3600.0, &who);
        assert_eq!(first(&m), (Event::MateKilled, Some(12)), "an hour later too");
    }

    #[test]
    fn what_he_feels_is_told_strongest_first_in_words_and_with_how_long_it_has_to_run() {
        let who = Character::ORDINARY;
        let mut m = Mood::default();
        m.feel(Feeling::Contentment, 0.22, Event::Fed);
        m.feel(Feeling::Fear, 0.7, Event::Gunfire);
        m.feel(Feeling::Pride, 0.04, Event::Broadside);
        let told = m.told(&who);
        let words: Vec<_> = told.iter().map(|t| (t.word, t.why)).collect();
        assert_eq!(words, [("terrified", "gunfire"), ("at ease", "a full belly")], "the pride is too faint to show");
        // It lasts as long as it says.
        for t in &told {
            let mut later = m;
            later.fade(t.lasts, &who);
            assert!((later.strength(t.nature.feeling) - NOTICED).abs() < 1e-3);
        }
        assert!((60.0..180.0).contains(&told[0].lasts) && (1500.0..2100.0).contains(&told[1].lasts), "{:.0} s of terror, {:.0} of content", told[0].lasts, told[1].lasts);
        assert_eq!(after(Event::Fed, 1.3, &who).told(&who)[0].word, "content");
    }

    #[test]
    fn his_spirits_are_the_balance_of_it_all() {
        let mut m = Mood::default();
        assert_eq!(m.spirits(), 0.0);
        m.feel(Feeling::Contentment, 0.3, Event::Fed);
        assert!((m.spirits() - 0.1).abs() < 1e-5);
        m.feel(Feeling::Fear, 0.6, Event::Gunfire);
        assert!((m.spirits() + 0.1).abs() < 1e-5, "afraid on a full stomach: {:.2}", m.spirits());
        for f in ALL {
            m.feel(f, 1.0, Event::Struck);
        }
        assert!((-1.0..0.0).contains(&m.spirits()), "there is more to be wretched with than glad");
    }
}
