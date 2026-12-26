"""Tests for militia estimates and overlapping loss windows in human and automated games."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import militia_odds as m


def record(ms, body, player=2):
    return f"EE-AI {ms} p{player} - next.print classic_lua militia{body} | f=1 w=2\n"


def death(ms, who=2, other=1, xy="x=20 y=4", action="fight"):
    return (f"EE-AI {ms} p{who} next next.death unit=citizen {xy} d=8 "
            f"killer={other}:spearman:s now={action} | f=0\n")


class Defense(unittest.TestCase):
    fight = " fight citizens=0 soldiers=22 raiders=4 odds=1.62 tower=1"
    hold = ".hold at=50,57 workers=6 soldiers=22 raiders=4 alarm=0"
    fields = " assessed=16 remote=1"

    def test_read_old_and_current_entries(self):
        lines = [record(1, self.fight), record(2, self.fight + " at=50,57" + self.fields),
                 record(3, self.hold + self.fields), record(4, self.hold, 3)]
        old, call, held = m.decisions(lines, 2)
        self.assertEqual((old["at"], old["assessed"], old["remote"]), ("", "", ""))
        self.assertEqual((call["visible"], call["assessed"], call["at"], call["remote"]), (4, 16, "50,57", "1"))
        self.assertEqual((call["soldiers_selected"], call["citizens_selected"]), (22, 0))
        self.assertEqual((held["workers_nearby"], held["soldiers_nearby"], held["soldiers_selected"]), (6, 22, ""))
        self.assertEqual(m.previous(lines[1], 2), record(2, self.fight))
        self.assertEqual(m.previous(lines[2], 2), record(3, self.hold))
        self.assertEqual(m.previous(lines[1], 3), lines[1])
        with self.assertRaisesRegex(ValueError, "site"):
            m.previous(record(2, self.fight + self.fields), 2)

    def test_worker_deaths_only_after_the_decision_and_through_the_last_available_tick(self):
        lines = [death(100), record(100, self.fight), "debugstring " + death(200), death(300, other=0),
                 death(400, other=2), death(500, xy="x=-10000 y=-10000"), record(600, self.hold),
                 death(700, who=3), death(60100, action="move"), record(60101, self.hold, 3), death(60102)]
        first, second, third = m.decisions(lines)
        self.assertEqual((first["worker_deaths"], first["died_fighting"], first["follow_ms"]), (2, 1, 60000))
        self.assertEqual((second["worker_deaths"], second["died_fighting"], second["follow_ms"]), (2, 1, 59502))
        self.assertEqual([r["overlaps_previous"] for r in (first, second, third)], [0, 1, 0])

    def test_log_only_change_cannot_mask_simulation_or_other_players(self):
        with tempfile.TemporaryDirectory() as root:
            before, after = [Path(root)/s for s in ("before", "after")]
            for d in (before, after):
                d.mkdir()
                (d/"ticks").write_bytes(b"abc")
            old = record(3, self.hold)
            new = record(3, self.hold + self.fields)
            (before/"game.log").write_text(old)
            (after/"game.log").write_text(new)
            self.assertEqual(m.verified(before, after, 2), [new])
            with self.assertRaisesRegex(ValueError, "events"):
                m.verified(before, after, 1)
            (after/"game.log").write_text(new.replace("alarm=0", "alarm=1"))
            with self.assertRaisesRegex(ValueError, "events"):
                m.verified(before, after, 2)
            (after/"ticks").write_bytes(b"def")
            with self.assertRaisesRegex(ValueError, "tick"):
                m.verified(before, after, 2)


if __name__ == "__main__":
    unittest.main()
