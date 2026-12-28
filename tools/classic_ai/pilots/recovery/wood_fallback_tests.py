from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wood_fallback as wood


class Fallback(unittest.TestCase):
    def test_one_offer_is_an_observation_not_a_purchase(self):
        rows = [(1, "next next.print classic_lua wood.holding worker=7"),
                (2, "next next.print classic_lua wood.hold worker=8 crew=16 want=15 stock=2000")]
        self.assertEqual(wood.decisions(rows), [(2, dict(worker="8", crew="16", want="15", stock="2000"))])

    def test_previous_delivery_survives_the_start_boundary(self):
        def sample(t, n):
            return dict(ms=str(t), workers=str(n), idle="1", gather_wood="4", gather_food="1",
                        gather_gold="1", gather_iron="2", gather_stone="0")

        def killed(t, uid, goal="wood", killer=2, x=4):
            return (t, f"next next.death unit=citizen x={x} y={x} killer={killer}:soldier:s doing={goal} id={uid}")

        events = [(1, "- deposit unit=90 amount=15"), (2, "- deposit unit=91 amount=0"),
                  killed(3, 80), killed(4, 90), killed(5, 91), killed(6, 92, "idle"),
                  killed(7, 93, killer=1), killed(8, 94, x=-10000), killed(9, 95)]
        data = wood.workers([sample(3, 10), sample(4, 10), sample(7, 11), sample(9, 11)], events, 1, 4, 9)
        self.assertEqual([data[k] for k in ("workers", "idle", "gather_wood", "observations")], [21, 2, 8, 2])
        self.assertEqual([data[k] for k in ("deaths", "dead_wood", "dead_idle", "no_delivery", "wood_no_delivery")],
                         [3, 2, 1, 2, 1])


if __name__ == "__main__":
    unittest.main()
