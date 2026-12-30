//! Captains' minds, for every ship you don't command.
//!
//! After `docs/legacy/19_fleet_and_captains.md`: a captain is a person with
//! parameters (skill, wit, aggression, caution) drawn from his own sheet.
//! He chooses a mission and carries it out with exactly the orders a player
//! has (course, sail, quarters, fire, target), so he can do nothing you
//! cannot. A dull captain thinks less often, and so is always a little
//! behind the action. A signal he has read from a ship of his own side comes
//! before his own judgement and holds him for as long as his discipline says
//! (`Captain::hear`, `Held`; `signals`). Before any of it come the wind and the
//! canvas: he takes in sail for a squall in as good time as his seamanship and
//! his caution tell him ([`shorten_sail`]).
//!
//! A course on the other tack costs him a tack or a wear (SAIL-08, SAIL-09), so he keeps the tack he is on until
//! the other is a good deal better ([`sailable`]), and then says which it is to be ([`go_about`]): he tacks her if
//! he thinks she will stay, by his caution, and wears her if not. When she has missed stays all the same he wears,
//! unless the chances are far better than he would ask; and her people box her off if she is left in irons (`about`).
//!
//! How he keeps his station in a squadron, beats up to it, keeps clear of the ships about him, and goes about with
//! them by signal is in `company`.
//!
//! He breaks off when he has had enough (CAP-09, [`Captain::stands`]): when she is
//! as badly hurt as he will let her be, which is the less the more careful he is,
//! and the less the lower her people's spirits are (`morale`, PSY-06). He goes by
//! how they have been for the last minute, not by how they look as a broadside
//! strikes. He comes back when they have taken heart, if she is not too badly hurt.

use crate::about::{self, Step, Turn, Way};
use crate::company::{self, Line, View};
use crate::crew::Person;
use crate::mood::{Event, LIFTED};
use crate::rigging;
use crate::ship::{wrap, Fire, Note, Ship};
use crate::signals::{self, Addressee, Effect, Request, Signal};
use std::f32::consts::PI;
use tachyon::sea::Sea;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mission {
    /// Hold her course and keep a lookout.
    Cruise,
    /// Close and fight (with the ship's index).
    Engage(usize),
    /// Break off and run.
    Flee(usize),
    /// She is running from us: crack on and hold her on the bow so the chasers bear (CAP-11).
    Chase(usize),
    /// Close, foul and board a weaker or disabled ship.
    Board(usize),
    /// Boarders on deck: hold her steady and fight them off.
    Repel,
    /// Keep station this many metres astern of a ship, on a signal (SIG-03).
    Station(usize, f32),
    /// Keep the place he had from a ship when they wore together: so many metres east and south of her (`company`).
    Company(usize, (f32, f32)),
    /// Tack in succession after a ship, on a signal: stand on to where she went about, and go about there.
    Succession(usize),
    /// Put her about where she is, on a signal.
    GoAbout(Way),
    /// Colours struck.
    Struck,
}

/// A signal he has read, and how long it holds him (SIG-03): until `left`
/// runs out he does what it says, then he is his own man again (SIG-09).
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub number: u8,
    pub effect: Effect,
    /// The ship that made it.
    pub from: usize,
    /// Seconds it still holds him.
    pub left: f32,
    /// He has thought about it (a dull captain takes longer to).
    pub understood: bool,
    /// What it asks once, and not again (an answer, a cheer, to go about), is done.
    pub acted: bool,
    /// It was made to him alone, not to the squadron (SIG-04).
    pub alone: bool,
    /// The hoist it came by, if it was one: which of hers (`Contact::flies`).
    pub hoist: Option<u32>,
    /// He has set about going about on it: the tack she was on then (+1 the larboard). His time for it does not run
    /// out till she is about.
    pub tack: Option<f32>,
    /// He has said that he cannot.
    pub told: bool,
}

impl Held {
    /// He is in the middle of going about on it.
    pub fn in_hand(&self) -> bool {
        self.tack.is_some() && !self.acted
    }
}

/// Why a captain has had enough of an action (CAP-09).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Enough {
    /// She is as badly hurt as he would ever let her be.
    pub hurt: bool,
    /// How he finds her people (`Captain::heart`).
    pub heart: f32,
}

impl Enough {
    pub fn words(self) -> &'static str {
        match (self.hurt, self.heart) {
            (true, h) if h < 0.0 => "she is badly hurt and her people have lost heart",
            (true, _) => "she is badly hurt",
            (_, h) if h < 0.0 => "her people have lost heart",
            (_, h) if h < LIFTED => "she is hurt and her people waver",
            _ => "she is hurt",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Captain {
    pub skill: f32,
    pub wit: f32,
    pub aggression: f32,
    pub caution: f32,
    /// How long an order holds him, and (when refusal is wired) whether he heeds one he dislikes (CAP-02).
    pub discipline: f32,
    pub mission: Mission,
    /// Which beam he likes to fight on (+1 starboard).
    pub side: f32,
    next_think: f32,
    /// Seconds the deck has been theirs (boarders far outnumber his own men on it).
    pub lost_for: f32,
    /// The signal that holds him, if any.
    pub held: Option<Held>,
    /// His place in the squadron, once a signal has given him one: he keeps it when the signal no longer holds him,
    /// while there is no enemy to think of.
    pub line: Option<Line>,
    /// How he finds her people: their spirits (`Ship::spirits`), as they have been for the last [`TEMPER`]
    /// seconds. He takes them to be good until he sees otherwise.
    pub heart: f32,
    /// He has broken off by his own judgement, and why.
    pub enough: Option<Enough>,
    /// He has hove her to, on a signal or on his station, and must put her under way again when that is over.
    pub heaved: bool,
}

impl Captain {
    pub fn from(p: &Person) -> Captain {
        Captain {
            skill: (p.skill("seamanship") + p.skill("leadership")) / 2.0,
            wit: p.skill("navigation").max(0.3),
            aggression: p.bravery,
            caution: 1.0 - p.bravery * 0.5 - p.discipline * 0.3,
            discipline: p.discipline,
            mission: Mission::Cruise,
            side: 1.0,
            next_think: 0.0,
            lost_for: 0.0,
            held: None,
            line: None,
            heart: LIFTED,
            enough: None,
            heaved: false,
        }
    }

    /// How badly hurt he will let her be (`hurt`, 0..1) before he breaks off, while her people are in good
    /// spirits: the careful captain the less.
    pub fn bears(&self) -> f32 {
        0.55 - 0.3 * self.caution
    }

    /// And as her people are (CAP-09): the lower their spirits, the less. It is halved for so much of a
    /// fall in them, 0.07 with the slackest of captains and 0.13 with the strictest, who holds his people to
    /// it longest. But a ship that is hardly hurt ([`HARDLY_HURT`]) no captain gives up for a fright.
    pub fn stands(&self) -> f32 {
        let low = (LIFTED - self.heart).max(0.0);
        (self.bears() * 0.5f32.powf(low / (0.07 + 0.06 * self.discipline))).max(HARDLY_HURT)
    }

    /// Has he had enough, with her as badly hurt as this? Once he has broken off he does not come back for
    /// a little less than made him go: she must be well within what he will stand ([`COMES_BACK`]).
    fn has_enough(&self, hurt: f32) -> Option<Enough> {
        let stands = self.stands() * if self.enough.is_some() { COMES_BACK } else { 1.0 };
        (hurt > stands).then(|| Enough { hurt: hurt > self.bears(), heart: self.heart })
    }

    /// How long before a squall strikes he takes in sail for it (seconds, SAIL-12): a careful seaman two
    /// minutes and more, a careless one not until he feels it.
    pub fn foresight(&self) -> f32 {
        160.0 * self.skill * (0.4 + self.caution)
    }

    /// The chances he must give her of staying (`about::chances`) before he tacks her, and does not wear.
    pub fn wants_to_stay(&self) -> f32 {
        1.0 + 0.4 * self.caution
    }

    /// How much more sail than she can well carry he keeps on her (x1): the bold carry on, the careful
    /// keep something in hand.
    pub fn carries_on(&self) -> f32 {
        1.25 + 0.6 * self.dash() - 0.4 * self.caution
    }

    /// His nerve: his own, and the signal's if one is holding him.
    pub fn dash(&self) -> f32 {
        (self.aggression + self.held.filter(|h| h.understood).map(|h| h.effect.dash()).unwrap_or(0.0)).min(1.0)
    }

    /// He has read a signal made to him by ship `from`: it holds him for a
    /// time set by his discipline, and he acts on it when he next thinks
    /// (SIG-03).
    pub fn hear(&mut self, s: &Signal, from: usize) {
        let left = signals::hold_seconds(self.discipline);
        self.held = Some(Held { number: s.number, effect: s.effect, from, left, understood: false, acted: false, alone: false, hoist: None, tack: None, told: false });
    }

    /// Something is done, and he has to think what comes next, whatever his wits.
    pub fn thinks_again(&mut self) {
        self.next_think = 0.0;
    }

    /// If he has hove her to he puts her under way again, unless a signal to lie quiet holds him.
    pub fn gets_under_way(&mut self, ship: &mut Ship) {
        if self.heaved && !matches!(self.held, Some(Held { effect: Effect::Anchor, understood: true, .. })) {
            (ship.orders.heave_to, self.heaved) = (false, false);
        }
    }

    pub fn describe(&self) -> String {
        let m = match self.mission {
            Mission::Cruise => "cruising",
            Mission::Engage(_) => "engaging",
            Mission::Flee(_) => "breaking off",
            Mission::Chase(_) => "in chase",
            Mission::Board(_) => "closing to board",
            Mission::Repel => "repelling boarders",
            Mission::Station(..) => "keeping station",
            Mission::Company(..) => "keeping company",
            Mission::Succession(_) if self.held.is_some_and(|h| h.tack.is_some()) => "tacking in succession",
            Mission::Succession(_) => "keeping station, to tack in succession",
            Mission::GoAbout(Way::Tack) => "tacking by signal",
            Mission::GoAbout(Way::Wear) => "wearing by signal",
            Mission::Struck => "struck",
        };
        let why = self.enough.map(|e| format!(", {}", e.words())).unwrap_or_default();
        format!("{m}{why}; skill {:.0}%, wit {:.0}%, dash {:.0}%, caution {:.0}%, obedience {:.0}%", self.skill * 100.0, self.wit * 100.0, self.dash() * 100.0, self.caution * 100.0, self.discipline * 100.0)
    }
}

/// Seconds a captain goes on reckoning a ship lost to sight along her last course and speed, and
/// steers by that; then he gives her up (CAP-07).
pub const RECKON: f64 = 180.0;

/// What a captain knows of another ship (CAP-07): the truth while his lookouts have her in sight,
/// and his own reckoning for a while after they have lost her (`Game::known_to`).
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub id: usize,
    pub x: f32,
    pub y: f32,
    /// Her heading (compass radians).
    pub heading: f32,
    /// Her velocity over the ground (m/s).
    pub vx: f32,
    pub vy: f32,
    pub faction: u16,
    pub struck: bool,
    /// How hurt she is (`hurt`), and how many fighters she could send over.
    pub hurt: f32,
    pub fighters: usize,
    /// She is in sight now; otherwise this is where he reckons her.
    pub seen: bool,
    /// Her length (m), and how near the wind a ship rigged as she is lies (radians).
    pub length: f32,
    pub close: f32,
    /// She cannot keep her place in a line: aground, or going down.
    pub helpless: bool,
    /// She is the flagship, whom everybody keeps clear of.
    pub leads: bool,
    /// The hoist she flies, which of hers, as far as he can see.
    pub flies: Option<u32>,
    /// Where she last went about, as far as his lookouts know.
    pub turn: Option<Turn>,
}

/// How hurt a ship is, 0..1: water in her, men down, guns lost.
pub fn hurt(ship: &Ship) -> f32 {
    let (fit, hurt, dead) = ship.muster();
    let men = (hurt + 2 * dead) as f32 / (fit + hurt + dead).max(1) as f32;
    let water = ship.craft.water_inside / ship.craft.mass.max(1.0) * 4.0;
    let guns = ship.guns.iter().filter(|g| g.disabled).count() as f32 / ship.guns.len().max(1) as f32;
    (0.5 * men + 0.35 * water + 0.25 * guns).min(1.0)
}

/// The gap (m) a prize keeps astern of the ship that took her (BRD-09).
pub const PRIZE_GAP: f32 = 150.0;

/// Think (now and then) and set orders.
pub fn command(cap: &mut Captain, ship: &mut Ship, others: &[Contact], sea: &Sea, wind: (f32, f32), dt: f32) {
    let view = View { others, sea, wind, dt };
    // A prize sails after the ship that took her, under her prize master: no fighting, no signals (BRD-09).
    if let Some(p) = &ship.prize {
        cap.mission = Mission::Station(p.captor, PRIZE_GAP);
        cap.held = None;
        pursue(cap, ship, &view);
        go_about(cap, ship, sea, wind);
        ship.orders.fire = Fire::Hold;
        ship.orders.quarters = false;
        ship.orders.boarders_away = false;
        shorten_sail(cap, ship);
        return;
    }
    if ship.struck {
        cap.mission = Mission::Struck;
    }
    // A signal holds him for so long (his discipline's worth), and then he is his own man (SIG-09); but he does not
    // drop it with his ship half about.
    if let Some(h) = cap.held.as_mut() {
        if !company::busy(h, cap.mission, ship, others) {
            h.left -= dt;
        }
        if h.left <= 0.0 {
            cap.held = None;
        }
    }
    // She lies hove to only while a signal to lie quiet holds him, or while he waits on his station.
    if !matches!(cap.mission, Mission::Station(..) | Mission::Company(..)) {
        cap.gets_under_way(ship);
    }
    // How are her people? He takes their temper as the last minute has left it (PSY-06).
    cap.heart += (ship.spirits() - cap.heart) * (dt / TEMPER).min(1.0);
    // Is the deck lost? Boarders in number, and few of his own left on it.
    let (own, foe) = crate::melee::deck_strength(ship);
    if foe >= 3 && foe >= 2 * own + 2 {
        cap.lost_for += dt;
    } else {
        cap.lost_for = (cap.lost_for - dt).max(0.0);
    }
    if cap.mission != Mission::Struck && cap.lost_for >= LOST_SECS + 30.0 * (1.0 - cap.caution) {
        ship.struck = true;
        cap.mission = Mission::Struck;
        ship.notes.push(crate::ship::Note { text: format!("The deck is lost; {} strikes her colours!", ship.name), urgent: true });
    }
    if cap.mission == Mission::Struck {
        cap.enough = None;
    }
    cap.next_think -= dt;
    if cap.next_think <= 0.0 {
        cap.next_think = 3.0 + 12.0 * (1.0 - cap.wit);
        decide(cap, ship, others, foe);
    }
    company::word(cap, ship, others);
    pursue(cap, ship, &view);
    obey(cap, ship);
    go_about(cap, ship, sea, wind);
    shorten_sail(cap, ship);
}

/// Seamanship before all else (ENV-04, SAIL-12): whatever sail he would have for his mission, or a
/// signal asks of him, he sets no more than he thinks she will carry in the wind she feels, and in
/// good time before a squall his lookouts have seen coming, in the wind he expects of it (a poor
/// seaman expects less than comes). Once it has blown by he makes sail again. In an ordinary breeze
/// it changes nothing.
fn shorten_sail(cap: &Captain, ship: &mut Ship) {
    let mut wind = ship.felt;
    if let Some(c) = ship.coming.filter(|c| c.secs <= cap.foresight()) {
        wind = wind.max(c.blow * (0.75 + 0.25 * cap.skill));
    }
    let bears = cap.carries_on() / rigging::load(1.0, wind).max(0.01);
    ship.orders.sail = ship.orders.sail.min(bears.max(STEERAGE));
}

/// The least canvas he keeps on her in a blow, to steer by.
const STEERAGE: f32 = 0.15;

/// Carry out the mission with the orders a player has.
fn pursue(cap: &mut Captain, ship: &mut Ship, view: &View) {
    let (sea, wind) = (view.sea, view.wind);
    let foe_ship = |id: usize| view.others.iter().find(|c| c.id == id).copied();
    match cap.mission {
        Mission::Station(id, gap) => {
            let Some(lead) = foe_ship(id) else { return };
            company::keep_station(cap, ship, &lead, gap, view);
        }
        Mission::Company(id, off) => {
            let Some(lead) = foe_ship(id) else { return };
            company::keep_company(cap, ship, &lead, off, view);
        }
        Mission::Succession(id) => company::in_succession(cap, ship, id, view),
        Mission::GoAbout(way) => company::go_about(cap, ship, way, view),
        Mission::Struck => {
            ship.orders.fire = Fire::Hold;
            ship.orders.sail = 0.0;
            ship.orders.quarters = false;
            ship.orders.boarders_away = false;
        }
        Mission::Cruise => {
            ship.orders.fire = Fire::Hold;
            ship.orders.sail = 0.75;
        }
        Mission::Repel => {
            // Hold her steady and let the bill do its work; no cutting free while the deck is contested.
            ship.orders.sail = 0.0;
            ship.orders.cut_free = false;
        }
        Mission::Board(id) => {
            let Some(f) = foe_ship(id) else { return };
            let (dx, dy) = (f.x - ship.craft.x, f.y - ship.craft.y);
            let range = dx.hypot(dy);
            ship.orders.course = Some(sailable(dx.atan2(-dy), ship, sea, wind));
            // Guns while closing; canvas off in the last cables so the meeting is slow enough to foul.
            ship.orders.sail = if range > 400.0 { 0.9 } else if range > 120.0 { 0.35 } else { 0.0 };
            ship.orders.quarters = true;
            ship.orders.target = Some(id);
            ship.orders.fire = if range < 1200.0 && range > 60.0 { Fire::AtWill } else { Fire::Hold };
        }
        Mission::Chase(id) => {
            let Some(f) = foe_ship(id) else { return };
            // Steer for where she will be when we get there, but hold her a few
            // points on the bow, not dead ahead: the chasers will not bear on a
            // mark dead ahead, and a yaw costs less speed than a broadside's turn.
            let (dx, dy) = (f.x - ship.craft.x, f.y - ship.craft.y);
            let range = dx.hypot(dy);
            let ahead = (range / ship.craft.vx.hypot(ship.craft.vy).max(3.0)).min(120.0);
            let (lx, ly) = (dx + f.vx * ahead, dy + f.vy * ahead);
            let bearing = lx.atan2(-ly);
            ship.orders.course = Some(sailable(bearing - cap.side * CHASE_YAW, ship, sea, wind));
            ship.orders.sail = 1.0;
            ship.orders.quarters = range < 2200.0;
            ship.orders.target = Some(id);
            ship.orders.fire = if range < 1500.0 { Fire::AtWill } else { Fire::Hold };
        }
        Mission::Engage(id) => {
            let Some(f) = foe_ship(id) else { return };
            let (dx, dy) = (f.x - ship.craft.x, f.y - ship.craft.y);
            let range = dx.hypot(dy);
            let bearing = dx.atan2(-dy);
            // Far off, steer for her; close in, bring her abeam at his range.
            let close = 250.0 + 500.0 * (1.0 - cap.dash());
            let k = ((close * 2.5 - range) / (close * 1.5)).clamp(0.0, 1.0);
            let ideal = bearing - cap.side * (PI / 2.0) * k;
            ship.orders.course = Some(sailable(ideal, ship, sea, wind));
            ship.orders.sail = if range < 1500.0 { 0.65 } else { 1.0 };
            ship.orders.quarters = range < 3000.0;
            ship.orders.target = Some(id);
            ship.orders.fire = if range < 1600.0 { Fire::AtWill } else { Fire::Hold };
        }
        Mission::Flee(id) => {
            let Some(f) = foe_ship(id) else { return };
            let away = (ship.craft.x - f.x).atan2(-(ship.craft.y - f.y));
            ship.orders.course = Some(sailable(away, ship, sea, wind));
            ship.orders.sail = 1.0;
            ship.orders.fire = Fire::AtWill;
        }
    }
}

/// How far off her head (radians) a chasing captain keeps his quarry, so that
/// the bow chasers bear on her (CAP-11).
pub const CHASE_YAW: f32 = 35.0 * PI / 180.0;
/// She must be standing away from him at this speed (m/s) before he gives chase,
/// and he keeps at it while she does so at [`CHASE_KEEP`], and until she is within
/// [`CHASE_LEAVE`] m.
pub const CHASE_RUNNING: f32 = 2.0;
pub const CHASE_KEEP: f32 = 0.5;
/// Inside this range he turns to fight her broadside to broadside.
pub const CHASE_LEAVE: f32 = 450.0;

/// Seconds the deck must be lost before even the boldest captain strikes.
pub const LOST_SECS: f32 = 12.0;

/// Seconds over which a captain takes the temper of her people (PSY-06): a broadside that strikes home
/// terrifies nearly all of them, but it is over in a minute, and he does not go by that alone.
pub const TEMPER: f32 = 60.0;
/// A ship is hardly hurt that has not a tenth of all the matter with her that there could be (`hurt`).
pub const HARDLY_HURT: f32 = 0.1;
/// A captain who has broken off comes back into action when she is within this part of what he will stand.
pub const COMES_BACK: f32 = 0.7;

/// Metres astern of the ship that signalled that a captain keeps when told to
/// form line of battle (the legacy 200 m), for each ship before him in the line.
pub const LINE_GAP: f32 = 200.0;
/// Metres astern of her that a captain keeps when told to come within hail: near enough to be heard
/// with a speaking trumpet, and clear of her.
pub const HAIL_GAP: f32 = 100.0;

fn decide(cap: &mut Captain, ship: &mut Ship, others: &[Contact], boarders: usize) {
    if cap.mission == Mission::Struck {
        return;
    }
    // He has thought about the signal now (a dull captain is slow to).
    if let Some(h) = cap.held.as_mut() {
        h.understood = true;
    }
    // Boarders on the deck outrank every other thought.
    if boarders > 0 {
        cap.mission = Mission::Repel;
        return;
    }
    let me = (ship.craft.x, ship.craft.y);
    let enemy = others
        .iter()
        .filter(|c| c.faction != ship.faction && !c.struck)
        .map(|c| (c, (c.x - me.0).hypot(c.y - me.1)))
        .filter(|(_, r)| *r < 8000.0)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    // Has he had enough (CAP-09)? Not a thing he asks himself while she is fast alongside an enemy: a boarding
    // is fought out (BRD-03, BRD-07), and once she is clear he sees how they stand.
    let h = hurt(ship);
    let enough = if ship.fast { cap.enough } else { cap.has_enough(h) };
    cap.enough = None;
    // A signal he has read comes before his own judgement (SIG-03).
    if let Some(h) = cap.held {
        // His place in the squadron, or to go about with it.
        let leader = others.iter().find(|c| c.id == h.from && c.faction == ship.faction && !c.struck);
        if let Some(m) = leader.and_then(|l| company::by_signal(cap, h, ship, l, others)) {
            cap.mission = m;
            return;
        }
        match (h.effect, enemy) {
            (Effect::Discontinue, Some((c, _))) => {
                cap.mission = Mission::Flee(c.id);
                return;
            }
            (Effect::Discontinue, None) => {
                cap.mission = Mission::Cruise;
                return;
            }
            (Effect::PrepareToBoard, Some((c, r))) if r < 3000.0 && hurt(ship) < 0.55 => {
                cap.mission = Mission::Board(c.id);
                return;
            }
            _ => {}
        }
    }
    let mine = crate::crew::boarding_party(&ship.people, &|i| ship.able(&ship.people[i]), 999).len();
    cap.mission = match enemy {
        // Nobody to fight: he keeps his place in the squadron, if he has been given one (`docs/legacy/19` s2).
        None => cap.line.and_then(|l| l.mission(ship, others)).unwrap_or(Mission::Cruise),
        Some((c, r)) => {
            // (He does not strike to a ship that has lost him in the fog.)
            if h > 0.7 - 0.25 * cap.caution && r < 900.0 && c.seen {
                ship.struck = true;
                ship.notes.push(crate::ship::Note { text: format!("{} strikes her colours!", ship.name), urgent: true });
                Mission::Struck
            } else if enough.is_some() {
                cap.enough = enough;
                Mission::Flee(c.id)
            } else if r < 1500.0 && h < 0.35 && (c.hurt > 0.45 || (c.fighters * 2 < mine)) && mine * 5 >= c.fighters * 4 && cap.dash() > 0.45 {
                // She is crippled or short of hands, and we have the men: lay her aboard.
                Mission::Board(c.id)
            } else if matches!(cap.mission, Mission::Board(id) if id == c.id) && r < 1500.0 && h < 0.5 && c.hurt > 0.3 {
                // Keep at it once begun.
                Mission::Board(c.id)
            } else if chasing(cap.mission, ship, c, r, h) {
                Mission::Chase(c.id)
            } else {
                Mission::Engage(c.id)
            }
        }
    };
}

/// Is she running from us, so that we should give chase (CAP-11)? She must be
/// further off than a few cables and standing away from us at a fair speed
/// (the part of her velocity along the line from us to her), and we not much
/// hurt; once begun he keeps at it while she is still standing away at all.
fn chasing(was: Mission, ship: &Ship, c: &Contact, range: f32, hurt: f32) -> bool {
    if range <= CHASE_LEAVE || hurt > 0.35 {
        return false;
    }
    let running = c.vx * (c.x - ship.craft.x) / range + c.vy * (c.y - ship.craft.y) / range;
    if matches!(was, Mission::Chase(id) if id == c.id) {
        running > CHASE_KEEP
    } else {
        range > 700.0 && running > CHASE_RUNNING
    }
}

/// What a signal he has understood asks of him that is not a mission: canvas,
/// lying quiet, an answer, a cheer (SIG-03). Missions it sets are in `decide`.
fn obey(cap: &mut Captain, ship: &mut Ship) {
    let Some(h) = cap.held else { return };
    if !h.understood || cap.mission == Mission::Struck {
        return;
    }
    match h.effect {
        Effect::AllSail => ship.orders.sail = 1.0,
        Effect::Anchor => {
            // No anchor to let go yet (SEA-ANCH): she lies hove to, guns quiet.
            ship.orders.heave_to = true;
            ship.orders.fire = Fire::Hold;
            cap.heaved = true;
        }
        _ => {}
    }
    // (To go about is a mission of its own, and is done when she is about.)
    if h.acted || h.effect.goes_about().is_some() {
        return;
    }
    if let Some(held) = cap.held.as_mut() {
        held.acted = true;
    }
    match h.effect {
        Effect::ReportDamage => {
            // He answers: the state of her in the log (for the ship that asked), and flags back.
            let state = hurt(ship);
            let (fit, hurt_men, dead) = ship.muster();
            let guns = ship.guns.iter().filter(|g| g.disabled).count();
            let aloft: String = ship.rigging.amiss().iter().map(|a| format!(", {a}")).collect();
            let text = format!("The {} reports: {:.0} t of water in her, {guns} guns dismounted{aloft}; {fit} fit, {hurt_men} hurt, {dead} dead.", ship.name, ship.craft.water_inside / 1000.0);
            ship.notes.push(Note { text, urgent: h.from == 0 });
            ship.orders.signal = Some(Request { number: signals::damage_reply(state), to: Addressee::Ship(h.from), reply: true });
        }
        Effect::WellDone => {
            // A word of praise, read out to all hands: they are proud of it, and hopeful, and the less afraid.
            ship.appraise(Event::WellDone, 1.0);
            ship.notes.push(Note { text: format!("The {}'s company are heartened by the signal.", ship.name), urgent: h.from == 0 });
        }
        _ => {}
    }
}

/// How close to the wind she can lie (radians): 67 degrees for a square-rigger, 50 for a cutter.
pub fn pointing(ship: &Ship) -> f32 {
    if ship.class.rig() == crate::data::Rig::Cutter { 50f32 } else { 67f32 }.to_radians()
}

/// How much nearer (radians) a course on the other tack must lie to the one he wants before a captain goes about
/// for it: it takes minutes, costs ground, and may fail.
pub const GOES_ABOUT_FOR: f32 = 60.0 * PI / 180.0;

/// Her head from the wind's eye (radians, + on the larboard tack), as a captain reckons it who lays her course:
/// while she goes about, she is on the tack she is to come to.
pub fn lies(ship: &Ship, from_wind: f32) -> f32 {
    match &ship.about {
        Some(a) if a.step != Step::Missed && !a.back => -a.from * pointing(ship),
        _ => wrap(ship.craft.heading - from_wind),
    }
}

/// The nearest course to `want` she can lay (nothing within 67 degrees of
/// the wind for a square-rigger) with clear water ahead for a few cables; one
/// that she would have to go about for only if it is so much the better
/// ([`GOES_ABOUT_FOR`]).
pub fn sailable(want: f32, ship: &Ship, sea: &Sea, wind: (f32, f32)) -> f32 {
    lay(want, ship, sea, wind, |_| 0.0)
}

/// The same, with what else speaks `against` each course: how far out of his way (radians) he would go to avoid it.
pub fn lay(want: f32, ship: &Ship, sea: &Sea, wind: (f32, f32), against: impl Fn(f32) -> f32) -> f32 {
    let from_wind = wind.0.atan2(-wind.1) + PI;
    let (close, rel) = (pointing(ship), lies(ship, from_wind));
    let draft = ship.craft.draft() + 1.5;
    let (x, y) = (ship.craft.x, ship.craft.y);
    let clear = |h: f32| (1..=16).all(|s| sea.water_depth(x + h.sin() * 30.0 * s as f32, y - h.cos() * 30.0 * s as f32) > draft);
    let mut best: Option<(f32, f32)> = None;
    for k in 0..13 {
        let step = 15f32.to_radians() * ((k + 1) / 2) as f32;
        let h = want + if k % 2 == 0 { step } else { -step };
        let off = wrap(h - from_wind);
        let costs = step + if about::crosses(rel, off).is_some() { GOES_ABOUT_FOR } else { 0.0 };
        if best.map_or(true, |b| costs < b.0) && off.abs() >= close && clear(h) {
            let costs = costs + against(h);
            if best.map_or(true, |b| costs < b.0) {
                best = Some((costs, h));
            }
        }
    }
    best.map_or(want, |b| b.1.rem_euclid(std::f32::consts::TAU))
}

/// The course he has laid is on the other tack: he says how she is to go about. (By the stern, there is nothing
/// to choose.) How sure he must be that she will stay is his caution.
fn go_about(cap: &Captain, ship: &mut Ship, sea: &Sea, wind: (f32, f32)) {
    let from_wind = wind.0.atan2(-wind.1) + PI;
    let rel = wrap(ship.craft.heading - from_wind);
    let across = ship.orders.course.is_some_and(|c| about::crosses(rel, wrap(c - from_wind)) == Some(Way::Tack));
    if across && ship.about.is_none() && ship.orders.about.is_none() && !ship.orders.heave_to {
        ship.orders.about = Some(about::choose(ship, sea, wind, cap.wants_to_stay()));
    }
}
