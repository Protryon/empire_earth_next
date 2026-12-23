"""Check that a militia decision matches the dispatch and each casualty counts once."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from militia_decisions import coverage, rallies, follow
from granary_pairs import check_militia


def event(ms, kind, text, seat=1):
    return f"EE-AI {ms} p{seat} next next.{kind} {text} | f=10 w=20 s=0 g=10 i=10"


WATCH = ("classic_lua militia.rally victim=45 xy=55,53 raiders=1 classes=cav03_horseman towers=2"
         " covered=0 mobile=1 soldiers=0 nearby=30 sent=1 only=0 force=9 hp=1421 attack=158")
FIGHT = "classic_lua militia fight citizens=1 soldiers=0 raiders=1 odds=7.07 tower=1"
ATTACK = "attack n=1 a=12 b=0 first=45 result=ok"
DEATH = "unit=citizen id=45 killer=2:archer:a"


def launch(t):
    return [event(t, "print", WATCH), event(t, "print", FIGHT), event(t, "cmd", ATTACK)]


class MilitiaDecisions(unittest.TestCase):
    def test_audit_head_counts_only(self):
        note = event(1, "print", "classic_lua militia.count at=1,4 visible=2 force=3")
        order = event(1, "cmd", ATTACK)
        run = event(1, "print", "classic_lua militia run citizens=2 soldiers=0 raiders=2 odds=0.25 tower=0")
        drop = run.replace("0.25", "0.00")
        check_militia([run, order], [note, drop, order], 1)
        for altered in ([note, drop], [drop, order], [note, drop.replace("0.00", "0.80"), order],
                        [note, drop.replace("citizens=2", "citizens=1"), order],
                        [note, drop, order.replace("n=1", "n=2")]):
            with self.assertRaises(ValueError):
                check_militia([run, order], altered, 1)
        for bad in ([note, note], [note, order], [note.replace("p1", "p2")],
                    [note.replace("force=3", "force=2")], [note.replace("print", "cmd")]):
            with self.assertRaises(ValueError):
                check_militia([], bad, 1)

    def test_original_dispatch_by_time(self):
        roster = {}
        lines = launch(1)[1:] + launch(8)[1:]
        r, = rallies(lines, 1, 8, roster, dispatch_ms=8)
        self.assertEqual((r["sent"], r["commands"], roster), (1, 1, {8: {45}}))
        with self.assertRaises(ValueError):
            rallies(lines[:-1], 1, 8, dispatch_ms=8)

    def test_member_attached_to_latest_selection(self):
        rosters = {}
        lines = launch(1) + launch(10) + [event(12, "death", DEATH, 2), event(13, "death", DEATH)]
        a, b = rallies(lines, 1, 90_000, rosters)
        self.assertEqual((a["deaths_1m"], b["deaths_1m"], b["victim_selected"]), (0, 1, 1))
        self.assertEqual(rosters, {1: {45}, 10: {45}})
        self.assertEqual((b["force"], b["raiders"]), (9, 1))

    def test_late_and_neutral_deaths(self):
        for t, killer in ((60_002, DEATH), (5, DEATH.replace("2:", "0:"))):
            r, = rallies(launch(1) + [event(t, "death", killer)], 1, 65_000)
            self.assertEqual(r["deaths_1m"], 0)

    def test_empty_fight(self):
        r, = rallies([event(2, "print", WATCH.replace("sent=1", "sent=0").replace("only=0", "only=1")),
                      event(2, "print", FIGHT.replace("citizens=1", "citizens=0"))], 1, 800)
        self.assertEqual((r["commands"], r["sent"], r["follow_ms"]), (0, 0, 798))

    def test_workers_covered_by_towers(self):
        before = [event(3, "print", FIGHT), event(3, "cmd", ATTACK), event(8, "death", DEATH)]
        after = [event(3, "print", FIGHT.replace("citizens=1", "citizens=0"))]
        report = dict(at="55,53", raiders=1, crew=6, soldiers=0)
        r = coverage(before, after, 1, 3, 10, report)
        self.assertEqual((r["spared"], r["original_deaths"], r["trial_deaths"]), (1, 1, 0))
        paid = "EE-AI 12000 p1 - deposit unit=45 amount=25"
        log = after + [event(3, "print", "classic_lua militia.cover at=55,53"), paid, paid.replace("45", "48"),
                       paid.replace("p1", "p2"), event(40_000, "death", DEATH + " x=-10000 y=-10000 d=20"),
                       event(61_000, "death", DEATH), event(90_001, "death", DEATH)]
        r = coverage(before, log, 1, 3, 90_000, report)
        self.assertEqual((r["trial_deaths"], r["trial_losses"], r["trial_calls"], r["trial_last_call"]),
                         (0, 1, 1, 3))
        self.assertEqual((r["trial_deposits"], r["trial_crew_deposits"], r["observed_ms"]), (50, 25, 60_000))
        for invalid in (dict(crew=0), dict(soldiers=1), dict(raiders=2)):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                coverage(before, after, 1, 3, 10, dict(report, **invalid))

    def test_withdrawal(self):
        lines = [event(2, "print", "classic_lua militia run citizens=3"),
                 event(2, "cmd", "move n=3 result=ok"), event(2, "death", DEATH),
                 event(5, "death", DEATH.replace("45", "44"))]
        self.assertEqual(follow(lines, 1, 2, 10, {45}), (1, 3))
        with self.assertRaises(ValueError):
            follow(lines[:1], 1, 2, 10, {45})
        lines[1] = event(2, "cmd", "move n=1 result=ok")
        with self.assertRaises(ValueError):
            follow(lines, 1, 2, 10, {45})

    def test_missing_or_mismatched_order(self):
        a, b, c = launch(5)
        for bad in ([a], [a, c], [a, b], [a, a], [a, b.replace("citizens=1", "citizens=2"), c],
                    [a.replace("covered=0", "covered=2"), b, c], [a, b, c.replace("n=1", "n=2")],
                    [a, b, event(6, "cmd", ATTACK)], [a, b, c.replace("ok", "refused")]):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                rallies(bad, 1, 70_000)


if __name__ == "__main__":
    unittest.main()
