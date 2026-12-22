import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import site_obstructions


def lost(ms, site):
    return (f"EE-AI {ms} p2 cp building.lost unit=b_settlement id={site} cls=43 "
            "x=53 y=62 d=26 built=0 hp=1 amount=0 last=0 last_owner=-1")


class SiteObstructionTests(unittest.TestCase):
    def test_same_instant_site_and_player(self):
        orders = site_obstructions.canceled([
            lost(92, 30), lost(93, 31), lost(93, 32).replace("p2", "p1"), lost(93, 33).replace("y=62", "y=61"),
            "EE-AI 93 p2 next next.print classic_lua build.stalled b_settlement at=53,62 | f=1",
        ])
        pos = "target=31 tile=53,63 other=633 class=341 at=(53, 63) size=1 category=1"
        rows = list(site_obstructions.causes(orders, [pos, pos], {"341": "tree_10_spruce"}))
        self.assertEqual([x["target"] for x in rows], ["31"])
        self.assertEqual((rows[0]["anchor"], rows[0]["tile"]), ("53,62", "53,63"))

    def test_missing_or_damaged_probe(self):
        for data in ([], ["target=12"]):
            with self.subTest(data=data), self.assertRaises(ValueError):
                list(site_obstructions.causes({"12": None}, data, {}))


if __name__ == "__main__":
    unittest.main()
