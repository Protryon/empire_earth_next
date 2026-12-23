"""The guard test selects existing pressure before any new behavior gets scored."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_exposure as exposure


def scenarios():
    return [dict(seed=n, offset=i, exposed=count) for n, counts in
            [(3, [0, 2, 1, 0]), (2, [1, 0, 1, 1]), (1, [0]*4), (4, [0, 5, 0, 0])]
            for i, count in zip((0, 1, 5, 10), counts, strict=True)]


class TestExposure(unittest.TestCase):
    def test_select_maps_with_preexisting_exposure(self):
        self.assertEqual(exposure.selected(scenarios()), [4, 2, 3])
        self.assertEqual(exposure.selected(scenarios(), length=2), [4, 2])
        self.assertEqual(exposure.selected([dict(r, exposed=0) for r in scenarios()]), [])

    def test_reject_partial_or_duplicate_rolls(self):
        for group in ([], scenarios()[1:], scenarios()*2, [*scenarios()[:-1], dict(scenarios()[-1], offset=9)]):
            with self.assertRaises(ValueError):
                exposure.selected(group)

    def test_from_request_until_payment(self):
        view = "next.view epoch=2 army=0/0 threat=100 sites=3"
        request = "next.print classic_lua epoch.advance from=2 to=3 t=1"
        payment = "next.cmd research n=1 a=3 b=1 first=2 result=ok x"
        lines = [f"EE-AI {t} p{seat} next {msg}" for t, seat, msg in
                 [(1, 2, request), (4, 2, view), (7, 2, request), (8, 2, view),
                  (9, 1, payment), (10, 2, view), (13, 2, payment), (13, 2, view), (20, 2, view)]]
        data = exposure.saving(lines, 2, 2, 20)
        self.assertEqual((data["request_ms"], data["bronze_paid_ms"], data["exposed"]), (7, 13, 2))
        self.assertEqual(exposure.saving(lines, 2, 2, 9)["exposed"], 1)
        self.assertEqual(exposure.saving(lines, 2, None, 20)["exposed"], 0)
        self.assertEqual(exposure.saving(lines, 1, 2, 20)["exposed"], 0)


if __name__ == "__main__":
    unittest.main()
