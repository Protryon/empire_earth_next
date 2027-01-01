"""Check experimental lobbies, matched passenger counts and independent scoring."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import waves


def message(msg):
    return f"debugstring EE-AI 50000 p1 next next.print wave.{msg} | f=15000\n"


class WaveTests(unittest.TestCase):
    case = waves.Wave(3501, 50, "mixed", "fighters", "carrier")
    finish = message("finish result=partial ms=100000 sea=landed air=landed first=67000 last=98500 "
                     "peak=48 halfway=92000 landed=44 assembled=40 lost=3 home=2 other=1 aboard=0 "
                     "ships_lost=1 aircraft_lost=2 deployed=4 escorts_lost=3 carrier_lost=1")
    ready = message("defense ready") + message("patrol ready")

    def test_same_force(self):
        for n in (14, 50):
            for mode in waves.ROUTES:
                case = waves.Wave(3501, n, mode, "none", "none")
                s = case.settings()
                self.assertEqual(s["n"], n)
                a, b = s["by_sea"], n-s["by_sea"]
                self.assertTrue((s["vessels"]-1)*7 < a <= s["vessels"]*7)
                self.assertTrue((s["hulls"]-1)*5 < b <= s["hulls"]*5)
                self.assertEqual(s["vessels"] > 0, mode != "air")
                self.assertEqual(s["hulls"] > 0, mode != "sea")
                self.assertLess(s["wait"] + 503000, case.seconds*1000)

    def test_defenders_must_show_up(self):
        for ready in ("", message("defense ready"), message("patrol ready")):
            with self.assertRaises(ValueError):
                waves.score(self.case, ready + self.finish)
        self.assertEqual(waves.score(self.case, message("skip no_pair"))["result"], "no_pair")

    def test_interception_before_scheduled_patrol(self):
        ready = message("defense ready") + message("scramble ready")
        self.assertEqual(waves.score(self.case, ready + self.finish)["landed"], 44)
        with self.assertRaises(ValueError):
            waves.score(waves.Wave(3501, 50, "mixed", "strike", "carrier"), ready + self.finish)

    def test_choice_and_limited_capacity(self):
        for route, n, ships, aircraft in (("choice", 50, 8, 10), ("limited", 50, 3, 6),
                                          ("choice", 14, 2, 3), ("limited", 14, 1, 2)):
            cfg = waves.Wave(3582, n, route, "none", "airport").settings()
            self.assertEqual((cfg["choose"], cfg["vessels"], cfg["hulls"], cfg["support"]),
                             (1, ships, aircraft, 3))
            self.assertEqual(cfg["wait"], 170000)
        self.assertEqual(self.case.settings()["choose"], 0)

    def test_route_uses_sightings(self):
        case = waves.Wave(3582, 50, "limited", "subs", "airport")
        finish = self.finish.replace("deployed=4 escorts_lost=3 carrier_lost=1",
                                     "deployed=3 escorts_lost=1 carrier_lost=0")
        select = message("select route=mixed visible=1 cover=2 aa=- gun=-")
        recall = message("recall ms=210000 phase=fly why=sub")
        row = waves.score(case, self.ready + select + recall + finish)
        self.assertEqual((row["selected"], row["recalled"], row["covering"]), ("mixed", 1, 2))
        for order in ("", select*2, select + recall*2, select.replace("visible=1", "visible=0"),
                      select.replace("cover=2", "cover=1"), select.replace("aa=-", "aa=gun"),
                      select.replace("gun=-", "gun=sub"), select.replace("mixed", "sea"),
                      select.replace("mixed", "hold") + recall, select.replace("mixed", "detour")):
            with self.assertRaises(ValueError):
                waves.score(case, self.ready + order + finish)
        with self.assertRaises(ValueError):
            waves.score(case, self.ready + select.replace("mixed", "hold") +
                        finish.replace("sea=landed air=landed", "sea=none air=none"))
        with self.assertRaises(ValueError):
            waves.score(self.case, self.ready + select + self.finish)

    def test_sweep_needs_a_local_observation(self):
        case = waves.Wave(3592, 50, "limited", "fighters", "carrier", sweep=True)
        self.assertEqual(case.seconds, case.wait + 600)
        select = message("select route=mixed visible=1 cover=2 aa=- gun=-")
        close = message("sweep ms=180010 why=close near=1")
        row = waves.score(case, self.ready + close + select + self.finish)
        self.assertEqual((row["wait"], row["sweep"], row["near"]), (180010, "close", 1))
        for token in ("", close*2, close.replace("near=1", "near=0"),
                      close.replace("close", "timeout"), close.replace("close", "contact"),
                      close.replace("180010", "160000")):
            with self.assertRaises(ValueError):
                waves.score(case, self.ready + token + select + self.finish)

    def test_reserve_pair_must_be_paid_and_sent_together(self):
        case = waves.Wave(3611, 50, "limited", "fighters", "relay", sweep=True)
        self.assertEqual(case.settings()["support"], 4)
        trace = self.ready + message("sweep ms=197438 why=close near=1") + message(
            "select route=mixed visible=1 cover=2 aa=- gun=-")
        finish = self.finish.replace("carrier_lost=1", "carrier_lost=0")
        reserve = message("relief n=2")
        self.assertEqual(waves.score(case, trace + reserve + finish)["relief"], 2)
        for result in (reserve*2 + finish, message("relief n=1") + finish,
                       reserve + finish.replace("deployed=4", "deployed=3")):
            with self.assertRaises(ValueError):
                waves.score(case, trace + result)

    def test_resurvey_precedes_departure_and_the_screen_is_counted(self):
        case = waves.Wave(3611, 50, "limited", "strike", "relay",
                          sweep=True, reserve=True, cruisers=True, recheck=True)
        self.assertEqual(case.settings()["cruisers"], 1)
        seen = message("pending ms=170849")
        launch = message("sweep ms=197438 why=close near=1") + message(
            "select route=mixed visible=1 cover=2 aa=- gun=-")
        lead = message("screen ready")
        left = message("screen live=1")
        finish = self.finish.replace("carrier_lost=1", "carrier_lost=0")
        trace = self.ready + lead + seen + launch + left + finish
        row = waves.score(case, trace)
        self.assertEqual((row["pending"], row["wait"], row["cruisers"], row["cruisers_lost"]),
                         (170849, 197438, 2, 1))
        for old, new in [(lead, ""), (left, ""), (left, left * 2), ("live=1", "live=3"),
                         (seen, seen * 2), ("170849", "169999"), ("170849", "197438")]:
            with self.assertRaises(ValueError):
                waves.score(case, trace.replace(old, new))

    def test_two_landed_tactics_can_still_lose_troops(self):
        row = waves.score(self.case, self.ready + self.finish)
        self.assertEqual((row["ships"], row["aircraft"]), (3, 6))
        self.assertEqual((row["landed"], row["assembled"], row["lost"]), (44, 40, 3))
        self.assertEqual(row["deployed"], 4)
        self.assertEqual(row["escorts_lost"], 3)

    def test_preparation_includes_time_to_remove_tower(self):
        case = waves.Wave(3501, 50, "mixed", "digital", "pair", preparation=90)
        ready = message("defense ready")
        cleared = message("defense cleared ms=99000")
        finish = self.finish.replace("deployed=4 escorts_lost=3 carrier_lost=1",
                                     "deployed=2 escorts_lost=1 carrier_lost=0")
        row = waves.score(case, ready + cleared + finish)
        self.assertEqual((case.settings()["wait"], row["wait"], row["cleared"]), (101000, 101000, 99000))
        self.assertEqual(waves.score(case, ready + finish)["cleared"], 0)
        for trace in (ready + cleared*2 + finish, ready + cleared.replace("99000", "0") + finish,
                      ready + finish.replace("deployed=2", "deployed=1")):
            with self.assertRaises(ValueError):
                waves.score(case, trace)

    def test_release_checks_are_independent_of_defender_log(self):
        case = waves.Wave(3501, 50, "mixed", "tower", "pair", confirm=True)
        ready = message("defense ready")
        finish = self.finish.replace("deployed=4 escorts_lost=3 carrier_lost=1",
                                     "deployed=2 escorts_lost=1 carrier_lost=0")
        order = message("release ms=95000 why=clear")
        row = waves.score(case, ready + order + finish)
        self.assertEqual((row["wait"], row["release"], row["cleared"]), (95000, "clear", 0))
        for command in ("", order*2, order.replace("clear", "timeout"), order.replace("95000", "500")):
            with self.assertRaises(ValueError):
                waves.score(case, ready + command + finish)

    def test_scout_can_be_lost_before_the_deadline(self):
        case = waves.Wave(3501, 50, "mixed", "digital", "pair", confirm=True, spotter=True)
        defense = message("defense ready") + message("defense cleared ms=90000")
        launch = message("release ms=191250 why=timeout")
        finish = self.finish.replace("deployed=4 escorts_lost=3 carrier_lost=1",
                                     "deployed=2 escorts_lost=1 carrier_lost=0")
        probe = message("probe ms=82000")
        scout = message("scout live=0")
        row = waves.score(case, defense + probe + launch + scout + finish)
        self.assertEqual((row["wait"], row["probe"], row["scout_lost"]), (191250, 82000, 1))
        for data in (probe, probe*2 + scout, scout.replace("live=0", "live=2")):
            with self.assertRaises(ValueError):
                waves.score(case, defense + data + launch + finish)

    def test_strike_patrol_and_ship_approach_are_independent(self):
        case = waves.Wave(3582, 50, "mixed", "strike", "cruisers", advance="ahead")
        settings = case.settings()
        self.assertEqual((settings["support"], settings["patrol"], settings["advance"]), (2, 1, "ahead"))
        finish = self.finish.replace("deployed=4 escorts_lost=3 carrier_lost=1",
                                     "deployed=2 escorts_lost=1 carrier_lost=0")
        reach = message("arrival ms=46000")
        self.assertEqual(waves.score(case, self.ready + reach + finish)["arrival"], 46000)
        self.assertEqual(waves.score(case, self.ready + finish)["arrival"], 0)
        for incomplete in (message("defense ready"), self.ready + reach*2, self.ready + reach.replace("46000", "-1")):
            with self.assertRaises(ValueError):
                waves.score(case, incomplete + finish)
        solo = waves.Wave(3582, 50, "sea", "strike", "cruiser")
        self.assertEqual(solo.settings()["support"], 1)
        with self.assertRaises(ValueError):
            waves.score(solo, self.ready + reach + finish.replace("deployed=2", "deployed=1"))

    def test_inconsistent_results(self):
        for trace in (self.finish*2, "next.error\n" + self.finish, self.finish.replace("lost=3 ", "lost=5 "),
                      self.finish.replace("assembled=40", "assembled=49"),
                      self.finish.replace("deployed=4", "deployed=2"),
                      self.finish.replace("ships_lost=1", "ships_lost=4"),
                      self.finish.replace("aircraft_lost=2", "aircraft_lost=-1")):
            with self.assertRaises(ValueError):
                waves.score(self.case, self.ready + trace)


if __name__ == "__main__":
    unittest.main()
