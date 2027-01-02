"""Keep the ship manifest, battle clock and casualty ledger separate."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import beachhead as b


def note(msg):
    return f"debugstring EE-AI 10 p1 next next.print beach.{msg} | f=50\n"


def death(ms, player, unit, killer):
    return f"debugstring EE-AI {ms} p{player} cp unit.death unit={unit} killer={3-player}:{killer}:s\n"


class BeachTests(unittest.TestCase):
    trial = b.Assault(3501, "small", "frigate", 1, 6, 1)
    prices = {b.LINE: 60, b.GUN: 300, b.SHIP: 250, b.TOWER: 175, b.HORSE: 120,
              b.BOW: 70, "s04_bronze_frigate": 250}

    def run_case(self, trace):
        return b.score(self.trial, trace, self.prices)

    intro = note("guard tower=3 hp=1750 range=500") + note("defense ms=568 hp=1750 guards=2")
    release = (note("off ms=2000 unit=20 gun=0") + note("off ms=2600 unit=21 gun=1")
               + note("off ms=2700 unit=22 gun=1") + note("land ms=4000 line=1 guns=1"))
    later = (note("follow ms=34000 at=30 line=1 guns=1 ships=2")
             + note("follow ms=94000 at=90 line=1 guns=0 ships=2")
             + note("follow ms=304000 at=300 line=1 guns=0 ships=2"))

    def test_compare_manifest_space(self):
        for army in ("line", "pair", "battery"):
            m = b.Assault(31, army, "none", 4, 6).settings()
            self.assertEqual(m["hulls"], 2)
            self.assertEqual(m["line"] + 2*m["guns"], 24)

    def test_fight_during_unloading(self):
        trace = (self.intro + self.release + self.later
                 + note("defense ms=3200 hp=1670 guards=1")
                 + note("defense ms=45000 hp=0 guards=0")
                 + death(3100, 1, b.GUN, b.HORSE)
                 + death(3200, 2, b.HORSE, "s04_bronze_frigate")
                 + death(41000, 2, b.BOW, b.LINE)
                 + death(42000, 1, b.GUN, b.TOWER)
                 + death(305000, 1, b.LINE, b.TOWER))
        row = self.run_case(trace)
        self.assertEqual((row["hp_0"], row["hp_30"], row["hp_90"]), (1670, 1670, 0))
        self.assertEqual((row["span_ms"], row["exits"], row["guns_off"]), (2000, 3, 2))
        self.assertEqual((row["early_losses"], row["guns_lost"]), (1, 2))
        self.assertEqual((row["soldiers_lost"], row["outside_group"]), (2, 6))
        self.assertEqual((row["escort_kills"], row["field_exchange"]), (1, -410))
        self.assertEqual(row["cleared"], 1)
        self.assertEqual(row["guard_lost"], 190)  # Tower recorded separately.

    def test_mutual_destruction(self):
        trace = self.intro + self.release + self.later.replace("at=300 line=1", "at=300 line=0")
        row = self.run_case(trace + note("defense ms=78000 hp=0 guards=0"))
        self.assertEqual((row["tower_destroyed"], row["cleared"]), (1, 0))

    def test_excess_deaths(self):
        trace = self.intro + self.release + self.later + 3 * death(70000, 1, b.GUN, b.TOWER)
        with self.assertRaisesRegex(ValueError, "inconsistent death count"):
            self.run_case(trace)

    def test_stopped_or_unavailable(self):
        self.assertEqual(self.run_case(note("skip no_pair"))["result"], "no_pair")
        result = self.run_case(self.intro + note("stop reason=no_ships ms=7000"))
        self.assertEqual(result["result"], "no_ships")
        self.assertNotIn("field_exchange", result)

    def test_invalid_recording(self):
        trace = self.intro + self.release + self.later
        for data in (self.intro, self.intro + self.release, "next.error", trace + self.later,
                     trace + note("off ms=4100 unit=22 gun=1"),
                     trace.replace("line=1 guns=1", "line=2 guns=1"),
                     trace.replace("ms=34000", "ms=40000"),
                     trace.replace("at=300 line=1 guns=0", "at=300 line=1 guns=1")):
            with self.assertRaises(ValueError):
                self.run_case(data)

    def test_deployment_limits(self):
        with self.assertRaises(ValueError):
            b.Assault(13, "pair", "heavy", 50, 4)


if __name__ == "__main__":
    unittest.main()
