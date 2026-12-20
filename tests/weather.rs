//! The wind drifts, gusts and comes round (ENV-01, ENV-08), deterministic from the game's seed:
//! it begins as the scenario set it, wanders a few degrees and its strength breathes, shifts by
//! points as weather passes (mostly veering), keeps to its quarter over a day, puffs and lulls
//! drift down on the ships with it, and the status strip and the log say what it is doing.

use broadside::data;
use broadside::game::{Game, Scenario, SECS};
use broadside::screen::{self, Ui};
use broadside::ship::wrap;
use broadside::weather::{self, Weather, FIRST, TURN};
use tachyon::prelude::*;

const START: f64 = 10.0 * 3600.0;
const WIND: (f32, f32) = (2.0, -8.5);

/// A weather of `seed` stepped every half second from the start for `secs`, calling `each` after every step.
fn run_weather(seed: u64, secs: f64, mut each: impl FnMut(&mut Weather)) -> Weather {
    let mut w = Weather::new(seed, WIND, START);
    let mut t = START;
    while t < START + secs {
        t += 0.5;
        w.step(t, 0.5);
        each(&mut w);
    }
    w
}

fn deg(a: f32) -> f32 {
    a.to_degrees()
}

#[test]
fn the_wind_begins_as_the_scenario_set_it_and_the_same_seed_gives_the_same_wind() {
    let mut a = Game::new(Scenario::Action, 11);
    let mut b = Game::new(Scenario::Action, 11);
    let mut c = Game::new(Scenario::Action, 12);
    assert_eq!(a.wind, WIND, "the scenario's own wind at the start");
    let mut differ = false;
    for _ in 0..240 {
        a.tick();
        b.tick();
        c.tick();
        assert_eq!(a.wind, b.wind, "two games of one seed have one wind");
        differ |= a.wind != c.wind;
    }
    assert!(differ, "another seed, another wind");
    // The wind is a function of the time, however it is asked for.
    let w = Weather::new(11, WIND, START);
    assert_eq!(w.general(START + 120.0), a.weather.general(START + 120.0));
}

#[test]
fn the_wind_drifts_but_never_jumps() {
    // ENV-01: before any weather passes (the first shift is at least eight minutes in) it wanders a few
    // degrees and its strength breathes, smoothly, tick to tick.
    let (mut swung, mut breathed) = (0.0f32, 0.0f32);
    let seeds = 20u64;
    for seed in 0..seeds {
        let (mut lo, mut hi, mut slow, mut fast) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        let (mut jump_dir, mut jump_speed) = (0.0f32, 0.0f32);
        let mut last: Option<(f32, f32)> = None;
        run_weather(seed, FIRST.0 * 60.0, |w| {
            let off = deg(wrap(w.from - w.from0));
            lo = lo.min(off);
            hi = hi.max(off);
            slow = slow.min(w.speed);
            fast = fast.max(w.speed);
            if let Some((f, s)) = last {
                jump_dir = jump_dir.max(deg(wrap(w.from - f)).abs());
                jump_speed = jump_speed.max((w.speed - s).abs() / s);
            }
            last = Some((w.from, w.speed));
        });
        assert!(hi - lo > 2.0, "seed {seed}: the wind should wander, not stand ({lo:.1}..{hi:.1} deg)");
        assert!(hi - lo < 25.0, "seed {seed}: it wanders, it does not shift ({lo:.1}..{hi:.1} deg)");
        assert!(fast / slow > 1.01, "seed {seed}: its strength should rise and fall ({slow:.2}..{fast:.2} m/s)");
        assert!(jump_dir < 0.3 && jump_speed < 0.005, "seed {seed}: it jumped {jump_dir:.2} deg, {:.2}% in a tick", jump_speed * 100.0);
        swung += hi - lo;
        breathed += fast / slow;
    }
    let (swung, breathed) = (swung / seeds as f32, breathed / seeds as f32);
    assert!(swung > 4.0 && swung < 15.0, "a few degrees either way in eight minutes, on the whole: {swung:.1}");
    assert!(breathed > 1.04, "and a breeze that rises and falls: {breathed:.3}");
}

#[test]
fn weather_passing_brings_the_wind_round_by_points_mostly_veering() {
    // ENV-08. Over six hours of forty seeds.
    let (mut veers, mut backs, mut agree, mut shifts, mut came) = (0, 0, 0, 0, 0.0f32);
    for seed in 0..40u64 {
        let w = Weather::new(seed, WIND, START);
        let first = &w.shifts[0];
        assert!(first.start >= START + FIRST.0 * 60.0 - 1.0 && first.start <= START + FIRST.1 * 60.0 + 1.0, "seed {seed}: the first shift at {}", weather::clock(first.start));
        for s in w.shifts.iter().take_while(|s| s.start < START + 6.0 * 3600.0) {
            let size = deg(s.turn.abs());
            assert!(size >= TURN.0 - 0.01 && size <= TURN.1 + 0.01, "seed {seed}: a shift of {size:.0} deg");
            if s.turn > 0.0 { veers += 1 } else { backs += 1 }
            // Measured: how far the general wind came round from the shift's start to its end.
            let turned = wrap(w.from_and_speed(s.end()).0 - w.from_and_speed(s.start).0);
            shifts += 1;
            agree += (turned * s.turn > 0.0) as usize;
            came += deg(turned.abs());
        }
    }
    assert!(veers > backs, "the wind mostly veers as weather passes: {veers} veers, {backs} backs");
    assert!(agree * 10 >= shifts * 9, "the wind comes round the way the shift goes: {agree} of {shifts}");
    assert!(came / shifts as f32 > 15.0, "by points, not degrees: {:.1} deg a shift on average", came / shifts as f32);
}

#[test]
fn over_a_day_the_wind_keeps_to_its_quarter() {
    for seed in [1u64, 5, 1805] {
        let mut far = 0.0f32;
        let (mut slow, mut fast) = (f32::MAX, f32::MIN);
        let w = run_weather(seed, 24.0 * 3600.0, |w| {
            far = far.max(deg(wrap(w.from - w.from0)).abs());
            slow = slow.min(w.speed);
            fast = fast.max(w.speed);
        });
        assert!(w.begun().count() >= 10, "seed {seed}: weather passes through the day ({})", w.begun().count());
        assert!(far < 110.0, "seed {seed}: the wind went {far:.0} deg round from where it began");
        assert!(slow > 3.4 && fast < 17.2, "seed {seed}: a breeze, not a calm or a gale ({slow:.1}..{fast:.1} m/s)");
    }
}

#[test]
fn puffs_and_lulls_differ_from_place_to_place_and_come_down_with_the_wind() {
    let mut w = run_weather(3, 120.0, |_| {});
    let places: Vec<(f32, f32)> = (0..20).flat_map(|i| (0..20).map(move |j| (2000.0 + 150.0 * i as f32, 3000.0 + 150.0 * j as f32))).collect();
    let now: Vec<f32> = places.iter().map(|&(x, y)| w.puff(x, y)).collect();
    let mean = now.iter().sum::<f32>() / now.len() as f32;
    let spread = (now.iter().map(|p| (p - mean).powi(2)).sum::<f32>() / now.len() as f32).sqrt();
    assert!(spread > 0.15, "puffs and lulls over the water, not one wind everywhere ({spread:.2})");
    assert!(mean.abs() < 0.2, "on the whole they average out to the breeze ({mean:.2})");
    // A puff comes in veered and a lull backed.
    for (&(x, y), &p) in places.iter().zip(&now) {
        let turned = wrap(weather::from_of(w.at(x, y)) - w.from);
        if p.abs() > 0.3 {
            assert!(turned * p > 0.0, "a puff veers, a lull backs ({p:.2}: {:.1} deg)", deg(turned));
        }
    }
    // Ten seconds on, the pattern has come down the wind: what was here is now about where the wind carried it.
    let (wx, wy) = w.wind;
    let mut t = w.now;
    for _ in 0..20 {
        t += 0.5;
        w.step(t, 0.5);
    }
    let (mut carried, mut stood) = (0.0f32, 0.0f32);
    for (&(x, y), &p) in places.iter().zip(&now) {
        carried += (w.puff(x + wx * 10.0, y + wy * 10.0) - p).abs();
        stood += (w.puff(x, y) - p).abs();
    }
    assert!(carried < 0.8 * stood, "puffs drift downwind: {carried:.1} carried against {stood:.1} standing");
}

#[test]
fn a_steady_wind_is_still_to_be_had() {
    let mut g = Game::new(Scenario::Action, 4);
    g.weather = Weather::steady(g.wind, g.time);
    for _ in 0..200 {
        g.tick();
    }
    assert_eq!(g.wind, WIND);
    assert_eq!(g.weather.at(100.0, 200.0), WIND);
    assert_eq!(screen::weather_line(&g), "wind S by W, force 5");
}

/// A cutter (a small company, so a quick tick) sailing free, on a seed whose first shift comes soon.
fn early_shift_game() -> (Game, f64) {
    let cutter = data::load_all().iter().position(|c| c.key == "cutter_8").unwrap();
    let seed = (0..500u64).find(|&s| Weather::new(s, WIND, START).shifts[0].start < START + 9.5 * 60.0).expect("a seed with an early shift");
    let g = Game::new(Scenario::FreeSailing(cutter), seed);
    let mid = g.weather.shifts[0].start + 0.5 * g.weather.shifts[0].span;
    (g, mid)
}

#[test]
fn the_strip_and_the_log_say_when_the_wind_comes_round() {
    let (mut g, mid) = early_shift_game();
    let mut ui = Ui::new(&g);
    let mut f = Frame::new(180, 56);
    screen::draw(&mut f, &g, &mut ui);
    let text = f.to_text();
    assert!(text.contains("wind S by W, force 5"), "the strip names the wind and its force:\n{text}");
    let first = g.weather.shifts[0];
    let how = if first.turn > 0.0 { "veering" } else { "backing" };
    while g.time < mid + 30.0 {
        g.tick();
    }
    assert!(g.weather.shifting().is_some());
    let line = screen::weather_line(&g);
    assert!(line.contains(how), "half way round, the strip says it is {how}: {line}");
    assert!(g.log.lines.iter().any(|(l, _)| l.contains(&format!("The wind is {how}"))), "and so does the log");
    while g.time < first.end() + 1.0 {
        g.tick();
    }
    let done = if first.turn > 0.0 { "The wind has veered" } else { "The wind has backed" };
    assert!(g.log.lines.iter().any(|(l, _)| l.contains(done) || l.contains("The wind has settled")), "come round, the log says how far: {:?}", g.log.lines.iter().rev().take(5).map(|(l, _)| l.clone()).collect::<Vec<_>>());
    // The SHIP panel has it in full.
    let report = screen::wind_report(&g);
    assert!(report.starts_with("Wind ") && report.contains("force") && report.contains("at her"), "{report}");
}

#[test]
fn the_strip_says_when_a_puff_or_a_lull_is_on_her() {
    // The words, for a wind at her a sixth above, at, and a sixth below the breeze.
    let w = run_weather(2, 60.0, |_| {});
    let at = |k: f32| w.words(weather::vector(w.from, w.speed * k));
    assert!(at(1.16).ends_with("; a puff") && at(0.84).ends_with("; a lull"), "{} / {}", at(1.16), at(0.84));
    assert!(!at(1.0).contains("puff") && !at(1.0).contains("lull"), "{}", at(1.0));
    // At sea: her strip says it while it is so, and five minutes bring her puffs or lulls.
    let mut g = Game::new(Scenario::Action, 9);
    let mut said = 0;
    for _ in 0..600 {
        g.tick();
        let line = screen::weather_line(&g);
        let you = g.you();
        let here = g.weather.at(you.craft.x, you.craft.y);
        let r = here.0.hypot(here.1) / g.weather.speed;
        assert_eq!(line.ends_with("a puff"), r >= 1.0 + weather::PUFF_SAID, "{line} at {r:.2}");
        assert_eq!(line.ends_with("a lull"), r <= 1.0 - weather::PUFF_SAID, "{line} at {r:.2}");
        said += (line.ends_with("a puff") || line.ends_with("a lull")) as u32;
    }
    assert!(said > 0, "five minutes and never a puff nor a lull on her");
}

#[test]
fn her_officer_of_the_watch_says_when_the_wind_heads_her() {
    let mut g = Game::new(Scenario::Action, 4);
    // Order her up into the wind, a point off it: nearer than any square-rigger will lie.
    let from = g.weather.from;
    g.ships[0].orders.course = Some((from + 0.2).rem_euclid(std::f32::consts::TAU));
    for _ in 0..4 {
        g.tick();
    }
    let said = |g: &Game| g.log.lines.iter().filter(|(l, _)| l.contains("The wind heads her")).count();
    assert_eq!(said(&g), 1, "said once: {:?}", g.log.lines.iter().rev().take(4).map(|(l, _)| l.clone()).collect::<Vec<_>>());
    for _ in 0..20 {
        g.tick();
    }
    assert_eq!(said(&g), 1, "and not said again while it still heads her");
    // Bear away: she can lie it, and nothing more is said.
    g.ships[0].orders.course = Some((from + 2.0).rem_euclid(std::f32::consts::TAU));
    for _ in 0..(60.0 / SECS) as usize {
        g.tick();
    }
    assert_eq!(said(&g), 1);
    assert!(!g.headed);
}
