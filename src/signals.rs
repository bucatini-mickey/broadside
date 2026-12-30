//! The code book of numbered signals (`docs/legacy/17` s3, `19` s3), and the
//! locker that makes them.
//!
//! The twelve flags and what each asks of the captain who reads it, how long
//! a hand takes to bend on and hoist them, and how long an order holds a
//! captain. A signal is asked for ([`Request`]), bent on and hoisted by a
//! hand ([`Hoisting`], SIG-02), flies at the masthead ([`Flying`]) for whom
//! it is addressed to (SIG-04), and is made out by each ship that can see
//! the flags after a delay set by the range and her best lookout
//! ([`Reading`], [`read_seconds`], SIG-05). What the captain does about it
//! is `ai::Captain::hear` (SIG-03). Reading through fog and smoke goes
//! through the sight model (`glass::look_flag`); a dull reader may take one
//! hoist for its look-alike ([`misread`], SIG-07); refusal is
//! not wired yet.

use crate::about::Way;

/// What a signal asks of the ship that reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// More aggression (x100), and engage the nearest enemy known.
    Engage(i32),
    FormLine,
    AllSail,
    Nothing,
    TackInSuccession,
    WearTogether,
    ComeWithinHail,
    ReportDamage,
    Discontinue,
    Anchor,
    PrepareToBoard,
    WellDone,
}

impl Effect {
    /// The nerve a captain who has read it gains while it holds him (x1, 0..1).
    pub fn dash(self) -> f32 {
        match self {
            Effect::Engage(n) => n as f32 / 100.0,
            Effect::PrepareToBoard => 0.3,
            _ => 0.0,
        }
    }

    /// Which way it puts a ship about, if it does.
    pub fn goes_about(self) -> Option<Way> {
        match self {
            Effect::TackInSuccession => Some(Way::Tack),
            Effect::WearTogether => Some(Way::Wear),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Signal {
    pub number: u8,
    pub text: &'static str,
    pub effect: Effect,
}

pub const BOOK: [Signal; 12] = [
    Signal { number: 1, text: "Engage the enemy more closely", effect: Effect::Engage(25) },
    Signal { number: 2, text: "Form line of battle", effect: Effect::FormLine },
    Signal { number: 3, text: "Make all sail", effect: Effect::AllSail },
    Signal { number: 4, text: "Enemy in sight", effect: Effect::Nothing },
    Signal { number: 5, text: "Tack in succession", effect: Effect::TackInSuccession },
    Signal { number: 6, text: "Wear together", effect: Effect::WearTogether },
    Signal { number: 7, text: "Come within hail", effect: Effect::ComeWithinHail },
    Signal { number: 8, text: "Report your damage", effect: Effect::ReportDamage },
    Signal { number: 9, text: "Discontinue the action", effect: Effect::Discontinue },
    Signal { number: 10, text: "Anchor", effect: Effect::Anchor },
    Signal { number: 11, text: "Prepare to board", effect: Effect::PrepareToBoard },
    Signal { number: 12, text: "Well done", effect: Effect::WellDone },
];

/// Who a signal is made to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Addressee {
    Ship(usize),
    Squadron,
}

impl Addressee {
    pub fn includes(self, ship: usize) -> bool {
        match self {
            Addressee::Ship(s) => s == ship,
            Addressee::Squadron => true,
        }
    }
}

/// The signal flown as number `n` (1..=12).
pub fn by_number(n: u8) -> Option<&'static Signal> {
    BOOK.iter().find(|s| s.number == n)
}

/// Seconds for a hand to bend on and hoist: 8 for the best, 20 for a landsman.
pub fn hoist_seconds(skill: f32) -> f32 {
    20.0 - 12.0 * skill.clamp(0.0, 1.0)
}

/// Seconds an order holds a captain before he returns to his own judgement:
/// one minute for the undisciplined, six for the strict.
pub fn hold_seconds(discipline: f32) -> f32 {
    60.0 + 300.0 * discipline.clamp(0.0, 1.0)
}

/// A signal asked for: which, to whom, and whether it only answers one that
/// was made to her (an answer is read but never obeyed, so two captains
/// cannot signal each other for ever).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub number: u8,
    pub to: Addressee,
    pub reply: bool,
}

/// A hand bending on the flags and running them up (SIG-02): who he is (a
/// place in the ship's roll) and the seconds that are left of it.
#[derive(Clone, Copy, Debug)]
pub struct Hoisting {
    pub request: Request,
    pub hand: usize,
    pub left: f32,
}

/// A signal at the masthead. `id` tells one hoist of hers from the next;
/// `read_by` is every ship that has made it out (the enemy too), `answered`
/// the ships of her own side it was made to that have.
#[derive(Clone, Debug)]
pub struct Flying {
    pub request: Request,
    pub id: u32,
    /// Seconds it has flown, and the age at which the flags come down: the full
    /// [`FLY_SECONDS`], or ten seconds after everyone it was made to has answered.
    pub age: f32,
    pub lower_at: f32,
    pub read_by: Vec<usize>,
    pub answered: Vec<usize>,
}

/// A hoist another ship is making out (SIG-05): the seconds she has had the
/// flags plain enough to read.
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub from: usize,
    pub id: u32,
    pub spent: f32,
}

/// Seconds a hoist flies if nobody answers it: then the flags come down.
pub const FLY_SECONDS: f32 = 120.0;

/// Seconds the flags stay up after the last ship it was made to has answered.
pub const LOWER_AFTER_ANSWER: f32 = 10.0;

/// The glass the signal midshipman reads the flags with.
pub const READ_POWER: f32 = 8.0;

/// How plainly flags must show (`sight::Seen::clarity`) to be read at all.
pub const LEGIBLE: f32 = 2.0;

/// Seconds a ship takes to make a hoist out once its flags are plain: three
/// seconds to find them and bring the glass to bear, then longer the further
/// off they are and the poorer her best lookout (skill 0..1): a good lookout
/// reads them at half a mile in about eight seconds, a poor one at two miles
/// in about fifty (SIG-05).
pub fn read_seconds(range: f32, lookout: f32) -> f32 {
    3.0 + range.max(0.0) / 100.0 * (1.5 - lookout.clamp(0.0, 1.0))
}

/// The hoist a dull hand takes another for at a distance (SIG-07): each of the twelve flags has a
/// look-alike (1 and 7, 2 and 12, 3 and 8, 4 and 9, 5 and 6, 10 and 11).
pub fn confused_with(n: u8) -> u8 {
    match n {
        1 => 7,
        7 => 1,
        2 => 12,
        12 => 2,
        3 => 8,
        8 => 3,
        4 => 9,
        9 => 4,
        5 => 6,
        6 => 5,
        10 => 11,
        11 => 10,
        n => n,
    }
}

/// The chance that a hoist is misread, by the reader's best lookout (0..1) and how plainly the flags
/// show (`clarity`, [`LEGIBLE`] at the least): a keen reader hardly ever errs, a dull one at the edge of
/// sight takes the wrong flag about once in four (SIG-07).
pub fn misread_chance(lookout: f32, clarity: f32) -> f32 {
    let dull = (1.0 - lookout.clamp(0.0, 1.0)).powi(2);
    let faint = (LEGIBLE / clarity.max(LEGIBLE)).min(1.0);
    (0.30 * dull * (0.4 + 0.6 * faint)).min(0.35)
}

/// The number the reader takes the hoist `number` to be, given a throw `roll` (0..1) against the chance.
pub fn misread(number: u8, lookout: f32, clarity: f32, roll: f32) -> u8 {
    if roll < misread_chance(lookout, clarity) { confused_with(number) } else { number }
}

/// The number she hoists to answer "Report your damage" (8): 12, "Well
/// done", if she is little hurt, else 8, flown back as "I have damage"
/// (`docs/legacy/19` s3).
pub fn damage_reply(hurt: f32) -> u8 {
    if hurt < 0.25 { 12 } else { 8 }
}

/// A hoist as the log and the panel say it: "No. 3, \"Make all sail\"".
pub fn words(number: u8) -> String {
    match by_number(number) {
        Some(s) => format!("No. {}, \"{}\"", s.number, s.text),
        None => format!("No. {number}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_book_is_numbered_one_to_twelve() {
        for (i, s) in BOOK.iter().enumerate() {
            assert_eq!(s.number as usize, i + 1);
            assert_eq!(by_number(s.number).unwrap().text, s.text);
        }
        assert!(by_number(0).is_none() && by_number(13).is_none());
        assert_eq!(by_number(9).unwrap().effect, Effect::Discontinue);
    }

    #[test]
    fn hoisting_and_holding_times_follow_the_men() {
        assert_eq!(hoist_seconds(1.0), 8.0);
        assert_eq!(hoist_seconds(0.0), 20.0);
        assert_eq!(hold_seconds(0.0), 60.0);
        assert_eq!(hold_seconds(1.0), 360.0);
        assert!(Addressee::Squadron.includes(3) && Addressee::Ship(2).includes(2) && !Addressee::Ship(2).includes(3));
    }

    #[test]
    fn reading_takes_longer_far_off_and_with_a_poor_lookout() {
        // Half a mile, a good lookout: a few seconds; two miles, a poor one: the best part of a minute.
        assert!(read_seconds(800.0, 0.9) < 10.0, "{}", read_seconds(800.0, 0.9));
        assert!(read_seconds(3200.0, 0.1) > 45.0, "{}", read_seconds(3200.0, 0.1));
        for lookout in [0.0, 0.3, 0.6, 0.9] {
            assert!(read_seconds(4000.0, lookout) > read_seconds(1000.0, lookout), "further takes longer");
        }
        for range in [500.0, 2000.0, 6000.0] {
            assert!(read_seconds(range, 0.2) > read_seconds(range, 0.8), "a better lookout reads sooner");
        }
        assert!(read_seconds(0.0, 1.0) >= 3.0, "never instant");
    }

    #[test]
    fn a_dull_reader_misreads_often_and_a_keen_one_hardly_ever() {
        // Every flag has one look-alike, which has it for its own.
        for n in 1..=12u8 {
            let m = confused_with(n);
            assert!(m != n && (1..=12).contains(&m) && confused_with(m) == n, "{n} and {m}");
        }
        // At the edge of sight a dull reader errs about one time in four, a keen one almost never.
        assert!(misread_chance(0.0, LEGIBLE) > 0.25 && misread_chance(0.0, LEGIBLE) <= 0.35);
        assert!(misread_chance(0.95, LEGIBLE) < 0.01);
        // Plainer flags are surer, and a better reader surer still.
        assert!(misread_chance(0.2, 8.0) < misread_chance(0.2, LEGIBLE));
        assert!(misread_chance(0.8, 3.0) < misread_chance(0.2, 3.0));
        // A throw under the chance takes the look-alike; over it, the true flag.
        let c = misread_chance(0.1, 3.0);
        assert_eq!(misread(3, 0.1, 3.0, c * 0.5), 8);
        assert_eq!(misread(3, 0.1, 3.0, c + 0.01), 3);
    }

    #[test]
    fn the_reply_to_a_call_for_damage_follows_how_hurt_she_is() {
        assert_eq!(damage_reply(0.0), 12);
        assert_eq!(damage_reply(0.6), 8);
        assert_eq!(words(3), "No. 3, \"Make all sail\"");
        assert_eq!(words(40), "No. 40");
    }
}
