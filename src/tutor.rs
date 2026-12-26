//! The tutorial (TUT-01; the missions of `docs/legacy/22`): a course is a scene and a list of lessons. The tutor
//! says in the log what to do, hints once if you are long about it, and passes a lesson only when the ship's own
//! state, or what you have looked at, says it is done: nothing is scripted and nothing is taken on trust.
//!
//! Three of the five missions are here, by their legacy numbers: 2, a squadron (TUT-03); 3, ship against ship
//! (TUT-04); 5, stores and the state of your people (TUT-06). Mission 1 wants an anchor and a port (SEA-ANCH,
//! WLD-04) and mission 4 is still to come. [`Student`] works through each as a player would, by the keys (TUT-07).
//!
//! A course is played on a quiet day: a steady wind, no squalls and no fog.

use crate::ai;
use crate::data;
use crate::fog::Fog;
use crate::game::{Game, Scenario};
use crate::mess;
use crate::mood::Event;
use crate::screen::{Mode, Panel, Ui};
use crate::ship::{wrap, Fire, Ship};
use crate::stores::VICTUALS;
use crate::weather::{self, Weather};
use std::f32::consts::{FRAC_PI_2, PI};
use tachyon::prelude::{Key, Rgb};

/// Game seconds a lesson may take before the tutor gives a hint (the legacy 75).
pub const HINT_AFTER: f64 = 75.0;
/// Metres in a second for one knot.
const KNOT: f32 = 0.5144;

/// What the tutor says, by its colour in the log.
const TITLE: Rgb = Rgb(150, 220, 150);
const TELL: Rgb = Rgb(200, 214, 200);
const HINT: Rgb = Rgb(170, 170, 180);
const PRAISE: Rgb = Rgb(255, 230, 150);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Course {
    /// Mission 2: two consorts and the signal book.
    Squadron,
    /// Mission 3: your brig against an equal brig.
    Duel,
    /// Mission 5: short of provisions.
    Supplies,
}

pub const COURSES: [Course; 3] = [Course::Squadron, Course::Duel, Course::Supplies];

/// One thing to learn.
pub struct Lesson {
    pub key: &'static str,
    pub title: &'static str,
    /// What the tutor says when it opens.
    pub tell: &'static [&'static str],
    /// The same in a line, shown under the screen while it is open.
    pub task: &'static str,
    /// Said once if it is long in being done.
    pub hint: &'static str,
    /// Said when it is done.
    pub praise: &'static str,
    /// Has it been done? Asked of the game and of what you are looking at.
    pub done: fn(&Game, &Ui) -> bool,
}

impl Course {
    /// The word for it on the command line (`--tutorial duel`).
    pub fn key(self) -> &'static str {
        match self {
            Course::Squadron => "squadron",
            Course::Duel => "duel",
            Course::Supplies => "supplies",
        }
    }

    pub fn from_key(k: &str) -> Option<Course> {
        COURSES.iter().copied().find(|c| c.key() == k)
    }

    pub fn title(self) -> &'static str {
        match self {
            Course::Squadron => "Commanding a squadron",
            Course::Duel => "Ship against ship",
            Course::Supplies => "Stores and your people",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Course::Squadron => "A brig and two cutters, and no enemy. The signal book, a line of battle, a course for the whole force and sail by signal, with two captains who are not alike.",
            Course::Duel => "Your brig against an equal brig. Make her out in the glass, lay her on your beam, beat to quarters, name your mark, ask a gun captain, give the word and hurt her.",
            Course::Supplies => "Nine weeks out with a fortnight of provisions. Read the hold, put the people on two-thirds allowance, see how they take it, splice the mainbrace and feed them again.",
        }
    }

    pub fn lessons(self) -> &'static [Lesson] {
        match self {
            Course::Squadron => &SQUADRON,
            Course::Duel => &DUEL,
            Course::Supplies => &SUPPLIES,
        }
    }

    /// Said when the last lesson is done.
    pub fn closing(self) -> &'static str {
        match self {
            Course::Squadron => "That is a squadron: flags, judgement and waiting. Ship against ship is the next course (q for the menu).",
            Course::Duel => "That is a single ship's action: the approach, the position, the word and the iron. Stores and your people is the last course (q for the menu).",
            Course::Supplies => "That is the course. Try the demos, or a single action, next (q for the menu).",
        }
    }
}

// ------------------------------------------------------------------ mission 2: a squadron

static SQUADRON: [Lesson; 5] = [
    Lesson {
        key: "book",
        title: "The signal book",
        tell: &[
            "You have two consorts, cutters, each with a captain of her own who can neither hear you nor read your mind. The only way to tell them anything is the signal book.",
            "Press 4 for the SIGNALS panel: up and down choose a number, left and right to whom it is made, Enter makes it. The panel shows each captain's skill, wit, dash, caution and obedience: they are not alike, and it matters.",
            "Hoist anything at all to begin with. A hand must be sent to the flag locker, and it takes him a little while.",
        ],
        task: "Press 4, then Enter on any signal.",
        hint: "Press 4, then Enter on the number lit in the book.",
        praise: "Flying. Their lookouts must make it out and their captains read it, which takes the longer the further off they are.",
        done: |g, _| g.ships[0].hoists > 0,
    },
    Lesson {
        key: "line",
        title: "Form line of battle",
        tell: &[
            "A line of battle is not for show: it keeps every ship's broadside clear of her own friends.",
            "Make No. 2, form line of battle, to the squadron, and watch a consort take station astern of you.",
        ],
        task: "Make No. 2 to the squadron (4, down to No. 2, Enter).",
        hint: "Panel 4: No. 2, Form line of battle, made to the squadron, then Enter. If one reads it wrong, make it again.",
        praise: "She is taking her station. Each captain holds it as well as his seamanship and his obedience allow.",
        done: |g, _| consorts_keeping_station(g).next().is_some(),
    },
    Lesson {
        key: "station",
        title: "In her station",
        tell: &[
            "Hold your course and let her close. The first consort keeps about a cable astern of you, the second about two.",
            "Give her time: she is working up on you with all the canvas she has. Press . to run time faster.",
        ],
        task: "Hold your course until a consort is close astern (. for faster time).",
        hint: "Keep a steady course and watch her come up on the chart. A captain holds a signal only so long: if she has gone back to her own devices, make No. 2 again.",
        praise: "That is a line. Now the whole force moves as one.",
        done: |g, _| consorts_keeping_station(g).any(|i| range(g, i) < 420.0),
    },
    Lesson {
        key: "course",
        title: "A course for the force",
        tell: &[
            "Your consorts keep station on you, so your course is the squadron's course. Lay a new one.",
            "Alter course to south-east (D turns her thirty degrees, d five) and make all plain sail (w). Watch them follow you round.",
        ],
        task: "Steer south-east (d / D) under all plain sail (w).",
        hint: "D or d to turn to starboard until the strip says SE, then w until she has all plain sail. She takes a minute or two to come round and gather way.",
        praise: "Standing south-east with your squadron in your wake. That is a force under way.",
        done: |g, _| {
            let you = &g.ships[0];
            let southeast = 135f32.to_radians();
            let near = |h: f32| wrap(h - southeast).abs() <= 20f32.to_radians();
            you.orders.course.is_some_and(near) && near(you.craft.heading) && you.set >= 0.8 && you.craft.speed() >= 4.0 * KNOT
        },
    },
    Lesson {
        key: "all-sail",
        title: "Make all sail, by signal",
        tell: &[
            "A signal can tell them to do what you have just done. Make No. 3, make all sail, to the squadron.",
            "A dull or wilful captain may be slow about it, or read another number altogether. Obedience is a figure on the panel, not a certainty.",
        ],
        task: "Make No. 3 to the squadron.",
        hint: "Panel 4: No. 3, Make all sail, made to the squadron, then Enter. If one reads it wrong, make it again.",
        praise: "The whole force under all plain sail. You have commanded a squadron with flags and nothing else.",
        done: |g, _| consorts(g).next().is_some() && consorts(g).all(|i| g.ships[i].made_out.contains(&(0, 3)) && g.ships[i].set >= 0.7),
    },
];

/// Your consorts still afloat and in your colours.
fn consorts(g: &Game) -> impl Iterator<Item = usize> + '_ {
    let afloat = |i: usize| g.ships[i].craft.state != tachyon::craft::Floating::Foundered;
    (1..g.ships.len()).filter(move |&i| g.ships[i].faction == g.ships[0].faction && !g.ships[i].struck && afloat(i))
}

/// Those of them whose captains are keeping station.
fn consorts_keeping_station(g: &Game) -> impl Iterator<Item = usize> + '_ {
    consorts(g).filter(|&i| g.captains[i].as_ref().is_some_and(|c| matches!(c.mission, ai::Mission::Station(..))))
}

/// From your ship to where you have ship `i` (where she is while she is in sight): east and south, in metres.
fn towards(g: &Game, i: usize) -> Option<(f32, f32)> {
    let you = &g.ships[0].craft;
    g.place_of(i).map(|(x, y)| (x - you.x, y - you.y))
}

/// How far off ship `i` is (m); further than anything if you have never seen her.
fn range(g: &Game, i: usize) -> f32 {
    towards(g, i).map_or(f32::INFINITY, |(dx, dy)| dx.hypot(dy))
}

/// Her compass bearing from you (radians).
fn bearing(g: &Game, i: usize) -> f32 {
    towards(g, i).map_or(0.0, |(dx, dy)| dx.atan2(-dy))
}

// ------------------------------------------------------------------ mission 3: ship against ship

/// The enemy of the duel.
const FOE: usize = 1;

static DUEL: [Lesson; 7] = [
    Lesson {
        key: "sight",
        title: "Know what you are looking at",
        tell: &[
            "A sail to the eastward. Before anything else, find out what she is.",
            "Press t to take up the glass, then Tab to hold the nearest ship in it. Left and right sweep, up and down tilt, and t or Esc puts it down.",
        ],
        task: "Press t, then Tab to hold her in the glass.",
        hint: "t raises the glass; Tab takes her into it. (T looks by eye, which will not do.)",
        praise: "A brig, not one of ours, and much your own force. This will be a fair fight.",
        done: |_, ui| ui.mode == Mode::Glass && ui.glass.glass && ui.glass.hold == Some(FOE),
    },
    Lesson {
        key: "approach",
        title: "Lay her abeam",
        tell: &[
            "Your guns point out of her sides: nothing fires ahead, so a bow-on approach is a ship that cannot hurt anybody.",
            "Con her round until the enemy is on your beam (the chart draws your beam lines), and close to within four cables as you do it. a and d turn her five degrees, A and D thirty, w makes sail.",
        ],
        task: "Bring her on your beam within four cables (a d A D, w).",
        hint: "Make sail (w) and close her, then turn until she lies square off your side, not ahead or astern.",
        praise: "She is abeam and within range. That is the position the whole approach is for.",
        done: |g, _| {
            let off_the_beam = (wrap(bearing(g, FOE) - g.ships[0].craft.heading).abs() - FRAC_PI_2).abs();
            off_the_beam <= 28f32.to_radians() && range(g, FOE) < 800.0
        },
    },
    Lesson {
        key: "quarters",
        title: "Beat to quarters",
        tell: &[
            "Press b. The drums beat and the people run to their stations. Nothing can be done with a gun until it is done.",
            "It takes a minute or two in a well-worked ship.",
        ],
        task: "Press b to beat to quarters.",
        hint: "b beats to quarters; CREW (2) shows them running to their stations.",
        praise: "Cleared for action, and men at the guns.",
        done: |g, _| g.ships[0].orders.quarters && guns_manned(&g.ships[0]) >= 2,
    },
    Lesson {
        key: "mark",
        title: "Tell the guns what to fire at",
        tell: &[
            "Press n to name her your mark. The word goes along the deck, and each gun captain takes it in in his own time: six seconds for a sharp one, half a minute for a dull one.",
            "Until he has, his gun keeps its old lay.",
        ],
        task: "Press n to name your mark.",
        hint: "n names the next enemy in sight.",
        praise: "The word is passed. Quoins under the breeches, handspikes to train.",
        done: |g, _| g.ships[0].orders.target == Some(FOE),
    },
    Lesson {
        key: "estimate",
        title: "Ask a gun captain what he thinks",
        tell: &[
            "With a man at a loaded gun that bears, you can ask him where his shot would fall: press p.",
            "The chart shows his track and the splash, and the log his words. It is his opinion, not the truth: a green crew's is honestly vague.",
        ],
        task: "Press p to ask where his shot would fall.",
        hint: "p wants her at quarters, the mark named and a gun that bears, loaded and laid. Keep her on your beam and give them half a minute.",
        praise: "That is what he believes. Whether he is right is another matter.",
        done: |_, ui| ui.preview.is_some(),
    },
    Lesson {
        key: "fire",
        title: "Give the word",
        tell: &[
            "] fires the starboard broadside, [ the larboard. The guns go off in a ripple down her side, not all together.",
            "Fire on the side she lies on, and watch the fall of shot in the log.",
        ],
        task: "] starboard broadside, [ larboard.",
        hint: "] for the starboard side, [ for the larboard: whichever side she is on.",
        praise: "Well fired. Each gun must now be sponged, loaded, run out and laid again before it will speak.",
        done: |g, _| fired(&g.ships[0]) >= 1,
    },
    Lesson {
        key: "hurt",
        title: "Hurt her",
        tell: &[
            "Keep her on your beam and keep the guns served. f gives them leave to fire as they bear, which is what you want in a close action.",
            "Go on until you see her hurt.",
        ],
        task: "f: fire as they bear. Keep her on your beam.",
        hint: "f for fire as they bear, and hold your place on her beam.",
        praise: "Your shot has told.",
        done: |g, _| g.in_sight(FOE) && ai::hurt(&g.ships[FOE]) > 0.0 || fired(&g.ships[0]) >= 12,
    },
];

/// Guns of hers with two or more of their crew at their places.
fn guns_manned(s: &Ship) -> usize {
    let at_it = |g: usize| s.people.iter().filter(|p| p.gun.is_some_and(|(gg, _)| gg == g) && s.able(p) && s.pos_of(p).is_some_and(|at| s.layout.guns[g].crew.contains(&at))).count();
    (0..s.guns.len()).filter(|&g| at_it(g) >= 2).count()
}

/// Rounds her guns have fired.
fn fired(s: &Ship) -> u32 {
    s.guns.iter().map(|g| g.fired).sum()
}

// ------------------------------------------------------------------ mission 5: stores and the people

/// The days of provisions she begins with, at the full allowance.
pub const PROVISIONED: f32 = 14.0;

static SUPPLIES: [Lesson; 5] = [
    Lesson {
        key: "stores",
        title: "What is in the hold",
        tell: &[
            "Nine weeks out, no port within reach, and the provisions run low: a fortnight of them. SHIP (5) gives what is in the hold and for how many days; CREW (2), the men.",
            "Put them on two-thirds allowance: press r. The stores go half as far again, and the men will mind it. Dinner is at noon: give the word before it is piped.",
        ],
        task: "Press r: two-thirds allowance.",
        hint: "r puts them on short allowance, and r takes them off it again.",
        praise: "Short allowance it is. The purser is content and nobody else is.",
        done: |g, _| g.ships[0].orders.short_allowance,
    },
    Lesson {
        key: "stretch",
        title: "Stretching the stores",
        tell: &[
            "Look at SHIP (5): the days of provisions have gone up by half. That is the whole of it: hunger now against starvation later.",
            "Twenty days or more, and she can make a passage.",
        ],
        task: "Press 5 and see the days go up.",
        hint: "5 is the SHIP panel. If the short allowance is off, press r again.",
        praise: "Three weeks in hand. That is a passage you can make.",
        done: |g, ui| ui.panel == Panel::Ship && mess::lasts(&g.ships[0]) >= 20.0,
    },
    Lesson {
        key: "mind",
        title: "The men mind it",
        tell: &[
            "At noon hands are piped to dinner, by watches, at two thirds. A man served short is vexed until a proper meal makes it good: watch their temper in CREW (2), and the ship's morale in SHIP (5).",
            "If noon is some way off, press . to run time faster.",
        ],
        task: "Wait for dinner at noon, and look at CREW (2) (. for faster time).",
        hint: "Nothing to press but . for faster time (r again, if you have taken them off it). If dinner was piped before you gave the word, they will feel it at supper.",
        praise: "That is what a ship on short commons looks like: a man's sheet in CREW says why he is vexed.",
        done: |g, _| vexed(&g.ships[0]) >= 3,
    },
    Lesson {
        key: "mainbrace",
        title: "What a captain can do about it",
        tell: &[
            "You cannot conjure beef out of the sea. You can give them a drink, and be seen to do it.",
            "Press G: splice the mainbrace, half a pint of rum a man over and above, out of the rum in the hold. Once an hour at the most.",
        ],
        task: "Press G: splice the mainbrace.",
        hint: "G splices the mainbrace. There must be rum in the hold, and no boarding to be done.",
        praise: "A cheer, and a different ship's company. It will not last, and you cannot do it every hour.",
        done: |g, _| g.ships[0].mess.spliced.is_some(),
    },
    Lesson {
        key: "full",
        title: "And when you can, feed them",
        tell: &[
            "Short allowance is a thing you do because you must, not because it is clever. The day you can give them a full ration, give it.",
            "Press r again to take them off it.",
        ],
        task: "Press r: the full allowance again.",
        hint: "r again takes them off short allowance.",
        praise: "The full allowance. Her stores and her people are as much your command as her guns.",
        done: |g, _| !g.ships[0].orders.short_allowance,
    },
];

/// How many of her people are angry at short commons.
fn vexed(s: &Ship) -> usize {
    s.people.iter().filter(|p| s.able(p) && p.mood.told(&p.character()).iter().any(|t| t.event == Some(Event::ShortCommons))).count()
}

// ------------------------------------------------------------------ the tutor

/// Where a course has got to.
#[derive(Clone, Debug)]
pub struct Tutor {
    pub course: Course,
    /// The lesson open (by its place in the course; past the last once the course is done).
    pub at: usize,
    /// When it was opened (game time): none before the first is said.
    since: Option<f64>,
    hinted: bool,
}

impl Tutor {
    pub fn new(course: Course) -> Tutor {
        Tutor { course, at: 0, since: None, hinted: false }
    }

    /// The lesson open: none once the course is done.
    pub fn lesson(&self) -> Option<&'static Lesson> {
        self.course.lessons().get(self.at)
    }

    pub fn finished(&self) -> bool {
        self.lesson().is_none()
    }

    /// Look at how things stand: open the lesson if it is not open; if it is done, say so and open the next; if
    /// it has been long about, hint. To be asked after every tick and every key.
    pub fn check(&mut self, g: &mut Game, ui: &Ui) {
        let Some(lesson) = self.lesson() else { return };
        let Some(since) = self.since else {
            self.open(g);
            return;
        };
        if (lesson.done)(g, ui) {
            g.say(lesson.praise, PRAISE);
            self.at += 1;
            match self.lesson() {
                Some(_) => self.open(g),
                None => g.say(self.course.closing(), PRAISE),
            }
        } else if !self.hinted && g.time - since >= HINT_AFTER {
            self.hinted = true;
            g.say(format!("({})", lesson.hint), HINT);
        }
    }

    fn open(&mut self, g: &mut Game) {
        let Some(lesson) = self.lesson() else { return };
        g.say(format!("Lesson {} of {}: {}.", self.at + 1, self.course.lessons().len(), lesson.title), TITLE);
        for line in lesson.tell {
            g.say(*line, TELL);
        }
        (self.since, self.hinted) = (Some(g.time), false);
    }

    /// The line under the screen: where you are and what to do now.
    pub fn line(&self) -> String {
        match self.lesson() {
            Some(l) => format!("Lesson {}/{}, {}: {}", self.at + 1, self.course.lessons().len(), l.title, l.task),
            None => format!("{}: the course is done. q for the menu.", self.course.title()),
        }
    }
}

// ------------------------------------------------------------------ the scenes

/// Put a ship under way at a place, head and canvas as given, going as fast as `knots`.
fn under_way(s: &mut Ship, x: f32, y: f32, heading: f32, sail: f32, knots: f32) {
    (s.craft.x, s.craft.y, s.craft.heading) = (x, y, heading);
    let (ahead, _) = s.craft.axes();
    (s.craft.vx, s.craft.vy) = (knots * KNOT * ahead.0, knots * KNOT * ahead.1);
    (s.orders.course, s.orders.sail, s.set) = (Some(heading), sail, sail);
}

/// Leave her no more than `days` of any victual, at the full allowance.
fn victual_for(s: &mut Ship, days: f32) {
    let mouths = mess::mouths(s) as f32;
    for g in VICTUALS {
        let over = s.stores.left(g) - days * g.ware().a_day() * mouths;
        if over > 0.0 {
            s.stores.draw(&mut s.craft.scene.things, g, over);
        }
    }
}

/// A course set up, its first lesson said.
pub fn setup(c: Course, seed: u64) -> (Game, Ui, Tutor) {
    let classes = data::load_all();
    let brig = classes.iter().position(|k| k.key == "brig_14").unwrap_or(0);
    let class = |key: &str| classes.iter().find(|k| k.key == key).unwrap_or(&classes[brig]).clone();
    // The hour, the wind (degrees it blows from, knots).
    let (hour, from, knots) = match c {
        Course::Squadron => (9.0, 20.0f32, 11.0),
        Course::Duel => (10.0, 0.0, 10.0),
        Course::Supplies => (11.0 + 57.0 / 60.0, 200.0, 9.0),
    };
    let mut g = Game::new_at(Scenario::FreeSailing(brig), seed, hour);
    let wind = weather::vector(from.to_radians(), knots * KNOT);
    g.weather = Weather::steady(wind, g.time);
    g.wind = wind;
    g.sea.settle(wind);
    g.fog = Fog::dry(seed, g.time);
    let (x, y) = (2800.0, 5600.0);
    let east = FRAC_PI_2;
    let mut ui = Ui::new(&g);
    match c {
        Course::Squadron => {
            under_way(&mut g.ships[0], x, y, east, 0.5, 4.0);
            // The legacy two: one steady, then a fire-eater who obeys ill. They begin astern and well out on either
            // hand (x grows east, y south): cruising until signalled they are the faster, and must not run you down.
            for (k, (dx, dy), [skill, wit, discipline, dash]) in [(0, (-550.0, -280.0), [0.7, 0.75, 0.9, 0.3]), (1, (-850.0, 280.0), [0.45, 0.4, 0.45, 0.8])] {
                g.add_ship(&class("cutter_8"), 0, x + dx, y + dy, east, false);
                let i = k + 1;
                under_way(&mut g.ships[i], x + dx, y + dy, east, 0.5, 4.0);
                if let Some(cap) = g.captains[i].as_mut() {
                    (cap.skill, cap.wit, cap.discipline, cap.aggression) = (skill, wit, discipline, dash);
                }
            }
            g.say(format!("In company: the {} and the {}. Signal them from the SIGNALS panel (4).", g.ships[1].name, g.ships[2].name), Rgb(236, 222, 180));
        }
        Course::Duel => {
            under_way(&mut g.ships[0], x, y, 80f32.to_radians(), 0.5, 4.5);
            g.add_ship(&class("brig_14"), 1, x + 1500.0, y - 250.0, 260f32.to_radians(), false);
            under_way(&mut g.ships[FOE], x + 1500.0, y - 250.0, 260f32.to_radians(), 0.5, 4.0);
            if let Some(cap) = g.captains[FOE].as_mut() {
                (cap.skill, cap.wit, cap.aggression, cap.caution) = (0.55, 0.6, 0.6, 0.45);
            }
        }
        Course::Supplies => {
            under_way(&mut g.ships[0], x, y, 280f32.to_radians(), 0.45, 4.0);
            victual_for(&mut g.ships[0], PROVISIONED);
        }
    }
    g.look_out();
    let mut tutor = Tutor::new(c);
    g.say(format!("TUTORIAL: {}. The clock is stopped: read, then press space (space stops it again when you like). Each lesson passes when you have done it, and a hint comes if you are long about it.", c.title()), TITLE);
    tutor.check(&mut g, &ui);
    ui.lesson = Some(tutor.line());
    (g, ui, tutor)
}

// ------------------------------------------------------------------ the scripted student

/// A student who does each lesson as a player would, by the keys (TUT-07): the proof that every lesson can be
/// passed. Ask him for his keys now and then and press them.
#[derive(Clone, Debug, Default)]
pub struct Student {
    /// The signal he last made, and when (game time).
    made: Option<(u8, f64)>,
}

/// Seconds the student waits before he makes a signal again that has not told.
const AGAIN: f64 = 90.0;

/// The key that brings her head nearer a course (radians), if it is not near enough.
fn helm(g: &Game, to: f32) -> Option<Key> {
    let you = &g.ships[0];
    let off = wrap(to - you.orders.course.unwrap_or(you.craft.heading)).to_degrees();
    match off {
        o if o >= 27.5 => Some(Key::Char('D')),
        o if o > 2.5 => Some(Key::Char('d')),
        o if o <= -27.5 => Some(Key::Char('A')),
        o if o < -2.5 => Some(Key::Char('a')),
        _ => None,
    }
}

/// The course that puts ship `FOE` on her beam: of the two, the one that lies further from the wind's eye.
fn beam_course(g: &Game) -> f32 {
    let from_wind = g.wind.0.atan2(-g.wind.1) + PI;
    let b = bearing(g, FOE);
    let (port, starboard) = (b + FRAC_PI_2, b - FRAC_PI_2);
    if wrap(port - from_wind).abs() >= wrap(starboard - from_wind).abs() { port } else { starboard }
}

impl Student {
    /// The keys he would press now.
    pub fn keys(&mut self, g: &Game, ui: &Ui, t: &Tutor) -> Vec<Key> {
        let Some(lesson) = t.lesson() else { return Vec::new() };
        let you = &g.ships[0];
        let key = lesson.key;
        // The glass down, unless it is the glass he wants.
        if ui.mode == Mode::Glass && key != "sight" {
            return vec![Key::Esc];
        }
        match t.course {
            Course::Squadron => match key {
                "book" => self.signal(g, ui, 4),
                "line" => self.signal(g, ui, 2),
                // The signal only holds a captain so long.
                "station" if consorts_keeping_station(g).next().is_none() => self.signal(g, ui, 2),
                "course" => match helm(g, 135f32.to_radians()) {
                    Some(k) => vec![k],
                    None if you.orders.sail < 1.0 => vec![Key::Char('w')],
                    None => Vec::new(),
                },
                "all-sail" => self.signal(g, ui, 3),
                _ => Vec::new(),
            },
            Course::Duel => match key {
                "sight" if ui.mode != Mode::Glass => vec![Key::Char('t')],
                "sight" if ui.glass.hold != Some(FOE) => vec![Key::Tab],
                "sight" => Vec::new(),
                _ => {
                    let mut keys = Vec::new();
                    // Close her under all plain sail, then turn her broadside on and keep it there.
                    if you.orders.sail < 1.0 && range(g, FOE) > 700.0 {
                        keys.push(Key::Char('w'));
                    } else if you.orders.sail > 0.5 && range(g, FOE) <= 500.0 {
                        keys.push(Key::Char('s'));
                    }
                    let course = if range(g, FOE) > 900.0 { bearing(g, FOE) } else { beam_course(g) };
                    keys.extend(helm(g, course));
                    match key {
                        "quarters" if !you.orders.quarters => keys.push(Key::Char('b')),
                        "mark" if you.orders.target != Some(FOE) => keys.push(Key::Char('n')),
                        "estimate" if (g.time / 5.0).fract() < 0.2 => keys.push(Key::Char('p')),
                        "fire" => {
                            let starboard = wrap(bearing(g, FOE) - you.craft.heading) > 0.0;
                            keys.push(Key::Char(if starboard { ']' } else { '[' }));
                        }
                        "hurt" if you.orders.fire != Fire::AtWill => keys.push(Key::Char('f')),
                        _ => {}
                    }
                    keys
                }
            },
            Course::Supplies => match key {
                "stores" if !you.orders.short_allowance => vec![Key::Char('r')],
                "stretch" if ui.panel != Panel::Ship => vec![Key::Char('5')],
                "mind" if ui.panel != Panel::Crew => vec![Key::Char('2')],
                "mainbrace" if !you.orders.mainbrace && you.mess.spliced.is_none() => vec![Key::Char('G')],
                "full" if you.orders.short_allowance => vec![Key::Char('r')],
                _ => Vec::new(),
            },
        }
    }

    /// The keys that make signal `number` to the squadron, if it is not on its way already.
    fn signal(&mut self, g: &Game, ui: &Ui, number: u8) -> Vec<Key> {
        let you = &g.ships[0];
        let flying = you.flying.as_ref().is_some_and(|f| f.request.number == number);
        let asked = you.hoisting.as_ref().is_some_and(|h| h.request.number == number) || you.orders.signal.is_some();
        if flying || asked || self.made.is_some_and(|(n, at)| n == number && g.time - at < AGAIN) {
            return Vec::new();
        }
        if ui.panel != Panel::Signals {
            return vec![Key::Char('4')];
        }
        if ui.sig + 1 != number as usize {
            let down = (number as usize + 11 - ui.sig) % 12;
            return vec![Key::Down; down];
        }
        self.made = Some((number, g.time));
        vec![Key::Enter]
    }
}
