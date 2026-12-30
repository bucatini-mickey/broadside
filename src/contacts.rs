//! Contact records: what a ship knows of other ships (`docs/legacy/07`,
//! "Contacts"). Knowledge, not truth: a ship out of sight is kept at her last
//! known position, marked lost, and the macro chart draws the record.
//!
//! A contact is `Hull` when her hull shows, `Topsails` when only her masts
//! do (hull down, or standing out of a low fog bank), and `Lost` once she has
//! not been seen for three seconds.
//!
//! Each ship keeps a book (`Game::books`), written up every tick from what her
//! lookouts see (`glass::lookout`: the masthead and the deck, through haze, fog
//! and land). Her captain acts on it and on nothing else (CAP-07), and yours is
//! what the chart is drawn from (UI-03). A ship lost to sight is reckoned on by
//! her last course and speed for a while ([`Record::reckoned`]).

use crate::about::Turn;
use tachyon::sight::Seen;

/// Seconds unseen before a contact is lost.
pub const LOST_AFTER: f64 = 3.0;
/// Seconds a lost ship must show again before she is found: a glimpse through a rift is not a sighting.
pub const FOUND_AFTER: f64 = 2.0;
/// Seconds a ship's wake shows where she went about, to one who did not see her do it.
pub const WAKE_SHOWS: f64 = 150.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hull,
    Topsails,
    Lost,
}

#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub ship: usize,
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    /// Her velocity over the ground when last seen (m/s).
    pub vx: f32,
    pub vy: f32,
    /// Where she last went about, if it was seen, or was plain from her wake.
    pub turn: Option<Turn>,
    /// Game time last seen.
    pub seen_at: f64,
    /// Lost, she has been showing again since then.
    again: Option<f64>,
}

impl Record {
    /// Where she should be by now, if she has held the course and speed she was last seen at.
    pub fn reckoned(&self, now: f64) -> (f32, f32) {
        let dt = (now - self.seen_at).max(0.0) as f32;
        (self.x + self.vx * dt, self.y + self.vy * dt)
    }
}

/// A ship's place and motion as they are when she is looked at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fix {
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub vx: f32,
    pub vy: f32,
    pub turn: Option<Turn>,
}

/// What a look shows: a hull, topsails only, or nothing.
pub fn classify(s: &Seen) -> Option<Kind> {
    if s.clarity < 1.0 {
        None
    } else if s.hull_down {
        Some(Kind::Topsails)
    } else {
        Some(Kind::Hull)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Book {
    pub records: Vec<Record>,
}

impl Book {
    /// Note what one look at `ship` showed, her true place and motion being `at`. One that was lost
    /// is found again once she has shown for [`FOUND_AFTER`] seconds together.
    pub fn observe(&mut self, ship: usize, seen: Option<Kind>, at: Fix, now: f64) {
        let old = self.records.iter_mut().find(|r| r.ship == ship);
        let Some(kind) = seen else {
            if let Some(r) = old {
                r.again = None;
            }
            return;
        };
        let known = old.as_ref().and_then(|r| r.turn);
        let turn = at.turn.filter(|t| known == Some(*t) || now - t.when < WAKE_SHOWS);
        let new = Record { ship, kind, x: at.x, y: at.y, heading: at.heading, vx: at.vx, vy: at.vy, turn, seen_at: now, again: None };
        match old {
            Some(r) => {
                let since = *r.again.get_or_insert(now);
                if r.kind != Kind::Lost || now - since >= FOUND_AFTER {
                    *r = new;
                }
            }
            None => self.records.push(new),
        }
    }

    /// Age the book: anything unseen for `LOST_AFTER` seconds becomes `Lost`,
    /// keeping its last known position.
    pub fn age(&mut self, now: f64) {
        for r in &mut self.records {
            if now - r.seen_at >= LOST_AFTER {
                r.kind = Kind::Lost;
            }
        }
    }

    pub fn get(&self, ship: usize) -> Option<&Record> {
        self.records.iter().find(|r| r.ship == ship)
    }

    /// Is she in sight now (her hull or her topsails)?
    pub fn in_sight(&self, ship: usize) -> bool {
        self.get(ship).is_some_and(|r| r.kind != Kind::Lost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(clarity: f32, hull_down: bool) -> Seen {
        Seen { clarity, hull_down, ..Default::default() }
    }

    #[test]
    fn hull_topsails_then_lost_at_the_last_known_place() {
        assert_eq!(classify(&seen(0.5, false)), None);
        assert_eq!(classify(&seen(2.0, false)), Some(Kind::Hull));
        assert_eq!(classify(&seen(2.0, true)), Some(Kind::Topsails));
        let mut b = Book::default();
        let at = |x: f32, y: f32| Fix { x, y, heading: 1.0, vx: 2.0, vy: -1.0, turn: None };
        b.observe(4, classify(&seen(2.0, true)), at(100.0, 200.0), 10.0);
        assert_eq!(b.get(4).unwrap().kind, Kind::Topsails);
        b.observe(4, classify(&seen(2.0, false)), at(110.0, 210.0), 11.0);
        assert_eq!(b.records.len(), 1);
        assert_eq!(b.get(4).unwrap().kind, Kind::Hull);
        b.age(13.0);
        assert!(b.in_sight(4));
        b.age(14.5);
        let r = b.get(4).unwrap();
        assert_eq!((r.kind, r.x, r.y), (Kind::Lost, 110.0, 210.0));
        assert!(!b.in_sight(4) && !b.in_sight(5));
        b.observe(4, None, at(999.0, 999.0), 15.0);
        assert_eq!(b.get(4).unwrap().x, 110.0, "unseen: the record does not move");
        assert_eq!(b.get(4).unwrap().reckoned(21.0), (130.0, 200.0), "ten seconds on, by her last course and speed");
    }

    #[test]
    fn a_glimpse_does_not_find_a_lost_ship_but_a_steady_sight_does() {
        let mut b = Book::default();
        let look = |b: &mut Book, shows: bool, x: f32, now: f64| {
            b.observe(7, shows.then_some(Kind::Hull), Fix { x, ..Fix::default() }, now);
            b.age(now);
        };
        look(&mut b, true, 0.0, 0.0);
        look(&mut b, false, 50.0, 5.0);
        assert!(!b.in_sight(7));
        // A second's glimpse through a rift, and the fog shuts again.
        look(&mut b, true, 60.0, 10.0);
        look(&mut b, true, 60.0, 11.0);
        look(&mut b, false, 60.0, 11.5);
        look(&mut b, true, 60.0, 12.5);
        assert!(!b.in_sight(7), "a glimpse is not a sighting");
        assert_eq!(b.get(7).unwrap().x, 0.0);
        // Two seconds together, and she is found where she is.
        look(&mut b, true, 70.0, 13.5);
        look(&mut b, true, 72.0, 14.5);
        assert!(b.in_sight(7));
        assert_eq!(b.get(7).unwrap().x, 72.0);
    }

    #[test]
    fn where_a_ship_went_about_is_known_to_those_who_saw_it_or_come_on_her_wake() {
        use crate::about::Way;
        let gone = Turn { way: Way::Tack, from: 1.0, at: (5.0, 6.0), heading: 1.0, speed: 2.0, sail: 1.0, when: 100.0 };
        let look = |b: &mut Book, turn: Option<Turn>, now: f64| b.observe(7, Some(Kind::Hull), Fix { turn, ..Fix::default() }, now);
        // Seen to go about, it is remembered; until she goes about again, or thinks better of it.
        let mut b = Book::default();
        look(&mut b, None, 99.0);
        look(&mut b, Some(gone), 100.0);
        look(&mut b, Some(gone), 5000.0);
        assert_eq!(b.get(7).unwrap().turn, Some(gone));
        look(&mut b, None, 5001.0);
        assert_eq!(b.get(7).unwrap().turn, None);
        // Not seen: her wake shows it for a while, and then nobody can tell.
        let mut b = Book::default();
        look(&mut b, Some(gone), 100.0 + WAKE_SHOWS - 1.0);
        assert_eq!(b.get(7).unwrap().turn, Some(gone));
        let mut b = Book::default();
        look(&mut b, Some(gone), 100.0 + WAKE_SHOWS);
        assert_eq!(b.get(7).unwrap().turn, None);
    }
}
