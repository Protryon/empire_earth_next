"""Check matching and the two clocks in the tower raid summaries."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_raids as t


def example():
    pair = []
    for mode, arm in enumerate(("base", "step")):
        case = t.mines.Case(1981, 1, 1, 3, t.mines.spec.SWORD, 0, 0, mode, arm, tower=3)
        pair.append({k: str(v) for k, v in case.record().items()} | dict.fromkeys(t.FIELDS, "0") |
                    dict(opening="common", first_ms="21000", worker="10", first_dead="1",
                         focus_ms="13000", alive=str(2+mode), crew_gold=str(25+mode)))
    return pair


class TowerRaids(unittest.TestCase):
    def test_fatal_distraction_and_intercept_have_different_clocks(self):
        a, b = example()
        intercepted = [r | dict(first_ms="", worker="", alive="6", crew_gold="60") | dict.fromkeys(t.CONTACT, "")
                       for r in (a, b)]
        rows = {(r["group"], r["policy"]): r for r in t.summarize("front", [(a, b), intercepted])}
        all_step = rows["all", "step"]
        self.assertEqual((all_step["starts"], all_step["contacts"], all_step["alive_wins"]), (2, 1, 1))
        self.assertEqual((all_step["crew_gold"], all_step["focus_ms"]), (86, 13000))
        self.assertIsNone(rows["intercepted", "base"]["focus_ms"])
        self.assertEqual(rows["both_fatal", "step"]["alive"], 3)
        self.assertEqual(rows["both_fatal", "base"]["alive"], 2)
        self.assertEqual(rows["both_fatal", "base"]["alive_wins"], 0)

    def test_bad_match_or_incomplete_clock(self):
        a, b = example()
        for patch in (dict(opening="wrong"), dict(worker="11"), dict(first_ms=""),
                      dict(focus_ms=""), dict(crew_gold="")):
            with self.subTest(patch=patch), self.assertRaises(ValueError):
                list(t.summarize("front", [(a, b | patch)]))

    def test_repeated_control_with_explicit_coordinates(self):
        a, b = example()
        controls, policies = {}, {}
        setup = dict(policies=["base", "step"], inputs={"mode0.lua": "first", "mode1.lua": "second"})
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)

            def read(rows):
                keys = t.mines.Case.__dataclass_fields__
                cases = [{k: v if k in ("raider", "policy") else int(v)
                          for k, v in r.items() if k in keys} for r in rows]
                (root / "cases.json").write_text(json.dumps(cases))
                t.csv_file(root / "mines.csv", rows)
                return list(t.fights(root, setup, controls, policies))

            self.assertEqual(read([b, a]), [(a, b)])
            read([a | dict(tower_y="5"), b | dict(tower_y="5")])
            self.assertEqual(len(controls), 1)
            for rows in ([a], [a, b, a], [a | dict(extracted="4"), b]):
                with self.assertRaises(ValueError):
                    read(rows)
            setup["inputs"]["mode1.lua"] = "third"
            with self.assertRaises(ValueError):
                read([a, b])


if __name__ == "__main__":
    unittest.main()
