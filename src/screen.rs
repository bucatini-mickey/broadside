//! The command screen (after `docs/legacy/08_interface.md`):
//!
//! ```text
//! +- THE SHIP --------------+- CHART ---------------------------+
//! | her own grid, bow up,   |  the sea round her, north up      |
//! | at the level you look   +-----------------------------------+
//! | at, with her people at  | status: time, heading in points,  |
//! | their work              | log, the wind on her; the watch,  |
//! |                         | bells and glass; the weather;     |
//! |                         | sail, quarters                    |
//! |                         | 1 LOG 2 CREW 3 ORDERS 4 SIGNALS 5 SHIP 6 KEYS|
//! |                         |   one panel, the full width       |
//! +-------------------------+-----------------------------------+
//! | the keys worth keeping in front of you                       |
//! ```

use crate::about;
use crate::bells::{self, BRASS, SAND};
use crate::crew::{Person, Role, SKILLS};
use crate::drill;
use crate::fall::{self, Prediction};
use crate::fog;
use crate::game::Game;
use crate::glass::{self, Glass};
use crate::mess;
use crate::mood;
use crate::morale::Morale;
use crate::rig;
use crate::rigging;
use crate::ship::{wrap, Fire, Ship};
use crate::signals::{self, Addressee, Request};
use crate::squall::{self, Squall, Told};
use crate::stores::{self, figure};
use crate::weather;
use std::f32::consts::{PI, TAU};
use tachyon::ballistics::{Placement, V3};
use tachyon::craft;
use tachyon::prelude::*;
use tachyon::rng::hash3;
use tachyon::sea::screen_axes;
use tachyon::ui::{self, keybar, panel, tabs, Log, Table, Theme};
use tachyon::view::Met;

/// How strong the parallax view is (`P`): the render lab's "low", the depth picked for it.
pub const PARALLAX: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Log,
    Crew,
    Orders,
    /// The signal book, what is flying, and your squadron (UI-06).
    Signals,
    Ship,
    Keys,
}

pub const PANELS: [&str; 6] = ["LOG", "CREW", "ORDERS", "SIGNALS", "SHIP", "KEYS"];

impl Panel {
    /// The panel after this one, for Tab.
    pub fn next(self) -> Panel {
        match self {
            Panel::Log => Panel::Crew,
            Panel::Crew => Panel::Orders,
            Panel::Orders => Panel::Signals,
            Panel::Signals => Panel::Ship,
            Panel::Ship => Panel::Keys,
            Panel::Keys => Panel::Log,
        }
    }

    /// The panel on key `1`..`6`.
    pub fn on_key(c: char) -> Option<Panel> {
        Some(match c {
            '1' => Panel::Log,
            '2' => Panel::Crew,
            '3' => Panel::Orders,
            '4' => Panel::Signals,
            '5' => Panel::Ship,
            '6' => Panel::Keys,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Commanding from the quarterdeck: the whole ship in view.
    Command,
    /// Being the captain: walk her decks, see what he sees.
    Walk,
    /// A cursor to look at anything aboard.
    Look,
    /// Looking out, with the glass or by eye: the ship pane is the view.
    Glass,
}

pub struct Ui {
    pub panel: Panel,
    pub mode: Mode,
    pub view: MapView,
    pub level: i32,
    pub cursor: Pos,
    pub mpc: f32,
    pub crew: Table,
    pub theme: Theme,
    pub message: String,
    pub confirm_strike: bool,
    pub glass: Glass,
    /// The SIGNALS panel: the signal chosen (a place in the book), and whom it is for
    /// (0 the squadron, then each ship in company with you in turn).
    pub sig: usize,
    pub sig_to: usize,
    /// What the gun captain last said of his shot (when, and the dry run), drawn on the chart for a while (GUN-19).
    pub preview: Option<(f64, Prediction)>,
    /// What the ship pane's rigging covers, cell by cell, in the parallax view.
    pub aloft: rig::Aloft,
    /// The inside of the ship pane at the last draw: where a click looks.
    pub pane: Rect,
    /// The lesson a tutorial has open, said under the screen (`tutor`); none outside one.
    pub lesson: Option<String>,
}

/// The ships of your own side in company with you, by number (not your own).
pub fn consorts(g: &Game) -> Vec<usize> {
    let you = g.you();
    (1..g.ships.len()).filter(|&i| g.ships[i].faction == you.faction && !g.ships[i].struck).collect()
}

/// What is drawn at a cell of her grid that has nothing of hers in it: the sea, or another ship
/// lying there. `None` where the cell is hers.
fn outboard(g: &Game, at: Pos) -> Option<String> {
    let you = g.you();
    if you.craft.in_footprint(at.x, at.y) || you.craft.scene.things.has_any_at(at) {
        return None;
    }
    let p = you.craft.placement().to_world([at.x as f32 + 0.5, at.y as f32 + 0.5, at.z as f32 + 0.5]);
    let other = g.ships[1..].iter().find(|s| g.in_sight(s.id) && s.craft.top_look(p).is_some());
    Some(other.map_or_else(|| "the sea".into(), |s| format!("the {}", s.name)))
}

/// The words for whom a signal is made to.
pub fn addressee_words(g: &Game, to: Addressee) -> String {
    match to {
        Addressee::Squadron => "the squadron".into(),
        Addressee::Ship(i) => g.ships.get(i).map(|s| format!("the {}", s.name)).unwrap_or_else(|| "no ship".into()),
    }
}

impl Ui {
    /// Whom the signal chosen is made to now: the squadron, or one of the ships in company.
    pub fn addressee(&self, g: &Game) -> Addressee {
        match consorts(g).get(self.sig_to.wrapping_sub(1)) {
            Some(&i) if self.sig_to > 0 => Addressee::Ship(i),
            _ => Addressee::Squadron,
        }
    }

    /// Keys in the SIGNALS panel: up and down choose a signal, left and right
    /// whom it is for, Enter makes it (a hand is sent to hoist it). Says what
    /// came of it, if anything did; `None` for a key the panel does not use.
    pub fn signal_key(&mut self, g: &mut Game, key: Key) -> Option<String> {
        let n = signals::BOOK.len();
        let ships = consorts(g).len();
        match key {
            Key::Up => self.sig = (self.sig + n - 1) % n,
            Key::Down => self.sig = (self.sig + 1) % n,
            Key::Left => self.sig_to = (self.sig_to + ships) % (ships + 1),
            Key::Right => self.sig_to = (self.sig_to + 1) % (ships + 1),
            Key::Enter => {
                let to = self.addressee(g);
                let number = signals::BOOK[self.sig.min(n - 1)].number;
                let you = &mut g.ships[0];
                if you.struck {
                    return Some("A ship that has struck makes no signals.".into());
                }
                you.orders.signal = Some(Request { number, to, reply: false });
                // (Two of them ask something of you as well.)
                let yours = match (number, to) {
                    (5, Addressee::Squadron) => " You lead: tack her (v) when they have answered, and each tacks after you.",
                    (6, Addressee::Squadron) => " They wear as the flags come down: wear her then (V), to go with them.",
                    _ => "",
                };
                return Some(format!("Make {} to {}: a hand is sent to the flag locker.{yours}", signals::words(number), addressee_words(g, to)));
            }
            _ => return None,
        }
        // The addressee may have gone (a consort struck): fall back to the squadron.
        if self.sig_to > consorts(g).len() {
            self.sig_to = 0;
        }
        Some(String::new())
    }
}

impl Ui {
    pub fn new(g: &Game) -> Ui {
        let you = g.you();
        let mut view = MapView::new();
        view.wide = true;
        view.lighting = true;
        view.depth = 3;
        view.up_depth = 0;
        let l = &you.layout;
        Ui {
            panel: Panel::Log,
            mode: Mode::Command,
            view,
            level: l.deck_z,
            cursor: Pos::new(l.cx, (l.bow_y + l.stern_y) / 2, l.deck_z),
            mpc: 24.0,
            crew: Table::default(),
            theme: Theme::default(),
            message: String::new(),
            confirm_strike: false,
            glass: Glass::new(true),
            sig: 0,
            sig_to: 0,
            preview: None,
            aloft: rig::Aloft::default(),
            pane: Rect::default(),
            lesson: None,
        }
    }

    /// Turn the parallax view of the ship pane on or off; says which.
    pub fn toggle_parallax(&mut self) -> &'static str {
        let on = self.view.parallax <= 0.0;
        self.view.parallax = if on { PARALLAX } else { 0.0 };
        if on {
            "Parallax on: her masts and sails stand over the deck, and what is higher swells. P for the flat plan."
        } else {
            "Parallax off: one level at a time."
        }
    }

    /// The cell of the ship pane (column, row; a wide cell counting as one) that lies over `p` on
    /// the level looked at: where the look cursor is lit.
    fn cell_over(&self, p: Pos) -> Option<(i32, i32)> {
        let (cols, rows) = self.view.cells_for(self.pane);
        if self.view.parallax > 0.0 {
            (0..rows).flat_map(|sy| (0..cols).map(move |sx| (sx, sy))).find(|&(sx, sy)| self.view.shown(sx, sy).is_some_and(|s| s.floor == p))
        } else {
            let (sx, sy) = (p.x - self.view.center.x + cols / 2, p.y - self.view.center.y + rows / 2);
            (sx >= 0 && sy >= 0 && sx < cols && sy < rows && p.z == self.view.center.z).then_some((sx, sy))
        }
    }

    /// What cell (sx, sy) of the ship pane shows in the parallax view, in the words of the look
    /// cursor: what hangs aloft there, then the cell seen under it, on whatever level it stands.
    pub fn seen(&self, g: &Game, sx: i32, sy: i32) -> Vec<(String, Rgb)> {
        let Some(s) = self.view.shown(sx, sy) else { return Vec::new() };
        let at = if matches!(s.met, Met::Nothing | Met::Unseen) { s.floor } else { s.at };
        let mut out = Vec::new();
        let dim = Rgb(150, 150, 160);
        if let Some(part) = self.aloft.at(sx, sy) {
            out.push((format!("{}, aloft", capitalise(&part.words(g))), Rgb(228, 220, 194)));
            out.push(("under it:".to_string(), dim));
        }
        if let Some(what) = outboard(g, at) {
            out.push((capitalise(&what), Rgb(206, 206, 212)));
            return out;
        }
        if at.z != s.floor.z {
            let way = if at.z < s.floor.z { "below" } else { "above" };
            out.push((format!("{way}, on the {}:", g.you().layout.level_name(at.z)), dim));
        }
        out.extend(look_at(g, at));
        out
    }

    /// The look cursor's words. In the parallax view they are of what the lit cell shows.
    pub fn cursor_words(&self, g: &Game) -> Vec<(String, Rgb)> {
        match self.cell_over(self.cursor) {
            Some((sx, sy)) if self.view.parallax > 0.0 => self.seen(g, sx, sy),
            _ => look_at(g, self.cursor),
        }
    }

    /// Put the look cursor on the man (or thing) standing at `p`. In the parallax view he stands
    /// a little further from the middle than the planks he stands on, so the cursor goes where he
    /// is drawn.
    pub fn look_to(&mut self, g: &Game, p: Pos) {
        self.mode = Mode::Look;
        self.cursor = p;
        if self.view.parallax > 0.0 {
            let l = &g.you().layout;
            let (cx, cy) = (l.cx, (l.bow_y + l.stern_y) / 2);
            let out = 1.0 + self.view.parallax * 0.6;
            self.cursor = Pos::new(cx + ((p.x - cx) as f32 * out).round() as i32, cy + ((p.y - cy) as f32 * out).round() as i32, p.z);
        }
    }

    /// A click at screen cell (x, y): on the ship pane it moves the look cursor to what was
    /// clicked (walking, or off her into the sea, it only names it). False if it was not on the pane.
    pub fn click(&mut self, g: &Game, x: i32, y: i32) -> bool {
        if self.mode == Mode::Glass || !self.pane.contains(x, y) {
            return false;
        }
        let (cols, rows) = self.view.cells_for(self.pane);
        let (sx, sy) = ((x - self.pane.x) / if self.view.wide { 2 } else { 1 }, y - self.pane.y);
        if sx >= cols || sy >= rows {
            return false;
        }
        let floor = match self.view.shown(sx, sy) {
            Some(s) => s.floor,
            None => Pos::new(self.view.center.x - cols / 2 + sx, self.view.center.y - rows / 2 + sy, self.view.center.z),
        };
        let at = self.view.shown(sx, sy).filter(|s| !matches!(s.met, Met::Nothing | Met::Unseen)).map_or(floor, |s| s.at);
        if self.mode == Mode::Walk || (self.aloft.at(sx, sy).is_none() && outboard(g, at).is_some()) {
            self.message = format!("You see: {}.", self.glimpse(g, sx, sy, floor));
        } else {
            self.mode = Mode::Look;
            self.cursor = floor;
        }
        true
    }

    /// A few words for what a walking captain sees at a clicked cell.
    fn glimpse(&self, g: &Game, sx: i32, sy: i32, floor: Pos) -> String {
        if let Some(part) = self.aloft.at(sx, sy) {
            return part.words(g);
        }
        let shown = self.view.shown(sx, sy);
        let at = shown.filter(|s| !matches!(s.met, Met::Nothing | Met::Unseen)).map_or(floor, |s| s.at);
        let you = g.you();
        let scene = &you.craft.scene;
        if let Some(what) = outboard(g, at) {
            return what;
        }
        if shown.map_or(!self.view.visible(floor) && !self.view.has_seen(&scene.world, floor), |s| s.met == Met::Unseen) {
            return "nothing you can make out from here".into();
        }
        // A man is named only if he is in sight now; from memory there is only the furniture.
        let now = shown.map_or(self.view.visible(floor), |s| s.met == Met::Thing || self.view.visible(s.at));
        if let Some(man) = scene.things.at(at).find_map(|(id, _)| you.people.iter().find(|q| q.thing == Some(id))).filter(|_| now) {
            return format!("{}, {}", man.name(), man.role.name());
        }
        if let Some((_, t)) = scene.things.at(at).filter(|(_, t)| now || scene.things.kind_of(t).layer == Layer::Furniture).max_by_key(|(_, t)| scene.things.kind_of(t).layer) {
            return scene.things.kind_of(t).name.clone();
        }
        let w = &scene.world;
        match w.index(at) {
            Some(i) if you.craft.in_footprint(at.x, at.y) && w.tile[i] != Tile::Open => format!("{} of {}", w.tile[i].name(), w.mats.get(w.mat[i]).name),
            _ => "the sea".into(),
        }
    }
}

const POINTS: [&str; 32] = [
    "N", "N by E", "NNE", "NE by N", "NE", "NE by E", "ENE", "E by N", "E", "E by S", "ESE", "SE by E", "SE", "SE by S", "SSE", "S by E", "S", "S by W", "SSW", "SW by S", "SW", "SW by W", "WSW", "W by S", "W", "W by N", "WNW", "NW by W", "NW", "NW by N", "NNW", "N by W",
];

/// A compass heading in points: "NE by E".
pub fn points(h: f32) -> &'static str {
    POINTS[((h.rem_euclid(TAU) / (TAU / 32.0)).round() as usize) % 32]
}

/// Beaufort's words for a wind of `ms` metres a second.
pub fn beaufort(ms: f32) -> &'static str {
    weather::BEAUFORT[weather::force(ms) as usize].1
}

/// Where the wind is coming from relative to her: "on the larboard quarter".
pub fn wind_on(heading: f32, wind: (f32, f32)) -> String {
    let from = wind.0.atan2(-wind.1) + PI;
    let rel = wrap(from - heading);
    let side = if rel >= 0.0 { "starboard" } else { "larboard" };
    let a = rel.abs().to_degrees();
    match a {
        a if a < 25.0 => "dead ahead".into(),
        a if a < 70.0 => format!("on the {side} bow"),
        a if a < 110.0 => format!("on the {side} beam"),
        a if a < 160.0 => format!("on the {side} quarter"),
        _ => "dead astern".into(),
    }
}

/// How much of her canvas is set, in words.
pub fn sail_words(s: f32) -> &'static str {
    match s {
        s if s < 0.05 => "furled",
        s if s < 0.4 => "topsails",
        s if s < 0.7 => "fighting sail",
        s if s < 0.9 => "plain sail",
        _ => "all plain sail",
    }
}

pub fn draw(f: &mut Frame, g: &Game, ui: &mut Ui) {
    let t = ui.theme;
    f.clear(t.bg);
    let (w, h) = (f.width(), f.height());
    let foot = 2;
    if ui.mode == Mode::Glass {
        ui.glass.follow(g);
    }
    let left_w = (w / 2).max(40).min(w - 40);
    let ship_r = Rect::new(0, 0, left_w, h - foot);
    let right_x = left_w;
    let right_w = w - left_w;
    let chart_h = ((h - foot) * 2 / 5).max(8);
    draw_ship_pane(f, g, ui, ship_r);
    let chart_in = panel(f, Rect::new(right_x, 0, right_w, chart_h), &format!("CHART  {:.0} m a cell", ui.mpc), &t);
    draw_chart(f, g, ui, chart_in);
    let strip = Rect::new(right_x, chart_h, right_w, STRIP_ROWS);
    draw_strip(f, g, strip, &t);
    let tabs_y = chart_h + STRIP_ROWS;
    let active = PANELS.iter().position(|p| *p == panel_name(ui.panel)).unwrap_or(0);
    tabs(f, right_x + 1, tabs_y, right_w - 2, &PANELS, active, &t);
    let body = panel(f, Rect::new(right_x, tabs_y + 1, right_w, h - foot - tabs_y - 1), "", &t);
    match ui.panel {
        Panel::Log => draw_log(f, g, ui, body),
        Panel::Crew => draw_crew(f, g, ui, body),
        Panel::Orders => draw_orders(f, g, body, &t),
        Panel::Signals => draw_signals(f, g, ui, body),
        Panel::Ship => draw_ship_info(f, g, body, &t),
        Panel::Keys => draw_keys(f, body, &t),
    }
    draw_footer(f, g, ui, Rect::new(0, h - foot, w, foot));
}

fn panel_name(p: Panel) -> &'static str {
    match p {
        Panel::Log => "LOG",
        Panel::Crew => "CREW",
        Panel::Orders => "ORDERS",
        Panel::Signals => "SIGNALS",
        Panel::Ship => "SHIP",
        Panel::Keys => "KEYS",
    }
}

fn draw_ship_pane(f: &mut Frame, g: &Game, ui: &mut Ui, r: Rect) {
    let you = g.you();
    let t = ui.theme;
    if ui.mode == Mode::Glass {
        let inner = panel(f, r, &glass::title(g, &ui.glass), &t);
        glass::draw(f, g, &ui.glass, inner, t.bg);
        return;
    }
    let walk_pos = you.you().and_then(|id| you.craft.scene.things.get(id)).map(|th| th.pos());
    let (center, title) = match ui.mode {
        Mode::Walk => {
            let p = walk_pos.unwrap_or(ui.cursor);
            ui.level = p.z;
            (p, format!("THE {} - you, on the {}", you.name.to_uppercase(), you.layout.level_name(p.z)))
        }
        Mode::Look => (Pos::new(you.layout.cx, (you.layout.bow_y + you.layout.stern_y) / 2, ui.cursor.z), format!("THE {} - looking: {}", you.name.to_uppercase(), you.layout.level_name(ui.cursor.z))),
        Mode::Command | Mode::Glass => (Pos::new(you.layout.cx, (you.layout.bow_y + you.layout.stern_y) / 2, ui.level), format!("THE {} - {}", you.name.to_uppercase(), you.layout.level_name(ui.level))),
    };
    let title = if ui.view.parallax > 0.0 { format!("{title} - parallax") } else { title };
    let inner = panel(f, r, &title, &t);
    ui.pane = inner;
    ui.view.center = center;
    ui.view.observer = if ui.mode == Mode::Walk { walk_pos } else { None };
    ui.view.sight_radius = 30;
    ui.view.cursor = if ui.mode == Mode::Look { Some(ui.cursor) } else { None };
    let others: Vec<&tachyon::craft::Craft> = g.ships[1..].iter().filter(|s| g.in_sight(s.id)).map(|s| &s.craft).collect();
    craft::draw(f, inner, &mut ui.view, &you.craft, &g.sea, &others);
    bell_on_ship(f, g, inner, &ui.view);
    effects_on_ship(f, g, inner, &ui.view, &you.craft.placement());
    // Masts and canvas over the deck (the parallax view only).
    ui.aloft = rig::draw(f, g, &ui.view, inner);
    squall_on_ship(f, g, inner, &ui.view);
    fog_on_ship(f, g, inner, &ui.view, &you.craft.placement());
}

/// Her bell shines out as it is struck, stroke by stroke (LIF-02), if you are looking at the deck it hangs on
/// and there is nobody standing in front of it.
fn bell_on_ship(f: &mut Frame, g: &Game, area: Rect, view: &MapView) {
    let (you, at) = (g.you(), g.you().layout.bell);
    let (Some(strokes), true) = (bells::striking(you), view.center.z == at.z) else { return };
    let (cols, rows) = view.cells_for(area);
    let cell = if view.parallax > 0.0 { view.project(at.x as f32, at.y as f32, 0.0) } else { Some((at.x - view.center.x + cols / 2, at.y - view.center.y + rows / 2)) };
    let Some((sx, sy)) = cell.filter(|c| (0..cols).contains(&c.0) && (0..rows).contains(&c.1)) else { return };
    let (x, y) = (area.x + if view.wide { sx * 2 } else { sx }, area.y + sy);
    let was = f.get(x, y);
    if was.ch == 'A' {
        // (The two strokes of a pair are told apart by their brightness.)
        f.set(x, y, Cell::new('A', Rgb(24, 18, 8), if strokes % 2 == 1 { Rgb(255, 240, 190) } else { BRASS }));
    }
}

/// A squall on her (ENV-04): the sea white with the wind, and rain falling on it and on her decks. No
/// man, gun or plank of her is ever painted over.
fn squall_on_ship(f: &mut Frame, g: &Game, area: Rect, view: &MapView) {
    let you = g.you();
    let (x, y) = (you.craft.x, you.craft.y);
    let (gust, rain) = (g.weather.squalls.gust(x, y), g.weather.squalls.rains(x, y));
    if gust < 0.1 && rain < 0.1 {
        return;
    }
    let (cols, rows) = view.cells_for(area);
    let (x0, y0) = (view.center.x - cols / 2, view.center.y - rows / 2);
    let wide = if view.wide { 2 } else { 1 };
    let dim = 0.3 + 0.7 * glass::daylight(g.time);
    let tick = (2.0 * g.time) as i32;
    for sy in 0..rows {
        for sx in 0..cols * wide {
            let (px, py) = (area.x + sx, area.y + sy);
            let c = f.get(px, py);
            let own = you.craft.in_footprint(x0 + sx / wide, y0 + sy);
            let chance = |salt: i32| (hash3(sx, sy, salt, 0x5C0A) & 0xFFFF) as f32 / 65535.0;
            if chance(tick) < 0.06 * rain && (open_water(c.ch) || own && matches!(c.ch, '.' | ',')) {
                f.set(px, py, Cell::new(if (sx + sy) % 2 == 0 { '\'' } else { ',' }, Rgb(160, 180, 206).scale(dim), c.bg));
            } else if !own && open_water(c.ch) && chance(tick / 3 + 7) < 0.3 * gust {
                f.set(px, py, Cell::new(if (sx + 2 * sy) % 3 == 0 { '*' } else { '~' }, glass::WHITE_WATER.scale(dim), c.bg));
            }
        }
    }
}

/// Fog round her (ENV-22): the sea and whatever is on it fade into it with their distance from the
/// captain. Her own decks are only veiled, never hidden: he knows his own ship.
fn fog_on_ship(f: &mut Frame, g: &Game, area: Rect, view: &MapView, place: &Placement) {
    let you = g.you();
    // The fog about her, taken over sixty metres round (the discs it is made of are not to show).
    let (x, y) = (you.craft.x, you.craft.y);
    let round = |r: f32| (0..8).map(move |k| (k as f32 * TAU / 8.0, r));
    let here = round(30.0).chain(round(60.0)).map(|(a, r)| g.fog.thickness(x + r * a.sin(), y - r * a.cos())).sum::<f32>() / 16.0;
    if here < fog::sigma(3000.0) {
        return;
    }
    let e = glass::eye(g);
    let face = glass::FOG.scale(0.15 + 0.85 * glass::daylight(g.time));
    let (cols, rows) = view.cells_for(area);
    let (x0, y0) = (view.center.x - cols / 2, view.center.y - rows / 2);
    let wide = if view.wide { 2 } else { 1 };
    for sy in 0..rows {
        for sx in 0..cols {
            let (wx, wy) = (x0 + sx, y0 + sy);
            let p = place.to_world([wx as f32 + 0.5, wy as f32 + 0.5, view.center.z as f32 + 0.5]);
            let mut hid = 1.0 - (-here * (p[0] - e.0).hypot(p[1] - e.1)).exp();
            let own = you.craft.in_footprint(wx, wy);
            if own {
                hid = hid.min(0.3);
            }
            for k in 0..wide {
                let (px, py) = (area.x + sx * wide + k, area.y + sy);
                let c = f.get(px, py);
                let ch = if hid > 0.75 && open_water(c.ch) { ' ' } else { c.ch };
                let bg = if own { c.bg.lerp(face, hid) } else { glass::fade(c.bg, face, hid) };
                f.set(px, py, Cell::new(ch, c.fg.lerp(face, 0.8 * hid), bg));
            }
        }
    }
}

fn effects_on_ship(f: &mut Frame, g: &Game, area: Rect, view: &MapView, place: &Placement) {
    let (cols, rows) = view.cells_for(area);
    let (x0, y0) = (view.center.x - cols / 2, view.center.y - rows / 2);
    let mut put = |p: V3, ch: char, fg: Rgb, smoke: bool| {
        let l = place.to_local(p);
        // In the parallax view a thing in the air or on the water is drawn at its own height.
        let (sx, sy) = if view.parallax > 0.0 {
            let Some(c) = view.project(l[0] - 0.5, l[1] - 0.5, l[2] - view.center.z as f32) else { return };
            c
        } else {
            (l[0].floor() as i32 - x0, l[1].floor() as i32 - y0)
        };
        if sx < 0 || sy < 0 || sx >= cols || sy >= rows {
            return;
        }
        let px = area.x + if view.wide { sx * 2 } else { sx };
        let old = f.get(px, area.y + sy);
        if smoke {
            let bg = old.bg.lerp(Rgb(170, 170, 162), 0.55);
            f.set(px, area.y + sy, Cell::new(old.ch, old.fg.lerp(bg, 0.5), bg));
            if view.wide {
                let o2 = f.get(px + 1, area.y + sy);
                f.set(px + 1, area.y + sy, Cell::new(o2.ch, o2.fg.lerp(bg, 0.5), bg));
            }
        } else {
            f.set(px, area.y + sy, Cell::new(ch, fg, old.bg));
        }
    };
    for (m, ttl) in &g.smoke {
        let r = m.radius.min(14.0) as i32;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r * r && (dx * 7 + dy * 13 + (*ttl as i32)).rem_euclid(3) != 0 {
                    put([m.x + dx as f32, m.y + dy as f32, 3.0], ' ', Rgb::WHITE, true);
                }
            }
        }
    }
    for m in &g.marks {
        put(m.at, m.ch, m.fg, false);
    }
    for s in &g.shots.shots {
        put(s.pos, if s.in_water { 'o' } else { '*' }, Rgb(255, 240, 200), false);
    }
}

/// Whether a chart cell is open sea (not a coast, a ship or a word): what the rays may be drawn on.
fn open_water(ch: char) -> bool {
    matches!(ch, ' ' | '~' | '*')
}

/// The compass bearing from one place to another (sea space: x east, y south).
fn bearing_between(from: (f32, f32), to: (f32, f32)) -> f32 {
    (to.0 - from.0).atan2(-(to.1 - from.1)).rem_euclid(TAU)
}

/// What the guns are laid on, in the words of the status strip and the chart: "Vigilante stbd beam, 480 m,
/// broadside (port)" (UI-19); "Vigilante: lost to sight" when the fog has her. `None` when no mark is named.
pub fn guns_on(g: &Game) -> Option<String> {
    let you = g.you();
    let t = you.orders.target.and_then(|i| g.ships.get(i))?;
    if !g.in_sight(t.id) {
        return Some(format!("{}: lost to sight", t.name));
    }
    let (dx, dy) = (t.craft.x - you.craft.x, t.craft.y - you.craft.y);
    let bearing = bearing_between((you.craft.x, you.craft.y), (t.craft.x, t.craft.y));
    Some(format!("{} {}, {:.0} m, {}", t.name, glass::relative_short(wrap(bearing - you.craft.heading)), dx.hypot(dy), glass::aspect_short(t.craft.heading, bearing)))
}

/// The rays dotted out from her on the chart, as bearings relative to her head with a stride
/// (every `n`th cell is dotted) and a brightness: her fore-and-aft line ahead (bright, every cell), astern,
/// her beams, and the four-point diagonals between them (fainter) (UI-18).
pub const RAYS: [(f32, u32, u8); 8] = [(0.0, 1, 0), (PI, 3, 1), (PI / 2.0, 2, 1), (-PI / 2.0, 2, 1), (PI / 4.0, 4, 2), (-PI / 4.0, 4, 2), (3.0 * PI / 4.0, 4, 2), (-3.0 * PI / 4.0, 4, 2)];

/// Fog on the chart (ENV-22): grey over the sea where it lies, the thicker the greyer (by what
/// forty metres of it hides). A wisp is dots on the water; the heart of a bank hides the water.
/// Land and ships keep their marks on the grey.
fn fog_on_chart(f: &mut Frame, g: &Game, area: Rect, cx: f32, cy: f32, mpc: f32) {
    let face = glass::FOG.scale(0.3 + 0.7 * glass::daylight(g.time));
    let cols = area.w / 2;
    let (right, down) = screen_axes(0.0);
    let q = 0.25 * mpc;
    for sy in 0..area.h {
        for sx in 0..cols {
            let (dx, dy) = ((sx - cols / 2) as f32 * mpc, (sy - area.h / 2) as f32 * mpc);
            let (x, y) = (cx + right.0 * dx + down.0 * dy, cy + right.1 * dx + down.1 * dy);
            let thick = [(-q, -q), (q, -q), (-q, q), (q, q)].iter().map(|o| g.fog.thickness(x + o.0, y + o.1)).sum::<f32>() / 4.0;
            let hid = 1.0 - (-thick * 40.0).exp();
            if hid < 0.1 {
                continue;
            }
            for k in 0..2 {
                let (px, py) = (area.x + sx * 2 + k, area.y + sy);
                let c = f.get(px, py);
                let bg = glass::fade(c.bg, face, hid);
                let cell = if !open_water(c.ch) {
                    Cell::new(c.ch, c.fg, bg)
                } else if hid < 0.28 {
                    Cell::new(if k == 0 { '.' } else { ' ' }, face, bg)
                } else {
                    Cell::new(if hid < 0.5 { c.ch } else { ' ' }, c.fg.lerp(face, hid), bg)
                };
                f.set(px, py, cell);
            }
        }
    }
}

/// The squalls on the chart (ENV-04), once your lookouts have called them: the sea dark under them, the
/// rain in strokes, and a line of white water where the wind strikes.
fn squalls_on_chart(f: &mut Frame, g: &Game, area: Rect, cx: f32, cy: f32, mpc: f32) {
    let called: Vec<&Squall> = g.weather.squalls.all.iter().filter(|s| s.told >= Told::Sighted).collect();
    if called.is_empty() {
        return;
    }
    let dim = 0.3 + 0.7 * glass::daylight(g.time);
    let cols = area.w / 2;
    let (right, down) = screen_axes(0.0);
    let fall = (g.time / 2.0) as i32;
    for sy in 0..area.h {
        for sx in 0..cols {
            let (dx, dy) = ((sx - cols / 2) as f32 * mpc, (sy - area.h / 2) as f32 * mpc);
            let (x, y) = (cx + right.0 * dx + down.0 * dy, cy + right.1 * dx + down.1 * dy);
            let Some((cover, behind)) = called.iter().map(|s| (s.cover(x, y), s.place(x, y).0)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|c| c.0 > 0.2) else { continue };
            for k in 0..2 {
                let (px, py) = (area.x + sx * 2 + k, area.y + sy);
                let c = f.get(px, py);
                let bg = if cover > 0.5 { glass::RAIN } else { Rgb(38, 44, 58) }.scale(dim);
                let cell = if !open_water(c.ch) {
                    Cell::new(c.ch, c.fg, bg)
                } else if behind < mpc.max(80.0) {
                    Cell::new('^', glass::WHITE_WATER.scale(dim), bg)
                } else {
                    let h = hash3(sx * 2 + k, sy, fall, 0x5C0A) & 0xFF;
                    Cell::new(if h < 40 { '\'' } else if h < 80 { ',' } else { ' ' }, Rgb(150, 160, 176).scale(dim), bg)
                };
                f.set(px, py, cell);
            }
        }
    }
}

fn draw_chart(f: &mut Frame, g: &Game, ui: &Ui, area: Rect) {
    let you = g.you();
    // The ships in sight as they are; one lost to sight is a `?` where she was last seen (SGT-02, UI-03).
    let refs: Vec<&tachyon::craft::Craft> = g.ships.iter().filter(|s| g.in_sight(s.id)).map(|s| &s.craft).collect();
    // Centred on her, or between her and her mark (or the nearest stranger) when both fit.
    let from_you = |p: (f32, f32)| (p.0 - you.craft.x).hypot(p.1 - you.craft.y);
    let other = you.orders.target.and_then(|i| g.place_of(i)).or_else(|| (1..g.ships.len()).filter_map(|i| g.place_of(i)).min_by(|a, b| from_you(*a).total_cmp(&from_you(*b))));
    let (cx, cy) = match other {
        Some(o) if (o.0 - you.craft.x).abs() < ui.mpc * area.w as f32 * 0.4 && (o.1 - you.craft.y).abs() < ui.mpc * area.h as f32 * 0.8 => ((you.craft.x + o.0) / 2.0, (you.craft.y + o.1) / 2.0),
        _ => (you.craft.x, you.craft.y),
    };
    craft::draw_chart(f, area, &g.sea, &refs, cx, cy, ui.mpc, 0.0, true);
    squalls_on_chart(f, g, area, cx, cy, ui.mpc);
    if !g.fog.murks.is_empty() {
        fog_on_chart(f, g, area, cx, cy, ui.mpc);
    }
    let cols = area.w / 2;
    let (right, down) = screen_axes(0.0);
    let to_screen = |x: f32, y: f32| {
        let (rx, ry) = (x - cx, y - cy);
        (cols / 2 + ((rx * right.0 + ry * right.1) / ui.mpc).round() as i32, area.h / 2 + ((rx * down.0 + ry * down.1) / ui.mpc).round() as i32)
    };
    // The word "ahead" at the end of her bow line, if there is open sea there to write it on.
    {
        let b = you.craft.heading;
        let (sx, sy) = to_screen(you.craft.x + b.sin() * 9.0 * ui.mpc, you.craft.y - b.cos() * 9.0 * ui.mpc);
        let px = area.x + sx * 2;
        if sx >= 0 && sy >= 0 && sy < area.h && px + 6 < area.right() && (0..5).all(|k| open_water(f.get(px + k, area.y + sy).ch)) {
            let bg = f.get(px, area.y + sy).bg;
            f.text_clip(px, area.y + sy, 6, "ahead", Rgb(150, 190, 235), bg);
        }
    }
    // How she lies to the sea round her: the rays and the line of fire fill only open water, and
    // are never painted over a ship, a coast or a contact (UI-18).
    {
        let mut water = |x: f32, y: f32, ch: char, fg: Rgb| {
            let (sx, sy) = to_screen(x, y);
            if sx >= 0 && sy >= 0 && sx < cols && sy < area.h {
                let px = area.x + sx * 2;
                let c = f.get(px, area.y + sy);
                if open_water(c.ch) {
                    f.set(px, area.y + sy, Cell::new(ch, fg, c.bg));
                }
            }
        };
        let reach = ui.mpc * cols as f32 * 0.55;
        let shades = [Rgb(150, 190, 235), Rgb(105, 135, 170), Rgb(72, 96, 124)];
        for (rel, stride, shade) in RAYS {
            let b = you.craft.heading + rel;
            let (dx, dy) = (b.sin(), -b.cos());
            let mut k = 3u32;
            while (k as f32) * ui.mpc < reach {
                if k % stride == 0 {
                    water(you.craft.x + dx * k as f32 * ui.mpc, you.craft.y + dy * k as f32 * ui.mpc, '.', shades[shade as usize]);
                }
                k += 1;
            }
        }
        // The line of fire to her mark, in `+`, while she is in sight.
        if let Some(t) = you.orders.target.and_then(|i| g.ships.get(i)).filter(|t| g.in_sight(t.id)) {
            let (dx, dy) = (t.craft.x - you.craft.x, t.craft.y - you.craft.y);
            let d = dx.hypot(dy);
            let n = (d / ui.mpc) as u32;
            for k in 2..n {
                let s = k as f32 * ui.mpc / d;
                water(you.craft.x + dx * s, you.craft.y + dy * s, '+', Rgb(240, 214, 120));
            }
        }
    }
    let mut put = |x: f32, y: f32, ch: char, fg: Rgb| {
        let (sx, sy) = to_screen(x, y);
        if sx >= 0 && sy >= 0 && sx < cols && sy < area.h {
            let px = area.x + sx * 2;
            let bg = f.get(px, area.y + sy).bg;
            f.set(px, area.y + sy, Cell::new(ch, fg, bg));
        }
    };
    if ui.mode == Mode::Glass {
        let reach = ui.mpc * area.w as f32 / 2.0;
        glass::chart_field(g, &ui.glass, reach, |x, y, ch| put(x, y, ch, Rgb(250, 232, 170)));
    }
    // Smoke, flashes, splashes and shot, as far as they can be seen through fog and rain.
    let shows = |at: V3| glass::shows_through(g, 0, at);
    for (m, _) in g.smoke.iter().filter(|(m, _)| shows([m.x, m.y, 5.0])) {
        put(m.x, m.y, ':', Rgb(200, 200, 190));
    }
    for m in g.marks.iter().filter(|m| shows(m.at)) {
        put(m.at[0], m.at[1], m.ch, m.fg);
    }
    for s in g.shots.shots.iter().filter(|s| shows(s.pos)) {
        put(s.pos[0], s.pos[1], '.', Rgb(255, 240, 200));
    }
    // Where a ship lost to sight was last seen.
    for i in (1..g.ships.len()).filter(|&i| !g.in_sight(i)) {
        if let Some((x, y)) = g.place_of(i) {
            put(x, y, '?', if g.ships[i].faction == 0 { Rgb(240, 230, 190) } else { Rgb(240, 150, 120) });
        }
    }
    // What the gun captain said of his shot: the track (`-` where it skims, `.` where it is up) and an `x` at the splash.
    let mut said: Option<(f32, f32, String)> = None;
    if let Some((when, p)) = &ui.preview {
        if g.time - when < fall::SHOWN_FOR {
            let sea = g.sea.tide();
            for w in p.track.windows(2) {
                let n = ((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) / (0.5 * ui.mpc)).ceil().max(1.0) as u32;
                for k in 0..n {
                    let t = k as f32 / n as f32;
                    let (x, y, z) = (w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t, w[0][2] + (w[1][2] - w[0][2]) * t);
                    put(x, y, if z - sea < 3.0 { '-' } else { '.' }, Rgb(255, 232, 150));
                }
            }
            put(p.splash[0], p.splash[1], 'x', Rgb(255, 120, 90));
            said = Some((p.splash[0], p.splash[1], format!("x {:.0} m +-{:.0}: {}", p.range, p.spread, p.verdict.words())));
        }
    }
    if let Some((x, y, text)) = said {
        let (sx, sy) = to_screen(x, y);
        // To the right of the splash, or to its left if there is no room.
        let len = text.len() as i32;
        let mut px = area.x + sx * 2 + 3;
        if px + len > area.right() {
            px = (area.x + sx * 2 - 2 - len).max(area.x);
        }
        if sy >= 0 && sy < area.h && px < area.right() {
            let bg = f.get(px, area.y + sy).bg;
            f.text_clip(px, area.y + sy, area.right() - px, &text, Rgb(255, 232, 150), bg);
        }
    }
    // Names beside the ships.
    for s in &g.ships {
        let Some((x, y)) = g.place_of(s.id) else { continue };
        let (sx, sy) = to_screen(x, y);
        let seen = g.in_sight(s.id);
        // Her bearing, range and aspect are written at her end of the line of fire.
        let mut label = if s.id != 0 && seen && you.orders.target == Some(s.id) { guns_on(g).unwrap_or_else(|| s.name.clone()) } else { s.name.clone() };
        if seen {
            if s.struck {
                label += " (struck)";
            }
            // The flags she is flying, as the number at her masthead.
            if let Some(fly) = &s.flying {
                label += &format!(" [No. {}]", fly.request.number);
            }
        } else {
            // (With a space before it, close up to the `?`, so that no dot of a ray stands between.)
            label = format!(" {label}, {} ago", since(g, s.id));
        }
        let px = area.x + sx * 2 + if seen { 3 + (s.craft.length / ui.mpc) as i32 } else { 2 };
        if sy >= 0 && sy < area.h && px < area.right() {
            let c = if s.faction == 0 { Rgb(240, 230, 190) } else { Rgb(240, 150, 120) };
            let bg = f.get(px, area.y + sy).bg;
            f.text_clip(px, area.y + sy, area.right() - px, &label, c, bg);
        }
    }
}

/// How long ago your lookouts last saw ship `i`: "40 s", "3 min".
fn since(g: &Game, i: usize) -> String {
    span(g.books.first().and_then(|b| b.get(i)).map(|r| g.time - r.seen_at).unwrap_or(0.0))
}

/// So many seconds in the words of a man with a watch: "40 s", "3 min", "1.9 h".
fn span(secs: f64) -> String {
    match secs {
        s if s < 90.0 => format!("{s:.0} s"),
        s if s < 5400.0 => format!("{:.0} min", s / 60.0),
        s => format!("{:.1} h", s / 3600.0),
    }
}

/// The status strip's rows: conning (time, heading, speed, the wind on her), the watch, the weather, the
/// orders.
pub const STRIP_ROWS: i32 = 4;

/// What is not lit of a row of bells, the bulbs of the glass, and a bell as it is struck.
const UNLIT: Rgb = Rgb(128, 134, 150);
const STRUCK: Rgb = Rgb(255, 248, 222);

/// The watch row of the status strip, in so many cells, piece by piece in its colours (LIF-02): "Forenoon watch,
/// starboard on deck   five bells  oo oo o. ..   (    ::::>.<   :::::) 12 min". Which watch it is, and which
/// of the two has the deck. The bells last struck, in pairs as they were struck, and those this watch has yet
/// to hear; while they are being struck they come up one by one. And the half-hour glass, lying on its side:
/// on the left what sand has yet to run, on the right what has, and how long it is until it is turned and the
/// next bell struck. Where there is not room for it all the glass is the smaller, or only told in minutes.
pub fn watch_row(ship: &Ship, width: i32) -> Vec<(String, Rgb)> {
    // The least room for all of it, and for all of it but the picture of the glass.
    const ALL: i32 = 82;
    const IN_WORDS: i32 = 76;
    let now = ship.craft.scene.clock.seconds();
    let watch = bells::watch_at(now).1;
    let deck = match (ship.orders.quarters, ship.starboard_on_deck()) {
        (true, _) if width < IN_WORDS => "quarters",
        (true, _) => "all at quarters",
        (_, true) => "starboard on deck",
        (_, false) => "larboard on deck",
    };
    let (deck, gap) = if width < IN_WORDS { (deck.trim_end_matches(" on deck"), ("  ", " ")) } else { (deck, ("   ", "  ")) };
    let (struck, ringing) = (bells::last_struck(ship), bells::striking(ship));
    // (The bells from this one to that, in pairs.)
    let row_of = |bells: std::ops::Range<u8>, ch: char| -> String { bells.map(|k| format!("{}{ch}", if k > 0 && k % 2 == 0 { " " } else { "" })).collect() };
    let (lit, all) = (ringing.unwrap_or(struck), struck.max(watch.bells.len() as u8));
    let brass = if ringing.is_some() { STRUCK } else { BRASS };
    let mut row = vec![
        (format!("{}, {deck}", capitalise(watch.name)), Rgb(206, 210, 220)),
        (format!("{}{}{}", gap.0, bells::words(struck), gap.1), brass),
        (row_of(0..lit, 'o'), brass),
        (row_of(lit..all, '.'), UNLIT),
    ];
    let Some(left) = bells::to_run(ship) else {
        row.push((format!("{}the glass has run out", gap.0), Rgb(255, 150, 100)));
        return row;
    };
    let told = bells::minutes(left);
    if width < ALL {
        row.push((format!("{}{}{told}", gap.0, if width < IN_WORDS { "" } else { "glass " }), SAND));
        return row;
    }
    // Ten cells to a bulb, three minutes to a cell, where there is room.
    let used: i32 = row.iter().map(|p| p.0.chars().count() as i32).sum();
    let bulb = ((width - used - 9 - told.chars().count() as i32) / 2).min(10) as usize;
    let up = ((left / bells::GLASS * bulb as f64).ceil() as usize).min(bulb);
    let sand = |cells: usize| (format!("{:>bulb$}", ":".repeat(cells)), SAND);
    let falling = if now as i64 % 2 == 0 { "." } else { ":" };
    row.extend([("   (".into(), UNLIT), sand(up), (">".into(), UNLIT), (falling.into(), SAND), ("<".into(), UNLIT), sand(bulb - up), (")".into(), UNLIT), (format!(" {told}"), SAND)]);
    row
}

/// The same as plain text, for a run without a screen.
pub fn watch_line(ship: &Ship) -> String {
    watch_row(ship, 200).into_iter().map(|p| p.0).collect()
}

/// The weather row of the status strip: the wind as the officer of the watch has it, what it is
/// doing, and the puff or lull on her now: "wind S by W, force 5, veering; a puff" (ENV-01, ENV-08).
/// Before it, a squall your lookouts have called, and when it will strike: "a squall SSW, about 1.5
/// miles, here in 4 min; wind S by W, force 5" (ENV-04); and in its place, while the squall is on her,
/// that one's wind and rain: "a squall on us, SW by S, force 8; rain, we see about 6 cables". After it
/// the fog, when there is any about: "wind N by W, force 3; in the fog, we see about 90 m" (ENV-22).
pub fn weather_line(g: &Game) -> String {
    let c = &g.you().craft;
    let squalls = &g.weather.squalls;
    let here = g.weather.at(c.x, c.y);
    let (squall, wind) = if squalls.gust(c.x, c.y) > 0.1 {
        (None, format!("a squall on us, {}, force {}", points(weather::from_of(here)), weather::force(here.0.hypot(here.1))))
    } else {
        (squalls.words((c.x, c.y), (c.vx, c.vy)), g.weather.words(here))
    };
    let row: Vec<String> = [squall, Some(wind), rain_words(g), g.fog.words(c.x, c.y)].into_iter().flatten().collect();
    row.join("; ")
}

/// "rain, we see about 6 cables", when it is raining on her.
fn rain_words(g: &Game) -> Option<String> {
    let (you, squalls) = (g.you(), &g.weather.squalls);
    (squalls.rains(you.craft.x, you.craft.y) > 0.15).then(|| {
        let sees = fog::all_round(&squalls.rain, g.fog.visibility(), glass::above_sea(glass::deck_eye(you), g.sea.tide()));
        format!("rain, we see {}", squall::how_far(sees))
    })
}

/// The conning row of the status strip: the time, her heading in points, her speed, and the wind
/// at her (puffs, squalls and all) in Beaufort's words and relative to her: "10:19  SE by E 121  1.4 kn
/// fresh breeze on the starboard beam"; and "OVER-PRESSED" while she has more sail set than she
/// can carry in it (SAIL-12).
pub fn conning_line(g: &Game) -> String {
    let you = g.you();
    let here = g.weather.at(you.craft.x, you.craft.y);
    format!(
        "{}  {} {:03.0}  {:.1} kn  {} {}{}{}",
        weather::clock(g.time),
        points(you.craft.heading),
        you.craft.heading.rem_euclid(TAU).to_degrees(),
        you.craft.speed() * 1.944,
        beaufort(here.0.hypot(here.1)),
        wind_on(you.craft.heading, here),
        if you.press > rigging::PRESSED { "  OVER-PRESSED" } else { "" },
        you.about.as_ref().map_or(String::new(), |a| format!("  {}", a.words()))
    )
}

/// What the people are at, and that they are on short allowance: "stood down", "AT QUARTERS", "at dinner,
/// short allowance", "splicing the mainbrace" (LIF-05, LIF-08).
pub fn people_line(ship: &Ship) -> String {
    let at = if ship.orders.quarters { Some("AT QUARTERS".into()) } else { mess::words(ship) };
    let splicing = ship.mess.splicing.as_ref().map(|_| "splicing the mainbrace".into());
    let mut line: Vec<String> = [at, splicing].into_iter().flatten().collect();
    if line.is_empty() {
        line.push("stood down".into());
    }
    line.extend(ship.orders.short_allowance.then(|| "short allowance".into()));
    line.join(", ")
}

fn draw_strip(f: &mut Frame, g: &Game, r: Rect, t: &Theme) {
    let you = g.you();
    f.fill(r, Cell::new(' ', t.text, Rgb(20, 24, 32)));
    let bg = Rgb(20, 24, 32);
    f.text_clip(r.x, r.y, r.w, &format!(" {}", conning_line(g)), t.title, bg);
    let mut x = r.x + 1;
    for (s, c) in watch_row(you, r.w - 1) {
        x += f.text_clip(x, r.y + 1, r.right() - x, &s, c, bg);
    }
    f.text_clip(r.x, r.y + 2, r.w, &format!(" {}", weather_line(g)), if you.coming.is_some() { t.warn } else { weather::SKY }, bg);
    let course = you.orders.course.map(|c| format!("course {} {:03.0}", points(c), c.rem_euclid(TAU).to_degrees())).unwrap_or("helm lashed".into());
    let q = people_line(you);
    let fire = match you.orders.fire {
        Fire::Hold => "hold fire",
        Fire::AtWill => "fire as they bear",
        Fire::Broadside(_) => "broadside!",
    };
    let on = guns_on(g).map(|s| format!("  guns on {s}")).unwrap_or_default();
    let line3 = format!(" {course}{on}  {} ({:.0}%)  {q}, {fire}  heel {:+.0}", sail_words(you.orders.sail), you.set * 100.0, you.craft.roll.to_degrees());
    f.text_clip(r.x, r.y + 3, r.w, &line3, if you.orders.quarters { t.warn } else { t.text }, bg);
}

fn draw_log(f: &mut Frame, g: &Game, ui: &Ui, r: Rect) {
    let t = ui.theme;
    if ui.mode == Mode::Look {
        let lines = ui.cursor_words(g);
        let top = (lines.len() as i32).min(r.h / 2);
        for (k, (s, c)) in lines.iter().take(top as usize).enumerate() {
            f.text_clip(r.x, r.y + k as i32, r.w, s, *c, t.bg);
        }
        g.log.draw(f, Rect::new(r.x, r.y + top + 1, r.w, r.h - top - 1), t.bg);
    } else if ui.mode == Mode::Glass {
        let mut lines = vec![(format!("What {} shows:", if ui.glass.glass { "the glass" } else { "the eye" }), t.title)];
        lines.extend(glass::report(g, &ui.glass).into_iter().map(|l| (l, Rgb(236, 222, 180))));
        let mut y = r.y;
        for (s, c) in &lines {
            for part in ui::wrap(s, r.w as usize) {
                if y < r.y + r.h / 2 {
                    f.text_clip(r.x, y, r.w, &part, *c, t.bg);
                    y += 1;
                }
            }
        }
        g.log.draw(f, Rect::new(r.x, y + 1, r.w, r.bottom() - y - 1), t.bg);
    } else {
        g.log.draw(f, r, t.bg);
    }
}

/// What is at a cell of her grid: the place, and anyone in it.
pub fn look_at(g: &Game, p: Pos) -> Vec<(String, Rgb)> {
    let you = g.you();
    let scene = &you.craft.scene;
    let mut out: Vec<(String, Rgb)> = Vec::new();
    // (What is stowed there is told with what is in it, below; and the glass and the bell with what they tell.)
    let told_below = |l: &str| stores::is_store(l) || bells::THINGS.contains(&l);
    for line in tachyon::view::inspect::describe(scene, p).into_iter().filter(|l| !told_below(l.trim_start_matches("  on it: "))) {
        out.push((line, Rgb(206, 206, 212)));
    }
    out.extend(you.stores.look(&scene.things, p).into_iter().map(|l| (l, Rgb(226, 200, 150))));
    out.extend(bells::look(you, p));
    for (id, _) in scene.things.at(p) {
        if scene.life.get(id).is_some() {
            if let Some(person) = you.people.iter().find(|q| q.thing == Some(id)) {
                out.push((format!("{} - {}", person.name(), person.role.name()), Rgb(236, 222, 180)));
                out.push((format!("  {}", person.story()), Rgb(150, 150, 160)));
                // What he feels, and at what: "afraid (gunfire), at ease (a full belly)".
                let told = feelings(you, person);
                if let Some(first) = told.first() {
                    let line: Vec<String> = told.iter().map(|e| format!("{} ({})", e.word, reason(g, person, e))).collect();
                    out.push((format!("  {}", line.join(", ")), first.nature.colour));
                }
            }
            out.extend(scene.life.describe(&scene.things, id));
        }
    }
    if let Some(r) = you.layout.room_at(p) {
        out.push((format!("in the {}", r.name), Rgb(170, 170, 180)));
    }
    if let Some(gi) = you.layout.guns.iter().position(|s| s.pos == p) {
        let gs = &you.guns[gi];
        out.push((format!("gun {} ({}): {}", gi + 1, you.layout.guns[gi].deck, gs.status()), Rgb(236, 222, 180)));
    }
    out
}

fn health(ship: &Ship, id: Option<ThingId>) -> (String, Rgb) {
    let Some(c) = id.and_then(|i| ship.craft.scene.life.get(i)) else { return ("below".into(), Rgb(126, 132, 146)) };
    if !c.alive {
        ("dead".into(), Rgb(200, 60, 50))
    } else if c.out {
        ("senseless".into(), Rgb(230, 110, 90))
    } else if c.body.bleeding() > 0.05 {
        ("bleeding".into(), Rgb(230, 110, 90))
    } else if c.caps.moving < 0.6 || c.caps.grasp < 0.6 {
        ("wounded".into(), Rgb(232, 196, 96))
    } else {
        ("fit".into(), Rgb(140, 200, 120))
    }
}

/// What a man on his feet feels, the strongest first (PSY-03): of the dead and the senseless there is
/// nothing to tell.
fn feelings(ship: &Ship, p: &Person) -> Vec<mood::Told> {
    if ship.able(p) { p.mood.told(&p.character()) } else { Vec::new() }
}

/// The man of this number on the books of the ship `p` belongs to.
pub fn shipmate<'a>(g: &'a Game, p: &Person, number: usize) -> Option<&'a Person> {
    g.ships.get(p.books.0).and_then(|s| s.people.get(number))
}

/// Is he dead, aboard his own ship or the one he crossed to?
fn fallen(g: &Game, p: &Person) -> bool {
    let ship = &g.ships[p.crossed.unwrap_or(p.books.0)];
    let him = ship.people.iter().find(|q| q.books == p.books).and_then(|q| q.thing);
    him.and_then(|id| ship.craft.scene.life.get(id)).is_some_and(|c| !c.alive)
}

/// What a man puts a feeling down to: "gunfire", "his friend Moro Kal killed", "Aro Ven, whom he hates, hurt".
pub fn reason(g: &Game, p: &Person, e: &mood::Told) -> String {
    let Some((n, him)) = e.who.and_then(|n| Some((n, shipmate(g, p, n)?))) else { return e.why.into() };
    let him = him.name();
    let tie = if p.ties.friend == Some(n) { "friend" } else { "messmate" };
    match e.event {
        Some(mood::Event::MateKilled) => format!("his {tie} {him} killed"),
        Some(mood::Event::MateHurt) => format!("his {tie} {him} hurt"),
        Some(mood::Event::HatedKilled) => format!("{him}, whom he hated, killed"),
        Some(mood::Event::HatedHurt) => format!("{him}, whom he hates, hurt"),
        _ => e.why.into(),
    }
}

/// How a man is, for the roster: what ails him, or if he is fit what he feels, once it is plain to see.
fn condition(ship: &Ship, p: &Person) -> (String, Rgb) {
    let (state, c) = health(ship, p.thing);
    let plain = feelings(ship, p).into_iter().next().filter(|e| state == "fit" && e.much >= mood::PLAIN);
    plain.map_or((state, c), |e| (e.word.into(), e.nature.colour))
}

fn draw_crew(f: &mut Frame, g: &Game, ui: &mut Ui, r: Rect) {
    let t = ui.theme;
    let you = g.you();
    let (fit, hurt, dead) = you.muster();
    f.text_clip(r.x, r.y, r.w, &format!("{} souls: {fit} fit, {hurt} hurt, {dead} dead. Skills 0-9: {}", you.people.len(), "se to he gn gl mu me ri ca sa lo na le md co"), t.dim, t.bg);
    let header: [(&str, i32); 4] = [("name", 23), ("role", 18), ("state", 10), ("skills", 31)];
    let rows: Vec<Vec<(String, Rgb)>> = you
        .people
        .iter()
        .map(|p| {
            let digits: String = p.skills.iter().map(|s| char::from_digit((s * 9.99) as u32, 10).unwrap_or('9')).collect::<Vec<_>>().chunks(1).map(|c| format!("{} ", c[0])).collect();
            let (state, sc) = if p.crossed.is_some() { ("across".to_string(), Rgb(150, 170, 220)) } else if p.home.is_some() { let (s, c) = health(you, p.thing); (format!("{s}, foreign"), c) } else { condition(you, p) };
            vec![(p.name(), t.text), (p.role.name().to_string(), p.role.colour()), (state, sc), (digits, t.dim)]
        })
        .collect();
    let sheet_h = (r.h / 2).clamp(4, 16);
    ui.crew.draw(f, Rect::new(r.x, r.y + 1, r.w, r.h - 1 - sheet_h), &header, &rows, &t);
    // The selected man's sheet.
    let sel = ui.crew.list.selected.min(you.people.len().saturating_sub(1));
    if let Some(p) = you.people.get(sel) {
        let mut y = r.bottom() - sheet_h;
        // Who he is and what he feels: each feeling, how strong it is, what he puts it down to and how long
        // it has to run if nothing stirs it again (PSY-03).
        let told = feelings(you, p);
        let spirits = match p.mood.spirits() {
            _ if told.is_empty() => "",
            s if s < -mood::LIFTED => ", in low spirits",
            s if s > mood::LIFTED => ", in good spirits",
            _ => "",
        };
        for l in ui::wrap(&format!("{} \"{}\", {}{spirits}", p.name(), p.meaning, p.role.name()), r.w.max(8) as usize) {
            f.text_clip(r.x, y, r.w, &l, t.title, t.bg);
            y += 1;
        }
        for e in told.iter().take((sheet_h / 3) as usize) {
            f.text_clip(r.x + 1, y, 10, e.word, e.nature.colour, t.bg);
            ui::bar(f, r.x + 11, y, 10, e.much, e.nature.colour, t.bg);
            // (Short commons are not got over until they are at an end: LIF-06.)
            let goes_on = e.event == Some(mood::Event::ShortCommons) && mess::minds(p, g.time) > 0.0;
            let lasts = if goes_on { "until it is made good".into() } else { format!("gone in {}", span(e.lasts as f64)) };
            f.text_clip(r.x + 22, y, r.w - 22, &format!("{:>3.0}%  {}, {lasts}", e.much * 100.0, reason(g, p, e)), t.text, t.bg);
            y += 1;
        }
        if told.is_empty() && you.able(p) {
            f.text_clip(r.x + 1, y, r.w - 1, "nothing much on his mind", t.dim, t.bg);
            y += 1;
        }
        let mut lines: Vec<(String, Rgb)> = vec![(format!("{}. Brave {:.0}%, steady {:.0}%.", p.story(), p.bravery * 100.0, p.discipline * 100.0), t.dim)];
        let best: Vec<String> = {
            let mut s: Vec<(usize, f32)> = p.skills.iter().copied().enumerate().collect();
            s.sort_by(|a, b| b.1.total_cmp(&a.1));
            s.iter().take(3).map(|(i, v)| format!("{} {:.0}%", SKILLS[*i], v * 100.0)).collect()
        };
        lines.push((format!("Best at: {}", best.join(", ")), t.text));
        // Where he belongs: his watch, gun, mess, friend and grudge (CRW-05, LIF-01, PSY-09).
        let watch = watch_of(you, p);
        let gun = p.gun.map(|(g, n)| if n == 0 { format!(", captain of gun {}", g + 1) } else { format!(", no. {} at gun {}", n + 1, g + 1) }).unwrap_or_default();
        let mess = match p.ties.mess { 0 => "dines alone".to_string(), 1 => "the officers' mess".to_string(), m => format!("mess {}", m - 1) };
        let who = |n: Option<usize>| n.and_then(|n| shipmate(g, p, n)).map(|q| format!("{} ({}{})", q.name(), q.role.name(), if fallen(g, q) { ", dead" } else { "" }));
        let mut ties = format!("{watch}{gun}; {mess}");
        if let Some(f) = who(p.ties.friend) {
            ties += &format!("; friend {f}");
        }
        if let Some(h) = who(p.ties.grudge) {
            ties += &format!("; hates {h}");
        }
        lines.push((ties, t.text));
        // Why he serves, and the rest of his character (CRW-11..13).
        let cause = match p.allegiance.cause { crate::crew::Cause::Service => "serves by calling", crate::crew::Cause::Pay => "serves for pay", crate::crew::Cause::Pressed => "pressed", crate::crew::Cause::Stranger => "a stranger serving" };
        let tr = &p.traits;
        lines.push((format!("{cause}; holds to captain {:.0}%, ship {:.0}%. Sociable {:.0}%, temper {:.0}%, honest {:.0}%, cheerful {:.0}%, resilient {:.0}%", p.allegiance.captain * 100.0, p.allegiance.ship * 100.0, tr.sociability * 100.0, tr.temper * 100.0, tr.honesty * 100.0, tr.optimism * 100.0, tr.resilience * 100.0), t.dim));
        let pulse = you.pulse(p).map(|b| format!("Pulse {b}")).unwrap_or_else(|| "No pulse".into());
        let mut now = format!("{pulse}; craves drink {:.0}%, tobacco {:.0}%", p.cravings.drink * 100.0, p.cravings.tobacco * 100.0);
        if p.lost.any() {
            now += &format!("; has lost {} hand(s), {} foot/feet, {} eye(s)", p.lost.hands, p.lost.feet, p.lost.eyes);
        }
        lines.push((now, t.dim));
        lines.extend(needs_line(you, p).map(|(s, bad)| (s, if bad { t.warn } else { t.dim })));
        if let Some(id) = p.thing {
            let mut d = you.craft.scene.life.describe(&you.craft.scene.things, id);
            d.retain(|(s, _)| !s.is_empty());
            lines.extend(d.into_iter().skip(1));
        }
        let lines: Vec<(String, Rgb)> = lines.into_iter().flat_map(|(s, c)| ui::wrap(&s, r.w.max(8) as usize).into_iter().map(move |l| (l, c))).collect();
        for (k, (s, c)) in lines.iter().take((r.bottom() - y) as usize).enumerate() {
            f.text_clip(r.x, y + k as i32, r.w, s, *c, t.bg);
        }
    }
}

/// The watch a man is in, and where that has him now: "starboard watch, below until 16:00". Only that he has
/// the deck, or the wheel, day and night, if he is one of those; and the watch and no more at quarters, while a
/// meal is on, or if he is not about his duties in this ship.
pub fn watch_of(ship: &Ship, p: &Person) -> String {
    let watch = if p.starboard_watch { "starboard watch" } else { "larboard watch" };
    if p.role.always_on_deck() {
        return if p.role == Role::Helmsman { "has the wheel turn about, day and night" } else { "on deck in both watches" }.into();
    }
    if ship.orders.quarters || ship.mess.at_table().is_some() || p.thing.is_none() || p.home.is_some() || p.crossed.is_some() {
        return watch.into();
    }
    let until = weather::clock(bells::relief(ship.craft.scene.clock.seconds()));
    format!("{watch}, {} until {until}", if p.starboard_watch == ship.starboard_on_deck() { "on deck" } else { "below" })
}

/// How hungry, thirsty and tired a man is, how much he wants a drink, and when he last ate and had his
/// grog; and whether he is in want of food or water (LIF-09, LIF-07): "Hunger 12%, thirst 20%, tired 31%,
/// wants a drink 9%; had his dinner and his grog at 12:08". None for one who is not embarked.
pub fn needs_line(ship: &Ship, p: &Person) -> Option<(String, bool)> {
    let n = &p.thing.and_then(|id| ship.craft.scene.life.get(id)).filter(|c| c.alive)?.needs;
    let tot = p.tot.filter(|t| t.rum > 0.0);
    let ate = p.ate.map(|a| {
        let part = if a.share < mess::ENOUGH { format!("{:.0}% of ", a.share * 100.0) } else { String::new() };
        let grog = if tot.is_some_and(|t| t.at == a.at) { " and his grog" } else { "" };
        format!("; had {part}his {}{grog} at {}", a.meal.name(), weather::clock(a.at))
    });
    let extra = tot.filter(|t| p.ate.map_or(true, |a| t.at > a.at)).map(|t| format!("; had a tot of grog at {}", weather::clock(t.at)));
    let wants = mess::wants_drink(p, ship.craft.scene.clock.seconds());
    let line = format!("Hunger {:.0}%, thirst {:.0}%, tired {:.0}%, wants a drink {:.0}%{}{}", n.hunger * 100.0, n.thirst * 100.0, n.fatigue * 100.0, wants * 100.0, ate.unwrap_or_default(), extra.unwrap_or_default());
    Some((line, n.hunger > 0.6 || n.thirst > 0.6))
}

/// How she goes about, or whether she would (SAIL-08, SAIL-09): "In stays, mainsail haul: 41 s from the word; 30 hands
/// at the braces of 32; the after yards 60% round, the head yards 0%".
pub fn stays_line(g: &Game, t: &Theme) -> (String, Rgb) {
    let you = g.you();
    let Some(a) = &you.about else {
        let wind = g.weather.at(you.craft.x, you.craft.y);
        let done = you.gone_about;
        let so_far = if done == about::Tally::default() { String::new() } else { format!(" (tacked {}, wore {}, missed stays {})", done.tacked, done.wore, done.missed) };
        return (format!("Going about: v tacks, V wears; {}{so_far}", about::opinion(you, &g.sea, wind)), t.dim);
    };
    let ((told, there), (head, after)) = (a.muster(you), a.round());
    let hands = if told > 0 { format!("; {there} of {told} hands at the braces") } else { String::new() };
    let yards = if you.class.rig() == crate::data::Rig::Cutter { String::new() } else { format!("; after yards {:.0}% round, head yards {:.0}%", after * 100.0, head * 100.0) };
    let bad = matches!(a.step, about::Step::Irons | about::Step::Missed);
    (format!("Going about: {}, {:.0} s from the word{hands}{yards}", a.words(), a.secs), if bad { t.bad } else { t.warn })
}

fn draw_orders(f: &mut Frame, g: &Game, r: Rect, t: &Theme) {
    let you = g.you();
    let mut lines: Vec<(String, Rgb)> = Vec::new();
    let course = you.orders.course.map(|c| format!("{} ({:03.0})", points(c), c.rem_euclid(TAU).to_degrees())).unwrap_or("none - the helm is lashed".into());
    lines.push((format!("Course: {course}; steering {}", points(you.craft.heading)), t.text));
    let pressed = if you.press > rigging::PRESSED { format!("; OVER-PRESSED: she will bear {} in this wind", sail_words(rigging::carries(you.felt))) } else { String::new() };
    lines.push((format!("Sail: {} ordered, {:.0}% set{pressed}", sail_words(you.orders.sail), you.set * 100.0), if pressed.is_empty() { t.text } else { t.bad }));
    let amiss = you.rigging.amiss();
    if !amiss.is_empty() {
        lines.push((format!("Aloft: {}", amiss.join(", ")), t.bad));
    }
    if you.orders.heave_to {
        lines.push(("Hove to: the foretopsail aback, her head held off the wind.".into(), t.warn));
    }
    lines.push(stays_line(g, t));
    let people = if you.orders.quarters { "the people are at their stations".to_string() } else { mess::words(you).map_or_else(|| the_watch(you), |m| format!("stood down; one watch is {m}, the other has the deck")) };
    lines.push((format!("Quarters: {people}"), t.text));
    if you.orders.short_allowance {
        lines.push((format!("Allowance: two thirds of everything; food and water for {} days", mess::lasts(you)), t.warn));
    }
    lines.extend(mess::mainbrace(you).map(|l| (l, t.text)));
    match (&you.flying, &you.hoisting) {
        (Some(f), _) => lines.push((format!("Signal flying: {}, to {}", signals::words(f.request.number), addressee_words(g, f.request.to)), t.warn)),
        (None, Some(h)) => lines.push((format!("Signal being hoisted: {}, {:.0} s to go", signals::words(h.request.number), h.left.max(0.0)), t.warn)),
        _ => {}
    }
    let fire = match you.orders.fire {
        Fire::Hold => "hold your fire",
        Fire::AtWill => "fire as they bear, on the roll",
        Fire::Broadside(_) => "a broadside, now",
    };
    lines.push((format!("Fire: {fire}"), t.text));
    match you.orders.target.and_then(|i| g.ships.get(i)) {
        Some(s) if !g.in_sight(s.id) => {
            let last = g.place_of(s.id).map(|p| {
                let at = (you.craft.x, you.craft.y);
                format!(", last seen {} ago {} {:.0} m", since(g, s.id), points(bearing_between(at, p)), (p.0 - at.0).hypot(p.1 - at.1))
            });
            lines.push((format!("Mark: the {}, lost to sight{}", s.name, last.unwrap_or_default()), t.bad));
        }
        Some(s) => {
            let (dx, dy) = (s.craft.x - you.craft.x, s.craft.y - you.craft.y);
            let b = dx.atan2(-dy);
            let rel = wrap(b - you.craft.heading).to_degrees();
            let side = if rel > 0.0 { "starboard" } else { "larboard" };
            let hidden = glass::weather_hides(g, 0, s.id).map(|w| format!("; the {w} hides her from the guns")).unwrap_or_default();
            lines.push((format!("Mark: the {}, {} {:.0} m, {:.0} deg on the {side}{hidden}", s.name, points(b), dx.hypot(dy), rel.abs()), t.warn));
        }
        None => lines.push(("Mark: none named (n names one)".into(), t.dim)),
    }
    let (lr, lt) = you.battery_state(-1);
    let (sr, st) = you.battery_state(1);
    let (powder, shot) = you.ammunition();
    lines.push((format!("Larboard battery {lr}/{lt} ready; starboard {sr}/{st}. Powder {powder} rounds, shot {shot}."), t.text));
    lines.push((String::new(), t.text));
    for (i, (slot, gs)) in you.layout.guns.iter().zip(&you.guns).enumerate() {
        let side = if slot.side > 0 { "stbd" } else { "lbd " };
        let c = if gs.ready() { t.good } else if gs.disabled { t.bad } else { t.dim };
        let laid = if gs.ready() { format!(" train {:+.0} elev {:+.1}", gs.train.to_degrees(), gs.elevation.to_degrees()) } else { String::new() };
        lines.push((format!("{:>3} {side} {:<16} {}{laid}", i + 1, slot.deck, gs.status()), c));
    }
    for (k, (s, c)) in lines.iter().take(r.h as usize).enumerate() {
        f.text_clip(r.x, r.y + k as i32, r.w, s, *c, t.bg);
    }
    let _ = drill::READY;
}

/// Who has the deck, and until when: "stood down; starboard on deck until eight bells (12:00), larboard below"
/// (LIF-01, LIF-02).
fn the_watch(ship: &Ship) -> String {
    let now = ship.craft.scene.clock.seconds();
    let (up, below) = if ship.starboard_on_deck() { ("starboard", "larboard") } else { ("larboard", "starboard") };
    let (until, watch) = (bells::relief(now), bells::watch_at(now).1);
    let ends = watch.bells.last().map_or(String::new(), |&n| bells::words(n));
    format!("stood down; {up} on deck until {ends} ({}), {below} below", weather::clock(until))
}

/// The colours of the flags for the digits 0-9.
const FLAG_COLOURS: [Rgb; 10] = [
    Rgb(226, 226, 226),
    Rgb(200, 54, 50),
    Rgb(56, 96, 206),
    Rgb(232, 202, 62),
    Rgb(62, 162, 84),
    Rgb(120, 120, 140),
    Rgb(232, 132, 52),
    Rgb(152, 84, 172),
    Rgb(72, 192, 202),
    Rgb(232, 134, 172),
];

/// A hoist as coloured blocks, one flag to a digit of its number (`docs/legacy/20` s4).
/// Returns the cells used.
fn draw_hoist(f: &mut Frame, x: i32, y: i32, number: u8) -> i32 {
    let mut cx = x;
    for d in number.to_string().bytes() {
        let c = FLAG_COLOURS[(d - b'0') as usize % 10];
        f.set(cx, y, Cell::new(' ', c, c));
        f.set(cx + 1, y, Cell::new(' ', c, c));
        cx += 3;
    }
    cx - x
}

/// One row of a panel, if there is room for it.
fn row(f: &mut Frame, r: Rect, y: &mut i32, s: &str, fg: Rgb, bg: Rgb) {
    if *y < r.bottom() {
        f.text_clip(r.x, *y, r.w, s, fg, bg);
    }
    *y += 1;
}

/// The SIGNALS panel (UI-06): the book, whom a signal is for, what a hand is
/// hoisting and what flies (as flags), who has made it out and answered, and
/// your squadron with each captain's skill, wit, dash, caution and obedience,
/// what he is doing, and how long your last order holds him.
fn draw_signals(f: &mut Frame, g: &Game, ui: &Ui, r: Rect) {
    let t = ui.theme;
    let you = g.you();
    let mut y = r.y;
    row(f, r, &mut y, "The signal book: up/down choose, left/right to whom, Enter makes it.", t.dim, t.bg);
    row(f, r, &mut y, &format!("Made to: {}", addressee_words(g, ui.addressee(g))), t.title, t.bg);
    for (k, s) in signals::BOOK.iter().enumerate() {
        if y < r.bottom() {
            let text = format!("{} {:>2}  {}", if k == ui.sig { '>' } else { ' ' }, s.number, s.text);
            if k == ui.sig {
                f.fill(Rect::new(r.x, y, r.w, 1), Cell::new(' ', t.pick_fg, t.pick_bg));
                f.text_clip(r.x, y, r.w, &text, t.pick_fg, t.pick_bg);
            } else {
                f.text_clip(r.x, y, r.w, &text, t.text, t.bg);
            }
        }
        y += 1;
    }
    y += 1;
    if let Some(h) = &you.hoisting {
        let who = you.people.get(h.hand).map(|p| p.name()).unwrap_or_default();
        row(f, r, &mut y, &format!("Hoisting: {} to {}; {who} at it, {:.0} s to go.", signals::words(h.request.number), addressee_words(g, h.request.to), h.left.max(0.0)), t.warn, t.bg);
    } else if let Some(a) = &you.asked {
        row(f, r, &mut y, &format!("Asked for: {}; nobody is fit to bend it on.", signals::words(a.number)), t.bad, t.bg);
    }
    match &you.flying {
        Some(fl) => {
            if y < r.bottom() {
                f.text_clip(r.x, y, r.w, "Flying:", t.title, t.bg);
                let used = draw_hoist(f, r.x + 8, y, fl.request.number);
                let text = format!("{} to {}", signals::words(fl.request.number), addressee_words(g, fl.request.to));
                f.text_clip(r.x + 9 + used, y, (r.w - 9 - used).max(0), &text, t.text, t.bg);
            }
            y += 1;
            let names = |v: &[usize]| if v.is_empty() { "nobody yet".to_string() } else { v.iter().map(|&i| format!("the {}", g.ships[i].name)).collect::<Vec<_>>().join(", ") };
            row(f, r, &mut y, &format!("  up {:.0} s", fl.age), t.dim, t.bg);
            let mut said = vec![format!("made out by {}.", names(&fl.read_by)), format!("answered by {}.", names(&fl.answered))];
            // Those it is made to who cannot make the flags out as things are, and why, if it is the fog (SIG-06).
            let blind: Vec<usize> = consorts(g).into_iter().filter(|&i| fl.request.to.includes(i) && !fl.answered.contains(&i) && glass::look_flag(g, i, 0, signals::READ_POWER).clarity < signals::LEGIBLE).collect();
            if !blind.is_empty() {
                let why = glass::why_unread(g, &blind, 0);
                said.push(format!("cannot be made out{why} by {}.", names(&blind)));
            }
            for what in said {
                for part in ui::wrap(&what, (r.w - 4).max(8) as usize) {
                    row(f, r, &mut y, &format!("  {part}"), t.dim, t.bg);
                }
            }
        }
        None => row(f, r, &mut y, "Flying: nothing.", t.dim, t.bg),
    }
    for &(from, number) in you.made_out.iter().rev().take(3) {
        row(f, r, &mut y, &format!("  made out: the {} made {}", g.ships[from].name, signals::words(number)), t.text, t.bg);
    }
    y += 1;
    row(f, r, &mut y, "Your squadron:", t.title, t.bg);
    let ships = consorts(g);
    if ships.is_empty() {
        row(f, r, &mut y, "  nobody is in company with you.", t.dim, t.bg);
    }
    for i in ships {
        let s = &g.ships[i];
        let mut text = format!("the {} ({}), Captain {}", s.name, s.class.name, s.captain().name());
        if !g.in_sight(i) {
            text += &format!(", out of sight {}", since(g, i));
        }
        if let Some(Some(c)) = g.captains.get(i) {
            // Out of sight, his character is known to you but not what he is about.
            let d = c.describe();
            text += &format!(": {}", if g.in_sight(i) { d.as_str() } else { d.split_once("; ").map(|x| x.1).unwrap_or(&d) });
            if let Some(h) = c.held {
                text += &format!("; holds to {} for {:.0} s{}", signals::words(h.number), h.left.max(0.0), if h.understood { "" } else { " (not yet understood)" });
            }
        }
        if let Some(fl) = &s.flying {
            text += &format!("; flying {}", signals::words(fl.request.number));
        }
        for part in ui::wrap(&text, (r.w - 2).max(8) as usize) {
            row(f, r, &mut y, &format!("  {part}"), if s.struck { t.bad } else { t.text }, t.bg);
        }
    }
}

/// "veering and freshening" -> "Veering and freshening".
fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The wind in full, for the SHIP panel: the general wind, what it is doing, and what she feels
/// (ENV-01, ENV-08): "Wind S by W, a fresh breeze (force 5, 17 kn); at her 19 kn. Veering."
pub fn wind_report(g: &Game) -> String {
    let w = &g.weather;
    let here = w.at(g.you().craft.x, g.you().craft.y);
    let doing = w.trend_words();
    format!(
        "Wind {}, a {} (force {}, {:.0} kn); at her {:.0} kn. {}.",
        points(w.from),
        beaufort(w.speed),
        weather::force(w.speed),
        w.speed * 1.944,
        here.0.hypot(here.1) * 1.944,
        if doing.is_empty() { "Holding steady".to_string() } else { capitalise(&doing.join(" and ")) }
    )
}

/// Her purser's return, for the SHIP panel (SHP-11, LIF-05): the scuttlebutt; what there is of each
/// victual and for how many days at the allowance they are on, in as many columns as go into `width`; the
/// mainbrace, if it has been spliced; and the meal that is on or next. With each line, whether anything in
/// it is running low.
pub fn stores_report(ship: &Ship, width: i32) -> Vec<(String, bool)> {
    let cells: Vec<(String, bool)> = stores::VICTUALS
        .iter()
        .map(|&g| {
            let (w, days) = (g.ware(), mess::days(ship, g));
            (format!("{:<9} {:>7} {:<2} {:>3}", w.name, figure(ship.stores.left(g)), if w.unit == "pints" { "pt" } else { w.unit }, days.floor()), days < 7.0)
        })
        .collect();
    let columns = ((width + 1) / 28).max(1) as usize;
    let butt = ship.stores.scuttlebutt.as_ref().map(|b| format!(" (scuttlebutt {} l)", figure(b.left)));
    let short = if ship.orders.short_allowance { " at two-thirds allowance" } else { "" };
    let mut out = vec![(format!("  In the hold, and for how many days{short}{}:", butt.unwrap_or_default()), false)];
    for row in cells.chunks(columns) {
        out.push((format!("  {}", row.iter().map(|c| c.0.as_str()).collect::<Vec<_>>().join("    ")), row.iter().any(|c| c.1)));
    }
    let said = mess::mainbrace(ship).into_iter().chain([mess::report(ship)]);
    out.extend(said.flat_map(|s| ui::wrap(&s, (width - 2).max(8) as usize)).map(|l| (format!("  {l}"), false)));
    out
}

/// How many cells of the SHIP panel show a ship's people by what is uppermost in them.
const MINDS_WIDE: i32 = 24;

/// How a ship's people are, for the SHIP panel (PSY-06), `width` cells wide: a word for it, and how many are
/// in good spirits and in low ones; and what is on their minds ([`minds`]).
pub fn morale_report(m: &Morale, width: i32) -> (String, String) {
    let count = |n: usize| if n == 0 { "none".to_string() } else { n.to_string() };
    let are = if m.good == 1 { "is" } else { "are" };
    let how = format!("Morale: {}. Of the {} on their feet {} {are} in good spirits, {} in low.", m.word(), m.men, count(m.good), count(m.low));
    let how = if m.men == 0 || how.chars().count() as i32 > width - 2 { morale_line(m) } else { how };
    (how, minds(m, width - MINDS_WIDE - 4))
}

/// The same in few words: "Morale: low; 0 of 57 in good spirits, 42 in low".
fn morale_line(m: &Morale) -> String {
    let counts = format!("; {} of {} in good spirits, {} in low", m.good, m.men, m.low);
    format!("Morale: {}{}", m.word(), if m.men == 0 { "" } else { &counts })
}

/// What is uppermost in how many of her people, the commonest first, and what most of those put it down to,
/// for as many as goes into `width`: "fear 412 (gunfire), grief 33".
fn minds(m: &Morale, width: i32) -> String {
    let told = m.told();
    let list = |whys: usize| -> String {
        let one = |(i, (f, n, why)): (usize, &(mood::Feeling, usize, &str))| format!("{} {n}{}", f.nature().name, if i < whys { format!(" ({why})") } else { String::new() });
        told.iter().enumerate().map(one).collect::<Vec<_>>().join(", ")
    };
    if told.is_empty() {
        return "nothing much on their minds".into();
    }
    (0..=told.len()).rev().map(list).find(|l| l.chars().count() as i32 <= width).unwrap_or_else(|| list(0))
}

/// Her people as a row of `w` cells, each so many of them, by what is uppermost in them, in its own colour:
/// what weighs on them from the left, what lifts them from the right, and between the two those with
/// nothing much on their minds.
fn draw_minds(f: &mut Frame, x: i32, y: i32, w: i32, m: &Morale, bg: Rgb) {
    f.fill(Rect::new(x, y, w, 1), Cell::new('-', Rgb(60, 64, 72), bg));
    let (mut left, mut right) = (0, w);
    for (n, &(men, _)) in mood::NATURES.iter().zip(&m.minds) {
        // (A few men of six hundred still show.)
        let wide = ((men as f32 * w as f32 / m.men.max(1) as f32).round() as i32).max((men > 0) as i32).min(right - left);
        if n.good {
            right -= wide;
        }
        f.fill(Rect::new(x + if n.good { right } else { left }, y, wide, 1), Cell::new('=', n.colour, bg));
        if !n.good {
            left += wide;
        }
    }
}

/// The SHIP panel line by line, and on which of the lines each ship's people stand in a row
/// ([`draw_minds`]). When there are more ships than it has room for they are closed up (`close` 1), and
/// then the others' morale is told in a line as well (2).
fn ship_lines(g: &Game, width: i32, t: &Theme, close: u8) -> (Vec<(String, Rgb)>, Vec<(usize, Morale)>) {
    let mut lines: Vec<(String, Rgb)> = Vec::new();
    let mut rows = Vec::new();
    // The wind and the sea first, so that a long list of ships does not push them off the panel.
    lines.push((wind_report(g), weather::SKY));
    let you = g.you();
    lines.extend(g.weather.squalls.report((you.craft.x, you.craft.y), (you.craft.vx, you.craft.vy), you.ordered_sail()).map(|l| (l, t.warn)));
    lines.extend(g.fog.report(you.craft.x, you.craft.y).into_iter().map(|l| (l, weather::SKY)));
    let st = g.sea.state();
    let (rising, springs) = g.sea.tide_phase();
    lines.push((format!("Sea {:.1} m, {:.0} s; swell {:.1} m. Tide {:+.1} m and {} ({:.0}% springs).", st.hs, st.tp, st.swell_hs, g.sea.tide(), if rising { "rising" } else { "falling" }, springs * 100.0), t.text));
    for (i, s) in g.ships.iter().enumerate() {
        if i == 0 || close == 0 {
            lines.push((String::new(), t.text));
        }
        let c = &s.class;
        let who = if i == 0 { "Yours".to_string() } else { format!("{}", g.cultures[s.faction as usize].adjective) };
        lines.push((format!("{who}: the {} \"{}\", {} ({})", s.name, s.meaning, c.name, c.rate), if i == 0 { t.title } else { Rgb(240, 160, 130) }));
        let (fit, hurt, dead) = s.muster();
        let state = match s.craft.state {
            tachyon::craft::Floating::Afloat => if s.struck { "struck" } else { "afloat" },
            tachyon::craft::Floating::Aground => "AGROUND",
            tachyon::craft::Floating::Foundered => "FOUNDERING",
        };
        lines.push((format!("  {:.1} m x {:.1} m, draught {:.2} m, {} guns; {fit} fit, {hurt} hurt, {dead} dead; {state}", c.length_m, c.beam_m, s.craft.draft(), s.guns.len()), t.text));
        lines.push((format!("  {:.0} t of water in her, {} shot holes, {} guns dismounted; heel {:+.0}", s.craft.water_inside / 1000.0, s.craft.holes.len(), s.guns.iter().filter(|g| g.disabled).count(), s.craft.roll.to_degrees()), t.dim));
        let m = s.morale();
        let colour = if m.spirits <= -mood::LIFTED { t.warn } else if m.spirits >= mood::LIFTED { t.good } else { t.text };
        if close == 2 && i > 0 {
            lines.push((format!("  {}: {}", morale_line(&m), minds(&m, 0)), colour));
        } else {
            let (how, why) = morale_report(&m, width);
            lines.push((format!("  {how}"), colour));
            rows.push((lines.len(), m));
            lines.push((format!("{:w$}{why}", "", w = MINDS_WIDE as usize + 4), t.text));
        }
        let amiss = s.rigging.amiss();
        if !amiss.is_empty() {
            lines.push((format!("  aloft: {}", amiss.join(", ")), t.warn));
        }
        if i == 0 {
            lines.extend(stores_report(s, width).into_iter().map(|(l, low)| (l, if low { t.warn } else { Rgb(214, 192, 150) })));
        }
        if let Some(Some(cap)) = g.captains.get(i) {
            lines.push((format!("  Captain {}: {}", s.captain().name(), cap.describe()), if cap.enough.is_some() { t.warn } else { t.dim }));
        }
    }
    (lines, rows)
}

fn draw_ship_info(f: &mut Frame, g: &Game, r: Rect, t: &Theme) {
    let mut close = 0;
    let (lines, rows) = loop {
        let all = ship_lines(g, r.w, t, close);
        if close == 2 || all.0.len() as i32 <= r.h {
            break all;
        }
        close += 1;
    };
    for (k, (s, c)) in lines.iter().take(r.h as usize).enumerate() {
        f.text_clip(r.x, r.y + k as i32, r.w, s, *c, t.bg);
    }
    for (k, m) in rows.iter().filter(|(k, _)| (*k as i32) < r.h) {
        draw_minds(f, r.x + 2, r.y + *k as i32, MINDS_WIDE.min(r.w - 2), m, t.bg);
    }
}

pub const KEYS: [(&str, &str); 31] = [
    ("a d / A D", "alter course 5 / 30 deg"),
    ("x", "steady as she goes"),
    ("B c", "boarders away / cut free (when fouled)"),
    ("w s", "more / less sail"),
    ("v V", "ready about (tack) / wear ship"),
    ("H", "heave to / get under way"),
    ("b", "beat to quarters / stand down"),
    ("r G", "two-thirds allowance / splice the mainbrace"),
    ("n", "name your mark (next enemy)"),
    ("f", "fire as they bear / hold fire"),
    ("p", "ask the gun captain where his shot would fall"),
    ("[ ]", "larboard / starboard broadside"),
    ("1-6 Tab", "panels"),
    ("m", "walk mode: be the captain"),
    ("arrows", "walk, move the cursor, sweep and tilt the glass"),
    ("< >", "climb down / up a ladder"),
    ("l, click", "look at anything aboard"),
    ("P", "parallax: depth, her masts and sails aloft"),
    ("t T W", "the glass / by eye / the glass to windward"),
    ("Tab f", "hold the next ship / dead ahead"),
    ("PgUp PgDn", "look at another level"),
    ("+ -", "zoom the chart"),
    ("space", "pause"),
    (", .", "slower / faster time"),
    ("up down", "choose a man (crew) or a signal (signals)"),
    ("left right", "to whom the signal is made (signals panel)"),
    ("Enter", "find him aboard (crew) / make the signal (signals)"),
    ("S S", "strike your colours"),
    ("L", "your lieutenant takes the deck / you take it back"),
    ("Esc", "back / leave walk or look"),
    ("q", "back to the menu"),
];

fn draw_keys(f: &mut Frame, r: Rect, t: &Theme) {
    for (k, (key, what)) in KEYS.iter().enumerate().take(r.h as usize) {
        f.text_clip(r.x, r.y + k as i32, 12, key, t.title, t.bg);
        f.text_clip(r.x + 12, r.y + k as i32, r.w - 12, what, t.text, t.bg);
    }
}

fn draw_footer(f: &mut Frame, g: &Game, ui: &Ui, mut r: Rect) {
    let t = ui.theme;
    f.fill(r, Cell::new(' ', t.text, t.bg));
    // A tutorial's lesson has the first row, and everything else the second.
    if let Some(lesson) = &ui.lesson {
        f.text_clip(r.x + 1, r.y, r.w - 2, lesson, t.title, t.bg);
        r = Rect::new(r.x, r.y + 1, r.w, r.h - 1);
    }
    let msg = if let Some(o) = &g.over {
        format!("{o}  (q for the menu)")
    } else if ui.confirm_strike {
        "Strike your colours? Press S again to strike, anything else not to.".into()
    } else if !ui.message.is_empty() {
        ui.message.clone()
    } else {
        match ui.mode {
            Mode::Walk => "Walking the deck as the captain: arrows to walk, < > ladders, Esc to command from the quarterdeck.".into(),
            Mode::Look => "Look: arrows move the cursor, PgUp/PgDn change level, Esc to finish.".into(),
            Mode::Glass => "Glass: left/right sweep, up/down tilt, Tab holds the next ship, f dead ahead, +/- field, t/T glass or eye, Esc puts it down.".into(),
            Mode::Command => String::new(),
        }
    };
    if !msg.is_empty() {
        f.text_clip(r.x + 1, r.y, r.w - 2, &msg, t.warn, t.bg);
        if r.h > 1 {
            keybar(f, Rect::new(r.x + 1, r.y + 1, r.w - 2, 1), &[("1-6", "panels"), ("b", "quarters"), ("n", "mark"), ("f", "at will"), ("[ ]", "broadside"), ("m", "walk"), ("l", "look"), ("P", "parallax"), ("q", "menu")], &t);
        }
    } else {
        keybar(f, Rect::new(r.x + 1, r.y, r.w - 2, r.h), &[("a/d", "course"), ("w/s", "sail"), ("b", "quarters"), ("n", "mark"), ("f", "fire at will"), ("[ ]", "broadside"), ("1-6", "panels"), ("m", "walk"), ("l", "look"), ("P", "parallax"), ("PgUp/Dn", "level"), ("space", "pause"), ("q", "menu")], &t);
    }
}

/// Wrap the log's API for the game (so the log can be scrolled from keys).
pub fn scroll_log(log: &mut Log, by: i32) {
    log.scroll(by);
}

#[allow(dead_code)]
fn role_glyphs() -> Vec<(char, &'static str)> {
    [Role::Captain, Role::Lieutenant, Role::GunCaptain, Role::Topman, Role::Marine, Role::BosunsMate, Role::Surgeon, Role::Cook, Role::Boy, Role::Waister].iter().map(|r| (r.glyph(), r.name())).collect()
}

#[allow(dead_code)]
fn unused(_: &ui::Menu) {}
