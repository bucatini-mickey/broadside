//! A ship's morale (PSY-06): how her people are, all told.
//!
//! It is not a number that is kept anywhere. Ask a ship for it and her men are gone through: each of them
//! feels what he feels, for reasons of his own (`mood`), and how they are together is made of that and of
//! nothing else ([`Ship::spirits`], the mean of their spirits). So whatever moves a man moves it, and it
//! comes round again as he does. A broadside that strikes home in her frightens nearly everybody for a
//! minute; the loss of a few men weighs on their friends and their messmates for an hour; her own shot
//! striking home, a tub of grog and a signal of praise do her people good.
//!
//! Counted are her own people who are aboard and in their senses, wherever in her they are: not the dead,
//! who feel nothing (it is their friends who do), nor her boarders while they are on another ship's deck,
//! nor another ship's on hers. A prize's people are the prize crew: the rest are prisoners.
//!
//! The SHIP panel tells of it, for every ship ([`Ship::morale`], `screen::morale_report`), and her captain
//! goes by it: the lower her people's spirits, the less he will see her hurt before he breaks off
//! (`ai::Captain::stands`, CAP-09). Every ship is the same, yours and the enemy's. It says nothing yet of
//! the slower things, grievance and the risk of mutiny (PSY-01, PSY-07).

use crate::crew::Person;
use crate::mood::{Event, Feeling, EVENTS, KINDS, LIFTED, NATURES};
use crate::ship::Ship;

/// How a ship's people are at this moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Morale {
    /// How many of them there are to feel anything.
    pub men: usize,
    /// The mean of their spirits (`Mood::spirits`), -1 to 1. So many men are never all of them as
    /// wretched, or as happy, as one can be: in the worst of a fight it is about -0.3.
    pub spirits: f32,
    /// How many are in good spirits and how many in low ones, as their sheets have it.
    pub good: usize,
    pub low: usize,
    /// What is uppermost in how many of them (by the number of the feeling, `mood::NATURES`), and what
    /// most of those put it down to.
    pub minds: [(usize, Option<Event>); KINDS],
}

impl Morale {
    /// How it stands, in a word.
    pub fn word(&self) -> &'static str {
        match self.spirits {
            _ if self.men == 0 => "none, for nobody is on his feet",
            s if s >= 0.15 => "high",
            s if s >= LIFTED => "good",
            s if s > -0.01 => "steady",
            s if s > -LIFTED => "uneasy",
            s if s > -0.15 => "low",
            _ => "very low",
        }
    }

    /// What is on their minds, the commonest first: the feeling, how many it is uppermost in, and why.
    pub fn told(&self) -> Vec<(Feeling, usize, &'static str)> {
        let mut told: Vec<_> = NATURES.iter().zip(&self.minds).filter(|(_, m)| m.0 > 0).map(|(n, m)| (n.feeling, m.0, m.1.map_or("", |e| e.row().why))).collect();
        told.sort_by(|a, b| b.1.cmp(&a.1));
        told
    }
}

impl Ship {
    /// Her own people who are aboard and in their senses: those her morale is made of.
    fn company(&self) -> impl Iterator<Item = &Person> {
        let hers = |i: usize, p: &Person| p.home.is_none() && self.prize.as_ref().map_or(true, |z| z.crew.contains(&i));
        self.people.iter().enumerate().filter(move |&(i, p)| hers(i, p) && self.able(p)).map(|(_, p)| p)
    }

    /// The mean of her people's spirits, -1 (wretched, every man of them) to 1: nought if nothing much
    /// moves them, or there is nobody.
    pub fn spirits(&self) -> f32 {
        let (sum, men) = self.company().fold((0.0, 0), |(sum, n), p| (sum + p.mood.spirits(), n + 1));
        sum / men.max(1) as f32
    }

    /// How her people are, counted man by man.
    pub fn morale(&self) -> Morale {
        let mut m = Morale { spirits: self.spirits(), ..Morale::default() };
        let mut why = [[0usize; EVENTS.len()]; KINDS];
        for p in self.company() {
            let s = p.mood.spirits();
            m.men += 1;
            m.good += (s > LIFTED) as usize;
            m.low += (s < -LIFTED) as usize;
            if let Some((feeling, event)) = p.mood.uppermost() {
                m.minds[feeling as usize].0 += 1;
                if let Some(e) = event {
                    why[feeling as usize][e as usize] += 1;
                }
            }
        }
        for (mind, why) in m.minds.iter_mut().zip(&why) {
            mind.1 = EVENTS.iter().zip(why).filter(|(_, &n)| n > 0).max_by_key(|(_, &n)| n).map(|(e, _)| e.event);
        }
        m
    }
}
