from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_arrivals as observer


def report(time, u, result, seat=1):
    return (f"EE-AI {time} p{seat} next next.print classic_lua retreat.observe group=6 sent=10 "
            f"start=20 home=30,42 radius=25 unit={u} result={result} | f=0 w=100 s=0 g=2 i=17")


class ObserverTests(unittest.TestCase):
    def test_later_move_requires_one_active_party_and_a_known_soldier(self):
        key = (20, 6, 10)
        flights = observer.observations([report(20, 5, "start")], 1, 100)
        parties = {key: {"duration_ms": 50}}
        order = dict(order_ms="50", original="move n=2 first=5 result=ok", changed="attack first=7 result=ok")
        self.assertEqual(observer.first_party(order, flights, parties), key)
        self.assertEqual(observer.first_party(order | dict(order_ms="20"), flights, {}), key)
        for bad in (dict(order_ms=60), dict(order_ms=19), dict(original="move first=9 result=ok"),
                    dict(original="move first=5 result=failed")):
            with self.assertRaisesRegex(ValueError, "one withdrawing"):
                observer.first_party(order | bad, flights, parties)
        with self.assertRaises(ValueError):
            observer.first_party(order, flights, {})
        gone = observer.observations([report(20, 5, "start"), report(40, 5, "missing")], 1, 100)
        with self.assertRaises(ValueError):
            observer.first_party(order, gone, parties)
        other = (22, 7, 15)
        with self.assertRaises(ValueError):
            observer.first_party(order, flights | {other: flights[key]}, parties | {other: parties[key]})

    def test_distinguish_deployed_missing_and_entered(self):
        events = [report(20, 1, "already"), report(20, 2, "start"),
                  report(20, 3, "start"), report(20, 4, "start"),
                  report(20, 5, "start"), report(20, 6, "missing"),
                  report(20, 7, "start", seat=2), report(60020, 2, "entered"),
                  report(70020, 3, "missing"), report(300020, 4, "entered"),
                  report(300021, 5, "outside")]
        _, units = observer.observations(events, 1, 355000)[20, 6, 10]
        r = observer.describe(20, 355000, units)
        self.assertEqual((r["started"], r["entered"], r["by_minute"], r["median_ms"]), (4, 2, 1, 180000))
        self.assertEqual((r["missing"], r["outside"], r["already"], r["absent"]), (1, 1, 1, 1))
        _, short = observer.observations(events, 1, 60020)[20, 6, 10]
        self.assertEqual(observer.describe(20, 60020, short)["unfinished"], 3)
        with self.assertRaisesRegex(ValueError, "incomplete follow-up"):
            observer.describe(20, 355000, short)

    def test_rejects_mixed_or_missing_departures_and_invalid_terminals(self):
        first = report(20, 1, "start")
        for rows in ([first, first], [report(30, 1, "entered")],
                     [first, report(50, 1, "outside")], [first, report(300021, 1, "entered")],
                     [first, report(30, 1, "missing"), report(40, 1, "entered")],
                     [first, report(30, 1, "entered").replace("30,42", "30,45")]):
            with self.assertRaises(ValueError):
                observer.observations(rows, 1, 400000)


if __name__ == "__main__":
    unittest.main()
