# Broadside (on Tachyon): handoff notes

This is **the** Broadside: Napoleonic naval command, Dwarf Fortress style. The Python game in `legacy/` is the old version and will be deleted once everything is ported; everything worth keeping from it has been copied here: its 25 design docs and status report are in `docs/legacy/` (read `00_overview.md` and `08_interface.md` first), and its ship classes are in `data/ships/*.yaml`.

The engine (`../Tachyon`, its own repo; this crate depends on it by path) stays game-agnostic: anything every game could use goes into the engine (the sea, ships, shot, sight, names, UI widgets went there); anything naval-specific stays here.

## Run
```
cargo run --release                                                (from Broadside/)
cargo run --release -- --scenario action --ticks 600 --quarters --snapshot snaps/bs.html
cargo run --release -- --scenario line --bench 600 --auto --log
cargo run --release -- --scenario squadron --bench 600 --signal 2 --log       (signal 2 to the squadron as it begins)
cargo run --release -- --scenario line --bench 3600 --auto --log --strip 60     (the strip's wind and weather rows every minute; seed 1805's wind veers at 10:12)
cargo run --release -- --scenario line --bench 600 --auto --log --steady-wind   (the old constant wind, to compare)
cargo run --release -- --scenario fog --bench 900 --log --strip 20                (a bank comes down on you; --fog lays one to windward in any scenario)
cargo test --release
cargo run --release -- --demo combat              (demos: combat, boarding, line, crew, squadron, glass, fog; also menu "Demos")
powershell -ExecutionPolicy Bypass -File tools\make-bundle.ps1   (portable zip in dist\: exe, data, a .bat per demo, HOW TO PLAY)
```
Scenarios: action (brig v brig), frigates, odds (sloop v brig + cutter), squadron (your sloop and two brigs v two brigs, consorts commanded by signal), line (74 v 74), fog (your sloop and a brig v a frigate, a bank coming down), free (`--class <key>`).

## Layout
```
src/data.rs    ship classes from data/ships/*.yaml (flat YAML subset, no library)
src/hull.rs    a class -> her grid: hull narrowing to the keel, planked levels (hold, orlop, gundecks, weather deck),
               gunports, hatches with ladders, masts, wheel, capstan, bowsprit, lanterns, stores; rooms (cabin, wardroom, cockpit, galley, sick berth); stations; sails and rudder
src/crew.rs    her company: generated names (tachyon::lang), backgrounds, 15 skills, quarter-bill roles; men aboard as creatures; messes, friends, grudges (Ties); what a man has lost for good (Losses); warrant officers (appoint); fear from gunfire (fright)
src/drill.rs   the nine-step gun drill (legacy rules: time from skill, fatigue, physique, ball and gun weight, hands); training arcs, wider for bow and stern chasers; time for a gun captain to understand a new mark (heed)
src/fall.rs    the fall of shot: `p` asks the gun captain where his ball would go (a dry run of the real flight, his spread by skill); each ball fired is forecast and its splash called by the spotter; the guns walk their fire on by the call
src/melee.rs   hand-to-hand: cutlass, pike, pistol; skill, fatigue, will to fight; real wounds; the fallen stay (docs/MECHANICS.md)
src/ship.rs    orders (course, sail, quarters, fire, mark, heave to); quartermaster steers; topmen set sail; drill; laying; firing; frightened by gunfire
src/ai.rs      captains from their own person: skill, wit, dash, caution, obedience; missions; same orders as the player; chase / board / repel / strike; station keeping and the signals he has read (Held); a prize keeping station on her captor
src/signals.rs the code book (12 signals), the locker (a hand hoists in 8-20 s; Request, Hoisting, Flying), who a signal is made to, reading by range and lookout (Reading, read_seconds), a dull reader taking a look-alike flag (misread)
src/game.rs    the sea, ships, shot; splinters and shot wounds into bodies; dismounted guns; log; scenarios
src/glass.rs   the glass (t) and the eye (T): first-person view held relative to her head, tilt, reticle, TAB holds a ship;
               bearings in points, aspect, range in cables; "a brig, hull up, bearing NNE, about 150 m" (tachyon::sight)
src/weather.rs the wind (ENV-01, ENV-08): a function of seed and time that drifts and breathes, comes round by points as weather passes (`Shift`, mostly veering, easing back over hours), with puffs and lulls carried downwind (`Weather::at`); `Game.wind` is the general wind, each ship sails on the wind where she is; the officer of the watch's words for it (strip, log)
src/fog.rs     fog (ENV-22): banks as ragged ellipses of `sight::Murk`s that go down the wind, torn by a breeze over 14 knots; damp and mist from the seed; `Fog.murks` is what everybody looks through; `chord`/`depth`/`through`: how much murk a line passes through, tops and all; the officer of the watch's words for it
src/contacts.rs what a ship knows of the others (SGT-02): `Game.books`, one to a ship, written up every tick from `glass::lookout`; hull, topsails, lost, found again. Captains (`Game::known_to`) and your chart (`Game::in_sight`, `place_of`) go by it, never by true positions
src/screen.rs  the command screen (legacy 08_interface): ship pane, chart (her lines ahead, beams and diagonals; the line of fire; the preview), status strip in three rows (conning; the weather "wind S by W, force 5, veering; a puff"; orders, "guns on ..."), 6 panels (1 LOG 2 CREW 3 ORDERS 4 SIGNALS 5 SHIP 6 KEYS), walk/look/glass modes
src/demo.rs    the demos: scenarios set up so something happens at once, with what to look at said in the log; L gives the deck to your lieutenant (an AI captain on your ship)
src/main.rs    menu, keys, headless --snapshot / --bench
```

## Design rules carried over
- Orders, not puppetry: you order a course, sail, quarters, a mark, a broadside; your people carry them out as fast as they can. A dead quartermaster means nobody steers.
- Rate of fire is not a number anywhere: it is the drill as done by those men.
- You are the only `@`; others read by trade (`&` officers, `g` gun captains, `t` topmen, `x` marines, `b` bosun's/carpenter's mates, `,` boys, `o` the rest).
- Everything is data and simulated; what isn't simulated yet is said so.

## Status (2026-10-10)
Phase 1 playable: menu, 5 scenarios, all 7 classes, crews as creatures (capped at 220 aboard for your ship, 130 for others; the rest are generated but not embarked), the drill, laying with judged range, at-will and broadside fire, splinters and shot wounds, dismounted guns, holes and flooding, AI captains who engage, break off and strike, grounding, collisions, walk and look modes, crew roster with skills and wounds.

2026-10-19, the glass: `t`/`T` take up the glass (7 deg, x10) or look by eye (70 deg); arrows sweep a quarter-field and tilt (-20..+40 deg), `+`/`-` the field, `f` dead ahead, `TAB` holds the next ship in sight (nearest first) and follows her, Esc puts it down. The pane shows sea, land (`sight::ground_bands`), ships (hull band, masts, canvas if set; hidden below the horizon by `sight::look`; your own ship left out), a reticle on the horizontal and a compass foot; the chart marks the field; the LOG panel carries the report. Snapshot: `--glass` or `--eye` (held on ship 1, or `--rel <deg>` off her head). Not yet: raising the glass taking time, lookouts reporting with their own accuracy, the fall-of-shot preview (`p`), weather to windward.

2026-12-19: the helm bug is fixed (fore-and-aft sails were sheeted from the wrong angle, so the cutter and gunboat made no way; `tests/helm.rs`). Gunnery has its spotter: `p` (at quarters, mark named) asks the gun captain where his ball would go (track and splash on the chart, his spread by skill); every volley's fall is called ("Fall of shot: Short, about 2 cables, and to the right of her") and the gun captains walk their fire onto her by the call; the range a battery reckons for a mark is now a lasting error until corrected; fire as they bear waits for her to be level, nearer level the better the gun captain. The chart dots her line ahead, beams and diagonals and runs a line of fire to the mark; the status strip says "guns on ...". A dull signal midshipman may take a hoist for its look-alike. A ship that has struck with boarders on her deck is taken as a prize (a prize crew in charge, the rest of the boarders called home, she keeps station on her captor), and an AI captain no longer cuts free and leaves his boarders on her deck.

2026-12-20, demos for the holidays (branch `queue/broadside-demos`): six demos (`src/demo.rs`, menu "Demos: start here", `--demo <key>`), `L` hands your ship to an AI lieutenant, the CREW sheet shows watch, gun, mess, friend, grudge, temper, fear, pulse and cravings, ship data is found beside the exe (portable), and `tools/make-bundle.ps1` makes the Lavender zip. Plain status for the user: `docs/STATUS.md`.

2026-12-20, weather 1 (bs-010, branch `queue/broadside-weather1`, on the demos): the wind is no longer a constant. `src/weather.rs` makes it from the seed and the clock: it begins as the scenario set it, wanders a few degrees and breathes, and now and then comes round 1.5-4 points over 6-15 minutes as weather passes (first 8-25 min in, then every 35-110 min; mostly veering; easing back toward its old quarter over hours). Puffs and lulls (400 m, ~40 s, up to 22%) drift downwind, and each ship sails on the wind where she is; the sea, shot and captains go by the general wind (`Game.wind`, set from `Game.weather` every tick: set the weather, not the vector; `Weather::steady` or `--steady-wind` for the old constant). The strip has a weather row, the SHIP panel opens with the wind in full, and the officer of the watch reports shifts, freshening and moderating, and a course the wind heads. A ship pounding on a bank is told once (`Game.ground`). Tests: `tests/weather.rs`, `tests/ground.rs`. Not yet: a regional wind field (ENV-02), squalls (bs-012), fog (bs-011); the wind itself is engine-general (noted in `docs/STATUS.md`, "For Tachyon").

2026-12-21, weather 2 (bs-011, branch `queue/broadside-weather2`, on weather 1): fog. `src/fog.rs`: banks lie across the wind and go down it at 0.8 of its speed, each a few dozen `Murk`s; in the heart of one you see 50-200 m; tops 12-40 m. Everybody looks through the same murks: the eye and the glass, signal readers (SIG-06), every ship's lookouts, and gun captains (`Ship.blind`: guns hold their fire while fog hides their mark). The contact books are wired (SGT-02): captains act on what their own lookouts see and reckon a lost ship on for 3 minutes (`ai::RECKON`, CAP-07), and the chart, strip, ORDERS panel and glass hold show only what yours see (a lost ship is a `?` where she was last seen, UI-03). **When you add anything that shows or uses another ship's place, go through `Game::in_sight`/`place_of` (yours) or `known_to` (a captain's), not `ships[i].craft`.** Powder smoke still blinds only the glass and the signals. Fog wants a damp quarter and under 14 knots, so it is rare in the ordinary scenarios (they begin in 17). On a clear day nothing changed: seven benches match bs-010 line for line. `Scenario::Fog` and the Fog demo; `--fog`. Tests: `tests/fog.rs` (17), `tests/demos.rs`. Not yet: a regional field, rain, squalls (bs-012), sounds in fog.

## To port from the legacy game (in rough order)
1. ~~The glass~~ done (see status), and from `21` the fall-of-shot preview on the chart and the spotter's calls (19 Dec). Left: the arc through the glass, laying for her waterline, a gun captain who allows for the roll.
2. Signals and squadrons (`17`, `19`): done (18 Dec): the book, a hand hoisting in 8-20 s, made to one ship or the squadron, read after a delay by range and lookout (smoke and fog stop it), ten of the twelve obeyed by AI consorts for as long as their discipline holds them, the SIGNALS panel (4), `--scenario squadron`. Left: tack and wear (5, 6, wait on SAIL-08/09), refusal, Popham's code, repeating frigates, flags drawn at the mastheads, a fleet hierarchy.
3. The tutorial courses (`22`), five missions passed from the ship's own state.
4. Life aboard: watches and bells, meals from the casks, grog, sleep (`18`); psyche and morale, grievance, mutiny risk (`11`).
5. The surgeon: tourniquet, splint, amputation, infection (engine work in `life/body`).
6. Boarding and hand-to-hand (`13`): done to a first form (fouling, cutting free, crossing, the fight, defenders, striking, a prize crew); left: prisoners confined, a prize sailed to port, boarding nets. The magazine and fire (a powder explosion is `projectile::explode` with the engine's fire).
7. Sail handling aloft as acted work; rigging and spar damage.
8. The generated world: polities, ports, history (`12`), and a campaign.
9. Weather (`09`): the wind drifts, gusts and comes round (bs-010, 20 Dec); fog banks and mist (bs-011, 21 Dec). Left: squalls and over-canvassing (bs-012), a regional wind field with stormy and calm quarters, wind shadow, land and sea breezes, rain, the barometer.
