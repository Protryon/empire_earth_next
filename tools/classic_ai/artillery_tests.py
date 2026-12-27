"""Check the gun list against trainable artillery, its actual ammunition and Classic's script."""
import csv
from pathlib import Path
import re
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import artillery

DATA = Path(__file__).resolve().parents[2] / "data"


def rows(table):
    with (DATA / "db" / f"{table}.csv").open(encoding="utf-8-sig") as stream:
        return list(csv.DictReader(line for line in stream if not line.startswith("#")))


class Artillery(unittest.TestCase):
    def test_all_trainable_ranged_breach_weapons(self):
        trainable = {r["mUnitClass"] for r in rows("dbtechtree") if r["mMakesUnit"] == "1"}
        objects = {r["id"]: r for r in rows("dbobjects")}
        guns = {n for n in trainable if n in objects and objects[n]["mFamily"] in {"artillery", "siege"}
                and float(objects[n]["mRange"]) >= 6}
        self.assertEqual(guns, artillery.GUNS)
        families = {r["id"]: r for r in rows("dbfamily")}
        for gun in guns:
            ammo = "mDamage[" + objects[gun]["mAmmoType"] + "]"
            with self.subTest(gun=gun):
                self.assertEqual(int(families["towers"][ammo]), 300)
                self.assertGreaterEqual(int(families["walls"][ammo]), 350)

    def test_script_and_scores_agree(self):
        code = (DATA / "ai/lib/tactics.lua").read_text(encoding="latin1")
        section = code.split("local SIEGE = {", 1)[1].split("}", 1)[0]
        names = re.findall(r"\b(\w+)\s*=\s*true", section)
        self.assertCountEqual(names, artillery.GUNS)
        self.assertTrue(set(artillery.TO_INDUSTRIAL) < artillery.GUNS)
        self.assertIn("gun_artillery08_bombard", artillery.TO_INDUSTRIAL)
        self.assertNotIn("siege04_ram", artillery.GUNS)
        self.assertNotIn("gun_cannon07_culverin_cannon", artillery.GUNS)


if __name__ == "__main__":
    unittest.main()
