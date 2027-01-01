# A table for several people

A game of CivCraft in the browser. Four seats, a secret link for each, and a computer in
every seat that nobody has taken. It works on a phone too.

    cd services/table
    cargo run --release

It prints the link of the first seat. Whoever opens that link is the host and finds an
"Invite a friend" button beside every free seat. It needs no Civilization III files: the
landscape is CivCraft's own tileset, the cities are rendered from our own models, and the
units are our own figures, or [pictures from Freeciv](art/freeciv/README.md) where there is none yet.

| Variable | Meaning | Default |
| --- | --- | --- |
| `PORT` | where the table is | 8080 |
| `TABLE_PATIENCE` | seconds the others have once the first is ready | 180 |
| `TABLE_SAVE` | a file to go on from after a restart; the seats are kept beside it | not kept |
| `TABLE_ADDRESS` | the address in front of the link that is printed | `http://localhost:PORT` |

## On a server

[`Dockerfile`](Dockerfile) makes it a service; build it from the top folder. With a volume at
`/data` the game and the seats outlast a restart, and the links stay the same. On Railway the
printed link has the public address. `/health` says whether it runs.

## How it goes

- Everybody moves at the same time. The next turn begins when all who are there have ended
  theirs, or when the time is up.
- Whoever has closed the page is away after 40 seconds and holds up nobody. While nobody is
  there, the game waits.
- A friend can come in the middle of a game and takes over from the computer. The host can
  give a seat back to it.
- Two people make peace when both have offered it.

## How it is built

A person's seat is an agent's seat like a computer's
([`person.rs`](src/person.rs)). So the page shows what the nation knows and no more, and the
game checks every move the same way. `Simulation::seat_session` opens such a seat while the
table waits. A language model could sit down through the same door.

The landscape is in [`art`](art), made from `data/tilesets/civcraft` by
`scripts/table-art.py`: 3.4 MB that a browser loads once and keeps. [`land.js`](src/land.js)
picks the piece for each tile by the desktop's rules. `scripts/table-cities.py` models the cities
of the five culture groups in three sizes, a village and a mine, and renders them with Blender
(about seven minutes); `scripts/table-parchment.py` makes the parchment of the panels. `scripts/table-figures.py` cuts the
units and resources out of our sheets in `art/figures`, where magenta cloth takes the colour of the
nation.

The book ([`book.rs`](src/book.rs), [`book.js`](src/book.js)) is the tree of advances with a page
for every advance, unit, building and government. Everything in it comes from the rules: the sentences are
made from the same values that a program reasons over (`rules::effects`, `rules::tree`).
A far advance can be made the goal, and the game finds the way.

The key of a seat stands behind the `#` of its link and then in a header, so it is in no
address. The link of the first seat is printed at the start and so is in the log: whoever can
read the log can play it.

## Not there yet

- Trade, treaties other than peace, the worklist, ships with passengers, bombardment,
  aircraft and the United Nations.
- Automatic workers.
- Another difficulty than Regent. The game treats everybody at the table as it treats a
  computer, and only on Regent do people and computers pay the same.
- News about what happened to others, and seeing the computers move.
- Pictures of our own for the units after the first two sheets, for aluminum and uranium, and cities of later eras. The desktop takes them from
  Civilization III.
- Ada. See Linear EXO-684.
