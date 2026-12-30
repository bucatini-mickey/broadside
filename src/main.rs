//! Broadside: Napoleonic naval command, Dwarf Fortress style.
//!
//!     cargo run --release
//!     cargo run --release -- --scenario action --ticks 600 --snapshot out.html
//!     cargo run --release -- --scenario action --bench 600
//!
//! Scenarios: action, frigates, odds, squadron, line, fog, squall, company (your sloop and two brigs in line, nobody
//! else; or three ships of a --class <key>), free (a brig; --class <key> for another).
//! `--signal <n>` makes signal number n to the squadron as the bench begins (`--panel signals` shows it).
//! `--demo <combat|boarding|line|crew|squadron|glass|fog|squall|dinner|parallax|tack|company>` starts a demo (`broadside::demo`); with
//! `--bench` or `--snapshot` it runs that demo headless. `--steady-wind` holds the wind as the
//! scenario set it (the old constant wind), to compare a run with and without the weather;
//! `--strip <secs>` prints the status strip's conning, watch and weather rows every so many game seconds
//! of a bench. `--fog` lays a fog bank a few cables to windward of you in any scenario, `--squall` a
//! squall that blows a gale a mile and a half to windward, and `--sail <0..1>` orders your sail.
//! `--hour <0..24>` begins a scenario at that hour instead of ten in the forenoon (`--hour 11.95`: just
//! before the people's dinner); a bench in which a meal was served ends with what is left in the holds.
//! `--panel crew --man <n>` snapshots the sheet of the `n`th man of the roll. The ship pane is
//! shown in depth when you play (`P` turns the parallax view off and on; `--flat` begins without it), and flat in a
//! bench or a snapshot unless `--parallax` asks for it. `--short` puts your people on
//! two-thirds allowance and `--splice` splices the mainbrace as a bench or a snapshot begins (`r`, `G`).
//! `--tack` and `--wear` put her about a minute after it begins, when she has gathered way (`v`, `V`).
//!
//! `--tutorial <squadron|duel|supplies>` starts a tutorial course (`broadside::tutor`), or with `--bench` or
//! `--snapshot` (and `--ticks`) runs it headless; `--student` has the scripted student work through it, by the keys.


use broadside::game::{Game as World_, Scenario, SECS};
use broadside::glass::{self, Glass};
use broadside::signals::{self, Addressee, Request};
use broadside::{ai, data, demo, fall, mess, screen, stores, weather};
use broadside::about::{self, Way};
use broadside::demo::{Demo, DEMOS};
use broadside::tutor::{self, Course, Student, Tutor, COURSES};
use broadside::screen::{Mode, Panel, Ui};
use broadside::ship::Fire;
use std::io;
use std::time::Instant;
use tachyon::app::Game as _;
use tachyon::prelude::*;
use tachyon::ui::{self, panel, paragraph, Menu, Pick, Theme};

const TITLE: [&str; 6] = [
    r" ____  ____   ___    _    ____   ____ ___ ____  _____ ",
    r"| __ )|  _ \ / _ \  / \  |  _ \ / ___|_ _|  _ \| ____|",
    r"|  _ \| |_) | | | |/ _ \ | | | |\___ \| || | | |  _|  ",
    r"| |_) |  _ <| |_| / ___ \| |_| | ___) | || |_| | |___ ",
    r"|____/|_| \_\\___/_/   \_\____/ |____/___|____/|_____|",
    r"",
];

enum State {
    Menu,
    Demos,
    Tutorials,
    Ships,
    Help,
    Playing,
}

struct App {
    state: State,
    menu: Menu,
    demos: Menu,
    tutorials: Menu,
    /// The tutorial course being played, if one is.
    tutor: Option<Tutor>,
    ships: Menu,
    game: Option<World_>,
    ui: Option<Ui>,
    paused: bool,
    speed: f64,
    theme: Theme,
    seed: u64,
    /// Every game begins with the parallax view on: so to start with, and then as you last left it (`P`).
    parallax: bool,
}

fn main_menu() -> Menu {
    Menu::new(vec![
        ("Demos: start here".into(), "Combat, boarding, a 74's lower gundeck, the ship and her people, a squadron by signal, the glass, fog, a squall, dinner and grog at noon, her masts and sails in depth, going about, a line of ships going about by signal: each set up so something happens at once, and the log says what to look at.".into()),
        ("Tutorial: learn to command".into(), "Three courses: a squadron by signal, ship against ship, and stores and your people. Each lesson passes when you have done it, and the log and the line under the screen say what to do.".into()),
        ("Single action: brig against brig".into(), "Two 14-gun brigs off an island, a fresh breeze from the southward that will not stay there. Beat to quarters, close her, and fight her guns with yours.".into()),
        ("Frigate duel".into(), "Two 38-gun frigates, 284 men apiece: the classic single-ship action of the age.".into()),
        ("Against the odds".into(), "Your 18-gun sloop against a brig and a cutter that mean to take you between them.".into()),
        ("A squadron".into(), "Your sloop with two brigs in company, against two brigs. Your consorts have captains of their own: command them by signal (panel 4).".into()),
        ("Ship of the line".into(), "A 74 against a 74: three decks of guns, a battery below you cannot see, and six hundred men.".into()),
        ("Free sailing".into(), "Any ship you like, the sea, the tide and the wind, and nobody telling you what to do.".into()),
        ("Help: how to command".into(), "The keys, and the few worth remembering.".into()),
        ("Quit".into(), "Leave the ship.".into()),
    ])
}

impl App {
    fn new(seed: u64) -> App {
        let classes = data::load_all();
        let ships = Menu::new(classes.iter().map(|c| (format!("{} ({})", c.name, c.rate), format!("{:.1} m, {} guns, {} men. {}", c.length_m, c.total_guns(), c.max_crew, c.notes))).collect());
        let demos = Menu::new(DEMOS.iter().map(|d| (d.title().to_string(), d.blurb().to_string())).collect());
        let tutorials = Menu::new(COURSES.iter().map(|c| (c.title().to_string(), c.blurb().to_string())).collect());
        App { state: State::Menu, menu: main_menu(), demos, tutorials, tutor: None, ships, game: None, ui: None, paused: false, speed: 2.0, theme: Theme::default(), seed, parallax: true }
    }

    fn start(&mut self, s: Scenario) {
        let g = World_::new(s, self.seed);
        let mut ui = Ui::new(&g);
        if self.parallax {
            ui.toggle_parallax();
        }
        self.ui = Some(ui);
        self.game = Some(g);
        self.tutor = None;
        self.state = State::Playing;
        self.paused = false;
        self.seed = self.seed.wrapping_add(1);
    }

    fn start_demo(&mut self, d: Demo) {
        let (g, mut ui) = demo::setup(d, self.seed);
        if self.parallax && ui.view.parallax <= 0.0 {
            ui.toggle_parallax();
        }
        self.ui = Some(ui);
        self.game = Some(g);
        self.tutor = None;
        self.state = State::Playing;
        self.paused = false;
        self.speed = 2.0;
        self.seed = self.seed.wrapping_add(1);
    }

    /// A tutorial course (TUT-01). It opens paused, so that the first lesson can be read.
    fn start_course(&mut self, c: Course) {
        let (g, mut ui, tutor) = tutor::setup(c, self.seed);
        if self.parallax && ui.view.parallax <= 0.0 {
            ui.toggle_parallax();
        }
        self.ui = Some(ui);
        self.game = Some(g);
        self.tutor = Some(tutor);
        self.state = State::Playing;
        self.paused = true;
        self.speed = 2.0;
        self.seed = self.seed.wrapping_add(1);
    }

    /// The tutor looks at how things stand, after a tick or a key, and the line under the screen follows him.
    fn school(&mut self) {
        if let (State::Playing, Some(t), Some(g), Some(ui)) = (&self.state, self.tutor.as_mut(), self.game.as_mut(), self.ui.as_mut()) {
            t.check(g, ui);
            ui.lesson = Some(t.line());
        }
    }

    /// The scripted student presses his keys (TUT-07).
    fn study(&mut self, student: &mut Student) {
        let keys = match (&self.game, &self.ui, &self.tutor) {
            (Some(g), Some(ui), Some(t)) => student.keys(g, ui, t),
            _ => Vec::new(),
        };
        for k in keys {
            self.on_key(KeyEvent::plain(k));
        }
    }

    fn play_key(&mut self, k: KeyEvent) -> Flow {
        let (Some(g), Some(ui)) = (self.game.as_mut(), self.ui.as_mut()) else { return Flow::Continue };
        ui.message.clear();
        if ui.confirm_strike {
            ui.confirm_strike = false;
            if k.key == Key::Char('S') {
                g.strike();
            }
            return Flow::Continue;
        }
        // The glass takes the arrows, Tab, f and the field; t/T and Esc put it down.
        if ui.mode == Mode::Glass {
            let gl = &mut ui.glass;
            let mut handled = true;
            match k.key {
                Key::Left => gl.sweep(-1.0),
                Key::Right => gl.sweep(1.0),
                Key::Up => gl.tilt(gl.field / 8.0),
                Key::Down => gl.tilt(-gl.field / 8.0),
                Key::Char('+') | Key::Char('=') => gl.zoom(true),
                Key::Char('-') => gl.zoom(false),
                Key::Char('f') => gl.ahead(),
                Key::Char('W') => gl.to_windward(g),
                Key::Tab => match gl.next(g) {
                    Some(i) => {
                        let line = glass::report_one(g, i, gl.power()).unwrap_or_default();
                        g.say(format!("The {}: {line}.", g.ships[i].name), Rgb(236, 222, 180));
                    }
                    None => ui.message = "No ship in sight.".into(),
                },
                Key::Esc => ui.mode = Mode::Command,
                Key::Char('t') | Key::Char('T') if gl.glass == (k.key == Key::Char('t')) => ui.mode = Mode::Command,
                Key::Char('t') | Key::Char('T') => *gl = Glass { rel: gl.rel, pitch: gl.pitch, hold: gl.hold, ..Glass::new(k.key == Key::Char('t')) },
                _ => handled = false,
            }
            if handled {
                return Flow::Continue;
            }
        }
        // Walk and look modes take the arrows.
        if matches!(ui.mode, Mode::Walk | Mode::Look) {
            let dir = match k.key {
                Key::Up | Key::Char('k') => Some((0, -1)),
                Key::Down | Key::Char('j') => Some((0, 1)),
                Key::Left | Key::Char('h') => Some((-1, 0)),
                Key::Right | Key::Char('l') if ui.mode == Mode::Walk => Some((1, 0)),
                Key::Right => Some((1, 0)),
                Key::Char('y') => Some((-1, -1)),
                Key::Char('u') => Some((1, -1)),
                Key::Char('b') if ui.mode == Mode::Walk => Some((-1, 1)),
                Key::Char('n') if ui.mode == Mode::Walk => Some((1, 1)),
                _ => None,
            };
            if k.key == Key::Esc || (ui.mode == Mode::Walk && k.key == Key::Char('m')) || (ui.mode == Mode::Look && k.key == Key::Char('l')) {
                ui.mode = Mode::Command;
                ui.level = g.you().layout.deck_z;
                return Flow::Continue;
            }
            if let Some((dx, dy)) = dir {
                match ui.mode {
                    Mode::Walk => {
                        if let Some(id) = g.ships[0].you() {
                            let s = &mut g.ships[0].craft.scene;
                            movement::step(&s.world, &mut s.things, id, dx, dy);
                        }
                    }
                    _ => ui.cursor = ui.cursor.offset(dx, dy, 0),
                }
                return Flow::Continue;
            }
            match k.key {
                Key::Char('<') | Key::Char('>') if ui.mode == Mode::Walk => {
                    if let Some(id) = g.ships[0].you() {
                        let s = &mut g.ships[0].craft.scene;
                        if movement::climb(&s.world, &mut s.things, id, k.key == Key::Char('<')).is_none() {
                            ui.message = "There is no ladder here.".into();
                        }
                    }
                    return Flow::Continue;
                }
                Key::PageUp if ui.mode == Mode::Look => {
                    ui.cursor.z = (ui.cursor.z + 1).min(g.you().layout.deck_z + 1);
                    return Flow::Continue;
                }
                Key::PageDown if ui.mode == Mode::Look => {
                    ui.cursor.z = (ui.cursor.z - 1).max(1);
                    return Flow::Continue;
                }
                _ => {}
            }
        }
        // The crew roster takes the arrows when it is showing.
        if ui.panel == Panel::Crew && ui.mode == Mode::Command {
            let n = g.you().people.len();
            match ui.crew.list.key(&k, n, 10) {
                Pick::Moved => return Flow::Continue,
                Pick::Chosen(i) => {
                    let you = g.you();
                    if let Some(p) = you.people.get(i).and_then(|p| you.pos_of(p)) {
                        ui.look_to(g, p);
                    } else {
                        ui.message = "He is below, not aboard in the simulation.".into();
                    }
                    return Flow::Continue;
                }
                _ => {}
            }
        }
        // The signal book takes the arrows and Enter when it is showing: choose, address, make.
        if ui.panel == Panel::Signals && ui.mode == Mode::Command {
            if let Some(say) = ui.signal_key(g, k.key) {
                ui.message = say;
                return Flow::Continue;
            }
        }
        let you = &mut g.ships[0];
        match k.key {
            Key::Char('q') => {
                self.state = State::Menu;
                return Flow::Continue;
            }
            Key::Tab => ui.panel = ui.panel.next(),
            Key::Char(c @ '1'..='6') => ui.panel = Panel::on_key(c).unwrap_or(ui.panel),
            Key::Char('a') => you.alter_course(-5f32.to_radians()),
            Key::Char('d') => you.alter_course(5f32.to_radians()),
            Key::Char('A') => you.alter_course(-30f32.to_radians()),
            Key::Char('D') => you.alter_course(30f32.to_radians()),
            Key::Char('x') => you.orders.course = Some(you.craft.heading),
            Key::Char('B') => {
                you.orders.boarders_away = !you.orders.boarders_away;
                ui.message = if you.orders.boarders_away { "Boarders away! (if we are fouled)".into() } else { "Belay boarding: boarders, back aboard.".into() };
            }
            Key::Char('c') => {
                you.orders.cut_free = !you.orders.cut_free;
                ui.message = if you.orders.cut_free { "Cut us free: hands to the rails (if we are fouled).".into() } else { "Belay cutting.".into() };
            }
            Key::Char('H') => {
                you.orders.heave_to = !you.orders.heave_to;
                ui.message = if you.orders.heave_to { "Heave to: the foretopsail aback, her head held off the wind.".into() } else { "Fill the foretopsail: under way again.".into() };
            }
            Key::Char(c @ ('v' | 'V')) => {
                let way = if c == 'v' { Way::Tack } else { Way::Wear };
                let wind = g.weather.at(you.craft.x, you.craft.y);
                ui.message = if g.captains[0].is_some() { "Your lieutenant has the deck: he puts her about as he sees fit (L to take it).".into() } else { about::order(you, &g.sea, wind, way) };
            }
            Key::Char('w') => you.orders.sail = (you.orders.sail + 0.25).min(1.0),
            Key::Char('s') => you.orders.sail = (you.orders.sail - 0.25).max(0.0),
            Key::Char('b') => you.orders.quarters = !you.orders.quarters,
            Key::Char('r') => ui.message = mess::order_allowance(you),
            Key::Char('G') => ui.message = mess::order_mainbrace(you),
            Key::Char('f') => {
                you.orders.fire = if you.orders.fire == Fire::AtWill { Fire::Hold } else { Fire::AtWill };
                if you.orders.target.is_none() {
                    ui.message = "Name a mark first (n), or the guns are laid level.".into();
                }
            }
            Key::Char('p') => match fall::preview(g) {
                Ok(p) => {
                    let words = p.words(g.you());
                    ui.preview = Some((g.time, p));
                    g.say(words, Rgb(232, 214, 160));
                }
                Err(why) => ui.message = why.into(),
            },
            Key::Char('[') => you.orders.fire = Fire::Broadside(-1),
            Key::Char(']') => you.orders.fire = Fire::Broadside(1),
            Key::Char('n') => {
                let n = g.ships.len();
                if n > 1 {
                    let cur = g.ships[0].orders.target.unwrap_or(0);
                    let mut next = cur;
                    let enemy = |c: usize| c != 0 && !g.ships[c].struck && g.ships[c].faction != g.ships[0].faction;
                    for k in 1..=n {
                        let c = (cur + k) % n;
                        if enemy(c) && g.in_sight(c) {
                            next = c;
                            break;
                        }
                    }
                    if !(1..n).any(|c| enemy(c) && g.in_sight(c)) {
                        ui.message = "There is no enemy in sight to lay the guns on.".into();
                    } else if next != 0 {
                        g.ships[0].orders.target = Some(next);
                        let name = g.ships[next].name.clone();
                        g.say(format!("The guns are to be laid on the {name}."), Rgb(232, 196, 96));
                    }
                }
            }
            Key::Char('m') => {
                ui.mode = Mode::Walk;
            }
            Key::Char('P') => {
                ui.message = ui.toggle_parallax().into();
                self.parallax = ui.view.parallax > 0.0;
            }
            Key::Char('t') | Key::Char('T') | Key::Char('W') => {
                // Taking up the glass puts you down out of walk mode: the arrows are the glass's.
                ui.mode = Mode::Glass;
                let gl = &ui.glass;
                ui.glass = Glass { rel: gl.rel, pitch: gl.pitch, hold: gl.hold, ..Glass::new(k.key != Key::Char('T')) };
                if k.key == Key::Char('W') {
                    ui.glass.to_windward(g);
                }
                for line in glass::report(g, &ui.glass) {
                    g.say(line, Rgb(236, 222, 180));
                }
            }
            Key::Char('l') => {
                ui.mode = Mode::Look;
                ui.cursor.z = ui.level;
            }
            Key::PageUp => ui.level = (ui.level + 1).min(g.ships[0].layout.deck_z + 1),
            Key::PageDown => ui.level = (ui.level - 1).max(1),
            Key::Char('+') | Key::Char('=') => ui.mpc = (ui.mpc / 1.5).max(2.0),
            Key::Char('-') => ui.mpc = (ui.mpc * 1.5).min(200.0),
            Key::Char(' ') => self.paused = !self.paused,
            Key::Char(',') => self.speed = (self.speed / 2.0).max(0.5),
            Key::Char('.') => self.speed = (self.speed * 2.0).min(32.0),
            Key::Char('S') => ui.confirm_strike = true,
            Key::Char('L') => {
                let on = g.captains[0].is_none();
                demo::lieutenant(g, on);
                let line = if on { "Your first lieutenant has the deck: he fights her by his own judgement (L to take it back)." } else { "You have the deck." };
                g.say(line, Rgb(150, 220, 150));
            }
            Key::Esc => ui.mode = Mode::Command,
            _ => {}
        }
        Flow::Continue
    }
}

impl tachyon::app::Game for App {
    fn tick(&mut self) {
        if let (State::Playing, Some(g)) = (&self.state, self.game.as_mut()) {
            if !self.paused && g.over.is_none() {
                g.tick();
            }
        }
        self.school();
    }

    /// A left click on the ship pane looks at what was clicked.
    fn on_mouse(&mut self, m: MouseEvent) -> Flow {
        if let (State::Playing, Some(g), Some(ui), MouseKind::Down(MouseButton::Left)) = (&self.state, self.game.as_ref(), self.ui.as_mut(), m.kind) {
            ui.message.clear();
            ui.confirm_strike = false;
            ui.click(g, m.x, m.y);
        }
        Flow::Continue
    }

    fn on_key(&mut self, k: KeyEvent) -> Flow {
        match self.state {
            State::Menu => match self.menu.key(&k) {
                Pick::Chosen(0) => self.state = State::Demos,
                Pick::Chosen(1) => self.state = State::Tutorials,
                Pick::Chosen(2) => self.start(Scenario::Action),
                Pick::Chosen(3) => self.start(Scenario::FrigateDuel),
                Pick::Chosen(4) => self.start(Scenario::Odds),
                Pick::Chosen(5) => self.start(Scenario::Squadron),
                Pick::Chosen(6) => self.start(Scenario::TheLine),
                Pick::Chosen(7) => self.state = State::Ships,
                Pick::Chosen(8) => self.state = State::Help,
                Pick::Chosen(9) | Pick::Back => return Flow::Quit,
                _ => {}
            },
            State::Demos => match self.demos.key(&k) {
                Pick::Chosen(i) => self.start_demo(DEMOS[i.min(DEMOS.len() - 1)]),
                Pick::Back => self.state = State::Menu,
                _ => {}
            },
            State::Tutorials => match self.tutorials.key(&k) {
                Pick::Chosen(i) => self.start_course(COURSES[i.min(COURSES.len() - 1)]),
                Pick::Back => self.state = State::Menu,
                _ => {}
            },
            State::Ships => match self.ships.key(&k) {
                Pick::Chosen(i) => self.start(Scenario::FreeSailing(i)),
                Pick::Back => self.state = State::Menu,
                _ => {}
            },
            State::Help => self.state = State::Menu,
            State::Playing => {
                let flow = self.play_key(k);
                self.school();
                return flow;
            }
        }
        Flow::Continue
    }

    fn draw(&mut self, f: &mut Frame, _stats: &LoopStats) {
        let t = self.theme;
        match self.state {
            State::Playing => {
                if let (Some(g), Some(ui)) = (self.game.as_ref(), self.ui.as_mut()) {
                    screen::draw(f, g, ui);
                    if self.paused {
                        f.text(1, f.height() - 3, " PAUSED - space to resume ", t.pick_fg, t.pick_bg);
                    } else if g.captains.first().is_some_and(|c| c.is_some()) {
                        f.text(1, f.height() - 3, " Your lieutenant has the deck - L to take it ", t.pick_fg, t.pick_bg);
                    }
                }
            }
            State::Menu | State::Demos | State::Tutorials | State::Ships | State::Help => {
                f.clear(t.bg);
                let w = f.width();
                for (k, l) in TITLE.iter().enumerate() {
                    let x = (w - l.chars().count() as i32).max(0) / 2;
                    f.text(x, 1 + k as i32, l, t.title, t.bg);
                }
                let sub = "Napoleonic naval command, on the Tachyon engine";
                f.text((w - sub.len() as i32).max(0) / 2, 7, sub, t.dim, t.bg);
                let bw = 72.min(w - 4);
                let r = Rect::new((w - bw) / 2, 9, bw, (f.height() - 11).clamp(8, 22));
                match self.state {
                    State::Menu => {
                        let inner = panel(f, r, "Choose", &t);
                        self.menu.draw(f, inner, &t);
                    }
                    State::Demos => {
                        let inner = panel(f, r, "Demos: choose one (Esc back; q in a demo returns here)", &t);
                        self.demos.draw(f, inner, &t);
                    }
                    State::Tutorials => {
                        let inner = panel(f, r, "Tutorial: choose a course (Esc back; q in a course returns to the menu)", &t);
                        self.tutorials.draw(f, inner, &t);
                    }
                    State::Ships => {
                        let inner = panel(f, r, "Free sailing: choose your ship (Esc back)", &t);
                        self.ships.draw(f, inner, &t);
                    }
                    _ => {
                        let inner = panel(f, r, "How to command (any key)", &t);
                        let y = paragraph(f, inner, "You command from the quarterdeck: you give orders, and your people carry them out, as fast as they can. The quartermaster steers the course you set; the topmen set the sail you call for; at quarters every gun is fought by its own crew, step by step, and fires when it is loaded, laid and you give the word.", t.text, t.bg);
                        for (k, (key, what)) in screen::KEYS.iter().enumerate() {
                            let yy = inner.y + y + 1 + k as i32 / 2;
                            let x = inner.x + if k % 2 == 0 { 0 } else { inner.w / 2 };
                            if yy < inner.bottom() {
                                f.text_clip(x, yy, 11, key, t.title, t.bg);
                                f.text_clip(x + 11, yy, inner.w / 2 - 12, what, t.text, t.bg);
                            }
                        }
                    }
                }
            }
        }
        let _ = ui::wrap;
    }

    fn ticks_per_second(&self) -> f64 {
        if matches!(self.state, State::Playing) && !self.paused { self.speed / SECS } else { 0.0 }
    }
}

fn scenario_from(s: &str, class: Option<&str>) -> Scenario {
    match s {
        "frigates" => Scenario::FrigateDuel,
        "odds" => Scenario::Odds,
        "squadron" => Scenario::Squadron,
        "line" => Scenario::TheLine,
        "fog" => Scenario::Fog,
        "squall" => Scenario::Squall,
        "company" => Scenario::Company(class.and_then(|k| data::load_all().iter().position(|c| c.key == k))),
        "free" => {
            let classes = data::load_all();
            let i = class.and_then(|k| classes.iter().position(|c| c.key == k)).unwrap_or(2);
            Scenario::FreeSailing(i)
        }
        _ => Scenario::Action,
    }
}

/// `--fog`: a thick bank half a mile long, its face three cables to windward of you.
fn fog_to_windward(g: &mut World_) {
    let you = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.lay_fog(you, 550.0, 900.0, 350.0, 30.0, 90.0);
}

/// `--steady-wind`: the old constant wind, to compare a run with and without the weather. A squall the
/// scenario laid is still there; no other will come.
fn steady_wind(g: &mut World_) {
    let laid = std::mem::take(&mut g.weather.squalls.all);
    g.weather = weather::Weather::steady(g.wind, g.time);
    for s in laid {
        g.weather.squalls.lay(s);
    }
}

/// `--tack` and `--wear`: the word to put her about, a minute after a bench or a snapshot begins.
fn put_about(g: &mut World_, tick: u32, tack: bool, wear: bool) {
    if (tack || wear) && tick == (60.0 / SECS) as u32 {
        g.ships[0].orders.about = Some(if tack { Way::Tack } else { Way::Wear });
    }
}

/// `--short` and `--splice`: your people on two-thirds allowance, and the mainbrace spliced, from the first.
fn orders_to_the_purser(g: &mut World_, short: bool, splice: bool) {
    let you = &mut g.ships[0].orders;
    (you.short_allowance, you.mainbrace) = (short, splice);
}

/// `--squall`: one that blows a gale, two miles long, its front a mile and a half to windward of you.
fn squall_to_windward(g: &mut World_) {
    let you = (g.ships[0].craft.x, g.ships[0].craft.y);
    g.lay_squall(you, 2700.0, 1800.0, 2000.0, 20.0);
}

/// A tutorial course played headless for so many ticks, by the same keys as a player's; with `student`, the
/// scripted student does the lessons. Returns the seconds it took.
fn course_headless(app: &mut App, c: Course, ticks: u32, student: bool) -> f64 {
    app.start_course(c);
    app.paused = false;
    let mut s = Student::default();
    let t = Instant::now();
    for k in 0..ticks {
        if student && k % 2 == 0 {
            app.study(&mut s);
        }
        app.tick();
    }
    t.elapsed().as_secs_f64()
}

/// `--frame <w>x<h>`: the size of a snapshot.
fn frame_size(arg: Option<String>) -> (u16, u16) {
    arg.and_then(|s| {
        let v: Vec<u16> = s.split('x').filter_map(|p| p.parse().ok()).collect();
        (v.len() == 2).then(|| (v[0], v[1]))
    })
    .unwrap_or((180, 56))
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let seed: u64 = arg("--seed").and_then(|s| s.parse().ok()).unwrap_or(1805);
    let hour: f64 = arg("--hour").and_then(|s| s.parse().ok()).filter(|h| (0.0..24.0).contains(h)).unwrap_or(10.0);
    let the_demo = match arg("--demo") {
        Some(k) => match Demo::from_key(&k) {
            Some(d) => Some(d),
            None => {
                eprintln!("No demo called {k:?}. The demos: {}", DEMOS.iter().map(|d| d.key()).collect::<Vec<_>>().join(", "));
                std::process::exit(2);
            }
        },
        None => None,
    };

    let the_course = match arg("--tutorial") {
        Some(k) => match Course::from_key(&k) {
            Some(c) => Some(c),
            None => {
                eprintln!("No course called {k:?}. The courses: {}", COURSES.iter().map(|c| c.key()).collect::<Vec<_>>().join(", "));
                std::process::exit(2);
            }
        },
        None => None,
    };
    if let Some(c) = the_course {
        let mut app = App::new(seed);
        let headless = arg("--bench").is_some() || arg("--snapshot").is_some();
        app.parallax = if headless { flag("--parallax") } else { !flag("--flat") };
        if let Some(n) = arg("--bench").and_then(|s| s.parse::<u32>().ok()) {
            let el = course_headless(&mut app, c, n, flag("--student"));
            println!("Tutorial: {}; {n} ticks ({:.0} game s) in {el:.2} s: {:.2} ms a tick", c.title(), n as f64 * SECS, el * 1000.0 / n.max(1) as f64);
            let (Some(g), Some(t)) = (&app.game, &app.tutor) else { return Ok(()) };
            if flag("--log") {
                for (l, _) in &g.log.lines {
                    println!("  {l}");
                }
            }
            for s in &g.ships {
                let (fit, hurt, dead) = s.muster();
                println!("  muster: the {} {fit} fit, {hurt} hurt, {dead} dead", s.name);
            }
            match t.lesson() {
                Some(l) => println!("  tutorial: at lesson {} of {} ({}), {}", t.at + 1, c.lessons().len(), l.key, g.over.as_deref().unwrap_or("not yet done")),
                None => println!("  tutorial: course complete, all {} lessons", c.lessons().len()),
            }
            return Ok(());
        }
        if let Some(path) = arg("--snapshot") {
            course_headless(&mut app, c, arg("--ticks").and_then(|s| s.parse().ok()).unwrap_or(0), flag("--student"));
            let (Some(g), Some(ui)) = (&app.game, app.ui.as_mut()) else { return Ok(()) };
            let (fw, fh) = frame_size(arg("--frame"));
            let mut f = Frame::new(fw, fh);
            screen::draw(&mut f, g, ui);
            tachyon::display::Display::from_env().apply(&mut f);
            std::fs::write(&path, f.to_html())?;
            std::fs::write(format!("{path}.txt"), f.to_text())?;
            println!("Tutorial: {}; wrote {path}", c.title());
            return Ok(());
        }
        app.start_course(c);
        return tachyon::app::run(&mut app, 60);
    }

    if let Some(n) = arg("--bench").and_then(|s| s.parse::<u32>().ok()) {
        let s = scenario_from(&arg("--scenario").unwrap_or_default(), arg("--class").as_deref());
        let t = Instant::now();
        let mut g = match &the_demo {
            Some(d) => demo::setup(*d, seed).0,
            None => World_::new_at(s, seed, hour),
        };
        if flag("--auto") {
            g.captains[0] = Some(ai::Captain::from(&g.ships[0].people[0]));
        }
        if flag("--steady-wind") {
            steady_wind(&mut g);
        }
        if flag("--fog") {
            fog_to_windward(&mut g);
        }
        if flag("--squall") {
            squall_to_windward(&mut g);
        }
        if let Some(sail) = arg("--sail").and_then(|s| s.parse::<f32>().ok()) {
            g.ships[0].orders.sail = sail.clamp(0.0, 1.0);
        }
        orders_to_the_purser(&mut g, flag("--short"), flag("--splice"));
        if flag("--alongside") {
            // Set the first two ships rail to rail, closing slowly, so they foul (for watching boarding headless).
            let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
            for s in g.ships.iter_mut().take(2) {
                s.orders.sail = 0.0;
                s.orders.course = None;
                s.craft.heading = 0.0;
                s.craft.vx = 0.0;
                s.craft.vy = 0.0;
                s.craft.yaw_rate = 0.0;
            }
            g.ships[1].craft.x = x + 11.0;
            g.ships[1].craft.y = y;
            g.ships[1].craft.vx = -0.5;
            g.captains[1] = Some(ai::Captain::from(&g.ships[1].people[0]));
        }
        let title = the_demo.map(|d| format!("Demo: {}", d.title())).unwrap_or_else(|| s.title());
        println!("{title} built in {:.0} ms; {} creatures aboard", t.elapsed().as_secs_f64() * 1000.0, g.ships.iter().map(|s| s.craft.scene.life.creatures.len()).sum::<usize>());
        if let Some(number) = arg("--signal").and_then(|s| s.parse::<u8>().ok()) {
            g.ships[0].orders.signal = Some(Request { number, to: Addressee::Squadron, reply: false });
        }
        // --strip <secs>: the status strip's conning, watch and weather rows, every so many game seconds.
        let strip_every = arg("--strip").and_then(|s| s.parse::<f64>().ok()).filter(|s| *s >= SECS);
        let mut strip: Vec<String> = Vec::new();
        let t = Instant::now();
        for k in 0..n {
            if flag("--board") && !g.fouls.is_empty() {
                g.ships[0].orders.boarders_away = true;
            }
            put_about(&mut g, k, flag("--tack"), flag("--wear"));
            g.tick();
            if let Some(every) = strip_every {
                if (k + 1) % (every / SECS).round().max(1.0) as u32 == 0 {
                    strip.push(format!("  strip: {} | {} | {}", screen::conning_line(&g), screen::watch_line(g.you()), screen::weather_line(&g)));
                }
            }
        }
        let el = t.elapsed().as_secs_f64();
        println!("{n} ticks ({:.0} game s) in {el:.2} s: {:.2} ms a tick", n as f64 * SECS, el * 1000.0 / n as f64);
        for l in &strip {
            println!("{l}");
        }
        if flag("--log") {
            for (l, _) in &g.log.lines {
                println!("  {l}");
            }
        }
        for s in &g.ships {
            let (fit, hurt, dead) = s.muster();
            let fought: u32 = s.people.iter().map(|p| p.fray.blows).sum();
            println!("  muster: the {} {fit} fit, {hurt} hurt, {dead} dead; {fought} blows struck in hand-to-hand by her men", s.name);
        }
        // How her people are: each man's spirits, and what is on their minds (PSY-06).
        for s in &g.ships {
            let m = s.morale();
            let (how, minds) = screen::morale_report(&m, 200);
            println!("  mood: the {}, spirits {:+.3}. {how} {minds}", s.name, m.spirits);
        }
        // Her time: how often her bell was struck, and how her watch and her glass stand (LIF-02).
        for s in g.ships.iter().filter(|s| s.bell.times > 0) {
            println!("  bells: the {} struck hers {} time(s), the last by {}. {}", s.name, s.bell.times, s.bell.struck_by.as_deref().unwrap_or("nobody"), screen::watch_line(s));
        }
        // The meals her people have had, and what is left in the hold (LIF-05, SHP-11).
        for s in g.ships.iter().filter(|s| s.mess.served + s.mess.missed > 0) {
            let days: Vec<String> = stores::VICTUALS.iter().map(|&v| format!("{} {:.1}", v.name(), mess::days(s, v))).collect();
            println!("  mess: the {} {} meals served, {} missed; days left: {}", s.name, s.mess.served, s.mess.missed, days.join(", "));
        }
        // The wind: how it began, how it is now, the shifts so far and the next (ENV-01, ENV-08).
        let w = &g.weather;
        println!("  wind: began {}, force {}; now {}", screen::points(w.from0), weather::force(w.speed0), screen::weather_line(&g).trim_start_matches("wind "));
        for s in w.begun() {
            println!("  wind: at {}, {}", weather::clock(s.start), s.words());
        }
        if let Some(next) = w.shifts.iter().find(|s| s.start > w.now) {
            println!("  wind: next shift at {}, {}", weather::clock(next.start), next.words());
        }
        for s in &g.ships {
            if s.hoists > 0 || !s.made_out.is_empty() {
                println!("  signals: the {} made {} hoist(s) and has made out {}", s.name, s.hoists, s.made_out.iter().map(|(from, n)| format!("No. {n} from the {}", g.ships[*from].name)).collect::<Vec<_>>().join(", "));
            }
            if let Some(f) = &s.flying {
                println!("  signals: the {} flies {} ({} s); made out by {} ships, answered by {}", s.name, signals::words(f.request.number), f.age as u32, f.read_by.len(), f.answered.len());
            }
            if let Some(Some(c)) = g.captains.get(s.id) {
                if let Some(h) = c.held {
                    println!("  signals: the {} holds to {} for {:.0} s more; {}", s.name, signals::words(h.number), h.left, c.describe());
                }
            }
        }
        return Ok(());
    }

    if let Some(path) = arg("--snapshot") {
        let s = scenario_from(&arg("--scenario").unwrap_or_default(), arg("--class").as_deref());
        let ticks: usize = arg("--ticks").and_then(|s| s.parse().ok()).unwrap_or(60);
        let (mut g, mut ui) = match &the_demo {
            Some(d) => demo::setup(*d, seed),
            None => {
                let g = World_::new_at(s, seed, hour);
                let ui = Ui::new(&g);
                (g, ui)
            }
        };
        if flag("--auto") {
            g.captains[0] = Some(ai::Captain::from(&g.ships[0].people[0]));
        }
        if flag("--steady-wind") {
            steady_wind(&mut g);
        }
        if flag("--fog") {
            fog_to_windward(&mut g);
        }
        if flag("--squall") {
            squall_to_windward(&mut g);
        }
        if let Some(sail) = arg("--sail").and_then(|s| s.parse::<f32>().ok()) {
            g.ships[0].orders.sail = sail.clamp(0.0, 1.0);
        }
        if let Some(number) = arg("--signal").and_then(|s| s.parse::<u8>().ok()) {
            g.ships[0].orders.signal = Some(Request { number, to: Addressee::Squadron, reply: false });
        }
        orders_to_the_purser(&mut g, flag("--short"), flag("--splice"));
        if flag("--quarters") {
            g.ships[0].orders.quarters = true;
            g.ships[0].orders.target = Some(1).filter(|_| g.ships.len() > 1);
            g.ships[0].orders.fire = Fire::AtWill;
        }
        if let Some(p) = arg("--panel") {
            ui.panel = match p.as_str() {
                "crew" => Panel::Crew,
                "orders" => Panel::Orders,
                "signals" => Panel::Signals,
                "ship" => Panel::Ship,
                "keys" => Panel::Keys,
                _ => Panel::Log,
            };
        }
        // --man <n>: the man of the roll whose sheet the CREW panel shows.
        if let Some(n) = arg("--man").and_then(|s| s.parse().ok()) {
            ui.crew.list.selected = n;
        }
        if let Some(l) = arg("--level").and_then(|s| s.parse().ok()) {
            ui.level = l;
        }
        if flag("--walk") {
            ui.mode = Mode::Walk;
        }
        if flag("--deck") {
            // The glass put down (the glass and squall demos begin with it up).
            ui.mode = Mode::Command;
        }
        if flag("--parallax") && ui.view.parallax <= 0.0 {
            ui.toggle_parallax();
        }
        let t = Instant::now();
        for k in 0..ticks {
            put_about(&mut g, k as u32, flag("--tack"), flag("--wear"));
            g.tick();
        }
        let per = t.elapsed().as_secs_f64() * 1000.0 / ticks.max(1) as f64;
        // --glass / --eye look out: along --rel degrees off her head, to --windward, or held on --hold <ship> (default the first stranger).
        if flag("--glass") || flag("--eye") {
            ui.mode = Mode::Glass;
            ui.glass = Glass::new(flag("--glass"));
            if let Some(r) = arg("--rel").and_then(|s| s.parse::<f32>().ok()) {
                ui.glass.rel = r.to_radians();
            } else if flag("--windward") {
                ui.glass.to_windward(&g);
            } else if g.ships.len() > 1 {
                ui.glass.hold = Some(arg("--hold").and_then(|s| s.parse().ok()).unwrap_or(1).min(g.ships.len() - 1));
            }
            ui.glass.follow(&g);
            for line in glass::report(&g, &ui.glass) {
                println!("  glass: {line}");
            }
        }
        let (fw, fh) = frame_size(arg("--frame"));
        let mut f = Frame::new(fw, fh);
        screen::draw(&mut f, &g, &mut ui);
        tachyon::display::Display::from_env().apply(&mut f);
        std::fs::write(&path, f.to_html())?;
        std::fs::write(format!("{path}.txt"), f.to_text())?;
        println!("{}: {ticks} ticks at {per:.2} ms; wrote {path}", the_demo.map(|d| format!("Demo: {}", d.title())).unwrap_or_else(|| s.title()));
        for (l, _) in g.log.lines.iter().rev().take(25).collect::<Vec<_>>().into_iter().rev() {
            println!("  {l}");
        }
        return Ok(());
    }

    let mut app = App::new(seed);
    app.parallax = !flag("--flat");
    if let Some(d) = the_demo {
        app.start_demo(d);
    }
    tachyon::app::run(&mut app, 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tachyon::app::Game;

    /// The ship is shown in depth from the first, in a game, a demo and a course; and `P` is remembered in the next.
    #[test]
    fn games_begin_in_depth_and_then_as_you_last_left_it() {
        let depth = |app: &App| app.ui.as_ref().unwrap().view.parallax > 0.0;
        let mut app = App::new(1805);
        app.start(Scenario::Action);
        assert!(depth(&app));
        app.start_demo(Demo::Tack);
        assert!(depth(&app));
        app.start_course(COURSES[0]);
        assert!(depth(&app));
        app.on_key(KeyEvent::plain(Key::Char('P')));
        assert!(!depth(&app));
        app.start(Scenario::Action);
        assert!(!depth(&app), "off stays off");
        app.on_key(KeyEvent::plain(Key::Char('P')));
        app.start_demo(Demo::Tack);
        assert!(depth(&app));
    }

    /// `r` and `G` (LIF-08) give their orders whatever you are about, and are taken by nothing else.
    #[test]
    fn r_and_shift_g_reach_the_purser_in_every_mode_and_panel() {
        let mut app = App::new(1805);
        app.start_demo(Demo::Dinner);
        let press = |app: &mut App, c: char| {
            app.on_key(KeyEvent::plain(Key::Char(c)));
            let orders = &mut app.game.as_mut().unwrap().ships[0].orders;
            (orders.short_allowance, std::mem::take(&mut orders.mainbrace), app.ui.as_ref().unwrap().message.clone())
        };
        for mode in [Mode::Command, Mode::Walk, Mode::Look, Mode::Glass] {
            for n in '1'..='6' {
                let ui = app.ui.as_mut().unwrap();
                (ui.mode, ui.panel) = (mode, Panel::on_key(n).unwrap());
                let (short, _, said) = press(&mut app, 'r');
                assert!(short && said.starts_with("Two-thirds allowance"), "{mode:?}, panel {n}: {said}");
                let (short, splice, said) = press(&mut app, 'r');
                assert!(!short && !splice && said.starts_with("The full allowance again"), "{mode:?}, panel {n}: {said}");
                let (short, splice, said) = press(&mut app, 'G');
                assert!(!short && splice && said.starts_with("Splice the mainbrace"), "{mode:?}, panel {n}: {said}");
                assert_eq!(app.ui.as_ref().unwrap().mode, mode);
            }
        }
        // And the KEYS panel has them.
        assert!(screen::KEYS.iter().any(|k| k.0 == "r G"));
    }

    /// `v` and `V` (SAIL-08, SAIL-09) put her about, in every mode; not while your lieutenant has the deck.
    #[test]
    fn v_and_shift_v_put_her_about_in_every_mode() {
        for mode in [Mode::Command, Mode::Walk, Mode::Look, Mode::Glass] {
            for (key, way, said) in [('v', Way::Tack, "Ready about"), ('V', Way::Wear, "Wear ship")] {
                let mut app = App::new(1805);
                app.start_demo(Demo::Tack);
                app.ui.as_mut().unwrap().mode = mode;
                app.on_key(KeyEvent::plain(Key::Char(key)));
                let (ui, g) = (app.ui.as_ref().unwrap(), app.game.as_mut().unwrap());
                assert!(ui.message.starts_with(said) && ui.mode == mode, "{mode:?}: {}", ui.message);
                g.tick();
                assert_eq!(g.you().about.as_ref().map(|a| a.way), Some(way), "{mode:?}");
                demo::lieutenant(g, true);
                app.on_key(KeyEvent::plain(Key::Char(key)));
                assert!(app.ui.as_ref().unwrap().message.starts_with("Your lieutenant has the deck"));
            }
        }
        assert!(screen::KEYS.iter().any(|k| k.0 == "v V"));
    }

    /// The menu's "Tutorial" leads to the courses; one opens paused, with its lesson under the screen; what needs no
    /// time passes while it is paused; `q` leaves it, and a demo afterwards has no tutor.
    #[test]
    fn a_course_from_the_menu_opens_paused_and_a_demo_after_it_has_no_tutor() {
        let mut app = App::new(1805);
        let press = |app: &mut App, k: Key| {
            app.on_key(KeyEvent::plain(k));
        };
        press(&mut app, Key::Down);
        press(&mut app, Key::Enter);
        assert!(matches!(app.state, State::Tutorials));
        press(&mut app, Key::Down);
        press(&mut app, Key::Enter);
        assert!(matches!(app.state, State::Playing) && app.paused);
        assert_eq!(app.tutor.as_ref().map(|t| t.course), Some(Course::Duel));
        let began = app.game.as_ref().unwrap().time;
        app.tick();
        assert_eq!(app.game.as_ref().unwrap().time, began, "it waits for you");
        press(&mut app, Key::Char('t'));
        press(&mut app, Key::Tab);
        assert_eq!(app.tutor.as_ref().unwrap().at, 1);
        assert!(app.ui.as_ref().unwrap().lesson.as_ref().unwrap().starts_with("Lesson 2/7"));
        press(&mut app, Key::Esc);
        press(&mut app, Key::Char('q'));
        assert!(matches!(app.state, State::Menu));
        app.start_demo(Demo::Dinner);
        assert!(app.tutor.is_none() && app.ui.as_ref().unwrap().lesson.is_none());
    }

    /// TUT-07: a student who presses nothing but the keys a player has finishes every course.
    #[test]
    fn a_student_with_only_the_keys_finishes_every_course() {
        for (course, minutes) in [(Course::Squadron, 20.0), (Course::Duel, 20.0), (Course::Supplies, 30.0)] {
            for seed in [1805, 1806] {
                let mut app = App::new(seed);
                app.start_course(course);
                app.paused = false;
                let mut student = Student::default();
                for k in 0..(minutes * 60.0 / SECS) as u32 {
                    if app.tutor.as_ref().is_some_and(|t| t.finished()) {
                        break;
                    }
                    if k % 2 == 0 {
                        app.study(&mut student);
                    }
                    app.tick();
                }
                let (t, g) = (app.tutor.as_ref().unwrap(), app.game.as_ref().unwrap());
                let last: Vec<&str> = g.log.lines.iter().rev().take(12).map(|(l, _)| l.as_str()).collect();
                assert!(t.finished(), "{course:?}, seed {seed}: stuck at lesson {} ({:?}), game over: {:?}\n{}", t.at + 1, t.lesson().map(|l| l.key), g.over, last.join("\n"));
            }
        }
    }
}
