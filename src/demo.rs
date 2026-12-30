//! Demos: the scenarios set up so something worth seeing happens at once, with
//! a few lines in the log saying what to look at. Started from the menu
//! ("Demos") or the command line (`--demo combat`); the launcher `.bat` files in
//! a portable copy call the latter.
//!
//! Nothing here is a new mechanic: a demo is a scenario, some orders already
//! given, a panel or a mode chosen, and, where you would only be watching, your
//! first lieutenant in command (`L` takes the deck back).

use crate::ai::Captain;
use crate::crew::Role;
use crate::game::{Game, Scenario};
use crate::glass::{self, Glass};
use crate::screen::{Mode, Panel, Ui};
use crate::ship::Fire;
use crate::signals::{Addressee, Request};
use crate::weather::{self, Weather};
use tachyon::prelude::Rgb;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Demo {
    /// Two frigates engage: the drill, laying, the fall of shot, damage.
    Combat,
    /// Two brigs fouled rail to rail: boarders away, hand-to-hand, the turn-out bill.
    Boarding,
    /// Two 74s: three levels of guns fought by six hundred men.
    Line,
    /// A frigate on passage: the watches, the quarter bill, every man's sheet.
    Crew,
    /// Your sloop and two brigs against two brigs: command by signal.
    Squadron,
    /// A sloop sights a brig and a cutter: the glass.
    Glass,
    /// A bank comes down the wind on your sloop, the brig in company and the frigate that wants you both.
    Fog,
    /// Your sloop chases a brig under all plain sail, and a squall comes down on the two of you.
    Squall,
    /// A brig on passage at noon: her people go to dinner, out of the casks in her hold.
    Dinner,
    /// A frigate on passage seen with depth: the parallax view, her masts and sails over the deck.
    Parallax,
    /// Your sloop by the wind: tack her, wear her, and see her miss stays.
    Tack,
    /// Your sloop leads two brigs in line ahead: tack them in succession, wear them together, by signal.
    Company,
}

pub const DEMOS: [Demo; 12] = [Demo::Combat, Demo::Boarding, Demo::Line, Demo::Crew, Demo::Squadron, Demo::Glass, Demo::Fog, Demo::Squall, Demo::Dinner, Demo::Parallax, Demo::Tack, Demo::Company];

impl Demo {
    /// The word for it on the command line (`--demo combat`).
    pub fn key(self) -> &'static str {
        match self {
            Demo::Combat => "combat",
            Demo::Boarding => "boarding",
            Demo::Line => "line",
            Demo::Crew => "crew",
            Demo::Squadron => "squadron",
            Demo::Glass => "glass",
            Demo::Fog => "fog",
            Demo::Squall => "squall",
            Demo::Dinner => "dinner",
            Demo::Parallax => "parallax",
            Demo::Tack => "tack",
            Demo::Company => "company",
        }
    }

    pub fn from_key(k: &str) -> Option<Demo> {
        DEMOS.iter().copied().find(|d| d.key() == k)
    }

    pub fn title(self) -> &'static str {
        match self {
            Demo::Combat => "Combat: a frigate duel",
            Demo::Boarding => "Combat: boarding",
            Demo::Line => "Combat: 74 against 74",
            Demo::Crew => "The ship and her people",
            Demo::Squadron => "Commanding a squadron",
            Demo::Glass => "The glass",
            Demo::Fog => "Fog",
            Demo::Squall => "A squall",
            Demo::Dinner => "Dinner at noon",
            Demo::Parallax => "Masts and sails: depth",
            Demo::Tack => "Going about: tack and wear",
            Demo::Company => "A line of ships goes about by signal",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Demo::Combat => "Two 38-gun frigates. You are at quarters, the mark named and the guns firing as they bear; your first lieutenant has the deck (L to take it).",
            Demo::Boarding => "Two brigs, fouled rail to rail. Your boarders are away: cutlass, pike and pistol, the enemy's bill turning out, until one deck is lost.",
            Demo::Line => "A 74 against a 74, at quarters. Look below (PgDn) at the lower gundeck, its crews working the drill out of sight of the sea.",
            Demo::Crew => "A frigate on passage at 11:57, the larboard watch below in their hammocks. At noon eight bells are struck, the watch changes, and the one that comes off goes to its dinner; beat to quarters (b) and watch the bill.",
            Demo::Squadron => "Your sloop and two brigs against two brigs. The SIGNALS panel is open: make No. 2 (form line), then No. 1 (engage).",
            Demo::Glass => "Your sloop sights a brig and a cutter. The glass is up and held on the brig: Tab for the next ship, arrows to sweep, Esc to put it down.",
            Demo::Fog => "A fog bank rolls down on your sloop. It has just taken the brig in company, who cannot read your signal; a frigate is coming down on you, and loses you in it.",
            Demo::Squall => "Your sloop chases a brig, both under all plain sail, and a squall is coming down the wind on you. Take in sail in time, or hold on as she does and see what carries away.",
            Demo::Dinner => "A brig on passage, a minute and a half before noon. The half-hour glass is turned, eight bells are struck, and hands go to dinner by watches: the tables are slung between decks, and every man's beef, biscuit and grog comes out of a cask in the hold. Splice the mainbrace (G), or put them on short allowance (r).",
            Demo::Parallax => "A frigate on passage, seen with depth: her masts run up from the deck, the yards and sails stand over it and swell with height, and slide past as you walk. P puts the flat plan back.",
            Demo::Tack => "Your sloop is by the wind. Press v: the hands run to the braces, the helm goes down, and the yards swing round as her bow goes through the wind, if she has way enough. V wears her instead, by the stern.",
            Demo::Company => "Your sloop leads two brigs in line ahead, by the wind. Make No. 5 (Enter) and tack her (v): each brig tacks in her turn, about where you did, and the line comes out on the other tack. No. 6 wears them all together.",
        }
    }

    /// What to look at, said in the log as the demo begins.
    pub fn look_at(self) -> &'static [&'static str] {
        match self {
            Demo::Combat => &[
                "DEMO. Your first lieutenant has the deck and fights her (L: you take it).",
                "Look at: the gun crews on the ship pane working the nine-step drill (ORDERS, 3: each gun's step).",
                "Look at: CREW (2): the list says who is afraid. up/down picks a man: his sheet has what he feels, why, and how long it will last him. The brave take it better than the timid.",
                "Look at: when a man is hit (the log names him), his friend's sheet, and a messmate's: they are the sadder for it, at once if they saw it, or when word reaches them.",
                "Look at: SHIP (5): morale, yours and hers: how many are in good spirits and how many in low, and what is on their minds. When hers have lost heart her captain breaks off, and the log says so.",
                "Look at: the chart, her line of fire (+) and the fall of shot called in the log (over, short, to the left).",
                "Look at: the strip under the chart: the wind drifts and gusts (a puff, a lull) and now and then comes round; the log says when.",
                "Try: p asks a gun captain where his shot would fall; t takes up the glass, Tab holds her; space pauses; . faster.",
            ],
            Demo::Boarding => &[
                "DEMO. You are fouled with the enemy brig and your boarders are away (B calls them back); hers come too.",
                "Look at: the ship pane, your men crossing at the rail and the fight on her deck; her bill turning out to repel.",
                "Look at: CREW (2): who is across, who is hurt; the log names the fallen, who broke and ran, the worst wounds. In some minutes those who have lost a friend or a messmate are grieving, and their sheets say for whom.",
                "When a deck is lost her captain strikes, and the game ends. Your lieutenant has the deck if she cuts free (L). Space pauses; , slower.",
            ],
            Demo::Line => &[
                "DEMO. Your first lieutenant has the deck (L: you take it). The view is the lower gundeck: PgUp/PgDn change level.",
                "Look at: the gun crews below working by lantern; men hurt by splinters; dismounted guns (ORDERS, 3).",
                "Try: t for the glass; 5 for both ships' state (water in her, guns, men, and their morale); . for faster time.",
            ],
            Demo::Crew => &[
                "DEMO. A frigate on passage. The CREW panel (2) lists every man: role, state, fifteen skills (0-9).",
                "Look at: up/down picks a man; his sheet shows what he feels and why (nothing much, until he has had his dinner), his watch, gun, mess, friend, grudges, temper and pulse. Enter finds him aboard.",
                "Look at: the strip under the chart, its second row: which watch it is and who has the deck, the bells last struck, and the half-hour glass running out.",
                "At noon (12:00) the glass is turned, eight bells are struck and the watch changes: the watch below turns out of the hammocks and the other goes below to its dinner (PgDn: the gundeck).",
                "Try: b beats to quarters and every man runs to his station; PgUp/PgDn levels; l to look at anything; m to walk the decks as the captain.",
            ],
            Demo::Squadron => &[
                "DEMO. The SIGNALS panel (4) is open. up/down chooses a signal, left/right to whom, Enter makes it.",
                "Try: No. 2 (form line) to the squadron, then No. 1 (engage); No. 8 asks a ship to report her damage, and No. 12 (well done) puts heart into her people: a captain whose people have lost heart (SHIP, 5) breaks off.",
                "Look at: a hand bends the flags on (8-20 s), each consort's lookout reads them by range (log), and her captain acts by his discipline.",
                "Try: b to beat to quarters, n to name a mark, f to fire as they bear; L lets your lieutenant fight your own ship.",
            ],
            Demo::Glass => &[
                "DEMO. The glass is up and held on the brig. Arrows sweep and tilt; + and - the field; f dead ahead.",
                "Look at: hull, masts and canvas; she drops below the horizon by range; the report says what she is, her bearing in points and range.",
                "Try: Tab holds the next ship; T looks by eye (70 deg); Esc puts the glass down and the chart shows where it was pointed.",
            ],
            Demo::Fog => &[
                "DEMO. A fog bank (grey on the chart) is rolling down the wind on you. It has the brig in company already: the ? is where she was last seen.",
                "Look at: SIGNALS (4): your No. 7 is going up to her, and she cannot make it out for the fog. The strip and the log say how far you see.",
                "Look at: in a minute or two it closes round you, and the frigate loses you too: guns fall quiet, and she steers for where you should be.",
                "Try: once it hides you, turn away (D five times, to SW by W): hold on and she finds you close aboard. t looks at the bank through the glass.",
            ],
            Demo::Squall => &[
                "DEMO. You are chasing a brig, both under all plain sail. You are looking to windward by eye: that dark cloud, with rain under it, is a squall.",
                "Look at: t takes the glass to it: the white water at its foot tells how hard it blows in there. The strip says when it will be here. Esc puts the glass down.",
                "Try: take in sail before it strikes (s three times, to topsails) and she stands up to it. Or hold on, as the brig does, and see what carries away.",
                "Look at: when it has gone by, the brig ahead (Tab in the glass): her captain held on. Make sail again (w three times), steer for her (a, d), and you will come up with her.",
            ],
            Demo::Dinner => &[
                "DEMO. A brig on passage. You are looking at her orlop, the deck under the open one, where her people sleep and mess. At noon hands are piped to dinner.",
                "Look at: the strip under the chart, its second row. The half-hour glass has a minute and a half to run. When it is out the quartermaster turns it, a boy strikes eight bells, two by two, and the watch changes. (PgUp for the deck: the glass is the 8 before the wheel, the bell the A abaft the foremast.)",
                "Look at: the tables are slung and the watch below sits down to them by messes, the officers aft in the cabin. PgUp: the other watch has the deck. At half past twelve they change over.",
                "Look at: SHIP (5) has what is in the hold and for how many days. PgDn twice shows the casks, and once more the rum, right aft: l and the arrows look into one, and say what is left in it. CREW (2) has every man's hunger and thirst, how much he wants a drink, when he last ate, and how content his dinner and his grog have left him.",
                "Try: G splices the mainbrace. A tub of grog (an amber U) is set by the mainmast (PgUp) and the messes come to it in turn for half a pint of rum a man; watch the CREW list turn content, and the rum in the hold go down by a day.",
                "Try: r, before noon, puts them on two-thirds allowance. The stores last half as long again (SHIP); but once they have dined on it most of them are vexed, and the hot-tempered angry (CREW). r again for the full allowance.",
                "Try: b in the middle of dinner. The tables are struck down, every man runs to his station, and dinner waits until you stand down (b again). Press . to speed time up.",
            ],
            Demo::Parallax => &[
                "DEMO. The ship pane has depth (P puts the flat plan back): masts run up from the deck, the tops and yards stand over it, sails belly to leeward, and what is higher is drawn further out.",
                "Look at: click anything, or l and the arrows: the LOG names what is drawn there, a sail, a yard or a man under them.",
                "Try: s once, to fighting sail: her courses are furled on their yards (w sets them again). b beats to quarters.",
                "Try: m walks her decks as the captain: the masts and sails slide past. PgDn goes below, where the deck overhead cuts them away.",
            ],
            Demo::Tack => &[
                "DEMO. Your sloop is by the wind under all plain sail, as near it as she will lie. To get any further to windward she has to go about. Press v.",
                "Look at: the hands run to the braces; the first row of the strip says how far she has got, and the LOG gives each word as it is given. At \"Mainsail haul!\" the after yards swing round (masts and yards are drawn: P puts them away), and at \"Let go and haul!\" the head yards. ORDERS (3) counts the hands, and says before you begin whether she is likely to stay.",
                "Try: s three times, for topsails alone. Give her two minutes to lose her way, and press v again: she has not enough of it for this sea, and misses stays, or hangs in irons until they box her off.",
                "Try: V wears her: by the stern, the long way round. It does not fail, and costs her a cable to leeward (some 200 m), where a tack costs a quarter of that.",
                "Try: D until her course is on the other tack: your officers call the hands themselves, and choose the way. Press . to speed time up.",
            ],
            Demo::Company => &[
                "DEMO. You lead two brigs in line ahead, a cable apart, by the wind. The SIGNALS panel (4) is open at No. 5, tack in succession.",
                "Try: Enter makes it. When both have answered (this log says so) press v. You go about, and each brig stands on to about where you did and goes about there in her turn. Press . to speed time up.",
                "Look at: the chart, and the panel, which says what each captain is about. He keeps clear of a ship lying in stays ahead of him, so he tacks a little further on than you. One who misses stays wears instead.",
                "Try: when the line is on the other tack, No. 6, wear together (down, Enter). They all bear up the moment the flags come down, and this log says when: press V then, to go with them. The brigs are then ahead of you, and No. 2 forms the line on you again.",
                "Try: H, to heave to, with a brig to leeward of her place: she works up to it in boards, and lies to when she is there. While you sail by the wind as fast as she does she cannot.",
            ],
        }
    }
}

/// Where the combat demos put the enemy, from you (metres east, south).
const CLOSE: (f32, f32) = (480.0, -500.0);

/// Give the deck to a lieutenant (or, with none, to the captain's own judgement):
/// an AI captain who works your ship through the same orders you would give.
pub fn lieutenant(g: &mut Game, on: bool) {
    if !on {
        g.captains[0] = None;
        return;
    }
    let you = &g.ships[0];
    let p = you.people.iter().find(|p| p.role == Role::Lieutenant).unwrap_or(&you.people[0]);
    g.captains[0] = Some(Captain::from(p));
}

/// The scenario for a demo, set up and ready to play.
pub fn setup(d: Demo, seed: u64) -> (Game, Ui) {
    let mut g = match d {
        Demo::Combat => Game::new(Scenario::FrigateDuel, seed),
        Demo::Boarding => Game::new(Scenario::Action, seed),
        Demo::Line => Game::new(Scenario::TheLine, seed),
        Demo::Crew => {
            let classes = crate::data::load_all();
            let i = classes.iter().position(|c| c.key == "frigate_38").unwrap_or(0);
            Game::new_at(Scenario::FreeSailing(i), seed, 11.0 + 57.0 / 60.0)
        }
        Demo::Squadron => Game::new(Scenario::Squadron, seed),
        Demo::Glass => Game::new(Scenario::Odds, seed),
        Demo::Fog => Game::new(Scenario::Fog, seed),
        Demo::Squall => Game::new(Scenario::Squall, seed),
        Demo::Dinner => {
            let i = crate::data::load_all().iter().position(|c| c.key == "brig_14").unwrap_or(0);
            Game::new_at(Scenario::FreeSailing(i), seed, 11.0 + 58.5 / 60.0)
        }
        Demo::Parallax => {
            let i = crate::data::load_all().iter().position(|c| c.key == "frigate_38").unwrap_or(0);
            Game::new(Scenario::FreeSailing(i), seed)
        }
        Demo::Tack => {
            let i = crate::data::load_all().iter().position(|c| c.key == "sloop_18").unwrap_or(0);
            Game::new(Scenario::FreeSailing(i), seed)
        }
        Demo::Company => Game::new(Scenario::Company(None), seed),
    };
    let mut ui = Ui::new(&g);
    match d {
        Demo::Combat | Demo::Line => {
            // Bring the enemy in to about 700 m on the starboard bow, on a converging course, so the guns speak within a minute or two.
            let (x, y) = (g.ships[0].craft.x, g.ships[0].craft.y);
            g.ships[1].craft.x = x + CLOSE.0;
            g.ships[1].craft.y = y + CLOSE.1;
            let you = &mut g.ships[0];
            you.orders.quarters = true;
            you.orders.target = Some(1);
            you.orders.fire = Fire::AtWill;
            lieutenant(&mut g, true);
            // Her captain means to fight it out. (Frigates fill as they sail, `docs/STATUS.md`, and with
            // water in her a careful man would break off at the first fright.)
            if let Some(c) = g.captains[1].as_mut().filter(|_| d == Demo::Combat) {
                (c.caution, c.discipline) = (0.2, 0.9);
            }
            if d == Demo::Line {
                let you = g.you();
                ui.level = you.layout.deck_z - you.class.gundecks().len() as i32;
            }
        }
        Demo::Boarding => {
            // As `--alongside` does headless: the two brigs rail to rail, closing slowly, so they foul.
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
            // The order means nothing until she is fouled (it is cleared on a ship that is clear), so let them meet first.
            for _ in 0..40 {
                if !g.fouls.is_empty() {
                    break;
                }
                g.tick();
            }
            g.ships[0].orders.boarders_away = true;
            // Once they part (her captain cuts free when beaten), your lieutenant fights the guns.
            lieutenant(&mut g, true);
            ui.panel = Panel::Log;
        }
        Demo::Crew => ui.panel = Panel::Crew,
        Demo::Squadron => ui.panel = Panel::Signals,
        Demo::Fog => {
            // You are at quarters with the frigate for your mark, and hold your course.
            let you = &mut g.ships[0];
            you.orders.quarters = true;
            you.orders.target = Some(2);
            you.orders.fire = Fire::AtWill;
            // Run on until the bank has the brig, and only then call her within hail.
            for _ in 0..360 {
                if !g.in_sight(1) {
                    break;
                }
                g.tick();
            }
            g.ships[0].orders.signal = Some(Request { number: 7, to: Addressee::Ship(1), reply: false });
            // The whole of the bank is to be seen on the chart.
            ui.mpc = 75.0;
        }
        Demo::Squall => {
            // Your lookouts have just called it; you look that way by eye.
            for _ in 0..360 {
                if g.ships[0].coming.is_some() {
                    break;
                }
                g.tick();
            }
            ui.mode = Mode::Glass;
            ui.glass = Glass::new(false);
            ui.glass.to_windward(&g);
            // The chart has the brig, and the squall a couple of minutes before it strikes.
            ui.mpc = 140.0;
        }
        Demo::Dinner => {
            // A quiet noon: a gentle breeze on the beam, and nothing but sea ahead of her.
            g.weather = Weather::new(seed, weather::vector(g.weather.from, 5.0), g.time);
            g.wind = g.weather.wind;
            g.sea.settle(g.wind);
            let course = weather::from_of(g.wind) - std::f32::consts::FRAC_PI_2;
            let you = &mut g.ships[0];
            you.craft.heading = course.rem_euclid(std::f32::consts::TAU);
            you.orders.course = Some(you.craft.heading);
            ui.level = you.layout.berth_z;
            ui.panel = Panel::Ship;
        }
        Demo::Glass => {
            ui.mode = Mode::Glass;
            ui.glass = Glass::new(true);
            ui.glass.hold = Some(1);
            ui.glass.follow(&g);
        }
        Demo::Parallax => {
            ui.toggle_parallax();
        }
        Demo::Tack => {
            // Close-hauled on the tack with more water ahead of it, and long enough on it to have gathered her way.
            let (from, close) = (weather::from_of(g.wind), crate::ai::pointing(&g.ships[0]));
            let (x, y, draft) = (g.ships[0].craft.x, g.ships[0].craft.y, g.ships[0].craft.draft());
            let clear = |h: f32| (1..100).take_while(|k| g.sea.water_depth(x + h.sin() * 40.0 * *k as f32, y - h.cos() * 40.0 * *k as f32) > draft + 2.0).count();
            let course = if clear(from + close) >= clear(from - close) { from + close } else { from - close };
            let you = &mut g.ships[0];
            you.craft.heading = course.rem_euclid(std::f32::consts::TAU);
            you.orders.course = Some(you.craft.heading);
            you.orders.sail = 1.0;
            for _ in 0..200 {
                g.tick();
            }
            ui.toggle_parallax();
        }
        Demo::Company => {
            // The line has been on this tack long enough to have its way. The whole of it is to be seen on the chart.
            for _ in 0..120 {
                g.tick();
            }
            ui.panel = Panel::Signals;
            ui.sig = 4;
            ui.mpc = 32.0;
        }
    }
    for line in d.look_at() {
        g.say(*line, Rgb(150, 220, 150));
    }
    if d == Demo::Glass {
        for line in glass::report(&g, &ui.glass) {
            g.say(line, Rgb(236, 222, 180));
        }
    }
    (g, ui)
}
