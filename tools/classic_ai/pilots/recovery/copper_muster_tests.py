"""The roster comparison must account for every removed unit and every other event."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_muster import changes


def line(s):
    return f"EE-AI 100 p1 next next.print classic_lua {s} | f=100 w=200"


def roster(ids, lost):
    return line(f"army.roster id=9 lost={lost} at=7,9 units=" + ",".join(map(str, ids)))


class Check(unittest.TestCase):
    death = "EE-AI 100 p1 cp unit.death unit=pike id=2 last=3 | f=100 w=200"
    task = line("army.task id=9 mission=2 territory at=7,9 units=2")
    new = task.replace("units=2", "units=1")
    report = line("army groups=1 units=2 slots=4 packages=0 allowance=7 room=12")

    def test_same_tick_death_and_separate_minute_summary(self):
        corrected = self.report.replace("units=2", "units=1").replace("allowance=7", "allowance=8")
        a = [self.death, self.task, roster([2,1],4), self.report]
        b = [self.death, self.new, roster([1],5), corrected]
        r = changes(a, b, 1)
        self.assertEqual((r["departures"],r["listed"],r["live"],r["reports"],r["removed"],r["allowance"]),
                         (1,2,1,1,1,1))
        self.assertEqual(r["group_unit_death_departure"], "9/2/100/100")
        self.assertEqual(changes(a,a,1)["departures"], 0)
        with self.assertRaises(ValueError):
            changes(a,b,2)

    def test_boundary_between_roster_chunks_moves_with_casualty(self):
        big = list(range(1,26))
        a = [self.death, self.task.replace("units=2", "units=25"), roster(big[:24],1), roster(big[24:],1)]
        b = [self.death, self.task.replace("units=2", "units=24"), roster([i for i in big if i != 2],2)]
        self.assertEqual(changes(a,b,1)["live"], 24)
        with self.assertRaisesRegex(ValueError, "chunks"):
            changes(a[:-1]+[roster(big[24:],3)], b, 1)

    def test_reject_unexplained_differences(self):
        for death in (self.death.replace("p1", "p2"), self.death.replace("100 p1","101 p1"), ""):
            with self.assertRaises(ValueError):
                changes([death,self.task,roster([1,2],0)], [death,self.new,roster([1],1)], 1)
        a = [self.death,self.task,roster([1,2],0)]
        for edit in (roster([1],0), roster([2],1), roster([1],1).replace("7,9","8,9"),
                     roster([1],1).replace("f=100","f=101")):
            with self.assertRaises(ValueError):
                changes(a, [self.death,self.new,edit], 1)
        for edit in (self.report.replace("room=12","room=3"), self.report.replace("units=2","units=3")):
            with self.assertRaises(ValueError):
                changes([self.report],[edit],1)
        with self.assertRaises(ValueError):
            changes([self.task],[self.new],1)


if __name__ == "__main__":
    unittest.main()
