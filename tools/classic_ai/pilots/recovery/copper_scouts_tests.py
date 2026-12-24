"""Regression checks for the opening scout order and resource audit."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_scouts as scout


def note(t, body, p=1):
    return f"EE-AI {t} p{p} next next.print classic_lua {body} | f=30"


def order(t, kind, unit=10, n=1, result="ok"):
    return f"EE-AI {t} p1 next next.cmd {kind} n={n} a=0 b=0 ids=a first={unit} result={result} reason=none |"


OBS = note(100, "scout.roster id=10 held=lua group=1 role=pool")
DOG = note(100, "scout.dog id=10")
DEAD = "EE-AI 300 p1 cp unit.death unit=domestic_wolf x=2 y=1 goal=explore killer=2:tower:t kd=1 id=10 last=1 |"


class Scouts(unittest.TestCase):
    def test_survey_selects_the_same_route(self):
        self.assertEqual(scout.survey_arm("surveytime"), "timemap")
        self.assertEqual([scout.survey_arm(k) for k in ("roster", "home", "draft", "ring")],
                         ["sight", "sight", "trail", "track"])
        with self.assertRaises(ValueError):
            scout.survey_arm("absent")

    def test_match_survey_to_successful_order_for_this_dog_and_tile(self):
        receipt = note(101, "scout.survey id=10 class=domestic_wolf from=4,5 to=0,0")
        move = order(101, "move")
        observed = scout.commands([DOG, move, receipt], 1, 102)
        self.assertEqual((observed["survey_moves"], observed["first_survey_ms"]), (1, 101))
        for bad in ([], [order(101, "move", n=2)], [order(101, "move", unit=11)],
                    [move, receipt], [move.replace("a=0", "a=3")]):
            with self.assertRaises(ValueError):
                scout.commands([DOG, *bad, receipt], 1, 102)

    def test_multiple_observer_receipts(self):
        keep = [note(1, "dock.queue x", 2), note(1, "dock.active x"), note(2, "scout.shoreline x")]
        lines = [note(1, "scout.shore x"), note(1, "dock.queue x"), *keep]
        with patch.object(scout.audit.extension_rows, "events", return_value=lines):
            self.assertEqual(list(scout.clean(None, 1, ("scout.shore", "dock.queue"))), keep)
            self.assertEqual(list(scout.clean(None, 1, "scout.shore")), lines[1:])

    def test_only_successful_orders_on_the_claimed_dog(self):
        rows = [note(30, "scout.train domestic_wolf"), order(80, "attack"), OBS, DOG, order(100, "explore"),
                order(105, "move"), order(150, "attack", 101), order(152, "attack", result="failed"),
                order(170, "attack", n=3), order(190, "attack"), order(201, "stop"),
                "EE-AI 202 p2 combat hit source=10 victim=5 owner=1 |",
                "EE-AI 210 p1 combat hit source=101 victim=5 owner=2 |",
                "EE-AI 250 p1 combat hit source=10 victim=5 owner=2 |", DEAD, order(402, "attack")]
        r = scout.commands(rows, 1, 400)
        self.assertEqual((30, 10, 100, "pool", 1), (r["dog_paid_ms"], r["dog_id"], r["claim_ms"], r["role"], r["group"]))
        self.assertEqual((1, 2, 1, 170), (r["before_attack"], r["attacks"], r["solo_attacks"], r["first_attack_ms"]))
        self.assertEqual((1, 1, 1, 1), (r["explores"], r["moves"], r["stops"], r["hits"]))
        self.assertEqual((300, "explore", "2:tower:t"), (r["died_ms"], r["last_goal"], r["killer"]))
        with self.assertRaises(ValueError):
            scout.commands(rows, 1, 500)

    def test_mismatched_receipts_and_death_before_pickup(self):
        for rows in ([OBS, DOG, DOG], [OBS], [OBS, DOG.replace("id=10", "id=11")]):
            with self.assertRaises(ValueError):
                scout.commands(rows, 1, 400)
        r = scout.commands([order(100, "attack"), DEAD], 1, 400)
        self.assertEqual((10, 1, 0), (r["dog_id"], r["before_attack"], r["attacks"]))
        self.assertIsNone(r["claim_ms"])

    def test_count_distinct_sites_across_reports(self):
        start = "scout.map id=10 x=4 y=6 action=explore iron="
        end = "scout.map id=-1 x=-1 y=-1 action=none iron="
        rows = [note(1, start+"1:1,25:0 gold="), note(3, start+"6:9,15:0 gold=", 2),
                note(30, start+"1:1,25:1/2:1,26:0 gold=4:1,1:1"), note(1_800_000, end+"3:3,1:2 gold=")]
        result = scout.survey(rows, 1, 10, 1, 1)
        self.assertEqual((2, 2, 34), (result["dog_samples"], result["exploring"], result["furthest_sq"]))
        self.assertEqual((2, 3, 2), (result["iron_seen_30"], result["iron_seen_45"], result["iron_within_24"]))
        self.assertEqual((1_800_000, 2, 1), (result["iron_third_ms"], result["iron_staffed_45"], result["gold_seen_45"]))
        with self.assertRaises(ValueError):
            scout.survey([], 1, None, 1, 1)

    def test_passive_observation_checks_ticks_setup_and_gameplay(self):
        with TemporaryDirectory() as d:
            def create(name, seconds, rows, ticks):
                p = Path(d)/name
                p.mkdir()
                (p/"economy.json").write_text('{"towns": {}, "map": 1, "local_civ": 1, "upgrades": [], '
                                              '"enemy_civ": 2, "enemy_upgrades": []}')
                (p/"game.log").write_text("\n".join(rows)+"\n")
                (p/"ticks").write_text(ticks)
                return SimpleNamespace(seat=1, seed=1, path=p, seconds=seconds, offset=0)
            short = create("brief", 2700, [DOG, note(107, "scout.map id=10"), order(150, "move")], "t\n")
            full = create("long", 9000, [OBS, DOG, order(150, "move"), DEAD], "t\nu\n")
            self.assertEqual(2, scout.verify_survey(short, full))
            short.offset = 5
            with self.assertRaises(ValueError):
                scout.verify_survey(short, full, offset=5)
            full.offset = 5
            with self.assertRaises(ValueError):
                scout.verify_survey(short, full)
            self.assertEqual(2, scout.verify_survey(short, full, offset=5))
            short.offset = full.offset = 0
            (full.path/"ticks").write_text("v\n")
            with self.assertRaises(ValueError):
                scout.verify_survey(short, full)
            (full.path/"ticks").write_text("t\n")
            (full.path/"game.log").write_text(DOG+"\n"+order(150, "stop")+"\n")
            with self.assertRaises(ValueError):
                scout.verify_survey(short, full)
            (full.path/"economy.json").write_text("{}")
            with self.assertRaises(ValueError):
                scout.verify_survey(short, full)


if __name__ == "__main__":
    unittest.main()
