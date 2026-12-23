"""Cross-check the timing and scope of mine sightings against Classic launch records."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_sight
from raid_parties_tests import launch, note


class Survey(unittest.TestCase):
    site = "id=9 site=40 kind=gold crew=3 x=12 y=8 near=1 cover=0"
    look = "classic_lua ore.look id=9 seen=5 busy=3 single=2 pair=1 land=1 open=0 outside=1"

    def test_launch(self):
        seen = note(10, "classic_lua ore.seen " + self.site)
        row, = mine_sight.survey([seen, note(10, self.look), *launch()], 2, 100, False)
        self.assertEqual((row["visible"], row["busy"], row["reachable"], row["clear"]), ("5", "3", 1, 0))
        for events in ([seen], [seen, seen, note(10, self.look)], [seen, note(11, self.look)],
                       [seen, note(10, self.look.replace("land=1", "land=2"))]):
            with self.assertRaises(ValueError):
                list(mine_sight.survey([*events, *launch()], 2, 100, False))

    def test_recalled(self):
        marker = "classic_lua ore.memory " + self.site + " age=180000"
        row, = mine_sight.survey([note(10, marker), *launch()], 2, 100, True)
        self.assertEqual((row["outside"], row["sites"]), (1, "gold-40-3-180000-1-0"))
        for bad in (marker + "0", marker.replace("crew=3", "crew=1"), marker.replace("cover=0", "cover=2")):
            with self.assertRaises(ValueError):
                list(mine_sight.survey([note(10, bad), *launch()], 2, 100, True))

    def test_warning(self):
        begin, sent = launch()
        lines = [begin, note(10, "classic_lua army.raid response id=9 tower=3,3"), sent]
        self.assertEqual(list(mine_sight.survey(lines, 2, 100, True)), [])


if __name__ == "__main__":
    unittest.main()
