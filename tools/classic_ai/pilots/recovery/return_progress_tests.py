"""Check return measurements even when the attack started before the save."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import return_progress as rp


class Progress(unittest.TestCase):
    def line(self, when, message, seat=1):
        return f"EE-AI {when} p{seat} next next.print classic_lua {message} | f=90"

    def setUp(self):
        self.order = self.line(50, "army.push back why=bled sent=48 alive=41")
        self.close = self.line(90, "army.push done sent=48 back=39 why=home")
        self.near = "return.mean id=8 n=41 sum=1911,3036 home=47,82 r=8 way=47,82"

    def test_first_completed(self):
        lines = [self.line(10, self.near), self.order, self.line(55, self.near, 2),
                 self.line(60, self.near), self.line(65, self.near.replace("3036", "3032")),
                 self.line(70, self.near.replace("3036", "3080")), self.close, self.order]
        row = rp.first_return(lines, 1, 40, 100)
        self.assertEqual((row["alive"], row["back"], row["travel_ms"]), (41, 39, 40))
        self.assertEqual((row["samples"], row["direct_samples"], row["way_changes"]), (3, 3, 0))
        self.assertEqual((row["missed"], row["first_miss_ms"]), (1, 60))
        self.assertEqual((row["rounded"], row["precise"]), (8.0623, 7.9608))

    def test_unfinished(self):
        entry = "return.track id=8 n=2 home=4,2 way=8,3 units=8,1,m/8,4,i"
        lines = [self.order, self.line(55, entry), self.line(60, entry.replace("8,3", "4,2")), self.close]
        row = rp.first_return(lines, 1, 40, 70)
        self.assertEqual((row["stop"], row["back"], row["travel_ms"]), ("cutoff", "", ""))
        self.assertEqual((row["way_changes"], row["first_direct_ms"]), (1, 60))

    def test_exact_boundary(self):
        row = rp.first_return([self.order, self.line(60, self.near.replace("1911,3036", "1927,3034"))],
                              1, 40, 70)
        self.assertEqual(row["missed"], 0)

    def test_bad_input(self):
        track = "return.track id=8 n=2 home=4,2 way=8,3 units=8,1,m"
        for lines in ([self.close], [self.order, self.order], [self.order, self.line(55, track)],
                      [self.order, self.line(60, self.near), self.line(62, self.near.replace("id=8", "id=2"))],
                      [self.order, self.close.replace("back=39", "back=43")]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                rp.first_return(lines, 1, 40, 100)


if __name__ == "__main__":
    unittest.main()
