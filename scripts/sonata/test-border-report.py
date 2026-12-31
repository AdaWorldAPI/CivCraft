"""Contract tests for the border report reader. No campaign required."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).with_name("border-report.py")


def trace(turn, kind, detail, seat=1):
    return {"turn": turn, "kind": "agent.trace",
            "payload": {"seat": seat, "kind": kind, "detail": detail}}


def forecast(episode, chance, outcome=None, lead=5):
    head = f"episode={episode} rival=2 lead={lead} issued=10 due={10 + lead}"
    rows = [trace(10, "border_forecast", f"{head} version=1 chance={chance}")]
    if outcome:
        rows.append(trace(10 + lead, "border_resolved",
                          f"{head} chance={chance} outcome={outcome}"))
    return rows


def answer(episode, stance):
    return trace(11, "border_answer",
                 f"episode={episode} stance={stance} by=rule reason=near recipes=-")


class BorderReport(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.folder = Path(directory.name)

    def write(self, name, rows, score=100, cities=4):
        folder = self.folder / name
        folder.mkdir()
        stream = folder / "events.jsonl"
        stream.write_text("".join(json.dumps(row) + "\n" for row in rows))
        report = folder / "report.json"
        report.write_text(json.dumps({
            "run": {"status": "completed", "configuration": {"report_detail": "lean"},
                    "scenario": {"agents": {"1": "warden"}}},
            "coverage": {"collector_dropped_events": 0},
            "summary": {"civilizations": [{"id": 1, "score": score, "cities": cities},
                                          {"id": 2, "score": 999, "cities": 99}]},
            "evidence": {"events": {"path": stream.name, "bytes": stream.stat().st_size,
                                    "records": len(rows)}},
        }))
        return str(report)

    def run_script(self, *args):
        return subprocess.run([sys.executable, str(SCRIPT), *args],
                              capture_output=True, text=True)

    def output(self, rows):
        result = self.run_script(self.write("game", rows))
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout

    def test_brier_and_skill_by_hand(self):
        # (0.8-1)^2 = .04, (0.4-0)^2 = .16: brier .10; baseline 1/2; skill 0.8.
        text = self.output(forecast(1, 80, "hostile") + forecast(2, 40, "quiet"))
        self.assertIn("warden lead 5: issued 2, hostile 1, quiet 1, censored 0, "
                      "unresolved 0; scored 2: brier 0.1000, baseline 0.5000, skill 0.8000", text)

    def test_skill_is_not_available_when_nothing_hostile_happened(self):
        text = self.output(forecast(1, 40, "quiet"))
        self.assertIn("brier 0.1600, baseline 0.0000, skill n/a", text)

    def test_censored_and_unresolved_are_counted_but_not_scored(self):
        text = self.output(forecast(1, 80, "hostile") + forecast(2, 99, "censored")
                           + forecast(3, 99))
        self.assertIn("issued 3, hostile 1, quiet 0, censored 1, unresolved 1; "
                      "scored 1: brier 0.0400, baseline 1.0000, skill 0.9600", text)

    def test_fallback_answers_are_counted_apart(self):
        rows = [answer(1, "guard"), answer(2, "guard"), answer(3, "scout"),
                answer(4, "fallback")]
        for episode, outcome in ((1, "hostile"), (2, "quiet"), (3, "hostile"), (4, "hostile")):
            rows += forecast(episode, 50, outcome)
        self.assertIn("warden: hits 1, misses 1, false alarms 1, quiet without guard 0, "
                      "fallback answers 1, fallback-only episodes excluded 1", self.output(rows))

    def test_final_figures_are_per_game(self):
        first = self.write("a", forecast(1, 50, "quiet"), score=100, cities=4)
        second = self.write("b", forecast(1, 50, "quiet"), score=200, cities=4)
        text = self.run_script(first, second).stdout
        self.assertIn("distinct games: 2", text)
        self.assertIn("warden score: mean 150.00, se 50.00, games 2", text)
        self.assertIn("warden cities: mean 4.00, se 0.00, games 2", text)

    def test_refuses_malformed_details_and_unknown_words(self):
        for name, kind, detail in (
                ("token", "border_order", "guard=- scout"),
                ("missing", "border_release", "episode=1"),
                ("outcome", "border_resolved",
                 "episode=1 rival=2 lead=5 issued=10 due=15 chance=5 outcome=war"),
                ("kind", "border_extra", "a=1")):
            with self.subTest(name):
                result = self.run_script(self.write(name, [trace(7, kind, detail)]))
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(f"turn 7, seat 1, {kind}", result.stderr)
                self.assertEqual(result.stdout, "")

    def test_timeline_shows_own_events_on_border_turns_only(self):
        def built(turn, seat, item):
            return {"turn": turn, "kind": "production.completed",
                    "entities": [{"kind": "civilization", "id": seat}],
                    "payload": {"item": item}}
        rows = forecast(1, 50, "hostile") + [
            built(10, 1, "Spearman"), built(10, 2, "Catapult"), built(12, 1, "Temple"),
            {"turn": 15, "kind": "diplomacy.transition",
             "payload": {"actor": 2, "other": 1, "action": "war_declared"}}]
        result = self.run_script(self.write("game", rows), "--timeline", "1")
        self.assertEqual(result.returncode, 0, result.stderr)
        for text in ("turn 10", "forecast", "produced Spearman", "resolved",
                     "war_declared: seat 2 -> seat 1"):
            self.assertIn(text, result.stdout)
        self.assertNotIn("Catapult", result.stdout)
        self.assertNotIn("Temple", result.stdout)


if __name__ == "__main__":
    unittest.main()
