//! The world at sea: ships, the sea itself, shot in flight, and what each
//! hit does to timber and to men.

use crate::about::Seen;
use crate::ai::{self, Captain, Contact, Enough, Mission};
use crate::company::{Line, Place};
use crate::contacts::{Book, Fix, Kind};
use crate::crew::Role;
use crate::data::{self, ShipClass};
use crate::fall::{self, Forecast, Splash};
use crate::board;
use crate::fog::{self, Bank, Fog};
use crate::foul::{self, Foul};
use crate::glass;
use crate::melee;
use crate::mess;
use crate::mood::{Event, LIFTED};
use crate::rigging::{self, Gave};
use crate::screen::points;
use crate::ship::{wrap, Fire, Mark, Ship};
use crate::signals::{self, Addressee, Reading};
use crate::squall::Squall;
use crate::tidings;
use crate::weather::{self, Weather};
use tachyon::ballistics::{Ballistics, Body, Shot, ShotEvent, V3};
use tachyon::craft::{self, CraftEvent};
use tachyon::lang::Culture;
use tachyon::life::body::{DamageKind, Height, Injury, Tissue, WoundKind};
use tachyon::life::LifeEvent;
use tachyon::prelude::*;
use tachyon::sea::{Sea, SeaSettings, Whirlpool};
use tachyon::sight::Murk;
use tachyon::ui::Log;

/// Game seconds per tick.
pub const SECS: f64 = 0.5;

/// A flash, a splash, a strike: drawn for a moment where it happened.
#[derive(Clone, Copy, Debug)]
pub struct Mark2 {
    pub at: V3,
    pub ch: char,
    pub fg: Rgb,
    pub ttl: f32,
}

/// What the log has told of a ship on the ground: that she took it, and since when she has been
/// off it again (she is said to float off once she has stayed off [`OFF_THE_GROUND`] seconds).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    pub told: bool,
    pub off_since: Option<f64>,
}

/// Seconds a ship that took the ground must stay off it before the log says she floats off.
pub const OFF_THE_GROUND: f64 = 30.0;

/// What the log has told of a ship under a press of sail: how far over she lies (1 laid over, 2 on
/// her beam ends), and of each of her sails, that it is split (1) or its spar gone (2).
#[derive(Clone, Debug, Default)]
struct Aloft {
    heel: u8,
    sails: Vec<u8>,
}

/// The fog scenario's wind is a point to the west of north (radians).
const FOG_WIND_OFF: f32 = std::f32::consts::TAU / 32.0;

/// The course (radians) of the chase in the squall scenario: ESE, with the wind on the beam.
const SQUALL_COURSE: f32 = 1.92;

/// Heeled this far by the wind (radians, the waves averaged out of it) a ship is laid over, her lee
/// rail under; and this far, on her beam ends.
pub const LAID_OVER: f32 = 12.0 * std::f32::consts::PI / 180.0;
pub const BEAM_ENDS: f32 = 20.0 * std::f32::consts::PI / 180.0;
/// A ball struck at a place if its way passed this near it (m).
const ON_ITS_WAY: f32 = 5.0;
/// The colours of what the officer of the watch says when it cannot wait, and of what carries away.
const URGENT: Rgb = Rgb(255, 200, 120);
const CARRIED_AWAY: Rgb = Rgb(255, 150, 100);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// A brig against a brig, off an island.
    Action,
    /// Two frigates.
    FrigateDuel,
    /// A sloop against a brig and a cutter.
    Odds,
    /// Your sloop with two brigs in company, against two brigs: ships you command
    /// by signal.
    Squadron,
    /// Two 74s.
    TheLine,
    /// Your sloop and a brig in company, a frigate coming down on you, and a fog bank coming down
    /// on all three (after the legacy `fog_bank`).
    Fog,
    /// Your sloop in chase of a brig, both under all plain sail, and a squall coming down on the two
    /// of them (after the legacy note, "a squall line comes down on an over-canvassed frigate").
    Squall,
    /// Your sloop with two brigs in line ahead by the wind, and nobody else: a squadron to go about by signal. Or
    /// three ships of a class.
    Company(Option<usize>),
    /// A ship of your choice, the sea, nobody else.
    FreeSailing(usize),
}

impl Scenario {
    pub fn title(self) -> String {
        match self {
            Scenario::Action => "Single action: brig against brig".into(),
            Scenario::FrigateDuel => "Frigate duel".into(),
            Scenario::Odds => "Against the odds: your sloop, a brig and a cutter".into(),
            Scenario::Squadron => "A squadron: your sloop and two brigs against two brigs".into(),
            Scenario::TheLine => "Ship of the line: 74 against 74".into(),
            Scenario::Fog => "Fog on the wind: your sloop and a brig, a frigate, and a bank coming down".into(),
            Scenario::Squall => "A press of sail: your sloop in chase of a brig, and a squall coming down".into(),
            Scenario::Company(None) => "In company: your sloop and two brigs in line, and nobody else".into(),
            Scenario::Company(Some(_)) => "In company: three ships in line, and nobody else".into(),
            Scenario::FreeSailing(_) => "Free sailing".into(),
        }
    }
}

pub struct Game {
    pub sea: Sea,
    pub ships: Vec<Ship>,
    pub captains: Vec<Option<Captain>>,
    pub shots: Ballistics,
    pub smoke: Vec<(Murk, f32)>,
    pub marks: Vec<Mark2>,
    pub log: Log,
    /// The general wind now (m/s, the way it blows): the sea is raised by it, shot flies in it and
    /// captains plan by it. It is set from `weather` every tick (set `weather` to change it); each
    /// ship sails on the wind where she is, puffs and all (`Weather::at`).
    pub wind: (f32, f32),
    /// The wind as it drifts, gusts and comes round as weather passes (ENV-01, ENV-08).
    pub weather: Weather,
    /// The fog and mist over the scene: banks that come down the wind and hide what is in them and
    /// behind them (ENV-22).
    pub fog: Fog,
    /// What each ship knows of the others, written up every tick from what her lookouts see (SGT-02).
    /// Her captain acts on it (CAP-07); yours (the first) is what the chart is drawn from (UI-03).
    pub books: Vec<Book>,
    /// Whether you have been told that each ship is in sight (by ship; none for one never yet seen).
    told_of: Vec<Option<bool>>,
    /// Her officer of the watch has said that the wind heads her: the course given is nearer the
    /// wind than she will lie (said again once she can lie it, and it heads her once more).
    pub headed: bool,
    /// He has said that she is over-pressed, and that a spar of hers is sprung (each said again once she
    /// has been eased, and is so once more).
    pub over_pressed: bool,
    sprung: bool,
    /// What has been told of each ship's rigging and of her heel (by ship).
    aloft: Vec<Aloft>,
    pub cultures: Vec<Culture>,
    pub rng: Rng,
    pub time: f64,
    pub over: Option<String>,
    pub classes: Vec<ShipClass>,
    /// Pairs of ships made fast to each other, and pairs lately cut apart (a, b, until).
    pub fouls: Vec<Foul>,
    pub parted: Vec<(usize, usize, f64)>,
    /// Balls fired whose splash the spotters have yet to see (GUN-20).
    pub falls: Vec<Forecast>,
    /// What the log has told of each ship on the ground (by ship).
    pub ground: Vec<Ground>,
}

/// Bathymetry for the scenarios: open water, a high island to the north
/// with a reef off its point, and a smaller one to the east.
fn depth(x: f32, y: f32) -> f32 {
    let isle = |cx: f32, cy: f32, r: f32, h: f32| {
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / r;
        if d < 1.0 { h * (1.0 - d * d) } else { 0.0 }
    };
    let land = isle(3000.0, 2400.0, 1200.0, 110.0).max(isle(6200.0, 3000.0, 700.0, 40.0));
    let reef = isle(4300.0, 3300.0, 260.0, 58.0);
    if land > 0.0 {
        let coast = 1.0 - (land / 8.0).min(1.0);
        -land + coast * 12.0 - 2.0
    } else {
        60.0 - reef
    }
}

impl Game {
    pub fn new(scenario: Scenario, seed: u64) -> Game {
        Game::new_at(scenario, seed, 10.0)
    }

    /// A scenario beginning at a given hour of the day (the demos use it to show a change of watch).
    pub fn new_at(scenario: Scenario, seed: u64, hour: f64) -> Game {
        let classes = data::load_all();
        let class = |k: &str| classes.iter().find(|c| c.key == k).cloned().unwrap_or_else(|| classes[0].clone());
        let settings = SeaSettings { res: 16.0, tide_range: 2.0, tidal_stream: (0.4, -0.2), steady: (0.05, 0.0), eddy_threshold: 0.8, seed: seed as u32, ..Default::default() };
        let mut sea = Sea::new(512, 512, settings, depth);
        sea.add_whirlpool(Whirlpool::new(4800.0, 2600.0, 40.0, 3.0, 1.0));
        // A fresh breeze from about S by W to begin with; from then on it drifts, gusts and comes round.
        // For fog, a gentle one from N by W.
        let wind = if scenario == Scenario::Fog { weather::vector(-FOG_WIND_OFF, 4.8) } else { (2.0, -8.5) };
        let weather = Weather::new(seed, wind, hour * 3600.0);
        sea.set_time(hour * 3600.0);
        sea.settle(wind);
        let cultures = vec![Culture::new(seed.wrapping_mul(31) + 1), Culture::new(seed.wrapping_mul(31) + 2)];
        let mut g = Game {
            sea,
            ships: Vec::new(),
            captains: Vec::new(),
            shots: Ballistics::new(seed),
            smoke: Vec::new(),
            marks: Vec::new(),
            log: Log::new(400),
            wind,
            weather,
            fog: Fog::new(seed, hour * 3600.0),
            books: Vec::new(),
            told_of: Vec::new(),
            headed: false,
            over_pressed: false,
            sprung: false,
            aloft: Vec::new(),
            cultures,
            rng: Rng::new(seed),
            time: hour * 3600.0,
            over: None,
            classes: classes.clone(),
            fouls: Vec::new(),
            parted: Vec::new(),
            falls: Vec::new(),
            ground: Vec::new(),
        };
        let (you, them): (Vec<(&str, f32, f32, f32)>, Vec<(&str, f32, f32, f32)>) = match scenario {
            Scenario::Action => (vec![("brig_14", 3000.0, 5000.0, 0.4)], vec![("brig_14", 3900.0, 4300.0, 4.7)]),
            Scenario::FrigateDuel => (vec![("frigate_38", 2800.0, 5200.0, 0.4)], vec![("frigate_38", 4000.0, 4200.0, 4.5)]),
            Scenario::Odds => (vec![("sloop_18", 3000.0, 5200.0, 0.3)], vec![("brig_14", 4000.0, 4300.0, 4.6), ("cutter_8", 4400.0, 4700.0, 4.9)]),
            Scenario::Squadron => (vec![("sloop_18", 3000.0, 5200.0, 0.3), ("brig_14", 2840.0, 5330.0, 0.3), ("brig_14", 3170.0, 5330.0, 0.3)], vec![("brig_14", 4000.0, 4300.0, 4.6), ("brig_14", 4160.0, 4440.0, 4.7)]),
            Scenario::TheLine => (vec![("ship_of_the_line_74", 2900.0, 5300.0, 0.4)], vec![("ship_of_the_line_74", 4100.0, 4200.0, 4.5)]),
            // You heading east with the wind on the beam, the brig a couple of cables to windward, the frigate ahead of you standing the other way.
            Scenario::Fog => (vec![("sloop_18", 2600.0, 6300.0, 1.57), ("brig_14", 2560.0, 5900.0, 1.57)], vec![("frigate_38", 3900.0, 6420.0, 4.75)]),
            // You and she standing to the south-eastward with the wind on the beam, she three cables ahead of you.
            Scenario::Squall => (vec![("sloop_18", 1400.0, 5600.0, SQUALL_COURSE)], vec![("brig_14", 1965.0, 5805.0, SQUALL_COURSE)]),
            // (Where they lie and how they head goes by the wind: `form_line`.)
            Scenario::Company(i) => {
                let of = |k| i.and_then(|i| classes.get(i)).map_or(k, |c| c.key.as_str());
                (vec![(of("sloop_18"), 2600.0, 5600.0, 0.0), (of("brig_14"), 2600.0, 5600.0, 0.0), (of("brig_14"), 2600.0, 5600.0, 0.0)], vec![])
            }
            Scenario::FreeSailing(i) => (vec![(classes.get(i).map(|c| c.key.as_str()).unwrap_or("brig_14"), 3000.0, 5000.0, 0.4)], vec![]),
        };
        // The first of yours is the flagship, which you command; the rest sail under captains of their own.
        for (n, (k, x, y, h)) in you.into_iter().enumerate() {
            g.add_ship(&class(k), 0, x, y, h, n == 0);
        }
        for (k, x, y, h) in them {
            g.add_ship(&class(k), 1, x, y, h, false);
        }
        let you = &g.ships[0];
        let line = format!("You command the {} \"{}\", {} ({} guns, {} men). Your people are the {}.", you.name, you.meaning, you.class.name, you.guns.len(), you.class.max_crew, g.cultures[0].adjective);
        g.say(line, Rgb(236, 222, 180));
        let side = |g: &Game, own: bool| -> Vec<String> { g.ships[1..].iter().filter(|s| (s.faction == 0) == own).map(|s| format!("the {} ({})", s.name, s.class.name)).collect() };
        let (consorts, enemies) = (side(&g, true), side(&g, false));
        if !consorts.is_empty() {
            g.say(format!("In company: {}. Signal them from the SIGNALS panel (4).", consorts.join(" and ")), Rgb(236, 222, 180));
        }
        if !enemies.is_empty() {
            let whither = if matches!(scenario, Scenario::Fog | Scenario::Squall) { "eastward" } else { "north-east" };
            g.say(format!("{} of the {} in sight to the {whither}.", enemies.join(" and "), g.cultures[1].name), Rgb(236, 222, 180));
            g.say("Beat to quarters (b), name your mark (n), and fire as they bear (f) or by broadside ([ and ]).", Rgb(170, 170, 180));
        }
        if scenario == Scenario::Fog {
            // A damp forenoon, and a bank close to windward of the brig: thick, and no higher than a frigate's topsail yards.
            g.fog.damp_until = g.time + 3.0 * 3600.0;
            g.fog.mist = 0.3;
            let brig = (g.ships[1].craft.x, g.ships[1].craft.y);
            g.lay_fog(brig, 60.0, 1100.0, 380.0, 20.0, 90.0);
        }
        if scenario == Scenario::Squall {
            g.chase_into_a_squall();
        }
        if matches!(scenario, Scenario::Company(_)) {
            g.form_line();
        }
        // Everyone in sight of each other knows it from the first.
        g.look_out();
        g
    }

    /// The squall scenario: you chase, and she runs. She carries dispatches and has orders to keep out
    /// of an action (as if No. 9 held her for a quarter of an hour), and her captain is known for
    /// carrying on: bold, careless, and not much of a seaman. Her main topmast was sprung in the last
    /// blow and has been fished, under a new main topsail that will stand more than it can; her fore
    /// topsail is an old one. Both have everything set and good way on them, and a squall that blows a
    /// strong gale is a mile and a half to windward, square across where the two of them will be when it
    /// gets there.
    fn chase_into_a_squall(&mut self) {
        for s in &mut self.ships {
            s.orders.sail = 1.0;
            s.set = 1.0;
            let (fwd, _) = s.craft.axes();
            (s.craft.vx, s.craft.vy) = (4.5 * fwd.0, 4.5 * fwd.1);
        }
        self.ships[0].orders.course = Some(self.ships[0].craft.heading);
        if let Some(c) = self.captains[1].as_mut() {
            (c.skill, c.aggression, c.caution, c.discipline) = (0.2, 0.95, 0.05, 1.0);
            if let Some(order) = signals::by_number(9) {
                c.hear(order, 1);
            }
            if let Some(h) = c.held.as_mut() {
                h.left = 900.0;
            }
        }
        for s in &mut self.ships[1].rigging.sails {
            match s.mast {
                Some(0) => (s.canvas.bears, s.spar.bears) = (rigging::CANVAS.0, rigging::SPARS.1),
                Some(1) => (s.canvas.bears, s.spar.bears, s.spar.strain) = (rigging::CANVAS.1, rigging::CANVAS.0, rigging::SPRUNG),
                _ => {}
            }
        }
        let (you, fwd) = (&self.ships[0].craft, self.ships[0].craft.axes().0);
        let there = (you.x + 1500.0 * fwd.0, you.y + 1500.0 * fwd.1);
        self.lay_squall(there, 2700.0, 1800.0, 1800.0, 21.0);
    }

    /// The ships of your side in line ahead astern of you, by the wind on the starboard tack with way on them, and
    /// their captains keeping it, as if No. 2 had been made and obeyed a while ago.
    fn form_line(&mut self) {
        let course = (weather::from_of(self.wind) - ai::pointing(&self.ships[0])).rem_euclid(std::f32::consts::TAU);
        for (i, s) in self.ships.iter_mut().enumerate() {
            let astern = ai::LINE_GAP * i as f32;
            s.craft.x -= astern * course.sin();
            s.craft.y += astern * course.cos();
            (s.craft.heading, s.orders.course) = (course, Some(course));
            (s.craft.vx, s.craft.vy) = (2.2 * course.sin(), -2.2 * course.cos());
            if let Some(c) = self.captains[i].as_mut() {
                (c.line, c.mission) = (Some(Line { on: 0, place: Place::InLine }), Mission::Station(0, astern));
            }
        }
    }

    /// Lay a squall down to windward of a place: its front `off` metres up the wind from there, `half`
    /// metres from its middle to its ends and `deep` from front to rear, blowing `blow` m/s.
    pub fn lay_squall(&mut self, of: (f32, f32), off: f32, half: f32, deep: f32, blow: f32) {
        let from = self.weather.from;
        let at = (of.0 + from.sin() * off, of.1 - from.cos() * off);
        let seed = self.rng.next_u64() as u32;
        self.weather.squalls.lay(Squall::new(seed, at, from, half, deep, blow));
    }

    /// Lay a fog bank down to windward of a place: its near face `off` metres up the wind from there,
    /// `across` and `along` metres from its middle to its ends and faces, `top` metres high, and in
    /// its heart one sees `visibility` metres.
    pub fn lay_fog(&mut self, of: (f32, f32), off: f32, across: f32, along: f32, top: f32, visibility: f32) {
        let from = self.weather.from;
        let up = off + along;
        let at = (of.0 + from.sin() * up, of.1 - from.cos() * up);
        let seed = self.rng.next_u64() as u32;
        self.fog.lay(Bank::new(seed, at, from, across, along, top, visibility));
    }

    pub(crate) fn add_ship(&mut self, class: &ShipClass, faction: u16, x: f32, y: f32, heading: f32, player: bool) {
        let id = self.ships.len();
        let seed = self.rng.next_u64();
        let cap = if player { 220 } else { 130 };
        let mut s = Ship::new(id, class, &self.cultures[faction as usize], faction, x, y, heading, seed, cap, player);
        s.craft.z = self.sea.tide();
        s.craft.scene.clock = Clock::new(SECS, 10.0);
        // Every ship keeps the same time.
        s.craft.scene.clock.start_secs = self.time;
        mess::come_aboard(&mut s);
        let cap = if player { None } else { Some(Captain::from(&s.people[0])) };
        self.ships.push(s);
        self.captains.push(cap);
    }

    pub fn say(&mut self, s: impl Into<String>, c: Rgb) {
        // The minute by whole minutes of the clock (from the hour's fraction it came out a minute
        // short on the stroke of each minute).
        let stamp = format!("{} ", weather::clock(self.time));
        self.log.push(stamp + &s.into(), c);
    }

    pub fn you(&self) -> &Ship {
        &self.ships[0]
    }

    /// Everything in the weather that light struggles through: the fog, and the rain under squalls.
    pub fn veils(&self) -> impl Iterator<Item = &Murk> + Clone + '_ {
        self.fog.murks.iter().chain(&self.weather.squalls.rain)
    }

    /// Is ship `i` in sight from yours (your own always is)?
    pub fn in_sight(&self, i: usize) -> bool {
        i == 0 || self.books.first().is_some_and(|b| b.in_sight(i))
    }

    /// Where you have ship `i`: where she is while she is in sight, where she was last seen once she
    /// is lost, and nowhere if you never saw her.
    pub fn place_of(&self, i: usize) -> Option<(f32, f32)> {
        if self.in_sight(i) {
            return self.ships.get(i).map(|s| (s.craft.x, s.craft.y));
        }
        self.books.first().and_then(|b| b.get(i)).map(|r| (r.x, r.y))
    }

    pub fn mark_of(&self, id: usize) -> Option<Mark> {
        let s = self.ships.get(id)?;
        Some(Mark { x: s.craft.x, y: s.craft.y, vx: s.craft.vx, vy: s.craft.vy, z: self.sea.tide() })
    }

    /// Advance the world one tick.
    pub fn tick(&mut self) {
        let dt = SECS as f32;
        self.time += SECS;
        // The wind drifts, gusts and comes round (ENV-01, ENV-08), and squalls come down it (ENV-04);
        // the officer of the watch says so.
        self.weather.step(self.time, dt);
        self.weather.brew((self.ships[0].craft.x, self.ships[0].craft.y));
        self.wind = self.weather.wind;
        self.weather_news();
        self.look_to_windward();
        self.squall_news();
        // Fog and mist come and go on it (ENV-22), and every ship's lookouts look about them.
        self.fog.step(self.time, dt, self.wind, (self.ships[0].craft.x, self.ships[0].craft.y));
        self.fog_news(dt);
        self.look_out();
        self.sight_news();
        self.sea.step(dt, self.wind);
        // Each ship has the wind where she is: the general wind with the puff or lull on her, or a squall's.
        let airs: Vec<(f32, f32)> = self.ships.iter().map(|s| self.weather.at(s.craft.x, s.craft.y)).collect();
        for i in 0..self.ships.len() {
            let enemy = |f: &Foul| self.ships[f.a].faction != self.ships[f.b].faction;
            self.ships[i].fast = self.fouled(i).is_some_and(enemy);
            self.ships[i].fouled = self.fouled(i).is_some();
        }
        // Captains decide (by the general wind: they do not plan by the puffs, but in a squall they have its wind to steer by), each on what his own lookouts have seen (CAP-07).
        let truth: Vec<Contact> = self
            .ships
            .iter()
            .map(|s| Contact {
                id: s.id,
                x: s.craft.x,
                y: s.craft.y,
                heading: s.craft.heading,
                vx: s.craft.vx,
                vy: s.craft.vy,
                faction: s.faction,
                struck: s.struck,
                hurt: ai::hurt(s),
                fighters: crate::crew::boarding_party(&s.people, &|i| s.able(&s.people[i]), 999).len(),
                seen: true,
                length: s.craft.length,
                close: ai::pointing(s),
                helpless: s.craft.state != craft::Floating::Afloat,
                leads: s.player,
                flies: s.flying.as_ref().map(|f| f.id),
                turn: s.turn,
            })
            .collect();
        for i in 0..self.ships.len() {
            if self.captains[i].is_none() {
                continue;
            }
            let contacts = self.known_to(i, &truth);
            let squall = self.weather.squalls.gust(self.ships[i].craft.x, self.ships[i].craft.y) > 0.2;
            let wind = if squall { airs[i] } else { self.wind };
            if let Some(cap) = self.captains[i].as_mut() {
                let was = cap.enough;
                ai::command(cap, &mut self.ships[i], &contacts, &self.sea, wind, dt);
                if was.is_some() != cap.enough.is_some() {
                    self.had_enough(i, was);
                }
            }
        }
        // Ships work: helm, sail, guns. Guns cannot be laid on a mark that fog or rain hides.
        for i in 0..self.ships.len() {
            self.ships[i].blind = self.ships[i].orders.target.is_some_and(|t| t < self.ships.len() && glass::weather_hides(self, i, t).is_some());
        }
        let marks: Vec<Option<Mark>> = (0..self.ships.len()).map(|i| self.ships[i].orders.target.filter(|_| !self.ships[i].blind).and_then(|t| self.mark_of(t))).collect();
        for i in 0..self.ships.len() {
            let fired = self.ships[i].step(dt, &self.sea, airs[i], marks[i]);
            for s in fired {
                self.marks.push(Mark2 { at: s.pos, ch: '*', fg: Rgb(255, 214, 120), ttl: 1.0 });
                self.smoke.push((Murk { x: s.pos[0], y: s.pos[1], radius: 10.0, top: 20.0, visibility: 40.0 }, 90.0));
                // Every other ship within earshot hears the gun (PSY-02); her own people are used to her.
                for j in 0..self.ships.len() {
                    if j != i {
                        self.ships[j].hear_bang(s.pos[0], s.pos[1], 1.0);
                    }
                }
                self.expect_fall(&s);
                self.shots.fire(s);
            }
        }
        self.rigging_news();
        // Hulls float, sail and roll; their people live, and get wet if it rains on them (ENV-21).
        for (s, air) in self.ships.iter_mut().zip(&airs) {
            s.craft.step(&self.sea, *air);
            let rain = self.weather.squalls.rains(s.craft.x, s.craft.y);
            if rain > 0.0 {
                tidings::rain_on(s, rain, dt);
            }
        }
        self.collide_ships();
        self.foul_step(dt);
        self.melee_step(dt);
        self.signal_step(dt);
        // Shot in flight.
        let flying = self.shots.shots.clone();
        {
            let mut bodies: Vec<Body> = self.ships.iter_mut().map(|s| s.craft.body(s.id)).collect();
            self.shots.step(dt, Some(&self.sea), self.wind, &mut bodies);
        }
        let events = std::mem::take(&mut self.shots.events);
        for s in self.ships.iter_mut() {
            s.craft.take_hits(s.id, &events, &self.sea);
        }
        self.hits(&events, &flying);
        self.news();
        self.word_from_abroad();
        // Smoke drifts on the wind where it hangs, and thins; flashes fade.
        for (m, ttl) in &mut self.smoke {
            let air = self.weather.at(m.x, m.y);
            m.x += air.0 * dt;
            m.y += air.1 * dt;
            m.radius += 0.25 * dt;
            *ttl -= dt;
        }
        self.smoke.retain(|(_, t)| *t > 0.0);
        for m in &mut self.marks {
            m.ttl -= dt;
        }
        self.marks.retain(|m| m.ttl > 0.0);
        // The spotters call the fall of shot, and the guns take heed (GUN-20, SGT-18).
        let now = self.time;
        self.resolve_falls();
        for i in 0..self.ships.len() {
            if let Some(call) = self.ships[i].call_fall(now) {
                if self.ships[i].player {
                    self.say(format!("Fall of shot: {call}"), Rgb(200, 215, 235));
                }
            }
        }
        self.check_end();
        // A ship that struck with boarders on her deck is taken as a prize (after the end is judged, so that a victory is still a victory).
        self.prize_step();
    }

    /// A ball just fired: the dry run of its flight, so that the spotters know when and where to
    /// look for its splash (GUN-20).
    fn expect_fall(&mut self, s: &Shot) {
        let Some(owner) = s.owner else { return };
        let track = tachyon::ballistics::trajectory(s.mass, s.pos, s.vel, self.wind, self.sea.tide(), 0.25, 40.0);
        let due = self.time + (track.len().saturating_sub(1) as f64 * 0.25 - 0.125).max(0.0);
        self.falls.push(Forecast { shooter: owner, target: self.ships[owner].orders.target, track, due });
    }

    /// The ball that has struck ship `body` at a place, if that is where it came aboard her: its place among
    /// `flying`, all that were in the air as the tick began. It is the one whose way since then passes there
    /// (the engine does not say whose a strike is).
    fn ball_that_struck(&self, flying: &[Shot], body: usize, at: V3) -> Option<usize> {
        let dot = |u: V3, v: V3| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
        let off = |s: &Shot| {
            let (way, to) = (s.vel.map(|v| v * SECS as f32), [at[0] - s.pos[0], at[1] - s.pos[1], at[2] - s.pos[2]]);
            let t = (dot(to, way) / dot(way, way).max(1e-6)).clamp(0.0, 1.0);
            let miss = [to[0] - t * way[0], to[1] - t * way[1], to[2] - t * way[2]];
            dot(miss, miss).sqrt()
        };
        let (k, near) = flying.iter().map(off).enumerate().min_by(|a, b| a.1.total_cmp(&b.1))?;
        let craft = &self.ships[body].craft;
        let was = craft.placement().to_local(flying[k].pos).map(|v| v.floor() as i32);
        (near < ON_ITS_WAY && !craft.in_footprint(was[0], was[1])).then_some(k)
    }

    /// What befell men aboard a ship not their own is known at home soon after.
    fn word_from_abroad(&mut self) {
        for i in 0..self.ships.len() {
            for (of, what) in std::mem::take(&mut self.ships[i].abroad) {
                if let Some(home) = self.ships.get_mut(of.0) {
                    tidings::from_abroad(home, of, what);
                }
            }
        }
    }

    /// The balls due down by now come down on the sea: a ball that would have struck some ship is
    /// no splash to call (the strike is told in the log); the rest her spotter notes, how far over
    /// or short of her mark and how far to either side, the mark as she lies now.
    fn resolve_falls(&mut self) {
        let now = self.time;
        let (due, rest): (Vec<Forecast>, Vec<Forecast>) = std::mem::take(&mut self.falls).into_iter().partition(|f| f.due <= now);
        self.falls = rest;
        let sea = self.sea.tide();
        for f in due {
            let Some(t) = f.target.and_then(|t| self.ships.get(t)) else { continue };
            let struck = self.ships.iter().filter(|s| s.id != f.shooter).any(|s| matches!(fall::judge(&f.track, sea, s), fall::Verdict::Hull | fall::Verdict::Rigging(_)));
            if struck {
                continue;
            }
            let land = *f.track.last().unwrap_or(&f.track[0]);
            // Nobody can call it if it fell in fog or rain, or if they hide the mark it is to be called against.
            if !glass::shows_through(self, f.shooter, land) || glass::weather_hides(self, f.shooter, t.id).is_some() {
                continue;
            }
            let (from, mark) = ((self.ships[f.shooter].craft.x, self.ships[f.shooter].craft.y), (t.craft.x, t.craft.y));
            let (along, across) = fall::miss(from, mark, (land[0], land[1]));
            let range = (mark.0 - from.0).hypot(mark.1 - from.1);
            self.ships[f.shooter].spotted.push(Splash { when: now, target: f.target, along, across, range });
        }
    }

    /// What shot did (`flying`: all that was in the air as the tick began): splinters among the men, guns
    /// dismounted, men struck, and the people who sent it the prouder.
    fn hits(&mut self, events: &[ShotEvent], flying: &[Shot]) {
        let mut struck = vec![0u32; self.ships.len()];
        let mut home: Vec<usize> = Vec::new();
        for e in events {
            match e {
                ShotEvent::Struck { body, cell, energy, through, .. } => {
                    struck[*body] += 1;
                    let at = self.ships[*body].craft.placement().cell_to_world(*cell);
                    self.ships[*body].hear_bang(at[0], at[1], 1.5);
                    if let Some(ball) = self.ball_that_struck(flying, *body, at).filter(|k| !home.contains(k)) {
                        home.push(ball);
                        self.strikes_home(flying[ball].owner, *body);
                    }
                    self.marks.push(Mark2 { at, ch: '#', fg: Rgb(255, 150, 60), ttl: 3.0 });
                    // Splinters: a ball through oak throws a spray of jagged
                    // wood inboard, which did more killing than the shot.
                    if *through || *energy > 30_000.0 {
                        let n = (energy / 40_000.0).clamp(0.5, 6.0);
                        self.splinters(*body, *cell, n);
                    }
                }
                ShotEvent::HitThing { body, thing, cell, energy, .. } => {
                    let ship = &mut self.ships[*body];
                    let kind = ship.craft.scene.things.get(*thing).map(|t| ship.craft.scene.things.kind_of(t).name.clone());
                    match kind.as_deref() {
                        Some("long gun") | Some("carronade") => {
                            if let Some(g) = ship.layout.guns.iter().position(|g| g.pos == *cell) {
                                if *energy > 60_000.0 && !ship.guns[g].disabled {
                                    ship.guns[g].disabled = true;
                                    let msg = format!("A gun of the {} is dismounted.", ship.name);
                                    self.say(msg, Rgb(240, 160, 90));
                                }
                            }
                        }
                        _ if ship.craft.scene.life.get(*thing).is_some() => {
                            // He soaks up little of the ball's energy, but it takes off what it touches.
                            let force = (400.0 + energy / 20.0).min(3000.0);
                            if let Some(what) = wound(ship, *thing, DamageKind::Blunt, force, &mut self.rng) {
                                let who = ship.craft.scene.life.name(&ship.craft.scene.things, *thing);
                                ship.notes.push(crate::ship::Note { text: format!("{who} is struck by round shot: {what}."), urgent: false });
                            }
                        }
                        _ => {}
                    }
                }
                ShotEvent::Splash { at, .. } => {
                    for s in self.ships.iter_mut() {
                        s.hear_bang(at[0], at[1], 0.5);
                    }
                    self.marks.push(Mark2 { at: *at, ch: 'o', fg: Rgb(225, 240, 250), ttl: 3.0 });
                }
                ShotEvent::Ricochet { at, .. } => self.marks.push(Mark2 { at: *at, ch: '^', fg: Rgb(225, 240, 250), ttl: 2.0 }),
                _ => {}
            }
        }
        for (i, n) in struck.iter().enumerate() {
            // What becomes of a ship you cannot see you do not know.
            if *n > 0 && self.in_sight(i) {
                let c = if i == 0 { Rgb(240, 140, 110) } else { Rgb(230, 200, 140) };
                let msg = format!("The {} is struck {} time{}.", self.ships[i].name, n, if *n > 1 { "s" } else { "" });
                self.say(msg, c);
            }
        }
    }

    /// A ball of ship `from`'s has struck ship `to`: if she is an enemy, and no fog or rain hides her, it does
    /// those good who sent it to see it strike (PSY-05).
    fn strikes_home(&mut self, from: Option<usize>, to: usize) {
        let Some(from) = from.filter(|&f| self.ships[f].faction != self.ships[to].faction) else { return };
        if glass::weather_hides(self, from, to).is_none() {
            let s = &mut self.ships[from];
            s.appraise_who(Event::ShotHome, 2.0 / s.guns.len() as f32, Ship::sees_out);
        }
    }

    /// The men on a deck within two cells of a place on it, nearest first, and how near.
    fn men_by(&self, ship: usize, cell: Pos) -> Vec<(ThingId, i32)> {
        let scene = &self.ships[ship].craft.scene;
        let mut near: Vec<(ThingId, i32)> = scene
            .life
            .creatures
            .iter()
            .filter(|c| c.alive)
            .filter_map(|c| scene.things.get(c.thing).map(|t| (c.thing, t.pos())))
            .filter(|(_, p)| p.z == cell.z && p.dist2d(cell) <= 2)
            .map(|(id, p)| (id, p.dist2d(cell)))
            .collect();
        near.sort_by_key(|(_, d)| *d);
        near
    }

    /// Splinters fly from a struck cell into the men near it.
    fn splinters(&mut self, ship: usize, cell: Pos, intensity: f32) {
        let near = self.men_by(ship, cell);
        let s = &mut self.ships[ship];
        let most = intensity.ceil().clamp(1.0, 3.0) as usize;
        let mut hit = 0;
        for (id, d) in near {
            if hit >= most {
                break;
            }
            if self.rng.chance(0.3 * intensity.min(2.0) / (1.0 + d as f32)) {
                let force = 8.0 + self.rng.f32() * 28.0 * intensity.min(2.0);
                if let Some(what) = wound(s, id, DamageKind::Point, force, &mut self.rng) {
                    let who = s.craft.scene.life.name(&s.craft.scene.things, id);
                    s.notes.push(crate::ship::Note { text: format!("{who} is struck by a splinter: {what}."), urgent: false });
                }
                hit += 1;
            }
        }
    }

    /// Pass on what happened aboard the player's ship (and the big news from others).
    fn news(&mut self) {
        let mut lines: Vec<(String, Rgb)> = Vec::new();
        let now = self.time;
        self.ground.resize(self.ships.len(), Ground::default());
        let in_sight: Vec<bool> = (0..self.ships.len()).map(|i| self.in_sight(i)).collect();
        for (i, s) in self.ships.iter_mut().enumerate() {
            // Another ship going about, or failing to (SAIL-08): of your own your people's notes tell.
            for seen in s.seen.drain(..).filter(|_| i > 0 && in_sight[i]) {
                let bad = !matches!(seen, Seen::Goes(_));
                lines.push((format!("The {} {}{}", s.name, seen.words(), if bad { "!" } else { "." }), if bad { Rgb(255, 200, 120) } else { Rgb(200, 200, 210) }));
            }
            for n in s.notes.drain(..) {
                if i == 0 || n.urgent {
                    lines.push((n.text, if n.urgent { Rgb(255, 200, 120) } else { Rgb(200, 200, 210) }));
                }
            }
            // A ship pounding on a bank (a puff drives her on, she lifts off, she strikes again) is
            // told once: she takes the ground, and she floats off when she has stayed off a while.
            let ground = &mut self.ground[i];
            for e in s.craft.events.drain(..) {
                let t = match e {
                    CraftEvent::Grounded { speed, .. } => {
                        ground.off_since = None;
                        (!std::mem::replace(&mut ground.told, true)).then(|| format!("The {} takes the ground at {:.1} knots!", s.name, speed * 1.944))
                    }
                    CraftEvent::Refloated => {
                        ground.off_since = Some(now);
                        None
                    }
                    CraftEvent::Foundered => Some(format!("The {} is going down!", s.name)),
                    CraftEvent::Holed { below_water: true, .. } => Some(format!("The {} is holed below the waterline.", s.name)),
                    CraftEvent::Collided { impulse, .. } if impulse > 2e4 => Some(format!("The {} runs aboard another ship!", s.name)),
                    _ => None,
                };
                if let Some(t) = t.filter(|_| in_sight[i]) {
                    lines.push((t, Rgb(255, 170, 110)));
                }
            }
            if ground.told && s.craft.state == tachyon::craft::Floating::Afloat && ground.off_since.is_some_and(|t| now - t >= OFF_THE_GROUND) {
                *ground = Ground::default();
                if in_sight[i] {
                    lines.push((format!("The {} floats off.", s.name), Rgb(255, 170, 110)));
                }
            }
            let life_events = std::mem::take(&mut s.craft.scene.life.events);
            for e in &life_events {
                // (A fall through a hole in the deck hurts as shot does.)
                if let LifeEvent::Fell { who, injury: Some(hurt), .. } = e {
                    tidings::struck(s, *who, how_badly(hurt));
                }
                let show = match e {
                    LifeEvent::Died { .. } => in_sight[i],
                    LifeEvent::Collapsed(_) => i == 0,
                    _ => false,
                };
                if show {
                    let t = s.craft.scene.life.narrate(&s.craft.scene.things, e);
                    let ship = if i == 0 { String::new() } else { format!(" (the {})", s.name) };
                    lines.push((format!("{t}{ship}"), Rgb(230, 110, 100)));
                }
            }
        }
        for (t, c) in lines {
            self.say(t, c);
        }
    }

    /// The captain of ship `i` has just broken off the action, or has come back to it (`was`: why he had
    /// kept away till now) (CAP-09): the log says so, if you can see her.
    fn had_enough(&mut self, i: usize, was: Option<Enough>) {
        let Some(cap) = self.captains[i].as_ref().filter(|_| self.in_sight(i)) else { return };
        let who = if i == 0 { "Your lieutenant".into() } else { format!("The {}", self.ships[i].name) };
        let line = match (cap.enough, cap.mission) {
            (Some(why), _) => format!("{who} breaks off the action: {}.", why.words()),
            (None, Mission::Engage(_) | Mission::Chase(_) | Mission::Board(_)) => {
                let heart = if was.is_some_and(|w| w.heart < LIFTED) { ": her people have taken heart" } else { "" };
                format!("{who} comes back into the action{heart}.")
            }
            _ => return,
        };
        self.say(line, URGENT);
    }

    /// The officer of the watch on the wind (ENV-08): a shift as it comes round and once it has,
    /// the breeze freshening or moderating, and a course of yours the wind has headed (one nearer
    /// the wind than she will lie: she is taken aback and loses way unless you bear up for it).
    /// Not said while your lieutenant has the deck: he lays his own courses.
    fn weather_news(&mut self) {
        for line in self.weather.news(SECS as f32) {
            self.say(line, weather::SKY);
        }
        let Some(you) = self.ships.first() else { return };
        let Some(course) = you.orders.course.filter(|_| !you.orders.heave_to && !you.struck && you.about.is_none() && self.captains[0].is_none()) else {
            self.headed = false;
            return;
        };
        // (By the wind of a squall while one is on her.)
        let (x, y) = (you.craft.x, you.craft.y);
        let from = if self.weather.squalls.gust(x, y) > 0.5 { weather::from_of(self.weather.at(x, y)) } else { self.weather.from };
        let close = ai::pointing(you);
        let off = wrap(course - from);
        if !self.headed && off.abs() < close - 2f32.to_radians() {
            self.headed = true;
            let best = from + off.signum() * close;
            let line = format!("The wind heads her: with it at {} she will lie no nearer than {}, not {} as ordered.", points(from), points(best), points(course));
            self.say(line, weather::SKY);
        } else if self.headed && off.abs() > close + 3f32.to_radians() {
            self.headed = false;
        }
    }

    /// The officer of the watch on the fog (ENV-22): a bank in sight and whether it is coming down on
    /// you, the fog closing round you, and clear of it again.
    fn fog_news(&mut self, dt: f32) {
        let you = &self.ships[0];
        let eye = glass::above_sea(glass::deck_eye(you), self.sea.tide());
        let (at, vel) = ((you.craft.x, you.craft.y), (you.craft.vx, you.craft.vy));
        self.fog.look_round(eye, dt);
        for line in self.fog.news(at, vel, self.wind, dt) {
            self.say(line, weather::SKY);
        }
    }

    /// What each ship's own lookouts have seen coming down the wind, for her captain to reckon with (ENV-04).
    fn look_to_windward(&mut self) {
        let none = self.weather.squalls.all.is_empty();
        for i in 0..self.ships.len() {
            let c = &self.ships[i].craft;
            let coming = if none { None } else { self.weather.squalls.coming((c.x, c.y), (c.vx, c.vy), glass::calls_weather_at(self, i)) };
            self.ships[i].coming = coming;
        }
    }

    /// The officer of the watch on squalls (ENV-04): one sighted, and when it will strike; close aboard,
    /// and whether she is snugged down for it; striking, and gone by.
    fn squall_news(&mut self) {
        if self.weather.squalls.all.is_empty() {
            return;
        }
        let you = &self.ships[0];
        let (at, vel, set) = ((you.craft.x, you.craft.y), (you.craft.vx, you.craft.vy), you.ordered_sail());
        let sees = glass::calls_weather_at(self, 0);
        for (line, urgent) in self.weather.squalls.news(at, vel, set, sees) {
            self.say(line, if urgent { URGENT } else { weather::SKY });
        }
    }

    /// What a press of sail does (SAIL-12), told in the log: of your own ship as it happens, that she is
    /// over-pressed, laid over, and what gives aloft; of another, how she lies and what she has lost,
    /// as soon as you have her in sight to see it. A topmast that goes comes down on the men under it.
    fn rigging_news(&mut self) {
        self.aloft.resize_with(self.ships.len(), Aloft::default);
        let press = self.ships[0].press;
        if press > rigging::PRESSED && !self.over_pressed {
            self.over_pressed = true;
            // For the wind she has, or the squall that has struck and is getting up yet.
            let you = &self.ships[0];
            let wind = you.coming.filter(|c| c.secs < 10.0).map_or(you.felt, |c| c.blow.max(you.felt));
            let bears = crate::screen::sail_words(rigging::carries(wind));
            self.say(format!("She is over-pressed! In this wind she will bear {bears}, no more."), URGENT);
        } else if press < 0.9 {
            (self.over_pressed, self.sprung) = (false, false);
        }
        for i in 0..self.ships.len() {
            for g in std::mem::take(&mut self.ships[i].gave) {
                if let Gave::Fell(spar, Some(mast)) = g {
                    self.top_hamper(i, mast, spar);
                }
                if i == 0 {
                    let (line, c) = match g {
                        Gave::Split(sail) => (format!("The {sail} splits!"), CARRIED_AWAY),
                        // The first is warning enough.
                        Gave::Sprung(_) if std::mem::replace(&mut self.sprung, true) => continue,
                        Gave::Sprung(spar) => (format!("The {spar} is sprung! Aloft they will not stand much more of this."), URGENT),
                        Gave::Fell(spar, Some(_)) => (format!("The {spar} goes over the side, and all it carried! The wreck tows alongside: cut it away!"), CARRIED_AWAY),
                        Gave::Fell(spar, None) => (format!("The {spar} carries away, and tows alongside!"), CARRIED_AWAY),
                        Gave::Cleared => ("The wreck is cut away.".into(), weather::SKY),
                        Gave::Bent(sail) => (format!("The topmen have bent a new {sail}."), weather::SKY),
                    };
                    self.say(line, c);
                }
            }
            if !self.in_sight(i) || self.ships[i].craft.state == craft::Floating::Foundered {
                continue;
            }
            let s = &self.ships[i];
            let (heel, was) = (s.heel.abs(), self.aloft[i].heel);
            let over = if heel > BEAM_ENDS { 2 } else if heel > LAID_OVER { was.max(1) } else if heel < 0.5 * LAID_OVER { 0 } else { was };
            let seen: Vec<u8> = s.rigging.sails.iter().map(|x| if x.spar.gone() { 2 } else { x.canvas.gone() as u8 }).collect();
            let told = std::mem::replace(&mut self.aloft[i], Aloft { heel: over, sails: seen.clone() });
            let now = |n: u8| -> Vec<String> {
                let new = s.rigging.sails.iter().enumerate().filter(|&(k, _)| seen[k] == n && told.sails.get(k).copied().unwrap_or(0) < n);
                new.map(|(_, x)| format!("her {}", if n == 2 { x.spar.name } else { x.canvas.name })).collect()
            };
            let mut lines = Vec::new();
            if over > was {
                let who = if i == 0 { "She".to_string() } else { format!("The {}", s.name) };
                lines.push(if over == 2 { format!("{who} is on her beam ends!") } else { format!("{who} is laid over, her lee rail under!") });
            }
            if i > 0 {
                let (split, gone) = (now(1), now(2));
                if !gone.is_empty() {
                    lines.push(format!("The {} has lost {}!", s.name, gone.join(" and ")));
                }
                if !split.is_empty() {
                    lines.push(format!("The {} has split {}.", s.name, split.join(" and ")));
                }
            }
            for l in lines {
                self.say(l, CARRIED_AWAY);
            }
        }
    }

    /// A topmast of ship `i` comes down, and on some of the men about the foot of the mast (SAIL-12).
    fn top_hamper(&mut self, i: usize, mast: usize, spar: &str) {
        let Some(&foot) = self.ships[i].layout.masts.get(mast) else { return };
        for (id, _) in self.men_by(i, foot) {
            if !self.rng.chance(0.2) {
                continue;
            }
            let force = 40.0 + 160.0 * self.rng.f32();
            let s = &mut self.ships[i];
            if let Some(what) = wound(s, id, DamageKind::Blunt, force, &mut self.rng) {
                let who = s.craft.scene.life.name(&s.craft.scene.things, id);
                s.notes.push(crate::ship::Note { text: format!("{who} is struck by the {spar} as it falls: {what}."), urgent: false });
            }
        }
    }

    /// Every ship's lookouts look for every other ship, and her book is written up (SGT-02).
    pub fn look_out(&mut self) {
        let n = self.ships.len();
        self.books.resize_with(n, Book::default);
        for i in 0..n {
            for j in (0..n).filter(|&j| j != i) {
                let seen = glass::lookout(self, i, j);
                let c = &self.ships[j].craft;
                let at = Fix { x: c.x, y: c.y, heading: c.heading, vx: c.vx, vy: c.vy, turn: self.ships[j].turn };
                self.books[i].observe(j, seen, at, self.time);
            }
            self.books[i].age(self.time);
        }
    }

    /// What the captain of ship `i` has to go by, of all that is (`truth`): his own ship; the ships
    /// in sight as they are; one lost to sight where she should be by her last course and speed, for
    /// as long as he reckons her on ([`ai::RECKON`]); nothing of one he has given up or never seen.
    fn known_to(&self, i: usize, truth: &[Contact]) -> Vec<Contact> {
        truth
            .iter()
            .filter_map(|c| {
                if c.id == i {
                    return Some(*c);
                }
                let r = self.books[i].get(c.id)?;
                if r.kind != Kind::Lost {
                    return Some(Contact { turn: r.turn, ..*c });
                }
                let (x, y) = r.reckoned(self.time);
                (self.time - r.seen_at < ai::RECKON).then_some(Contact { x, y, heading: r.heading, vx: r.vx, vy: r.vy, seen: false, flies: None, turn: r.turn, ..*c })
            })
            .collect()
    }

    /// Your lookouts on the ships about you: one lost to sight, and in what; one found again; and a
    /// sail not seen before.
    fn sight_news(&mut self) {
        let you = &self.ships[0];
        let tide = self.sea.tide();
        let eye = glass::above_sea(glass::mast_eye(you, tide), tide);
        let mut lines: Vec<(String, Rgb)> = Vec::new();
        let first = self.told_of.is_empty();
        self.told_of.resize(self.ships.len(), None);
        for j in 1..self.ships.len() {
            let Some(r) = self.books[0].get(j) else { continue };
            let now = r.kind != Kind::Lost;
            let was = self.told_of[j].replace(now);
            if first || was == Some(now) || self.ships[j].craft.state == craft::Floating::Foundered {
                continue;
            }
            let s = &self.ships[j];
            let (dx, dy) = (r.x - you.craft.x, r.y - you.craft.y);
            let place = format!("bearing {}, {}", points(dx.atan2(-dy)), glass::range_words(dx.hypot(dy)));
            let c = if s.faction == you.faction { Rgb(180, 210, 170) } else { Rgb(240, 180, 130) };
            let there = [r.x, r.y, 3.0];
            let hidden = if fog::through(&self.fog.murks, eye, there) < 0.2 {
                " in the fog"
            } else if fog::through(self.veils(), eye, there) < 0.2 {
                " in the rain"
            } else {
                ""
            };
            lines.push(match (now, was) {
                (true, None) => (format!("Sail ho! The {} ({}), {place}.", s.name, s.class.name), c),
                (true, _) => (format!("The {} is in sight again, {place}.", s.name), c),
                (false, _) => (format!("We lose the {}{hidden}: last seen {place}.", s.name), c),
            });
        }
        for (l, c) in lines {
            self.say(l, c);
        }
    }

    fn check_end(&mut self) {
        if self.over.is_some() || self.ships.len() < 2 {
            return;
        }
        let you = &self.ships[0];
        // The enemy is every ship not of your side; ships in company with you do not count.
        let mut enemies = self.ships.iter().filter(|s| s.faction != you.faction).peekable();
        if you.craft.state == tachyon::craft::Floating::Foundered {
            self.over = Some(format!("The {} has gone down under you.", you.name));
        } else if you.struck {
            self.over = Some("You have struck your colours.".into());
        } else if enemies.peek().is_some() && enemies.all(|s| s.struck || s.craft.state == tachyon::craft::Floating::Foundered) {
            self.over = Some("The enemy has struck to you. A victory!".into());
        }
        if let Some(o) = self.over.clone() {
            self.say(o, Rgb(255, 230, 150));
        }
    }

    /// The player strikes his colours.
    pub fn strike(&mut self) {
        self.ships[0].struck = true;
        self.ships[0].orders.fire = Fire::Hold;
    }
}

/// How badly a man is hurt by a wound, to himself and to those who see it: from a quarter, for a graze, to 1
/// for a limb carried away, a bone broken or a wound as deep as that, or half as deep in his vitals.
fn how_badly(hurt: &Injury) -> f32 {
    let deep = |&(part, _, _, severity): &(usize, WoundKind, Tissue, f32)| if hurt.organ == Some(part) { 4.0 * severity } else { 2.0 * severity };
    if hurt.severed.is_some() { 1.0 } else { hurt.wounds.iter().map(deep).fold(0.25, f32::max).min(1.0) }
}

/// Put a shot or splinter wound into a man's body; says what it did. He feels it, and so do those who see it.
pub fn wound(ship: &mut Ship, id: ThingId, kind: DamageKind, force: f32, rng: &mut Rng) -> Option<String> {
    let life = &mut ship.craft.scene.life;
    let ci = life.creatures.iter().position(|c| c.thing == id && c.alive)?;
    let sp = life.creatures[ci].species as usize;
    let plan = life.species[sp].plan.clone();
    let c = &mut life.creatures[ci];
    let part = c.body.pick_part(&plan, Height::High, rng)?;
    let inj = c.body.strike(&plan, part, kind, force, rng);
    c.mind.alarmed = true;
    tidings::struck(ship, id, how_badly(&inj));
    let name = |i: usize| plan.parts[i].name.clone();
    Some(match (inj.severed, inj.organ, inj.worst()) {
        (Some(p), _, _) => format!("his {} is carried away", name(p)),
        (None, Some(o), _) => format!("through the {} into the {}", name(part), name(o)),
        (None, None, Some((p, k, _, sev))) => {
            let how = match k {
                WoundKind::Bruise => "bruised",
                WoundKind::Cut => "cut",
                WoundKind::Puncture => "pierced",
                WoundKind::Fracture => "broken",
                WoundKind::Burn => "burned",
            };
            let deep = if sev > 0.6 { "badly " } else if sev < 0.25 { "lightly " } else { "" };
            format!("the {} {deep}{how}", name(p))
        }
        _ => "a graze".into(),
    })
}

#[allow(dead_code)]
pub fn role_name(r: Role) -> &'static str {
    r.name()
}

impl Game {
    /// Is ship `i` fouled with another?
    pub fn fouled(&self, i: usize) -> Option<&Foul> {
        self.fouls.iter().find(|f| f.a == i || f.b == i)
    }

    /// Ships that run aboard each other. Hard collisions knock them apart
    /// (and tell in the log); a slow meeting at the rails fouls them
    /// instead, and a fouled pair is held by `foul_step`, not pushed apart.
    fn collide_ships(&mut self) {
        let n = self.ships.len();
        self.parted.retain(|p| p.2 > self.time);
        for i in 0..n {
            for j in i + 1..n {
                if self.fouls.iter().any(|f| f.has(i, j)) {
                    continue;
                }
                let (left, right) = self.ships.split_at_mut(j);
                let (a, b) = (&mut left[i], &mut right[0]);
                let reach = 0.5 * (a.craft.length.max(a.craft.beam) + b.craft.length.max(b.craft.beam));
                let (dx, dy) = (b.craft.x - a.craft.x, b.craft.y - a.craft.y);
                let d = (dx * dx + dy * dy).sqrt();
                if d > reach {
                    continue;
                }
                // Closing speed along the line of centres, before the knock.
                let closing = -((b.craft.vx - a.craft.vx) * dx + (b.craft.vy - a.craft.vy) * dy) / d.max(0.1);
                let (na, nb) = (a.craft.events.len(), b.craft.events.len());
                craft::collide(&mut [&mut a.craft, &mut b.craft]);
                for e in a.craft.events[na..].iter_mut() {
                    if let CraftEvent::Collided { other, .. } = e {
                        *other = j;
                    }
                }
                for e in b.craft.events[nb..].iter_mut() {
                    if let CraftEvent::Collided { other, .. } = e {
                        *other = i;
                    }
                }
                let Some(at) = foul::new_contact(&a.craft, na) else { continue };
                if closing >= foul::FOUL_SPEED {
                    // A hard blow: it damages and parts them as it always did, and they do not foul on the rebound.
                    self.parted.push((i, j, self.time + foul::COOLDOWN));
                }
                if closing <= 0.0 || self.parted.iter().any(|p| p.0 == i && p.1 == j) {
                    continue;
                }
                if let Some(f) = foul::try_foul(&self.ships, i, j, at, closing, self.time) {
                    // Slow: no thunder, they are fouled. Drop the knock's event.
                    for k in [i, j] {
                        self.ships[k].craft.events.retain(|e| !matches!(e, CraftEvent::Collided { .. }));
                        self.ships[k].orders.cut_free = false;
                    }
                    let (na, nb) = (self.ships[i].name.clone(), self.ships[j].name.clone());
                    self.say(format!("The {na} and the {nb} come together rail to rail, and foul."), Rgb(255, 170, 110));
                    self.fouls.push(f);
                }
            }
        }
    }

    /// Flags are made out by the ships that can see them: each, with her own
    /// best lookout, takes a time set by the range (counted only while the
    /// flags are plain enough to read, so smoke or fog stops it) (SIG-05).
    /// Then a ship of the signaller's side that it was made to answers, and her
    /// captain does as it says (SIG-03, SIG-04); the enemy makes it out and
    /// does nothing (SIG-11). A hoist comes down once all it was made to have
    /// answered it.
    fn signal_step(&mut self, dt: f32) {
        let n = self.ships.len();
        // A signal of yours that has come down: with some ship it was made to not having made it out; or the word for
        // those who have, to wear all together.
        if let Some(fly) = self.ships[0].lowered.take() {
            if fly.request.number == 6 && fly.request.to == Addressee::Squadron && !fly.answered.is_empty() {
                self.say("No. 6 comes down: they are to wear together, now.", Rgb(180, 210, 170));
            }
            let unread: Vec<usize> = (1..n)
                .filter(|&k| self.ships[k].faction == self.ships[0].faction && fly.request.to.includes(k) && !fly.answered.contains(&k) && !self.ships[k].struck && self.ships[k].craft.state != tachyon::craft::Floating::Foundered)
                .collect();
            if !unread.is_empty() {
                let why = glass::why_unread(self, &unread, 0);
                let who: Vec<String> = unread.iter().map(|&k| format!("the {}", self.ships[k].name)).collect();
                self.say(format!("No. {} comes down: {} never made it out{why}.", fly.request.number, who.join(" and ")), Rgb(240, 180, 130));
            }
        }
        let mut done: Vec<(usize, usize, f32)> = Vec::new();
        for i in 0..n {
            // A ship gone down flies nothing.
            if self.ships[i].craft.state == tachyon::craft::Floating::Foundered {
                self.ships[i].flying = None;
                self.ships[i].hoisting = None;
                continue;
            }
            let Some(fly) = self.ships[i].flying.clone() else { continue };
            for j in 0..n {
                if j == i || self.ships[j].craft.state == tachyon::craft::Floating::Foundered || fly.read_by.contains(&j) {
                    continue;
                }
                let seen = glass::look_flag(self, j, i, signals::READ_POWER);
                if seen.clarity < signals::LEGIBLE {
                    continue;
                }
                let need = signals::read_seconds(seen.range, self.ships[j].best_lookout());
                let reading = &mut self.ships[j].reading;
                let spent = match reading.iter_mut().find(|r| r.from == i && r.id == fly.id) {
                    Some(r) => {
                        r.spent += dt;
                        r.spent
                    }
                    None => {
                        reading.push(Reading { from: i, id: fly.id, spent: dt });
                        dt
                    }
                };
                if spent >= need {
                    done.push((j, i, seen.clarity));
                }
            }
        }
        for (j, i, clarity) in done {
            self.made_out(i, j, clarity);
        }
        // Hoists that have come down are no longer being read.
        let live: Vec<(usize, u32)> = self.ships.iter().enumerate().filter_map(|(i, s)| s.flying.as_ref().map(|f| (i, f.id))).collect();
        for s in &mut self.ships {
            s.reading.retain(|r| live.contains(&(r.from, r.id)));
        }
        // Answered by everyone it was made to: the flags come down in a few seconds.
        for i in 0..n {
            let Some(fly) = &self.ships[i].flying else { continue };
            let should: Vec<usize> = (0..n)
                .filter(|&k| k != i && self.ships[k].faction == self.ships[i].faction && fly.request.to.includes(k) && !self.ships[k].struck && self.ships[k].craft.state != tachyon::craft::Floating::Foundered)
                .collect();
            if !should.is_empty() && should.iter().all(|k| fly.answered.contains(k)) {
                if let Some(f) = self.ships[i].flying.as_mut() {
                    f.lower_at = f.lower_at.min(f.age + signals::LOWER_AFTER_ANSWER);
                }
            }
        }
    }

    /// Ship `j` has made out the flags ship `i` is flying, seen as plain as `clarity`: a dull reader
    /// may take them for their look-alike (SIG-07), and her captain, who believes it, acts on that.
    fn made_out(&mut self, i: usize, j: usize, clarity: f32) {
        let own = self.ships[j].faction == self.ships[i].faction;
        let Some(fly) = self.ships[i].flying.as_mut() else { return };
        if fly.read_by.contains(&j) {
            return;
        }
        fly.read_by.push(j);
        let (request, hoist) = (fly.request, fly.id);
        let addressed = own && request.to.includes(j);
        if addressed {
            fly.answered.push(j);
        }
        if signals::by_number(request.number).is_none() {
            return;
        }
        // What she makes of the hoist: a dull hand at the glass may take it for its look-alike (SIG-07).
        let read = signals::misread(request.number, self.ships[j].best_lookout(), clarity, self.rng.f32());
        let Some(sig) = signals::by_number(read) else { return };
        let seen = &mut self.ships[j].made_out;
        seen.push((i, read));
        if seen.len() > 6 {
            seen.remove(0);
        }
        let (from, reader) = (self.ships[i].name.clone(), self.ships[j].name.clone());
        if j == 0 && i != 0 {
            let how = if request.reply { "answers with" } else { "makes" };
            self.say(format!("The {from} {how} {}.", signals::words(read)), Rgb(236, 222, 180));
        } else if i == 0 && addressed {
            self.say(format!("The {reader} has made out your signal."), Rgb(180, 210, 170));
        }
        // Only an officer of her own side, to whom it was made, obeys, and not an answer (the enemy reads it all the same).
        if addressed && !request.reply && !self.ships[j].player && !self.ships[j].struck {
            if let Some(cap) = self.captains[j].as_mut() {
                cap.hear(sig, i);
                if let Some(h) = cap.held.as_mut() {
                    (h.alone, h.hoist) = (request.to != Addressee::Squadron, Some(hoist));
                }
            }
        }
    }

    /// Men of different ships on one deck fight (`melee`); what happens is told in the log.
    fn melee_step(&mut self, dt: f32) {
        let fleet: Vec<String> = self.ships.iter().map(|s| s.name.clone()).collect();
        let mut lines: Vec<String> = Vec::new();
        for s in self.ships.iter_mut() {
            if s.craft.state == tachyon::craft::Floating::Foundered {
                continue;
            }
            melee::step(s, &mut self.rng, dt, &fleet, &mut lines);
        }
        for l in lines {
            self.say(l, Rgb(255, 160, 120));
        }
    }

    /// A ship that has struck, with boarders of the ship she struck to on her deck, is taken as a prize
    /// (BRD-09): the best seamen of them are put aboard her to sail her, the rest are called home, and
    /// she follows her captor under a prize master. Her own people are prisoners (the struck ship's men
    /// have laid down their arms, `melee::step`). Not yet: her people confined, her stores and guns
    /// counted, sailing her to a port, prize money (ECO-04); the game still ends the moment the last
    /// enemy strikes, so a lone prize is taken after its end.
    fn prize_step(&mut self) {
        for x in 1..self.ships.len() {
            let s = &self.ships[x];
            if !s.struck || s.prize.is_some() || s.player || s.craft.state == tachyon::craft::Floating::Foundered {
                continue;
            }
            let Some(y) = self.fouls.iter().find(|f| f.a == x || f.b == x).map(|f| if f.a == x { f.b } else { f.a }) else { continue };
            if self.ships[y].faction == s.faction || self.ships[y].struck {
                continue;
            }
            let aboard = board::foreigners(&self.ships[x], y);
            if aboard.len() >= 2 {
                self.take_prize(x, y, aboard);
            }
        }
    }

    /// Ship `y`'s men `aboard` ship `x`, who has struck: put some of them in charge of her.
    fn take_prize(&mut self, x: usize, y: usize, aboard: Vec<usize>) {
        let want = crate::ship::prize_crew_size(&self.ships[x].class);
        let rank = |p: &crate::crew::Person| p.skill("seamanship") + p.skill("leadership") + if matches!(p.role, Role::Lieutenant | Role::Midshipman | Role::Master | Role::Boatswain) { 0.5 } else { 0.0 };
        let mut crew = aboard;
        crew.sort_by(|&a, &b| rank(&self.ships[x].people[b]).total_cmp(&rank(&self.ships[x].people[a])));
        crew.truncate(want);
        for &i in &crew {
            // They are her people now, and not foreign aboard her: a recall will not call them home.
            let p = &mut self.ships[x].people[i];
            p.home = None;
            p.boarding = false;
        }
        // It does all the captor's people good, at home and on her deck (PSY-05).
        self.ships[y].appraise(Event::Prize, 1.0);
        self.ships[x].people.iter_mut().filter(|p| p.books.0 == y).for_each(|p| p.appraise(Event::Prize, 1.0));
        let master = crew[0];
        let (captor, prize_name, master_name) = (self.ships[y].name.clone(), self.ships[x].name.clone(), self.ships[x].people[master].name());
        // Her colours are the captor's now; the rest of the boarders come home, and her prize master commands.
        self.ships[x].faction = self.ships[y].faction;
        self.ships[x].prize = Some(crate::ship::Prize { captor: y, crew: crew.clone(), taken: self.time });
        self.captains[x] = Some(Captain::from(&self.ships[x].people[master]));
        self.ships[y].orders.boarders_away = false;
        self.say(format!("The {captor} takes the {prize_name} as a prize: {} hands put aboard her under {master_name}, her people prisoners.", crew.len()), Rgb(236, 222, 180));
    }

    /// Fouled pairs move as one; ordered to cut free, each ship's hands go
    /// to her rail and cut, and the pair parts when the work is done.
    fn foul_step(&mut self, dt: f32) {
        let mut fouls = std::mem::take(&mut self.fouls);
        let mut lines: Vec<String> = Vec::new();
        for f in &mut fouls {
            // Captains not under the player's hand cut free once they have had enough.
            let enemies = self.ships[f.a].faction != self.ships[f.b].faction;
            for k in [f.a, f.b] {
                let s = &mut self.ships[k];
                // A captain with the stronger party sends it over before he thinks of cutting free: to an enemy,
                // not to a consort he has run foul of.
                let other = if k == f.a { f.b } else { f.a };
                let mine = crate::crew::boarding_party(&s.people, &|i| s.able(&s.people[i]), 999).len();
                let theirs = crate::crew::boarding_party(&self.ships[other].people, &|i| self.ships[other].able(&self.ships[other].people[i]), 999).len();
                // His own boarders still on her deck are not to be left behind: he does not cut free while they are there.
                let across = board::foreigners(&self.ships[other], k).len();
                let s = &mut self.ships[k];
                if self.captains[k].is_some() && !s.player && !s.struck && enemies && self.time - f.since >= board::AI_RESOLVE && mine * 5 >= theirs * 4 && f.party[(k != f.a) as usize].is_none() {
                    s.orders.boarders_away = true;
                }
                if self.captains[k].as_ref().is_some_and(|c| c.mission != crate::ai::Mission::Repel) && !s.player && !s.struck && across == 0 && self.time - f.since >= foul::AI_PATIENCE + if s.orders.boarders_away { 60.0 } else { 0.0 } {
                    s.orders.cut_free = true;
                }
            }
            for (side, k) in [f.a, f.b].into_iter().enumerate() {
                let s = &mut self.ships[k];
                if s.orders.cut_free && f.cutters[side].is_empty() {
                    f.cutters[side] = s.send_cutters(f.rails[side], foul::CUTTERS);
                    if !f.cutters[side].is_empty() {
                        lines.push(format!("The {}: hands to the rails with axes and knives!", s.name));
                    }
                } else if !s.orders.cut_free && !f.cutters[side].is_empty() {
                    f.cutters[side].clear();
                    s.release_hands();
                }
                if !f.cutters[side].is_empty() {
                    f.work += s.cut_work(&f.cutters[side], f.rails[side], dt);
                }
            }
            board::step(&mut self.ships, f, self.time, dt, &mut lines);
            let (left, right) = self.ships.split_at_mut(f.b);
            foul::lock(&mut left[f.a].craft, &mut right[0].craft, f);
        }
        // Parted, or broken up.
        let mut keep = Vec::new();
        for f in fouls {
            let done = f.work >= foul::LINES;
            if done || foul::broken(&self.ships[f.a], &self.ships[f.b]) {
                let (a, b) = (f.a, f.b);
                for (side, k) in [a, b].into_iter().enumerate() {
                    if let Some(p) = &f.party[side] {
                        for &i in &p.men {
                            self.ships[k].people[i].boarding = false;
                        }
                        self.ships[k].release_hands();
                    }
                    self.ships[k].orders.boarders_away = false;
                    self.ships[k].orders.cut_free = false;
                    if !f.cutters[side].is_empty() {
                        self.ships[k].release_hands();
                    }
                }
                if done {
                    // A little way on her, each, along the line of centres.
                    let (dx, dy) = (self.ships[b].craft.x - self.ships[a].craft.x, self.ships[b].craft.y - self.ships[a].craft.y);
                    let d = (dx * dx + dy * dy).sqrt().max(0.1);
                    self.ships[a].craft.vx -= 0.3 * dx / d;
                    self.ships[a].craft.vy -= 0.3 * dy / d;
                    self.ships[b].craft.vx += 0.3 * dx / d;
                    self.ships[b].craft.vy += 0.3 * dy / d;
                    self.parted.push((a, b, self.time + foul::COOLDOWN));
                    lines.push(format!("The {} and the {} are cut apart.", self.ships[a].name, self.ships[b].name));
                }
            } else {
                keep.push(f);
            }
        }
        self.fouls = keep;
        // An order to cut free means nothing to a ship that is clear.
        for k in 0..self.ships.len() {
            if self.fouled(k).is_none() {
                self.ships[k].orders.boarders_away = false;
                self.ships[k].orders.cut_free = false;
            }
        }
        for l in lines {
            self.say(l, Rgb(255, 200, 120));
        }
    }
}
