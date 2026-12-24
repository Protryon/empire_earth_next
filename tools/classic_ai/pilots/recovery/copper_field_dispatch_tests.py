"""A command, victim and field must agree before a casualty is linked to dispatch."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_field_dispatch as field


def receipt(ms=10):
    return (f"EE-AI {ms} p2 next next.print classic_lua field.dispatch via=food id=20 from=3,7 to=5 "
            "at=8,7 hp=1 enemy=0 recent=0 busy=2 | f=300 w=130 s=100 g=4 i=0")


def send(ms=10, status="ok"):
    return f"EE-AI {ms} p2 next next.cmd repair n=1 a=5 b=0 first=20 result={status} reason=none"


def loss(site=5):
    return dict(worker=20, ms=50, contact_ms=42, doing="move", now="move", killer="1:spear:s",
                before_contact=dict(action="move", withdrawal="militia", ms=30),
                before_recall=dict(action="repair", a=site, ms=10))


class Fields(unittest.TestCase):
    def test_match_order_at_same_time_in_correct_seat(self):
        data = next(field.dispatches([receipt(), send().replace("p2", "p1"), send()], 2, 10))
        self.assertEqual((data["distance2"], data["wood"], data["busy"]), (25, 130, 2))
        for order in (send(11), send().replace("a=5", "a=4"), send().replace("first=20", "first=3"), ""):
            with self.assertRaises(ValueError):
                list(field.dispatches([receipt(), order], 2, 12))

    def test_before_recall_is_not_a_new_assignment(self):
        items = [x for t in (10, 50, 60) for x in (receipt(t), send(t))]
        records = list(field.dispatches(items, 2, 100))
        rows = list(field.annotate(records, [loss()]))
        self.assertEqual([r["death_ms"] for r in rows], [50, None, None])
        self.assertEqual([r["prior_deaths"] for r in rows], [0, 0, 1])
        self.assertEqual([r["prior_contacts"] for r in rows], [0, 1, 1])
        self.assertEqual([r["prior"] for r in rows], [0, 1, 2])
        self.assertIsNone(next(field.annotate(records, [loss(site=9)]))["death_ms"])

    def test_refused_order_never_counts_as_a_job(self):
        records = field.dispatches([receipt(), send(status="refused"), receipt(), send()], 2, 100)
        first, second = field.annotate(records, [loss()])
        self.assertIsNone(first["death_ms"])
        self.assertEqual((second["prior"], second["death_ms"]), (0, 50))


if __name__ == "__main__":
    unittest.main()
