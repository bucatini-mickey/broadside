//! The fall of shot (`docs/legacy/21`): where a ball laid as she is would go,
//! said by the gun captain when asked (`p`, GUN-19); and where each ball
//! fired fell, called by the spotter once it has splashed (GUN-20, SGT-18),
//! which the gun captains use to walk their fire onto her.
//!
//! Neither is a cheat: the preview is a dry run of the model that really
//! flies the ball (`tachyon::ballistics::trajectory`, the same drag, the same
//! muzzle speed, the elevation she is laid at) and it creates nothing; and the
//! spread he reports with it is his own, a quarter of the range for a raw
//! crew and a twentieth for a crack one. The spotter's call is no better than
//! his eye: a poor lookout is out by a fifth of what he says.

use crate::glass;
use crate::game::Game;
use crate::ship::Ship;
use tachyon::ballistics::{trajectory, V3};

/// A preview is kept on the chart this long (s).
pub const SHOWN_FOR: f64 = 25.0;

/// Spotters call a splash this soon after the last one in the same volley (s).
pub const CALL_AFTER: f64 = 1.5;

/// A ball fired, and the dry run of its flight: when it should come down, the spotters look for the
/// splash then (GUN-20). The track is a point every quarter second.
#[derive(Clone, Debug)]
pub struct Forecast {
    pub shooter: usize,
    pub target: Option<usize>,
    pub track: Vec<V3>,
    pub due: f64,
}

/// A splash seen from a ship's own guns: when, how far over the mark (+) or short (-),
/// and how far to the right (+) or left (-) of her, as seen along the line of fire.
#[derive(Clone, Copy, Debug)]
pub struct Splash {
    pub when: f64,
    pub target: Option<usize>,
    pub along: f32,
    pub across: f32,
    /// The range to the mark when it was fired, for scaling the correction.
    pub range: f32,
}

/// What the gun captain says of the shot, against the mark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// Falls this far (m) short of her.
    Short(f32),
    /// Would strike her hull.
    Hull,
    /// Passes this far (m) above her deck: her rigging, not her hull.
    Rigging(f32),
    /// Carries over everything of hers, this far (m) above her trucks.
    Over(f32),
    /// Passes this far (m) outside her, to the right (+) or left (-) of her.
    Wide(f32),
    /// No mark is named: only where it comes down is said.
    Unmarked,
}

#[derive(Clone, Debug)]
pub struct Prediction {
    pub gun: usize,
    /// The track in sea space, a point every tenth of a second.
    pub track: Vec<V3>,
    pub splash: V3,
    /// Horizontal distance from the muzzle to the splash (m).
    pub range: f32,
    /// Time of flight (s) and the highest the ball gets above the sea (m).
    pub flight: f32,
    pub apex: f32,
    /// How far he reckons he may be out, either way (m).
    pub spread: f32,
    pub verdict: Verdict,
}

/// A gun captain's honesty about his own estimate: a quarter of the range at
/// no skill, a twentieth at the best.
pub fn spread(range: f32, skill: f32) -> f32 {
    range * (0.05 + 0.20 * (1.0 - skill.clamp(0.0, 1.0)))
}

/// Dry-run the ball a gun laid as she is would fly, and judge it against the
/// ship `mark` (if any). Touches nothing and creates nothing.
pub fn predict(ship: &Ship, g: usize, wind: (f32, f32), sea_level: f32, mark: Option<&Ship>) -> Prediction {
    let ball = ship.ball_for(g, ship.guns[g].train, ship.guns[g].elevation, true);
    let track = trajectory(ball.mass, ball.pos, ball.vel, wind, sea_level, 0.1, 40.0);
    let last = *track.last().unwrap_or(&ball.pos);
    let range = (last[0] - ball.pos[0]).hypot(last[1] - ball.pos[1]);
    let apex = track.iter().map(|p| p[2] - sea_level).fold(0.0, f32::max);
    let flight = (track.len().saturating_sub(1)) as f32 * 0.1;
    let skill = ship.gun_captain(g).map(|i| ship.people[i].skill("gunlaying")).unwrap_or(0.0);
    let verdict = match mark {
        Some(m) => judge(&track, sea_level, m),
        None => Verdict::Unmarked,
    };
    Prediction { gun: g, track, splash: last, range, flight, apex, spread: spread(range, skill), verdict }
}

/// The player's gun captain, asked where his shot would go (`p`): the gun that bears and is
/// loaded and laid answers for what she is laid at now. Only at quarters, with a mark named.
pub fn preview(g: &Game) -> Result<Prediction, &'static str> {
    let you = g.you();
    if !you.orders.quarters {
        return Err("Nobody is at the guns: beat to quarters (b) and ask again.");
    }
    let Some(t) = you.orders.target else {
        return Err("Name a mark first (n): the gun captain has nothing to lay on.");
    };
    let Some(mark) = g.mark_of(t) else {
        return Err("There is no such ship to lay on.");
    };
    if let Some(what) = glass::weather_hides(g, 0, t) {
        return Err(if what == "rain" { "The rain hides her: the gun captain has nothing to lay on." } else { "The fog hides her: the gun captain has nothing to lay on." });
    }
    let Some(gun) = you.gun_to_bear(mark) else {
        return Err("No gun that bears is loaded and laid yet.");
    };
    Ok(predict(you, gun, g.wind, g.sea.tide(), g.ships.get(t)))
}

/// Where a track goes against a ship: through her hull, her rigging, over
/// her, short of her or wide of her.
pub fn judge(track: &[V3], sea_level: f32, m: &Ship) -> Verdict {
    let (deck, top) = glass::heights(m);
    let (sh, ch) = m.craft.heading.sin_cos();
    let (fwd, right) = ((sh, -ch), (ch, sh));
    let (hl, hb) = (m.class.length_m / 2.0, m.class.beam_m / 2.0);
    let (cx, cy) = (m.craft.x, m.craft.y);
    // Along the track at about a metre a step, her lowest crossing of the footprint of her hull.
    let mut lowest: Option<f32> = None;
    for w in track.windows(2) {
        let (a, b) = (w[0], w[1]);
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1])).ceil().max(1.0) as usize;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
            let (rx, ry) = (p[0] - cx, p[1] - cy);
            if (rx * fwd.0 + ry * fwd.1).abs() <= hl && (rx * right.0 + ry * right.1).abs() <= hb {
                let h = p[2] - sea_level;
                lowest = Some(lowest.map_or(h, |l: f32| l.min(h)));
            }
        }
    }
    if let Some(h) = lowest {
        return if h <= deck {
            Verdict::Hull
        } else if h <= top {
            Verdict::Rigging(h - deck)
        } else {
            Verdict::Over(h - top)
        };
    }
    // Missed her footprint: short of her, or wide of her where it passed her.
    let (from, splash) = (track[0], *track.last().unwrap_or(&track[0]));
    let (dx, dy) = (cx - from[0], cy - from[1]);
    let d = dx.hypot(dy).max(1.0);
    let u = (dx / d, dy / d);
    let r = (-u.1, u.0);
    let at = |p: &V3| {
        let (sx, sy) = (p[0] - cx, p[1] - cy);
        (sx * u.0 + sy * u.1, sx * r.0 + sy * r.1)
    };
    // Her half-extent along the line of fire and across it.
    let phi = (u.0 * fwd.0 + u.1 * fwd.1).clamp(-1.0, 1.0).acos();
    let ext = hl * phi.cos().abs() + hb * phi.sin().abs();
    let ext_across = hl * phi.sin().abs() + hb * phi.cos().abs();
    let (along, _) = at(&splash);
    if along < -ext {
        return Verdict::Short(-along - ext);
    }
    // It reached her: how far to the side of her was it where it crossed the plane of her middle?
    let across = track.windows(2).find(|w| at(&w[0]).0 < 0.0 && at(&w[1]).0 >= 0.0).map(|w| {
        let (a, b) = (at(&w[0]), at(&w[1]));
        let t = if (b.0 - a.0).abs() > 1e-3 { -a.0 / (b.0 - a.0) } else { 0.0 };
        a.1 + (b.1 - a.1) * t
    });
    match across {
        Some(c) if c.abs() > ext_across => Verdict::Wide(c - ext_across * c.signum()),
        // Came down beside her within her length: close aboard.
        _ => Verdict::Short(0.0),
    }
}

/// Where a splash is against the mark, as seen from the guns: how far over (+) or short (-)
/// along the line from the gun to her, and how far right (+) or left (-) of her.
pub fn miss(from: (f32, f32), mark: (f32, f32), splash: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (mark.0 - from.0, mark.1 - from.1);
    let d = dx.hypot(dy).max(1.0);
    let u = (dx / d, dy / d);
    // The right-hand side of the line of fire, looking along it, in sea space (x east, y south).
    let right = (-u.1, u.0);
    let (sx, sy) = (splash.0 - mark.0, splash.1 - mark.1);
    (sx * u.0 + sy * u.1, sx * right.0 + sy * right.1)
}

/// How much the spotter's eye blurs what he calls (a factor on the true distance): a keen eye
/// is out by a twentieth, a poor one by two-fifths. `jitter` is -1 to 1.
pub fn blur(eye: f32, jitter: f32) -> f32 {
    1.0 + jitter * (0.05 + 0.35 * (1.0 - eye.clamp(0.0, 1.0)))
}

/// The call from the spotter for a volley whose `n` splashes were, on average, `along` metres
/// over (+) or short (-) of her and `across` metres right (+) or left (-) of her.
pub fn call(along: f32, across: f32, n: usize) -> String {
    let (a, c) = (along, across);
    let balls = if n > 1 { format!(" ({n} balls)") } else { String::new() };
    let lateral = if c.abs() > 25.0 { format!(", and to the {} of her", if c > 0.0 { "right" } else { "left" }) } else { String::new() };
    if a.abs() < 30.0 && c.abs() < 25.0 {
        format!("Close aboard her{balls}.")
    } else if a.abs() < 30.0 {
        format!("Wide, {} to the {}{balls}.", glass::range_words(c.abs()), if c > 0.0 { "right" } else { "left" })
    } else {
        format!("{}, {}{lateral}{balls}.", if a > 0.0 { "Over" } else { "Short" }, glass::range_words(a.abs()))
    }
}

impl Verdict {
    pub fn words(&self) -> String {
        match *self {
            Verdict::Short(m) if m < 15.0 => "falls close short of her".into(),
            Verdict::Short(m) => format!("falls {} short of her", plain(m)),
            Verdict::Hull => "would strike her hull".into(),
            Verdict::Rigging(h) => format!("would pass {h:.0} m above her deck: her rigging, not her hull"),
            Verdict::Over(h) => format!("would go clean over her, {h:.0} m above her trucks"),
            Verdict::Wide(m) => format!("would pass {} wide of her, to the {}", plain(m.abs()), if m > 0.0 { "right" } else { "left" }),
            Verdict::Unmarked => "has no mark named".into(),
        }
    }
}

fn plain(m: f32) -> String {
    if m < 200.0 { format!("{:.0} m", (m / 5.0).round() * 5.0) } else { format!("{:.0} m", (m / 10.0).round() * 10.0) }
}

impl Prediction {
    /// What the gun captain says, as she lies level (he fires on the roll): "Starboard No. 3: the ball comes down at 480 m (+-24) after 1.4 s, 6 m up at the top; it falls 70 m short of her."
    pub fn words(&self, ship: &Ship) -> String {
        format!(
            "{}: the ball comes down at {:.0} m (+-{:.0}) after {:.1} s, {:.0} m up at the top; it {}.",
            ship.gun_name(self.gun),
            self.range,
            self.spread,
            self.flight,
            self.apex,
            self.verdict.words()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spread_is_a_quarter_for_a_raw_crew_and_a_twentieth_for_a_crack_one() {
        assert!((spread(400.0, 0.0) - 100.0).abs() < 0.01);
        assert!((spread(400.0, 1.0) - 20.0).abs() < 0.01);
        assert!(spread(400.0, 0.5) > spread(400.0, 0.9));
    }

    #[test]
    fn a_splash_is_over_or_short_along_the_line_and_right_or_left_across_it() {
        // Guns at the origin, the mark 1000 m due east (x east): over is further east.
        let (along, across) = miss((0.0, 0.0), (1000.0, 0.0), (1100.0, 0.0));
        assert!((along - 100.0).abs() < 0.1 && across.abs() < 0.1);
        let (along, _) = miss((0.0, 0.0), (1000.0, 0.0), (900.0, 0.0));
        assert!((along + 100.0).abs() < 0.1);
        // Looking east, the right hand is south (y grows southward).
        let (_, across) = miss((0.0, 0.0), (1000.0, 0.0), (1000.0, 40.0));
        assert!(across > 39.0, "south of her is to the right looking east: {across}");
        let (_, across) = miss((0.0, 0.0), (1000.0, 0.0), (1000.0, -40.0));
        assert!(across < -39.0);
    }

    #[test]
    fn the_call_says_which_way_and_how_far() {
        let over = call(130.0, 0.0, 1);
        assert!(over.starts_with("Over"), "{over}");
        let short = call(-310.0, 0.0, 4);
        assert!(short.starts_with("Short") && short.contains("(4 balls)"), "{short}");
        let wide = call(5.0, -80.0, 1);
        assert!(wide.contains("left"), "{wide}");
        assert!(call(4.0, 3.0, 1).starts_with("Close aboard"));
    }

    #[test]
    fn a_poor_eye_is_out_in_what_it_calls() {
        let (keen, poor) = (blur(1.0, 1.0), blur(0.0, 1.0));
        assert!(keen > 1.0 && keen < 1.06, "a keen eye is out by a twentieth: {keen}");
        assert!(poor > 1.3 && poor <= 1.4, "a poor eye by two-fifths: {poor}");
        assert!((blur(0.2, 0.0) - 1.0).abs() < 1e-6, "no error is no error");
        assert_ne!(call(1000.0 * keen, 0.0, 1), call(1000.0 * poor, 0.0, 1), "a keen and a poor eye call it alike");
    }
}
