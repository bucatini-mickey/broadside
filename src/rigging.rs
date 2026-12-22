//! Her rigging under a press of sail (SAIL-12, first form): how much canvas she can carry in how
//! much wind, and what gives when she has more set than that.
//!
//! **What she can carry.** Beaufort's scale of 1805 was a list of the sail a well-conditioned
//! man-of-war could just carry: royals in a fresh breeze, single-reefed topsails and topgallants in a
//! strong one, double reefs at force 7, triple at 8, close reefs at 9. The wind pushes on canvas as
//! its area and as the square of the wind's speed, and his steps follow that rule: all plain sail in
//! [`BEARS`] metres a second of the wind she feels, and in more, less by the square of it
//! ([`carries`]). It is the wind she feels, so running before it eases her. Nobody reefs yet
//! (SAIL-11): to shorten sail is to set fewer sails.
//!
//! **What gives.** The load on a sail ([`load`]) is 1 when she has as much set as she can carry, 2
//! when she has twice that. Every sail and the spar that holds it ([`Sail`]) bears so much more
//! than 1, each its own amount, drawn from the ship's seed when she is fitted out. Over that it
//! strains, the more the faster, and the strain stays in it. Canvas splits; a spar is sprung, and
//! then goes over the side with all it carried. A split sail takes most of the load off its spar, so
//! which of the two goes depends on which is the stouter. In a squall with all plain sail set the
//! first gives within half a minute.
//!
//! **The wreck.** A spar that goes over the side hangs there by its rigging and tows alongside, and
//! she can hardly drag it through the water until the topmen have cut it away, a couple of minutes'
//! work with axes. More than the lost canvas, that is what loses a chase.
//!
//! **What can be put right.** The topmen bend a new sail in place of a split one, from the one spare
//! of each in the sail room, in about ten minutes once the load is light. A spar is gone for good:
//! there is no jury rig yet.
//!
//! How far she heels, and the sea that comes in over her lee rail and down her hatches when she is
//! laid over long enough, are the engine's (`tachyon::craft`), not worked out here.

use crate::data::{Rig, ShipClass};
use tachyon::rng::Rng;

/// The wind she feels (m/s) in which she can just carry all plain sail: 23 knots, the lower half of a
/// strong breeze.
pub const BEARS: f32 = 12.0;
/// Over this load she is over-pressed, and the officer of the watch says so. A strong breeze on all
/// plain sail comes just short of it, and nothing in her gives under it.
pub const PRESSED: f32 = 1.4;
/// The load a sail bears without harm, from the worn to the new, and the load a spar bears.
pub const CANVAS: (f32, f32) = (1.5, 2.1);
pub const SPARS: (f32, f32) = (1.6, 2.4);
/// How fast a thing strains at twice the load it bears (all it can take in about seven seconds), and
/// in proportion at less over it.
const GIVES: f32 = 0.15;
/// A spar that has taken this much of the strain it can take is sprung: cracked, and seen to be.
pub const SPRUNG: f32 = 0.5;
/// Seconds a full company of topmen takes to cut away the wreck of a spar, and how many times harder
/// she is to drive through the water with it alongside.
pub const CUT_SECS: f32 = 130.0;
pub const WRECK_DRAGS: f32 = 9.0;
/// Seconds they take to bend a new sail, and the load under which they can.
pub const BEND_SECS: f32 = 600.0;
const QUIET: f32 = 0.8;

/// How much of her canvas (0..1) she can just carry in a wind of `v` m/s, as she feels it.
pub fn carries(v: f32) -> f32 {
    (BEARS / v.max(0.1)).powi(2).min(1.0)
}

/// The load on a sail with `set` (0..1) of it set in a wind of `v` m/s, as she feels it: 1 is as much
/// as she can carry.
pub fn load(set: f32, v: f32) -> f32 {
    set * (v / BEARS).powi(2)
}

/// A sail's canvas or its spar, as a thing that wears and gives.
#[derive(Clone, Debug)]
pub struct Part {
    /// What seamen call it: "fore topsail", "main topmast".
    pub name: &'static str,
    /// The load it bears without harm.
    pub bears: f32,
    /// How much of the strain it can take it has taken: 0 sound, 1 gone.
    pub strain: f32,
}

impl Part {
    pub fn gone(&self) -> bool {
        self.strain >= 1.0
    }

    /// Cracked, but standing.
    pub fn sprung(&self) -> bool {
        self.strain >= SPRUNG && !self.gone()
    }

    /// `dt` seconds under `load`.
    fn work(&mut self, load: f32, dt: f32) {
        self.strain += GIVES * (load / self.bears - 1.0).max(0.0) * dt;
    }
}

/// One of her sails and the spar that holds it. A mast's square sails are taken together, as the
/// engine's foil has them: what splits is the topsail, and what goes is the topmast with the
/// topgallant over it.
#[derive(Clone, Debug)]
pub struct Sail {
    /// The foil it is in the engine's model of her: "fore", "mainsail", "jib".
    pub foil: &'static str,
    pub canvas: Part,
    pub spar: Part,
    /// The mast whose upper part the spar is (a place in `Layout::masts`), if it is one.
    pub mast: Option<usize>,
    /// How much of the sail still draws with the canvas split, and with the spar gone.
    left: (f32, f32),
    /// There is another like it in the sail room.
    pub spare: bool,
    /// How far the topmen have got with bending that one in its place, 0..1.
    pub bent: f32,
}

impl Sail {
    /// How much of it still draws, 0..1.
    pub fn draws(&self) -> f32 {
        match (self.canvas.gone(), self.spar.gone()) {
            (false, false) => 1.0,
            (true, false) => self.left.0,
            (_, true) => self.left.1,
        }
    }
}

/// Something that gave way aloft, or was put right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gave {
    Split(&'static str),
    Sprung(&'static str),
    /// A spar gone over the side, and the mast it stood on if it was the upper part of one.
    Fell(&'static str, Option<usize>),
    /// The wreck of them cut away.
    Cleared,
    /// A new sail bent.
    Bent(&'static str),
}

/// All her sails and spars.
#[derive(Clone, Debug)]
pub struct Rigging {
    pub sails: Vec<Sail>,
    /// The wreck of spars alongside: the seconds a full company of topmen has yet to work to cut it away.
    pub wreck: f32,
}

impl Rigging {
    /// Rig a ship of `class`. How stout each sail and spar is comes from her seed, by dice of its own,
    /// so that nothing else about her changes.
    pub fn new(class: &ShipClass, seed: u64) -> Rigging {
        let mut rng = Rng::new(seed ^ 0x5A11_5A2D_0C0F_FEE5);
        let mut sail = |foil, canvas, spar, mast, left| {
            let mut part = |name, (lo, hi): (f32, f32)| Part { name, bears: lo + (hi - lo) * rng.f32(), strain: 0.0 };
            Sail { foil, canvas: part(canvas, CANVAS), spar: part(spar, SPARS), mast, left, spare: true, bent: 0.0 }
        };
        // The course draws on when the topsail over it has split or gone; a fore-and-aft sail split is no sail.
        let (square, triangle) = ((0.45, 0.35), (0.0, 0.0));
        let sails = match class.rig() {
            Rig::Cutter => vec![sail("mainsail", "mainsail", "topmast", Some(0), (0.1, 0.6)), sail("jib", "jib", "bowsprit", None, triangle)],
            rig => {
                let mut v = vec![sail("fore", "fore topsail", "fore topmast", Some(0), square), sail("main", "main topsail", "main topmast", Some(1), square)];
                if rig == Rig::Ship {
                    v.push(sail("mizzen", "mizzen topsail", "mizzen topmast", Some(2), square));
                }
                v.push(sail("jib", "jib", "jibboom", None, triangle));
                v.push(sail("spanker", "spanker", "spanker gaff", None, triangle));
                v
            }
        };
        Rigging { sails, wreck: 0.0 }
    }

    /// How much of the foil of this name still draws, 0..1.
    pub fn share(&self, foil: &str) -> f32 {
        self.sails.iter().find(|s| s.foil == foil).map_or(1.0, Sail::draws)
    }

    /// `dt` seconds in a wind she feels as `wind` m/s, each foil with so much set (`set`, 0..1, by its
    /// name), and `hands` topmen for the work aloft (1 is a full company of them). Says what gave.
    pub fn work(&mut self, set: impl Fn(&str) -> f32, wind: f32, hands: f32, dt: f32) -> Vec<Gave> {
        let mut out = Vec::new();
        // The wreck first; only then is there a hand for anything else.
        let mut busy = self.wreck > 0.0;
        if busy {
            self.wreck = (self.wreck - hands * dt).max(0.0);
            if self.wreck == 0.0 {
                out.push(Gave::Cleared);
            }
        }
        for s in &mut self.sails {
            if s.spar.gone() {
                continue;
            }
            let load = load(set(s.foil), wind);
            if !s.canvas.gone() {
                s.canvas.work(load, dt);
                if s.canvas.gone() {
                    out.push(Gave::Split(s.canvas.name));
                }
            } else if s.spare && !busy && load < QUIET {
                // One at a time, forward first.
                busy = true;
                s.bent += hands * dt / BEND_SECS;
                if s.bent >= 1.0 {
                    (s.spare, s.bent, s.canvas.strain) = (false, 0.0, 0.0);
                    out.push(Gave::Bent(s.canvas.name));
                }
            }
            let was = s.spar.sprung();
            s.spar.work(load * s.draws(), dt);
            if s.spar.gone() {
                self.wreck += CUT_SECS * if s.mast.is_some() { 1.0 } else { 0.5 };
                out.push(Gave::Fell(s.spar.name, s.mast));
            } else if s.spar.sprung() && !was {
                out.push(Gave::Sprung(s.spar.name));
            }
        }
        out
    }

    /// How much of the height of a mast above the deck still stands: a lower mast is about half of it.
    pub fn tall(&self, mast: usize) -> f32 {
        if self.sails.iter().any(|s| s.mast == Some(mast) && s.spar.gone()) { 0.5 } else { 1.0 }
    }

    /// The same for the tallest she has left.
    pub fn tallest(&self) -> f32 {
        self.sails.iter().filter_map(|s| s.mast).map(|m| self.tall(m)).fold(0.5, f32::max)
    }

    /// The spars she has lost.
    pub fn fallen(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.sails.iter().filter(|s| s.spar.gone()).map(|s| s.spar.name)
    }

    /// How many times harder she is to drive through the water than she should be.
    pub fn drags(&self) -> f32 {
        if self.wreck > 0.0 { WRECK_DRAGS } else { 1.0 }
    }

    /// What is amiss aloft, a few words to each thing: "fore topmast gone", "main topsail split".
    pub fn amiss(&self) -> Vec<String> {
        let mut out: Vec<String> = self.fallen().map(|n| format!("{n} gone")).collect();
        if self.wreck > 0.0 {
            out.push("the wreck alongside, being cut away".into());
        }
        for s in self.sails.iter().filter(|s| !s.spar.gone()) {
            if s.canvas.gone() {
                let new = match (s.spare, s.bent) {
                    (true, b) if b > 0.0 => format!(" (a new one {:.0}% bent)", 100.0 * b),
                    (true, _) => String::new(),
                    (false, _) => " and no other to bend".into(),
                };
                out.push(format!("{} split{new}", s.canvas.name));
            }
            if s.spar.sprung() {
                out.push(format!("{} sprung", s.spar.name));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::BEAUFORT;

    #[test]
    fn what_she_carries_follows_beauforts_own_scale() {
        // His figure of merit was the sail she could just carry. As parts of all plain sail: everything at
        // force 5; single reefs at 6; double at 7; triple at 8; close-reefed topsails and courses at 9;
        // a close-reefed main topsail and a reefed foresail at 10; storm staysails at 11.
        let table = [(5, 1.0f32), (6, 0.8), (7, 0.6), (8, 0.42), (9, 0.3), (10, 0.2), (11, 0.12)];
        for (force, sail) in table {
            let (lo, hi) = (BEAUFORT[force - 1].0, BEAUFORT[force].0);
            let (most, least) = (carries(lo), carries(hi));
            assert!(least - 0.05 <= sail && sail <= most + 0.05, "force {force}: {sail} of her canvas, against {least:.2} to {most:.2}");
        }
        assert_eq!(load(carries(20.0), 20.0), 1.0);
        assert!((load(1.0, 20.0) - 1.0 / carries(20.0)).abs() < 1e-4);
    }

    #[test]
    fn every_foil_of_every_class_has_its_sail_and_no_two_ships_are_rigged_alike() {
        for c in crate::data::load_all() {
            let built = crate::hull::build(&c, 0.0, 0.0, 0.0, 1);
            let r = Rigging::new(&c, 1);
            for f in built.craft.foils.iter().filter(|f| f.medium == tachyon::craft::Medium::Air) {
                assert!(r.sails.iter().any(|s| s.foil == f.name), "{}: no sail for {}", c.key, f.name);
            }
            // A spar to every mast, and each part bears more than an ordinary day puts on it.
            assert!((0..built.layout.masts.len()).all(|m| r.sails.iter().any(|s| s.mast == Some(m))));
            assert!(r.sails.iter().all(|s| s.canvas.bears > PRESSED && s.spar.bears > PRESSED));
            assert!(r.amiss().is_empty() && r.tallest() == 1.0);
            let other = Rigging::new(&c, 2);
            assert!(r.sails.iter().zip(&other.sails).any(|(a, b)| a.canvas.bears != b.canvas.bears));
        }
    }

    /// A sloop's rig worked for `secs` with `set` of her canvas set in a wind of `wind` m/s.
    fn worked(seed: u64, set: f32, wind: f32, secs: f32) -> (Rigging, Vec<(f32, Gave)>) {
        let c = crate::data::load("sloop_18").unwrap();
        let mut r = Rigging::new(&c, seed);
        let mut gave = Vec::new();
        let mut t = 0.0;
        while t < secs {
            t += 0.5;
            gave.extend(r.work(|_| set, wind, 1.0, 0.5).into_iter().map(|g| (t, g)));
        }
        (r, gave)
    }

    #[test]
    fn nothing_gives_in_what_she_can_carry_and_much_gives_in_a_squall() {
        for seed in 0..20 {
            // All plain sail in a strong breeze for an hour; topsails in a gale for ten minutes.
            assert!(worked(seed, 1.0, 14.0, 3600.0).1.is_empty(), "seed {seed}");
            assert!(worked(seed, 0.4, 20.0, 600.0).1.is_empty(), "seed {seed}");
            // All plain sail in a gale: the first thing goes within half a minute, and more in two.
            let (r, gave) = worked(seed, 1.0, 20.5, 120.0);
            assert!(gave[0].0 <= 30.0, "seed {seed}: the first to give took {} s", gave[0].0);
            assert!(r.amiss().len() >= 2, "seed {seed}: {:?}", r.amiss());
        }
        // Some keep their spars because the canvas went first, and some do not.
        let lost = (0..60).filter(|&s| worked(s, 1.0, 20.5, 120.0).0.sails.iter().any(|s| s.mast.is_some() && s.spar.gone())).count();
        assert!((15..55).contains(&lost), "{lost} of 60 sloops lose a topmast in two minutes of a gale under all plain sail");
    }

    #[test]
    fn a_split_sail_spares_its_spar_and_is_replaced_once_and_a_spar_is_gone_for_good() {
        let c = crate::data::load("frigate_38").unwrap();
        let mut r = Rigging::new(&c, 3);
        // A worn fore topsail on a stout topmast; a stout main topsail on a weak one.
        (r.sails[0].canvas.bears, r.sails[0].spar.bears) = (1.45, 2.7);
        (r.sails[1].canvas.bears, r.sails[1].spar.bears) = (2.7, 1.7);
        let mut gave = Vec::new();
        for _ in 0..80 {
            gave.extend(r.work(|f| if f == "fore" || f == "main" { 1.0 } else { 0.0 }, 20.5, 1.0, 0.5));
        }
        gave.sort_by_key(|g| format!("{g:?}"));
        assert_eq!(gave, vec![Gave::Fell("main topmast", Some(1)), Gave::Split("fore topsail"), Gave::Sprung("main topmast")]);
        assert_eq!(r.amiss(), vec!["main topmast gone", "the wreck alongside, being cut away", "fore topsail split"]);
        assert_eq!(r.drags(), WRECK_DRAGS);
        assert!(r.share("fore") < 0.5 && r.share("main") < 0.5 && r.share("mizzen") == 1.0);
        assert_eq!((r.tall(0), r.tall(1), r.tallest()), (1.0, 0.5, 1.0));
        // It moderates: the wreck is cut away, then a new fore topsail in about ten minutes, and the topmast
        // as gone as ever.
        let next = |r: &mut Rigging| {
            let mut t = 0.0;
            loop {
                t += 0.5;
                if let Some(g) = r.work(|_| 0.75, 9.0, 1.0, 0.5).pop() {
                    break (g, t);
                }
            }
        };
        let left = r.wreck;
        let (cleared, t) = next(&mut r);
        assert!(cleared == Gave::Cleared && (t - left).abs() < 1.0 && left <= CUT_SECS, "{cleared:?} in {t} s");
        assert_eq!(r.drags(), 1.0);
        let (bent, t) = next(&mut r);
        assert_eq!(bent, Gave::Bent("fore topsail"));
        assert!((t - BEND_SECS).abs() < 2.0, "in {t} s");
        assert_eq!((r.share("fore"), r.share("main")), (1.0, 0.35));
        // There was only the one.
        assert!(!r.sails[0].spare && r.sails[2].spare);
    }
}
