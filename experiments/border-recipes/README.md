# border-recipes

The tournament player "lance-graph", registered as `sonata-recipes` (agent id
6): the facts, options and Sonata tactics of `sonata-horizon`, plus executed
reasoning recipes from `lance-graph-contract`, without any persona.

## Run

    cd experiments/border-recipes
    cargo test
    cargo run --release -- --help

The arguments are those of `headless_sim`; pick players by name.

## What the recipes do at the pinned revision (2888180)

- 31 of 34 kernels declare themselves Operational and 3 Demonstration.
- 14 kernels can move confidence. None calls a NARS truth function:
  confidence moves by fixed or proportional amounts.
- Three are selected here: 11 (contradiction: two beliefs on one topic more
  than 0.5 apart in frequency, -0.2), 10 (calibration) and 21 (skepticism).
- Only 11 can change a decision: `Follow` becomes `Scout`. 10 and 21 run and
  are reported, but nothing reads the confidence they leave.
- So it differs from `sonata-horizon` in one case: a rival trusted enough that
  Horizon stops looking (seven quiet visits or more), and units we lost sight
  of. Horizon follows the Director there. This player goes to look.

`sonata-recorded` (id 7) replays `data/agents/border/recorded-crossing.toml` in
`border-crossing`. Those replies were written by hand. No model has been asked.

[`RECIPES.md`](RECIPES.md) compares what each recipe is meant to do with what its
kernel computes. lance-graph's planner has real versions of 4, 7, 8 and 11.

## Certify the evidence

`certify` asks lance-graph what our visits and staged trials earn, and how often
shuffled data earns the same. The results are in
[`docs/BORDER_CHOICE.md`](../../docs/BORDER_CHOICE.md).

    python3 units.py --visits REPORT.json ... --first-seed 93001 > units.txt
    cargo run --release --bin certify -- units.txt

ada-rs is not wired yet. Its personality files compile without the rest of the
crate, but that boundary is not part of ada-rs.
