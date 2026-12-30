//! A ship in commission: her hull and rig (a [`Craft`]), her company, her
//! guns, and the orders she is under.
//!
//! Orders are a captain's, not a puppeteer's. You order a course; the
//! quartermaster at the wheel steers it (if he is there, and alive). You
//! order sail; the topmen set it, as fast as there are topmen to do it. You
//! beat to quarters; every man goes to his station along the decks and
//! ladders, and the guns are fought by whoever reached them.

use crate::about::{self, About};
use crate::bells::{self, Bell};
use crate::crew::{self, Person, Role};
use crate::data::ShipClass;
use crate::drill::{self, GunState, Store, DRILL, READY};
use crate::fall::{self, Splash};
use crate::hull::{self, GunSlot, Kinds, Layout};
use crate::mess::{self, Business, Mess};
use crate::mood::Event;
use crate::rigging::{self, Gave, Rigging};
use crate::signals::{self, Flying, Hoisting, Reading, Request};
use crate::squall::Coming;
use crate::stores::{self, Goods, Stores};
use crate::tidings::{self, Befell, Word};
use std::f32::consts::{PI, TAU};
use tachyon::ballistics::{elevation_for, Shot};
use tachyon::craft::Craft;
use tachyon::lang::Culture;
use tachyon::life::mind::{Goal, Routine, Task};
use tachyon::prelude::*;
use tachyon::sea::Sea;

/// How far off the wind (radians) she lies hove to, about five points (SAIL-10).
pub const HOVE_TO_ANGLE: f32 = 55.0 * PI / 180.0;
/// The most canvas she carries hove to: the topsails alone (SAIL-10).
pub const HOVE_TO_SAIL: f32 = 0.4;
/// The share of her mainsail a cutter keeps drawing hove to: it is let fly, luffing (SAIL-10).
pub const HOVE_TO_MAIN: f32 = 0.15;

/// How often (seconds) she counts what her men have lost for good, and looks to who has the wheel.
const STOCK_EVERY: f32 = 4.0;
/// A hand who is no topman, hauling with the rest, does this much of a topman's work on her canvas.
const ALL_HANDS: f32 = 0.1;
/// A quartermaster goes below for a sleep when he is this tired (0..1), and is called when he has slept it off
/// to this, or when the other is worn out (he would drop where he stands at 0.75).
const SLEEPY: f32 = 0.5;
const SLEPT: f32 = 0.1;
const WORN_OUT: f32 = 0.7;
/// Her heel is taken over about this many seconds: a few rolls.
const HEEL_SECS: f32 = 10.0;

#[inline]
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fire {
    /// Hold fire.
    Hold,
    /// Each gun fires when ready and her mark bears, on the roll.
    AtWill,
    /// Every loaded gun on one side, now (a ripple down her length).
    Broadside(i32),
}

#[derive(Clone, Debug)]
pub struct Orders {
    /// The course to steer (compass radians); None leaves the helm lashed.
    pub course: Option<f32>,
    /// Sail ordered: 0 furled .. 1 all plain sail.
    pub sail: f32,
    pub quarters: bool,
    pub fire: Fire,
    /// The ship the guns are to be laid on.
    pub target: Option<usize>,
    /// Cut us free of the ship we are fouled with: hands to the rails.
    pub cut_free: bool,
    /// Boarders away: the quarter bill's party crosses to the ship we are
    /// fouled with (turned off again, those across are called home).
    pub boarders_away: bool,
    /// Heave her to: the foretopsail laid aback against the main and her head held about five
    /// points off the wind, so that she lies nearly still (SAIL-10).
    pub heave_to: bool,
    /// Put her about, by the bow or by the stern (SAIL-08, SAIL-09, `about`): taken up at once, or dropped if she
    /// cannot; onto the course ordered if it is on the other tack, else to lie there as she lies here.
    pub about: Option<about::Way>,
    /// A signal to make: a hand is found to bend it on and hoist it (SIG-02).
    pub signal: Option<Request>,
    /// Two thirds of everything to be served out to the people, from the next meal until it is countermanded;
    /// and the mainbrace to be spliced, once (LIF-08, `mess`).
    pub short_allowance: bool,
    pub mainbrace: bool,
}

/// Something that happened aboard, for the log.
#[derive(Clone, Debug)]
pub struct Note {
    pub text: String,
    pub urgent: bool,
}

pub struct Ship {
    pub id: usize,
    pub class: ShipClass,
    pub name: String,
    /// What her name means.
    pub meaning: String,
    pub faction: u16,
    pub craft: Craft,
    pub layout: Layout,
    pub kinds: Kinds,
    pub crew_kinds: Vec<(Role, KindId)>,
    pub people: Vec<Person>,
    pub guns: Vec<GunState>,
    pub orders: Orders,
    /// Canvas actually set, 0..1.
    pub set: f32,
    /// Her sails and spars, as things that strain and give (SAIL-12); what has given way aloft that
    /// the game has not yet told of.
    pub rigging: Rigging,
    pub gave: Vec<Gave>,
    /// The wind as she feels it (m/s), eased over a few seconds, and the load it puts on what she has
    /// set: 1 is as much as she can carry (`rigging::load`).
    pub felt: f32,
    pub press: f32,
    /// How far she heels (radians, + starboard side down) with the waves averaged out of it.
    pub heel: f32,
    /// Going about, while she is (SAIL-08, SAIL-09); what she has done of it, all told; and when she last
    /// missed stays (s of her clock), if she has not been about since.
    pub about: Option<About>,
    pub gone_about: about::Tally,
    /// Where she put her helm over the last time she went about: none if it came to nothing.
    pub turn: Option<about::Turn>,
    pub missed: Option<f64>,
    /// When she last had the ground under her (s of her clock).
    pub touched: Option<f64>,
    /// What the rest can see of it, for the game to tell of a ship in sight.
    pub seen: Vec<about::Seen>,
    /// The squall she has to reckon with, as far as her own lookouts have seen it coming (ENV-04).
    /// Set by the game every tick.
    pub coming: Option<Coming>,
    /// What is in her hold: victuals, water, powder and shot, cask by cask (SHP-11).
    pub stores: Stores,
    /// Her people's meals: the one that is on, and the next (LIF-05).
    pub mess: Mess,
    /// Her half-hour glass and her bell: how they stand (LIF-02).
    pub bell: Bell,
    /// Word of the hurt and the dead that is going round among her people; and what befell men of other
    /// ships who are aboard her, for the game to take home to theirs (`tidings`).
    pub word: Vec<Word>,
    pub abroad: Vec<((usize, usize), Befell)>,
    pub struck: bool,
    /// Guns waiting to fire in a ripple: (gun, seconds).
    pub ripple: Vec<(usize, f32)>,
    /// The captain is the player.
    pub player: bool,
    pub notes: Vec<Note>,
    pub rng: Rng,
    /// Seconds until the boarding bill next looks at the deck (`melee::turn_out`).
    pub turnout_cool: f32,
    /// Seconds until the ship next counts what her men have lost for good (`take_stock`).
    pub stock_cool: f32,
    /// The mark her gun captains were last told to lay on (GUN-15).
    pub told: Option<usize>,
    /// Fog or rain hides her mark from the guns: they are not laid, and hold their fire at will (ENV-22).
    /// Set by the game every tick.
    pub blind: bool,
    /// She is fouled with an enemy (`foul`): there is a boarding on, or soon will be. Set by the game every tick.
    pub fast: bool,
    /// She is fouled with a ship, friend or enemy, and cannot be worked. Set by the game every tick.
    pub fouled: bool,
    /// The signal locker: a signal asked for and not yet in hand, the one a hand is hoisting,
    /// the one flying, the hoists of other ships she is making out, and what she has made out
    /// (the last few: who made it, which number) (SIG-02, SIG-05).
    pub asked: Option<Request>,
    pub hoisting: Option<Hoisting>,
    pub flying: Option<Flying>,
    pub reading: Vec<Reading>,
    pub made_out: Vec<(usize, u8)>,
    /// Hoists she has made, to tell one from the next.
    pub hoists: u32,
    /// A signal that has just come down, for the log.
    pub lowered: Option<Flying>,
    /// How her guns reckon the range of the mark they are laid on, and the splashes of the
    /// last volley that her spotter has yet to call (GUN-20, SGT-18).
    pub judging: Option<Judging>,
    /// She was taken: by whom, and the men put aboard to sail her (BRD-09).
    pub prize: Option<Prize>,
    pub spotted: Vec<Splash>,
    rudder: f32,
    last_quarters: bool,
    /// The number of the watch that was last sent to its places (`bells::watch_at`); none yet.
    last_watch: Option<i64>,
    /// The tack she was on when hove to (+1: heading to starboard of the wind), while she is.
    hove_side: Option<f32>,
}

/// How a ship's guns reckon the range to the mark they are laid on (GUN-20): out by a lasting
/// fraction of it (`bias`, + long) until the fall of shot has been seen and called, then walked
/// onto her. It starts afresh with each new mark.
#[derive(Clone, Copy, Debug)]
pub struct Judging {
    pub target: usize,
    pub bias: f32,
    /// Volleys called since it was first reckoned.
    pub corrections: u32,
}

/// A ship taken (BRD-09): the ship that took her, and the men of the captor put aboard to sail her
/// (places in her roll, the prize master first), who are her people now and no longer foreign.
#[derive(Clone, Debug)]
pub struct Prize {
    pub captor: usize,
    pub crew: Vec<usize>,
    pub taken: f64,
}

/// How many hands are put aboard a prize: a tenth of her complement, three at the least, a dozen at the most.
pub fn prize_crew_size(class: &ShipClass) -> usize {
    (class.max_crew as usize / 10).clamp(3, 12)
}

/// What a ship's guns need to know about the mark: where she is, how she
/// moves, and how high her hull stands (sea space).
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub z: f32,
}

impl Ship {
    /// Fit out and man a ship of `class`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(id: usize, class: &ShipClass, culture: &Culture, faction: u16, x: f32, y: f32, heading: f32, seed: u64, cap: usize, player: bool) -> Ship {
        let mut rng = Rng::new(seed);
        let built = hull::build(class, x, y, heading, seed);
        let (mut craft, layout, kinds) = (built.craft, built.layout, built.kinds);
        let (name, meaning) = culture.ship(&mut rng);
        craft.name = name.clone();
        let store_kinds = stores::register(&mut craft.scene.things);
        let stores = stores::victual(&mut craft, &layout, class, &store_kinds, class.victual_days);
        let crew_kinds = crew::kinds(&mut craft.scene.things);
        let per_gun: Vec<usize> = layout.guns.iter().map(|g| hull::battery(class, g).crew()).collect();
        let mut people = crew::company(culture, class.max_crew as usize, layout.guns.len(), &per_gun, &mut rng);
        people.iter_mut().for_each(|p| p.books.0 = id);
        let guns = vec![GunState::default(); layout.guns.len()];
        let mut ship = Ship {
            id,
            class: class.clone(),
            name,
            meaning,
            faction,
            craft,
            layout,
            kinds,
            crew_kinds,
            people: Vec::new(),
            guns,
            orders: Orders { course: Some(heading), sail: 0.75, quarters: false, fire: Fire::Hold, target: None, cut_free: false, boarders_away: false, heave_to: false, about: None, signal: None, short_allowance: false, mainbrace: false },
            set: 0.75,
            rigging: Rigging::new(class, seed),
            gave: Vec::new(),
            felt: 0.0,
            press: 0.0,
            heel: 0.0,
            about: None,
            gone_about: about::Tally::default(),
            turn: None,
            missed: None,
            touched: None,
            seen: Vec::new(),
            coming: None,
            stores,
            mess: Mess::default(),
            bell: Bell::default(),
            word: Vec::new(),
            abroad: Vec::new(),
            struck: false,
            ripple: Vec::new(),
            player,
            notes: Vec::new(),
            rng,
            turnout_cool: 0.0,
            stock_cool: 0.0,
            told: None,
            blind: false,
            fast: false,
            fouled: false,
            asked: None,
            hoisting: None,
            flying: None,
            reading: Vec::new(),
            made_out: Vec::new(),
            hoists: 0,
            lowered: None,
            judging: None,
            prize: None,
            spotted: Vec::new(),
            rudder: 0.0,
            last_quarters: false,
            last_watch: None,
            hove_side: None,
        };
        // Embark the company, the men who matter on deck first.
        let order = |p: &Person| match p.role {
            Role::Captain => 0,
            Role::Lieutenant | Role::Midshipman => 1,
            Role::Helmsman | Role::Master | Role::Boatswain | Role::Surgeon | Role::Cook | Role::Purser => 2,
            Role::GunCaptain | Role::Gunner => 3,
            Role::Topman => 4,
            Role::Marine => 5,
            _ => 6,
        };
        let mut idx: Vec<usize> = (0..people.len()).collect();
        idx.sort_by_key(|&i| order(&people[i]));
        let mut used: Vec<Pos> = Vec::new();
        for (n, i) in idx.into_iter().enumerate() {
            if n >= cap {
                break;
            }
            let want = ship.station_of(&people[i], true).unwrap_or(ship.layout.captain);
            let Some(at) = ship.free_spot(want, &used) else { continue };
            used.push(at);
            let control = if player && people[i].role == Role::Captain { Control::Player } else { Control::Ai };
            crew::embark(&mut ship.craft.scene, &ship.crew_kinds, &mut people[i], at, control, faction);
        }
        ship.people = people;
        ship.craft.scene.clock = Clock::new(1.0, 10.0);
        ship.assign(false);
        ship
    }

    /// The nearest free standing place to `want` (within a few cells).
    fn free_spot(&self, want: Pos, used: &[Pos]) -> Option<Pos> {
        let w = &self.craft.scene.world;
        for r in 0..4 {
            for dy in -r..=r {
                for dx in -r..=r {
                    let p = want.offset(dx, dy, 0);
                    if w.standable(p) && !used.contains(&p) && !self.craft.scene.things.blocks_move(p) && self.craft.in_hull_or_deck(p) {
                        return Some(p);
                    }
                }
            }
        }
        // A crowded little ship: anywhere aboard there is room, deck first, then below.
        for z in (1..=self.layout.deck_z).rev() {
            for y in 0..w.h {
                for x in 0..w.w {
                    let p = Pos::new(x, y, z);
                    if w.standable(p) && !used.contains(&p) && !self.craft.scene.things.blocks_move(p) && self.craft.in_hull_or_deck(p) {
                        return Some(p);
                    }
                }
            }
        }
        None
    }

    pub fn captain(&self) -> &Person {
        &self.people[0]
    }

    /// The player's own creature (the captain), if the player commands her.
    pub fn you(&self) -> Option<ThingId> {
        if self.player { self.people[0].thing } else { None }
    }

    pub fn alive(&self, p: &Person) -> bool {
        if p.crossed.is_some() {
            return false;
        }
        match p.thing {
            Some(id) => self.craft.scene.life.get(id).is_some_and(|c| c.alive),
            None => true,
        }
    }

    pub fn able(&self, p: &Person) -> bool {
        if p.crossed.is_some() {
            return false;
        }
        match p.thing {
            Some(id) => self.craft.scene.life.get(id).is_some_and(|c| c.alive && !c.out),
            None => true,
        }
    }

    /// His pulse in beats a minute (`None` for the dead).
    pub fn pulse(&self, p: &Person) -> Option<u32> {
        match p.thing.and_then(|id| self.craft.scene.life.get(id)) {
            Some(c) if c.alive => Some(crew::pulse_bpm(c.needs.fatigue, c.caps.pain, c.caps.blood, c.caps.pumping)),
            Some(_) => None,
            None => Some(crew::pulse_bpm(0.2, 0.0, 1.0, 1.0)),
        }
    }

    pub fn pos_of(&self, p: &Person) -> Option<Pos> {
        p.thing.and_then(|id| self.craft.scene.things.get(id)).map(|t| t.pos())
    }

    /// Men fit for duty, and the dead.
    pub fn muster(&self) -> (usize, usize, usize) {
        let mut fit = 0;
        let mut hurt = 0;
        let mut dead = 0;
        for p in self.people.iter().filter(|p| p.crossed.is_none()) {
            match p.thing.and_then(|id| self.craft.scene.life.get(id)) {
                Some(c) if !c.alive => dead += 1,
                Some(c) if c.out || c.caps.moving < 0.5 || c.body.bleeding() > 0.0 => hurt += 1,
                _ => fit += 1,
            }
        }
        (fit, hurt, dead)
    }

    /// Where a man should be: at quarters, or about the ship in his watch.
    pub fn station_of(&self, p: &Person, quarters: bool) -> Option<Pos> {
        let l = &self.layout;
        let ix = |v: &Vec<Pos>, k: usize| if v.is_empty() { None } else { Some(v[k % v.len()]) };
        let k = self.people.iter().position(|q| q.thing == p.thing && q.given == p.given).unwrap_or(0);
        match p.role {
            Role::Captain => Some(l.captain),
            Role::Lieutenant | Role::Midshipman => ix(&l.officers, k),
            Role::Helmsman => Some(if k % 2 == 1 || !quarters { l.helm } else { l.helm.offset(0, 1, 0) }),
            Role::GunCaptain | Role::Gunner if quarters => {
                let (g, n) = p.gun?;
                let slot = l.guns.get(g)?;
                Some(slot.crew.get(n).copied().unwrap_or(slot.crew.first().copied().unwrap_or(slot.pos)))
            }
            Role::Topman => ix(&l.topmen, k),
            Role::Master => ix(&l.officers, k),
            Role::Boatswain => ix(&l.topmen, k),
            Role::Surgeon => self.room_post("cockpit", 0).or_else(|| ix(&l.waist, k)),
            Role::Cook => self.room_post("galley", 0).or_else(|| ix(&l.waist, k)),
            Role::Purser => self.room_post(if quarters { "cockpit" } else { "wardroom" }, 1).or_else(|| ix(&l.waist, k)),
            Role::Marine if quarters => ix(&l.marines, k),
            _ => ix(&l.waist, k),
        }
    }

    /// A standing place in a named room (the nearest the room's middle, the
    /// `k`th of them), if she has the room and it has floor to stand on.
    pub fn room_post(&self, name: &str, k: usize) -> Option<Pos> {
        let r = self.layout.room(name)?;
        let w = &self.craft.scene.world;
        let (cx, cy) = ((r.x0 + r.x1) / 2, (r.y0 + r.y1) / 2);
        let mut cells: Vec<Pos> = Vec::new();
        for y in r.y0..=r.y1 {
            for x in r.x0..=r.x1 {
                let p = Pos::new(x, y, r.z);
                if w.standable(p) {
                    cells.push(p);
                }
            }
        }
        cells.sort_by_key(|p| (p.x - cx).abs() + (p.y - cy).abs());
        cells.get(k % cells.len().max(1)).copied()
    }

    /// Whether it is the starboard watch that has the deck now, or the larboard: by the watch bill
    /// ([`crew::starboard_has_the_deck`]), but while a meal is on the one that is not at table.
    pub fn starboard_on_deck(&self) -> bool {
        self.mess.at_table().map_or_else(|| crew::starboard_has_the_deck(self.craft.scene.clock.seconds()), |m| !m.starboard)
    }

    /// Send everyone to their places: stations at quarters; otherwise the
    /// watch on deck about the ship, the watch below in their hammocks. While a
    /// meal is on (`mess`) the watch whose turn it is goes to table, and the other has the deck.
    pub fn assign(&mut self, quarters: bool) {
        let meal = self.mess.at_table().filter(|_| !quarters);
        let (dining, seats) = (meal.is_some(), meal.map_or(Vec::new(), |m| m.seats.clone()));
        let deck = self.starboard_on_deck();
        let mut berth = 0usize;
        for i in 0..self.people.len() {
            let p = self.people[i].clone();
            let Some(id) = p.thing else { continue };
            if p.home.is_some() || p.crossed.is_some() || p.boarding || p.fray.engaged || p.fray.turned_out {
                continue;
            }
            if self.player && p.role == Role::Captain {
                continue;
            }
            // (A man at the braces is not called away till she is about: then everybody is sent where he should be.)
            if p.errand.as_ref().is_some_and(|e| e.on == Business::Braces) {
                if let Some(a) = self.about.as_mut() {
                    a.wanted_elsewhere = true;
                    continue;
                }
            }
            self.people[i].errand = None;
            let seat = seats.get(i).copied().flatten();
            let on_deck = quarters || p.role.always_on_deck() || (dining && p.role == Role::Cook) || p.starboard_watch == deck;
            let task = if let Some(at) = seat {
                Task::Stay { at }
            } else if on_deck {
                match self.station_of(&p, quarters) {
                    Some(at) if quarters => Task::Stay { at },
                    Some(at) => Task::Work { at, radius: 1 },
                    None => continue,
                }
            } else {
                let at = self.layout.berths.get(berth % self.layout.berths.len().max(1)).copied();
                berth += 1;
                Task::Sleep { at }
            };
            if let Some(c) = self.craft.scene.life.get_mut(id) {
                c.mind.routine = Routine::new().with(0.0, 24.0, task);
                c.mind.next_plan = 0;
                c.mind.next_think = 0;
                c.mind.path.clear();
                c.mind.goal = Goal::Idle(0);
                if quarters || seat.is_some() {
                    c.mind.asleep = false;
                }
            }
        }
        // Lower-deck ports are opened for action and shut at sea.
        for g in &self.layout.guns {
            if !g.weather {
                let t = if quarters { Tile::Floor } else { Tile::Wall };
                let m = self.craft.scene.world.mats.id(if quarters { "deal" } else { "oak" });
                self.craft.scene.world.set_tile(g.port, t, m);
            }
        }
    }

    /// Send up to `n` hands to the rail at `rail` to cut her free of a ship
    /// she is fouled with: bosun's mates and idlers first, gun crews last
    /// (nearest the rail first among equals). Returns their places in
    /// `people`; they walk there as the decks and ladders allow.
    pub fn send_cutters(&mut self, rail: Pos, n: usize) -> Vec<usize> {
        let rank = |r: Role| match r {
            Role::BosunsMate | Role::Boatswain => 0,
            Role::Waister => 1,
            Role::Topman | Role::Carpenter => 2,
            Role::Marine => 3,
            Role::Boy => 4,
            Role::Gunner => 5,
            Role::GunCaptain => 6,
            _ => 99,
        };
        let mut cand: Vec<(i32, i32, usize)> = Vec::new();
        for (i, p) in self.people.iter().enumerate() {
            if rank(p.role) >= 99 || !self.able(p) || p.boarding || p.home.is_some() || p.fray.engaged {
                continue;
            }
            let Some(q) = self.pos_of(p) else { continue };
            cand.push((rank(p.role), q.dist2d(rail) + 8 * (q.z - rail.z).abs(), i));
        }
        cand.sort();
        let hands: Vec<usize> = cand.into_iter().take(n).map(|c| c.2).collect();
        self.send_to(&hands, rail);
        hands
    }

    /// Walk these men (places in `people`) to `rail` and have them work there.
    pub fn send_to(&mut self, hands: &[usize], rail: Pos) {
        for &i in hands {
            self.people[i].errand = None;
            if let Some(id) = self.people[i].thing {
                if let Some(c) = self.craft.scene.life.get_mut(id) {
                    c.mind.routine = Routine::new().with(0.0, 24.0, Task::Work { at: rail, radius: 1 });
                    c.mind.next_plan = 0;
                    c.mind.next_think = 0;
                    c.mind.path.clear();
                    c.mind.goal = Goal::Idle(0);
                    c.mind.asleep = false;
                }
            }
        }
    }

    /// The work these hands do in `dt` seconds at the rail (man-seconds of
    /// axe and knife on lashings and grapnels): only men who have reached
    /// the rail and are able to work count; strength, fatigue and
    /// seamanship tell.
    pub fn cut_work(&self, hands: &[usize], rail: Pos, dt: f32) -> f32 {
        let mut w = 0.0;
        for &i in hands {
            let p = &self.people[i];
            if !self.able(p) {
                continue;
            }
            let there = match self.pos_of(p) {
                Some(q) => q.z == rail.z && q.dist2d(rail) <= 2,
                None => true,
            };
            if there {
                let (strength, fatigue) = self.physique(p);
                w += (0.4 + 0.6 * strength) * (1.0 - 0.4 * fatigue) * (0.6 + 0.8 * p.skill("seamanship")) * dt;
            }
        }
        w
    }

    /// The cutting is done (or called off): everyone back to his station.
    pub fn release_hands(&mut self) {
        self.assign(self.orders.quarters);
    }

    /// Is this man where his job is (within reach of it)?
    fn at_post(&self, p: &Person, post: Pos) -> bool {
        match self.pos_of(p) {
            Some(q) => q.z == post.z && q.dist2d(post) <= 1,
            None => true, // not embarked: counted as doing his duty below
        }
    }

    /// A man who has lost a hand, a foot or an eye has lost it for good: his
    /// skills are re-weighed once, and the log says so (BOD-12).
    pub fn take_stock(&mut self) {
        let sp = match self.craft.scene.life.find_species("human") {
            Some(s) => s as usize,
            None => return,
        };
        let plan = self.craft.scene.life.species[sp].plan.clone();
        for i in 0..self.people.len() {
            let Some(c) = self.people[i].thing.and_then(|id| self.craft.scene.life.get(id)) else { continue };
            let now = crew::losses_of(&c.body, &plan);
            if !now.any() || now == self.people[i].lost {
                continue;
            }
            let was = self.people[i].lost;
            self.people[i].lose(now);
            let p = &self.people[i];
            let what = if p.lost.hands > was.hands { "a hand" } else if p.lost.feet > was.feet { "a foot" } else if p.lost.eyes > was.eyes { "an eye" } else { continue };
            let text = format!("{} has lost {what} for good.", p.name());
            self.note(text, false);
        }
    }

    /// The two quartermasters have the wheel between them day and night (LIF-01), and sleep turn about: when
    /// one of them is tired he goes below, so long as the other is awake by the wheel, and comes back to it
    /// when he has slept, when the other can do no more, or when there is nobody awake there. While one sleeps
    /// the other does not stir from it. (At quarters both are at it; and if one is lost, the other sleeps
    /// where he stands.)
    fn share_the_wheel(&mut self) {
        struct Mate {
            i: usize,
            tired: f32,
            /// He has been sent below for his sleep; he is asleep, wherever he is.
            sent: bool,
            sleeps: bool,
            /// He is awake and within a step or two of the wheel; he has been told to stay at it.
            has_it: bool,
            stays: bool,
        }
        if self.orders.quarters {
            return;
        }
        let (life, helm, hour) = (&self.craft.scene.life, self.layout.helm, self.craft.scene.clock.hour() as f32);
        let mate = |i: usize| {
            let p = &self.people[i];
            let c = p.thing.filter(|_| p.role == Role::Helmsman && mess::free(p)).and_then(|id| life.get(id)).filter(|c| c.alive && !c.out)?;
            let sent = p.errand.as_ref().is_some_and(|e| e.on == Business::Sleep);
            let near = self.pos_of(p).is_some_and(|at| at.z == helm.z && at.dist2d(helm) <= 3);
            let stays = matches!(c.mind.routine.now(hour), Some(Task::Stay { .. }));
            Some(Mate { i, tired: c.needs.fatigue, sent, sleeps: c.mind.asleep, has_it: near && !sent && !c.mind.asleep, stays })
        };
        let mates: Vec<Mate> = (0..self.people.len()).filter_map(mate).collect();
        let mut at_it: Vec<&Mate> = mates.iter().filter(|m| m.has_it).collect();
        at_it.sort_by(|a, b| b.tired.total_cmp(&a.tired));
        let rests = mates.iter().find(|m| m.sent);
        match (at_it.as_slice(), rests) {
            ([], Some(rests)) => mess::go_back(self, rests.i),
            ([alone, ..], Some(rests)) if rests.tired <= SLEPT || alone.tired >= WORN_OUT => mess::go_back(self, rests.i),
            ([tired, _, ..], None) if tired.tired > SLEEPY => mess::send(self, tired.i, Task::Sleep { at: self.layout.berths.last().copied() }, Business::Sleep),
            ([alone], _) if !alone.stays && mates.iter().any(|m| m.sent || m.sleeps) => mess::set_about(self, alone.i, Routine::new().with(0.0, 24.0, Task::Stay { at: helm })),
            _ => {}
        }
    }

    pub(crate) fn physique(&self, p: &Person) -> (f32, f32) {
        match p.thing.and_then(|id| self.craft.scene.life.get(id)) {
            Some(c) => (0.45 * c.caps.grasp + 0.35 * c.caps.grasp.min(c.caps.moving) + 0.2 * c.caps.moving, c.needs.fatigue),
            None => (1.0, 0.2),
        }
    }

    fn note(&mut self, text: impl Into<String>, urgent: bool) {
        self.notes.push(Note { text: text.into(), urgent });
    }

    /// Who bends on and hoists a signal: a midshipman for choice, else a
    /// lieutenant, the master, the boatswain, his mates, a waister or a boy,
    /// the better seaman first; never the captain, a man at the guns, in a
    /// fight or on loan from another ship (SIG-02). Place in `people`.
    pub fn signal_hand(&self) -> Option<usize> {
        let rank = |r: Role| match r {
            Role::Midshipman => 0,
            Role::Lieutenant => 1,
            Role::Master => 2,
            Role::Boatswain => 3,
            Role::BosunsMate => 4,
            Role::Waister => 5,
            Role::Boy => 6,
            _ => 99,
        };
        (0..self.people.len())
            .filter(|&i| {
                let p = &self.people[i];
                rank(p.role) < 99 && p.gun.is_none() && !p.boarding && !p.fray.engaged && !p.fray.turned_out && p.home.is_none() && self.able(p)
            })
            .min_by(|&a, &b| rank(self.people[a].role).cmp(&rank(self.people[b].role)).then(self.people[b].skill("seamanship").total_cmp(&self.people[a].skill("seamanship"))))
    }

    /// The best lookout she has aboard, 0..1: the man who reads another
    /// ship's flags for her (SIG-05).
    pub fn best_lookout(&self) -> f32 {
        self.people.iter().filter(|p| self.able(p)).map(|p| p.skill("lookout")).fold(0.0, f32::max)
    }

    /// The signal locker. A signal asked for is given to a hand, who bends
    /// on the flags and runs them up in eight to twenty seconds by his
    /// seamanship (slower for a man afraid); if he falls the next man begins
    /// it again from the start. What flies comes down when its time is up.
    /// (SIG-02)
    fn signal_work(&mut self, dt: f32) {
        if let Some(f) = &mut self.flying {
            f.age += dt;
            if f.age >= f.lower_at {
                self.lowered = self.flying.take();
            }
        }
        if self.struck {
            // She has hauled down her colours and her flags with them.
            self.hoisting = None;
            self.asked = None;
            self.flying = None;
            self.orders.signal = None;
            return;
        }
        if let Some(r) = self.orders.signal.take() {
            // A newer signal replaces one still being bent on.
            self.hoisting = None;
            self.asked = Some(r);
        }
        if let Some(h) = self.hoisting {
            if !self.people.get(h.hand).is_some_and(|p| self.able(p)) {
                self.hoisting = None;
                self.asked = Some(h.request);
            }
        }
        if self.hoisting.is_none() {
            if let Some(r) = self.asked {
                if let Some(hand) = self.signal_hand() {
                    let p = &self.people[hand];
                    let left = signals::hoist_seconds(p.skill("seamanship") * (1.0 - 0.5 * crew::flinch(p)));
                    let text = format!("{} bends on the flags: {}.", p.name(), signals::words(r.number));
                    self.asked = None;
                    self.hoisting = Some(Hoisting { request: r, hand, left });
                    if !r.reply {
                        self.note(text, false);
                    }
                }
            }
        }
        if let Some(h) = &mut self.hoisting {
            h.left -= dt;
            if h.left <= 0.0 {
                let request = h.request;
                self.hoisting = None;
                self.hoists += 1;
                self.flying = Some(Flying { request, id: self.hoists, age: 0.0, lower_at: signals::FLY_SECONDS, read_by: Vec::new(), answered: Vec::new() });
                if !request.reply {
                    self.note(format!("{} is flying.", signals::words(request.number)), false);
                }
            }
        }
    }

    /// One tick of command, crew and guns (`dt` seconds). Returns the shot
    /// she fires. `mark` describes the ship her guns are laid on.
    pub fn step(&mut self, dt: f32, sea: &Sea, wind: (f32, f32), mark: Option<Mark>) -> Vec<Shot> {
        let mut fired = Vec::new();
        if self.craft.state == tachyon::craft::Floating::Foundered {
            return fired;
        }
        // The glass is turned and the bell struck (LIF-02). Quarters: send them to their stations when
        // the order changes, and change the watch as it ends. Meals: they are called to table, and from it
        // (LIF-05).
        bells::step(self);
        let watch = Some(bells::watch_at(self.craft.scene.clock.seconds()).0);
        let drum = self.orders.quarters != self.last_quarters;
        if drum {
            self.note(if self.orders.quarters { "The drum beats to quarters." } else { "Stand down from quarters." }, false);
        }
        let called = mess::step(self, dt);
        if drum || called || (!self.orders.quarters && watch != self.last_watch) {
            self.assign(self.orders.quarters);
            self.last_quarters = self.orders.quarters;
            self.last_watch = watch;
        }

        self.stock_cool -= dt;
        if self.stock_cool <= 0.0 {
            self.stock_cool = STOCK_EVERY;
            self.take_stock();
            self.share_the_wheel();
        }
        self.hear_orders(dt);
        self.settle_nerves(dt);
        tidings::step(self);
        self.signal_work(dt);
        about::step(self, dt, sea, wind);
        self.steer(dt, wind);
        self.make_sail(dt, wind);
        self.heel += (self.craft.roll - self.heel) * (dt / HEEL_SECS).min(1.0);
        if self.orders.quarters {
            self.drill(dt, mark);
        }
        self.fire(dt, sea, mark, &mut fired);
        if !fired.is_empty() {
            // The sound of their own guns does her people good.
            self.appraise(Event::Broadside, 2.0 * fired.len() as f32 / self.guns.len() as f32);
        }
        fired
    }

    /// Something happens that all her own people take in, each by his character (PSY-04): not the dead,
    /// nor men of another ship who are aboard her.
    pub fn appraise(&mut self, event: Event, weight: f32) {
        self.appraise_who(event, weight, |_, _| true);
    }

    /// The same, but only for those of them who `know` of it.
    pub fn appraise_who(&mut self, event: Event, weight: f32, know: impl Fn(&Ship, &Person) -> bool) {
        for i in 0..self.people.len() {
            let p = &self.people[i];
            if p.home.is_none() && self.alive(p) && know(self, p) {
                self.people[i].appraise(event, weight);
            }
        }
    }

    /// Can a man see what goes on outside her? From the open deck he can, and from the guns, through her
    /// ports; not from the decks under them, nor in his sleep. (One who is not embarked is where the drill
    /// takes him to be: at quarters, at his gun if he has one, and otherwise below.)
    pub fn sees_out(&self, p: &Person) -> bool {
        let Some(id) = p.thing else { return self.orders.quarters && p.gun.is_some() };
        let guns = self.layout.guns.iter().map(|g| g.pos.z).min().unwrap_or(self.layout.deck_z);
        let eyes = self.craft.scene.life.get(id).is_some_and(|c| !c.out && !c.mind.asleep && c.caps.sight > 0.0);
        eyes && self.pos_of(p).is_some_and(|at| at.z >= guns)
    }

    /// A report of `loud` at sea-space (`x`, `y`) frightens her men within
    /// [`crew::FEAR_RANGE`] of it, the braver the less (PSY-02). Distance is
    /// taken to the near side of her, a quarter of her length from her middle.
    pub fn hear_bang(&mut self, x: f32, y: f32, loud: f32) {
        let d = ((self.craft.x - x).hypot(self.craft.y - y) - 0.25 * self.craft.length).max(0.0);
        let weight = crew::reaches(d, loud);
        if weight <= 0.0 {
            return;
        }
        for p in self.people.iter_mut().filter(|p| p.crossed.is_none()) {
            p.appraise(Event::Gunfire, weight);
        }
    }

    /// What her people feel fades: their fear as the guns fall quiet, and the rest in its own time (PSY-03).
    fn settle_nerves(&mut self, dt: f32) {
        for p in self.people.iter_mut() {
            p.settle(dt);
        }
    }

    /// Her people's average fear (0..1), the ones still on their feet.
    pub fn dread(&self) -> f32 {
        let (mut sum, mut n) = (0.0, 0);
        for p in self.people.iter().filter(|p| self.able(p)) {
            sum += p.fear();
            n += 1;
        }
        sum / n.max(1) as f32
    }

    /// A new mark named is heard by each gun captain in his own time (GUN-15):
    /// six seconds and up to twenty-six more the less he knows his laying.
    fn hear_orders(&mut self, dt: f32) {
        if self.orders.target != self.told {
            self.told = self.orders.target;
            if self.told.is_some() {
                for g in 0..self.guns.len() {
                    let skill = self.gun_captain(g).map(|i| self.people[i].skill("gunlaying")).unwrap_or(0.0);
                    self.guns[g].heed = drill::heed_time(skill);
                }
            }
        }
        for g in &mut self.guns {
            g.heed = (g.heed - dt).max(0.0);
        }
    }

    /// Who commands this gun now: its captain if he can still work, else the
    /// lowest-numbered man of her crew who can (place in `people`).
    pub fn gun_captain(&self, g: usize) -> Option<usize> {
        (0..self.people.len())
            .filter(|&i| self.people[i].gun.is_some_and(|(gg, _)| gg == g) && self.able(&self.people[i]))
            .min_by_key(|&i| self.people[i].gun.map(|x| x.1).unwrap_or(99))
    }

    /// The quartermaster steers the ordered course from the wheel.
    fn steer(&mut self, dt: f32, wind: (f32, f32)) {
        let helm = self.layout.helm;
        let wheel = self.people.iter().find(|p| p.role == Role::Helmsman && self.able(p) && self.at_post(p, helm)).cloned();
        // Hove to, the quartermaster keeps her head a set angle off the wind on
        // the tack she was on; the foretopsail laid aback pushes it off and the
        // helm brings it up again, so that she lies nearly still.
        let course = if self.orders.heave_to {
            let from_wind = wind.0.atan2(-wind.1) + PI;
            let side = *self.hove_side.get_or_insert(if wrap(self.craft.heading - from_wind) >= 0.0 { 1.0 } else { -1.0 });
            Some((from_wind + side * HOVE_TO_ANGLE).rem_euclid(TAU))
        } else {
            self.hove_side = None;
            self.orders.course
        };
        let Some(course) = course else {
            self.craft.helm(self.rudder);
            return;
        };
        match wheel {
            Some(q) => {
                let err = wrap(course - self.craft.heading);
                let skill = q.skill("helm");
                // (Going about, he puts the helm where he is told.)
                let want = about::helm(self, wind).unwrap_or((1.3 * err - (3.0 + 2.0 * skill) * self.craft.yaw_rate).clamp(-0.6, 0.6));
                // A green hand puts the helm over late and in jerks.
                let rate = (0.4 + skill) * dt;
                self.rudder += (want - self.rudder).clamp(-rate, rate);
            }
            None => {
                // Nobody at the wheel: she steers herself, badly.
                self.rudder *= 1.0 - 0.1 * dt;
            }
        }
        self.craft.helm(self.rudder);
    }

    /// The sail she is under orders to carry, 0..1: what was called for, and no more than topsails hove to.
    pub fn ordered_sail(&self) -> f32 {
        if self.orders.heave_to { self.orders.sail.min(HOVE_TO_SAIL) } else { self.orders.sail }
    }

    /// Topmen set and take in canvas; the bosun trims the yards to the wind; and what is set strains
    /// at it, and gives if there is too much of it (SAIL-12).
    fn make_sail(&mut self, dt: f32, wind: (f32, f32)) {
        let mut topwork = 0.0;
        for p in &self.people {
            if p.role == Role::Topman && self.able(p) {
                topwork += 0.5 + p.skill("topwork");
            }
        }
        let need = (self.class.max_crew as f32 * 0.18).max(4.0);
        // Where the topmen are too few (a cutter may have none told off, or they are down), all hands
        // haul: slower than topmen, but her canvas is worked.
        if topwork < 0.5 * need {
            let others = self.people.iter().filter(|p| p.role != Role::Topman && self.able(p)).count();
            topwork = topwork.max((ALL_HANDS * others as f32).min(0.5 * need));
        }
        // A full company sets her whole plan in about half a minute.
        let hands = (topwork / need).min(1.5);
        let rate = hands / 30.0;
        let d = self.ordered_sail() - self.set;
        // It comes in quicker than it is set, but not with more wind in it than she can carry: then it
        // is hard as a board and is fought in, the slower the harder it blows. The time to shorten sail
        // is before the squall strikes.
        let fight = self.press.max(1.0).powi(2);
        self.set += d.clamp(-rate * dt * 1.5 / fight, rate * dt);
        let set = self.set;
        let (fwd, stb) = self.craft.axes();
        let (ax, ay) = (wind.0 - self.craft.vx, wind.1 - self.craft.vy);
        let m = ax.hypot(ay).max(1e-3);
        let (nx, ny) = (ax / m + fwd.0, ay / m + fwd.1);
        let mut a = (-(nx * fwd.0 + ny * fwd.1)).atan2(nx * stb.0 + ny * stb.1);
        if a > PI / 2.0 {
            a -= PI;
        } else if a <= -PI / 2.0 {
            a += PI;
        }
        let square = if a >= 0.0 { a.clamp(0.95, PI / 2.0) } else { a.clamp(-PI / 2.0, -0.95) };
        // Fore-and-aft sails sheeted to the wind on the lee side.
        let rel = wrap(ay.atan2(ax) - (fwd.1.atan2(fwd.0)));
        let sheet = ((PI - rel.abs().min(PI)) * 0.5).clamp(0.1, 1.45) * if rel > 0.0 { -1.0 } else { 1.0 };
        // Going about, the yards are where the hands have hauled them, and her head sheets fly or are held aback.
        let off = wrap((-(ax * stb.0 + ay * stb.1)).atan2(-(ax * fwd.0 + ay * fwd.1)));
        let (head, after) = about::brace(self, square, m, off, dt).unwrap_or((square, square));
        let sheets = about::sheets(self, wind);
        let heave = self.orders.heave_to;
        let backed = if self.class.rig() == crate::data::Rig::Cutter { "jib" } else { "fore" };
        for f in self.craft.foils.iter_mut().filter(|f| f.medium == tachyon::craft::Medium::Air) {
            f.set = set;
            match f.name.as_str() {
                "fore" => f.angle = head,
                "main" | "mizzen" => f.angle = after,
                "jib" => (f.angle, f.set) = (sheets.jib_at.unwrap_or(sheet), set * sheets.jib),
                _ => (f.angle, f.set) = (sheets.spanker_at.unwrap_or(sheet), set * sheets.spanker),
            }
            // Hove to: the headsails and the spanker come in (a cutter keeps her main).
            if heave && self.class.rig() != crate::data::Rig::Cutter && !matches!(f.name.as_str(), "fore" | "main" | "mizzen") {
                f.set = 0.0;
            }
            // Hove to: the foretopsail (a cutter's jib) is laid aback against the rest.
            if heave && f.name == backed {
                f.angle = -f.angle;
                f.set = set * 0.6;
            }
            // Hove to, a cutter spills her main (it lies luffing, drawing little) and lies to the backed jib.
            if heave && self.class.rig() == crate::data::Rig::Cutter && f.name == "mainsail" {
                f.set = set * HOVE_TO_MAIN;
            }
        }
        // The strain of it aloft: canvas splits and spars go, and what is left draws.
        self.felt += (m - self.felt) * (dt / 4.0).min(1.0);
        self.press += (rigging::load(set, m) - self.press) * (dt / 2.0).min(1.0);
        let foils = &self.craft.foils;
        let gave = self.rigging.work(|name| foils.iter().find(|f| f.name == name).map_or(0.0, |f| f.set), m, hands, dt);
        self.gave.extend(gave);
        for f in self.craft.foils.iter_mut().filter(|f| f.medium == tachyon::craft::Medium::Air) {
            f.set *= self.rigging.share(&f.name);
        }
        // The wreck of a spar tows alongside until it is cut away.
        self.craft.fouling = self.rigging.drags();
    }

    /// The gun crews at work.
    fn drill(&mut self, dt: f32, mark: Option<Mark>) {
        let place = self.craft.placement();
        for g in 0..self.guns.len() {
            // Her captain has not yet understood which mark he was named: she keeps her lay (GUN-15).
            let mark = if self.guns[g].heed > 0.0 { None } else { mark };
            if self.guns[g].disabled || self.guns[g].step >= READY {
                // A ready gun is relaid if her mark has moved on.
                if self.guns[g].step >= READY {
                    if let Some(m) = mark {
                        let (train, range) = self.bearing_to(g, &place, m);
                        let off = (train - self.guns[g].train).abs() > 0.05 || (range - self.guns[g].judged).abs() > 0.15 * range;
                        if self.layout.guns[g].arc.contains(train) && off {
                            self.guns[g].step = READY - 1;
                            self.guns[g].done = 0.0;
                        }
                    }
                }
                continue;
            }
            // There is nothing to lay on while fog or rain hides her mark: she waits, loaded and run out.
            if self.blind && self.guns[g].step == READY - 1 {
                self.guns[g].waiting = "her mark is hidden";
                continue;
            }
            let slot = self.layout.guns[g].clone();
            let step = &DRILL[self.guns[g].step];
            // The crew of this gun who are at it.
            let crew: Vec<usize> = (0..self.people.len())
                .filter(|&i| self.people[i].gun.is_some_and(|(gg, _)| gg == g) && self.able(&self.people[i]))
                .filter(|&i| {
                    let post = self.station_of(&self.people[i], true).unwrap_or(slot.pos);
                    self.at_post(&self.people[i], post)
                })
                .collect();
            if crew.is_empty() {
                self.guns[g].waiting = "no crew at her";
                continue;
            }
            // Powder comes from the barrels in the magazine and shot from the lockers in the hold (SHP-11).
            if let Some(store) = step.takes.filter(|_| self.guns[g].done == 0.0) {
                let b = hull::battery(&self.class, &slot);
                let has = if store == Store::Powder { self.stores.left(Goods::Powder) > 0.99 * stores::charge(b) } else { self.stores.balls(b.pounds()) > 0 };
                if !has {
                    self.guns[g].waiting = if store == Store::Powder { "no powder" } else { "no shot" };
                    continue;
                }
            }
            self.guns[g].waiting = "";
            // The man whose job it is, or whoever is nearest to doing it.
            let own = crew.iter().copied().find(|&i| self.people[i].gun.unwrap().1 == step.station);
            let who = own.unwrap_or_else(|| *crew.iter().min_by_key(|&&i| (self.people[i].gun.unwrap().1 as i32 - step.station as i32).abs()).unwrap());
            if self.guns[g].by != Some(who) || self.guns[g].needs <= 0.0 {
                let p = &self.people[who];
                let (phys, fat) = self.physique(p);
                let b = hull::battery(&self.class, &slot);
                self.guns[g].needs = drill::step_time(step, p.skill(step.skill) * (1.0 - 0.5 * crew::flinch(p)), fat, phys, b.ball_kg(), b.gun_kg(), crew.len(), own.is_some());
                self.guns[g].by = Some(who);
            }
            self.guns[g].done += dt;
            if self.guns[g].done >= self.guns[g].needs {
                let (b, things) = (hull::battery(&self.class, &slot), &mut self.craft.scene.things);
                match step.takes {
                    Some(Store::Powder) => {
                        self.stores.draw(things, Goods::Powder, stores::charge(b));
                    }
                    Some(Store::Shot) => {
                        self.stores.ball(things, b.pounds());
                    }
                    None => {}
                }
                if self.guns[g].step == READY - 1 {
                    self.lay(g, &place, mark, who);
                }
                self.guns[g].step += 1;
                self.guns[g].done = 0.0;
                self.guns[g].needs = 0.0;
                self.guns[g].by = None;
            }
        }
    }

    /// Training needed (radians, + toward the bow) and range to the mark.
    fn bearing_to(&self, g: usize, place: &tachyon::ballistics::Placement, m: Mark) -> (f32, f32) {
        let slot = &self.layout.guns[g];
        let muzzle = place.to_world([slot.port.x as f32 + 0.5, slot.port.y as f32 + 0.5, slot.port.z as f32 + 0.7]);
        let (dx, dy) = (m.x - muzzle[0], m.y - muzzle[1]);
        let range = dx.hypot(dy);
        let l = place.dir_to_local([dx / range.max(1.0), dy / range.max(1.0), 0.0]);
        // Local +x is starboard; the bow is -y.
        let train = (-l[1]).atan2(l[0] * slot.side as f32);
        (train, range)
    }

    /// The gun captain lays his piece: trains it on the mark if she is in
    /// its arc, judges the range by eye (as well as his skill lets him), and
    /// elevates for it.
    fn lay(&mut self, g: usize, place: &tachyon::ballistics::Placement, mark: Option<Mark>, who: usize) {
        let slot = self.layout.guns[g].clone();
        let arc = slot.arc;
        let (ball_kg, muzzle_speed) = {
            let b = hull::battery(&self.class, &slot);
            (b.ball_kg(), b.muzzle_speed())
        };
        let Some(m) = mark else {
            self.guns[g].train = 0.0;
            self.guns[g].elevation = 0.01;
            return;
        };
        let (train, range) = self.bearing_to(g, place, m);
        if train.abs() > PI / 2.0 {
            // Her mark is on the other side: this gun is laid level and waits.
            self.guns[g].train = 0.0;
            self.guns[g].elevation = 0.01;
            self.guns[g].judged = range;
            return;
        }
        if !arc.contains(train) || range > 2500.0 {
            self.guns[g].train = arc.clamp(train);
            self.guns[g].elevation = 0.01;
            self.guns[g].judged = range;
            return;
        }
        let skill = self.people[who].skill("gunlaying");
        // The battery's reckoning of this mark's range is out by a lasting amount until the fall of
        // shot has corrected it (GUN-20), and each gun captain's own eye adds a little of his own.
        let bias = self.range_bias(self.orders.target, 0.25 * (1.0 - self.gunnery_skill()));
        let err = bias + (self.rng.f32() + self.rng.f32() - 1.0) * 0.35 * 0.25 * (1.0 - skill);
        let judged = range * (1.0 + err);
        let muzzle_z = place.to_world([slot.port.x as f32 + 0.5, slot.port.y as f32 + 0.5, slot.port.z as f32 + 0.7])[2];
        let e = elevation_for(ball_kg, muzzle_speed, judged, muzzle_z - (m.z + 1.0)).unwrap_or(drill::MAX_ELEV);
        // Lead her a little for her motion across the line of fire.
        let tof = judged / (muzzle_speed * 0.8);
        let lead = {
            let (fwd, _) = self.craft.axes();
            let along = (m.vx - self.craft.vx) * fwd.0 + (m.vy - self.craft.vy) * fwd.1;
            (along * tof / judged.max(1.0)).atan()
        };
        self.guns[g].train = arc.clamp(train + lead);
        self.guns[g].elevation = e.clamp(drill::MIN_ELEV, drill::MAX_ELEV);
        self.guns[g].judged = range;
    }

    fn fire(&mut self, dt: f32, _sea: &Sea, mark: Option<Mark>, out: &mut Vec<Shot>) {
        if let Fire::Broadside(side) = self.orders.fire {
            let mut n = 0;
            for g in 0..self.guns.len() {
                if self.layout.guns[g].side == side && self.guns[g].ready() && !self.ripple.iter().any(|(r, _)| *r == g) {
                    let delay = n as f32 * 0.35 + self.rng.f32() * 0.3;
                    self.ripple.push((g, delay));
                    n += 1;
                }
            }
            self.orders.fire = Fire::Hold;
            if n == 0 {
                self.note(if self.blind { "No gun on that side is laid: her mark is hidden." } else { "No gun on that side is ready." }, false);
            }
        }
        if self.orders.fire == Fire::AtWill {
            let place = self.craft.placement();
            for g in 0..self.guns.len() {
                if !self.guns[g].ready() || self.guns[g].heed > 0.0 || self.ripple.iter().any(|(r, _)| *r == g) {
                    continue;
                }
                let Some(m) = mark else { continue };
                let (train, range) = self.bearing_to(g, &place, m);
                // He fires as she comes level on the roll, his mark in the arc.
                let skill = self.gun_captain(g).map(|i| self.people[i].skill("gunlaying")).unwrap_or(0.0);
                if self.layout.guns[g].arc.contains(train) && range < 1800.0 && self.craft.roll.abs() < drill::roll_window(skill) {
                    self.ripple.push((g, self.rng.f32() * 0.5));
                }
            }
        }
        let mut i = 0;
        while i < self.ripple.len() {
            self.ripple[i].1 -= dt;
            if self.ripple[i].1 <= 0.0 {
                let g = self.ripple[i].0;
                self.ripple.swap_remove(i);
                if self.guns[g].ready() {
                    out.push(self.discharge(g));
                }
            } else {
                i += 1;
            }
        }
    }

    /// The ball a gun would send if fired now, laid at `train` and `elevation` (radians), from
    /// where she is and moving as she moves: a round shot in sea space, owned by her. `level` takes
    /// her upright on an even keel instead of as she is rolling and pitching, the instant the gun
    /// captain waits for when he fires on the roll (the preview, GUN-19).
    pub fn ball_for(&self, g: usize, train: f32, elevation: f32, level: bool) -> Shot {
        let mut place = self.craft.placement();
        if level {
            place = tachyon::ballistics::Placement::pose(place.t, place.pivot, self.craft.heading, 0.0, 0.0);
        }
        let slot = &self.layout.guns[g];
        let b = hull::battery(&self.class, slot);
        let side = slot.side as f32;
        let (t, e) = (train, elevation);
        let local = [side * e.cos() * t.cos(), -e.cos() * t.sin(), e.sin()];
        let d = place.dir_to_world(local);
        let muzzle = place.to_world([slot.port.x as f32 + 0.5 + side * 1.2, slot.port.y as f32 + 0.5, slot.port.z as f32 + 0.7]);
        let v = b.muzzle_speed();
        Shot::ball(b.ball_kg(), muzzle, [self.craft.vx + d[0] * v, self.craft.vy + d[1] * v, d[2] * v]).from(self.id)
    }

    /// One gun goes off.
    fn discharge(&mut self, g: usize) -> Shot {
        let slot: GunSlot = self.layout.guns[g].clone();
        let (t, e) = (self.guns[g].train, self.guns[g].elevation);
        let jit = |r: &mut Rng| (r.f32() - 0.5) * 0.01;
        let (t, e) = (t + jit(&mut self.rng), e + jit(&mut self.rng));
        let ball = self.ball_for(g, t, e, false);
        // Smoke in her own grid at the port, drifting on the wind she feels.
        if let Some(smoke) = self.craft.scene.world.mats.find("smoke") {
            self.craft.scene.world.add_gas(slot.port, smoke, 230);
        }
        self.guns[g].fire();
        // A round fired teaches the gun's people their trade.
        for i in 0..self.people.len() {
            if let Some((gg, k)) = self.people[i].gun {
                if gg == g && self.alive(&self.people[i]) {
                    crew::practise(&mut self.people[i], if k == 0 { "gunlaying" } else { "gunnery" }, 1.0);
                }
            }
        }
        ball
    }

    /// The mean `gunlaying` of her gun captains still on their feet: how well the battery judges.
    pub fn gunnery_skill(&self) -> f32 {
        let caps: Vec<f32> = self.people.iter().filter(|p| p.role == Role::GunCaptain && self.able(p)).map(|p| p.skill("gunlaying")).collect();
        if caps.is_empty() { 0.3 } else { caps.iter().sum::<f32>() / caps.len() as f32 }
    }

    /// How far out (a fraction of the range, + long) the battery's reckoning of the range to `target`
    /// is. It is drawn once for each new mark, from how well the battery judges (`spread`: a quarter
    /// at the worst), and kept until the fall of shot corrects it (GUN-20).
    fn range_bias(&mut self, target: Option<usize>, spread: f32) -> f32 {
        let Some(t) = target else { return 0.0 };
        if self.judging.map(|j| j.target) != Some(t) {
            let bias = (self.rng.f32() + self.rng.f32() - 1.0) * 0.65 * spread;
            self.judging = Some(Judging { target: t, bias, corrections: 0 });
        }
        self.judging.map(|j| j.bias).unwrap_or(0.0)
    }

    /// The spotter calls the fall of the last volley once its balls have splashed (GUN-20, SGT-18):
    /// how far over or short of her, and how far to either side. What he says is as good as his
    /// eye (her best lookout). The guns walk their fire onto her by it. Returns his call.
    pub fn call_fall(&mut self, now: f64) -> Option<String> {
        self.spotted.retain(|s| now - s.when < 12.0);
        let first = *self.spotted.first()?;
        if now - first.when < fall::CALL_AFTER {
            return None;
        }
        let (volley, rest): (Vec<Splash>, Vec<Splash>) = self.spotted.drain(..).partition(|s| s.target == first.target && s.when - first.when < 2.0 * fall::CALL_AFTER);
        self.spotted = rest;
        let n = volley.len();
        let (along, across, range) = volley.iter().fold((0.0, 0.0, 0.0), |a, s| (a.0 + s.along / n as f32, a.1 + s.across / n as f32, a.2 + s.range / n as f32));
        let jitter = self.rng.f32() + self.rng.f32() - 1.0;
        let blur = fall::blur(self.best_lookout(), jitter);
        let (along, across) = (along * blur, across * blur);
        // The gun captains take heed of what he calls and bring her on, a part of it at a time (the better
        // they are, the more), for one volley is never the whole truth.
        let k = 0.25 + 0.35 * self.gunnery_skill();
        if let (Some(j), Some(t)) = (self.judging.as_mut(), first.target) {
            if j.target == t {
                j.bias = (j.bias - k * along / range.max(100.0)).clamp(-0.3, 0.3);
                j.corrections += 1;
            }
        }
        Some(fall::call(along, across, n))
    }

    /// The gun that can be laid on `mark` and is loaded, ready and laid on her (her captain has
    /// understood which mark, and she is trained within a few degrees of her), the nearest to bearing:
    /// the one the gun captain would answer for when asked where his shot would go.
    pub fn gun_to_bear(&self, mark: Mark) -> Option<usize> {
        let place = self.craft.placement();
        (0..self.guns.len())
            .filter(|&g| self.guns[g].ready() && self.guns[g].heed <= 0.0 && self.guns[g].judged > 0.0)
            .filter_map(|g| {
                let (train, _) = self.bearing_to(g, &place, mark);
                (self.layout.guns[g].arc.contains(train) && (train - self.guns[g].train).abs() < 0.12).then_some((g, train.abs()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// "Starboard No. 3": a gun by her side and her place in the battery on it, bow to stern.
    pub fn gun_name(&self, g: usize) -> String {
        let side = self.layout.guns[g].side;
        let n = (0..=g).filter(|&k| self.layout.guns[k].side == side).count();
        format!("{} No. {n}", if side > 0 { "Starboard" } else { "Larboard" })
    }

    /// A hand to steer her for the player: the course as ordered, nudged.
    pub fn alter_course(&mut self, by: f32) {
        let c = self.orders.course.unwrap_or(self.craft.heading);
        self.orders.course = Some((c + by).rem_euclid(TAU));
    }

    /// Rounds of powder and of shot she has left: the powder in the magazine by what her guns take of it
    /// on the average, and the balls of every weight in the lockers.
    pub fn ammunition(&self) -> (u32, u32) {
        let charge: f32 = self.layout.guns.iter().map(|g| stores::charge(hull::battery(&self.class, g))).sum::<f32>() / self.guns.len().max(1) as f32;
        ((self.stores.left(Goods::Powder) / charge.max(0.1)).round() as u32, self.stores.left(Goods::Shot).round() as u32)
    }

    /// The guns that bear on a side and are ready, and how many there are.
    pub fn battery_state(&self, side: i32) -> (usize, usize) {
        let mut ready = 0;
        let mut total = 0;
        for (g, s) in self.layout.guns.iter().zip(&self.guns) {
            if s.disabled || g.side != side {
                continue;
            }
            total += 1;
            if s.ready() {
                ready += 1;
            }
        }
        (ready, total)
    }
}

/// Whether a cell of her grid is part of her (hull, decks) rather than the
/// sea round her: for putting men aboard.
trait Aboard {
    fn in_hull_or_deck(&self, p: Pos) -> bool;
}

impl Aboard for Craft {
    fn in_hull_or_deck(&self, p: Pos) -> bool {
        self.in_footprint(p.x, p.y)
    }
}
