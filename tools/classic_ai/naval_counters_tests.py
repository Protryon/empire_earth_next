"""Load the same family-by-ammunition rows as the simulation."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import naval_counters


class NavalCounters(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rows = {q["unit"]: q for q in naval_counters.matchups()}

    def test_bronze(self):
        heavy = self.rows["s04_bronze_battleship_pentakonter"]
        self.assertEqual((heavy["ship_galley_pct"], heavy["towers_pct"], heavy["walls_pct"]), (25, 40, 100))
        self.assertEqual((heavy["ship_dps"], heavy["towers_dps"]), (18, 7.2))
        galley = self.rows["s04_bronze_galley"]
        self.assertEqual((galley["battleship_pct"], galley["building_pct"], galley["towers_pct"]), (380, 395, 200))
        self.assertEqual((galley["building_dps"], galley["towers_dps"]), (15.8, 8))
        self.assertEqual(self.rows["s04_bronze_catapult_ship"]["obsolete_default"], "1")

    def test_separate_weapon_roles(self):
        self.assertEqual(self.rows["s10_cruiser"]["towers_dps"], 0)
        self.assertGreater(self.rows["s10_cruiser"]["aircraft_dps"], 0)
        self.assertEqual(self.rows["s10_u_boat"]["battleship_pct"], 350)
        self.assertEqual(self.rows["s10_u_boat"]["towers_pct"], 0)
        self.assertEqual(self.rows["s12_trident_submarine"]["towers_pct"], 100)
        self.assertEqual(self.rows["s12_trident_submarine"]["battleship_dps"], 0)
        self.assertEqual(self.rows["s02_stone_transport"]["submarine_dps"], 0)


if __name__ == "__main__":
    unittest.main()
