//! The glass: a first-person look along a bearing (`docs/legacy/16`, `21`).
//!
//! `t` takes up the glass (a 7 degree field, ten times the eye), `T` looks
//! by eye (70 degrees). The look is held relative to her head, as a man on
//! her deck holds it: three points off the starboard bow stays three points
//! off the bow when she comes round. It tilts, carries a reticle, and `TAB`
//! holds a ship in the field and follows her.
//!
//! What can be seen is `tachyon::sight`: the horizon, the island, smoke, fog
//! and other hulls in the way, the haze. This module adds the naval words for
//! it ("three points on the starboard bow", "her larboard quarter to us",
//! "a brig, hull up, bearing NNE, about 150 m") and the picture, and the other
//! eyes aboard: the lookouts who keep the ship's contacts ([`lookout`]), the
//! signal midshipman ([`look_flag`]) and the gun captain finding his mark
//! ([`weather_hides`]).
//!
//! Fog and smoke have tops (ENV-22): a ship whose hull is in them may show her
//! upper masts over them ([`look_at`]), and in the picture a bank is a grey wall
//! with the sky above it.
//!
//! **Weather to windward** (SGT-14) is half of what a glass was for. A squall (ENV-04)
//! stands on the horizon miles off as a dark cloud with rain hanging under it and white
//! water at its foot. By eye one sees that it is there; the glass tells by the white
//! water how hard it blows in it, when it will be here and what sail she will bear
//! ([`squalls_that_way`]), long before her lookouts call it ([`calls_weather_at`]).
//!
//! Not simulated yet: raising the glass takes no time; the report is the
//! captain's own and always honest (a lookout's would depend on the man).

use crate::contacts::{classify, Kind};
use crate::fog;
use crate::game::Game;
use crate::screen::points;
use crate::ship::{wrap, Ship};
use crate::squall::{self, how_far, CLOUD, LEANS};
use crate::weather;
use std::f32::consts::{PI, TAU};
use tachyon::noise::value2;
use tachyon::prelude::*;
use tachyon::rng::hash3;
use tachyon::ballistics::V3;
use tachyon::sight::{self, Air, Band, Field, Murk, Obstacle, Seen, Target};

pub const GLASS_FIELD: f32 = 7.0 * PI / 180.0;
pub const EYE_FIELD: f32 = 70.0 * PI / 180.0;
/// How much the glass magnifies (the eye's field over the glass's).
pub const POWER: f32 = 10.0;
/// A point of the compass, 11.25 degrees.
pub const POINT: f32 = TAU / 32.0;
pub const CABLE: f32 = 185.2;
const EYE_ABOVE_DECK: f32 = 1.2;
const MIN_PITCH: f32 = -20.0 * PI / 180.0;
const MAX_PITCH: f32 = 40.0 * PI / 180.0;

#[derive(Clone, Debug)]
pub struct Glass {
    /// The glass (true) or the naked eye.
    pub glass: bool,
    /// Where she looks relative to her head (radians, + to starboard).
    pub rel: f32,
    /// Tilt above the horizontal (radians).
    pub pitch: f32,
    /// Width of the field (radians): `+`/`-` narrow and widen it.
    pub field: f32,
    /// The ship held in the field, if any.
    pub hold: Option<usize>,
}

impl Glass {
    pub fn new(glass: bool) -> Glass {
        Glass { glass, rel: 0.0, pitch: 0.0, field: if glass { GLASS_FIELD } else { EYE_FIELD }, hold: None }
    }

    pub fn power(&self) -> f32 {
        if self.glass { POWER * GLASS_FIELD / self.field } else { 1.0 }
    }

    /// Sweep by `quarters` quarter-fields; lets go of a held ship.
    pub fn sweep(&mut self, quarters: f32) {
        self.hold = None;
        self.rel = wrap(self.rel + quarters * self.field / 4.0);
    }

    pub fn tilt(&mut self, by: f32) {
        self.pitch = (self.pitch + by).clamp(MIN_PITCH, MAX_PITCH);
    }

    /// `+` narrows the field (a glass only), `-` widens it.
    pub fn zoom(&mut self, narrower: bool) {
        let (lo, hi) = if self.glass { (GLASS_FIELD / 2.0, GLASS_FIELD * 2.0) } else { (EYE_FIELD / 2.0, EYE_FIELD * 1.5) };
        self.field = if narrower { self.field / 1.4 } else { self.field * 1.4 }.clamp(lo, hi);
    }

    /// To windward and level: at the squall her lookouts have called, if there is one coming, else into
    /// the eye of the wind (SGT-14).
    pub fn to_windward(&mut self, g: &Game) {
        self.hold = None;
        let c = &g.you().craft;
        let here = weather::from_of(g.weather.at(c.x, c.y));
        self.rel = wrap(g.you().coming.filter(|q| q.secs > 0.0).map_or(here, |q| q.middle) - c.heading);
        self.pitch = 0.0;
    }

    /// Dead ahead and level.
    pub fn ahead(&mut self) {
        self.hold = None;
        self.rel = 0.0;
        self.pitch = 0.0;
    }

    /// Keep a held ship in the middle of the field (she moves; we turn). Lost to sight, the glass
    /// stays on the place she was last seen.
    pub fn follow(&mut self, g: &Game) {
        let Some(i) = self.hold else { return };
        let there = g.ships.get(i).filter(|s| s.craft.state != tachyon::craft::Floating::Foundered);
        match there.and_then(|s| if self.shows(g, i) { Some((s.craft.x, s.craft.y)) } else { g.place_of(i) }) {
            Some((x, y)) => {
                let you = g.you();
                let b = (x - you.craft.x).atan2(-(y - you.craft.y));
                self.rel = wrap(b - you.craft.heading);
            }
            None => self.hold = None,
        }
    }

    /// Does ship `i` show in the glass, whichever way it is pointed now?
    fn shows(&self, g: &Game, i: usize) -> bool {
        look(g, i, self.power()).clarity >= 1.0
    }

    /// `TAB`: take the next ship in sight into the glass, nearest first.
    pub fn next(&mut self, g: &Game) -> Option<usize> {
        let you = g.you();
        let mut seen: Vec<(f32, usize)> = (1..g.ships.len()).filter(|&i| self.shows(g, i)).map(|i| ((g.ships[i].craft.x - you.craft.x).hypot(g.ships[i].craft.y - you.craft.y), i)).collect();
        seen.sort_by(|a, b| a.0.total_cmp(&b.0));
        let at = self.hold.and_then(|h| seen.iter().position(|s| s.1 == h)).map(|k| k + 1).unwrap_or(0);
        self.hold = seen.get(at % seen.len().max(1)).map(|s| s.1);
        self.follow(g);
        self.hold
    }

    /// The compass bearing down the middle of the field.
    pub fn bearing(&self, g: &Game) -> f32 {
        (g.you().craft.heading + self.rel).rem_euclid(TAU)
    }
}

// ------------------------------------------------------------------ words

/// A relative bearing (radians, + to starboard) as a lookout called it:
/// "dead ahead", "three points on the starboard bow", "on the larboard
/// beam", "two points on the larboard quarter", "right astern". The forward
/// quadrants count from ahead, the after ones from astern.
pub fn relative_words(rel: f32) -> String {
    const N: [&str; 8] = ["", "one point", "two points", "three points", "four points", "five points", "six points", "seven points"];
    let rel = wrap(rel);
    let off = rel.abs();
    let side = if rel > 0.0 { "starboard" } else { "larboard" };
    if off < POINT / 2.0 {
        "dead ahead".into()
    } else if off > PI - POINT / 2.0 {
        "right astern".into()
    } else if (off - PI / 2.0).abs() < POINT / 2.0 {
        format!("on the {side} beam")
    } else if off < PI / 2.0 {
        format!("{} on the {side} bow", N[((off / POINT).round() as usize).clamp(1, 7)])
    } else {
        format!("{} on the {side} quarter", N[(((PI - off) / POINT).round() as usize).clamp(1, 7)])
    }
}

/// The same, short: "3pt stbd bow".
pub fn relative_short(rel: f32) -> String {
    let rel = wrap(rel);
    let off = rel.abs();
    let side = if rel > 0.0 { "stbd" } else { "lbd" };
    if off < POINT / 2.0 {
        "ahead".into()
    } else if off > PI - POINT / 2.0 {
        "astern".into()
    } else if (off - PI / 2.0).abs() < POINT / 2.0 {
        format!("{side} beam")
    } else if off < PI / 2.0 {
        format!("{}pt {side} bow", ((off / POINT).round() as i32).clamp(1, 7))
    } else {
        format!("{}pt {side} quarter", (((PI - off) / POINT).round() as i32).clamp(1, 7))
    }
}

/// How she lies to us: where we bear from her (0 bows on, PI stern on,
/// + her starboard side to us). `bearing` is ours to her.
pub fn aspect(her_heading: f32, bearing: f32) -> f32 {
    wrap(bearing + PI - her_heading)
}

/// What of her we see: "bows on", "her starboard bow to us", "broadside
/// on, her larboard side to us", "her larboard quarter to us", "stern on".
pub fn aspect_words(her_heading: f32, bearing: f32) -> String {
    let a = aspect(her_heading, bearing);
    let side = if a > 0.0 { "starboard" } else { "larboard" };
    match a.abs().to_degrees() {
        d if d < 22.5 => "bows on".into(),
        d if d > 157.5 => "stern on".into(),
        d if (67.5..=112.5).contains(&d) => format!("broadside on, her {side} side to us"),
        d if d < 90.0 => format!("her {side} bow to us"),
        _ => format!("her {side} quarter to us"),
    }
}

pub fn aspect_short(her_heading: f32, bearing: f32) -> String {
    let a = aspect(her_heading, bearing);
    let side = if a > 0.0 { "stbd" } else { "lbd" };
    match a.abs().to_degrees() {
        d if d < 22.5 => "bows on".into(),
        d if d > 157.5 => "stern on".into(),
        d if (67.5..=112.5).contains(&d) => format!("broadside ({side})"),
        d if d < 90.0 => format!("{side} bow"),
        _ => format!("{side} quarter"),
    }
}

/// A range as it was called: metres close to, cables further off.
pub fn range_words(m: f32) -> String {
    match m {
        m if m < 300.0 => format!("about {:.0} m", (m / 10.0).round() * 10.0),
        m if m < 1000.0 => format!("about {:.0} m", (m / 50.0).round() * 50.0),
        m => {
            let c = (m / CABLE * 2.0).round() / 2.0;
            if c.fract() == 0.0 { format!("about {c:.0} cables") } else { format!("about {c:.1} cables") }
        }
    }
}

// ------------------------------------------------------------- what is seen

/// Heights of a ship above the water (m): her deck and her trucks (the tallest she has left).
pub fn heights(s: &Ship) -> (f32, f32) {
    let deck = s.layout.deck_z as f32 + 1.0 - s.craft.waterline;
    (deck.max(0.5), deck + s.class.length_m * 0.45 * s.rigging.tallest())
}

/// Where the captain's eye is: x, y and height above mean sea level.
pub fn eye(g: &Game) -> (f32, f32, f32) {
    let you = g.you();
    let at = you.you().and_then(|id| you.craft.scene.things.get(id)).map(|t| t.pos()).filter(|p| p.z >= you.layout.deck_z).unwrap_or(you.layout.wheel);
    eye_at(you, at)
}

/// The eye of a man standing at a cell of her decks.
fn eye_at(s: &Ship, at: Pos) -> (f32, f32, f32) {
    let w = s.craft.placement().cell_to_world(at);
    (w[0], w[1], w[2] - 0.5 + EYE_ABOVE_DECK)
}

/// The eye of an officer by the wheel of any ship.
pub fn deck_eye(s: &Ship) -> (f32, f32, f32) {
    eye_at(s, s.layout.wheel)
}

/// The eye of the lookout at her masthead.
pub fn mast_eye(s: &Ship, tide: f32) -> (f32, f32, f32) {
    (s.craft.x, s.craft.y, tide + 0.85 * heights(s).1)
}

/// An eye as the fog reckons it: its height above the sea as it stands, not above the mean.
pub fn above_sea(eye: (f32, f32, f32), tide: f32) -> V3 {
    [eye.0, eye.1, eye.2 - tide]
}

/// The day's light from the hour: full by day, dusk and dawn either side.
pub fn daylight(time: f64) -> f32 {
    let h = ((time / 3600.0) % 24.0) as f32;
    ((h - 5.0).min(19.0 - h) / 1.5).clamp(0.05, 1.0)
}

/// The hulls that may stand between ship `from` and ship `to`.
fn hulls(g: &Game, from: usize, to: usize) -> Vec<Obstacle> {
    let tide = g.sea.tide();
    g.ships.iter().enumerate().filter(|(i, _)| *i != from && *i != to).map(|(_, s)| Obstacle { x: s.craft.x, y: s.craft.y, radius: s.class.beam_m / 2.0, top: tide + heights(s).0 }).collect()
}

/// The air between her and everything: haze and mist, smoke, fog, rain, other hulls.
pub fn air(g: &Game, except: usize) -> Air {
    let murk = g.smoke.iter().map(|(m, _)| m).chain(g.veils()).copied().collect();
    Air { visibility: g.fog.visibility(), light: daylight(g.time), sea_level: g.sea.tide(), waves: g.sea.state().hs, murk, obstacles: hulls(g, 0, except) }
}

/// Her breadth as seen from `bearing`: her length end-on to her beam.
pub fn breadth(s: &Ship, bearing: f32) -> f32 {
    let a = aspect(s.craft.heading, bearing);
    (s.class.length_m * a.sin().abs()).max(s.class.beam_m * a.cos().abs()).max(s.class.beam_m)
}

/// Look at ship `i` from her quarterdeck with a glass of `power`.
pub fn look(g: &Game, i: usize, power: f32) -> Seen {
    look_at(g, eye(g), i, &air(g, i), power).0
}

/// How much murk (fog or smoke) on the line to her hull is worth asking whether it hides her.
const MURKY: f32 = 0.3;

/// The engine's look (`sight::look`) with the murk followed exactly. The engine takes a murk whole or
/// not at all, by the height of the line at the middle of it; here the line, from the eye to the
/// part of the target the engine looks at (level with the eye, or the nearest to it that shows),
/// loses light only where it runs inside a murk and under its top: as the picture is drawn (`veil`).
fn look_through(g: &Game, eye: (f32, f32, f32), t: &Target, air: &Air, power: f32) -> Seen {
    let bare = Air { murk: Vec::new(), obstacles: air.obstacles.clone(), ..*air };
    let mut seen = sight::look(eye, t, &bare, power, |x, y| g.sea.ground(x, y));
    if seen.clarity > 0.0 && !air.murk.is_empty() {
        let aim = t.top.min(eye.2.max(t.bottom.max(seen.hidden_below)));
        let left = fog::through(&air.murk, above_sea(eye, air.sea_level), [t.x, t.y, aim - air.sea_level]);
        seen.contrast *= left;
        seen.clarity *= left;
    }
    seen
}

/// Look at ship `i` from `eye` through `air`, with a glass of `power`; and whether it is only her
/// upper masts that show, over the fog or the smoke that hides her hull.
///
/// A look is along one line, level with the eye. Where murk lies on the line to her hull she is
/// looked for in two places, as the first Broadside did it (`docs/legacy/07`, "tested at two
/// heights"): her hull, and what stands of her masts over the murk she is in.
pub fn look_at(g: &Game, eye: (f32, f32, f32), i: usize, air: &Air, power: f32) -> (Seen, bool) {
    let s = &g.ships[i];
    let tide = air.sea_level;
    let b = (s.craft.x - eye.0).atan2(-(s.craft.y - eye.1));
    let (deck, top) = heights(s);
    let contrast = 0.45 + 0.3 * s.set.clamp(0.0, 1.0);
    let whole = Target { x: s.craft.x, y: s.craft.y, bottom: tide, top: tide + top, hull: deck, breadth: breadth(s, b), contrast };
    let seen = look_through(g, eye, &whole, air, power);
    if air.murk.is_empty() || fog::depth(&air.murk, above_sea(eye, tide), [s.craft.x, s.craft.y, 0.5 * deck]) < MURKY {
        return (seen, false);
    }
    let hull = look_through(g, eye, &Target { top: tide + deck, ..whole }, air, power);
    if hull.clarity >= 1.0 {
        return (Seen { clarity: seen.clarity.min(hull.clarity), contrast: seen.contrast.min(hull.contrast), ..seen }, false);
    }
    // Her upper masts: from the top of the murk she lies in (or from half way up them), and if the
    // line to there still runs through it, from higher, to her trucks.
    let over = air.murk.iter().filter(|m| (m.x - s.craft.x).powi(2) + (m.y - s.craft.y).powi(2) < m.radius * m.radius).map(|m| m.top).fold(deck + 0.5 * (top - deck), f32::max);
    for up in [0.0, 0.4, 0.8] {
        let from = over + up * (top - over);
        if top - from < 1.0 {
            break;
        }
        let masts = look_through(g, eye, &Target { bottom: tide + from, hull: 0.0, breadth: 0.8 * s.class.beam_m, ..whole }, air, power);
        if masts.clarity >= 1.0 {
            return (Seen { hull_down: true, hidden_below: masts.hidden_below.max(tide + from), ..masts }, true);
        }
    }
    (Seen { clarity: seen.clarity.min(hull.clarity), contrast: seen.contrast.min(hull.contrast), showing: 0.0, ..seen }, false)
}

/// The least light a lookout's eye works by: used to the dark, he makes out a hull under bare poles
/// at about three cables on a black night, and a ship under sail at a mile or two.
const NIGHT_EYE: f32 = 0.3;

/// What the lookouts of ship `from` make of ship `to` (SGT-02): the man at the masthead by eye, or
/// the officers on deck, whichever sees her the better. Haze, mist, fog and rain, land, other hulls,
/// the curve of the sea and the dark all tell. Powder smoke does not: they mark her flashes and her
/// trucks over it (the glass and the signals do suffer from it).
pub fn lookout(g: &Game, from: usize, to: usize) -> Option<Kind> {
    let air = Air {
        visibility: g.fog.visibility(),
        light: daylight(g.time).max(NIGHT_EYE),
        sea_level: g.sea.tide(),
        waves: g.sea.state().hs,
        murk: g.veils().copied().collect(),
        obstacles: hulls(g, from, to),
    };
    let s = &g.ships[from];
    let aloft = classify(&look_at(g, mast_eye(s, air.sea_level), to, &air, 1.0).0);
    if aloft == Some(Kind::Hull) {
        return aloft;
    }
    classify(&look_at(g, deck_eye(s), to, &air, 1.0).0).filter(|k| *k == Kind::Hull).or(aloft)
}

/// How far off (m) the lookouts of ship `i` call a squall coming down the wind (ENV-04): a mile or
/// two by the best eye among them, and at night not until it is close.
pub fn calls_weather_at(g: &Game, i: usize) -> f32 {
    let far = (1200.0 + 3000.0 * g.ships[i].best_lookout()) * (0.25 + 0.75 * daylight(g.time));
    far.min(g.fog.visibility())
}

/// What in the weather hides ship `to` from the guns of ship `from`, if it does: "fog" or "rain". A
/// gun captain lays on what he can see of her from the deck, her hull or her masts over a bank; where
/// he can see nothing he has no mark. (He fires at the flashes through powder smoke, as he always has here.)
pub fn weather_hides(g: &Game, from: usize, to: usize) -> Option<&'static str> {
    if from == to || g.veils().next().is_none() {
        return None;
    }
    let air = Air { visibility: g.fog.visibility(), light: 1.0, sea_level: g.sea.tide(), waves: 0.0, murk: g.veils().copied().collect(), obstacles: Vec::new() };
    let e = deck_eye(&g.ships[from]);
    if look_at(g, e, to, &air, 1.0).0.clarity >= 1.0 {
        return None;
    }
    // Whichever takes the more of the light.
    let c = &g.ships[to].craft;
    let (e, there) = (above_sea(e, air.sea_level), [c.x, c.y, 3.0]);
    let rain = fog::depth(&g.weather.squalls.rain, e, there);
    Some(if rain > fog::depth(&g.fog.murks, e, there) { "rain" } else { "fog" })
}

/// Do these murks lie between the mastheads of two ships, thick enough to keep the flags of one from the other?
fn murky_between(g: &Game, murks: &[Murk], a: usize, b: usize) -> bool {
    let tide = g.sea.tide();
    let aloft = |i: usize| above_sea(mast_eye(&g.ships[i], tide), tide);
    fog::through(murks, aloft(a), aloft(b)) < 0.3
}

/// Does fog lie between the mastheads of two ships, thick enough to keep the flags of one from the other?
pub fn fog_between(g: &Game, a: usize, b: usize) -> bool {
    murky_between(g, &g.fog.murks, a, b)
}

/// The reason to give when none of these ships can read the flags of ship `from`: " for the fog",
/// " for the rain", or nothing (smoke or distance, or not one reason for them all).
pub fn why_unread(g: &Game, ships: &[usize], from: usize) -> &'static str {
    if ships.iter().all(|&k| fog_between(g, k, from)) {
        " for the fog"
    } else if ships.iter().all(|&k| murky_between(g, &g.weather.squalls.rain, k, from)) {
        " for the rain"
    } else {
        ""
    }
}

/// Can something at a place in the sea space (a flash, a splash) be seen through the fog and the rain
/// by ship `from`, from her masthead or her deck?
pub fn shows_through(g: &Game, from: usize, at: V3) -> bool {
    if g.veils().next().is_none() {
        return true;
    }
    let (s, tide) = (&g.ships[from], g.sea.tide());
    let at = [at[0], at[1], (at[2] - tide).max(1.0)];
    [mast_eye(s, tide), deck_eye(s)].into_iter().any(|e| fog::depth(g.veils(), above_sea(e, tide), at) < 3.0)
}

/// The flags at ship `to`'s masthead as a lookout of ship `from` makes them
/// out, from his own masthead, through a glass of `power` (SIG-05): a small
/// bright target a few metres tall at her trucks. Other ships' hulls, powder
/// smoke, fog and rain across the line (SIG-06), the haze, the curve of the sea and
/// the light all tell, as for any look; a bank lower than the line from masthead
/// to masthead does not. `clarity` of `signals::LEGIBLE` or more is flags that
/// can be read.
pub fn look_flag(g: &Game, from: usize, to: usize, power: f32) -> Seen {
    let b = &g.ships[to];
    let tide = g.sea.tide();
    let (_, top) = heights(b);
    let t = Target { x: b.craft.x, y: b.craft.y, bottom: tide + top - FLAG_DEEP, top: tide + top, hull: 0.0, breadth: FLAG_BREADTH, contrast: FLAG_CONTRAST };
    let air = Air { obstacles: hulls(g, from, to), ..air(g, to) };
    look_through(g, mast_eye(&g.ships[from], tide), &t, &air, power)
}

/// A hoist of flags: about four metres deep and as many wide, bright against the sky.
const FLAG_DEEP: f32 = 4.0;
const FLAG_BREADTH: f32 = 4.0;
const FLAG_CONTRAST: f32 = 0.6;

/// What she is, as plainly as `seen` lets you say it.
pub fn what(s: &Ship, seen: &Seen) -> String {
    let detail = seen.size / sight::EYE_ANGLE;
    let noun = |k: &str| -> &'static str {
        match k {
            k if k.contains("brig") => "a brig",
            k if k.contains("cutter") => "a cutter",
            k if k.contains("gunboat") => "a gunboat",
            k if k.contains("sloop") => "a sloop of war",
            k if k.contains("frigate") => "a frigate",
            _ => "a ship of the line",
        }
    };
    if seen.clarity >= 3.0 && detail >= 30.0 && !seen.hull_down {
        noun(&s.class.key).into()
    } else if seen.clarity >= 2.0 && detail >= 10.0 {
        match s.layout.masts.len() {
            1 => "a one-master".into(),
            2 => "a two-master".into(),
            _ => "a three-master".into(),
        }
    } else if s.set > 0.05 {
        "a sail".into()
    } else {
        "a hull".into()
    }
}

/// "a brig, hull up, bearing NNE, about 150 m" - and, if she is close
/// enough to tell, how she lies.
pub fn report_one(g: &Game, i: usize, power: f32) -> Option<String> {
    let (seen, over) = look_at(g, eye(g), i, &air(g, i), power);
    if seen.clarity < 1.0 {
        return None;
    }
    let s = &g.ships[i];
    let state = if over {
        // What hides her hull: fog if there is any on the line to it, else powder smoke.
        let e = above_sea(eye(g), g.sea.tide());
        if fog::depth(&g.fog.murks, e, [s.craft.x, s.craft.y, 1.0]) >= MURKY { "her upper masts over the fog" } else { "her upper masts over the smoke" }
    } else if seen.hull_down {
        "hull down"
    } else {
        "hull up"
    };
    let mut line = format!("{}, {state}, bearing {}, {}", what(s, &seen), points(seen.bearing), range_words(seen.range));
    if seen.clarity >= 3.0 && seen.size / sight::EYE_ANGLE >= 30.0 {
        line += &format!("; {}", aspect_words(s.craft.heading, seen.bearing));
        if s.struck {
            line += "; her colours are struck";
        }
    }
    let lost: Vec<&str> = s.rigging.fallen().collect();
    if seen.clarity >= 2.0 && !lost.is_empty() {
        line += &format!("; her {} gone", lost.join(" and "));
    }
    let rel = wrap(seen.bearing - g.you().craft.heading);
    line += &format!(" ({})", relative_words(rel));
    Some(line)
}

/// What a look along the glass finds: every ship in the field that can be
/// made out, nearest first.
pub fn report(g: &Game, gl: &Glass) -> Vec<String> {
    let e = eye(g);
    let b = gl.bearing(g);
    let mut inside: Vec<(f32, usize)> = (1..g.ships.len())
        .filter_map(|i| {
            let s = &g.ships[i];
            let (dx, dy) = (s.craft.x - e.0, s.craft.y - e.1);
            (wrap(dx.atan2(-dy) - b).abs() <= gl.field / 2.0).then(|| (dx.hypot(dy), i))
        })
        .collect();
    inside.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<String> = inside.iter().filter_map(|&(_, i)| report_one(g, i, gl.power())).collect();
    out.extend(squalls_that_way(g, gl));
    out.extend(fog_that_way(g, gl));
    if out.is_empty() { vec!["Nothing to be made out that way.".into()] } else { out }
}

/// What the look shows of the squalls that way (SGT-14). By eye: that there is one, how far off, and
/// whether it is coming. The glass picks out the white water at its foot, and so tells how hard it
/// blows in it, when it will be here, and what sail she will bear in it. In the thick of one, white
/// water all round, and how far one sees that way through the rain.
pub fn squalls_that_way(g: &Game, gl: &Glass) -> Vec<String> {
    let squalls = &g.weather.squalls;
    if squalls.all.is_empty() {
        return Vec::new();
    }
    let (b, you) = (gl.bearing(g), g.you());
    let e = eye(g);
    let (at, vel) = ((you.craft.x, you.craft.y), (you.craft.vx, you.craft.vy));
    let sees = |murks: &[Murk]| fog::reach(murks, g.fog.visibility(), above_sea(e, g.sea.tide()), b);
    let clear = sees(&g.fog.murks);
    if squalls.gust(at.0, at.1) > 0.1 || squalls.rains(at.0, at.1) > 0.15 {
        let through = sees(&squalls.rain);
        return vec![if through < clear.min(6000.0) { format!("Rain: nothing to be made out that way beyond {}.", how_far(through)) } else { "We are in the squall: white water all round.".into() }];
    }
    let mut out = Vec::new();
    for s in squalls.all.iter().filter(|s| s.strength > 0.3) {
        // The nearest of it anywhere in the field, unless fog or mist hides it.
        let faces = (0..=8).filter_map(|k| s.along((e.0, e.1), b + gl.field * (k as f32 / 8.0 - 0.5), 0.0));
        let Some(off) = faces.map(|f| f.0).min_by(f32::total_cmp).filter(|&d| d < clear) else { continue };
        let coming = s.strikes_in(at, vel);
        out.push(match coming {
            _ if s.place(at.0, at.1).0 > 0.0 => format!("A squall that way, {} off, going away from us with its rain.", how_far(off)),
            _ if !gl.glass => format!("A dark squall that way, {} off, with rain under it{}.", how_far(off), if coming.is_some() { ", coming down on us" } else { "" }),
            Some(t) => format!("A squall that way, {} off: rain under it, white water at its foot, a {} in it. It is coming down on us, {}: {}.", how_far(off), crate::screen::beaufort(s.blow), squall::when(t), squall::advice(you.ordered_sail(), s.blow)),
            None => format!("A squall that way, {} off: rain under it, white water at its foot, a {} in it. It will pass clear of us as we go.", how_far(off), crate::screen::beaufort(s.blow)),
        });
    }
    out
}

/// What the glass shows of the fog that way (SGT-14): fog all round, or the face of a bank across the
/// middle of the field, how far off and how high.
pub fn fog_that_way(g: &Game, gl: &Glass) -> Option<String> {
    let e = above_sea(eye(g), g.sea.tide());
    let b = gl.bearing(g);
    let far = g.fog.reach(e, b);
    if far >= 0.75 * g.fog.visibility() || g.fog.murks.is_empty() {
        return None;
    }
    if g.fog.inside {
        return Some(format!("Fog: nothing to be made out that way beyond {}.", range_words(far)));
    }
    // Its face, where the light first begins to go in earnest, and its top behind that.
    let dir = (b.sin(), -b.cos());
    let (face, top) = g.fog.murks.iter().filter(|m| m.visibility < fog::IN_FOG).filter_map(|m| fog::chord(m, e, dir, 0.0, FAR).map(|c| (c.0, m.top))).fold((FAR, 0.0f32), |a, b| (a.0.min(b.0), a.1.max(b.1)));
    (face < far).then(|| format!("A fog bank that way, {} off, its top about {top:.0} m above the sea.", range_words(face)))
}

// ---------------------------------------------------------------- picture

const SKY: Rgb = Rgb(150, 178, 206);
const SEA: Rgb = Rgb(90, 140, 190);
const HULL: Rgb = Rgb(156, 112, 66);
const CANVAS: Rgb = Rgb(236, 232, 218);
const MAST: Rgb = Rgb(200, 162, 104);
const MARK: Rgb = Rgb(250, 232, 170);
/// Fog by day, wherever it is drawn (the glass, the chart, the ship pane): the legacy grey, a shade
/// bluer, so that on its way to the engine's fixed palette it passes through no ink but greys.
pub const FOG: Rgb = Rgb(146, 153, 168);
/// The rain under a squall, wherever it is drawn: darker than fog; and the white water where its wind
/// strikes the sea.
pub const RAIN: Rgb = Rgb(70, 86, 110);
pub const WHITE_WATER: Rgb = Rgb(222, 226, 232);
/// How high the wind tears the spray off the sea along the front of a squall (m).
const SPRAY: f32 = 9.0;
/// As far as a line of sight need be followed (m).
const FAR: f32 = 30_000.0;

/// The ground of a cell of sea fading into fog (`face`) that hides `hid` of it (0..1). Less than a
/// quarter is not shown, and more than that at once by a third: a blue sea greyed by less than that
/// snaps to a brighter blue in the engine's fixed palette.
pub fn fade(bg: Rgb, face: Rgb, hid: f32) -> Rgb {
    if hid < 0.28 { bg } else { bg.lerp(face, hid.max(0.36)) }
}

/// Fade a colour into the haze over `d` metres.
fn hazed(c: Rgb, d: f32, vis: f32, light: f32) -> Rgb {
    let k = 1.0 - (-3.912 * d / vis).exp();
    c.lerp(SKY, k * 0.85).lerp(Rgb(10, 12, 20), (1.0 - light) * 0.8)
}

/// The pane's title: "THE GLASS x10 - three points on the starboard bow (NE by E 056)".
pub fn title(g: &Game, gl: &Glass) -> String {
    let b = gl.bearing(g);
    let what = if gl.glass { format!("THE GLASS x{:.0}", gl.power()) } else { "BY EYE".into() };
    let tilt = if gl.pitch.abs() > 0.01 { format!(", {:+.0} deg", gl.pitch.to_degrees()) } else { String::new() };
    format!("{what} - {} ({} {:03.0}){tilt}", relative_words(gl.rel), points(b), b.to_degrees())
}

/// Draw the look into `r`.
pub fn draw(f: &mut Frame, g: &Game, gl: &Glass, r: Rect, bg: Rgb) {
    let e = eye(g);
    let air = air(g, usize::MAX);
    let eye_h = e.2 - air.sea_level;
    let fld = Field::new(gl.bearing(g), gl.field, gl.pitch, r.w, r.h - 1, 2.0, 9f32.to_radians());
    let light = air.light;
    // Depth of what is drawn in each cell, so nearer things hide farther.
    let mut depth = vec![f32::INFINITY; (r.w * r.h) as usize];
    let put = |f: &mut Frame, depth: &mut Vec<f32>, c: i32, row: i32, d: f32, ch: char, fg: Rgb| {
        if c < 0 || row < 0 || c >= r.w || row >= r.h - 1 {
            return;
        }
        let k = (row * r.w + c) as usize;
        if d <= depth[k] {
            depth[k] = d;
            // (Over a cloud she has the cloud behind her.)
            let behind = f.get(r.x + c, r.y + row).bg;
            f.set(r.x + c, r.y + row, Cell::new(ch, fg, behind));
        }
    };
    f.fill(Rect::new(r.x, r.y, r.w, r.h), Cell::new(' ', SKY, bg));
    // The sea, out to its horizon.
    let hz = fld.horizon_row(eye_h).round().max(0.0) as i32;
    for row in hz..r.h - 1 {
        let el = fld.elevation_of(row);
        let d = if el < 0.0 { eye_h / (-el).tan() } else { sight::horizon(eye_h) };
        for c in 0..r.w {
            let ch = match d {
                d if d < 400.0 => if (c + row) % 3 == 0 { '-' } else { '~' },
                d if d < 2500.0 => if (c * 7 + row * 3) % 5 == 0 { '~' } else { '-' },
                _ => if (c + row) % 4 == 0 { '.' } else { '-' },
            };
            put(f, &mut depth, c, row, f32::MAX, ch, hazed(SEA, d, air.visibility, light));
        }
    }
    squalls(f, g, &fld, r, e, light, &mut depth);
    // The land.
    let far = (sight::horizon(eye_h) + 4000.0).min(15_000.0);
    let bands: Vec<Vec<Band>> = sight::ground_bands(e, &fld, far, air.sea_level, |x, y| g.sea.ground(x, y));
    for (c, col) in bands.iter().enumerate() {
        for b in col {
            let (ch, fg) = match b.height {
                h if h < 4.0 => ('.', Rgb(214, 196, 140)),
                h if h < 50.0 => ('"', Rgb(124, 160, 84)),
                _ => ('^', Rgb(160, 156, 150)),
            };
            for row in b.top..b.bottom {
                let ch = if row == b.top { ch } else if b.height < 4.0 { '.' } else { ':' };
                put(f, &mut depth, c as i32, row, b.range, ch, hazed(fg, b.range, air.visibility, light));
            }
        }
    }
    // Ships, farthest first.
    let mut order: Vec<usize> = (1..g.ships.len()).collect();
    order.sort_by(|a, b| {
        let d = |i: usize| (g.ships[i].craft.x - e.0).hypot(g.ships[i].craft.y - e.1);
        d(*b).total_cmp(&d(*a))
    });
    for i in order {
        let s = &g.ships[i];
        let seen = look(g, i, gl.power());
        if seen.clarity < 1.0 {
            continue;
        }
        let d = seen.range;
        let faint = seen.clarity < 2.0;
        let shade = |c: Rgb| { let c = hazed(c, d, air.visibility, light); if faint { c.lerp(SKY, 0.5) } else { c } };
        let (deck, _) = heights(s);
        let low = seen.hidden_below - air.sea_level;
        let row_at = |h: f32| fld.row(sight::elevation(eye_h, d, h));
        let col_at = |x: f32, y: f32| fld.column((x - e.0).atan2(-(y - e.1)));
        let (bx, by) = (s.craft.heading.sin(), -s.craft.heading.cos());
        let half = s.class.length_m / 2.0;
        let (sx, sy) = (-by * s.class.beam_m / 2.0, bx * s.class.beam_m / 2.0);
        let ends = [col_at(s.craft.x + bx * half, s.craft.y + by * half), col_at(s.craft.x - bx * half, s.craft.y - by * half), col_at(s.craft.x + sx, s.craft.y + sy), col_at(s.craft.x - sx, s.craft.y - sy)];
        let c0 = ends.iter().cloned().fold(f32::MAX, f32::min).floor() as i32;
        let c1 = (ends.iter().cloned().fold(f32::MIN, f32::max).ceil() as i32 - 1).max(c0);
        // Her hull: a band from the waterline (or what the sea leaves of it) to her rail.
        let (h0, h1) = (row_at(low.max(0.0)).round() as i32, row_at(deck).round() as i32);
        if low < deck {
            let (top, bottom) = (h1.min(h0 - 1), h0.max(h1 + 1));
            for row in top..bottom {
                for c in c0..=c1 {
                    // Her rail as a line when there is room for it under her planking.
                    put(f, &mut depth, c, row, d, if row == top && bottom - top > 2 { '_' } else { '#' }, shade(HULL));
                }
            }
        }
        // Masts, and canvas on them if she has sail set.
        let mid = (s.layout.bow_y + s.layout.stern_y) as f32 / 2.0;
        let yard = s.class.beam_m * 1.8 * (0.4 + 0.6 * aspect(s.craft.heading, seen.bearing).cos().abs());
        for (k, m) in s.layout.masts.iter().enumerate() {
            let along = mid - m.y as f32;
            let (mx, my) = (s.craft.x + bx * along, s.craft.y + by * along);
            let mc = col_at(mx, my).floor() as i32;
            // A mast that has lost its topmast stands about half as high; a split sail hangs in ribbons.
            let top = deck + s.class.length_m * 0.45 * s.rigging.tall(k);
            let split = s.rigging.sails.iter().any(|x| x.mast == Some(k) && x.canvas.gone());
            let (t0, t1) = (row_at(top).round() as i32, row_at(deck.max(low)).round() as i32);
            for row in t0..t1 {
                put(f, &mut depth, mc, row, d, '|', shade(MAST));
            }
            if s.set > 0.05 {
                let w = (yard / 2.0 / d / fld.width * fld.cols as f32).max(0.5);
                let (r0, r1) = (row_at(top * 0.92).round() as i32, row_at((deck + 1.5 + (top - deck) * 0.5 * (1.0 - s.set)).max(low)).round() as i32);
                for row in r0..r1 {
                    for c in (mc as f32 - w).round() as i32..=(mc as f32 + w).round() as i32 {
                        if split && (c * 5 + row * 3).rem_euclid(4) != 0 {
                            continue;
                        }
                        put(f, &mut depth, c, row, d - 0.1, if row == r0 { '=' } else { '%' }, shade(CANVAS));
                    }
                }
            }
        }
    }
    // The rain, and then the fog and the smoke, which are nearer as a rule.
    let from = above_sea(e, air.sea_level);
    let dim = 0.15 + 0.85 * light;
    let near: Vec<Murk> = g.smoke.iter().map(|(m, _)| m).chain(&g.fog.murks).copied().collect();
    veil(f, &g.weather.squalls.rain, RAIN.scale(dim), true, &fld, r, from, &depth);
    veil(f, &near, FOG.scale(dim), false, &fld, r, from, &depth);
    // The reticle, on the horizontal down the middle.
    let (mc, mr) = (r.w / 2, (fld.row(0.0).round() as i32).clamp(0, r.h - 3));
    let mark = |f: &mut Frame, c: i32, row: i32, ch: char| {
        if c >= 0 && row >= 0 && c < r.w && row < r.h - 1 {
            let under = f.get(r.x + c, r.y + row).bg;
            f.set(r.x + c, r.y + row, Cell::new(ch, MARK, under));
        }
    };
    for k in 3..=5 {
        mark(f, mc - k, mr, '-');
        mark(f, mc + k, mr, '-');
    }
    for k in 2..=3 {
        mark(f, mc, mr - k, '|');
        mark(f, mc, mr + k, '|');
    }
    mark(f, mc, mr, '+');
    let note = match gl.hold.and_then(|i| g.ships.get(i)) {
        Some(s) if !g.in_sight(s.id) && !gl.shows(g, s.id) => format!(" the {}  lost to sight ", s.name),
        Some(s) => {
            let b = (s.craft.x - e.0).atan2(-(s.craft.y - e.1));
            format!(" the {}  {}  {} ", s.name, range_words((s.craft.x - e.0).hypot(s.craft.y - e.1)), aspect_short(s.craft.heading, b))
        }
        None => format!(" {} ", relative_short(gl.rel)),
    };
    let ny = mr + 5;
    if ny < r.h - 1 {
        let nx = (mc - note.len() as i32 / 2).clamp(0, (r.w - note.len() as i32).max(0));
        f.text_clip(r.x + nx, r.y + ny, r.w - nx, &note, MARK, bg);
    }
    // The compass along the foot.
    let foot = r.y + r.h - 1;
    f.fill(Rect::new(r.x, foot, r.w, 1), Cell::new('-', Rgb(90, 92, 104), bg));
    for frac in [0.1f32, 0.5, 0.9] {
        let b = fld.bearing_of((frac * r.w as f32) as i32);
        let s = format!(" {} {:03.0} ", points(b), b.to_degrees());
        let x = (frac * r.w as f32) as i32 - s.len() as i32 / 2;
        if x >= 0 && x + s.len() as i32 <= r.w {
            f.text(r.x + x, foot, &s, Rgb(214, 206, 180), bg);
        }
    }
}

/// The squalls that way, over the sea and the sky: the cloud, its foot dark and its top heaped up, and
/// the white water where its wind strikes the sea. The rain between them is hung by [`veil`].
fn squalls(f: &mut Frame, g: &Game, fld: &Field, r: Rect, eye: (f32, f32, f32), light: f32, depth: &mut [f32]) {
    let eye_h = eye.2 - g.sea.tide();
    let dim = 0.15 + 0.85 * light;
    for s in g.weather.squalls.all.iter().filter(|s| s.strength > 0.1) {
        for c in 0..r.w {
            let b = fld.bearing_of(c);
            let at = |d: f32| (eye.0 + b.sin() * d, eye.1 - b.cos() * d);
            if let Some((near, far)) = s.along((eye.0, eye.1), b, LEANS) {
                let (near, far) = (near.max(60.0), far.min(FAR));
                // The highest of its top along the line of sight; its foot, from the far edge up to the near one.
                let top = (0..=8).map(|k| near + (far - near) * k as f32 / 8.0).map(|d| { let (x, y) = at(d); sight::elevation(eye_h, d, s.cloud_top(x, y)) }).fold(f32::MIN, f32::max);
                let (foot, brow) = (sight::elevation(eye_h, far, CLOUD.0), sight::elevation(eye_h, near, CLOUD.0));
                for row in fld.row(top).round().max(0.0) as i32..(fld.row(foot).round() as i32).min(r.h - 1) {
                    let el = fld.elevation_of(row);
                    // How far up its face, and how the cloud lies in heaps on it.
                    let up = ((el - brow) / (top - brow).max(1e-3)).clamp(0.0, 1.0);
                    let heap = value2(77, b * 22.0, el * 30.0);
                    let (ch, fg, bg) = match up + 0.5 * (heap - 0.5) {
                        u if u < 0.12 => (if heap > 0.6 { ':' } else { ' ' }, Rgb(70, 86, 110), Rgb(36, 42, 56)),
                        u if u < 0.75 => (if heap > 0.6 { '%' } else if heap > 0.42 { ':' } else { ' ' }, Rgb(126, 132, 146), Rgb(70, 86, 110)),
                        _ => (if heap > 0.5 { '@' } else { '%' }, Rgb(206, 206, 212), Rgb(126, 132, 146)),
                    };
                    depth[(row * r.w + c) as usize] = near;
                    f.set(r.x + c, r.y + row, Cell::new(ch, fg.scale(dim), bg.scale(dim)));
                }
            }
            // White water: the line where it strikes with the spray torn up over it, thinner the higher
            // (a glass shows it as soon as she is a mile or two off), and the caps on the sea behind that.
            let chance = |row: i32, salt: i32| (hash3(c, row, salt, 0x5C0A) & 0xFF) as f32 / 255.0;
            let white = WHITE_WATER.scale(dim);
            let front = s.front_along((eye.0, eye.1), b).filter(|d| (30.0..sight::horizon(eye_h)).contains(d));
            let line = front.map(|d| fld.row(sight::elevation(eye_h, d, 0.0)).round() as i32);
            if let (Some(d), Some(line)) = (front, line) {
                let top = fld.row(sight::elevation(eye_h, d, SPRAY * (0.5 + value2(83, b * 180.0, g.time as f32 / 6.0)))).round() as i32;
                for row in top.max(0)..line.min(r.h - 1) {
                    let k = (row * r.w + c) as usize;
                    if depth[k] > d && chance(row, (g.time * 2.0) as i32) < 0.55 * (row - top + 1) as f32 / (line - top) as f32 {
                        depth[k] = d;
                        f.set(r.x + c, r.y + row, Cell::new(if (c + row) % 2 == 0 { '\'' } else { '*' }, white, RAIN.scale(dim)));
                    }
                }
            }
            for row in 0..r.h - 1 {
                let el = fld.elevation_of(row);
                let struck = line == Some(row);
                if depth[(row * r.w + c) as usize] != f32::MAX || el >= 0.0 && !struck {
                    continue;
                }
                let (x, y) = at((eye_h / (-el).max(1e-5).tan()).min(FAR));
                if struck || chance(row, (g.time / 1.5) as i32) < 0.4 * s.gust(x, y) {
                    let bg = f.get(r.x + c, r.y + row).bg;
                    f.set(r.x + c, r.y + row, Cell::new(if struck && chance(row, 7) < 0.75 { '^' } else if chance(row, 9) < 0.6 { '~' } else { '*' }, white, bg));
                }
            }
        }
    }
}

/// Murk over the picture (fog and smoke, or rain): each cell fades to `face` by how much of it its line
/// of sight passes through before it comes to what is drawn there (`depth`), and to the sky over its
/// top. So a bank is a grey wall standing on the sea, and a ship's masts stand out of a low one; and
/// rain (`streaks`) is a dark curtain from the cloud to the sea.
#[allow(clippy::too_many_arguments)]
fn veil(f: &mut Frame, murks: &[Murk], face: Rgb, streaks: bool, fld: &Field, r: Rect, eye: V3, depth: &[f32]) {
    if murks.is_empty() {
        return;
    }
    for c in 0..r.w {
        let b = fld.bearing_of(c);
        let dir = (b.sin(), -b.cos());
        // Those that lie that way at all, whatever their tops.
        let there: Vec<&Murk> = murks.iter().filter(|m| fog::chord(m, [eye[0], eye[1], 0.0], dir, 0.0, FAR).is_some()).collect();
        if there.is_empty() {
            continue;
        }
        for row in 0..r.h - 1 {
            let climb = fld.elevation_of(row).tan();
            let at = depth[(row * r.w + c) as usize];
            let thing = at < f32::MAX;
            // The sea is as far off as the line takes to come down to it; the sky is beyond everything.
            let far = if thing { at } else if at == f32::MAX && climb < 0.0 { (eye[2] / -climb).min(FAR) } else { FAR };
            let hides = |far: f32| 1.0 - (-there.iter().filter_map(|m| fog::chord(m, eye, dir, climb, far).map(|(a, b)| fog::sigma(m.visibility) * (b - a))).sum::<f32>()).exp();
            let hid = hides(far);
            // What stands in the rain or before it has the curtain behind it.
            let behind = if streaks && thing { hides(FAR) } else { hid };
            if behind < 0.05 {
                continue;
            }
            let old = f.get(r.x + c, r.y + row);
            if streaks && hid > 0.6 && !(thing && hid < 0.98) {
                // Falling in shafts, some thicker than others.
                let shaft = value2(91, c as f32 / 5.0, row as f32 / 40.0);
                let ch = if (c * 7 + row * 11).rem_euclid(13) < (9.0 * shaft) as i32 { if (c + row) % 3 == 0 { ':' } else { '|' } } else { ' ' };
                f.set(r.x + c, r.y + row, Cell::new(ch, face.lerp(Rgb(150, 160, 176), 0.6), old.bg.lerp(face, hid)));
                continue;
            }
            let ch = if hid > if thing { 0.98 } else { 0.6 } { ' ' } else { old.ch };
            f.set(r.x + c, r.y + row, Cell::new(ch, old.fg.lerp(face, hid * if thing { 0.7 } else { 1.0 }), old.bg.lerp(face, behind)));
        }
    }
}

/// Mark the field on the chart: its two edges dotted out and the bearing
/// down the middle. `to_screen` maps sea x, y to a chart cell.
pub fn chart_field(g: &Game, gl: &Glass, reach: f32, mut put: impl FnMut(f32, f32, char)) {
    let e = eye(g);
    let b = gl.bearing(g);
    for (a, ch, step) in [(b - gl.field / 2.0, '.', 2), (b + gl.field / 2.0, '.', 2), (b, ':', 3)] {
        for k in 1..=24 {
            if k % step == 0 {
                let d = reach * k as f32 / 24.0;
                put(e.0 + a.sin() * d, e.1 - a.cos() * d, ch);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearings_in_points_and_aspect() {
        let p = |n: f32| n * POINT;
        assert_eq!(relative_words(0.0), "dead ahead");
        assert_eq!(relative_words(p(3.0)), "three points on the starboard bow");
        assert_eq!(relative_words(-p(8.0)), "on the larboard beam");
        assert_eq!(relative_words(-p(14.0)), "two points on the larboard quarter");
        assert_eq!(relative_words(PI), "right astern");
        assert_eq!(relative_short(p(3.2)), "3pt stbd bow");
        // She heads north, we bear east of her: we see her starboard side.
        assert_eq!(aspect_words(0.0, -PI / 2.0), "broadside on, her starboard side to us");
        assert_eq!(aspect_words(0.0, 0.0), "stern on");
        assert_eq!(aspect_words(PI, 0.0), "bows on");
        assert_eq!(aspect_words(0.0, -PI * 0.7), "her starboard bow to us");
        assert_eq!(range_words(148.0), "about 150 m");
        assert_eq!(range_words(1111.0), "about 6 cables");
    }
}
