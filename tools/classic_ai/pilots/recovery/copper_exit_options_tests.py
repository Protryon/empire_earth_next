from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_exit_options as sites


def event(t=5, seat=1, count=20, remote=0, kind="fallback", toward=1, keep=0, field=0, guard=0):
    return (f"EE-AI {t} p{seat} - next.print classic_lua militia.route count={count} remote={remote}"
            f" kind={kind} toward={toward} keep={keep} far=0 field={field} danger=0 close=0 guard={guard}")


def decision(**settings):
    row, = sites.decisions([event(**settings)], settings.get("seat", 1))
    return row


class WithdrawalOptions(unittest.TestCase):
    def test_reasons_preserve_the_chosen_tower(self):
        self.assertEqual(decision(remote=1)["reason"], "outpost")
        self.assertEqual(decision(kind="tower", toward=0)["reason"], "tower")
        self.assertEqual(decision(kind="town", toward=0)["reason"], "direction")
        self.assertEqual(decision(field=1, guard=2)["reason"], "no_drop")
        self.assertEqual(decision(keep=1)["reason"], "alternative")
        self.assertEqual(list(sites.decisions([event()], 2)), [])

    def test_refuse_inconsistent_searches(self):
        for change in (dict(remote=1, keep=1), dict(kind="base"), dict(toward=0, guard=1),
                       dict(keep=-1), dict(count=0), dict(kind="tower", field=1)):
            with self.assertRaises(ValueError):
                decision(**change)

    def test_compare_only_confirmed_withdrawals(self):
        move = dict(ms=5, nearby=22, pulled=3, raiders=5, result="ok", identified=True, workers=[9, 8, 7])
        others = [dict(move, raiders=4), dict(move, nearby=None), dict(move, pulled=0)]
        with patch.object(sites.exits, "checked", return_value=others+[move]):
            self.assertEqual(list(sites.orders([], 1)), [move])
        for bad in [dict(result="failed"), dict(identified=False), dict(workers=[9, 8, 9])]:
            with patch.object(sites.exits, "checked", return_value=[move|bad]):
                with self.assertRaises(ValueError):
                    list(sites.orders([], 1))

    def test_do_not_discard_quiet_draws_in_a_selected_seat(self):
        def config(path):
            seat = int(path.parts[-4][-1])
            return '{"seeds":[1681],"candidate_seat":%s,"seconds":9000}' % seat

        def history(path):
            if path.parts[-4] == "live2" and path.parts[-3] == "rngcheckmine05":
                return [dict(pulled=20)]
            return [dict(pulled=19)]

        with patch.object(Path, "read_text", config), patch.object(sites.exits.log, "path_lines", history), \
                patch.object(sites, "orders", lambda rows, seat: rows):
            rows = list(sites.select(Path("live"), [1681], True))
        self.assertEqual([r["keep"] for r in rows], [0]*4+[1]*4)
        self.assertEqual([r["opportunities"] for r in rows], [0]*6+[1, 0])

    def test_no_duplicate_cases(self):
        row = dict(seed=17, seat=1, offset=5, opportunities=0)
        with self.assertRaises(ValueError):
            sites.probe(Path("."), [row, row])


if __name__ == "__main__":
    unittest.main()
