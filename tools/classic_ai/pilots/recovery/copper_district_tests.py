from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_district as district


def event(t, body, seat=1):
    return f"EE-AI {t} p{seat} {body} | f=0"


def group(t, text):
    return event(t, "next next.print group "+text)


class District(unittest.TestCase):
    aid = event(100, "next next.print classic_lua aid.farms id=18 units=7 x=70 y=72 enemies=9")

    def test_reports_are_observations_not_individual_losses(self):
        call = district.first_call([self.aid], 1)
        lines = [group(90, "id=18 x=50 y=70 units=7 lost=5"),
                 group(100, "id=18 x=58 y=72 units=7 lost=5"),
                 group(117, "id=18 x=57 y=72 units=5 lost=7"),
                 group(121, "gone id=18 task=defend lost=7")]
        r = district.track(lines, 1, call, 130)
        self.assertEqual((r["seen_near_ms"], r["left_ms"], r["group_losses"], r["gone_ms"]),
                         (100, 117, 2, 121))
        self.assertIsNone(district.track(lines[1:], 1, call, 120)["group_losses"])
        self.assertIsNone(district.first_call([self.aid], 2))

    def test_nearby_sites_are_completed_and_distinct_from_enemy_loss(self):
        farm = "cp building.lost unit=b_farm id=100 x=82 y=72 built=1"
        citizen = "next next.death unit=citizen id=128 x=70 y=74 killer=2:inf:s"
        lines = [event(99, farm), event(102, farm), event(103, farm.replace("built=1", "built=0")),
                 event(104, farm.replace("82", "83")), event(105, farm, 2),
                 event(106, citizen), event(107, citizen.replace("2:inf", "1:inf")), event(110, farm)]
        counts, lost = district.around(lines, 1, district.first_call([self.aid], 1), 110)
        self.assertEqual((counts["buildings"], counts["food"], counts["enemy_food"], counts["citizens"]),
                         (1, 1, 1, 1))
        self.assertEqual([r["ms"] for r in lost], [102, 105])


if __name__ == "__main__":
    unittest.main()
