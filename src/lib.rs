//! Broadside: Napoleonic naval command, Dwarf Fortress style, on the
//! Tachyon engine. The game is a library (so it can be tested headless)
//! with a thin executable in `main.rs`.
//!
//! - `data`: ship classes from `data/ships/*.yaml`
//! - `hull`: a ship's grid, decks, fittings and stations, built from her class
//! - `stores`: what is in the hold: every cask, bag and barrel with its contents, stowed and drawn down
//! - `bells`: the watches of the day, the half-hour glass and the ship's bell
//! - `mess`: meals at fixed hours, eaten by watches at the mess tables out of the casks; the scuttlebutt
//! - `crew`: her company: names, backgrounds, skills, roles; men aboard as creatures
//! - `mood`: what a man feels at what happens, by his character, and how it fades
//! - `morale`: how a ship's people are, all told: what each of them feels, added up
//! - `tidings`: what befalls a man, which of his shipmates see it and which hear of it; a soaking, a good sleep
//! - `drill`: the gun drill, step by step
//! - `board`: boarders away: the quarter bill's party crosses between fouled ships
//! - `melee`: hand-to-hand fighting: cutlass, pike, pistol; wounds, nerve
//! - `foul`: ships that meet slowly are made fast, and cut apart by hands at the rails
//! - `ship`: a ship in commission: orders, helm, sail, quarters, guns
//! - `about`: tacking and wearing: evolutions the hands carry out step by step, and that can fail
//! - `rigging`: how much canvas she can carry in how much wind, and what gives when she has more set
//! - `ai`: captains for the ships you don't command
//! - `company`: ships in company: station, beating up to it, keeping clear, going about in succession or together
//! - `game`: the world at sea, shot and its consequences, scenarios
//! - `weather`: the wind that drifts, gusts and comes round as weather passes (deterministic from the seed)
//! - `squall`: squalls that come down on the wind: a wall of wind with rain behind it, seen coming
//! - `fog`: fog banks that come down on the wind, and mist: what hides, as the sight model takes it
//! - `signals`: the code book of numbered signals, and the locker that hoists, addresses and reads them
//! - `contacts`: what a ship knows of the others (seen, hull down, lost)
//! - `glass`: a first-person look along a bearing, and the words for what is seen
//! - `screen`: the command screen
//! - `rig`: her masts, yards and sails, painted over the deck in the ship pane's parallax view (`P`)
//! - `demo`: the demos, scenarios set up so something worth seeing happens at once
//! - `tutor`: the tutorial courses, each lesson passed on the ship's own state, and a student who works them

pub mod about;
pub mod ai;
pub mod bells;
pub mod board;
pub mod company;
pub mod contacts;
pub mod crew;
pub mod data;
pub mod demo;
pub mod drill;
pub mod fall;
pub mod fog;
pub mod foul;
pub mod game;
pub mod glass;
pub mod hull;
pub mod melee;
pub mod mess;
pub mod mood;
pub mod morale;
pub mod rig;
pub mod rigging;
pub mod screen;
pub mod signals;
pub mod ship;
pub mod squall;
pub mod stores;
pub mod tidings;
pub mod tutor;
pub mod weather;
