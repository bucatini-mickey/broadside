//! Her masts and canvas above the deck, for the ship pane's parallax view (`P`): the masts run up
//! from their feet, the tops sit at the head of the lower masts, the yards are braced as she has
//! them, and the sails she has set belly to leeward. It is a picture painted over the deck and
//! nothing more: no shot, line of sight or step of the simulation reads it.
//!
//! Heights are squeezed, in levels of the view and not in metres (a frigate's trucks stand ten
//! levels over her deck, not thirty), so that the whole of her stays in the pane; and a sail is
//! drawn as its edges, its head, its bellied foot and its two sides, so that her deck can still be
//! read beneath it. Which sails show follows what she has set: topsails, jib and spanker at any
//! canvas; the courses from plain sail up, furled on their yards below that; and what the wind has
//! taken (a split sail, a topmast over the side) is gone here too.

use crate::data::Rig;
use crate::game::Game;
use crate::glass;
use crate::ship::Ship;
use tachyon::craft::{Floating, Medium};
use tachyon::prelude::*;
use tachyon::view::Met;

/// What sort of thing stands aloft: at the same height the later one takes the cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gear {
    Canvas,
    /// A yard, a boom or a gaff.
    Spar,
    Top,
    Mast,
}

/// A piece of her rigging: a line through points of her own grid (x, y, with cell centres at whole
/// numbers), each so many levels above her weather deck; a single point is a mark.
#[derive(Clone, Debug)]
pub struct Piece {
    pub gear: Gear,
    pub name: &'static str,
    /// "furled", "split", "sprung" or nothing.
    pub state: &'static str,
    pub points: Vec<[f32; 3]>,
    /// A mark's two characters; a line takes its own from the way it runs on the screen.
    pub mark: Option<(char, char)>,
}

/// What a cell of the ship pane shows of the rigging.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub name: &'static str,
    pub state: &'static str,
    /// The ship it is rigged on: a place in `Game.ships` (0 is yours).
    pub ship: usize,
}

impl Seen {
    /// "the fore topsail", "the main yard, the sail furled on it", "the Dexo's mizzen topsail".
    pub fn words(&self, g: &Game) -> String {
        let whose = match g.ships.get(self.ship) {
            Some(s) if self.ship > 0 => format!("the {}'s", s.name),
            _ => "the".into(),
        };
        let state = match self.state {
            "furled" => ", the sail furled on it",
            "split" => ", split",
            "sprung" => ", sprung",
            _ => "",
        };
        format!("{whose} {}{state}", self.name)
    }
}

/// What the last draw painted aloft, cell by cell of the ship pane, for the look cursor and clicks.
#[derive(Clone, Debug, Default)]
pub struct Aloft {
    cols: i32,
    rows: i32,
    cells: Vec<Option<Seen>>,
}

impl Aloft {
    /// What hangs over view cell (sx, sy), if anything does.
    pub fn at(&self, sx: i32, sy: i32) -> Option<Seen> {
        if sx < 0 || sy < 0 || sx >= self.cols || sy >= self.rows {
            return None;
        }
        self.cells[(sy * self.cols + sx) as usize]
    }

    /// Every cell with rigging on it: (sx, sy, what).
    pub fn all(&self) -> impl Iterator<Item = (i32, i32, Seen)> + '_ {
        let cols = self.cols.max(1);
        self.cells.iter().enumerate().filter_map(move |(i, c)| c.map(|c| (i as i32 % cols, i as i32 / cols, c)))
    }
}

/// The names aloft, mast by mast.
struct Names {
    mast: &'static str,
    top: &'static str,
    topmast: &'static str,
    yard: &'static str,
    /// The square sail on the lower yard; the mizzen sets none (the crossjack yard spreads the
    /// foot of her topsail).
    course: Option<&'static str>,
    topsail_yard: &'static str,
    topsail: &'static str,
}

const SQUARE: [Names; 3] = [
    Names { mast: "foremast", top: "foretop", topmast: "fore topmast", yard: "fore yard", course: Some("foresail"), topsail_yard: "fore topsail yard", topsail: "fore topsail" },
    Names { mast: "mainmast", top: "maintop", topmast: "main topmast", yard: "main yard", course: Some("mainsail"), topsail_yard: "main topsail yard", topsail: "main topsail" },
    Names { mast: "mizzen mast", top: "mizzen top", topmast: "mizzen topmast", yard: "crossjack yard", course: None, topsail_yard: "mizzen topsail yard", topsail: "mizzen topsail" },
];

/// The heights of the lower masthead and the truck of mast `k`, in levels above the deck. A frigate
/// stands 5 and 10, a cutter 3 and 6; a mast that has lost its topmast ends at its lower head.
pub fn heights(s: &Ship, k: usize) -> (f32, f32) {
    let size = (s.class.length_m / 46.9).sqrt();
    let mizzen = s.class.rig() == Rig::Ship && k == 2;
    let top = ((5.0 * size).round() - if mizzen { 1.0 } else { 0.0 }).max(3.0);
    let upper = if s.rigging.tall(k) < 1.0 { 0.0 } else { (4.5 * size).round() };
    (top, top + upper)
}

/// All of her that stands above her weather deck, as she is now, in a wind she feels blowing
/// (x to starboard, y aft) in her own grid.
pub fn pieces(s: &Ship, wind: (f32, f32)) -> Vec<Piece> {
    let l = &s.layout;
    let rig = s.class.rig();
    let mut out: Vec<Piece> = Vec::new();
    let line = |out: &mut Vec<Piece>, gear: Gear, name: &'static str, state: &'static str, points: Vec<[f32; 3]>| out.push(Piece { gear, name, state, points, mark: None });
    // A foil's canvas and angle (radians from fore-and-aft, positive the leading edge to starboard).
    let foil = |name: &str| s.craft.foils.iter().find(|f| f.medium == Medium::Air && f.name == name).map_or((0.0, 0.0), |f| (f.set, f.angle));
    let rigged = |name: &str| s.rigging.sails.iter().find(|x| x.foil == name);
    let split = |name: &str| rigged(name).is_some_and(|x| x.canvas.gone() && !x.spar.gone());
    let spar_gone = |name: &str| rigged(name).is_some_and(|x| x.spar.gone());
    let spar_sprung = |name: &str| if rigged(name).is_some_and(|x| x.spar.sprung()) { "sprung" } else { "" };
    // The ways along a yard (toward its leading arm) and aft along a boom, for an angle of sail.
    let along = |a: f32| (a.sin(), -a.cos());
    let aft = |a: f32| (-a.sin(), a.cos());
    // How far a sail bellies: more in more wind.
    let belly = 0.8 + s.press.clamp(0.0, 1.5);
    // Her courses are set from plain sail up, and clewed up when she heaves to.
    let courses = s.set >= 0.7 && !s.orders.heave_to;

    for (k, m) in l.masts.iter().enumerate() {
        let (mx, my) = (m.x as f32, m.y as f32);
        let (top, truck) = heights(s, k);
        if rig == Rig::Cutter {
            line(&mut out, Gear::Mast, "mast", "", vec![[mx, my, 1.0], [mx, my, top]]);
            if truck > top {
                line(&mut out, Gear::Mast, "topmast", spar_sprung("mainsail"), vec![[mx, my, top], [mx, my, truck]]);
            }
            continue;
        }
        let n = &SQUARE[k.min(2)];
        let name = ["fore", "main", "mizzen"][k.min(2)];
        let (set, angle) = foil(name);
        line(&mut out, Gear::Mast, n.mast, "", vec![[mx, my, 1.0], [mx, my, top]]);
        if truck > top {
            line(&mut out, Gear::Mast, n.topmast, spar_sprung(name), vec![[mx, my, top], [mx, my, truck]]);
        }
        for (dx, c, c2) in [(-1.0, '[', '='), (0.0, 'O', '='), (1.0, ']', ' ')] {
            out.push(Piece { gear: Gear::Top, name: n.top, state: "", points: vec![[mx + dx, my, top]], mark: Some((c, c2)) });
        }
        // The yards, braced; the sail's belly is on the downwind side of them.
        let dir = along(angle);
        let mut lee = (-dir.1, dir.0);
        if lee.0 * wind.0 + lee.1 * wind.1 < 0.0 {
            lee = (-lee.0, -lee.1);
        }
        let half = s.class.beam_m * 0.75 * [0.95, 1.0, 0.75][k.min(2)];
        let narrow = half * 0.72;
        let arm = |reach: f32, h: f32| [[mx - dir.0 * reach, my - dir.1 * reach, h], [mx + dir.0 * reach, my + dir.1 * reach, h]];
        // A sail: its foot bellied from clew to clew, and its two sides up to the yard.
        let sail = |out: &mut Vec<Piece>, name: &'static str, state: &'static str, head: (f32, f32), foot: (f32, f32)| {
            let (head_half, head_h) = head;
            let (foot_half, foot_h) = foot;
            let at = |u: f32| {
                let b = belly * (1.0 - u * u);
                [mx + dir.0 * u * foot_half + lee.0 * b, my + dir.1 * u * foot_half + lee.1 * b, foot_h]
            };
            line(out, Gear::Canvas, name, state, (0..=12).map(|i| at(i as f32 / 6.0 - 1.0)).collect());
            for (u, end) in [(-1.0, arm(head_half, head_h)[0]), (1.0, arm(head_half, head_h)[1])] {
                line(out, Gear::Canvas, name, state, vec![end, at(u)]);
            }
        };
        let yard_h = top - 0.6;
        let topsail_h = top + (truck - top) * 0.75;
        let course_set = courses && n.course.is_some() && set > 0.02;
        let furled = if n.course.is_some() && !course_set { "furled" } else { "" };
        line(&mut out, Gear::Spar, n.yard, furled, arm(half, yard_h).to_vec());
        if let Some(course) = n.course.filter(|_| course_set) {
            sail(&mut out, course, "", (half, yard_h), (half * 0.9, 1.5));
        }
        if !spar_gone(name) {
            let torn = split(name);
            let drawing = set > 0.02 || torn;
            line(&mut out, Gear::Spar, n.topsail_yard, if drawing { "" } else { "furled" }, arm(narrow, topsail_h).to_vec());
            if drawing {
                sail(&mut out, n.topsail, if torn { "split" } else { "" }, (narrow, topsail_h), (half * 0.9, yard_h + 0.3));
            }
        }
    }

    // The headsail, set from the bowsprit to the foremast head: its bellied foot and its leech
    // (its luff lies along the stay over her centre line). Its clew is sheeted well inboard.
    let Some(fore) = l.masts.first().map(|m| (m.x as f32, m.y as f32)) else { return out };
    let sprit = (s.class.length_m * 0.22).round();
    let tack = [l.cx as f32, l.bow_y as f32 - sprit + 0.5, 1.0];
    let (set, angle) = foil("jib");
    let torn = split("jib");
    if (set > 0.02 || torn) && !spar_gone("jib") {
        let (_, truck) = heights(s, 0);
        let head = [fore.0, fore.1 - 0.5, truck * 0.8];
        let reach = (fore.1 - tack[1]) * 0.75;
        let sheet = aft(angle.clamp(-0.5, 0.5));
        let clew = [tack[0] + sheet.0 * reach, tack[1] + sheet.1 * reach, 1.5];
        let lee = if sheet.0 < 0.0 { -1.0 } else { 1.0 };
        let foot = (0..=6).map(|i| {
            let t = i as f32 / 6.0;
            let b = belly * 0.7 * 4.0 * t * (1.0 - t);
            [tack[0] + (clew[0] - tack[0]) * t + lee * b, tack[1] + (clew[1] - tack[1]) * t, tack[2] + (clew[2] - tack[2]) * t]
        });
        let state = if torn { "split" } else { "" };
        line(&mut out, Gear::Canvas, "jib", state, foot.collect());
        line(&mut out, Gear::Canvas, "jib", state, vec![head, clew]);
    }

    // The gaff sail aft: the spanker of a square-rigged ship, a cutter's mainsail.
    let cutter = rig == Rig::Cutter;
    let (sail_name, boom, gaff) = if cutter { ("mainsail", "main boom", "gaff") } else { ("spanker", "spanker boom", "spanker gaff") };
    let k = l.masts.len() - 1;
    let m = l.masts[k];
    let (mx, my) = (m.x as f32, m.y as f32 + 0.5);
    let (set, angle) = foil(sail_name);
    let (top, _) = heights(s, k);
    let length = if cutter { (l.stern_y as f32 - my) * 0.85 } else { s.class.beam_m * 0.7 };
    let d = aft(angle);
    let end = |reach: f32, h: f32| [mx + d.0 * reach, my + d.1 * reach, h];
    line(&mut out, Gear::Spar, boom, "", vec![[mx, my, 2.0], end(length, 2.0)]);
    // A spanker's spar is its gaff; a cutter's is her topmast, and her gaff stands without it.
    if cutter || !spar_gone(sail_name) {
        let peak = end(length * 0.65, top + 0.8);
        line(&mut out, Gear::Spar, gaff, "", vec![[mx, my, top - 0.3], peak]);
        let torn = split(sail_name);
        if set > 0.02 || torn {
            line(&mut out, Gear::Canvas, sail_name, if torn { "split" } else { "" }, vec![peak, end(length, 2.0)]);
        }
    }
    out
}

/// The wind she feels, the way it blows, in her own grid (x to starboard, y aft).
fn felt(g: &Game, s: &Ship) -> (f32, f32) {
    let air = g.weather.at(s.craft.x, s.craft.y);
    let v = (air.0 - s.craft.vx, air.1 - s.craft.vy);
    let (fwd, stb) = s.craft.axes();
    (v.0 * stb.0 + v.1 * stb.1, -(v.0 * fwd.0 + v.1 * fwd.1))
}

/// A cell to be painted.
#[derive(Clone, Copy)]
struct Paint {
    /// Height above the floor looked at, with a little for what sort of gear it is.
    rank: f32,
    c: char,
    c2: Option<char>,
    fg: Rgb,
    seen: Seen,
}

/// The view cells a line through `points` (x, y, height over the floor looked at) passes through,
/// each with the height there.
fn cells_along(view: &MapView, points: &[[f32; 3]]) -> Vec<((i32, i32), f32)> {
    let mut out: Vec<((i32, i32), f32)> = Vec::new();
    let mut push = |p: [f32; 3]| {
        let Some(c) = view.project(p[0], p[1], p[2]) else { return };
        match out.last_mut() {
            Some(last) if last.0 == c => last.1 = last.1.max(p[2]),
            _ => out.push((c, p[2])),
        }
    };
    if points.len() == 1 {
        push(points[0]);
    }
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (Some(pa), Some(pb)) = (view.project(a[0], a[1], a[2]), view.project(b[0], b[1], b[2])) else { continue };
        // Fine enough on the screen that no cell the line crosses is stepped over.
        let n = ((pb.0 - pa.0).abs().max((pb.1 - pa.1).abs()) * 3 + 3).min(600);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]);
        }
    }
    out
}

/// The character a line takes where it runs `d` cells (the step from the cell before it to the one
/// after), and the second one for a wide view (`None`: leave what is under it).
fn stroke(gear: Gear, state: &str, d: (i32, i32)) -> (char, Option<char>) {
    let (dx, dy) = d;
    let flat = dx.abs() >= 2 * dy.abs() && dx != 0;
    let upright = dy.abs() >= 2 * dx.abs() && dy != 0;
    match gear {
        _ if flat => {
            let c = match (gear, state) {
                (Gear::Canvas, _) => '"',
                (Gear::Spar, "furled") => '=',
                _ => '-',
            };
            (c, Some(c))
        }
        _ if upright => (if gear == Gear::Canvas { ':' } else { '|' }, None),
        _ if gear == Gear::Canvas && dx == 0 && dy == 0 => ('"', None),
        _ if dx == 0 && dy == 0 => ('o', None),
        _ if (dx > 0) == (dy > 0) => ('\\', None),
        _ => ('/', None),
    }
}

fn colour(gear: Gear, state: &str) -> Rgb {
    match gear {
        Gear::Canvas => Rgb(228, 220, 194),
        Gear::Spar if state == "furled" => Rgb(202, 192, 166),
        Gear::Spar => Rgb(204, 168, 112),
        Gear::Top => Rgb(222, 184, 124),
        Gear::Mast => Rgb(236, 200, 136),
    }
}

/// Paint her rigging, and that of ships close by in sight, over the parallax view drawn into
/// `area`. Paints nothing in the slice or from below her weather deck, where the planks are
/// overhead. Returns what went where.
pub fn draw(f: &mut Frame, g: &Game, view: &MapView, area: Rect) -> Aloft {
    let you = g.you();
    let world = &you.craft.scene.world;
    let z = view.center.z.clamp(0, world.d - 1);
    let deck = you.layout.deck_z;
    let mut aloft = Aloft::default();
    if view.parallax <= 0.0 || z < deck || MapView::covered(world, Pos::new(view.center.x, view.center.y, z)) {
        return aloft;
    }
    let (cols, rows) = view.cells_for(area);
    let mut paint: Vec<Option<Paint>> = vec![None; (cols.max(0) * rows.max(0)) as usize];
    let place = you.craft.placement();
    // By day as drawn; at night a shadow against the sky.
    let dim = 0.35 + 0.65 * glass::daylight(g.time);
    for (ship, s) in g.ships.iter().enumerate() {
        let near = (s.craft.x - you.craft.x).hypot(s.craft.y - you.craft.y) < 160.0;
        if ship > 0 && !(near && g.in_sight(s.id) && s.craft.state != Floating::Foundered) {
            continue;
        }
        // Another ship's points are carried through the sea into your grid; her deck may stand
        // higher or lower than yours.
        let lift = glass::heights(s).0 - glass::heights(you).0;
        let theirs = s.craft.placement();
        for piece in pieces(s, felt(g, s)) {
            let points: Vec<[f32; 3]> = piece
                .points
                .iter()
                .map(|p| {
                    let (x, y) = if ship == 0 {
                        (p[0], p[1])
                    } else {
                        let l = place.to_local(theirs.to_world([p[0] + 0.5, p[1] + 0.5, s.layout.deck_z as f32 + 1.0]));
                        (l[0] - 0.5, l[1] - 0.5)
                    };
                    let h = p[2] + if ship == 0 { 0.0 } else { lift };
                    [x, y, deck as f32 + h - z as f32]
                })
                .collect();
            let cells = cells_along(view, &points);
            let seen = Seen { name: piece.name, state: piece.state, ship };
            for (i, &((sx, sy), h)) in cells.iter().enumerate() {
                // Canvas is stitched, not solid, so the deck shows through it; split, it hangs in ribbons.
                if piece.gear == Gear::Canvas && if piece.state == "split" { i % 3 != 0 } else { i % 3 == 2 } {
                    continue;
                }
                if sx < 0 || sy < 0 || sx >= cols || sy >= rows {
                    continue;
                }
                let (c, c2) = match piece.mark {
                    Some((c, c2)) => (c, Some(c2)),
                    None => {
                        let (a, b) = (cells[i.saturating_sub(1)].0, cells[(i + 1).min(cells.len() - 1)].0);
                        stroke(piece.gear, piece.state, (b.0 - a.0, b.1 - a.1))
                    }
                };
                let rank = h + [0.0, 0.15, 0.2, 0.3][piece.gear as usize];
                let slot = &mut paint[(sy * cols + sx) as usize];
                if slot.is_none_or(|p| rank >= p.rank) {
                    // Higher is a little brighter, nearer the sky.
                    let fg = colour(piece.gear, piece.state).lerp(Rgb::WHITE, (0.015 * h).clamp(0.0, 0.2)).scale(dim);
                    *slot = Some(Paint { rank, c, c2, fg, seen });
                }
            }
        }
    }

    aloft.cols = cols;
    aloft.rows = rows;
    aloft.cells = vec![None; paint.len()];
    let captain = you.you().and_then(|id| you.craft.scene.things.get(id)).map(|t| t.pos());
    let wide = if view.wide { 2 } else { 1 };
    for sy in 0..rows {
        for sx in 0..cols {
            let Some(p) = paint[(sy * cols + sx) as usize] else { continue };
            let Some(s) = view.shown(sx, sy) else { continue };
            // A hatch on the deck looked at is never hidden (the engine's own rule), and you, the
            // only @, are never lost under your own canvas.
            let hatch = s.met != Met::Thing && s.at.z == z && matches!(world.tile(s.at), Tile::StairUp | Tile::StairDown | Tile::StairUpDown);
            if hatch || (s.met == Met::Thing && captain == Some(s.at)) {
                continue;
            }
            let lit = view.cursor == Some(s.floor);
            let (px, py) = (area.x + sx * wide, area.y + sy);
            let under = f.get(px, py);
            let (fg, bg) = if lit { (Rgb::BLACK, Rgb(240, 210, 60)) } else { (p.fg, under.bg) };
            f.set(px, py, Cell::new(p.c, fg, bg));
            if view.wide {
                let under = f.get(px + 1, py);
                match p.c2 {
                    Some(c2) => f.set(px + 1, py, Cell::new(c2, fg, if lit { bg } else { under.bg })),
                    None if lit => f.set(px + 1, py, Cell::new(under.ch, fg, bg)),
                    None => {}
                }
            }
            aloft.cells[(sy * cols + sx) as usize] = Some(p.seen);
        }
    }
    aloft
}
