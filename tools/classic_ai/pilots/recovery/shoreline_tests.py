from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shoreline as coast


def gather(worker=4, dest=2, result="ok"):
    return (10, "next.cmd", f"gather n=1 a={dest} b=0 first={worker} result={result}")


def lost(unit, killer="2:frigate:n", x=2, y=3):
    return (20, "next.death", f"unit=citizen x={x} y={y} killer={killer} id={unit} doing=wood now=move")


class ShorelineTests(unittest.TestCase):
    old = (10, "next.print", "classic_lua cutters.offer worker=4 tree=2 dest=0 start=1,4 site=5,8")
    new = (10, "next.print", "classic_lua cutters.coast worker=4 tree=2 dest=7 until_ms=40 ship=6")

    def test_changed_gather(self):
        case = coast.first([self.new])
        self.assertEqual(case, dict(start_ms=10, worker=4, tree=2, dest=7, ship=6))
        coast.check_orders([gather(3), self.old, gather()], [gather(3), self.new, gather(4, 7)], case)
        for cmds in ([], [gather()], [gather(5, 7)], [gather(4, 7, "failed")], [gather(3), gather(4, 7)]):
            with self.assertRaises(ValueError):
                coast.check_orders([self.old, gather()], [self.new, *cmds], case)
        with self.assertRaises(ValueError):
            coast.check_orders([gather()], [self.new, gather(4, 7)], case)

    def test_expires(self):
        for change in ("until_ms=9", "until_ms=10", "until_ms=20 ship=0"):
            fields = self.new[2].replace("until_ms=40 ship=6", change + (" ship=6" if "ship" not in change else ""))
            with self.assertRaises(ValueError):
                coast.first([(10, "next.print", fields)])

    def test_paused(self):
        case = coast.first([self.new]) | dict(dest=0)
        coast.check_orders([self.old, gather()], [], case)
        coast.check_orders([self.old, gather()], [gather(4, 3)], case)
        with self.assertRaises(ValueError):
            coast.check_orders([self.old, gather()], [gather(5, 8), gather()], case)

    def test_orders_deliveries_and_losses(self):
        events = [gather(), gather(), gather(6), gather(7, 2, "busy"), gather(8, 7),
                  (10, "deposit", "unit=4 res=3 amount=15"), (15, "deposit", "unit=5 res=6 amount=19"),
                  lost(4), lost(6, "2:spear:s"), lost(8, x=-10000, y=-10000), lost(9, "-1:-:-")]
        case = coast.first([self.new])
        row = coast.costs(events, 1, case, 20)
        self.assertEqual((row["orders_to_tree"], row["distinct_workers"]), (3, 2))
        self.assertEqual((row["worker_died"], row["worker_delivered"]), (1, 15))
        self.assertEqual((row["deaths"], row["naval"], row["cutting_at_hit"], row["off_map"]), (2, 1, 2, 1))
        self.assertEqual((row["wood"], row["iron"], row["delivered"]), (15, 19, 34))
        self.assertEqual(coast.costs(events, 1, case, 19)["deaths"], 0)
        with self.assertRaises(ValueError):
            coast.costs([*events, lost(4)], 1, case, 20)


if __name__ == "__main__":
    unittest.main()
