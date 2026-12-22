from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import metal_shortages as gaps


def sample(ms, gold=0, iron=0):
    return (f"EE-GAME {ms} p2 sample epoch=2 citizens=96 boats=2 army=3 gather=6/77/0/{gold}/{iron} "
            "stock=8/2384/84/199/200 got=35/139/0/3/0")


def inspection(ms, sites):
    return (f"EE-AI {ms} p2 next next.print classic_lua supply.mines kind=gold want=6 assigned=3 "
            f"limit=6 from=20,20 omitted=2 sites={sites} | f=8 w=2384")


def read(*lines):
    return list(gaps.missing(list(gaps.supply.records(lines, 2))))


class Shortages(unittest.TestCase):
    def test_match_only_the_same_half_minute(self):
        a, b = read(sample(30000), inspection(30200, "9:20,44:2:open/8:45,20:1:open/7:21,20:0:recent"),
                    sample(60000), inspection(60200, "9:20,44:2:open").replace("p2", "p1"))
        self.assertEqual((a["kind"], a["land"], a["stock"]), ("gold", 94, 199))
        self.assertEqual((a["open"], a["home_open"], a["recent"], a["omitted"]), (2, 1, 1, 2))
        self.assertNotIn("inspect_ms", b)

    def test_keep_an_explicit_empty_list(self):
        a, = read(sample(1), inspection(20, "8:20,21:1:enemy"), inspection(50, ""))
        self.assertEqual((a["inspect_ms"], a["shown"], a["assigned"], a["enemy"]), (50, 0, 3, 0))

    def test_early_game_staffed_and_fishing_only(self):
        self.assertEqual(read(sample(1).replace("epoch=2", "epoch=1"), sample(30000, 1),
                              sample(60000).replace("boats=2", "boats=96")), [])


if __name__ == "__main__":
    unittest.main()
