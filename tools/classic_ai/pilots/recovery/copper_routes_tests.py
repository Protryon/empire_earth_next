"""Follow upgraded explorers by the command's resolved ID and attribute group moves explicitly."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_routes as route


GO = "EE-AI 60 p1 next next.cmd move n=1 a=74 b=60 ids=aa first=94 result=ok reason=none"
NOTE = "EE-AI 60 p1 next next.print classic_lua scout.survey id=87 class=inf03_maceman from=50,43 to=74,60 |"
BACK = "EE-AI 97 p1 next next.cmd move n=1 a=50 b=43 ids=aa first=94 result=ok reason=none"
BEGIN = "EE-AI 97 p1 next next.print classic_lua scout.army begin=87 |"
END = BEGIN.replace("begin=", "end=")


class Routes(unittest.TestCase):
    def test_resolved_id_is_authoritative_for_commands(self):
        steps = [GO, NOTE, BACK.replace("first=94", "first=87"), BEGIN, BACK, END]
        item, = route.trips(steps, 1, 100, observed=True)
        self.assertEqual((item["scout"], item["active_id"]), (87, 94))
        self.assertEqual((item["to_start"], item["army_order"]), (1, 1))
        unseen, = route.trips([GO, NOTE, BACK], 1, 100, observed=False)
        self.assertIsNone(unseen["army_order"])
        quiet, = route.trips([GO, NOTE, BACK], 1, 100, observed=True)
        self.assertEqual(quiet["army_order"], 0)

    def test_check_destination_and_brackets(self):
        for lines in [[NOTE], [GO.replace("n=1", "n=2"), NOTE], [GO.replace("a=74", "a=99"), NOTE],
                      [BEGIN], [BEGIN, BEGIN, END], [END], [BEGIN, END.replace("87", "1")]]:
            with self.assertRaises(ValueError):
                list(route.trips(lines, 1, 100, observed=True))

    def test_first_report_and_full_crew_must_be_the_same_patch(self):
        note = ("EE-AI {} p1 next next.print classic_lua supply.mines kind=iron want=12 assigned=8 limit=6 "
                "from=50,43 omitted=0 sites={} |")
        mines = [note.format(42, "3:72,60:1:open"), note.format(80, "4:75,62:0:enemy/5:41,30:0:open"),
                 note.format(90, "4:75,62:6:full/3:72,60:6:full")]
        data = list(route.trips([GO, NOTE], 1, 200, observed=False))
        item, = route.new_mines(mines, 1, data, 200)
        self.assertEqual((item["patch"], item["first_ms"], item["full_ms"]), (4, 80, 90))
        self.assertEqual(item["range2"], 5)


if __name__ == "__main__":
    unittest.main()
