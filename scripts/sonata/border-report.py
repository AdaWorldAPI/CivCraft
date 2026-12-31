#!/usr/bin/env python3
"""Read the border_* traces of lean headless reports: one seat's timeline, or scores."""
import argparse
import json
import math
import re
import statistics
from collections import defaultdict
from pathlib import Path

STANCES = ("follow", "scout", "guard", "later", "fallback")
OUTCOMES = ("hostile", "quiet", "censored")
LEADS = (2, 5, 20)
KEYS = {
    "border_wake": "version steps gap",
    "border_question": "episode rival city opened due version now insight unseen away "
                       "p2 p5 p20 safe options imagined",
    "border_answer": "episode stance by reason recipes",
    "border_forecast": "episode rival lead issued due version chance",
    "border_resolved": "episode rival lead issued due chance outcome",
    "border_order": "guard scout",
    "border_release": "episode reason",
    "border_imagined": "turns games",
    "border_effect": "episode follow guard low high worth spare",
    "border_refused": "episode why",
}
NUMBERS = {
    "border_forecast": ("lead", "issued", "due", "chance"),
    "border_resolved": ("lead", "issued", "due", "chance"),
    "border_imagined": ("turns", "games"),
}


def parse(kind, detail):
    """The key=value pairs of one border trace, or a ValueError saying what is wrong."""
    if kind not in KEYS:
        raise ValueError("unknown border trace kind")
    fields = {}
    for word in detail.split():
        key, sep, value = word.partition("=")
        if not sep or not key or not value or key in fields:
            raise ValueError(f"bad or repeated token {word!r}")
        fields[key] = value
    expected = set(KEYS[kind].split())
    if kind == "border_question":
        # Reports before the counterfactual player lack it.
        fields.setdefault("attitude", "-")
        expected.add("attitude")
    if set(fields) != expected:
        raise ValueError(f"missing keys {sorted(expected - set(fields))}, "
                         f"unexpected keys {sorted(set(fields) - expected)}")
    for key in NUMBERS.get(kind, ()):
        if not re.fullmatch(r"\d+", fields[key]):
            raise ValueError(f"{key} is not a number: {fields[key]!r}")
        fields[key] = int(fields[key])
    if "lead" in fields and fields["lead"] not in LEADS:
        raise ValueError(f"unknown lead {fields['lead']}")
    if "chance" in fields and fields["chance"] > 100:
        raise ValueError(f"chance above 100: {fields['chance']}")
    if kind == "border_answer" and fields["stance"] not in STANCES:
        raise ValueError(f"unknown stance word {fields['stance']!r}")
    if kind == "border_resolved" and fields["outcome"] not in OUTCOMES:
        raise ValueError(f"unknown outcome word {fields['outcome']!r}")
    if kind == "border_wake" and not re.fullmatch(r"-|\d+\.\.\d+", fields["gap"]):
        raise ValueError(f"bad gap {fields['gap']!r}")
    if kind == "border_question" and not re.fullmatch(
            r"-|follow:(held|lost),guard:(held|lost)", fields["imagined"]):
        raise ValueError(f"bad imagined {fields['imagined']!r}")
    return fields


def activity(row, seat):
    """A line for a unit, production or war event of this seat, else None."""
    kind, p = row["kind"], row.get("payload", {})
    if kind == "production.completed":
        if any(e["kind"] == "civilization" and e["id"] == seat for e in row["entities"]):
            return f"produced {p['item']}"
    elif kind in ("military.combat", "military.bombard"):
        if seat in (p["attacker_owner"], p.get("defender_owner")):
            verb = "combat" if kind == "military.combat" else "bombard"
            return (f"{verb}: seat {p['attacker_owner']} {p['attacker_kind']} vs "
                    f"seat {p.get('defender_owner', '-')} {p.get('defender_kind', '-')}")
    elif kind == "lifecycle.changed" and p["event"] == "city_transferred":
        if seat in (p["city"]["owner"], p["new_owner"]):
            return (f"city {p['city']['name']} passed from seat {p['city']['owner']} "
                    f"to seat {p['new_owner']} ({p['reason']})")
    elif kind == "lifecycle.changed" and p["event"] == "city_destroyed":
        if seat in (p["city"]["owner"], p.get("by_owner")):
            return (f"city {p['city']['name']} of seat {p['city']['owner']} "
                    f"destroyed ({p['reason']})")
    elif kind == "diplomacy.transition" and p["action"] in ("war_declared", "peace_made"):
        if seat in (p["actor"], p["other"]):
            return f"{p['action']}: seat {p['actor']} -> seat {p['other']}"
    return None


def load(path, timeline_seat=None):
    """Border traces in stream order, plus the timeline seat's other events."""
    report = json.loads(path.read_text(encoding="utf-8"))
    run = report["run"]
    if run["status"] != "completed":
        raise ValueError(f"{path}: finish the headless run first")
    if report["coverage"]["collector_dropped_events"]:
        raise ValueError(f"{path}: incomplete events. Rerun with a larger event budget")
    if run["configuration"]["report_detail"] != "lean":
        raise ValueError(f"{path}: use --report-detail lean so trace strings are available")
    evidence = report["evidence"]["events"]
    stream = (path.parent / evidence["path"]).resolve()
    if path.parent.resolve() not in stream.parents:
        raise ValueError(f"{path}: the events file must be inside the report directory")
    traces, others, seen = [], [], 0
    with stream.open(encoding="utf-8") as source:
        for seen, line in enumerate(source, 1):
            row = json.loads(line)
            if row["kind"] == "agent.trace_limit":
                raise ValueError(f"{path}: the turn trace limit was reached")
            if row["kind"] == "agent.trace":
                event = row["payload"]
                if not event["kind"].startswith("border_"):
                    continue
                try:
                    fields = parse(event["kind"], event["detail"])
                except ValueError as exc:
                    raise ValueError(
                        f"{path}: events line {seen}, turn {row['turn']}, seat {event['seat']}, "
                        f"{event['kind']} {event['detail']!r}: {exc}") from None
                traces.append((seen, row["turn"], event["seat"], event["kind"], fields))
            elif timeline_seat is not None and (text := activity(row, timeline_seat)):
                others.append((seen, row["turn"], text))
    if seen != evidence["records"] or stream.stat().st_size != evidence["bytes"]:
        raise ValueError(f"{path}: events file differs from the report")
    return report, traces, others


def human(kind, f):
    if kind == "border_wake":
        return f"wake      version {f['version']}, steps {f['steps']}, gap {f['gap']}"
    if kind == "border_question":
        return (f"question  e{f['episode']} rival {f['rival']} city {f['city']} "
                f"(opened {f['opened']}, due {f['due']}, v{f['version']}, now {f['now']}); "
                f"insight {f['insight']}, unseen {f['unseen']}, away {f['away']}; "
                f"p2/p5/p20 {f['p2']}/{f['p5']}/{f['p20']}; last safe action {f['safe']}; "
                f"options {f['options']}; imagined {f['imagined']}")
    if kind == "border_answer":
        return (f"stance    e{f['episode']} {f['stance']} by {f['by']}: {f['reason']} "
                f"[recipes {f['recipes']}]")
    if kind == "border_forecast":
        return (f"forecast  e{f['episode']} rival {f['rival']}: {f['chance']}% within "
                f"{f['lead']} (issued {f['issued']}, due {f['due']}, v{f['version']})")
    if kind == "border_resolved":
        return (f"resolved  e{f['episode']} rival {f['rival']} lead {f['lead']}: {f['outcome']} "
                f"(said {f['chance']}%, issued {f['issued']}, due {f['due']})")
    if kind == "border_order":
        return f"order     guard {f['guard']}, scout {f['scout']}"
    if kind == "border_release":
        return f"release   e{f['episode']}: {f['reason']}"
    if kind == "border_effect":
        return (f"effect    e{f['episode']}: city holds {f['follow']}, with a guard {f['guard']} "
                f"(adds {f['low']} to {f['high']}); worth {f['worth']}, spare soldier {f['spare']}")
    if kind == "border_refused":
        return f"refused   e{f['episode']}: {f['why']}"
    return f"imagined  {f['turns']} turns, {f['games']} games"


def timeline(path, seat):
    report, traces, others = load(path, seat)
    lines = [(n, turn, human(kind, f)) for n, turn, s, kind, f in traces if s == seat]
    if not lines:
        raise ValueError(f"{path}: no border traces for seat {seat}")
    turns = {turn for _, turn, _ in lines}
    lines += [(n, turn, "event     " + text) for n, turn, text in others if turn in turns]
    name = report["run"].get("scenario", {}).get("agents", {}).get(str(seat), "unknown")
    print(f"{path}: seat {seat} ({name})")
    current = None
    for _, turn, text in sorted(lines):
        if turn != current:
            print(f"turn {turn}")
            current = turn
        print(f"  {text}")


def number(value):
    return "n/a" if value is None else f"{value:.4f}"


def summary(paths):
    groups = defaultdict(lambda: {"issued": 0, "hostile": 0, "quiet": 0, "censored": 0,
                                  "unresolved": 0, "scored": []})
    alarms = defaultdict(lambda: defaultdict(int))
    # agent -> figure -> one value per game
    finals = defaultdict(lambda: defaultdict(list))
    for path in paths:
        report, traces, _ = load(path)
        names = report["run"].get("scenario", {}).get("agents", {})

        def agent(seat):
            return names.get(str(seat), f"unknown (seat {seat})")

        forecasts, answers, five = {}, defaultdict(list), defaultdict(list)
        for n, turn, seat, kind, f in traces:
            if kind == "border_answer":
                answers[seat, f["episode"]].append((turn, f["stance"]))
            if kind not in ("border_forecast", "border_resolved"):
                continue
            key = (seat, f["episode"], f["rival"], f["lead"], f["issued"])
            where = f"{path}: events line {n}, turn {turn}, seat {seat}, {kind} {key[1:]}"
            if kind == "border_forecast":
                if key in forecasts:
                    raise ValueError(f"{where}: forecast issued twice")
                forecasts[key] = [f, None]
                continue
            if key not in forecasts or forecasts[key][1] is not None:
                raise ValueError(f"{where}: no open forecast to resolve")
            issued = forecasts[key][0]
            if (issued["due"], issued["chance"]) != (f["due"], f["chance"]):
                raise ValueError(f"{where}: due or chance differs from the forecast")
            forecasts[key][1] = f["outcome"]
        for (seat, episode, _, lead, _), (f, outcome) in forecasts.items():
            group = groups[agent(seat), lead]
            group["issued"] += 1
            group[outcome or "unresolved"] += 1
            if outcome in ("hostile", "quiet"):
                group["scored"].append((f["chance"] / 100, int(outcome == "hostile")))
                if lead == 5:
                    five[seat, episode].append((f["due"], outcome))
        for (seat, _), given in answers.items():
            alarms[agent(seat)]["fallback answers"] += sum(s == "fallback" for _, s in given)
        for (seat, episode), results in five.items():
            count = alarms[agent(seat)]
            given = answers.get((seat, episode), [])
            usable = [(turn, s) for turn, s in given if s != "fallback"]
            if given and not usable:
                count["fallback-only episodes excluded"] += 1
                continue
            hostile = [due for due, outcome in results if outcome == "hostile"]
            if hostile:
                guarded = any(s == "guard" and turn <= min(hostile) for turn, s in usable)
                count["hits" if guarded else "misses"] += 1
            elif any(s == "guard" for _, s in usable):
                count["false alarms"] += 1
            else:
                count["quiet without guard"] += 1
        game = defaultdict(lambda: defaultdict(list))
        for civ in report.get("summary", {}).get("civilizations") or []:
            if str(civ["id"]) in names:
                for figure in ("score", "cities"):
                    if figure in civ:
                        game[names[str(civ["id"])]][figure].append(civ[figure])
        for name, figures in game.items():
            for figure, values in figures.items():
                finals[name][figure].append(statistics.fmean(values))

    print(f"distinct games: {len(paths)}")
    print("The unit is the game; turns and forecasts within a game are not independent samples.")
    print("\nforecasts (Brier over hostile and quiet only; baseline says probability 0)")
    for (name, lead), g in sorted(groups.items()):
        n = len(g["scored"])
        brier = sum((p - o) ** 2 for p, o in g["scored"]) / n if n else None
        base = sum(o for _, o in g["scored"]) / n if n else None
        skill = 1 - brier / base if base else None
        print(f"  {name} lead {lead}: issued {g['issued']}, hostile {g['hostile']}, "
              f"quiet {g['quiet']}, censored {g['censored']}, unresolved {g['unresolved']}; "
              f"scored {n}: brier {number(brier)}, baseline {number(base)}, skill {number(skill)}")
    print("\nguard against the lead-5 outcome (counted per episode)")
    for name, count in sorted(alarms.items()):
        labels = ("hits", "misses", "false alarms", "quiet without guard",
                  "fallback answers", "fallback-only episodes excluded")
        print(f"  {name}: " + ", ".join(f"{label} {count[label]}" for label in labels))
    print("\nfinal figures per game (mean, standard error)")
    if not finals:
        print("  none in these reports")
    for name, figures in sorted(finals.items()):
        for figure, values in sorted(figures.items()):
            n = len(values)
            error = statistics.stdev(values) / math.sqrt(n) if n > 1 else None
            print(f"  {name} {figure}: mean {statistics.fmean(values):.2f}, "
                  f"se {'n/a' if error is None else f'{error:.2f}'}, games {n}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reports", nargs="+", type=Path)
    parser.add_argument("--timeline", type=int, metavar="SEAT")
    args = parser.parse_args()
    try:
        if len({path.resolve() for path in args.reports}) != len(args.reports):
            raise ValueError("The same report was given twice")
        if args.timeline is None:
            summary(args.reports)
        elif len(args.reports) != 1:
            raise ValueError("--timeline takes exactly one report")
        else:
            timeline(args.reports[0], args.timeline)
    except (OSError, ValueError, KeyError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
