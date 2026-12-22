//! What is in the hold (SHP-11): every cask, bag and barrel aboard is a thing with contents of its
//! own, stowed where it really went, and drawn down as it is used.
//!
//! A ship is victualled for her whole complement and so many days ([`ShipClass::victual_days`]) by
//! the Navy's scale (`docs/legacy/13`: a pound of biscuit a man a day, four pounds of beef and two of
//! pork a week, and so on), in the casks of the time. Water goes in the ground tier, with the salt
//! meat over it; pease and oatmeal forward; biscuit in the bread room, aft and high, where it is
//! dry; rum right aft; powder in the magazine forward, and round shot in lockers by the mainmast. A
//! cell of her grid is a cubic metre, which is what one butt of water takes up, so the hold is as
//! full as it looks.
//!
//! What draws on them: meals and the scuttlebutt (`mess`), and the guns (`Ship::drill`), which take
//! each cartridge by its weight and each ball by its weight of metal. Rum is stowed and counted, but
//! nobody is served any yet (LIF-07).
//!
//! Engine-general (noted for Tachyon, not built): a thing with contents. The engine's things have a
//! kind and a name and no more, so what is in them is kept here, by the thing's handle.

use crate::data::{Battery, ShipClass};
use crate::hull::Layout;
use std::collections::HashMap;
use tachyon::craft::Craft;
use tachyon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Goods {
    Water,
    Biscuit,
    Beef,
    Pork,
    Pease,
    Oatmeal,
    Cheese,
    Butter,
    Rum,
    Powder,
    Shot,
}

/// One kind of store: what it comes in, how much a man is allowed, and what it does for him.
#[derive(Clone, Copy, Debug)]
pub struct Ware {
    pub goods: Goods,
    pub name: &'static str,
    /// What it is stowed in, how much one of them holds, and in what measure.
    pub vessel: &'static str,
    pub holds: f32,
    pub unit: &'static str,
    /// One man's allowance for a week (the legacy scale, which is the Navy's of 1808 but for a
    /// little more cheese and butter). None for what is not eaten or drunk.
    pub a_week: f32,
    /// Hunger one unit takes off a man (1 is from starving to full), by what is in it: a day awake
    /// takes about 3,300 kcal, and the full allowance gives him 4,300.
    pub feeds: f32,
    glyph: char,
    colour: Rgb,
    stowed: Stowage,
}

/// Where a ware is stowed below: from and to, as shares of her length from the bow; from the bottom
/// tier up, or from the top one down where it must be kept dry; and how many vessels of it go to a
/// cubic metre.
#[derive(Clone, Copy, Debug)]
struct Stowage {
    from: f32,
    to: f32,
    high: bool,
    to_a_cell: u32,
}

const fn hold(from: f32, to: f32, high: bool, to_a_cell: u32) -> Stowage {
    Stowage { from, to, high, to_a_cell }
}

/// The stores by kind, in the order they are stowed (the first into the hold have the ground tier).
pub const WARES: [Ware; 11] = [
    Ware { goods: Goods::Powder, name: "powder", vessel: "barrel", holds: 90.0, unit: "lb", a_week: 0.0, feeds: 0.0, glyph: '0', colour: Rgb(126, 132, 146), stowed: hold(0.0, 0.22, false, 8) },
    Ware { goods: Goods::Shot, name: "round shot", vessel: "locker", holds: 200.0, unit: "rounds", a_week: 0.0, feeds: 0.0, glyph: ':', colour: Rgb(126, 132, 146), stowed: hold(0.4, 0.6, false, 1) },
    Ware { goods: Goods::Water, name: "water", vessel: "butt", holds: 491.0, unit: "l", a_week: 31.5, feeds: 0.0, glyph: '0', colour: Rgb(96, 150, 230), stowed: hold(0.22, 0.8, false, 1) },
    Ware { goods: Goods::Beef, name: "salt beef", vessel: "cask", holds: 336.0, unit: "lb", a_week: 4.0, feeds: 0.273, glyph: '0', colour: Rgb(228, 92, 76), stowed: hold(0.22, 0.8, false, 2) },
    Ware { goods: Goods::Pork, name: "salt pork", vessel: "cask", holds: 320.0, unit: "lb", a_week: 2.0, feeds: 0.515, glyph: '0', colour: Rgb(236, 120, 104), stowed: hold(0.22, 0.8, false, 2) },
    Ware { goods: Goods::Rum, name: "rum", vessel: "puncheon", holds: 576.0, unit: "pints", a_week: 3.5, feeds: 0.0, glyph: '0', colour: Rgb(230, 140, 60), stowed: hold(0.8, 1.0, false, 1) },
    Ware { goods: Goods::Biscuit, name: "biscuit", vessel: "bag", holds: 112.0, unit: "lb", a_week: 7.0, feeds: 0.545, glyph: '%', colour: Rgb(248, 230, 184), stowed: hold(0.76, 1.0, true, 6) },
    Ware { goods: Goods::Cheese, name: "cheese", vessel: "crate", holds: 112.0, unit: "lb", a_week: 1.0, feeds: 0.515, glyph: '%', colour: Rgb(236, 196, 92), stowed: hold(0.66, 0.9, true, 4) },
    Ware { goods: Goods::Butter, name: "butter", vessel: "firkin", holds: 56.0, unit: "lb", a_week: 1.0, feeds: 1.0, glyph: '0', colour: Rgb(236, 200, 104), stowed: hold(0.66, 0.9, true, 8) },
    Ware { goods: Goods::Pease, name: "pease", vessel: "barrel", holds: 288.0, unit: "pints", a_week: 2.0, feeds: 0.455, glyph: '0', colour: Rgb(140, 200, 120), stowed: hold(0.1, 0.5, true, 3) },
    Ware { goods: Goods::Oatmeal, name: "oatmeal", vessel: "barrel", holds: 288.0, unit: "pints", a_week: 3.0, feeds: 0.29, glyph: '0', colour: Rgb(214, 210, 200), stowed: hold(0.1, 0.5, true, 3) },
];

/// What the people live on, in the order a purser's return has it.
pub const VICTUALS: [Goods; 9] = [Goods::Water, Goods::Biscuit, Goods::Beef, Goods::Pork, Goods::Pease, Goods::Oatmeal, Goods::Cheese, Goods::Butter, Goods::Rum];

/// A vessel with nothing left in it.
const EMPTY: Rgb = Rgb(66, 62, 58);
/// Less than this of anything is the scrapings of the cask.
const DREGS: f32 = 1e-3;
/// Rounds of powder and of shot she carries for each gun.
pub const ROUNDS_A_GUN: u32 = 40;
/// Litres of water a man may have from the scuttlebutt in a day: what is left of his gallon once the
/// cook has had his for the coppers and he has drunk with his meals (`mess`).
pub const AT_THE_BUTT: f32 = 0.75;

impl Goods {
    pub fn ware(self) -> &'static Ware {
        WARES.iter().find(|w| w.goods == self).expect("every ware is in the table")
    }

    pub fn name(self) -> &'static str {
        self.ware().name
    }
}

impl Ware {
    pub fn a_day(&self) -> f32 {
        self.a_week / 7.0
    }

    /// "butt of water", "shot locker".
    pub fn kind_name(&self) -> String {
        if self.goods == Goods::Shot { "shot locker".into() } else { format!("{} of {}", self.vessel, self.name) }
    }
}

/// Powder in one cartridge for a gun, lb: a third of the ball's weight, a quarter for a carronade.
pub fn charge(b: &Battery) -> f32 {
    b.pounds() * if b.carronade() { 0.25 } else { 1.0 / 3.0 }
}

/// A vessel aboard and what is in it.
#[derive(Clone, Debug)]
pub struct Cask {
    /// Its thing in the ship's grid: where it stands.
    pub thing: ThingId,
    pub goods: Goods,
    pub holds: f32,
    pub left: f32,
    /// The weight of ball in a shot locker, pounds (0 for anything else).
    pub ball: f32,
}

impl Cask {
    pub fn empty(&self) -> bool {
        self.left < DREGS
    }

    pub fn broached(&self) -> bool {
        !self.empty() && self.left < self.holds - DREGS
    }

    /// "212 of 336 lb, broached", "empty": what is in it.
    pub fn words(&self) -> String {
        let w = self.goods.ware();
        let ball = if self.ball > 0.0 { format!(" of {:.0}-pound ball", self.ball) } else { String::new() };
        if self.empty() {
            "empty".into()
        } else if self.broached() {
            format!("{} of {} {}{ball}, broached", figure(self.left), figure(self.holds), w.unit)
        } else {
            format!("full, {} {}{ball}", figure(self.left), w.unit)
        }
    }

    fn take(&mut self, things: &mut Things, want: f32) -> f32 {
        let got = self.left.min(want);
        self.left -= got;
        if self.empty() {
            self.left = 0.0;
            if let Some(t) = things.get_mut(self.thing) {
                t.color = Some(EMPTY);
            }
        }
        got
    }
}

/// Everything stowed in one ship.
#[derive(Clone, Debug, Default)]
pub struct Stores {
    pub casks: Vec<Cask>,
    /// The scuttlebutt by the mainmast, on deck: a cask of water with a hole in it to dip from,
    /// filled from the hold each morning (`mess`).
    pub scuttlebutt: Option<Cask>,
}

impl Stores {
    /// How much of a ware is left in the hold.
    pub fn left(&self, g: Goods) -> f32 {
        self.casks.iter().filter(|c| c.goods == g).map(|c| c.left).sum()
    }

    /// For how many days it will last this many people at the full allowance (none of them, for ever).
    pub fn days(&self, g: Goods, mouths: usize) -> f32 {
        let a_day = g.ware().a_day() * mouths as f32;
        if a_day > 0.0 { self.left(g) / a_day } else { f32::INFINITY }
    }

    /// Her vessels of a ware: untouched, broached, and empty.
    pub fn count(&self, g: Goods) -> (usize, usize, usize) {
        let mine = self.casks.iter().filter(|c| c.goods == g);
        mine.fold((0, 0, 0), |n, c| if c.empty() { (n.0, n.1, n.2 + 1) } else if c.broached() { (n.0, n.1 + 1, n.2) } else { (n.0 + 1, n.1, n.2) })
    }

    /// Draw so much of a ware: from the cask that is broached until it is empty, then from the next,
    /// the last stowed the first broken out. Returns how much of it there was.
    pub fn draw(&mut self, things: &mut Things, g: Goods, want: f32) -> f32 {
        self.draw_from(things, want, |c| c.goods == g)
    }

    /// How many balls of this weight are in the shot lockers.
    pub fn balls(&self, pounds: f32) -> u32 {
        self.casks.iter().filter(|c| c.goods == Goods::Shot && c.ball == pounds).map(|c| c.left.round() as u32).sum()
    }

    /// One ball of this weight from the shot lockers, if there is one.
    pub fn ball(&mut self, things: &mut Things, pounds: f32) -> bool {
        self.draw_from(things, 1.0, |c| c.goods == Goods::Shot && c.ball == pounds) > 0.5
    }

    fn draw_from(&mut self, things: &mut Things, want: f32, of: impl Fn(&Cask) -> bool) -> f32 {
        let mut got = 0.0;
        for c in self.casks.iter_mut().rev().filter(|c| of(c) && !c.empty()) {
            if want - got < DREGS {
                break;
            }
            got += c.take(things, want - got);
        }
        got
    }

    /// Fill the scuttlebutt from the hold, up to a day's drinking for this many people. Returns what
    /// went into it.
    pub fn fill_scuttlebutt(&mut self, things: &mut Things, mouths: usize) -> f32 {
        let Some(mut butt) = self.scuttlebutt.take() else { return 0.0 };
        let want = (AT_THE_BUTT * mouths as f32).min(butt.holds) - butt.left;
        let got = if want > 0.0 { self.draw(things, Goods::Water, want) } else { 0.0 };
        butt.left += got;
        if let Some(t) = things.get_mut(butt.thing).filter(|_| !butt.empty()) {
            t.color = None;
        }
        self.scuttlebutt = Some(butt);
        got
    }

    /// Dip so much from the scuttlebutt. Returns how much there was.
    pub fn dip(&mut self, things: &mut Things, want: f32) -> f32 {
        self.scuttlebutt.as_mut().map_or(0.0, |b| b.take(things, want))
    }

    /// What stands at a place in her: the vessels there, several of a kind in one line. "4 bags of
    /// biscuit: 448 lb", "butt of water: 212 of 491 l, broached".
    pub fn look(&self, things: &Things, p: Pos) -> Vec<String> {
        let here = |c: &&Cask| things.get(c.thing).is_some_and(|t| t.pos() == p);
        let mut out: Vec<String> = self.scuttlebutt.iter().filter(here).map(|c| format!("scuttlebutt of drinking water: {}", if c.empty() { "empty".to_string() } else { format!("{} of {} l", figure(c.left), figure(c.holds)) })).collect();
        for w in &WARES {
            let mine: Vec<&Cask> = self.casks.iter().filter(|c| c.goods == w.goods).filter(here).collect();
            match mine.as_slice() {
                [] => {}
                [c] => out.push(format!("{}: {}", w.kind_name(), c.words())),
                many => {
                    let left: f32 = many.iter().map(|c| c.left).sum();
                    let empty = many.iter().filter(|c| c.empty()).count();
                    let gone = if empty > 0 { format!(", {empty} of them empty") } else { String::new() };
                    out.push(format!("{} {}s of {}: {} {}{gone}", many.len(), w.vessel, w.name, figure(left), w.unit));
                }
            }
        }
        out
    }
}

/// A round figure with its thousands marked: "20,250"; under ten, to a tenth.
pub fn figure(x: f32) -> String {
    if x < 9.95 && (x - x.round()).abs() > 0.05 {
        return format!("{x:.1}");
    }
    let n = x.round().max(0.0) as u64;
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The kinds of thing her stores are, one to a ware (registered in each ship's `Things`), and the
/// scuttlebutt.
#[derive(Clone, Debug)]
pub struct Kinds {
    wares: Vec<KindId>,
    scuttlebutt: KindId,
}

pub fn register(things: &mut Things) -> Kinds {
    Kinds {
        wares: WARES.iter().map(|w| things.add_kind(ThingKind::new(&w.kind_name(), w.glyph, w.colour, Layer::Item))).collect(),
        scuttlebutt: things.add_kind(ThingKind::new("scuttlebutt", 'U', Rgb(120, 170, 236), Layer::Furniture)),
    }
}

/// Is this the name of a kind of store (so that whoever describes a place can say what is in it instead)?
pub fn is_store(kind: &str) -> bool {
    kind == "scuttlebutt" || WARES.iter().any(|w| w.kind_name() == kind)
}

/// Fill her hold for `days` at sea: victuals for her whole complement, powder and shot for every gun.
pub fn victual(craft: &mut Craft, layout: &Layout, class: &ShipClass, kinds: &Kinds, days: f32) -> Stores {
    let mut stores = Stores::default();
    let cells = hold_cells(craft, layout);
    // How full each cell is, and of what.
    let mut full: HashMap<Pos, (Goods, f32)> = HashMap::new();
    for (k, w) in WARES.iter().enumerate() {
        // The vessels to stow, every one of them full: how much is in each, and the ball in a shot locker.
        let mut vessels: Vec<(f32, f32)> = Vec::new();
        match w.goods {
            Goods::Shot => {
                for (b, n) in batteries(class, layout) {
                    vessels.extend(split((n * ROUNDS_A_GUN) as f32, w.holds).map(|n| (n, b.pounds())));
                }
            }
            Goods::Powder => {
                let lb: f32 = batteries(class, layout).map(|(b, n)| (n * ROUNDS_A_GUN) as f32 * charge(b)).sum();
                vessels.extend(split(lb, w.holds).map(|n| (n, 0.0)));
            }
            _ => vessels.extend(split(w.a_day() * class.max_crew as f32 * days, w.holds).map(|n| (n, 0.0))),
        }
        let s = w.stowed;
        let bulk = 1.0 / s.to_a_cell as f32;
        let along = |p: &Pos| (p.y - layout.bow_y) as f32 / (layout.length - 1).max(1) as f32;
        // Its own part of the hold, tier by tier, and then wherever there is room.
        let (mut berth, mut rest): (Vec<Pos>, Vec<Pos>) = cells.iter().copied().partition(|p| (s.from..=s.to).contains(&along(p)));
        if s.high {
            berth.sort_by_key(|p| -p.z);
        }
        berth.append(&mut rest);
        let room = |full: &HashMap<Pos, (Goods, f32)>, p: &Pos| full.get(p).map_or(true, |&(g, n)| g == w.goods && n + bulk < 1.01);
        let mut at = 0;
        for (n, (left, ball)) in vessels.into_iter().enumerate() {
            while at < berth.len() && !room(&full, &berth[at]) {
                at += 1;
            }
            // (A hold crammed full takes the rest on top.)
            let Some(&p) = berth.get(at).or_else(|| berth.get(n % berth.len().max(1))) else { break };
            full.entry(p).or_insert((w.goods, 0.0)).1 += bulk;
            let thing = craft.scene.things.spawn(kinds.wares[k], p);
            stores.casks.push(Cask { thing, goods: w.goods, holds: left, left, ball });
        }
    }
    let thing = craft.scene.things.spawn(kinds.scuttlebutt, layout.scuttlebutt);
    let a_day = AT_THE_BUTT * class.max_crew as f32;
    stores.scuttlebutt = Some(Cask { thing, goods: Goods::Water, holds: a_day, left: a_day, ball: 0.0 });
    stores
}

/// Her batteries, and how many guns of each found a place aboard.
fn batteries<'a>(class: &'a ShipClass, layout: &'a Layout) -> impl Iterator<Item = (&'a Battery, u32)> {
    class.guns.iter().enumerate().map(|(i, b)| (b, layout.guns.iter().filter(|g| g.battery == i).count() as u32))
}

/// So much in vessels of `holds` each, and what is over in a smaller one (a tenth or less of a
/// vessel over is found room for in the last).
fn split(total: f32, holds: f32) -> impl Iterator<Item = f32> {
    let n = if total < DREGS { 0 } else { (total / holds - 0.1).ceil().max(1.0) as usize };
    (0..n).map(move |i| if i + 1 < n { holds } else { total - holds * i as f32 })
}

/// The places in her hold a cask can stand, from the bottom tier up and the bow aft: all of it but
/// the hatchways, on the levels under the deck her people sleep on (a gunboat has only that one).
fn hold_cells(craft: &Craft, layout: &Layout) -> Vec<Pos> {
    let w = &craft.scene.world;
    let level = |z: i32| -> Vec<Pos> {
        let mut v = Vec::new();
        for y in layout.bow_y..=layout.stern_y {
            for x in 0..w.w {
                let p = Pos::new(x, y, z);
                if w.standable(p) && craft.in_hull(p) && !layout.hatches.contains(&(x, y)) {
                    v.push(p);
                }
            }
        }
        v
    };
    let below: Vec<Pos> = (layout.keel_z + 1..layout.berth_z).filter(|&z| layout.level_name(z) == "hold").flat_map(level).collect();
    if below.is_empty() { level(layout.berth_z) } else { below }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_are_marked_off_in_thousands() {
        assert_eq!((figure(20250.0), figure(999.6), figure(12.4), figure(0.5), figure(3.0)), ("20,250".into(), "1,000".into(), "12".into(), "0.5".into(), "3".into()));
    }

    #[test]
    fn what_is_split_among_casks_adds_up() {
        let v: Vec<f32> = split(900.0, 336.0).collect();
        assert_eq!(v.len(), 3);
        assert!((v.iter().sum::<f32>() - 900.0).abs() < 0.01 && v[0] == 336.0 && (v[2] - 228.0).abs() < 0.01);
        assert_eq!(split(672.0, 336.0).count(), 2, "no empty cask for a round number");
        assert_eq!(split(680.0, 336.0).last(), Some(344.0), "and none for a few pounds over");
        assert_eq!((split(5.0, 336.0).count(), split(0.0, 336.0).count()), (1, 0));
    }

    #[test]
    fn the_full_allowance_feeds_a_man_with_something_to_spare() {
        // A day awake makes a man one whole day's hunger (`NeedRates`); a third of it asleep, rather less.
        let a_day: f32 = WARES.iter().map(|w| w.a_day() * w.feeds).sum();
        assert!((1.2..1.45).contains(&a_day), "the allowance feeds {a_day:.2} of a day's hunger");
        // Two thirds of it is about what he needs, watch and watch, and no more.
        assert!((0.8..0.97).contains(&(a_day * 2.0 / 3.0)));
    }
}
