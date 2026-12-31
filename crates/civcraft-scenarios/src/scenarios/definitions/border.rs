//! What Sonata Horizon makes of foreign units at its border, staged on open
//! grassland with the agent in seat 1 (Rome) and a passive, scripted Egypt in
//! seat 0, at peace. Egypt's two Archers start out of Rome's sight, east of
//! Rome's CROSSING city (away from its capital), and walk a script.
//!
//! - `border-crossing`: the Archers come into sight, step back into the fog,
//!   return, Egypt declares war and they attack CROSSING.
//! - `border-crossing-quiet`: the same path up to and including the fog, so
//!   what Rome can see is identical until then; they then walk home.
//! - `border-passers-by`: the economic case. No war; the Archers come near
//!   every few turns and leave again, which measures what false alarms cost.
//!
//! The scenarios compare agents, so the checks judge the staging and faults,
//! not whether Rome does well. The runner seats the agent, so it needs a
//! binary that registers it; `--seat-agent` picks another.

use super::super::{Control, RuntimeWorld, ScenarioKind};
use super::{Check, Scenario, ScenarioRun};
use crate::{
    rules::Tech,
    sim::{
        CityId, Command, HUMAN, Pact, Simulation, UnitId, UnitKind,
        drive::Drive,
        fixtures::{CivPreset, TileSurface, WorldBuilder, capture_known_tiles},
    },
    world::{GeneratedMap, Terrain, topology::offset_native_by_map},
};
use serde_json::{Value, json};

const SONATA: usize = 1;
const AGENTS: &[(usize, &str)] = &[(SONATA, "sonata-horizon")];
/// Rome's capital.
const HOME: (i32, i32) = (10, 24);
/// Far enough east of home that the two cities' borders are separate fronts.
const CROSSING_STEPS: i32 = 5;
/// Where the Archers start, east of CROSSING: well past what its borders see.
const START: i32 = 6;
/// Just outside CROSSING's borders (two tiles out) and in their sight (three).
const SIGHTED: i32 = 3;
/// One step back: out of the sight of CROSSING's borders.
const HIDDEN: i32 = 4;
/// Rows the two Archers walk, so they keep side by side.
const ROWS: [i32; 2] = [0, 1];
/// The turn action (completed turns) on which Egypt declares war: four turns
/// after the first sighting, inside the five a warning should still cover.
const WAR_AT: u32 = 6;
/// Turns of the crossing scenarios: approach, fog, return and the attack.
const CROSSING_TURNS: u32 = 12;
/// Passers-by: one visit every this many turns, five visits in the run.
const VISIT_EVERY: u32 = 8;
const PASSING_TURNS: u32 = 40;
/// Radius of land round each city that Rome knows from the start.
const KNOWN: i32 = 8;

pub(super) const CROSSING: Scenario = scenario("border-crossing", CROSSING_TURNS, setup_crossing);
pub(super) const QUIET: Scenario = scenario("border-crossing-quiet", CROSSING_TURNS, setup_quiet);
pub(super) const PASSERS_BY: Scenario = scenario("border-passers-by", PASSING_TURNS, setup_passers);

const fn scenario(
    id: &'static str,
    turns: u32,
    setup: crate::scenarios::ScenarioSetup,
) -> Scenario {
    Scenario::new(
        id,
        1,
        ScenarioKind::Runtime {
            control: Control::Human,
            world: RuntimeWorld::Custom,
            setup,
        },
    )
    .turns(turns)
    .agents(AGENTS)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Plan {
    Crossing,
    Quiet,
    PassersBy,
}

impl Plan {
    /// Steps east of CROSSING the Archers stand at after the action taken
    /// with `done` completed turns.
    fn target(self, done: u32) -> i32 {
        if self == Self::PassersBy {
            return match done % VISIT_EVERY {
                0 => START - 1,
                1 => HIDDEN,
                2 => SIGHTED,
                3 => HIDDEN,
                4 => START - 1,
                _ => START,
            };
        }
        // Shared by the crossing and its quiet twin until `WAR_AT`.
        match done {
            0 => START - 1,
            1 => HIDDEN,
            2 | 3 => SIGHTED,
            4 | 5 => HIDDEN,
            _ if self == Self::Quiet => (START - 1 + (done - WAR_AT) as i32).min(START),
            // The return, then one step a turn into the city.
            _ => (SIGHTED - (done - WAR_AT) as i32).max(0),
        }
    }

    /// Whether Rome should see the Archers after the action with `done`
    /// completed turns; `None` once war lets the script and Rome collide.
    fn sighted(self, done: u32) -> Option<bool> {
        if self == Self::Crossing && done >= WAR_AT {
            return None;
        }
        Some(self.target(done) == SIGHTED)
    }

    fn check_names(self) -> [&'static str; 3] {
        match self {
            Self::Crossing => [
                "border_crossing_script",
                "border_crossing_war_on_plan",
                "border_crossing_no_faults",
            ],
            Self::Quiet => [
                "border_crossing_quiet_script",
                "border_crossing_quiet_no_war",
                "border_crossing_quiet_no_faults",
            ],
            Self::PassersBy => [
                "border_passers_by_script",
                "border_passers_by_no_war",
                "border_passers_by_no_faults",
            ],
        }
    }
}

fn setup_crossing(map: GeneratedMap) -> (Simulation, Box<dyn ScenarioRun>) {
    setup(map, Plan::Crossing)
}

fn setup_quiet(map: GeneratedMap) -> (Simulation, Box<dyn ScenarioRun>) {
    setup(map, Plan::Quiet)
}

fn setup_passers(map: GeneratedMap) -> (Simulation, Box<dyn ScenarioRun>) {
    setup(map, Plan::PassersBy)
}

/// The tile `east` steps along and `row` steps across from `from`.
fn step_from(from: (i32, i32), east: i32, row: i32) -> (i32, i32) {
    offset_native_by_map(from.0, from.1, east, row)
}

fn setup(map: GeneratedMap, plan: Plan) -> (Simulation, Box<dyn ScenarioRun>) {
    let mut game = WorldBuilder::ocean_campaign(
        map,
        &[
            CivPreset {
                id: "egypt",
                technologies: Some(&[Tech::BRONZE_WORKING, Tech::WARRIOR_CODE]),
            },
            CivPreset {
                id: "rome",
                technologies: Some(&[Tech::BRONZE_WORKING, Tech::WARRIOR_CODE, Tech::IRON_WORKING]),
            },
        ],
    );
    let mut world = WorldBuilder::new(&mut game);
    world.start_at(20, -3000);
    world.map_surface(TileSurface {
        terrain: Some(Terrain::Grassland),
        ..Default::default()
    });
    let home = world.city(SONATA, HOME, 4);
    world.city_workers(home, 4);
    world.unit(SONATA, UnitKind::Spearman, HOME);
    for _ in 0..3 {
        world.unit(SONATA, UnitKind::Swordsman, HOME);
    }
    let crossing_at = step_from(HOME, CROSSING_STEPS, 0);
    let crossing = world.city(SONATA, crossing_at, 3);
    world.city_workers(crossing, 3);
    world.unit(SONATA, UnitKind::Spearman, crossing_at);
    if plan == Plan::PassersBy {
        // A soldier the city can spare, near enough to go and look.
        world.unit(SONATA, UnitKind::Swordsman, crossing_at);
    }
    // Archers: Egypt has no Iron Working for Swordsmen.
    let raiders =
        ROWS.map(|row| world.unit(HUMAN, UnitKind::Archer, step_from(crossing_at, START, row)));
    // A city Rome does not know of keeps Egypt alive.
    let refuge_at = step_from(HOME, 0, -14);
    let refuge = world.city(HUMAN, refuge_at, 2);
    world.city_workers(refuge, 2);
    world.unit(HUMAN, UnitKind::Warrior, refuge_at);
    for owner in [HUMAN, SONATA] {
        world.treasury(owner, 150);
    }
    for city in [HOME, crossing_at] {
        for dx in -KNOWN..=KNOWN {
            for dy in -KNOWN..=KNOWN {
                world.mark_known(SONATA, step_from(city, dx, dy));
            }
        }
    }
    world.diplomacy(HUMAN, SONATA, Pact::Peace, 1, [0, 0]);
    world.finish();
    capture_known_tiles(&mut game, SONATA);
    let run = Border {
        plan,
        home,
        crossing,
        crossing_at,
        raiders,
        first_war: None,
        first_sighting: None,
        staging: Vec::new(),
        faults: Vec::new(),
        border_traces: 0,
        owner: None,
        totals: Value::Null,
    };
    (game, Box::new(run))
}

/// Sonata's own traces this turn, as (kind, detail).
fn agent_traces(game: &Simulation) -> Vec<(String, String)> {
    let text = |value: &Value| value.as_str().unwrap_or("").to_owned();
    game.trace()
        .pending_events()
        .iter()
        .filter(|event| event.kind == "agent.trace" && event.payload["seat"] == SONATA)
        .map(|event| (text(&event.payload["kind"]), text(&event.payload["detail"])))
        .collect()
}

/// Sonata's land units with a defence standing in `city`.
fn defenders(game: &Simulation, city: CityId) -> usize {
    let Some(city) = game.city_by_id(city) else {
        return 0;
    };
    let at = (city.x, city.y);
    game.units_owned_by(SONATA)
        .filter(|unit| (unit.x, unit.y) == at)
        .filter(|unit| {
            let kind = unit.kind;
            kind.is_military() && !kind.is_naval() && kind.stats().defense > 0
        })
        .count()
}

struct Border {
    plan: Plan,
    home: CityId,
    crossing: CityId,
    crossing_at: (i32, i32),
    raiders: [UnitId; 2],
    /// Completed turns when Rome and Egypt were first seen at war.
    first_war: Option<u32>,
    /// Completed turns when Rome first had an Archer in sight.
    first_sighting: Option<u32>,
    /// Where the script did not do what it says.
    staging: Vec<String>,
    faults: Vec<String>,
    border_traces: usize,
    owner: Option<usize>,
    totals: Value,
}

impl Border {
    /// Where `id` stands, as (steps east, row) from CROSSING.
    fn locate(&self, game: &Simulation, id: UnitId) -> Option<(i32, i32)> {
        let unit = game.unit_by_id(id)?;
        (-2..=START + 2)
            .flat_map(|east| (-3..=4).map(move |row| (east, row)))
            .find(|&(east, row)| step_from(self.crossing_at, east, row) == (unit.x, unit.y))
    }
}

impl ScenarioRun for Border {
    fn trace_kinds(&self) -> &'static [&'static str] {
        &["agent.trace"]
    }

    fn before_turn(&mut self, game: &mut Simulation, done: u32) {
        if self.plan == Plan::Crossing && done == WAR_AT && !game.at_war(HUMAN, SONATA) {
            game.declare_ai_war_now(HUMAN, SONATA);
        }
        let east = self.plan.target(done);
        // At the city both Archers aim at its tile, which attacks it.
        for (id, row) in self.raiders.into_iter().zip(ROWS) {
            let row = if east == 0 { 0 } else { row };
            let Some((at_east, at_row)) = self.locate(game, id) else {
                continue;
            };
            let (dx, dy) = ((east - at_east).signum(), (row - at_row).signum());
            if (dx, dy) == (0, 0) {
                continue;
            }
            let command = Command::move_by_offset(game, id, dx, dy);
            let moved = game.apply(command);
            // Under war a blocked attack is Rome's doing, not the script's.
            if !moved && self.plan.sighted(done).is_some() {
                self.staging
                    .push(format!("action {done}: unit {id:?} could not move"));
            }
        }
    }

    fn observe_turn(&mut self, game: &Simulation, completed: u32) -> Value {
        let turn = game.turn().max(0) as u32;
        let done = completed.saturating_sub(1);
        if game.at_war(HUMAN, SONATA) {
            self.first_war.get_or_insert(completed);
        }
        let mut raiders = Vec::new();
        let mut seen = false;
        for (id, row) in self.raiders.into_iter().zip(ROWS) {
            let at = self.locate(game, id);
            let visible = game
                .unit_by_id(id)
                .is_some_and(|unit| game.unit_visible_to(SONATA, unit));
            seen |= visible;
            raiders.push(json!({
                "id": format!("{id:?}"),
                "from_crossing": at,
                "at": game.unit_by_id(id).map(|unit| (unit.x, unit.y)),
                "in_sight": visible,
            }));
            // Only the peaceful steps are the script's alone to judge.
            if self.plan.sighted(done).is_some() {
                let want = (self.plan.target(done), row);
                if at != Some(want) {
                    self.staging.push(format!(
                        "action {done}: unit {id:?} at {at:?}, planned {want:?}"
                    ));
                }
            }
        }
        if seen {
            self.first_sighting.get_or_insert(completed);
        }
        if let Some(planned) = self.plan.sighted(done)
            && seen != planned
        {
            self.staging
                .push(format!("action {done}: in sight {seen}, planned {planned}"));
        }
        let mut border = Vec::new();
        for (kind, detail) in agent_traces(game) {
            if kind.starts_with("fault_") {
                self.faults.push(format!("turn {turn} {kind}: {detail}"));
            } else if kind.starts_with("border_") {
                border.push((kind, detail));
            }
        }
        self.border_traces += border.len();
        self.owner = game.city_by_id(self.crossing).map(|city| city.owner);
        self.totals = json!({
            "treasury": game.players()[SONATA].gold,
            "shields": game.cities_owned_by(SONATA).map(|city| city.shields).sum::<i32>(),
            "buildings": game.cities_owned_by(SONATA).map(|city| city.buildings.len()).sum::<usize>(),
            "units": game.units_owned_by(SONATA).count(),
            "city_sizes": game.cities_owned_by(SONATA).map(|city| city.size).sum::<i32>(),
        });
        json!({
            "turn": turn,
            "crossing_owner": self.owner,
            "crossing_defenders": defenders(game, self.crossing),
            "home_defenders": defenders(game, self.home),
            "egypt": raiders,
            "rome": self.totals,
            "border_traces": border,
        })
    }

    fn finish(self: Box<Self>, completed: u32) -> Vec<Check> {
        let [script, war, no_faults] = self.plan.check_names();
        let planned_war = (self.plan == Plan::Crossing).then_some(WAR_AT + 1);
        let outcome = format!(
            "turns {completed}; first sighting {:?}; first war {:?}; CROSSING owner {:?}; \
             border traces {}; Rome {}",
            self.first_sighting, self.first_war, self.owner, self.border_traces, self.totals
        );
        let mut checks = vec![
            Check {
                name: script,
                passed: self.staging.is_empty() && self.first_sighting.is_some(),
                detail: format!("{:?}; {outcome}", self.staging),
            },
            Check {
                name: war,
                passed: self.first_war == planned_war,
                detail: format!("planned {planned_war:?}; {outcome}"),
            },
            Check {
                name: no_faults,
                passed: self.faults.is_empty(),
                detail: format!("{:?}; {outcome}", self.faults),
            },
        ];
        if self.plan == Plan::Crossing {
            checks.push(Check {
                name: "border_crossing_city_held",
                passed: self.owner == Some(SONATA),
                detail: outcome,
            });
        }
        checks
    }
}
