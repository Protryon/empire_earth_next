"""The retreat and the counterfactual must follow the same workers."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import herd_returns as report


def line(ms, body, seat=1):
    return f"EE-AI {ms} p{seat} {body} | f=2 w=0 s=1 g=5 i=1"


def death(ms, unit, job="hunt"):
    return line(ms, f"next next.death unit=citizen killer=2:pike:s id={unit} doing={job}")


class Returns(unittest.TestCase):
    def setUp(self):
        digest = report.retreat_audit.fingerprint([3, 1])
        self.loss = line(70, "- next.print classic_lua herd.loss worker=2 at=15,10")
        self.move = line(75, f"next next.cmd move n=2 a=5 b=4 ids={digest} first=3 result=ok")
        self.marker = line(75, "next next.print classic_lua herd.return at=5,4 result=ok crew=3,1")
        self.prefix = [death(60, 2), self.loss]

    def test_order_and_class(self):
        events = self.prefix + [self.move, self.marker]
        self.assertEqual(report.intervention(events, 1, 75), (70, (2, 60, "2:pike:s"), (3, 1)))
        self.assertEqual(report.intervention(events, 1, 74)[2], ())
        self.assertIsNone(report.intervention(events, 2, 75)[0])

    def test_reject_wrong_move(self):
        for move in ("", self.move.replace("ok", "failed"), self.move.replace("n=2", "n=3"),
                     self.move.replace("a=5", "a=4"), self.move.replace("75", "76")):
            with self.assertRaises(ValueError):
                report.intervention(self.prefix + [move, self.marker], 1, 100)
        for crew in ("3,3", "1,3", "3,2", "3,5"):
            with self.assertRaises(ValueError):
                report.intervention(self.prefix + [self.move, self.marker.replace("3,1", crew)], 1, 100)

    def test_exclude_false_alarm(self):
        for first in (death(60, 1), death(60, 2).replace("2:pike", "1:pike")):
            with self.assertRaises(ValueError):
                report.intervention([first, self.loss], 1, 100)
        self.assertIsNone(report.intervention([self.marker], 1, 80)[0])

    def test_reference(self):
        row = dict(at_ms="70", worker="2", crew="3 1")
        self.assertEqual(report.match_crew(row, 70, (2,), ()), (3, 1))
        for case in ((71, (2,), ()), (70, (1,), ()), (70, (2,), (1,))):
            with self.assertRaises(ValueError):
                report.match_crew(row, *case)

    def test_follow_delivery_and_death_after_job_change(self):
        def deposit(t, unit, kind):
            return line(t, f"- deposit unit={unit} cls=32 res={kind} carried=15 amount=15 bonus=0.000 store=100 t={t}")
        lines = [death(69, 1), deposit(70, 3, 2), deposit(71, 3, 6), deposit(72, 8, 2),
                 death(74, 3, "wood"), death(75, 1)]
        result = report.outcome(lines, 1, 70, 75, (3, 1), report.exchange.prices())
        self.assertEqual([result[k] for k in ("dead", "returned", "delivered", "hunters", "food", "civilians")],
                         [1, 1, 30, 0, 30, 1])


if __name__ == "__main__":
    unittest.main()
