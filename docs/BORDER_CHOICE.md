# The border choice

A neighbour at peace moves soldiers near one of our cities. A strategist picks
one of three stances, and Sonata's own tactics carry it out:

- **Follow:** leave it to the Director's rules.
- **Scout:** send a spare soldier to look where units were lost from sight.
- **Guard:** keep one more defender in the city until the question is answered.

Every strategist gets the same facts and options and the same tactics, so two of
them differ in deliberation alone. The code is in
[`border.rs`](../crates/civcraft-agents/src/border.rs) and its folder.

## Players

| Name | Id | What decides |
| --- | --- | --- |
| `sonata-director` | 3 | The Director. The unchanged baseline. |
| `sonata-passthrough` | 4 | The whole new path, always answering "follow". |
| `sonata-horizon` | 5 | What became of this rival's earlier visits, and an imagined attack. |
| `sonata-recipes` | 6 | Horizon plus executed lance-graph recipes. Separate binary, see [`experiments/border-recipes`](../experiments/border-recipes/README.md). |
| `sonata-recorded` | 7 | Replies from a file, `border-crossing` only. Separate binary. The replies were written by hand. |

Ids 6 and 7 are taken, though `headless_sim` does not register them.

```sh
cargo run --offline --release --bin headless_sim -- --scenario border-crossing \
  --seed 42 --seat-agent 1=sonata-horizon --report /tmp/border/r.json
python3 scripts/sonata/border-report.py --timeline 1 /tmp/border/r.json
python3 scripts/sonata/border-report.py REPORT.json ...   # scores over games
```

| Scenario | Turns | What happens |
| --- | ---: | --- |
| `border-crossing` | 12 | Two Archers come into sight, step into the fog, return, and attack after a declaration. |
| `border-crossing-quiet` | 12 | The same until the fog. Then they go home. |
| `border-passers-by` | 40 | The economic case: five visits, never a war. |

The checks judge the staging. `border_crossing_city_held` also depends on the
seed and the player.

## Where the choice sits

The Director's priorities are written once a turn, by `director::review`: it
scores them, lets the victory plan and a crisis adjust them, and commits the
focus for up to 12 turns. The next turn writes them again. `strategy::review`
reads them for posture and research, and `campaigns::review` uses up a proposed war.
A prompt between turns decodes the memory the last turn saved, so it sees that
turn's priorities. Only the choice of a government writes back.

In peace the Director forgets sightings: `observe_fronts` clears its fronts when
no war is on. A soldier in the fog no longer counts, as if it had gone home.

`Directed` runs before Sonata's turn and passes it `Orders`. A guard order
raises that city's garrison need in `defense::assess`, which moves soldiers and
changes builds. A scout order lends one reserve soldier. Prompts between turns
are answered under the same orders. Sonata's memory layout is unchanged.

## Evidence and time

- The seat publishes numbered versions of what it saw. A wake only names a
  version. Duplicate, late, lost and reordered wakes end in the same state. A gap
  in the log is reported, its pending forecasts are censored, and guards stay.
- *Out of sight*, *not where last seen* and *seen elsewhere* are different facts.
  Only the last lets a guard stand down early.
- One visit is one event, however long it lasts and however many windows ask
  about it. Each visit gets a forecast of war within 2, 5 and 20 turns. The 5-turn
  one decides.
- An answer acts once, on the turn and version it was made for.
- Imagined attacks compare plans. They never enter the record of a rival.

## Results (2026-12-31)

**Staged crossing.** Horizon sent the guard at the first sighting, turn 23, so
two defenders stood there when the war came, against the Director's one. This is
the first decision at which deliberation changed an outcome. On seeds 101–200:

| Player | City held |
| --- | ---: |
| `sonata-director` | 53 of 100 |
| `sonata-horizon` | 83 of 100 |
| `sonata-recipes` | 83 of 100 |

Only Horizon held it in 31 seeds and only the Director in 1. The seeds vary the
dice of one staged position, so this says nothing about how often it arises.

**False alarms.** In `border-passers-by` (seed 42) treasury, city sizes and units
at the end were the same for every player.

**Whole games.** Seeds 92001–92016, tiny maps, 200 turns, every seat in turn,
Classic elsewhere. The seed is the unit.

| Change against the pass-through | Score | Cities |
| --- | ---: | ---: |
| `sonata-horizon` | +0.1 ± 3.0 | 0.0 ± 0.2 |
| `sonata-recipes` | +0.6 ± 3.1 | 0.0 ± 0.3 |

No difference. An earlier run of Horizon on seeds 91001–91016 gave −0.6 ± 3.6.
All 192 seats survived. A game took 5.1 s with the pass-through and 6.2 s with
either other player (medians, four at a time).

**Forecasts.** They were worse than saying "peace will last" at every lead time.
Horizon, same games:

| Lead | Judged | War | Brier | Peace lasts | Skill |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 1,722 | 30 | 0.029 | 0.017 | −0.68 |
| 5 | 1,685 | 42 | 0.037 | 0.025 | −0.49 |
| 20 | 1,527 | 98 | 0.078 | 0.064 | −0.22 |

With no history Horizon says 25%. War within 5 turns followed 2.5% of visits. It
guarded in 228 visits that stayed quiet and in none of the 42 that led to war. So
the right move at the staged crossing came from a bad forecast.

The extra defender also seldom matters: guarding changed the imagined outcome in
28 of 4,075 comparisons.

**Unchanged players.** All 54 `sonata-*` and `director-*` scenarios at seed 42,
an 80-turn game at seed 42 and 60-turn games at seeds 7 and 99 gave the same
events, changes and final figures as before, for both older players. The
pass-through matched the Director in the scenarios and in the seed 42 game.

## Still open

- **Forecast.** Start from a measured base rate, and test it on seeds not used
  here. Expect far fewer guards.
- **Adaptive horizons and persona.** Neither exists yet. Only fixed windows were
  measured.
- **A live model.** None has been asked. `Recorded` holds the prompt, its version
  and the provenance of each reply.
- **The lance-graph trigger.** At the revisions read, `BatchWriter::cast` records
  intent and wakes nobody, and rs-graph-llm has no Pregel code. The reader here
  is fed in the same process. A live trigger has to carry seat and version.
- **ada-rs and rs-graph-llm players.** Not built. Taking ada-rs's personality
  module means taking its full crate, Lance and DataFusion included.
- **Not measured.** Allocations, resident memory, tokens and cost.
- One guard order at a time: with several, the soonest due city wins.

Revisions read: CivCraft `3810152b`, lance-graph `2888180e`, rs-graph-llm
`ea210151`, rig `bcf5a3b4`, ada-rs `d9f3d247`.
