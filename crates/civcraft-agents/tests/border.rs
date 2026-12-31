//! The border choice through real games: the registered border scenarios,
//! driven as the headless runner drives them.

use bincode::Options;
use civcraft_agents::AGENTS;
use civcraft_agents::border::evidence::{Beliefs, Log, Record, Watch};
use civcraft_agents::border::{
    Answer, Directed, Horizon, Orders, Question, Recorded, Reply, Stance, Strategist,
};
use civcraft_sim::agent_api::{
    AgentEntry, AgentId, AgentMemory, AgentRegistry, Command, Prompt, SeatAgent, SeatTurn,
    SeatView, TreatyOffer, UnitKind,
};
use civcraft_sim::scenario::{HUMAN, Simulation, fixtures::WorldBuilder};
use std::fs;
use std::sync::Mutex;

/// The agent's seat, Rome.
const SEAT: usize = 1;
const DIRECTOR: AgentId = AgentId(3);
const PASSTHROUGH: AgentId = AgentId(4);
const HORIZON: AgentId = AgentId(5);
/// The turn the scenarios start on, and the turn of the first sighting.
const START: u32 = 20;
const SIGHTING: u32 = 23;
/// Rome's capital in the border scenarios.
const CAPITAL: (i32, i32) = (10, 24);

struct Staged {
    game: Simulation,
    run: Box<dyn civcraft_scenarios::ScenarioRun>,
    done: u32,
}

impl Staged {
    fn new(scenario: &str, registry: AgentRegistry, agent: AgentId) -> Self {
        let scenario = civcraft_scenarios::find(scenario).unwrap();
        let (mut game, run) = scenario.start(civcraft_mapgen::generate(42));
        assert_eq!(game.turn(), START as i32);
        seat(&mut game, registry, agent);
        Self { game, run, done: 0 }
    }

    fn turn(&mut self) {
        self.run.before_turn(&mut self.game, self.done);
        self.game.simulate_turn();
        self.done += 1;
    }

    fn turns(&mut self, count: u32) {
        for _ in 0..count {
            self.turn();
        }
    }
}

fn seat(game: &mut Simulation, registry: AgentRegistry, agent: AgentId) {
    game.attach_agents(registry).unwrap();
    assert!(game.set_agent_seat(SEAT, agent));
    game.configure_agent_profile(SEAT, None).unwrap();
}

/// What anyone can see of a game, without the seat's notes or agent.
fn world(game: &Simulation) -> String {
    let units: Vec<_> = game
        .units()
        .iter()
        .map(|u| (u.id, u.kind, u.owner, u.x, u.y, u.hp))
        .collect();
    let cities: Vec<_> = game
        .cities()
        .iter()
        .map(|c| {
            (
                c.id,
                c.owner,
                c.size,
                c.production,
                c.shields,
                c.buildings.clone(),
            )
        })
        .collect();
    let players: Vec<_> = game
        .players()
        .iter()
        .map(|p| (p.gold, p.researching, p.research))
        .collect();
    format!("{units:?}\n{cities:?}\n{players:?}")
}

fn temp(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "civcraft-border-{label}-{}.save",
        std::process::id()
    ))
}

/// Every question asked and the answer given, in order.
type Asked = Mutex<Vec<(Question, Answer)>>;

fn drain(asked: &Asked) -> Vec<(Question, Answer)> {
    std::mem::take(&mut *asked.lock().unwrap())
}

/// Each script answers from the question alone, so a loaded game gets the
/// same answers.
enum Script {
    Horizon,
    LaterAlways,
    /// No answer on the turn a question opens, a guard afterwards.
    LaterThenGuard,
}

struct Spy {
    asked: &'static Asked,
    script: Script,
}

impl Strategist for Spy {
    fn decide(&self, q: &Question) -> Answer {
        let answer = match self.script {
            Script::Horizon => Horizon.decide(q),
            Script::LaterAlways => Answer::new(Reply::Later, "later"),
            Script::LaterThenGuard if q.turn == q.opened => Answer::new(Reply::Later, "later"),
            Script::LaterThenGuard => Answer::new(Reply::Choose(Stance::Guard), "guard"),
        };
        self.asked.lock().unwrap().push((q.clone(), answer.clone()));
        answer
    }

    fn imagines(&self) -> bool {
        matches!(self.script, Script::Horizon)
    }
}

/// A registry of one spy, with its own log, so that tests run side by side.
macro_rules! spy {
    ($registry:ident, $asked:ident, $script:expr) => {
        static $asked: Asked = Mutex::new(Vec::new());
        static AGENT: Directed<Spy> = Directed(Spy {
            asked: &$asked,
            script: $script,
        });
        static $registry: [AgentEntry; 1] = [AgentEntry {
            id: HORIZON,
            name: "sonata-horizon",
            agent: &AGENT,
        }];
    };
}

/// The border notes as saved: the fields of the private `Notes`, in order.
type Saved = (Log, Watch, Beliefs, Orders, Vec<(u32, u32)>);

fn codec() -> impl Options {
    bincode::DefaultOptions::new().with_fixint_encoding()
}

/// The border notes and Sonata's bytes; `None` before the first of our turns.
fn open(slot: &[u8]) -> Option<(Saved, Vec<u8>)> {
    let rest = slot.strip_prefix(b"BRD1")?;
    let (len, rest) = rest.split_first_chunk::<4>()?;
    let (ours, sonata) = rest.split_at(u32::from_le_bytes(*len) as usize);
    Some((codec().deserialize(ours).unwrap(), sonata.to_vec()))
}

fn close(saved: &Saved, sonata: &[u8]) -> AgentMemory {
    let ours = codec().serialize(saved).unwrap();
    let len = (ours.len() as u32).to_le_bytes();
    [b"BRD1".as_slice(), &len, &ours, sonata].concat()
}

#[test]
fn the_passthrough_plays_exactly_as_the_director() {
    let mut staged = [DIRECTOR, PASSTHROUGH].map(|id| Staged::new("border-crossing", AGENTS, id));
    for turn in 0..12 {
        for game in &mut staged {
            game.turn();
        }
        assert_eq!(
            world(&staged[0].game),
            world(&staged[1].game),
            "border-crossing turn {turn}"
        );
    }

    let mut generated = [DIRECTOR, PASSTHROUGH].map(|id| {
        let mut game = Simulation::new(civcraft_mapgen::generate(42));
        game.enable_all_civilizations_as_ai();
        seat(&mut game, AGENTS, id);
        game
    });
    for turn in 0..40 {
        for game in &mut generated {
            game.simulate_turn();
        }
        assert_eq!(
            world(&generated[0]),
            world(&generated[1]),
            "generated turn {turn}"
        );
    }
    assert!(generated[0].cities_owned_by(SEAT).next().is_some());
}

#[test]
fn what_the_seat_cannot_see_cannot_change_its_choice() {
    spy!(REGISTRY, ASKED, Script::Horizon);
    let play = |scenario: &str, extra: bool| {
        let mut staged = Staged::new(scenario, AgentRegistry::new(&REGISTRY), HORIZON);
        let hidden = extra.then(|| {
            let refuge = staged.game.cities_owned_by(HUMAN).next().unwrap();
            let at = (refuge.x, refuge.y);
            WorldBuilder::new(&mut staged.game).unit(HUMAN, UnitKind::Warrior, at)
        });
        staged.turns(6);
        if let Some(id) = hidden {
            let unit = staged.game.unit_by_id(id).expect("the extra warrior");
            assert!(!staged.game.unit_visible_to(SEAT, unit));
        }
        format!("{:?}", drain(&ASKED))
    };
    let crossing = play("border-crossing", false);
    assert!(crossing.contains("Question"), "nothing was asked");
    assert_eq!(crossing, play("border-crossing-quiet", false));
    assert_eq!(crossing, play("border-crossing", true));
}

/// Horizon with its history of the rival replaced just before the sighting.
struct Retold {
    inner: Directed<Spy>,
    record: Record,
}

impl SeatAgent for Retold {
    fn configure_profile(
        &self,
        memory: &mut AgentMemory,
        source: Option<&str>,
    ) -> Result<Option<serde_json::Value>, String> {
        self.inner.configure_profile(memory, source)
    }

    fn take_turn(&self, turn: &mut SeatTurn<'_>) {
        if turn.view().turn() == SIGHTING {
            let (mut saved, sonata) = open(turn.memory()).expect("notes of earlier turns");
            saved.2.records = vec![self.record];
            *turn.memory() = close(&saved, &sonata);
        }
        self.inner.take_turn(turn);
    }

    fn answer(&self, view: &SeatView<'_>, memory: &mut AgentMemory, prompt: &Prompt) -> Command {
        self.inner.answer(view, memory, prompt)
    }
}

#[test]
fn the_same_sighting_after_two_histories_gets_two_answers() {
    static ASKED: Asked = Mutex::new(Vec::new());
    static QUIET: Retold = Retold {
        inner: Directed(Spy {
            asked: &ASKED,
            script: Script::Horizon,
        }),
        record: Record {
            rival: 0,
            hostile: [0; 3],
            quiet: [7; 3],
            censored: 0,
        },
    };
    static BETRAYED: Retold = Retold {
        inner: Directed(Spy {
            asked: &ASKED,
            script: Script::Horizon,
        }),
        record: Record {
            rival: 0,
            hostile: [1; 3],
            quiet: [0; 3],
            censored: 0,
        },
    };
    static QUIET_REGISTRY: [AgentEntry; 1] = [AgentEntry {
        id: HORIZON,
        name: "sonata-horizon",
        agent: &QUIET,
    }];
    static BETRAYED_REGISTRY: [AgentEntry; 1] = [AgentEntry {
        id: HORIZON,
        name: "sonata-horizon",
        agent: &BETRAYED,
    }];

    let mut staged = Staged::new(
        "border-crossing",
        AgentRegistry::new(&QUIET_REGISTRY),
        HORIZON,
    );
    staged.turns(2);
    assert!(drain(&ASKED).is_empty(), "asked before the sighting");
    let before = staged.game.clone();
    let [quiet, betrayed] = [&QUIET_REGISTRY, &BETRAYED_REGISTRY].map(|registry| {
        let mut game = before.clone();
        game.attach_agents(AgentRegistry::new(registry)).unwrap();
        staged.run.before_turn(&mut game, staged.done);
        game.simulate_turn();
        let mut asked = drain(&ASKED);
        assert_eq!(asked.len(), 1);
        asked.remove(0)
    });
    assert_eq!(quiet.0.turn, SIGHTING);
    assert_eq!(quiet.0.record, QUIET.record);
    assert_eq!(betrayed.0.record, BETRAYED.record);
    assert_ne!(quiet.1.reply, Reply::Choose(Stance::Guard), "{quiet:?}");
    assert_eq!(
        betrayed.1.reply,
        Reply::Choose(Stance::Guard),
        "{betrayed:?}"
    );
    let mut same = quiet.0.clone();
    same.record = betrayed.0.record;
    same.chances = betrayed.0.chances;
    assert_eq!(format!("{same:?}"), format!("{:?}", betrayed.0));
}

#[test]
fn a_pending_answer_survives_save_and_load() {
    spy!(REGISTRY, ASKED, Script::LaterThenGuard);
    let registry = AgentRegistry::new(&REGISTRY);
    let mut staged = Staged::new("border-crossing", registry, HORIZON);
    staged.turns(3);
    let first = drain(&ASKED);
    assert_eq!(first.len(), 1);
    assert_eq!(
        (first[0].0.turn, first[0].1.reply),
        (SIGHTING, Reply::Later)
    );

    let path = temp("pending");
    staged.game.save_campaign(&path).unwrap();
    let mut loaded = Simulation::load_campaign_with_agents(&path, registry).unwrap();
    fs::remove_file(path).unwrap();
    for step in 0..5 {
        staged.run.before_turn(&mut loaded, staged.done);
        loaded.simulate_turn();
        let resumed = drain(&ASKED);
        staged.turn();
        let original = drain(&ASKED);
        assert_eq!(
            format!("{original:?}"),
            format!("{resumed:?}"),
            "asks of resumed turn {step}"
        );
        if step == 0 {
            assert_eq!(original.len(), 1, "the pending question is asked again");
            assert_eq!(original[0].0.version, first[0].0.version);
            assert_eq!(original[0].1.reply, Reply::Choose(Stance::Guard));
        }
        assert_eq!(world(&staged.game), world(&loaded), "turn {step}");
    }
}

#[test]
fn new_evidence_replaces_a_question_still_waiting_for_its_answer() {
    spy!(REGISTRY, ASKED, Script::LaterAlways);
    let mut staged = Staged::new("border-crossing", AgentRegistry::new(&REGISTRY), HORIZON);
    // The sighting, a turn with nothing new, then the units step into the fog.
    staged.turns(5);
    let asked = drain(&ASKED);
    let turns: Vec<_> = asked.iter().map(|(q, _)| q.turn).collect();
    assert_eq!(turns, [SIGHTING, SIGHTING + 1, SIGHTING + 2]);
    assert_eq!(asked[1].0.version, asked[0].0.version);
    assert!(asked[2].0.version > asked[1].0.version);
    assert!(asked[2].0.unseen() > 0);
    assert!(!asked[2].0.guarded, "no unanswered choice may act");
}

#[test]
fn forecasts_and_guards_cross_turn_256() {
    spy!(REGISTRY, ASKED, Script::Horizon);
    let play = |start: u32| {
        let mut staged = Staged::new("border-crossing", AgentRegistry::new(&REGISTRY), HORIZON);
        WorldBuilder::new(&mut staged.game).start_turn(start as i32);
        // An imagined attack rolls dice seeded by the turn.
        staged.game.set_imagining(false);
        staged.turns(10);
        drain(&ASKED)
    };
    let shifted = |asked: &[(Question, Answer)], start: u32| -> Vec<_> {
        asked
            .iter()
            .map(|(q, a)| {
                (
                    q.turn - start,
                    q.opened - start,
                    q.due - start,
                    q.episode,
                    q.version,
                    q.chances,
                    q.guarded,
                    a.reply,
                    a.reason,
                )
            })
            .collect()
    };
    let late_start = 254 - (SIGHTING - START);
    let early = play(START);
    let late = play(late_start);
    let first = &late[0].0;
    assert_eq!((first.turn, first.opened, first.due), (254, 254, 259));
    assert_eq!(first.due - first.opened, 5);
    assert!(
        late.iter().any(|(q, _)| q.turn >= 256 && q.guarded),
        "no guard was carried past turn 256: {:?}",
        shifted(&late, late_start)
    );
    assert_eq!(shifted(&early, START), shifted(&late, late_start));
}

/// One off-turn prompt: what it was, and the orders in the slot around it.
type Prompted = Mutex<Vec<(String, u32, Option<Orders>, Option<Orders>)>>;

struct Watched {
    inner: Directed<Horizon>,
    prompts: &'static Prompted,
}

impl SeatAgent for Watched {
    fn configure_profile(
        &self,
        memory: &mut AgentMemory,
        source: Option<&str>,
    ) -> Result<Option<serde_json::Value>, String> {
        self.inner.configure_profile(memory, source)
    }

    fn take_turn(&self, turn: &mut SeatTurn<'_>) {
        self.inner.take_turn(turn);
    }

    fn answer(&self, view: &SeatView<'_>, memory: &mut AgentMemory, prompt: &Prompt) -> Command {
        let orders = |slot: &[u8]| open(slot).map(|(saved, _)| saved.3);
        let before = orders(memory);
        let command = self.inner.answer(view, memory, prompt);
        self.prompts.lock().unwrap().push((
            format!("{prompt:?}"),
            view.turn(),
            before,
            orders(memory),
        ));
        command
    }
}

#[test]
fn an_offer_between_turns_is_answered_under_the_last_orders() {
    static PROMPTS: Prompted = Mutex::new(Vec::new());
    static AGENT: Watched = Watched {
        inner: Directed(Horizon),
        prompts: &PROMPTS,
    };
    static REGISTRY: [AgentEntry; 1] = [AgentEntry {
        id: HORIZON,
        name: "sonata-horizon",
        agent: &AGENT,
    }];
    let registry = AgentRegistry::new(&REGISTRY);
    let mut staged = Staged::new("border-crossing", registry, HORIZON);
    staged.turns(3);
    PROMPTS.lock().unwrap().clear();

    // Egypt offers Rome a gift.
    let mut offer = TreatyOffer::default();
    offer.terms[0].gold = 10;
    staged.game.apply(Command::ProposeTreaty(SEAT, offer));
    let prompts = std::mem::take(&mut *PROMPTS.lock().unwrap());
    let (_, turn, before, after) = prompts
        .iter()
        .find(|(prompt, ..)| prompt.starts_with("DealOffered"))
        .expect("the offer reached the agent");
    assert_eq!(*turn as i32, staged.game.turn());
    let guard = before.expect("notes").guard.expect("a city to guard");
    assert_ne!(guard, CAPITAL);
    assert!(
        staged
            .game
            .cities_owned_by(SEAT)
            .any(|c| (c.x, c.y) == guard)
    );
    assert_eq!(after, before);

    let path = temp("offer");
    staged.game.save_campaign(&path).unwrap();
    let mut loaded = Simulation::load_campaign_with_agents(&path, registry).unwrap();
    fs::remove_file(path).unwrap();
    staged.run.before_turn(&mut loaded, staged.done);
    loaded.simulate_turn();
    staged.turn();
    assert_eq!(world(&staged.game), world(&loaded));
}

#[test]
fn imagining_off_still_answers() {
    spy!(REGISTRY, ASKED, Script::Horizon);
    let mut staged = Staged::new("border-crossing", AgentRegistry::new(&REGISTRY), HORIZON);
    staged.game.set_imagining(false);
    staged.turns(3);
    let asked = drain(&ASKED);
    let (question, answer) = asked.first().expect("a question");
    assert_eq!(question.imagined, None);
    assert_eq!(answer.reply, Reply::Choose(Stance::Guard));
}

/// Byte for byte. The staged worlds cannot show this: even the Director's
/// save of one differs once it is loaded.
#[test]
fn a_generated_game_saves_loads_and_continues_identically() {
    spy!(REGISTRY, ASKED, Script::Horizon);
    let registry = AgentRegistry::new(&REGISTRY);
    let mut game = Simulation::new(civcraft_mapgen::generate(42));
    game.enable_all_civilizations_as_ai();
    seat(&mut game, registry, HORIZON);
    let mut open = false;
    while !open {
        assert!(game.turn() < 120, "no neighbour came near");
        game.simulate_turn();
        open = !drain(&ASKED).is_empty();
    }
    let path = temp("generated");
    game.save_campaign(&path).unwrap();
    let mut loaded = Simulation::load_campaign_with_agents(&path, registry).unwrap();
    fs::remove_file(path).unwrap();
    let play = |game: &mut Simulation| {
        for _ in 0..25 {
            game.simulate_turn();
        }
        (
            format!("{:?}", drain(&ASKED)),
            game.encode_campaign().unwrap(),
        )
    };
    let (original, resumed) = (play(&mut game), play(&mut loaded));
    assert!(original.0.contains("Question"));
    assert_eq!(original.0, resumed.0);
    assert!(original.1 == resumed.1, "the loaded game diverged");
}

/// The reply on file is used, and what the file does not hold is a fallback,
/// never a choice of the model.
#[test]
fn a_recorded_reply_plays_and_the_rest_is_a_fallback() {
    static ASKED: Asked = Mutex::new(Vec::new());
    struct Replay;
    impl Strategist for Replay {
        fn decide(&self, q: &Question) -> Answer {
            let file = include_str!("../../../data/agents/border/recorded-crossing.toml");
            let answer = Recorded(file).decide(q);
            ASKED.lock().unwrap().push((q.clone(), answer.clone()));
            answer
        }
        fn imagines(&self) -> bool {
            true
        }
    }
    static AGENT: Directed<Replay> = Directed(Replay);
    static REGISTRY: [AgentEntry; 1] = [AgentEntry {
        id: HORIZON,
        name: "recorded",
        agent: &AGENT,
    }];
    let mut staged = Staged::new("border-crossing", AgentRegistry::new(&REGISTRY), HORIZON);
    staged.turns(5);
    let asked = drain(&ASKED);
    assert_eq!(asked[0].1.reply, Reply::Choose(Stance::Guard));
    assert!(asked[0].1.steps.starts_with("authored:none:none"));
    assert_eq!(asked[1].1.reply, Reply::Unavailable);
    assert!(asked[1].0.guarded, "the recorded choice still stands");
}
