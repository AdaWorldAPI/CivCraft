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
| `sonata-weigh` | 8 | The chance of war, what a guard would change, what the city is worth and what the guard costs, kept apart and multiplied. |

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

## First results (2026-12-31)

Measured at commit `bb5f1785`. They stay here as the baseline. Horizon then still
put the guard back after every soldier had been seen elsewhere. The second round
below has that fixed.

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

## Second round: four quantities apart (2026-12-31)

Horizon worked out whether a guard would help and then ignored it, and it took a
missing imagined attack for danger. The imagined answer is also a poor guide: at
the staged crossing it says that the city falls with or without the guard,
because it lets the attack come at once.

`sonata-weigh` keeps these apart:

- **Chance of war:** measured rates. Horizon's "trust" is gone.
- **Effect of a guard:** the chance that the city holds with and without it, from
  the game's combat forecast, over every turn the attack could come. It costs no
  imagined turns. Unknown stays unknown, and is a reason to look.
- **Worth of the city:** Sonata's own value for a city, in shields.
- **Cost of the guard:** 0.25 shields for a spare soldier, 20 for a recruit. Guesses.

The effect is close to the truth. At the crossing it says 41% without a guard and
87% once the guard has arrived. Over 100 seeds the city held 53 and 83 times.

| Staged crossing, seeds 101–200 | City held |
| --- | ---: |
| Director | 53 |
| Horizon | 83 |
| Weigh | 53 |
| Weigh, a spare soldier costs nothing | 83 |

A second trial on seeds 1001–1096 gave 83 of 96 with Horizon's guard and 55 of 96
without. Played on for 180 turns, those 96 pairs still differ by 20.8 ± 4.6 points
of score in favour of the guard, where the Director averages 214. So the effect of
one early order lasts. Whole games show nothing because the situation is rare. The
rival in this scenario stays passive after its attack.

At a 2.7% chance of war Weigh finds the guard not worth 0.25 shields, so it gives
up what Horizon won. The outcome hangs on a guessed cost.

Whole games on seeds not used before (93001–93016, otherwise as above):

| Change against the pass-through | Score | Cities | Guards in visits: war / quiet |
| --- | ---: | ---: | ---: |
| Horizon | −2.4 ± 2.8 | −0.1 ± 0.3 | 7 of 49 / 219 |
| Weigh | −2.6 ± 2.0 | −0.2 ± 0.2 | 0 of 58 / 29 |
| Weigh, spare soldier free | −7.1 ± 4.0 | 0.0 ± 0.4 | 3 of 45 / 247 |

None is better than leaving it to the Director. Weigh's forecasts are the first
that are not worse than "peace will last": skill +0.02, +0.03 and +0.08 at 2, 5
and 20 turns. That comes from the right overall rate. They hardly tell one visit
from another: a visit that led to war got the higher chance 55% of the time, and
50% would be a coin.

## What the evidence earns in lance-graph

[`certify`](../experiments/border-recipes/src/bin/certify.rs) puts our visits and
the 100 staged pairs through lance-graph's certification folds and writes the
result into `CausalEdge64` bits 59–63, the `EpistemicState5` field. "By chance" is
the share of 2,000 shuffles of the exposure that earn at least as much.

| Relation | Seeds 91001–16 | By chance | Seeds 93001–16 | By chance |
| --- | --- | ---: | --- | ---: |
| Three or more soldiers → war | `CausalCandidate` | 0.6% | `Related` | 82% |
| Two or more soldiers → war | `CausalCandidate` | 1.8% | `Related` | 81% |
| An earlier war after a visit → war | `Related` | 66% | `Related` | 67% |
| Annoyed or furious → war | `Associated` | 94% | `Open` | 100% |

| Relation | Trial | Earned | By chance |
| --- | --- | --- | ---: |
| Guard → city holds, staged crossing | 83 of 100 against 53 of 100 | `Causes` | 44% |

- The field keeps two of our claims in their place: observation stops at
  `CausalCandidate`, and only an executed trial reaches `Causes`.
- The folds compare rates and have no test against chance. `Related` and below say
  almost nothing. `Causes` is right here (31 seeds against 1), but any difference
  between the arms earns it, so noise does 44% of the time.
- A certificate belongs to its population. Force size lost its rung on new games.
- The shuffles treat visits in one game as independent, so the true shares are
  higher still.
- Whether something was observed, remembered or imagined is not part of the field.
  lance-graph keeps that with the evidence. Neither are times: the current edge
  layout has none.
- The topology stays `Unknown`. Only a recorded chain of steps may change it.

`sonata-weigh` does not read these certificates yet.

## Can the method be trusted?

Checked on 2026-12-31 together with the decision finder of stockfish-rs, using its
`judge` at `bd6f6be`: a cause needs two trials that each pass Fisher's exact test at
1%, the first with 32 games a lane and the second with 96. The outcome is whether
the city is held.

**Identical players.** 3,200 games of the Director, cut into arms with different
seeds, 20,000 decisions drawn from them:

| Seeds | Clear in the first trial | False causes | lance-graph's bare comparison |
| --- | --- | --- | --- |
| Scrambled | 0.41% | 0 | 46% |
| Consecutive | 4.60% | 14 (0.07%) | 47% |

Consecutive seeds are not independent: the game's generator is a single word, so
neighbouring seeds give similar games. Totals of 32 consecutive games vary 2.3 times
as much as independent games would. Use scrambled seeds. Our earlier trials used
consecutive ones, so the guard was tested again with scrambled seeds: 19 against 31 of
32, then 50 against 81 of 96. Game by game, 12 changed for the better and none for
the worse, then 32 and 1. It is still a cause.

**The forecast in `effect.rs`.** Twelve positions with one defender: one to four
Archers, Swordsmen or Horsemen, 96 pairs each. The forecast is the one for a guard
that arrives in time.

| | Forecast error, mean | Bias |
| --- | --- | --- |
| Held without the guard | 0.16 | −0.16 |
| Held with the guard | 0.06 | +0.02 |
| What the guard adds | 0.19 | +0.17 |

It promises almost twice what the guard adds (0.40 against 0.22) and does not rank
the positions (correlation 0.19). One likely reason: the Director sends a second
defender by itself once war breaks out, and the forecast does not know that. With two
defenders already there it promises 0.20 on average, but the order then changed none
of 1,152 pairs.

**The forecast, corrected (2027-01-01).** That reason is right, though no soldier
marches there. Of the 0.40 promised, the order is worth 0.22, the city gets 0.16
without it, and 0.02 is error:

- Once war is on, Sonata hurries defenders in the city by itself, with the order and
  without it.
- The order asks for two defenders. Where two stand, or Sonata already wants as many
  because of the units in sight, it changes nothing. A further defender would still
  help: a battle removes one defender, and the next one meets the next attacker.

The forecast now counts both. It also lets whoever wins strike again on the next turn,
keeps wounds, and heals the city's defenders as the game does: two points a turn, or all
of them with Barracks. None of its numbers is
fitted to the results. Gain of the guard, promised and real, and the mean error:

| Positions | Before | Now | Real | Error before | Error now |
| --- | --- | --- | --- | --- | --- |
| Twelve with one defender | 0.40 | 0.14 | 0.22 | 0.19 | 0.09 |
| Twelve with two | 0.20 | 0.00 | 0.00 | 0.20 | 0.00 |
| Six unused, a city of size 1 that cannot hurry | 0.44 | 0.37 | 0.41 | 0.06 | 0.04 |
| Six unused, a Warrior as defender | not measured | 0.23 | 0.31 | not measured | 0.16 |

It now ranks the first twelve (correlation 0.75, before 0.19), but promises too little.
Two cases stay poor. Horsemen: it sees no use in the order, which is worth 0.06 to 0.28,
because what Sonata wants falls again when they go out of sight. And a Warrior: the
city replaces it by itself before the attack, which the forecast does not foresee. The
unused positions are 64 pairs each.

In three whole games (seeds 92001–92003, 120 turns) `sonata-weigh` played exactly as
before: it found no guard worth its cost with either forecast. The results of whole
games above are from the old one.

For comparison, [Freeciv](https://github.com/freeciv/freeciv/blob/main/ai/default/daimilitary.c)
adds up the defence of all units in a city and compares the square of the sum with the
square of the danger, so a second defender counts in full. That is a weight for what to
build and not a chance to hold. There, too, the units of a city fall one at a time.

**Opponents.** In the staged scenario the attacker follows a script and never reacts.
In whole games a computer nation follows fixed rules, applied anew to the real state,
the garrison included. It does not foresee our policy. Handing the attackers to those
rules after the declaration of war, 96 pairs over 20 turns:

| Swordsmen | Script: held without, with | Rules: held without, with |
| --- | --- | --- |
| 1 | 60, 91 | 96, 96 |
| 2 | 34, 55 | 37, 60 |
| 3 | 12, 29 | 13, 34 |

A lone Swordsman waits for others and never attacks, so there the guard is worth
nothing. The script had made it look like a cause.

## Still open

- **What predicts war.** Nothing tried so far does: earlier visits, attitude or the
  number of soldiers. Better inputs come before a better policy.
- **Certificates.** Before a policy relies on one it needs a margin or a test
  against chance, and a second population. That belongs in lance-graph.
- **Persona.** ada-rs's personality compiles on its own: its original files with
  six small dependencies, without Lance or DataFusion, 100 tests passing. An
  official crate means moving those files inside ada-rs. A disposition should
  choose what to look into and leave the chances alone.
- **Questions that stay open.** A question still ends on its due turn, even when
  nobody knows where the soldiers went.
- **Recipes.** Of the 34 contract kernels 7 do what their name says and 14 only
  rearrange data. The planner holds real versions of 4, 7, 8 and 11. See
  [`RECIPES.md`](../experiments/border-recipes/RECIPES.md).
- **A live model.** None has been asked. `Recorded` holds the prompt, its version
  and the provenance of each reply.
- **The lance-graph trigger.** At the revisions read, `BatchWriter::cast` records
  intent and wakes nobody, and rs-graph-llm has no Pregel code. The reader here
  is fed in the same process. A live trigger has to carry seat and version.
- **ada-rs and rs-graph-llm players.** Not built.
- **Not measured.** Allocations, resident memory, tokens and cost.
- One guard order at a time: with several, the soonest due city wins.

Revisions read: CivCraft `3810152b`, lance-graph `2888180e`, rs-graph-llm
`ea210151`, rig `bcf5a3b4`, ada-rs `d9f3d247`.
