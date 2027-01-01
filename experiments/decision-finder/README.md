# decision-finder

Which earlier order could have kept a lost city? The finder loads a saved game,
plays it on, and for every city the seat loses it goes back turn by turn and
plays the alternatives out.

## Run

Needs `lance-graph` and `ndarray` checked out beside CivCraft.

    cd experiments/decision-finder
    cargo test
    cargo run --release -- ../../my.save --turns 80

| Option | Meaning | Default |
| --- | --- | --- |
| `--seat N` | whose cities | 1 |
| `--as PLAYER` | who plays the seat, for a save in which a person or the classic AI did | the save's own |
| `--turns N` | how far to play on | 60 |
| `--back N` | how many decisions to go back from a loss | 8 |
| `--seed N`, `--threads N` | the dice of the lanes, and how many games at once | 1, all |
| `--null` | lanes without an order, only with other dice: how often is that a cause? | off |

To make a save: `headless_sim --seed 93001 --map-size tiny --turns 100
--seat-agent 1=sonata-horizon --save-campaign my.save`. Players that can be given
another order are `sonata-director`, `-passthrough`, `-horizon`, `-recipes` and
`-weigh`.

## What it does

1. **What happened.** The save is played on by the seat's own player. All other
   nations follow the game's own rules, not a script. The save does not hold a
   person's later orders, so for a person's game this is how a Sonata player
   would have gone on.
2. **Outcome.** The city is still ours five turns after the turn on which it
   fell. Fixed before any game is played.
3. **Lanes.** `W0` is the player as it is. The others give it one more order:
   send a defender (from that turn on), buy one (that turn), or both. Every lane
   starts from the same copy of the game, with the player's own notes and view.
   An order that changes nothing in any game is no lane.
4. **Trials.** 32 games a lane with new dice, the same for every lane. A lane
   that is clearly better, at 1% in an exact paired test, gets 96 more games with
   other dice. Clear in both trials makes it `Causes` through
   `lance_graph_planner::pearl`; nothing else does.
5. **Back.** The last turn first. It stops where an order saves the city more
   often than not, or where the city was still safe more often than not without
   one: there the loss was not on its way yet.

Before a turn is tried, its copy is played on with its own dice. If that does
not lose the city again, the finder stops with an error.

## What it does not say

- That the player could have known. Orders come from outside, with hindsight.
- What a better plan would have been. Only these three orders are tried.
- That the city was saved for good: five turns are counted. What is left later is
  measured in [What is left of a rescue](#what-is-left-of-a-rescue-2027-01-01).
- Anything about another opponent than these rules.

## First results (2026-12-31)

24 generated games (tiny map, seeds 93001–93024), saved on turn 100 with
`sonata-horizon` on seat 1 and played on for up to 100 turns. The seat lost 14
cities in 11 of them: 7 taken in war, 3 changed sides in peace, 4 destroyed.

| | Cities |
| --- | --- |
| Safe more often than not on the very turn they fell: bad luck | 8 |
| An order clearly helped | 2 |
| No order clearly helped, and one to three turns earlier the loss was not on its way | 4 |

- **El-Amarna**, lost on turn 165. Buying a defender on turn 164 kept it in 66 of
  96 games, against none without.
- **Leptis Magna**, lost on turn 116. Buying one on turn 114 kept it in 25 of 96,
  on turn 113 in 37 of 96, against 0 and 2. On turn 115 it was too late, and on
  turn 112 the city was still safe in 31 of 32 games.
- Sending a defender never changed a game: in war the player raises its garrisons
  by itself. Only 18 lanes were left to try, so "no order helped" says little
  about better plans.
- **Null check**: 165 lanes with other dice and no order gave no cause, and none
  passed even the first trial.

## What is left of a rescue (2027-01-01)

    cargo run --release --bin aftermath -- ../../my.save --turns 100 --back 4 --games 48

It plays every game with an order that is a cause on for 50 turns after the loss,
with new dice, and compares it with the game as it was played.

122 generated games (seeds 93001, 93023 and 93101–93220) lost 56 cities, and for 13
of them an order was a cause. The ranges are 95%, from drawing the 13 rescues again.

| Turns after the loss | City kept more often by | Other cities | People in all cities, this one too |
| --- | --- | --- | --- |
| 5 | 0.52 (0.41 to 0.65) | -0.07 (-0.25 to 0.07) | 1.3 (0.8 to 1.9) |
| 20 | 0.47 (0.34 to 0.61) | 0.11 (-0.15 to 0.34) | 1.8 (1.1 to 2.5) |
| 50 | 0.40 (0.26 to 0.55) | 0.05 (-0.09 to 0.20) | 2.0 (1.3 to 2.6) |

- **It lasts.** After 50 turns 76% (61 to 88) of the gain of the first five is left.
  Less than half was expected before the first result.
- **It stays local.** The nation does not clearly have more other cities. That it has
  more people says little, as the saved city is counted.
- Other dice alone changed how often the city was kept by 0.00 at all three times.
- Who wins the game was not measured.

## Suspense (2027-01-01)

    cargo run --release --bin suspense -- ../../my.save --losses

Ely, Frankel and Kamenica (2015) measure suspense by how far the next thing seen is
expected to move what is believed. People cannot be asked twice, but a game can be
played on from one moment many times. So the program prints what 64 games let one
expect, and beside it how far 32 next turns, each played on 24 times, really move the
chance that a city is kept. The table was worked out from those lines.

| Rank correlation with the real movement | 27 moments with soldiers in sight | 58 moments before 30 losses |
| --- | --- | --- |
| Expected from 64 games | 0.65 (0.33 to 0.84) | 0.63 (0.47 to 0.76) |
| Uncertainty alone, 2p(1-p) | 0.55 (0.17 to 0.81) | 0.59 (0.37 to 0.76) |
| Foreign soldiers in sight | 0.28 (-0.08 to 0.59) | 0.30 (0.02 to 0.54) |

The measure ranks moments well, but it is not shown to be better than uncertainty alone.
