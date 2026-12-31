#!/usr/bin/env python3
"""Turn border reports into the unit list `certify` reads, one unit a line:

  visit SOURCE STRATUM INDEPENDENT FORCE HISTORY ATTITUDE WAR
  arm   SOURCE GUARDED HELD

A visit is one episode judged at its 5-turn forecast. SOURCE is the game's seed.
STRATUM is one of four blocks of seeds. INDEPENDENT is 0 for a visit that
overlaps an earlier one by the same rival, which shares its war.
"""
import argparse
import json
from pathlib import Path


def border(path):
    report = json.loads(path.read_text(encoding="utf-8"))
    events = path.parent / report["evidence"]["events"]["path"]
    with events.open(encoding="utf-8") as lines:
        for line in lines:
            row = json.loads(line)
            if row["kind"] == "agent.trace" and row["payload"]["kind"].startswith("border_"):
                fields = dict(w.split("=", 1) for w in row["payload"]["detail"].split())
                yield row["payload"]["kind"], fields


def visits(path, first_seed, seeds):
    seed = json.loads(path.read_text(encoding="utf-8"))["run"]["configuration"]["seed"]
    asked, open_until, wars = {}, {}, set()
    for kind, f in border(path):
        if kind == "border_question" and f["episode"] not in asked:
            alone = int(f["opened"]) > open_until.get(f["rival"], -1)
            open_until[f["rival"]] = max(int(f["due"]), open_until.get(f["rival"], -1))
            asked[f["episode"]] = (f, alone, f["rival"] in wars)
        if kind == "border_resolved" and f["lead"] == "5" and f["outcome"] != "censored":
            q, alone, history = asked[f["episode"]]
            war = f["outcome"] == "hostile"
            stratum = (seed - first_seed) * 4 // seeds
            print("visit", seed, stratum, int(alone), q["insight"], int(history),
                  q["attitude"], int(war))
            if war:
                wars.add(f["rival"])


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--visits", nargs="*", type=Path, default=[])
    parser.add_argument("--first-seed", type=int, default=0)
    parser.add_argument("--seeds", type=int, default=16)
    parser.add_argument("--guarded", nargs="*", type=Path, default=[])
    parser.add_argument("--unguarded", nargs="*", type=Path, default=[])
    args = parser.parse_args()
    for path in args.visits:
        visits(path, args.first_seed, args.seeds)
    for paths, guarded in ((args.guarded, 1), (args.unguarded, 0)):
        for path in paths:
            run = json.loads(path.read_text(encoding="utf-8"))["run"]
            held = run["scenario"]["observations"][-1]["state"]["crossing_owner"] == 1
            print("arm", run["configuration"]["seed"], guarded, int(held))


if __name__ == "__main__":
    main()
