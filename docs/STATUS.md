# Broadside: where the game stands (21 Dec 2026)

This page covers the newest work: branch `queue/broadside-weather2` (bs-011, 21 Dec: fog). It sits on `queue/broadside-weather1` (bs-010, 20 Dec: the wind), which sits on `queue/broadside-demos` (bs-008 of 19 Dec, plus the demos). The full row-by-row ledger is `docs/MECHANICS.md`, with 341 mechanics from the legacy design docs: **122 ported, 77 partial and 142 missing**.

In one line: **a single ship's action is playable and deep.** That covers the hull with real decks, every man a creature, the gun drill, laying, shot, wounds, boarding and hand-to-hand fighting. The first squadron command by signal works, the wind drifts, gusts and comes round, and fog banks now come down it and hide ships from everybody. Squalls and rain, parallax, the people's inner life (morale, meals, grog), the surgeon, and anything beyond one engagement are still missing.

Key: **have** = works in the game now; **part** = some of it, or a shallower form; **missing** = not yet.

---

## Combat

**Gunnery**
- **have:** guns typed by pounder (long gun or carronade). Each gun is fought by its own crew through the nine-step drill. Step times come from each man's skill, fatigue, body, the weight of ball and gun, and the hands left. A man covers a fallen mate's station, 20% slower. Rate of fire is not a number anywhere: it comes out of the drill.
- **have:** gun captains lay their own pieces against real ballistics. They misjudge the range by their skill, and the battery's error lasts until the fall of shot corrects it. Guns train ±12° (chasers 60° toward bow or stern) and fire on the roll, with a tighter roll window for a skilled gun captain.
- **have:** fire modes: hold fire, fire as they bear, and a rippled broadside to larboard or starboard. Powder and shot run out and the guns say so. Guns get dismounted. Smoke drifts downwind and blinds.
- **have:** the mark is named with `n`. Each gun captain hears the order in his own time (6 to 32 s by skill).
- **have (new):** guns need to see their mark. While fog hides her they stand loaded and run out and hold their fire; `[` and `]` still fire a broadside into it.
- **part:** powder and shot are counters. No boys carry cartridges, and there is only round shot (no chain, grape or double shot).

**Fall of shot**
- **have:** `p` asks the gun captain where his shot would fall. It is a dry run of the real flight, as precise as his skill: "short of her by 40 m", "through her rigging". The track and the splash are drawn on the chart.
- **have:** after each volley the spotter (your best lookout) calls it: "Over, about 2 cables, and to the right". The gun captains correct by it, so the guns walk their fire onto her. The enemy and your consorts do the same.
- **part:** no arc through the glass yet, and smoke and dark don't yet hide a splash from the spotter (fog does).

**Damage**
- **have:** shot strikes cell by cell against oak and deal. Splinters wound the men nearby. Holes below the waterline flood her by the physics, and a ship can founder. Ships ground and collide.
- **missing:** rigging and spar damage, dismasting, fire and the magazine, pumps, and the carpenter plugging holes (the engine has the pieces; nothing in the game drives them).

**Boarding and melee**
- **have:** fouling (a slow rail-to-rail meeting locks two ships together) and cutting free (`c`, hands at the rail). `B` sends boarders away: marines first, with musketry before they cross. Hand-to-hand is fought with cutlass, pike, bayonet and pistol, by skill, fatigue and will to fight. Every blow wounds a real body part. The fallen stay where they fall.
- **have:** the defenders' boarding bill turns out topmen, then gunners. AI captains board a crippled enemy, repel boarders, and strike when the deck is lost. A first form of prize crews.
- **part:** no prisoners confined, no prize sailed to port. **The game ends the moment the last enemy strikes, so in a one-on-one fight you never see the prize crew board** (an open question for you; see below).

## Organising the ship and crew

- **have:** the quarter bill. Roles are assigned by skill in period proportions: officers, gun captains and crews, topmen, quartermaster, bosun's and carpenter's mates, marines, boys. Warrant officers (surgeon, cook, master, boatswain, purser) are appointed and stand in their rooms. The rooms are named: captain's cabin, wardroom, galley, cockpit, sick berth. Beat to quarters (`b`) and every man runs to his station.
- **have:** two watches that change every four hours. The watch below is really below, asleep in hammocks. Quarters wakes everyone.
- **part:** station bills exist only for quarters and boarding (none for tacking, reefing, anchoring or fire). Your own ship embarks at most 220 men and other ships 130; the rest of a big ship's company is generated but not aboard.
- **missing:** a job board. Nobody pumps, plugs holes, splices, cooks or nurses. No dog watches or bells. There is no roster sorting, and you can't give one man an order.

## Commanding a fleet

- **have:** the signal book (12 numbered signals). A hand bends on and hoists the flags in 8 to 20 s, by his seamanship. Signals are made to one ship or the whole squadron. Each ship reads them after a delay set by range and her lookout, and smoke, fog, haze, dark and the horizon block them. When fog keeps a consort from reading your hoist the SIGNALS panel says so, and the log tells you when it comes down unread. A dull reader may misread a look-alike flag. The enemy reads your flags but does not obey.
- **have:** consorts' captains obey by their discipline, for 60 to 360 s. Working signals are 1 engage, 2 form line (they keep station in line ahead), 3 all sail, 7 come within hail, 8 report damage (answered in the log and by flags), 9 discontinue, 10 heave to (as "anchor"), 11 prepare to board, and 12 well done (it calms their men). The SIGNALS panel (4) shows the book, what is flying, who has read and answered it, and each captain's character.
- **have:** the "A squadron" scenario: your sloop and two brigs against two brigs.
- **have (new): every captain knows only what his own lookouts see**, friend and enemy alike. A ship lost to sight he reckons on by her last course for three minutes, and steers by that; then he gives her up.
- **part:** a line forms only on a signal. No ship passes what she has seen to another.
- **missing:** tacking and wearing in succession (there is no tacking evolution at all yet), refusal of a signal, Popham's code, repeating frigates, flags drawn at the mastheads, switching ship, divisions and flag officers, and enemy squadrons that signal.

## The parallax system

- **missing in Broadside.** In Tachyon, `src/draw/view/parallax.rs` and `tests/parallax.rs` exist only as **uncommitted files in your Tachyon checkout (6 Dec)**. They are "terminal parallax": each cell is a ray from a camera above, so lower levels shrink toward the centre and higher ones swell, and the camera glides so levels slide apart as you move. It is your pick from the render lab. It is not on any branch, so it is not in this build, and Broadside's ship pane does not use it.

## The telescope ("the glass")

- **have:** `t` takes up the glass (7°, x10) and `T` looks by eye (70°). The view is first person along a bearing, held relative to her head, and you can tilt it. `Tab` holds the next ship and follows her, and `f` looks dead ahead. Ships show hull, masts and canvas, and drop hull-down below the horizon by range. Land is drawn too. A report says "a brig, hull up, bearing NNE, about 150 m". The chart marks the field of view.
- **have (new):** fog and smoke are drawn in it. A bank is a grey wall on the sea with the sky over it, a big ship's masts stand out of a low one, and the report says how far off it is and how high.
- **part (new):** a lookout at the masthead keeps count of the ships about you and the log says when one is lost or found again. He is not yet one of the men, with his own skill.
- **missing:** raising the glass taking time, seeing flags through the glass, and the fall-of-shot arc in the glass.

## Weather

- **The sea is good:** a modelled wave spectrum, tides, tidal streams, currents, a whirlpool, and ship motion (heave, pitch, roll, heel). Grounding uses depth against her draught. The waves now build and swing round with the wind as it changes.
- **have (new on this branch): fog.** Banks of it lie across the wind and come down it: a couple of kilometres long, a few hundred metres deep, 12 to 40 m high, and in the thick of one you see 50 to 200 m. What is in a bank or behind it is hidden from the eye and the glass, from signal readers, from every captain, from the guns and from your chart, where a lost ship is a `?` where she was last seen, with how long ago. Mastheads show over a low bank, and flags are read over it. You can use it: in the Fog demo, turn away once it hides you and the frigate finds you about two cables further off than if you hold on, usually too far to hurt you.
- **have:** the strip and the log tell of fog: "a fog bank NNW, about 450 m", "coming down on us, here in about 3 minutes", "in the fog, we see about 90 m", "We lose the Mylou in the fog: last seen bearing N, about 400 m".
- **have:** fog comes by itself only when the air is damp and the wind is under 14 knots, and a stronger breeze tears it in ten or twenty minutes. The scenarios start in 17 knots, so it is rare in them: about one game in eleven sights a bank in the first hour. The Fog demo starts in a light breeze with a bank already coming down, and `--fog` lays one down in any scenario.
- **have: the wind drifts, gusts and comes round.** It starts as each scenario sets it (a fresh breeze from about S by W). Its direction wanders a few degrees over minutes and its strength rises and falls. Puffs and lulls about 400 m across drift down on the ships with the wind, so ships a few cables apart feel different winds. Now and then weather passes: the first time 8 to 25 minutes in, then every half hour to two hours, the wind comes round 1.5 to 4 points over 6 to 15 minutes, mostly veering, freshening or moderating as it does, and afterwards slowly goes back toward its old quarter. The same seed gives the same wind, so tests and benches repeat.
- **have:** the status strip has a weather row: "wind S by W, force 5, veering, freshening; a puff". The officer of the watch says in the log when the wind is veering or backing, when it has come round and how far ("The wind has veered three points, to SW: a strong breeze"), when it freshens or moderates, and when it heads your course ("The wind heads her: ... she will lie no nearer than ESE"). The SHIP panel (5) opens with the wind in full. A ship pounding on a bank is now told once in the log, not at every touch.
- **part:** the whole sea shifts at once. There is no wind field yet with stormy and calm quarters, and no front that sweeps across the sea (ENV-02). Nobody reefs, so in a strong breeze a frigate under all plain sail makes 14 to 15 knots; squalls and over-canvassing come next (bs-012).
- **part:** damp and mist are the same over the whole sea at once, the sun does not burn fog off, and nothing is heard in it (bells, guns).
- **missing:** squalls, rain or cloud, wind shadow of islands and ships, the land and sea breeze, the barometer. After dark a lookout sees a ship under sail at a mile or two, but nothing else is made of the night.

## The crew model (hunger, mood, skills, fatigue and the rest)

- **have:** every man is a creature with a body (tissue layers, organs, bleeding, fractures), needs (hunger, thirst, fatigue, warmth) and a station. He has 15 skills that grow with practice (so far only gunnery trains). He has a background, age and years at sea, and six personality traits besides bravery and discipline. He has an allegiance (calling, pay, pressed or stranger; how firmly he holds to captain and ship), cravings for drink and tobacco, a nickname from an extreme trait, a mess of eight, a particular friend, and sometimes a hated officer. Lost hands, feet and eyes are permanent and change what he can do. **Fear** rises from gunfire near him and fades. It slows the drill and saps the will to fight.
- **have:** the CREW panel (2) lists everyone with role, state and the 15 skills. The selected man's sheet now also shows his watch, gun, mess, friend, grudge, temper, fear, pulse, cravings and losses (new on this branch).
- **part:** hunger and thirst rise, but **nobody eats or drinks**: stores sit in the hold and there are no meals or grog. On a long passage men would starve, but a demo is far too short for that. Fatigue is real: work tires men, and the watch below sleeps it off.
- **missing:** mood and morale. There are no feelings that come and fade, no events weighed through character, no ship's morale, no grievance or mutiny, no discipline (flogging, stopping grog), and no talking to a man. Messmates and friends are recorded but nothing reads them yet. Fear is the one feeling that is simulated.

---

## Open questions that bear on the demos (your calls)

1. **Victory delay:** the game stops the moment the last enemy strikes, so the boarding demo ends before the prize crew is seen. Should the end wait about 20 s?
2. **The first squadron:** it is your sloop with two brigs against two brigs. The helm bug that kept the cutter out is fixed. Add the cutter?
3. **Gunnery softening:** a lasting range error that the fall of shot corrects, and a tighter roll window for skilled gun captains. Keep it or soften it?
4. **Panel order:** SIGNALS is key 4, as in the legacy design doc. Keep it, or move it to the end as 6?
5. **CRW-19, CRW-20, DIS-03** (women aboard, superstition, drink as coping): these stay open until you give a rule.
6. **How lively the wind is:** the wind first comes round 8 to 25 minutes in, then every 35 to 110 minutes, by 1.5 to 4 points; puffs add or take up to a fifth of the breeze. Keep it, make it livelier (a shift every 15 to 40 minutes, so most fights see one), or calmer?
7. **When the wind heads you:** the officer of the watch says so, and if you hold the course she is taken aback and loses way. Should the quartermaster keep her full by himself (as close as she will lie), as he would if ordered "full and by"?
8. **How often fog comes by itself** (new): rare as now (about one ordinary game in eleven sights a bank in its first hour), more often, or only in the Fog demo?
9. **Powder smoke** (new): it blinds the glass and the signals, but captains, the chart and the guns still see through it as before. Should it hide ships from them too, as fog does? Gunners would lose their mark for a while after each broadside, and fights would be slower.
10. **A ship lost in fog** (new): the chart keeps a `?` where she was last seen. Leave it there, or move it along her last course, as the enemy's captains reckon you?

## For Tachyon (noted, not built)

Engine-general pieces found by the holiday batch, to move into Tachyon later (this batch builds nothing there):

- **The wind (bs-010).** `src/weather.rs` has nothing naval in it but its words. It is a wind as a pure function of seed and time: direction wander, a breathing strength, and shifts that come round and ease back. Puffs and lulls are a field carried downwind; the only stepped state is how far that pattern has drifted. It belongs beside `sim::weather` (which only gusts the wind inside one scene, in cells a tick) as a sea-scale wind in m/s. `Weather::at(x, y)` would become the sample of a real wind field (ENV-02), and `Sea::step`, `Craft::step` and `Ballistics::step` would take it as they take the wind vector now. Beaufort's scale and the compass words for whence a wind blows would go with it.
- **Fog (bs-011).** `src/fog.rs` has nothing naval in it but its words. A bank is a seeded, ragged set of `sight::Murk`s carried on the wind, and damp and mist are functions of seed and time. It belongs beside the wind above.
- **Seeing through murk (bs-011).** The game had to add three things round `sight::look`: how much light is left along a line through murks that have tops (`fog::chord`, `depth`, `through`; the engine takes each murk whole or not at all), looking for a ship in two places, her hull and what stands of her over the murk (`glass::look_at`), and fading a first-person picture by it (`glass::veil`). All three belong in `sea::sight`.
- **Contacts (bs-011).** The book of who has been seen, where, and how long ago (`src/contacts.rs`) would serve any game whose people lose sight of each other.
