# Broadside mechanics ledger

Updated for bs-011 (21 Dec, weather 2, branch `queue/broadside-weather2`: fog banks as moving murks, and mist (ENV-22 ported), which cut the eye and the glass, signal reading (SIG-06 ported), each ship's contacts, now kept by her lookouts (SGT-02 ported) and all her captain has to go by (CAP-07 ported), your chart, drawn from yours (UI-03 ported), and the guns' sight of their mark; first forms of the masthead lookout (SGT-12), weather through the glass (SGT-14) and a fog scenario (SCN-06)); before it bs-010 (20 Dec, weather 1, branch `queue/broadside-weather1`: the wind drifts (ENV-01 ported), comes round by points as weather passes (ENV-08 partial: the whole sea at once, no field yet), and gusts in puffs and lulls (ENV-04 partial: no squalls); the status strip's weather row (UI-04)); before it bs-008 (19 Dec: the helm bug, SAIL-05; fall of shot, GUN-19, GUN-20, SGT-18 and GUN-21 in part, with UI-18 and UI-19 on the chart and strip; SIG-07 misreading; BRD-09 prize crews in a first form, and boarders no longer left behind by a cutting captain); before it bs-002 (fourth pass, 18 Dec, evening: signals, SIG-02 hoisting by a hand, SIG-03 signals mean orders (partial), SIG-04 addressing, SIG-05 reading by range and lookout, UI-06 the SIGNALS panel, with SIG-09, SIG-10, SIG-11, DMG-11 and parts of SIG-06, CAP-02, CAP-10 coming with them, and a squadron scenario for FLT-01; third pass, 18 Dec: aim-heed delay GUN-15, warrant officers CRW-09, fear from gunfire PSY-02, heaving to SAIL-10, chase CAP-11; second batch: bow and stern chasers GUN-27, the rooms SHP-10, messes and friends PSY-09, lasting losses BOD-12, the fallen BOD-06; before it bs-006, defenders turning out and the boarding AI, BRD-07). One row per mechanic found in the legacy design docs (`docs/legacy/*.md`), checked against the Rust port in `src/` as of commit 91d9553 (2026-10-31, branch `queue/broadside`, from main).

Completeness over polish. Rows are grouped by area; ids are stable handles for `depends on`.

## How to read it

- **Source**: legacy doc number and section (`16 s6` = `16_observation_and_targeting.md`, section 6; `ST` = `STATUS_REPORT.md`; `P1`..`P7` = phases in `05_roadmap.md`).
- **Status**: `ported` (works in `src/` or in Tachyon as used by `src/`), `partial` (some of it, or a different/shallower form), `missing` (nothing yet).
- **Side**: where the work belongs. `engine` = general, belongs in Tachyon (`E:/Claude/Personal/Game Dev/Tachyon`); this ledger only notes it, nothing is implemented here. `game` = naval-only, stays in Broadside. `both` = engine supplies the primitive, Broadside supplies the naval rule.
- **Where / note**: the Rust file or Tachyon module that carries it today, or what is lacking. Where the engine already provides a mechanic the legacy game had to build itself, the status is `ported` and the note says `tachyon::...`.
- Status of engine-side rows was judged from Tachyon's module docs and from what `src/` actually calls; "engine has it, game does not use it" is marked `missing` with a note, so the gap shows up here.

## Summary

Counts are by status; the full list is below.

| Area | ported | partial | missing |
|---|---|---|---|
| Environment and sea | 9 | 5 | 10 |
| Ship, hull and sailing | 16 | 7 | 18 |
| Crew data and generation | 10 | 7 | 3 |
| Life aboard | 1 | 7 | 9 |
| Body and surgeon | 6 | 2 | 5 |
| Psyche, discipline, morale | 1 | 2 | 12 |
| Gunnery | 16 | 9 | 5 |
| Damage, fire, structures, items | 4 | 5 | 17 |
| Boarding and contact | 9 | 1 | 0 |
| Captains, AI, signals, fleet | 13 | 10 | 12 |
| Sight and knowledge | 11 | 4 | 5 |
| Interface | 15 | 10 | 8 |
| Tutorial, scenarios, sandbox | 1 | 4 | 11 |
| World, campaign, economy | 0 | 2 | 25 |
| Architecture and engine | 10 | 2 | 2 |
| **Total (341 rows)** | **122** | **77** | **142** |

Headline: the single-ship action (hull with real decks, crew as creatures, drill, laying, shot, holes, AI captains, grounding, glass) is ported. Everything above one ship's deck (squadron command beyond the first signals, campaign, world, economy), everything about the people's inner life (psyche, discipline, mutiny), the surgeon, boarding, fire, anchoring and the tutorial are missing. The sea itself (waves, tide, currents) is better in Tachyon than it ever was in the legacy game, since bs-010 the wind drifts, gusts and comes round over it, and since bs-011 fog banks come down it and hide what is in them and behind them, from everybody (no squalls or rain yet).

---

## 1. Environment and sea

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| ENV-01 | Wind: one global vector with drift | 09 s1 (Today), 02 s1 | ported | game | | bs-010, `src/weather.rs`: `Game.wind` is now the general wind, set every tick from `Weather` (deterministic from the seed, a function of the time): it begins as the scenario set it (2.0, -8.5), its direction wanders (up to 7 deg over ~5 min and 2.5 over ~1 min) and its strength breathes (up to 15% over ~7 min), smoothly. Each ship sails on the wind where she is (`Weather::at`: puffs and lulls, see ENV-04); smoke drifts on the wind where it hangs. `--steady-wind` holds the old constant wind. Engine-general (noted for Tachyon, not built) |
| ENV-02 | Wind field varying over space and time, sampled bilinearly | 09 s1, 02 s1 | missing | engine | ENV-01 | one general wind over the whole scene, with puffs at 400 m (`weather.rs`, bs-010); no regional field (stormy and calm quarters), no grid. `tachyon::weather` (wind and rain over one scene) still only gusts a ship's own deck |
| ENV-03 | Apparent wind (true wind minus ship velocity) | 09 s1 | ported | engine | | `Craft::step` feels apparent wind in her own frame |
| ENV-04 | Gusts and squalls (dangerous with too much sail up) | 09 s1, 18 s2 | partial | both | ENV-02, SAIL-12 | gusts in (bs-010): puffs and lulls about 400 m across, ~40 s each, up to 22% of the breeze, carried downwind with the wind, a puff veered and a lull backed (`Weather::puff`, `at`); every ship's sails and hull feel the wind where she is, and the strip says "a puff" / "a lull". No squalls, no danger to an over-canvassed ship (bs-012). The field is engine work, the consequence naval |
| ENV-05 | Wind shadow of islands and ships (blanketing) | 09 s1 | missing | engine | ENV-02 | reuse sight obstruction; no code in either repo |
| ENV-06 | Funnelling, coastal calms, land and sea breeze | 09 s1 | missing | engine | ENV-02, WLD-01 | |
| ENV-07 | Regional named winds (Mistral, Meltemi, Sirocco...) | 09 s1, 04 | missing | game | ENV-02, WLD-01 | needs a generated world to attach to |
| ENV-08 | Veering and backing as systems pass | 09 s1 | partial | engine | ENV-02 | bs-010, `weather.rs` (`Shift`): weather passes on a schedule drawn from the seed: the first shift 8-25 min in, then every 35-110 min; the wind comes round 15-45 deg (1.5-4 points) over 6-15 min, smoothly, veering about 7 times in 10 (backing when it has already gone far round), freshening or moderating up to a third as it does, then easing back toward its old quarter over hours (so a day's wind keeps to its quarter). The officer of the watch says it in the log ("The wind is veering: SSW now, and still coming round", "The wind has veered three points, to SW: a strong breeze", "The wind freshens"), the strip says "veering"/"backing", and he says when the wind heads your course ("The wind heads her: ... she will lie no nearer than ESE"). Partial: the shift comes to the whole sea at once; a front sweeping across it needs the field (ENV-02). A game-side stand-in for the engine piece (noted for Tachyon, not built) |
| ENV-09 | Wind-sea and swell as a modelled spectrum (fetch, duration) | 09 s2, 24 s"A sea" | ported | engine | | `tachyon::sea::field` directional spectrum, JONSWAP, shelter, shoaling. Legacy had only a render texture |
| ENV-10 | Ship motion in the sea (heave, pitch, roll from waves; heel from wind) | 09 s2, 24 | ported | engine | ENV-09 | `Craft::step` |
| ENV-11 | Gun captain fires on the roll (down-roll hulls, up-roll rigs) | 09 s2, 10 s4 | partial | game | ENV-10 | `Fire::AtWill` documented "on the roll"; no up/down-roll doctrine per nation, no skill effect on timing |
| ENV-12 | Tides: height, almost nil in the Mediterranean | 09 s3 | ported | engine | | `Sea::tide`, M2+S2 harmonics, spring/neap |
| ENV-13 | Tidal streams in straits, Gibraltar inflow, Dardanelles outflow | 09 s3 | partial | engine | WLD-01 | stream and potential-flow currents exist; the named straits need a world |
| ENV-14 | Currents carry the ship (set and drift) | 09 s4 | ported | engine | | `Sea::current` fed into `Craft::step` |
| ENV-15 | Whirlpools, eddies at headlands | 24 | ported | engine | | `tachyon::sea::field` (not in legacy); game places none |
| ENV-16 | Depth from terrain compared with draught; grounding | 09 s5 | ported | engine | | `Sea::water_depth`, `CraftEvent::Grounded`, AI avoids shoals in `ai::sailable` |
| ENV-17 | Bottom type and holding ground | 09 s5 | missing | both | ENV-16, SEA-ANCH | |
| ENV-18 | Lead line: depth as knowledge, sung out by a leadsman | 09 s5, 08 | missing | game | ENV-16, CRW-09 | |
| ENV-19 | Day and night, light level, season calendar | 02 s1 | partial | engine | | `Clock`/`Daylight` in engine; game uses `glass::daylight(time)` only for the glass. No seasons |
| ENV-20 | Weather as a field: cloud, cloud shadow, rain, fog, damp quarters | 09 s6, 18 s2 | missing | engine | ENV-02 | `tachyon::weather` has rain; not wired into `Game`. Fog and mist are in (ENV-22), but the damp they want comes and goes for the whole sea at once (`Fog::damp`), not from quarter to quarter: that needs the field |
| ENV-21 | Rain wets men, spoils powder and slow match | 18 s2 | missing | both | ENV-20, LIF-03 | |
| ENV-22 | Fog banks and visibility in Koschmieder terms | 07, 09 s6 | ported | engine | | bs-011, `src/fog.rs`. A bank (`Bank`, the legacy `FogBank`) is a ragged ellipse lying across the wind, thick in its heart (one sees 50-200 m there) and thinning over its outer third, its top 12-40 m up and lower at its edges; it goes down the wind at 0.8 of its speed. The sight model takes it as `Murk`s (discs 230 m across, some dozens to a bank, made anew every tick: `Fog::murks`), and everybody looks through the same ones: the eye and the glass (`glass::air`), flags (SIG-06), lookouts (SGT-02), and gun captains: guns are not laid on a mark the fog hides and hold their fire at will (`glass::fog_hides`, `Ship.blind`; a broadside by order still goes), `p` is refused, and a splash in it is not called. A line over a bank's top is not in it, so a frigate's mastheads stand out of a low one that swallows a brig (`glass::look_at` looks for her hull, then for her upper masts). It comes by the legacy rule: damp comes and goes over hours from the seed (`Fog::damp`, over 0.68 about three hours in ten) and while it is damp and blows under 14 knots mist gathers (`Fog::mist`, the horizon in from 25 km to as little as 4) and a bank forms to windward every 10-22 minutes; a breeze over 14 knots tears a bank in ten or twenty minutes. The scenarios begin in 17 knots, so about one game in eleven sights a bank in its first hour; `--fog` lays one down in any of them. Drawn as a grey mass on the chart, a grey wall in the glass (sky over it), and the sea fading round your ship (her own decks only veiled). The strip says "a fog bank NNW, about 450 m" and "in the fog, we see about 90 m", the officer of the watch reports a bank and when it will be down on you, the fog closing round, and clear of it; the SHIP panel has the air in full. Tests `tests/fog.rs`. Engine-general (noted for Tachyon, not built). Not yet: damp that differs from place to place (ENV-20), the sun burning it off, bells and guns heard in it |
| ENV-23 | Barometer, seeing a blow coming | 09 s6 | missing | game | ENV-20 | |
| ENV-24 | Fish, birds, whales (shoals and gulls as sightings) | 24 | missing | engine | | |

## 2. Ship, hull and sailing

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| SHP-01 | Ship classes from data (cutter, gunboat, sloop, brig, frigate, 74, first rate) | 10 s1, 00 | ported | game | | `data/ships/*.yaml`, `src/data.rs` |
| SHP-02 | Rig types: ship, brig, fore-and-aft | 10 s1 | ported | game | SHP-01 | `data::Rig` |
| SHP-03 | Rates and which ships fight in the line | 10 s1 | ported | game | SHP-01 | `data::Rate`, `ShipClass::rating/stands_in_line` (first to fourth rates stand in the line). The line-of-battle behaviour itself is FLT-07 |
| SHP-04 | Deck plan at 1 m: hull narrowing to keel, bulwarks, planking | 07, 13 | ported | game | | `hull::build`, tapered waterlines |
| SHP-05 | Real internal levels: hold, orlop, gundecks, weather deck | 16 s7, ST s6.1 | ported | game | SHP-04 | `hull.rs` builds one level per covered gundeck plus the hold; legacy never had this |
| SHP-06 | Hatches and ladders between levels | 16 s7 | ported | game | SHP-05 | `hull.rs`, `movement::climb` on `<` `>` |
| SHP-07 | Gunports as openings; lower ports shut at sea, opened for action | 09 s1, 10 s1 | ported | game | SHP-05 | `Ship::assign` toggles port tiles |
| SHP-08 | Lower ports taking water when heeled in a blow | 09 s1 | partial | engine | ENV-10 | engine floods over a low rail/port; no deliberate "shut the lee ports" order |
| SHP-09 | Fittings: wheel, capstan, bowsprit, lanterns, hammocks, masts | 07, 13 | ported | game | SHP-04 | `hull::Kinds` |
| SHP-10 | Captain's cabin, wardroom, cockpit, galley, sick berth as rooms | 24 s"Captain mode", 10 s1 | ported | game | SHP-05 | `hull::Room`, `Layout::rooms`, `room_at`: boxes of her grid on the covered decks of ships of 25 m and over (captain's cabin right aft and the wardroom before it on the top covered deck, galley forward on it, cockpit aft and sick berth forward on the orlop; a boat has none). The look cursor says "in the ...". Rooms are named places only: nobody cooks, treats the wounded or dines in them yet (LIF-12, BOD-08). Test `tests/rooms.rs` |
| SHP-11 | Stores in the hold, powder in the magazine as items | 13 s"Items" | partial | game | SHP-05 | casks spawn in `hull.rs`; gun-side `powder`/`shot` are plain counters on `Ship`, not drawn from the casks |
| SHP-12 | Derived characteristics: displacement, metacentric height, canvas | 10 s6 | ported | game | SHP-01 | `ShipClass::displacement/gm/canvas` |
| SHP-13 | Stores capacity, crew required, roll period derived from design | 10 s6 | partial | game | SHP-12 | roll period is emergent from engine; stores not derived |
| SHP-14 | Refit/shipyard (re-arm, re-rig, re-copper), free ship designer | 10 s6 | missing | game | SHP-12, ECO-02 | |
| SHP-15 | Copper sheathing and fouling affecting speed | 10 s6 | missing | game | SHP-14 | |
| SHP-16 | Hull integrity as holes, below-waterline leaks, flooding by Torricelli | 02 s2, 15 limits | ported | engine | | `Craft` holes; `CraftEvent::Holed`; `water_inside`, foundering |
| SHP-17 | Pumps manned by crew, opposing flooding | 02 s2 | missing | both | SHP-16, CRW-10 | |
| SHP-18 | Carpenter plugs shot holes | 10 s3, 18 | missing | both | SHP-16, CRW-10 | engine `Craft::plug` exists; no crew job drives it |
| SHP-19 | Careening and beaching for repair | 02 s2 | missing | both | SHP-16, ENV-16 | |
| SHP-20 | Ship's boats: launch, cutter, jolly; towing, landing, abandoning | 02 s2 | missing | both | SHP-05 | |
| SAIL-01 | Sailing from sail and rudder forces rather than a polar | 00, 10 s2 | ported | engine | | `Foil` model in `Craft`; irons, leeway, inertia emerge. Replaces legacy polar curve |
| SAIL-02 | Helm with rudder needing way; way gathered and lost slowly | 08 pacing | ported | engine | SAIL-01 | |
| SAIL-03 | Quartermaster steers the ordered course; dead QM = nobody steers | ST s5 | ported | game | CRW-01 | `Ship::steer` |
| SAIL-04 | Sail ordered, then set by topmen at the speed they work | 08 pacing | ported | game | CRW-01 | `Ship::make_sail`, `Orders.sail`, `Ship.set` |
| SAIL-05 | Named sails (course, topsail, topgallant, royal, jibs, spanker) individually trimmed | 02 s2, 10 s1 | partial | game | SAIL-04 | one 0..1 plain-sail value mapped to canvas; fore-and-aft vs square foils exist. **The helm bug is fixed here** (19 Dec): `Ship::make_sail` set the sheet of a fore-and-aft sail from the angle of the wind's vector, not the angle it blows from, so on a run the boom was hauled amidships (no drive) and on the beat veered right out (backed); a cutter or gunboat, all of whose canvas is fore-and-aft, made 1 m/s on any point of sail and had no steerage way for her rudder. The boom now lies half way between the wind and the keel line (`(pi - abs(rel)) / 2`, 0.1 to 1.45 rad), as seamen set it; the headsails and spanker of the square-riggers use the same rule, so their old-scenario logs differ slightly. Test `tests/helm.rs` (every class makes way and answers the helm). Not yet: sails trimmed one by one, the boom flung over in a gybe (it swaps sides when the wind comes dead astern) |
| SAIL-06 | Fighting sail (clewing up courses) | 07, 08 | partial | game | SAIL-05 | `w`/`s` steps in quarters; no named fighting-sail setting or its sight benefit (SGT-09) |
| SAIL-07 | Yards braced to the wind | 07 | missing | game | SAIL-05 | foils trimmed, yards not shown braced |
| SAIL-08 | Tacking as a timed evolution that can fail (miss stays, in irons) | 10 s2, P1 | missing | game | SAIL-03, CRW-10 | irons arise physically; no "ready about" crew evolution |
| SAIL-09 | Wearing ship | 10 s2 | missing | game | SAIL-08 | |
| SAIL-10 | Heaving to | 10 s2 | partial | game | SAIL-05 | `Orders.heave_to` (`H`): the foretopsail (a cutter's jib) is laid aback against the rest (`Ship::make_sail`, foil angle flipped), headsails and spanker come in, topsails only (`HOVE_TO_SAIL` 0.4), and the quartermaster keeps her head 55 deg off the wind (not a lashed helm) on the tack she was on (`HOVE_TO_ANGLE`, `hove_side`). Frigates and ships of the line lose about 70% of their way (to ~1.2 m/s, ~0.45 of that the tidal stream) and lie 60-70 deg off the wind; brigs and sloops slow as much but fall slowly off (85-105 deg after five minutes) as the helm loses way. (The gunboat and cutter once hardly answered the helm even under ordinary orders; that was the sheet of their fore-and-aft sails, fixed 19 Dec, SAIL-05. Heaving to works for them now: a cutter or gunboat lets her main fly (`HOVE_TO_MAIN`, 0.15 of the canvas set) and lies to her backed jib, loses most of her way and heads about 60 deg off the wind, then falls off as the helm loses way, the cutter to about 90 deg and the gunboat to 115-120 deg after four minutes (not tuned). Test `tests/heave_to.rs`.) Test `tests/heave_to.rs`. Not yet: the evolution as timed crew work (SAIL-08), an AI mission to heave to (CAP-04), a lee drift figure |
| SAIL-11 | Reefing topsails | 10 s2, 18 s2 | missing | game | SAIL-05 | |
| SAIL-12 | Over-canvassing: sprung masts, split sails, capsize | 09 q1, 10 s6 | missing | both | ENV-04, SAIL-05 | open design question 09 q1 |
| SAIL-13 | Sail handling aloft as acted work (loosing, furling, topmen can fall) | ST s6.3 | missing | game | SAIL-05, CRW-10 | |
| SAIL-14 | Standing and running rigging as damageable objects; dismasting | 02 s2, 10 s1 | missing | game | SAIL-05, DMG-08 | |
| SAIL-15 | Boxhauling, club-hauling off a lee shore | 10 s2 | missing | game | SAIL-08, SEA-ANCH | |
| SAIL-16 | Lee shore and sea room as a danger | 10 s2 | partial | game | ENV-16 | grounding exists; AI avoids shoals; no lee-shore warning or master's advice |
| SAIL-17 | Hull speed, hull drag, wave-making resistance | 10 s6 | ported | engine | | `Craft::step` |
| SEA-ANCH | Anchor: order, 14 s to let go, 75 s to weigh, will not hold under sail | 22 s"The anchor" | missing | both | SHP-09, CRW-10 | |
| SEA-MOOR | Docking as anchoring within a boat's pull of the mole | 22 | missing | game | SEA-ANCH, WLD-04 | |
| SEA-SPRING | Springs on the cable to turn a ship at anchor | 09 s5 | missing | game | SEA-ANCH | |
| SEA-DRAG | Dragging anchor in a gale | 09 s5 | missing | game | SEA-ANCH, ENV-17 | |

## 3. Crew data and generation

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| CRW-01 | Every man a creature with body, needs, station | 11 s"Who is aboard", ST s1 | ported | both | | `crew::embark`; engine `life` supplies creatures |
| CRW-02 | Whole establishment generated; only some embarked (cap 220 / 130) | 11, ST s5 | partial | game | CRW-01 | generated but not embarked above the cap; the legacy kept the rest as simulated `Below` |
| CRW-03 | Backgrounds driving skill, age, devotion (10 + officer) | 11 s"Generation" | partial | game | | `crew::BACKGROUNDS`: skills and age only; devotion, drink and traits missing |
| CRW-04 | Fifteen skills incl. the ones for every role | 11 | ported | game | | `crew::SKILLS` |
| CRW-05 | Roles assigned by skill in quarter-bill proportions | 11 | ported | game | CRW-04 | `crew::company` |
| CRW-06 | Generated names with meanings (people, ships) | 14 | ported | engine | | `tachyon::lang::Culture`; `Person.meaning`, `Ship.meaning` |
| CRW-07 | Generated language blending, mutation, lexicon, families | 14 | ported | engine | | `tachyon::lang` |
| CRW-08 | Place and nation names from the language | 14, 12 | partial | engine | WLD-01 | engine can; the game names no places |
| CRW-09 | Rank and role set: master, boatswain, gunner, carpenter, purser, surgeon, cook, lookout, master's mates, captains of the tops | 10 s3 | partial | game | CRW-05 | `crew::appoint` (before the gun bill, from the waisters, no dice): Surgeon and Cook from 50 hands, Master and Boatswain from 100, Purser from 250, each trained for the post (medicine, cooking, navigation, rigging raised to a professional's level, more with years at sea). They stand where their trade is: surgeon in the cockpit, cook in the galley, purser in the wardroom (cockpit at quarters, to help the surgeon), master with the officers, boatswain with the topmen (`Ship::room_post`, `station_of`); the boatswain turns out and cuts free like a bosun's mate; the rest are non-combatants and embark ahead of the gun crews. Glyphs `&` `b` `+` `c`. Test `tests/warrants.rs`. Still missing: the standing gunner (the name `Gunner` is taken by gun crew), lookouts, master's mates, captains of the tops; nobody does the surgeon's or cook's work yet (BOD-08, LIF-12) |
| CRW-10 | Task and job scheduling (auto-routed repair jobs to free hands) | 00, 02 s3 | missing | both | CRW-01 | engine `life::mind::Task` is a base; no naval job board (pump, plug, splice) |
| CRW-11 | Personality traits (bravery, temper, sociability, discipline, ambition, honesty, optimism, resilience) | 11 s"The data" | ported | game | CRW-03 | `crew::Traits` (sociability, temper, ambition, honesty, optimism, resilience) beside `bravery` and `discipline` |
| CRW-12 | Allegiance (nation, cause, captain, ship) | 11 | partial | game | CRW-03 | `crew::Allegiance` (cause, captain, ship); nation waits on WLD-05 |
| CRW-13 | Cravings (drink dependence, tobacco) | 11, 18 | ported | game | CRW-03 | `crew::Cravings` (drink, tobacco) from sea years and resilience; nothing consumes them yet (LIF-07, DIS-03) |
| CRW-14 | Biography: dated events from history and from the sim | 11, 12 s"History" | partial | game | WLD-05 | `Person::story()` is one line |
| CRW-15 | Nicknames from extreme traits | 11 | ported | game | CRW-11 | `crew::nickname`, shown in `Person::story()` |
| CRW-16 | Crew mix of 70% home culture and 30% others | 14 | ported | game | CRW-06 | `crew::company` takes a `Culture` (verify exact mix) |
| CRW-17 | Skill growth with practice | 02 s3 | partial | game | CRW-04 | `crew::practise` (diminishing returns, slower with age); only rounds fired train gunlaying and gunnery so far (`Ship::discharge`) |
| CRW-18 | Roles by trade glyph; you are the only `@` | 08 | ported | game | CRW-05 | `Role::glyph` |
| CRW-19 | Women and non-combatants aboard | ST s7, 11 q3 | missing | game | | open design question, undecided |
| CRW-20 | Superstition as a light trait | ST s7, 11 q2 | missing | game | CRW-11 | open question |

## 4. Life aboard

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| LIF-01 | Two watches, watch below really below and asleep | 18 s1 | partial | game | CRW-01 | `Ship::assign` flips on four-hour blocks; watch below goes to hammocks (`Task::Sleep`). Core and idlers always on deck |
| LIF-02 | Dog watches and bells (eight bells, half-hour glass) | 18 s1, 08 | missing | engine | LIF-01 | engine `Clock` has hours; no bell or dog-watch rotation |
| LIF-03 | Sleep paying off fatigue ~6x; day rest a third | 18 s1 | partial | engine | LIF-01 | engine `life::needs` has fatigue/sleep; rates not tuned to legacy |
| LIF-04 | Beat to quarters overrides sleep; owed sleep after | 18 s1 | ported | game | LIF-03 | `assign(true)` wakes everyone |
| LIF-05 | Meals at fixed hours from the real casks | 18 s1 | missing | game | SHP-11, LIF-03 | stores spawn but nobody eats them |
| LIF-06 | Short commons felt as grievance | 18 s1, 22 | missing | game | LIF-05, PSY-01 | |
| LIF-07 | Grog at dinner and supper; rum from the puncheon | 11, 18 | missing | game | LIF-05, CRW-13 | |
| LIF-08 | Short allowance (`r`) and splicing the mainbrace (`G`) | 22 | missing | game | LIF-07 | |
| LIF-09 | Hunger, thirst, fatigue as decaying needs | 02 s3, 11 | partial | engine | | engine `life::needs` supplies them; drill reads fatigue; no ship-side feeding |
| LIF-10 | Station bills per evolution (tack, reef, anchor, fire, boarding) | 10 s3 | partial | game | CRW-05 | quarter bill, and the boarding bill (`melee::turn_out`, BRD-07); no tack, reef, anchor or fire bills |
| LIF-11 | Hammocks piped up and stowed in the netting | 18 s1 more | partial | game | | hammock kind exists as the bed; no stowing |
| LIF-12 | Galley and cook actually cooking; galley fire put out at quarters | 18 s1 more, 10 s3 | missing | game | CRW-09 | |
| LIF-13 | Idlers' own work; officers' routine | 18 s1 more | missing | game | CRW-09 | |
| LIF-14 | Watch-and-watch as punishment | 18 s1 more | missing | game | LIF-01, DIS-01 | |
| LIF-15 | Sick list and surgeon's rounds | 18 s1 more | missing | game | BOD-08 | |
| LIF-16 | Clearing for action (bulkheads down, sand, nets, boats streamed) | 10 s3 | partial | game | SHP-07 | quarters opens ports and mans stations; no bulkheads/sand/nets |
| LIF-17 | Time compression: sleeping as time skip, passage fast-forward | 24 s"Captain mode", 09 q3 | partial | game | | `, .` gives 0.5x..32x; no turn-in-until-morning |

## 5. Body and surgeon

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| BOD-01 | Body with parts, wounds, bleeding, death by blood loss | 11 s"Body", 18 s3 | ported | engine | | `tachyon::life::body` (tissue layers, organs, `fatal`); different model from legacy 12-part list |
| BOD-02 | Capabilities (grip, reach, stand, walk, see) taxed by pain and blood | 18 s3 | ported | engine | BOD-01 | `Body::capacities`; drill reads them in `Ship::physique` |
| BOD-03 | Shot and splinter wounds into bodies | 15, ST s1 | ported | game | BOD-01 | `game::wound`, `splinters` |
| BOD-04 | Fracture, splint, artery cut, tendon cut, tourniquet, infection per limb | 18 s3 | partial | engine | BOD-01 | wound kinds exist in engine; tourniquet/splint/infection as treatment states are not wired (CLAUDE: "engine work in `life/body`") |
| BOD-05 | Death on collapse (~33%) and heart stop (~45%) | 11 | ported | engine | BOD-01 | |
| BOD-06 | Bodies stay where they fell | 13 | ported | game | BOD-01 | checked and tested: the engine moves neither the dead nor the senseless; `melee.rs` and the cutters leave the fallen alone (see BRD-06). Tests `tests/melee.rs` and `tests/people.rs` (a man killed by shot lies where he died, counted among the dead). Not yet: the dead thrown over the side, carried below (BOD-08) |
| BOD-07 | Heart rate and pulse reported | 11 | partial | game | BOD-01 | `crew::pulse_bpm`, `Ship::pulse` (work, pain, blood lost); not shown in the roster or inspect panels yet |
| BOD-08 | Surgeon, cockpit, wounded carried below, queue | 18 s3 plan, ST s6.2 | missing | game | SHP-10, CRW-09, BOD-04 | |
| BOD-09 | Operations as timed work that can fail: tourniquet, binding, extraction, amputation | 18 s3 | missing | both | BOD-08, CRW-10 | |
| BOD-10 | Infection and fever over days; invalided home | 18 s3 | missing | engine | BOD-04 | |
| BOD-11 | Pain remedies (laudanum, rum) | 18 s3 | missing | game | BOD-08 | |
| BOD-12 | Permanent consequences, re-weighting skills after loss of a limb | 18 s3 | ported | game | BOD-01, CRW-04 | `crew::Losses` (hands, feet, eyes; a severed forearm or shin takes the hand or foot, `crew::losses_of`), `Person::lost`, `Person::lose` and `Ship::take_stock` (every 4 s, logged): skills are re-weighed once, for good, by trade (`Losses::keeps`: one hand halves a topman's work, two nearly end it; an eye costs the marksman and lookout; command is not in the hands). The live capacity effects (grasp, moving) were already read by the drill and melee. Not yet: invalided home (BOD-10), a prosthesis, regained use by practice. Test `tests/people.rs` |
| BOD-13 | Scarring and recovery curves | 18 s3 | missing | engine | BOD-01 | `Body::step(heal)` exists; no long-term curves |

## 6. Psyche, discipline, morale

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| PSY-01 | Psyche state (morale, stress, anxiety, depression, confidence, fear, grievance) | 11 s"Psyche" | partial | both | CRW-01 | **Stand-in only**: `melee::will` is one number per man, from bravery and discipline less pain, blood lost and fatigue, used only in hand-to-hand (below). Fear from gunfire is now stored (`Person.fear`, PSY-02); no other stored psyche, no events, no ship aggregate; the engine `mind` still has none of these |
| PSY-02 | Fear from gunfire within 400 m, scaled by bravery | 11 | ported | game | PSY-01 | `Person.fear` (0..1): `Ship::hear_bang` from `Game::tick` and `hits`: every gun fired by another ship (1.0), a ball striking home (1.5), a ball in the sea (0.5) frightens men within 400 m (`crew::fright`: nearer more, `1.2 - bravery`; her own guns do not, that is PSY-05). It fades by itself, faster in the disciplined (`fear_after`, 40-70 s). Effects: lowers will to fight in hand-to-hand (`melee::will`), and slows the drill (skill x `1 - 0.5 flinch`, `flinch` = fear less discipline's share). `Ship::dread` is the ship's mean. Tests `tests/fear.rs`, `melee::tests`. Not yet: shown in the roster, morale aggregate (PSY-06), the other events (PSY-05) |
| PSY-03 | Feelings with fade times and diminishing returns | 18 s4 | missing | engine | PSY-01 | general, move to engine |
| PSY-04 | `appraise(event, weight)` through character | 18 s4 | missing | both | PSY-03 | |
| PSY-05 | Events hooked up: gunfire, struck, shipmate hurt, own broadside, shot home, fed, soaked, slept | 18 s4 | missing | game | PSY-04 | |
| PSY-06 | Ship morale aggregate and mutiny risk | 11 s"Ship morale" | missing | game | PSY-01 | |
| PSY-07 | Mutiny led by ringleaders, not a ship-wide number | 18 s4 plan | missing | game | PSY-06, CRW-11 | |
| PSY-08 | Desertion in port, sullen refusals | 11 s"What uses this" | missing | game | PSY-06, WLD-04 | |
| PSY-09 | Relationships: messmates, particular friends, hated officers | 18 s4 plan | partial | game | CRW-01 | `crew::Ties` on every man (`crew::bind`, at the end of `company`, from its own random stream): a mess (captain alone, officers together, people in messes of 8 within a watch), a mutual particular friend from his own mess (more sociable men choose first, like with like by age and honesty), and, for hot-tempered, undisciplined or pressed men, a hated officer. `crew::weight(people, a, b)` says how much what befalls b weighs on a (friend 1.0, messmate 0.5, shipmate 0.1, hated officer -0.5). Data only: nothing yet reads it (needs PSY-01, PSY-04, PSY-05); ties are indices into the roll of his own ship. Test `tests/people.rs` |
| PSY-10 | Memory of events carried (famous action, flogged once) | 18 s4 plan | missing | game | PSY-04, CRW-14 | |
| PSY-11 | Expression: sullen work, cheering, flinching | 18 s4 plan | missing | game | PSY-01 | |
| DIS-01 | Flogging as an event with fear and anger edges | 02 s3, 18 s4 | missing | game | PSY-04 | |
| DIS-02 | Stopping grog, disrating, extra duty, promotion, prize shares | 02 s3, ST s7 | missing | game | PSY-04, LIF-07, ECO-04 | |
| DIS-03 | Drink as coping: theft from the spirit room, drunk at quarters | 11 q1, ST s7 | missing | game | CRW-13 | open question |
| DIS-04 | Courts martial | 05 P7 | missing | game | DIS-01 | |

## 7. Gunnery

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| GUN-01 | Guns typed by pounder, carronade flag, mass, muzzle speed, crew size | 10 s4, 02 s4 | ported | game | SHP-01 | `data::Battery` |
| GUN-02 | Nine-step drill by numbered stations | 17 s1 | ported | game | CRW-01 | `drill::DRILL`, `Ship::drill` |
| GUN-03 | Step time from skill, fatigue, physique, weight, hands | 17 s1 | ported | game | GUN-02, BOD-02 | `drill::step_time` |
| GUN-04 | Covering another man's station, 20% slower | 17 s1 | ported | game | GUN-02 | `own_station` flag |
| GUN-05 | Job dropped when its man falls; next man resumes the step | 17 s1 | ported | game | GUN-02 | |
| GUN-06 | Rate of fire emerges from the above (no constant) | 17 s1 | ported | game | GUN-03 | `tests/game.rs` `the_drill_sets_her_rate_of_fire` |
| GUN-07 | Reload on a timer for crewless or below-deck guns | 17 s1 | partial | game | SHP-05 | covered-deck guns have crews in the port; no timer path for far fleets (no LOD) |
| GUN-08 | Powder from the magazine, served out at quarters, deducted | 17 s2 | partial | game | SHP-11 | `Ship.powder`/`shot` counters decrement per step; no cartridges carried up, no charge by calibre |
| GUN-09 | Boys/powder monkeys carry cartridges as people who can be killed | 17 s2, ST s6.3 | missing | game | GUN-08, CRW-10 | |
| GUN-10 | Guns run dry and say so | 17 s2 | ported | game | GUN-08 | `GunState.waiting` ("no powder", "no shot") |
| GUN-11 | Gun captains lay their own pieces, solving elevation against real ballistics | 16 s6 | ported | both | GUN-02 | `Ship::lay` on `tachyon::ballistics` |
| GUN-12 | Range misjudged by skill; error re-rolled per lay | 16 s6 | ported | game | GUN-11 | `GunState.judged`. Since 19 Dec the error is mostly a lasting one: the battery reckons the range of each new mark out by up to ~16% at the worst (`Ship::judging`, `Judging.bias`, drawn once per mark from how well her gun captains judge, `Ship::range_bias`) and keeps it until the fall of shot corrects it (GUN-20); each gun captain adds an eye of his own (about a third as much, re-rolled per lay). The whole is no bigger than before; it is no longer all fresh noise 
| GUN-13 | Training arc ±12 deg, elevation limits | 16 s6 | ported | game | GUN-11 | `drill::MAX_TRAIN/MAX_ELEV/MIN_ELEV` |
| GUN-14 | Aim at the foot of walls, hull for ships | 16 s6 | partial | game | WLD-07 | ships only; no walls |
| GUN-15 | Named target (`x` on look cursor), obeyed after comprehension delay 6 s + 26 s x (1 - skill) | 16 s5 | partial | game | GUN-11 | The delay is in: a new `Orders.target` is heard by each gun captain in his own time, `drill::heed_time` = 6 s + 26 s x (1 - gunlaying) (`GunState.heed`, `Ship::hear_orders`, `told`); until then the gun keeps its lay and does not fire at the new mark (broadside orders still go off). The man is the gun's captain, or the lowest-numbered of the crew left. Test `tests/heed.rs`. `n` still cycles the next enemy; no look-cursor targeting (`x`) |
| GUN-16 | Gun that cannot bear lays on what it can | 16 s5 | partial | game | GUN-15 | |
| GUN-17 | Fire modes: hold, at will, broadside ripple | 02 s4, 08 | ported | game | GUN-02 | `Fire::{Hold,AtWill,Broadside}`; ripple bow to stern in `Ship.ripple` |
| GUN-18 | Round shot flying under gravity and drag, ricochet off water | 15 s"The ball" | ported | engine | | `tachyon::ballistics`, `projectile` |
| GUN-19 | Fall-of-shot preview (`p`) by the gun captain, precision by skill, arc in glass and track on chart | 21 s"fall of shot", 20 s2 | partial | both | GUN-11, SGT-01 | `p` (`fall::preview`, `fall::predict`): at quarters, with a mark named, the gun that bears and is loaded and laid on her (`Ship::gun_to_bear`: ready, heed past, trained within 0.12 rad) answers: a dry run of the real flight (`tachyon::ballistics::trajectory`: the same drag and muzzle speed, the elevation she is laid at, the ship taken level because he fires on the roll) says where it comes down, how far off, how long in the air, how high at the top, and `Verdict`: through her hull, through her rigging (m above her deck), over her, short of her (m) or wide of her. His spread is a quarter of the range for a raw gun captain and a twentieth for a crack one (`fall::spread`). It creates nothing and moves nothing (tested). Drawn on the chart: the track (`-` skimming, `.` up), an `x` at the splash and the words, for 25 s (`Ui.preview`). The preview agreed with the ball really fired to within a few metres (to ~25 m on a shallow descent where the waves lift the surface). Not yet: the arc through the glass (the chart has it), the sea-surface height in the dry run (it takes a flat sea at the tide), a ripple fired at once (it goes as she lies, not level). Tests `tests/fall.rs`, `tests/chart.rs` 
| GUN-20 | Fall-of-shot reports after firing ("over, two cables") | 21 s"next time", 20 s2 | ported | game | GUN-18, CAP-02 | Each ball fired is forecast (`Game::expect_fall`: the same dry run, a point every quarter second, filed as a `Forecast`); when it is due down `Game::resolve_falls` takes it, unless it would have struck some ship (`fall::judge` says hull or rigging: the strike is told in the log) and the spotter notes how far it fell over (+) or short (-) of her mark as that mark lies now and how far to the right or left (`fall::miss`, `Ship.spotted`). After 1.5 s the volley is called as one (`Ship::call_fall`): "Fall of shot: Over, about 2 cables, and to the right of her (4 balls)." (to the log of the ship you command; every ship has her own spotter). What he calls is as good as his eye (`fall::blur`: the best lookout aboard, a twentieth out at best, two-fifths at worst), and the gun captains **use it**: the battery's reckoning of the range of that mark is moved by a part of what was called (a quarter at the worst gun captain's skill to six-tenths at the best, clamped at 30% of the range), so the guns walk their fire on. This is the same for the enemy's ships and your consorts. Only balls that miss are called, so against a ship with her hull above the water most calls are "short" (a flat shot at her strikes). Tests `tests/fall.rs`. Nothing is called when fog hides the splash or the mark (bs-011). Not yet: smoke or the dark hiding a splash from the spotter, a call of a ball that skipped and then struck 
| GUN-21 | Solver for a given range with roll modelled; "lay for her waterline" | 21, 20 held back | partial | game | GUN-11, ENV-10 | Roll is the largest error in the gunnery: a degree of roll is a hundred metres or more at a thousand, and fire as they bear used to wait only for her to be within two degrees of level (`roll.abs() < 0.035`). Now a gun captain waits for as near level as his skill lets him, two degrees for a raw hand and about 0.8 degree for a master (`drill::roll_window`). Not yet: laying for a point (her waterline, her rigging) rather than the hull, a gun captain who allows for the roll he will fire at, the steady heel of a ship under sail (it is part of the roll, so a heeled ship fires on the up-roll) 
| GUN-22 | Ammunition types: chain, bar, grape, canister, double shot | 10 s4, 02 s4 | missing | both | GUN-18, DMG-08 | `Shot`/`Battery` carry round shot only |
| GUN-23 | Heated shot (shore batteries) | 10 s4 | missing | game | GUN-22, FIR-01 | |
| GUN-24 | Raking: shot down the length of a ship | 10 s4, 02 s2 | partial | game | DMG-01 | emerges from hit cells on a real deck grid; no sectional hull accounting or doctrine |
| GUN-25 | Weather gage: smoke blinding the leeward ship, heel pointing guns | 10 s5 | partial | game | ENV-10, SGT-07 | smoke murks are in; no heel doctrine |
| GUN-26 | Dismounted guns | ST s1 | ported | game | DMG-01 | `game::hits` marks `GunState.disabled` |
| GUN-27 | Bow and stern chasers, guns firing ahead | 10 s5 | ported | game | GUN-13 | `drill::Arc` per gun (`GunSlot.arc`, set in `hull::build` from her place along her length): guns in the forward or after 22% of her may train 60 deg off the beam toward her head or her wake (`CHASE_TRAIN`), the rest keep 12 deg. `Ship::lay`, the ready check and `fire` use it. Dead ahead (and astern) stays shut. Test `tests/chasers.rs`. Not yet: a bow port that is never fouled by her own stem, chasers shown differently in the ORDERS panel |
| GUN-28 | Hold fire, fire on the roll, choice of ammunition per gun | 17 s6, ST s8 | missing | game | GUN-22 | |
| GUN-29 | Gun smoke puffs with muzzle momentum drifting downwind | 07 | ported | engine | | `Game.smoke` murks plus engine gas/projectile |
| GUN-30 | Crews working one gun by hand (player does every step) | 15 s"Working the gun" | missing | game | GUN-02, UI-07 | legacy `sim/actions.py` |

## 8. Damage, fire, structures

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| DMG-01 | Hull hits resolved per cell against material, with energy | 13, 15 | ported | engine | | `Craft::take_hits`, `ShotEvent` |
| DMG-02 | Materials with toughness, flammability, splinter tendency, density | 13 s"Structure" | partial | both | DMG-01 | `hull::materials()` has oak and deal (plus engine materials); copper, canvas, hemp, stone, earth to add |
| DMG-03 | Splinters from oak hits wound nearby men | 15, 02 s4 | ported | game | DMG-01, BOD-03 | `game::splinters` |
| DMG-04 | Integrity per tile shown (damaged planks, holes) | 13 | ported | engine | DMG-01 | |
| DMG-05 | Look cursor reports "pine planking, splintered (43%)" | 13 | partial | game | DMG-04 | `screen::look_at` |
| DMG-06 | Hull sectioned (bow/waist/stern, port/starboard) integrity | 02 s2 | partial | game | DMG-01 | emergent from the grid, not tabulated |
| DMG-07 | Material connections: a struck timber drags its neighbours | 16 s8, ST s6.5 | missing | engine | DMG-01 | |
| DMG-08 | Rigging and spar hits (chain shot, shot-away lines, torn sails) | 10 s1, 02 s2 | missing | both | SAIL-14, GUN-22 | |
| DMG-09 | Object skeletons: named parts ("left curtain wall", "foremast") | 16 s4, ST s6.7 | missing | engine | DMG-01 | generic part graph is engine work; naval part names are game |
| DMG-10 | Orders and reports in terms of parts ("attack the magazine") | 16 s5, ST s6.7 | missing | game | DMG-09, GUN-15 | |
| DMG-11 | Ship reports her own damage ("hurt" 0..1 from water, men, guns) | 19 s3 (signal 8) | ported | game | DMG-06 | `ai::hurt` is reported by signal 8 (SIG-10): a log line with the water in her, guns dismounted and her men, and 12 or 8 flown back by how hurt she is |
| FIR-01 | Fire on a ship: spreading by flammability, burning | 13 s"Next", ST s6.6 | missing | both | DMG-02 | `tachyon::flames`/`heat` exist; no ignition source in game |
| FIR-02 | Fire-fighting (buckets, pumps, flooding the magazine) | 10 s3 | missing | game | FIR-01 | |
| FIR-03 | Magazine explosion | ST s6.6 | missing | both | FIR-01 | `projectile::explode` ready in engine |
| FIR-04 | Fire ships | 09 s1 | missing | game | FIR-01 | |
| STR-01 | Voxel walls of 0.5 m blocks: energy penetration, cracks, arching, crushing, collapse, rubble | 15 s"The wall" | missing | engine | | engine cells are 1 m; half-metre blocks are an engine decision |
| STR-02 | Dust, rubble, spall as atmosphere kinds | 15 s"Dust and smoke" | missing | engine | STR-01 | |
| STR-03 | Fortresses and batteries as garrisoned structures | 13 s"Fortresses", 02 s4 | missing | both | STR-01, WLD-04 | |
| STR-04 | "A ship is a fool to fight a fort" falling out of the numbers | 02 s4 | missing | game | STR-03 | |
| STR-05 | Collapse toppling rather than dropping | 15 limits | missing | engine | STR-01 | |
| STR-06 | Shot bouncing along a deck; splinter cone from masonry | 15 limits | missing | engine | | |
| ITM-01 | Items as entities with contents, stowage, condition | 13 s"Items" | partial | engine | SHP-11 | engine `things` supports it; ship stores are a few kinds, no contents |
| ITM-02 | Period ration scales and victualling from complement and cruise | 13 | missing | game | ITM-01 | |
| ITM-03 | Consumption, spoilage, theft, resupply | 13 s"Next" | missing | game | ITM-02, LIF-05 | |
| ITM-04 | Shot garlands emptied by firing, refilled from lockers | 13, 17 s2 | partial | game | GUN-08 | counters only |
| ITM-05 | Look cursor reports a cask's contents | 13 | missing | game | ITM-01 | |

## 9. Boarding and contact

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| BRD-01 | Tile-exact collision between hulls, damage by closing speed | 13 s"Collision" | ported | engine | | `craft::collide`, `game::collide_ships` |
| BRD-02 | Fouling: a slow meeting (closing < 1.2 m/s) with rails meeting leaves the ships locked at the contact, moving as a pair (mass-weighted velocity and yaw, fixed relative pose); hard collisions still knock apart | 13, ST s8 | ported | both | BRD-01 | `foul.rs`, `Game::collide_ships`/`foul_step`; engine-general (for Tachyon, not built): rigid-pair constraint between crafts and a slow-contact event |
| BRD-03 | Cutting free: `c` orders it; up to 8 hands per ordering ship go to the rail nearest the contact and cut (60 man-seconds, by strength, fatigue, seamanship; only men at the rail count; AI captains order it after 45 s, but not while one of their own men is on her deck); pair then parts with a 30 s no-refoul cooldown | ST s8 | ported | game | BRD-02 | `Ship::send_cutters/cut_work`, `Orders::cut_free`; no axes/grapnel items, no cutting under fire modifiers yet |
| BRD-04 | Gangways between rails; boarders cross | 13 | ported | game | BRD-02 | `board.rs` `cross`: a man leaves one ship's scene and appears at a free weather-deck cell by the other's rail, keeping body, wounds and fatigue; one man each 0.8 s. No gangway objects or grapnel items; the crossing is a transfer at the rail, not a walked plank. Engine-general (for Tachyon, not built): moving a creature between scenes |
| BRD-05 | "Boarders away" picking best fighters; marines' musketry | 13, 10 s5 | ported | game | BRD-04, CRW-04 | `crew::boarding_party` (marines first, then by melee, nerve, discipline; never captain, officers, helm, gun captains, boys; a quarter of the able hands, 4..24), `board::step`; `B` key, `Orders::boarders_away`; marines at the rail fire for 14 s before the crossing (hit chance from musketry, wounds via `game::wound`). AI captains with at least 80% of the enemy's fighters send theirs after 8 s fouled, and put off cutting free 60 s. Fighting on the deck is BRD-06 |
| BRD-06 | Melee by skill and fear, wounding real body parts | 13 | ported | game | BRD-04, BOD-01 | `melee.rs`, run each tick per ship by `Game::melee_step`; see "Melee model" below. Men of different factions on one deck close and strike with cutlass, boarding pike, bayonet or fists, and may fire one pistol; every blow that lands goes through `game::wound` and `Body::strike` (cut, pierce, break, sever, organ), so what wounds and kills is the body model's. The fallen (dead or `out`) stay where they fall and are left alone. Who goes to meet the enemy by trade; defenders turning out in order is BRD-07 |
| BRD-07 | Defenders turning out | 13 | ported | game | BRD-06 | `melee::turn_out` (every 3 s while the enemy is on the weather deck): the boarding bill turns out topmen, waisters and mates first, then gunners (never gun captains, officers, helm, boys or the player), two defenders for every boarder less those already out; they leave their posts for the nearest boarder, by ladder if need be (`Fray::turned_out`). The AI side is in CAP-04; see "Boarding AI and the turn-out bill" below |
| BRD-08 | Striking colours | 10 s5 | ported | game | | AI `Mission::Struck` and `S S` for the player; an AI captain also strikes when the deck is lost (BRD-07). A struck ship's men lay down arms: `melee::step` calms the ship, boarders stand where they are. A prize crew then takes her when boarders are on her deck (BRD-09) |
| BRD-09 | Prize crews, prizes sailed to port, prize money | 02 s6, 10 s5 | partial | game | BRD-08, ECO-04 | First form (19 Dec): `Game::prize_step`, after the end is judged, takes a ship that has struck while fouled with two or more able boarders of the ship she struck to on her deck (`board::foreigners`): `take_prize` puts the best seamen of them in charge (`ship::prize_crew_size`: a tenth of her complement, three to twelve, the best by seamanship and leadership first, the senior the prize master), who are her people now (`Person::home` cleared, so a recall does not call them), gives her her captor's colours (`Ship.faction`), a captain from the prize master (`ai::command`: a prize keeps station `PRIZE_GAP` 150 m astern of her captor, guns held, never at quarters, no signals) and calls the rest of the boarders home. Her own people are prisoners: the struck ship's men have laid down their arms (`melee::step`) and stay calm. She still counts as struck, so nobody fires on her. Test `tests/prize.rs`. Not yet: prisoners confined or put in irons, her guns and stores counted, a prize sailed to a port, prize shares (ECO-04); the game still ends the moment the last enemy strikes, so a lone prize is taken after the end (it shows in headless runs, and in a squadron fight while others fight on) 
| BRD-10 | Home ship memory for crossing men | 13 | ported | game | BRD-04 | `Person::home` (ship he belongs to, while aboard another), `Person::crossed` (his kept place on his own roll); belaying `B` calls them back to the old place; shown as "foreign" and "across" in the crew panel. Prisoners and men left behind when ships part stay foreign |

### Melee model (BRD-06), as built in `src/melee.rs`

How tachyon creatures attack (`Species::Attack`, `Life::attack`): a weapon is a blow of a kind and force; the engine rolls a flat hit chance, picks a part by size and calls `Body::strike`. Broadside keeps the blow and the body but decides the hit by skill.

- **Who fights.** Every tick, on each ship with men of two factions alive and on their feet (boarders keep their own faction; see `board::cross`), each man looks for the nearest foe on his deck. Marines, topmen, waisters, bosun's and carpenter's mates and officers go to meet the enemy within 12 cells; gun crews, the quartermaster and boys hold their posts and fight what comes to them or has struck them (for 8 s). The player's own man (`Control::Player`) strikes back but is never moved or broken. Only so many blades reach one man (a man beset by blows takes no more attackers for a moment), and a man closing with the enemy takes a moment to find his man before his first blow.
- **Arms** (`Person::arms`, dealt from the man's own random stream by trade): officers cutlass and (nine in ten) a pistol; marines bayonet (one in seven a pistol); boys fists; the rest cutlass (two in three) or boarding pike (one in three), one in eight with a pistol. Blow, force before strength and skill, seconds between blows: cutlass edge 55, 1.6 s; pike point 75, 2.2 s, reach 2 (clumsy at arm's length); bayonet point 65, 2.0 s; fists blunt 25, 1.4 s. A pistol (point 150, once, within 3 cells, then dropped) uses `musketry`.
- **Who strikes whom.** Chance to land a blow = 0.40 + 0.8 x (striker's `melee` x his condition - defender's `melee` x his), clamped 0.06 to 0.94, plus 0.15 for a defender who is running (who also guards at half skill). Condition = hands (`caps.grasp`) and legs (`caps.moving`) x consciousness x (1 - half his fatigue) x a fear factor (0.7 to 1.0 by will). Equal men hit 40% of the time; a master (0.9) against a landsman (0.1) 94%. A blow's force = weapon x (0.7 + 0.3 x grip) x a spread x (0.8 + 0.4 x skill). Every swing tires the striker (+0.006 fatigue) and the man parrying (+0.003), slows his next blow, and practises `melee`. Forces were set against `Body::strike` so a cutlass severs a limb on a few blows in a hundred and a thrust reaches an organ on about one in five.
- **Will to fight (a stand-in, not a morale model).** `melee::will` = 0.2 + 0.55 bravery + 0.25 discipline - 0.35 x fear x (1 - 0.6 discipline) (PSY-02) - 0.09 x pain - 0.9 x blood lost - 0.2 x fatigue. Below 0.30 a man loses heart: he stops striking and walks off to the place farthest from the foe within 8 cells (cornered, he fights on); he rallies after at least 8 s once will is back above 0.40. Nothing else feeds it: not comrades falling, not the captain, not numbers, not gunfire (PSY-02, PSY-05, PSY-06). Boarders called home (`B` belayed) walk to the rail and strike only what is in reach on the way.
- **Staying where they fall.** Dead and senseless men are left on the deck at the cell they fell (the engine moves neither); fighters step over to the nearest living foe, and `Ship::assign` and the cutters leave engaged men alone. The log tells of each man who goes down or is killed, who broke and ran, and the worst wounds; lesser hits go to the ship's notes.
- **Tests**: `tests/melee.rs` (a duel's outcome follows skill; each weapon makes its own wounds; the fallen lie where they fell; a frightened wounded man breaks and runs; a pistol is fired once; boarders fight on a fouled pair and are recalled under fire). Headless: `cargo run --release -- --scenario action --bench 900 --auto --alongside --board --log` (the `line` scenario, as asked, shows no melee in 300 s: the ships do not foul).
- **Not yet**: surrender and quarter given, wounded men carried below or tended (the surgeon), the dead thrown over the side, fighting in the tops or on ladders and below decks as a deliberate action, weapons dropped or taken up from the fallen, armour and shields (none), muskets reloaded in the press.

### Boarding AI and the turn-out bill (BRD-07), as built in `src/melee.rs`, `src/ai.rs`, `Game::foul_step`

- **The bill turns out.** `melee::step` looks at the weather deck every 3 s (`Ship::turnout_cool`). With the enemy on it, `turn_out` marks topmen, waisters, bosun's mates and carpenters, then gunners, until twice the boarders' number are out (men already out and on their feet count). Gun captains, officers, helm, boys, boarding parties and the player are never turned out. A turned-out man seeks the nearest boarder on the weather deck from wherever he is (up the ladders, by the engine's path-finding), is not sent back to station by `Ship::assign`, and goes back to his station when no enemy is left on his feet aboard (`calm`). Guns left uncrewed stop firing, as they should.
- **Missions** (`ai::Mission`): `Board(id)` when the nearest enemy is within 1500 m, crippled (hurt over 0.45, e.g. guns out and men down) or has under half our fighters, we have at least 80% of her fighters, our own hurt is under 0.35 and the captain's dash is over 0.45 (once begun he keeps at it while she is over 0.3 hurt and he under 0.5). He steers straight for her with guns on until 60 m, canvas at 0.35 under 400 m and off under 120 m so the meeting is slow enough to foul (`foul::FOUL_SPEED`); the existing fouled-pair rules then send his boarders after 8 s. `Repel` whenever an enemy stands on his weather deck: sail off, no cutting free (`foul_step` skips the AI's cut-free order while he repels), the bill does the rest. He strikes (`Mission::Struck`, `ship.struck`) when the deck is lost: three or more boarders, at least two more than twice his own men on that deck, for 12 s plus up to 30 s more for a bold captain (`Captain::lost_for`, `ai::LOST_SECS`). A struck ship's men lay down arms.
- **Contact** now carries `hurt` and `fighters` so a captain can judge a stranger.
- **Not yet**: Board is only chosen by the captain nearest the enemy ship (no coordinating a pair); no boarding nets or defensive preparations; no refusal of quarter; when the loser strikes the winner's boarders other than the prize crew are called home, and a prize crew takes her (BRD-09, 19 Dec; no prisoners confined, no prize sailed to a port); a crippled captain who flees outruns a boarder at equal speed (the chase never ends).
- **Tests**: `tests/boarding_ai.rs` (the bill turns out a topman and a gunner from below but not the gun captain, and the gunner reaches the weather deck; a lone captain against eight boarders repels, then strikes; a bold captain lays a crippled brig aboard in two of three seeds). Headless: `cargo run --release -- --scenario action --bench 1200 --auto --alongside --board --log --seed N`.
- **Odd outcomes seen** (run log): ships cut apart while their parties are still fighting aboard, stranding men "foreign" (fixed for AI captains on 19 Dec: one does not order his ship cut free while a man of his is on her deck; a player can still do it); `odds` and `line` seldom reach the rail in half an hour of play (one foul in eight runs, no boarding), so the odds/line scenarios do not exercise this yet; a lone boarder-seeker can circle at 40..100 m without ever fouling.

## 10. Captains, AI, signals, fleet

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| CAP-01 | Captain mind from his own person: skill, wit, aggression, caution | 19 s2 | ported | game | CRW-04 | `ai::Captain::from` |
| CAP-02 | Discipline parameter: obeying disliked signals, order expiry | 19 s2 | partial | game | CAP-01, SIG-03 | `Captain.discipline` (from his own person) says how long a signal holds him (`Held.left`, SIG-09: expiry) and is shown as "obedience" in the SIGNALS panel. Obedience is unconditional: no refusal of a signal he dislikes (SIG-08) |
| CAP-03 | Wit sets how often he thinks (3 s to 17 s) | 19 s2 | ported | game | CAP-01 | `ai::command` |
| CAP-04 | Missions: hold, station, engage, chase, withdraw, close, heave to | 19 s2 | partial | game | CAP-01 | `Mission::{Cruise,Engage,Flee,Chase,Board,Repel,Station,Struck}`: Board and Repel (bs-006, BRD-07), Chase (CAP-11), Station on a signal (SIG-03, CAP-10). No hold; heave to only as an order a signal gives (signal 10) |
| CAP-05 | Decision order: signal, haul-off check, admiral's order, odds, engage/chase/station | 19 s2 | partial | game | CAP-04 | haul-off and odds yes; signal and admiral steps no |
| CAP-06 | Laying course: closing on a slant, taking the weather gage, holding the chosen range | 19 s2 | partial | game | CAP-04, ENV-01 | engage at a range; no deliberate weather gage |
| CAP-07 | Captain knows only what his own contacts show | 19 s2 | ported | game | SGT-02 | bs-011: `Game::known_to` gives each captain (your lieutenant too) only what his ship's book has (SGT-02): ships in sight as they are; one lost to sight where she should be by her last course and speed, for three minutes (`ai::RECKON`), and he steers by that; then nothing, and he gives her up. He does not strike to a ship that has lost him. In fog it can be used: in the fog demo, turn away once it hides you and the frigate finds you about two cables further off (six seeds: 780-940 m and nobody hurt in ten minutes, against 380-560 m and up to 38 hurt holding on). On a clear day he sees what he saw before (seven benches match bs-010 line for line). What he knows of a ship in sight (how hurt, how many fighters) is still the truth. Test `tests/fog.rs` (`a_captain_who_loses_you_steers_by_reckoning_and_then_gives_you_up`) |
| CAP-08 | Orders only through the player's own controls | 19 s2 | ported | game | CAP-01 | AI sets `Orders` |
| CAP-09 | Breaking off when beaten (hull, casualties, morale) | 19 s2 | partial | game | CAP-04, PSY-06 | `ai::hurt` without morale |
| CAP-10 | Station keeping, line ahead | 19, 10 s5 | partial | game | CAP-04 | `ai::keep_station` (`Mission::Station(ship, gap)`), taken on signal 2 (a line by ship number, `LINE_GAP` 200 m between ships) or 7 (`HAIL_GAP` 100 m astern): steers for the place `gap` metres astern of the leader, takes her heading near it, matches her speed by canvas, with slack from his skill (40 m at 1.0, 160 m at 0.0), and fights as the guns bear. Only on a signal: no captain forms a line unbidden (FLT-07); a place to windward is not beaten up to, for there is no tacking yet (SAIL-08), so he holds the tack he is on; the leader's heading and speed are the true ones while she is in sight, and reckoned for three minutes after (CAP-07). Test `tests/signals.rs` |
| CAP-11 | Chase, stern chase, lightening ship | 10 s5 | partial | game | CAP-04 | `Mission::Chase` (`ai::chasing`): a captain not much hurt (<0.35) chases a ship further than 700 m that is standing away from him at over 2 m/s (the part of her velocity along our line), keeping at it while she stands off at 0.5 m/s and until she is within 450 m, then Engage takes over. He crowds on all sail, steers for where she will be, but holds her 35 deg on the bow (`CHASE_YAW`) so the bow chasers (GUN-27) bear (dead ahead they do not), quarters inside 2200 m, fires at will inside 1500 m. `Contact` now carries her velocity. Test `tests/chase.rs`. Not yet: lightening ship, giving up a hopeless stern chase, using the weather gage |
| CAP-12 | Cutting out, doubling, breaking the line | 19 s5, 10 s5 | missing | game | CAP-10 | |
| CAP-13 | Captains with names, records, favourites | 19 s5 | missing | game | CRW-14 | |
| SIG-01 | Code book of numbered signals | 17 s3, 19 s3 | ported | game | | `signals::BOOK` (12 flags and effects), `hoist_seconds`, `hold_seconds`, `Addressee`; hoisting, reading and obeying are SIG-02..09 |
| SIG-02 | Hoisting takes a hand and 8-20 s | 17, 19 | ported | game | SIG-01, CRW-09 | `Orders.signal` (a `signals::Request`) is taken up by `Ship::signal_work`: a hand is found (`Ship::signal_hand`: a midshipman for choice, else a lieutenant, the master, the boatswain, his mates, a waister or a boy, the better seaman first; never the captain, a gun's crew, a man in a fight or on loan from another ship) who bends on and hoists in `signals::hoist_seconds(seamanship x (1 - half his flinch))`, 8 s for the best and 20 for a landsman (`Hoisting`). If he falls the next man begins it again from the start; with nobody fit it waits (`Ship.asked`); a struck ship makes none. The flags then fly (`Flying`) for 120 s at most (`lower_at`), coming down 10 s after all it was made to have answered. The hand does not walk to a locker: the time is his work at the halliards. Tests `tests/signals.rs` |
| SIG-03 | Signals mean orders (1-12 table) | 19 s3 | partial | game | SIG-01, CAP-05 | `ai::Captain::hear` takes the number that an AI captain of her own side has read (SIG-04, SIG-11) and holds him to it for `hold_seconds(discipline)` (SIG-09); he acts when he next thinks, so a dull captain is late (`Held.understood`), and it comes before his own judgement in `decide`. Carried out: 1 engage with +0.25 dash (`Captain::dash`); 2 form line (`Mission::Station`, 200 m astern of her that signalled for the first ship in the line, 400 for the second, by ship number); 3 all sail; 4 nothing; 7 within hail (`Station`, 100 m astern); 8 report damage (SIG-10); 9 discontinue (`Mission::Flee`); 10 anchor (hove to with her guns quiet: no anchor yet, SEA-ANCH); 11 prepare to board (+0.3 dash, `Mission::Board`); 12 well done (the men lose 0.15 of their fear, a stand-in for PSY-04). Not carried out: 5 and 6 (tack in succession, wear together: SAIL-08, SAIL-09); the admiral's order as a step of his decision (CAP-05); refusal (SIG-08). The player's own ship is a man and obeys by himself. Test `tests/signals.rs` |
| SIG-04 | Addressed to one ship or the squadron | 19 s3 | ported | game | SIG-01 | `signals::Addressee` on every `Request` and `Flying` (`Ship(n)` or `Squadron`; the panel's left and right): a ship of her own side that it is made to answers it (`Flying.answered`) and her captain acts on it; a ship it is not made to makes it out (`read_by`) and does nothing; the flags come down once everyone it was made to has answered. Test `tests/signals.rs` |
| SIG-05 | Read after a delay set by lookout skill and range | 17 s3 | ported | game | SIG-01, SGT-02 | Every ship that can see the flags reads them after `signals::read_seconds(range, best lookout)`: 3 s plus range/100 x (1.5 - her best lookout's skill) seconds (about 8 s at half a mile for a good lookout, about 50 at two miles for a poor one). The time counts only while the flags are plain enough (`glass::look_flag`: a 4 m hoist at her trucks seen from the reader's masthead through a x8 glass, clarity 2 or more) so smoke across the line, haze, the dark, the sea's curve or a hull in the way stop it (`Game::signal_step`, `Ship.reading`). The reader is the ship, through her best lookout. Tests `tests/signals.rs` |
| SIG-06 | Legibility through fog and smoke | 17 s3 | ported | game | SIG-05, ENV-22 | Through the sight model (`glass::look_flag`, from the reader's masthead to the hoist at the maker's trucks): powder smoke across the line, a fog bank (bs-011), the haze or mist, the dark and the curve of the sea stop the flags being read, and the seconds a reader needs do not run while they do. A bank lower than the line from masthead to masthead does not: the lookouts read over it though neither deck can see the other. The SIGNALS panel says who cannot make your hoist out and that it is the fog, and when it comes down unread the log says "No. 7 comes down: the Mylou never made it out for the fog". Tests `tests/fog.rs` (`flags_are_not_read_through_a_fog_bank`, `flags_are_read_over_a_bank_lower_than_the_mastheads`, `a_hoist_still_flying_is_read_once_the_fog_has_passed`), `tests/signals.rs` (smoke) |
| SIG-07 | Misreading by dull signal midshipmen | 19 s3 | ported | game | SIG-05 | `signals::misread`: when a ship has made a hoist out (`Game::made_out`) her reader may take it for its look-alike (1 and 7, 2 and 12, 3 and 8, 4 and 9, 5 and 6, 10 and 11, `signals::confused_with`). The chance is set by her best lookout and how plain the flags show (`misread_chance`: about a quarter for a dull reader at the edge of sight, hardly ever for a keen one). What she thinks she read is what the log tells you, what `made_out` keeps and what her captain obeys (a misread 3 for 8 makes him report his damage instead of crowding sail). The flagship does not learn of it. Tests `tests/signals.rs`, `signals::tests` 
| SIG-08 | Refusal by bold, undisciplined captains | 19 s3 | missing | game | SIG-03, CAP-02 | |
| SIG-09 | Orders expire after 60-360 s | 19 s3 | ported | game | CAP-02 | `Held.left` runs down from `signals::hold_seconds(his discipline)`, 60 s for the loose to 360 for the strict, and then he is his own man again (`Captain.held` cleared; a ship hove to by the signal is put under way). Test `an_order_holds_a_captain_for_as_long_as_his_discipline_says_and_then_lapses` |
| SIG-10 | Report damage answered from the ship's state | 19 s3 | ported | game | SIG-03, DMG-11 | Signal 8: the captain who understands it puts a line in the log from the ship's own state (water in her in tons, guns dismounted, men fit, hurt and dead) and hoists the answer to the ship that asked, 12 if she is little hurt (`ai::hurt` under 0.25) else 8 (`signals::damage_reply`); an answer is read but never obeyed, so two captains cannot answer each other for ever (`Request.reply`). Test `report_your_damage_is_answered_in_the_log_and_by_flags_that_nobody_obeys` |
| SIG-11 | Enemy can read flags but does not obey | 19 s3 | ported | game | SIG-01 | `Game::made_out`: a ship of another side that makes the flags out is only counted in `Flying.read_by` and `Ship.made_out`; only an AI captain of her own side to whom it is made hears it. The enemy AI makes no signals of its own yet. Test `the_enemy_makes_out_your_flags_and_does_nothing_about_them` |
| SIG-12 | Flags visible at the masthead; enemy hoists readable through the glass | 20 s4 | missing | game | SIG-01, SGT-01 | The chart marks a ship flying flags ("[No. 3]" beside her name) and the SIGNALS panel draws your own hoist as coloured blocks; the flags are not drawn at the mastheads in the ship pane or in the glass, and the glass report does not name them |
| SIG-13 | Popham's telegraphic code and compound signals | 19 s5, 10 s5 | missing | game | SIG-01 | |
| SIG-14 | Repeating frigates relaying down the line | 10 s5, 00 | missing | game | SIG-05 | |
| SIG-15 | Semaphore as the only remote channel; orders take time to arrive | 00, 02 s5 | missing | game | SIG-01 | |
| FLT-01 | Squadron: consorts under AI captains | 19, P3 | partial | game | CAP-01 | `Scenario::Squadron` (`--scenario squadron`, menu "A squadron"): your sloop with two brigs in company, against two brigs. The consorts have captains of their own and are commanded by signal (SIG-03); `odds` still has only the enemy's consort. The cutter and gunboat were left out of it because they barely answered the helm; that bug is fixed (SAIL-05, 19 Dec), so they can join a squadron now, but the mix is unchanged until you say which you want. No fleet hierarchy (FLT-03), no switching ship (FLT-02) |
| FLT-02 | Switching which ship you are aboard | P3 | missing | game | FLT-01 | |
| FLT-03 | Fleet command hierarchy (divisions, flag officers) | 04 s"Rank", 19 s5 | missing | game | FLT-01 | |
| FLT-04 | Full-fidelity simulation of off-screen ships | 00, 02 s5 | partial | engine | | every ship in a `Game` ticks fully; no world-scale LOD |
| FLT-05 | Admiralty orders as missions | 19 s5 | missing | game | CAM-01 | |
| FLT-06 | Simulation LOD for far fleets | 13 s"Performance" | missing | engine | FLT-04 | |
| FLT-07 | Line of battle, rating rules (ships of the line do not fire on frigates) | 10 s1, s5 | missing | game | CAP-10 | |

## 11. Sight and knowledge

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| SGT-01 | The glass (`t`): first-person view along a bearing, x10, 7 deg | 16 s2, 21 | ported | both | | `glass.rs` over `tachyon::sight` |
| SGT-02 | Contact records: seen, topsails, lost, last-known position | 07 s"Contacts" | ported | game | SGT-01 | `contacts::Book`, one to a ship (`Game.books`), written up every tick (twice a second) by `Game::look_out` from what her lookouts see (`glass::lookout`: the masthead and the deck, by eye, through haze, mist, fog, land, other hulls, the curve of the sea and the dark; not powder smoke, which they see over): `Hull`, `Topsails` (hull down, or her masts over a low bank), `Lost` after 3 s unseen, with her last place, course and speed, and found again after 2 s together. The captains (CAP-07) and your chart (UI-03) go by it, and your lookouts tell the log: "We lose the Dosdas in the fog: last seen bearing E by S, about 5.5 cables", "... is in sight again", "Sail ho!" for one never seen. On a black night a bare hull is seen at three cables and a ship under sail at a mile or two (so in an ordinary game that lasts until dark, distant ships are lost at nightfall). Tests `contacts::tests`, `tests/fog.rs`. Not yet: contacts passed from ship to ship by signal |
| SGT-03 | The eye (`T`): 70 deg, no magnification | 16 s2 | ported | game | SGT-01 | |
| SGT-04 | Glass held relative to her head, tilting, reticle, TAB holds a ship, `f` ahead | 21 s"glass", ST | ported | game | SGT-01 | |
| SGT-05 | Bearings in points, aspect words, range in cables | 21 s"The words" | ported | game | SGT-01 | `glass::relative_words`, `aspect_words`, `range_words` |
| SGT-06 | Identification report "a brig, hull up, bearing NNE, about 150 m" | 16 s2 | ported | game | SGT-01 | `glass::report` |
| SGT-07 | Smoke, fog, haze as extinction; hull down by earth curvature | 07 | ported | engine | | `sight::Air`, `Murk`, horizon. Since bs-011 every look follows its line through murk exactly, tops and all (`glass::look_through`, `fog::chord`; the engine's own takes a murk whole or not at all), masts are looked for over it (`glass::look_at`), and the glass draws smoke and fog the same way (`glass::veil`) |
| SGT-08 | Two-height target test: masts seen over a low islet | 07 | ported | engine | SGT-07 | `sight::look` |
| SGT-09 | Own canvas blinds the forward view; fighting sail clears it | 07 s"What blocks" | missing | both | SAIL-06 | |
| SGT-10 | Own ship exempt from glass and deck-view occlusion | 16 s2, 23 | ported | game | SGT-01 | glass omits own ship |
| SGT-11 | Raising the glass takes time; walk mode put down | 16 s2 | partial | game | SGT-01 | `t` leaves walk mode; no raise delay (noted in `glass.rs`) |
| SGT-12 | Masthead lookout (`o`), first call after ~6 s | 07 | partial | game | SGT-02, CRW-09 | bs-011: an eye at the masthead (`glass::mast_eye`, 0.85 of the height of her trucks) keeps the ship's contacts with the officers on deck (SGT-02) and calls what he loses and finds. Not yet: his view (`o`), the seconds his first call takes, and the man himself (he is no one of the company, so he cannot be shot, sleep or have poor eyes) |
| SGT-13 | Lookout reports with accuracy by skill; asking the lookout or master | 16 s2, ST s6.6 | missing | game | SGT-12 | |
| SGT-14 | Telescope tells weather coming to windward | 24 s"Telescope" | partial | game | ENV-20 | bs-011: the glass shows a fog bank as a grey wall and says "A fog bank that way, about 300 m off, its top about 20 m above the sea" (`glass::fog_that_way`). No squalls, cloud or rain to see yet |
| SGT-15 | Map memory (seen/unseen/remembered) | 07 s"Views" | missing | engine | | |
| SGT-16 | Charted vs seen coasts; charts that can be wrong | 07, 12 s"Next" | missing | game | WLD-01 | |
| SGT-17 | Dead reckoning, noon sights, navigator/master reckoning | 08 s"How a captain knew" | missing | game | WLD-01, CRW-09 | |
| SGT-18 | Fall-of-shot report from the spotter | 16 s2 | ported | game | GUN-20 | The call of GUN-20: the spotter is her best lookout (`Ship::best_lookout`), who tells how far over or short and to which side, as plainly as his eye lets him (`fall::call`, `fall::blur`) 
| SGT-19 | Sight tracing no finer than 1 m, cached | 08 pacing | ported | engine | | engine-side concern |
| SGT-20 | Bodies obstruct the near view but not distant sighting | ST s5 | partial | engine | | |

## 12. Interface

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| UI-01 | Command screen: ship pane, chart, status strip, panel, footer | 08 s"Layout" | ported | game | | `screen::draw` |
| UI-02 | Ship pane bow-up with auto-fit zoom | 08 | partial | game | UI-01 | bow-up; zoom is the engine's `MapView`, no 2x2 sub-cell fit logic confirmed |
| UI-03 | Chart pane, north-up, ships from knowledge | 08, 07 | ported | game | SGT-02 | bs-011: drawn from your own ship's book (SGT-02): ships in sight as they are; one lost to sight is a `?` where she was last seen, with how long ago ("Dosdas, 3 min ago"); one never seen is not there. Flashes, splashes, smoke and shot are drawn only as far as they show through fog, and the fog is drawn as a grey mass (ENV-22). The strip, the ORDERS panel and the glass go by the same. Land is drawn whether seen or not (SGT-15). Test `tests/fog.rs` (`the_chart_draws_the_fog_and_puts_a_query_where_she_was_last_seen`) |
| UI-04 | Status strip: time, heading in points, wind in Beaufort and relative, sail, quarters | 08 | ported | game | | `screen::points`, `beaufort`, `wind_on`, `sail_words`; three rows since bs-010: conning (the wind she feels, puffs and all), the weather (`screen::weather_line`: "wind S by W, force 5, veering, freshening; a puff", and the fog when there is any: "in the fog, we see about 90 m"), orders. The SHIP panel (5) opens with the wind in full (`screen::wind_report`) |
| UI-05 | Panels: LOG, CREW, ORDERS, SIGNALS, SHIP, KEYS | 08 | ported | game | UI-01 | `Panel`, keys `1` to `6` and Tab (the SIGNALS panel is 4, as in legacy 08; SHIP and KEYS moved up to 5 and 6) |
| UI-06 | SIGNALS panel | 08, 19 s4 | ported | game | SIG-01 | `screen::Panel::Signals` (key `4`): the book with the chosen signal lit (up and down), `Made to:` the squadron or one ship in company (left and right), Enter makes it (`Ui::signal_key`, so the player's hand is `Orders.signal`); what a hand is hoisting and what flies, in words and as coloured blocks, one flag to a digit; who has made it out and who has answered; the last flags you made out; and your squadron, each captain with his skill, wit, dash, caution and obedience, what he is doing and how long your order still holds him (`draw_signals`). The ORDERS panel and the chart ("[No. n]") show the flags too. Tests `tests/signals.rs` |
| UI-07 | Walk mode: be the captain, `e` actions | 08 | partial | game | CRW-01 | walk, look, climb ladders implemented; no `e` contextual action list |
| UI-08 | Look cursor: person, tile, cask details | 08 | partial | game | UI-01 | `look_at` for place and person |
| UI-09 | CREW roster with 15-skill grid and person sheet | 08 | partial | game | CRW-04 | roster with find-him; skill grid and full sheet limited |
| UI-10 | Roster sorting, filtering, picking a man to order | 08 still | missing | game | UI-09 | |
| UI-11 | Z levels: PgUp/PgDn slices; time-stopped free scroll, walk when live | 16 s7 | partial | game | SHP-05 | levels exist and are viewable; the stopped/live rule not enforced |
| UI-12 | Deck view as a slice at the standing level | 23 | ported | engine | UI-11 | |
| UI-13 | Pause (planning mode); pause also stops the captain | 23, 07 | partial | game | | `space` pauses; planning-mode "reveal everything" has no equivalent |
| UI-14 | Time speed control | 08 | ported | game | | `, .` |
| UI-15 | Binnacle strip, dog-vane, masthead pennant, log-line, bell, sail-plan table | 08 s"How a captain knew" | partial | game | UI-04 | heading in points and wind words only; no card, log-line, bells or sail table |
| UI-16 | Instruments as crew reports with delay and error | 08 | missing | game | UI-15, SGT-13 | |
| UI-17 | One-row instrument band in the ship view | 20 s3 | missing | game | UI-15 | |
| UI-18 | Relative-bearing ring, fore-and-aft line and beams on chart; line of fire with aspect | 21 s"The chart" | ported | game | SGT-05 | `screen::draw_chart`: dotted out from her, her fore-and-aft line ahead (bright, every cell, marked `ahead`) and astern, her beams and the four-point diagonals (fainter) (`screen::RAYS`); when a mark is named a line of `+` runs out to her with her bearing in points, her range and how she lies written at her end of it (`screen::guns_on`). The dots and the line fill only open sea (`open_water`): never a hull, a coast, a name or another mark. Test `tests/chart.rs` 
| UI-19 | Guns-on line in status strip "guns on Vigilante stbd beam, 480 m, broadside (port)" | 21 | ported | game | SGT-05 | The status strip carries it straight after the helm (`screen::guns_on`: "guns on Dexo 3pt stbd bow, 1140 m, lbd bow"); the ORDERS panel still shows the mark's bearing, range and angle too 
| UI-20 | Orders menu in period language ("Hands to make sail", "Wear ship") | 08 still, 10 s3 | missing | game | SAIL-08 | |
| UI-21 | Two logs: immediate log and the ship's journal as a document in the cabin | 24 s"Two logs" | partial | game | SHP-10 | LOG panel only |
| UI-22 | Charts as documents on the table | 24 | missing | game | SHP-10, WLD-01 | |
| UI-23 | Three named modes (master, captain, telescope), mode shown on screen | 24 s"three modes" | partial | game | | `Mode::{Command,Walk,Look,...}` exists; master-mode inspector missing |
| UI-24 | Level-view cursor that opens a man's sheet | 24 | missing | game | UI-11, UI-09 | |
| UI-25 | Talking to a man as an activity | 24 | missing | game | PSY-01 | |
| UI-26 | Front-door menu, scenario list, help generated from the key table | 22 s"front door" | ported | game | | `main_menu`, `screen::KEYS` |
| UI-27 | Terminal diffed renderer, palette, layout | 03 | ported | engine | | `tachyon::draw`, `backend::term` |
| UI-28 | Sea rendering from the model (waves, shading) | 20 s5, 09 | ported | engine | ENV-09 | |
| UI-29 | Sub-tile art at 1, 2, 3+ cells per metre | 24 s"What was broken" | partial | engine | | |
| UI-30 | Sub-metre lattice lock to her grid (no bulwark shimmer) | 20 s0, 24 | ported | engine | | her grid never turns in the engine ("bow-up view never shimmers" per `craft.rs`) |
| UI-31 | Sea and ship drawn with weather: cloud shadow, rain streaks | 20, 09 | missing | engine | ENV-20 | |
| UI-32 | Fixed ticks locked to clock; uncapped draw | 08 pacing | ported | engine | | `tachyon::app::run` |
| UI-33 | Text and HTML snapshots, headless bench | 07 | ported | engine | | `--snapshot`, `--bench` |

## 13. Tutorial, scenarios, sandbox

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| TUT-01 | Tutor: lessons that pass on the ship's own state | 22 | missing | game | | |
| TUT-02 | Mission 1: handling (wheel, binnacle, sail, points, anchor, port) | 22 | missing | game | TUT-01, SEA-ANCH, WLD-04 | |
| TUT-03 | Mission 2: squadron and signals | 22 | missing | game | TUT-01, SIG-03 | |
| TUT-04 | Mission 3: ship against ship (identify, beam, quarters, word, fall of shot) | 22 | missing | game | TUT-01, GUN-19 | |
| TUT-05 | Mission 4: squadron in action from a distance | 22 | missing | game | TUT-03, FLT-01 | |
| TUT-06 | Mission 5: stores and the state of your people | 22 | missing | game | TUT-01, LIF-08 | |
| TUT-07 | Scripted student proving each course finishable | 22, 17 s5 | missing | game | TUT-01 | |
| TUT-08 | Eleven-lesson original course | 17 s5 | missing | game | TUT-01 | |
| SCN-01 | Scenario library with captions and machine-checked checkpoints (29) | 07, ST | partial | game | | 5 scenarios, no checkpoint harness; Rust tests instead |
| SCN-02 | Duels and fleets: action, frigates, odds, line, free | ST | ported | game | SHP-01 | `game::Scenario` |
| SCN-03 | Sandbox with casks, scuttlebutt, hulk and wall to shoot | 17 s4 | missing | game | ITM-05, STR-01 | |
| SCN-04 | `gun_vs_wall` and demo | 15 | missing | game | STR-01, GUN-30 | |
| SCN-05 | HTML replay export of scenarios | 07 | partial | engine | | `--snapshot` for one frame |
| SCN-06 | Boarding, fog, hull-down, night, strait, squall, fleet scenarios | 07, 09 | partial | game | various | listed in doc 07 table. Fog is in (bs-011): `Scenario::Fog` (`--scenario fog`; the Fog demo, `--demo fog`), after the legacy `fog_bank`: your sloop and a brig in company, a frigate coming down on you, and a bank that takes the brig, then you, and goes by. Boarding has a demo. The rest are missing |
| SCN-07 | Generated home port scenario | 12 | missing | game | WLD-04 | |
| SCN-08 | Tests playing scenarios through | ST s4 | partial | game | | `tests/game.rs` (6), `tests/glass.rs` (3) |

## 14. World and campaign

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| WLD-01 | Generated geography: basin, strait, peninsulas, islands, archipelago | 12, 04 | missing | both | | `tachyon::make::{atlas,worldgen}` exist; the Mediterranean-specific shape is a game recipe |
| WLD-02 | Bridge from a world map to scenes at any zoom | 12 | missing | engine | WLD-01 | |
| WLD-03 | Depth field with shelf and shoal noise | 04 s3 | partial | engine | WLD-01 | scenarios use a hand-written `depth()` |
| WLD-04 | Ports placed by harbour quality, sized, some fortified | 12, 04 | missing | game | WLD-01 | |
| WLD-05 | Nations, cultures per region, territory, governments | 12 | missing | game | WLD-04, CRW-07 | |
| WLD-06 | 155-year history: wars, treaties, battles, sieges, admirals, plague | 12 | missing | game | WLD-05 | |
| WLD-07 | Fortresses on the coast | 13, 12 | missing | both | STR-03 | |
| WLD-08 | Player nation as an outside sea power with few bases | 12, ST s5 | missing | game | WLD-05 | |
| WLD-09 | Naming your captain, ship and nation | 11, 12 | missing | game | | |
| WLD-10 | Biographies from world history (veteran of this world's battles) | 12, 11 | missing | game | WLD-06, CRW-14 | |
| WLD-11 | Settlement histories | 12 | missing | game | WLD-06 | |
| CAM-01 | Campaign structure: start in a sloop, patrol and escort, open campaign | 04 s"Campaign" | missing | game | WLD-08 | |
| CAM-02 | Rank and widening command scope | 04 | missing | game | CAM-01 | |
| CAM-03 | Succession on death: next officer takes over | 04 | missing | game | CRW-14 | |
| CAM-04 | Loss condition when no officer is left | 04 | missing | game | CAM-03 | |
| CAM-05 | Strategic AI moving enemy fleets and reinforcing ports | 04 s"Notes" | missing | game | WLD-06 | |
| CAM-06 | Campaign chart pane at 10-40 km per cell | 12 s"Next" | missing | game | WLD-01 | |
| CAM-07 | Time compression for passages | 09 q3, ST s7 | partial | game | LIF-17 | |
| CAM-08 | Navigation across open water, courses plotted by wind | P4 | missing | game | WLD-01, SGT-17 | |
| ECO-01 | Port resupply of food, water, powder, shot, cordage, sailcloth | 02 s6 | missing | game | WLD-04, ITM-02 | |
| ECO-02 | Repair tiers: careen vs dockyard | 02 s6 | missing | game | SHP-19 | |
| ECO-03 | Crew replacement: volunteers, press gangs | 02 s6 | missing | game | WLD-04 | |
| ECO-04 | Prize money and trade goods | 02 s6 | missing | game | BRD-09 | |
| ECO-05 | Supply as real stock, consumed by crew and combat | 02 s6 | missing | game | ITM-03 | |
| ECO-06 | Climate and seasons over the world | 12 s"Next" | missing | engine | WLD-01 | |
| ECO-07 | Deeper history: rulers, dynasties, living famous captains | 12 | missing | game | WLD-06 | |
| ECO-08 | Language families, dialects, interpreters | 14 s"Next" | missing | engine | CRW-07 | |

## 15. Architecture and engine

These belong to Tachyon or are decisions already taken; listed for completeness.

| id | mechanic | source | status | side | depends on | where / note |
|---|---|---|---|---|---|---|
| ARC-01 | Data-oriented entities and systems (ECS) | 01 | ported | engine | | replaced by Tachyon `Things`/`Scene` |
| ARC-02 | Fixed-step clock, seeded named RNG streams, determinism | 01 | ported | engine | | `tachyon::rng`, `clock`, `SECS = 0.5` per tick |
| ARC-03 | Event bus | 01 | ported | engine | | `SceneEvent`, `CraftEvent`, `LifeEvent` |
| ARC-04 | Two coordinate spaces: sea space and ship grid | 00, 01 | ported | engine | | `Craft` grid never turns |
| ARC-05 | One spatial query seam | 07 | partial | engine | | `sight::look` and `Scene`, not one unified query |
| ARC-06 | Systems read, views never mutate; headless sim | 01 | ported | engine | | |
| ARC-07 | Ship data in YAML with sources noted | 00 | ported | game | | flat subset parser in `data.rs` |
| ARC-08 | Save and load | 01 s"Save format", 04 | missing | engine | | not started in either repo |
| ARC-09 | Compiled hot-path escape hatch | 01 | ported | engine | | whole stack is Rust |
| ARC-10 | Every ship simulated to the same fidelity as the player's | 00, 02 s5 | ported | game | | one `Ship` type for all |
| ARC-11 | Simulation LOD for far entities | 13 s"Performance" | missing | engine | FLT-06 | |
| ARC-12 | Orders not puppetry; rate of fire not a number; honest "not simulated yet" | CLAUDE.md, 17 | ported | game | | design rule, upheld in `ship.rs` |
| ARC-13 | Terminal-native renderer; web or native backends possible | 03 | ported | engine | | `backend/` split |
| ARC-14 | Legacy Python tree to be deleted once ported | CLAUDE.md | partial | game | this ledger | `legacy/` still present; nothing removed here |

---

## Notes for whoever picks this up

- **Check first**: rows marked "verify" or with a hedge (CRW-16, BOD-06, UI-02, UI-30) were judged from code skim, not a run. Confirm before relying on them.
- **Biggest unported cluster**: squadron command and tutorials (FLT-*, TUT-*), and the rest of signals (refusal SIG-08, Popham's code SIG-13, relays SIG-14, semaphore SIG-15). The knowledge records they hang off (SGT-02) exist since bs-011: every ship keeps a book of what her lookouts see, and captains and the chart go by it. Nothing passes a contact from one ship to another yet: "Enemy in sight" (signal 4) still tells its reader nothing.
- **Engine already ahead of the legacy**: sea state, tide, currents, whirlpools, ship motion, below-deck levels with ladders, flooding. Do not re-implement these in Broadside; ENV-09/10/12/14 are done.
- **Engine-side work to hand to Tachyon** (noted only): ENV-02/05/06/08/20 (wind field, wind shadow, weather in `Game`), PSY-03 (feelings), BOD-04/10/13 (limb treatment, infection, recovery), DMG-07/09 (material connections, part graphs), STR-01/02/05/06 (half-metre voxel walls and collapse), FIR-01/03 hooks, SGT-15 (map memory), LIF-02 (bells), WLD-02/03, ECO-06, ARC-08 (save/load), ARC-11/FLT-06 (LOD). Also noted by bs-002 (fourth pass): following a leader at an offset (`ai::keep_station`: steer for a moving place, match her speed by canvas) is general steering and could sit in Tachyon beside `craft`, as could the sight test for a small bright target at a masthead (`glass::look_flag` is a call to `sight::look` with a hoist as the target, nothing new for the engine). Also noted by bs-002: `crew::losses_of` (which hands, feet and eyes a body has lost, by walking the part tree) and the `Ties` of messmates, friends and grudges are general, and would sit better in `life/body` and `life/mind` once Tachyon wants them; here they are game-side stand-ins. Also noted by bs-008 (19 Dec): `ShotEvent::Splash`, `Ricochet`, `Struck` and `HitThing` carry no owner (the `Shot` has one), so the game forecasts each ball itself with `ballistics::trajectory` to know whose splash is whose (`Game::resolve_falls`); the engine could tag the events with the shot's owner and offer a dry run that meets bodies and the real sea surface (`trajectory` takes a flat floor, which is out by tens of metres on a shallow descent), which would give the preview, the spotter and an AI's own fire control one source of truth. Moving a creature from one scene to another (`board::cross`) and a rigid pair of crafts (`foul.rs`) were already noted. The sheet of a fore-and-aft sail (`Ship::make_sail`) is a seaman's rule that could live beside `Foil` as a helper (`Foil::sheeted_to(wind)`) for any game with sailing craft. Also noted by bs-010 (20 Dec): the wind of `src/weather.rs` is general, nothing naval in it but its words: a wind as a pure function of seed and time (wander, breathing strength, shifts that come round and ease back) with a field of puffs carried downwind (stepped state: only how far the pattern has drifted). It belongs in Tachyon beside `sim::weather` (which gusts the wind inside one scene, in cells a tick) as the sea-scale wind (`sea::wind`, m/s), with `Weather::at(x, y)` becoming the sample of the ENV-02 field once there is one, and `Sea::step`, `Craft::step` and `Ballistics::step` taking it as they take the wind vector now. Beaufort's scale (`weather::BEAUFORT`, `force`) and compass words for whence a wind blows (`from_of`, `vector`) would go with it. The officer of the watch's words, the strip and the headed report stay here. Also noted by bs-011 (21 Dec): fog (`src/fog.rs`) has nothing naval in it but its words: a bank as a seeded ragged ellipse made of `sight::Murk`s and carried on the wind, damp and mist as functions of seed and time. So has what the game had to add round `sight::look`: the light left along a line through murks with tops (`fog::chord`, `depth`, `through`; `look` itself takes a murk whole or not at all, by the height of the line at its middle), looking for a target in two places, its body and what stands of it over the murk (`glass::look_at`), and fading a first-person picture by it (`glass::veil`). All belong in `sea::sight`. The book of contacts (`contacts.rs`: seen, half seen, lost, reckoned on) would serve any game whose people lose sight of each other, and could sit in `life/mind`.
- **Open design questions carried from legacy** (not mechanics until answered): seamanship severity (SAIL-12), women aboard (CRW-19), superstition (CRW-20), how deep rigging goes (SAIL-14), curated vs free ship designer (SHP-14), whether the chart shows currents and wind shadow.
