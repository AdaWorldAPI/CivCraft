# Services

CivCraft on a server: a game that plays itself. One nation is played by
`sonata-recipes`, which reasons with lance-graph in the same process. When it
loses a city, the [finder](../experiments/decision-finder/README.md) plays the
turns before it out again, also there.

| Crate | Knows CivCraft? | What it does |
| --- | --- | --- |
| [`world-host`](world-host) | no | keeps the pace, remembers what happened, answers `/health` and `/` |
| [`civcraft`](civcraft) | yes | the game, its player, and why a city was lost |
| [`table`](table/README.md) | yes | a game for several people in their browsers, on its own |
| [`rulebook`](rulebook) | yes | the rules as relations in lance-graph's cube, to reason over |
| [`plug`](plug) | yes | its class in OGAR, `0x1B01`, and the events in it, as a hot-plug |
| [`trial-judge`](../experiments/trial-judge) | no | which played-out alternative may be called a cause |

Another game needs a `World`: one step, and how things stand. To say why
something happened it also needs a way to play its alternatives out. The finder
does that by copying the whole game 128 times or more, which a large world does
not allow.

## Run

Needs `lance-graph` and `ndarray` checked out beside CivCraft.

    cd services/civcraft
    cargo run --release
    curl localhost:8080

or `docker build -t civcraft .` in the top folder. The variables are in
[`main.rs`](civcraft/src/main.rs).

`/` shows everything the program knows, also what the nation itself cannot see.
There is no password, and nothing can be changed from outside: whoever has the address can read along.

[`table`](table/README.md) is another service with a `Dockerfile` of its own. It is made for a
public address: without the link to a seat there is nothing to see.

## Not there yet

- Ada: no line to her, and no persona in the game. See Linear EXO-684.
- With a volume at `/data` a restart goes on with the game. The numbers of the
  moments begin at 1 again, and a city lost right after it can only be followed
  back to there.
