"""The small lane test uses unit IDs and actual breaches, including on a raid that flees."""
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_probe as probe
import breach_resume as resume


def message(ms, label, data, seat=1):
    return f"EE-AI {ms} p{seat} next next.print breach.{label} {data} | f=1 w=1"


def lane():
    lines = [message(100, "geometry", "x=25 y=25 half=7")]
    for i in range(15):
        lines.append(message(16000, "site", f"id={i+1} class={probe.WALL} at={18+i},25 hp=10000", 2))
    lines.append(message(16000, "site", f"id=16 class={probe.TOWER} at=27,29 hp=1500", 2))
    for i in range(3):
        lines.append(message(18000, "member", f"id={20+i} class={probe.GUN} at={24+i},38 hp=160"))
    for i in range(14):
        lines.append(message(18000, "member", f"id={23+i} class={probe.FOOT} at={22+i%7},{35+i//7} hp=100"))
    lines.extend([message(18000, "formed", "n=17 task=attack group=1"),
                  message(18000, "sample", "alive=17 arrived=0 beyond=0")])
    return lines


class Lane(unittest.TestCase):
    def test_require_a_seat_for_a_mirror_and_protect_the_opponent_in_a_paired_game(self):
        mirror = dict(candidate=None)
        self.assertEqual(resume.replay_seat(mirror, 2), 2)
        paired = dict(candidate={"siege.lua": "abc"})
        self.assertEqual(resume.replay_seat(paired), 1)
        self.assertEqual(resume.replay_seat(dict(paired, candidate_seat=2), 2), 2)
        for game, seat in ((mirror, None), (mirror, 0), (dict(mirror, candidate_seat=2), 2),
                           (paired, 2), (dict(paired, candidate_seat=3), None)):
            with self.assertRaises(ValueError):
                resume.replay_seat(game, seat)

    def test_longer_game_keeps_the_original_case_and_complete_prefix(self):
        a = {"setup": {"seed": 12, "game_seconds": 540}, "game_ms": 540301}
        b = {"setup": {"seed": 12, "game_seconds": 810}, "game_ms": 810003}
        with tempfile.TemporaryDirectory() as d:
            left, right = Path(d)/"a", Path(d)/"b"
            left.mkdir()
            right.mkdir()
            (left/"game.log").write_text("shot\n")
            (right/"game.log").write_text("shot\npassage\n")

            def compare(run=b, scripts=(1, 1), ticks=19):
                with patch.object(probe.duel.copper, "read_result", side_effect=(a, run)), \
                        patch.object(probe, "staged", side_effect=scripts), \
                        patch.object(probe.duel.copper, "compare", return_value=ticks):
                    return probe.verified_extension(left, right)

            self.assertEqual(compare(), 19)
            for variant in (a, dict(b, game_ms=500000), dict(b, setup=dict(b["setup"], seed=13))):
                with self.assertRaises(ValueError):
                    compare(variant)
            with self.assertRaisesRegex(ValueError, "incomplete extension"):
                compare(scripts=(1, 2))
            with self.assertRaisesRegex(ValueError, "ticks"):
                compare(ticks={"equal_ticks": 18})
            (right/"game.log").write_text("miss\npassage\n")
            with self.assertRaisesRegex(ValueError, "events"):
                compare()

    def test_replay_window_starts_after_loaded_tick_and_ends_before_finish(self):
        self.assertIsNone(resume.comparison_cutoff(None, 1001, 39000))
        self.assertEqual(resume.comparison_cutoff(24, 1001, 39000), 24000)
        for t in (0, 1, 39, 50):
            with self.assertRaises(ValueError):
                resume.comparison_cutoff(t, 1001, 39000)

    def test_gun_leads_on_the_tower_axis(self):
        lines = []
        for line in lane():
            if "breach.member" in line and probe.GUN in line:
                if "id=20 " not in line:
                    continue
                line = line.replace("at=24,38", "at=27,37")
            elif "breach.member" in line:
                line = line.replace(",35 hp", ",38 hp").replace(",36 hp", ",39 hp")
            lines.append(line.replace("hp=1500", "hp=1500 range=600").replace("18000", "138000")
                         .replace("n=17 ", "n=15 ").replace("alive=17", "alive=15"))
        lines.insert(17, message(16000, "site", f"id=17 class={probe.OBJECTIVE} at=25,15 hp=1200", 2))
        self.assertEqual(probe.measure(lines, "range_axis")["members"], 15)
        for case in ("range_cross", "range_cover", "range_one"):
            with self.assertRaises(ValueError):
                probe.measure(lines, case)
        with self.assertRaises(ValueError):
            probe.measure([l.replace("at=27,37", "at=26,37") for l in lines], "range_axis")

    def test_range_requires_upgraded_tower_and_delayed_formation_outside_range(self):
        lines = [row.replace("hp=1500", "hp=1500 range=600").replace("18000", "138000")
                 .replace(",38 hp", ",40 hp").replace(",35 hp", ",37 hp").replace(",36 hp", ",38 hp")
                 for row in lane()]
        lines.insert(17, message(16000, "site", f"id=17 class={probe.OBJECTIVE} at=25,15 hp=1200", 2))
        self.assertEqual(probe.measure(lines, "range")["started_ms"], 138000)
        for actual, wrong in (("range=600", "range=500"), ("138000", "18000"), (",40 hp", ",38 hp")):
            with self.assertRaises(ValueError):
                probe.measure([row.replace(actual, wrong) for row in lines], "range")

    def test_pursuit_starts_at_the_wound_and_retries_once_after_retreat(self):
        lines = [row.replace("hp=1500", "hp=1500 range=600").replace("18000", "138000")
                 .replace(",38 hp", ",40 hp").replace(",35 hp", ",37 hp").replace(",36 hp", ",38 hp")
                 for row in lane()]
        lines[17:17] = [message(16000, "site", f"id=17 class={probe.OBJECTIVE} at=25,15 hp=1200", 2),
                        message(16000, "site", f"id=18 class={probe.TOWER} at=23,29 hp=1500 range=600", 2)]
        lines.extend([message(138000, "home", "at=25,46"),
                      "EE-AI 139000 p2 combat hit source=16 victim=23 owner=1 hp=10",
                      message(139500, "wounded", "id=23 hp=90"),
                      message(140000, "sortie", "n=6 target=20", 2),
                      "EE-AI 141000 p1 next next.print classic_lua fort.reform group=1 back=25,46",
                      message(180000, "retry", "group=1 n=13")])
        r = probe.measure(lines, "pursuit")
        self.assertEqual((r["home"], r["retry_ms"]), ((25, 46), 180000))
        for a, b in (("at=25,46", "at=25,28"), ("back=25,46", "back=25,45"),
                     ("140000", "139200"), ("180000", "141010")):
            with self.assertRaises(ValueError):
                probe.measure([line.replace(a, b) for line in lines], "pursuit")
        with self.assertRaises(ValueError):
            probe.measure(lines+[lines[-1]], "pursuit")

    def test_gun_damage_and_return_fire_use_owner_id_and_window(self):
        lines = [
            "EE-AI 50 p2 combat hit source=9 victim=8 owner=1 hp=100",
            "EE-AI 100 p2 combat hit source=9 victim=8 owner=1 hp=60",
            "EE-AI 110 p2 combat hit source=6 victim=8 owner=1 hp=80",
            "EE-AI 120 p2 combat hit source=9 victim=7 owner=1 hp=50",
            "EE-AI 130 p1 combat hit source=8 victim=6 owner=2 hp=90",
            "EE-AI 130 p2 cp unit.death killer=1:b_guard_tower_middle:t id=6 last=8",
            "EE-AI 140 p2 cp unit.death killer=1:b_guard_tower_middle:t id=3 last=4",
            "EE-AI 150 p1 cp building.lost id=8 unit=b_guard_tower_middle built=1 last_owner=2",
            "EE-AI 160 p1 cp building.lost id=7 unit=b_wall_middle built=1 last_owner=2",
            "EE-AI 170 p2 next next.print classic_lua army.raid done sent=35 back=33",
            "EE-AI 180 p1 cp building.lost id=2 unit=b_gate_middle built=1 last_owner=-1",
            "EE-AI 190 p1 cp building.lost id=5 unit=b_guard_tower_middle built=0 last_owner=2",
            "EE-AI 220 p2 cp unit.death killer=1:b_guard_tower_middle:t id=9 last=8",
        ]
        row = resume.impacts(lines, 2, 100, 200, "9", "8", "7")
        self.assertEqual((row["tower_hp"], row["wall_hp"], row["return_hits"]), (60, 50, 1))
        self.assertEqual((row["first_kills"], row["tower_kills"], row["lost_gun"]), (1, 2, 0))
        self.assertEqual((row["tower_ms"], row["wall_ms"], row["returned"]), (150, 160, 33))
        self.assertEqual((row["towers"], row["foundations"], row["gates"]), (1, 1, 0))

    def test_rush_starts_on_the_named_soldiers_tower_hit(self):
        lines = lane()
        lines.insert(17, message(16000, "site", "id=17 class=b_settlement at=25,15 hp=1800", 2))
        hit = "EE-AI 19000 p2 combat hit source=16 victim=23 hp=60"
        hurt = message(20000, "wounded", "id=23 hp=40")
        self.assertEqual(probe.measure(lines+[hit, hurt], "rush")["wounded_ms"], 20000)
        for extra in ([hit], [hurt], [hit.replace("victim=23", "victim=24"), hurt],
                      [hit.replace("source=16", "source=17"), hurt]):
            with self.assertRaises(ValueError):
                probe.measure(lines+extra, "rush")

    def test_second_wall_does_not_prove_a_breach_of_the_first(self):
        lines = lane()
        more = [message(16000, "site", f"id={i+101} class={probe.WALL} at={18+i},18 hp=10000", 2)
                for i in range(15)]
        more += [message(16000, "site", f"id=17 class={probe.TOWER} at=23,21 hp=1500", 2),
                 message(16000, "site", f"id=18 class={probe.OBJECTIVE} at=25,15 hp=1800", 2)]
        lines[17:17] = more
        lines.extend([message(18000, "support", "group=1 foot=7"),
                      "EE-AI 20000 p2 cp building.lost unit=b_wall_bronze id=108",
                      message(21000, "cross", "id=25 across=0")])
        d = probe.measure(lines, "double")
        self.assertEqual((d["walls"], d["rear"], d["breach"]), (0, 1, 0))

    def test_reject_changed_formation_even_when_ticks_agree(self):
        sample = probe.measure(lane(), "outside")
        with patch.object(probe, "staged", return_value=("same", {})), \
                patch.object(probe.duel.copper, "compare", return_value=200):
            for k in ("x", "roster", "started_ms", "wounded_ms"):
                with self.assertRaises(ValueError):
                    probe.check_pair(None, None, sample, dict(sample, **{k: 8}), "outside")
            self.assertEqual(probe.check_pair(None, None, sample, sample, "outside")["equal_ticks"], 200)

    def test_reject_command_change_in_single_arm_controls(self):
        sample = probe.measure(lane(), "outside")
        for case in ("foot", "solo"):
            with patch.object(probe, "staged", side_effect=[("one", {}), ("two", {})]), \
                    patch.object(probe.duel.copper, "compare", return_value={"equal_ticks": 60}), \
                    self.assertRaises(ValueError):
                probe.check_pair(None, None, sample, sample, case)

    def test_siege_patch_preserves_shared_groups(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            scripts = root/"scripts"
            engine = "classic_lua"
            (scripts/engine).mkdir(parents=True)
            f = scripts/engine/"siege.lua"
            f.write_text("return 1\n")
            digest = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()
            hashes = {f"{engine}/siege.lua": digest(f)}
            (scripts/"sources.json").write_text(json.dumps({"hashes": hashes}))
            change = root/"change.patch"
            change.write_text("--- a/siege.lua\n+++ b/siege.lua\n@@ -1 +1 @@\n-return 1\n+return 2\n")
            result = resume.copy_scripts(scripts, root/"out", None, engine, digest, siege_patch=[change])
            self.assertIsNone(result)
            self.assertEqual((root/"out"/engine/"siege.lua").read_text(), "return 2\n")
            with self.assertRaisesRegex(ValueError, "shared groups"):
                resume.copy_scripts(scripts, root/"replace", f, engine, digest)
            (scripts/engine/"trial_groups.lua").write_text("-- not in the manifest")
            with self.assertRaisesRegex(ValueError, "missing or stale"):
                resume.copy_scripts(scripts, root/"bad", None, engine, digest)

    def test_only_patch_the_candidate_army(self):
        def digest(path):
            return hashlib.sha256(path.read_bytes()).hexdigest()
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            hashes = {}
            for seat in probe.duel.ENGINES:
                (root/"start"/seat).mkdir(parents=True)
                for module in ("trial_groups.lua", "army.lua"):
                    f = root/"start"/seat/module
                    f.write_text("original\n")
                    hashes[f"{seat}/{module}"] = digest(f)
            (root/"start/sources.json").write_text(json.dumps(dict(hashes=hashes)))
            trial = root/"trial.patch"
            trial.write_text("--- a/army.lua\n+++ b/army.lua\n@@ -1 +1 @@\n-original\n+more time\n")
            resume.copy_scripts(root/"start", root/"out", None, "classic_alt", digest, [trial])
            self.assertEqual((root/"out/classic_lua/army.lua").read_text(), "original\n")
            army = root/"out/classic_alt/army.lua"
            self.assertEqual(army.read_text(), "more time\n")
            stored = json.loads((root/"out/sources.json").read_text())["hashes"]
            self.assertEqual(stored["classic_alt/army.lua"], digest(army))
            (root/"start/classic_alt/army.lua").write_text("extra\n")
            with self.assertRaises(ValueError):
                resume.copy_scripts(root/"start", root/"bad", None, "classic_alt", digest, [trial])

    def test_militia_patch_uses_only_the_selected_defense_and_checks_hashes(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            digest = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()
            seats = ("classic_alt", "classic_lua")
            for seat in seats:
                f = root/"start"/seat/"militia.lua"
                f.parent.mkdir(parents=True)
                f.write_text("local R=require('" + seat + ".resource')\nreturn 2\n")
            original = root/"start/classic_lua/militia.lua"
            hashes = {f"{seat}/militia.lua": digest(original) for seat in seats}
            (root/"start/sources.json").write_text(json.dumps(dict(hashes=hashes)))
            trial = root/"trial.patch"
            trial.write_text("--- a/militia.lua\n+++ b/militia.lua\n@@ -1,2 +1,2 @@\n"
                             " local R=require('classic_lua.resource')\n-return 2\n+return require('classic_lua.units')\n")
            resume.copy_scripts(root/"start", root/"out", None, "classic_alt", digest, militia_patch=[trial])
            self.assertEqual((root/"out/classic_lua/militia.lua").read_bytes(), original.read_bytes())
            script = (root/"out/classic_alt/militia.lua").read_text()
            self.assertEqual(script, "local R=require('classic_alt.resource')\nreturn require('classic_alt.units')\n")
            stored = json.loads((root/"out/sources.json").read_text())["hashes"]
            self.assertEqual(stored["classic_alt/militia.lua"],
                             hashlib.sha256(script.replace("classic_alt.", "classic_lua.").encode()).hexdigest())
            (root/"start/classic_alt/militia.lua").write_text("stale\n")
            with self.assertRaisesRegex(ValueError, "stale"):
                resume.copy_scripts(root/"start", root/"bad", None, "classic_alt", digest, militia_patch=[trial])

    def test_probe_and_branch_validate_namespaced_siege_orders(self):
        sample = probe.measure(lane(), "outside")
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            for version in ("advance", "hold"):
                scripts = root/version/"scripts"
                hashes = {}
                for seat in probe.duel.ENGINES:
                    (scripts/seat).mkdir(parents=True)
                    (scripts/seat/"trial_groups.lua").write_text("group")
                    (scripts/seat/"siege.lua").write_text(f'{version}\nrequire("{seat}.trial_groups")\n')
                    for module in (scripts/seat).glob("*.lua"):
                        data = module.read_bytes().replace(seat.encode()+b".", b"classic_lua.")
                        hashes[f"{seat}/{module.name}"] = hashlib.sha256(data).hexdigest()
                (scripts/"sources.json").write_text(json.dumps(dict(changed=[], hashes=hashes)))
                (scripts/"ais.json").write_text("{}")
            trial = root/"trial.lua"
            trial.write_text('hold\nrequire("lib.groups")\n')
            args = root/"advance", root/"hold", sample, sample, "outside", trial
            with patch.object(probe.duel.copper, "compare", return_value=200):
                row = probe.check_pair(*args)
                self.assertNotEqual(row["control_siege"], row["trial_siege"])
                trial.write_text("other")
                with self.assertRaisesRegex(ValueError, "wrong siege script"):
                    probe.check_pair(*args)
            delta = root/"hold.patch"
            delta.write_text("--- a/siege.lua\n+++ b/siege.lua\n@@ -1,2 +1,2 @@\n-advance\n+hold\n"
                             ' require("classic_alt.trial_groups")\n')
            output = root/"branch"
            digest = probe.duel.copper.digest
            resume.copy_scripts(root/"advance/scripts", output, None, "classic_alt", digest, siege_patch=[delta])
            self.assertEqual((output/"classic_alt/siege.lua").read_bytes(),
                             (root/"hold/scripts/classic_alt/siege.lua").read_bytes())
            self.assertEqual((output/"classic_lua/siege.lua").read_bytes(),
                             (root/"advance/scripts/classic_lua/siege.lua").read_bytes())
            stored = json.loads((output/"sources.json").read_text())["hashes"]
            self.assertEqual(stored["classic_alt/siege.lua"], row["trial_siege"])
            (root/"advance/scripts/classic_alt/siege.lua").write_text("stale")
            with self.assertRaisesRegex(ValueError, "private siege module"):
                resume.copy_scripts(root/"advance/scripts", root/"bad", None, "classic_alt", digest, siege_patch=[delta])

    def test_change_only_the_selected_private_module_in_the_branch(self):
        def digest(path):
            return hashlib.sha256(path.read_bytes()).hexdigest()
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            scripts = root/"input"
            hashes = {}
            for seat in ("classic_alt", "classic_lua"):
                f = scripts/seat/"trial_groups.lua"
                f.parent.mkdir(parents=True)
                f.write_text(seat)
                hashes[f.relative_to(scripts).as_posix()] = digest(f)
            (scripts/"sources.json").write_text(json.dumps(dict(hashes=hashes)))
            trial = root/"groups.lua"
            trial.write_bytes(b"test\r\n")
            resume.copy_scripts(scripts, root/"out", trial, "classic_lua", digest)
            self.assertEqual((root/"out/classic_lua/trial_groups.lua").read_bytes(), b"test\n")
            self.assertEqual((root/"out/classic_alt/trial_groups.lua").read_text(), "classic_alt")
            self.assertEqual((scripts/"classic_lua/trial_groups.lua").read_text(), "classic_lua")
            f.write_text("changed")
            with self.assertRaises(ValueError):
                resume.copy_scripts(scripts, root/"invalid", trial, "classic_lua", digest)

    def test_count_unit_only_once_with_opening(self):
        lines = lane() + ["EE-AI 20000 p2 cp building.lost unit=b_wall_bronze id=8",
                          message(22000, "cross", "id=23 across=0"),
                          message(26000, "through", "id=23 at=27,19"),
                          message(27000, "cross", "id=24 across=8"),
                          message(28000, "through", "id=24 at=30,18"),
                          message(29000, "cross", "id=20 across=1")]
        d = probe.measure(lines, "outside")
        self.assertEqual((d["crossed"], d["breach"], d["deep"], d["deep_foot"]), (3, 2, 1, 1))
        self.assertEqual(d["first_deep_ms"], 26000)
        self.assertIsNone(d["half_deep_ms"])
        with self.assertRaises(ValueError):
            probe.measure(lines + [lines[-1]], "outside")

    def test_no_credit_for_crossing_before_break(self):
        self.assertEqual(probe.passage({4: (1, 5), 5: (4, 7), 6: (4, 2)}, [(3, 5), (3, 6)], 7), set())
        self.assertEqual(probe.passage({4: (4, 5)}, [(3, 6)], 7), {4})

    def test_shots_and_deaths_from_real_participants_only(self):
        d = probe.measure(lane() + [
            "EE-AI 20000 p1 combat hit source=20 victim=16 hp=250",
            "EE-AI 21000 p2 combat hit source=16 victim=23 hp=100",
            "EE-AI 22000 p2 combat hit source=16 victim=60 hp=10",
            "EE-AI 23000 p1 cp unit.death unit=inf02_spearman id=23",
            "EE-AI 24000 p1 cp unit.death unit=pathpoint id=70"], "outside")
        self.assertEqual((d["siege_vs_tower"], d["hp_foot"], d["shots_at_foot"], d["dead_foot"]), (1, 100, 1, 1))

    def test_reject_partial_setup_or_bad_observation(self):
        for lines in (lane()[1:], lane()[:-1], lane()[:5] + lane()[6:],
                      lane()+[message(19000, "through", "id=29 at=25,20")],
                      lane()+["EE-AI 20000 p1 next next.error bad"],
                      lane()+[message(20000, "cross", "id=16 across=1")]):
            with self.assertRaises(ValueError):
                probe.measure(lines, "outside")


if __name__ == "__main__":
    unittest.main()
