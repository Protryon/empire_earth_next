"""An extra training receipt must match an actual purchase and protect the slowest resource."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_recruits as study


COMMAND = "next next.cmd train n=1 a=3020 b=1 first=15 result=ok reason=none"
MESSAGE = (study.PREFIX + "class=rider army=11 age=3 stock=800/120/0/400/250 cost=60/0/0/50/0 "
           "rate=200/20/0/110/100 goal=1200/0/0/1200/1350")
POST = " | f=740 w=120 s=0 g=350 i=250"
CLASSES = {3020: "rider"}


def lines(order=COMMAND, note=MESSAGE, actual=POST):
    return ["EE-AI 210 p1 " + order + actual, "EE-AI 210 p1 " + note + actual]


def read(source, measured=True, end=210):
    return list(study.payments(source, 1, end, CLASSES, measured))


class RecruitTests(unittest.TestCase):
    def test_read(self):
        row, = read(lines())
        self.assertEqual((row["ms"], row["wait"], row["tech"]), (210, "11", 3020))
        self.assertEqual((row["changed_stock"], row["permitted_at_purchase"]), (0, 1))
        self.assertEqual(read(lines(), end=209), [])
        self.assertEqual(read([s.replace("p1", "p2") for s in lines()]), [])

    def test_stock_change(self):
        row, = read(lines(actual=POST.replace("740", "690")))
        self.assertEqual((row["changed_stock"], row["permitted_at_purchase"]), (1, 1))
        row, = read(lines(actual=POST.replace("740", "90")))
        self.assertEqual((row["changed_stock"], row["permitted_at_purchase"]), (1, 0))

    def test_limits(self):
        with self.assertRaises(ValueError):
            read(lines(note=MESSAGE.replace("1200/1350", "1561/1350")))
        self.assertEqual(len(read(lines(note=MESSAGE.replace("1200/1350", "1560/1350")))), 1)
        spend = lines(note=MESSAGE.replace("/50/0 ", "/56/0 "), actual=POST.replace("350", "344"))
        self.assertEqual(len(read(spend, False)), 1)
        with self.assertRaises(ValueError):
            read(spend)

    def test_bad_payments(self):
        order, note = lines()
        for source in (lines(order=COMMAND.replace("ok", "failed")), lines(order=COMMAND.replace("3020", "1074")),
                       lines(order=COMMAND.replace("n=1", "n=2")), lines(note=MESSAGE.replace("age=3", "age=2")),
                       [order.replace("210", "209"), note], [order, note.replace("740", "690")],
                       lines()*2, [note], [note, order]):
            with self.subTest(source=source), self.assertRaises(ValueError):
                read(source)


if __name__ == "__main__":
    unittest.main()
