"""Audit the handoff of Classic's Canine Scout and pair games from Prehistoric onward."""
import argparse
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_openings as opening
import copper_scores as audit


PICK = re.compile(r"classic_lua scout\.dog id=(\d+) ")
ROSTER = re.compile(r"classic_lua scout\.roster id=(\d+) held=(\w+) group=(-?\d+) role=(\w+) ")
DEATH = re.compile(r"cp unit\.death unit=domestic_wolf .*? goal=(\S+) killer=(\S+).*? id=(\d+) ")
ORDER = re.compile(r"next next\.cmd (\w+) n=(\d+) .*? first=(\d+) result=ok ")
MAP = re.compile(r"classic_lua scout\.map id=(-?\d+) x=(-?\d+) y=(-?\d+) action=(\w+) iron=(\S*) gold=(\S*) ")


def commands(lines, seat, end):
    """Count only recorded first members. An order with n=1 is unambiguous."""
    result = dict(dog_paid_ms=None, dog_id=None, claim_ms=None, role=None, group=None, held=None,
                  died_ms=None, last_goal=None, killer=None, first_attack_ms=None, before_attack=0, unclaimed=0,
                  attacks=0, solo_attacks=0, hits=0, moves=0, solo_moves=0, explores=0, stops=0)
    orders, deaths, hits, roster = [], {}, {}, None
    last_move = None
    result.update(survey_moves=0, first_survey_ms=None, last_survey_ms=None)
    who = f"p{seat}"
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        _, time, player, body = line.split(" ", 3)
        ms = int(time)
        if player != who or ms > end:
            continue
        if "classic_lua scout.train domestic_wolf " in body:
            result["dog_paid_ms"] = result["dog_paid_ms"] or ms
        elif m := ROSTER.search(body):
            if roster is not None:
                raise ValueError("multiple dog observations")
            roster = (int(m[1]), ms)
            result.update(role=m[4], group=int(m[3]), held=m[2])
        elif m := PICK.search(body):
            if result["claim_ms"] is not None:
                raise ValueError("multiple claims of the opening dog")
            result.update(dog_id=int(m[1]), claim_ms=ms)
        elif m := DEATH.match(body):
            deaths[int(m[3])] = ms, m[1], m[2]
        elif body.startswith("next next.print classic_lua scout.survey "):
            data = audit.LOG.kv(body.partition(" | ")[0])
            worker = int(data["id"])
            if (worker != result["dog_id"] or data["class"] != "domestic_wolf"
                    or last_move != (ms, worker, data["to"]) or ms < result["claim_ms"]):
                raise ValueError("unmatched survey move")
            last_move = None
            result["survey_moves"] += 1
            if result["first_survey_ms"] is None:
                result["first_survey_ms"] = ms
            result["last_survey_ms"] = ms
        elif m := ORDER.match(body):
            orders.append((int(m[3]), ms, m[1], int(m[2])))
            if m[1] == "move" and m[2] == "1":
                data = audit.LOG.kv(body)
                last_move = (ms, int(m[3]), data.get("a", "")+","+data.get("b", ""))
        elif body.startswith("combat hit source="):
            unit = int(body.split("=", 1)[1].split()[0])
            hits[unit] = hits.get(unit, 0) + 1
    unit = result["dog_id"]
    if roster is not None and roster != (unit, result["claim_ms"]):
        raise ValueError("wrong dog or claim time")
    if unit is None:
        if len(deaths) > 1:
            raise ValueError("ambiguous dog loss")
        if deaths:
            unit = result["dog_id"] = next(iter(deaths))
        elif result["dog_paid_ms"] is not None:
            result["unclaimed"] = 1
    if unit in deaths:
        result["died_ms"], result["last_goal"], result["killer"] = deaths[unit]
    result["hits"] = hits.get(unit, 0)
    for actor, ms, kind, n in orders:
        if actor != unit or kind not in ("attack", "move", "explore", "stop"):
            continue
        if result["died_ms"] is not None and ms > result["died_ms"]:
            raise ValueError("dog ordered after death")
        if result["claim_ms"] is None or ms < result["claim_ms"]:
            result["before_attack"] += int(kind == "attack")
            continue
        result[kind+"s"] += 1
        if n == 1 and kind in ("attack", "move"):
            result["solo_"+kind+"s"] += 1
        if kind == "attack" and result["first_attack_ms"] is None:
            result["first_attack_ms"] = ms
    return result


def clean(folder, seat, observation):
    names = (observation,) if isinstance(observation, str) else observation
    tags = tuple(f" p{seat} next next.print classic_lua {name} " for name in names)
    for line in audit.extension_rows.events(folder):
        if not any(tag in line for tag in tags):
            yield line


def verify_survey(short, game, *, seconds=2700, observation="scout.map", offset=0):
    """Compare a passive sample to the full game it describes."""
    if ((short.seat, short.seed, short.seconds, short.offset) != (game.seat, game.seed, seconds, offset)
            or game.offset != offset):
        raise ValueError("wrong survey game")
    meta1, meta2 = [json.loads((g.path/"economy.json").read_text()) for g in (short, game)]
    for key in ("towns", "map", "local_civ", "upgrades", "enemy_civ", "enemy_upgrades"):
        if any(key not in meta for meta in (meta1, meta2)):
            raise ValueError("missing survey setting")
        if meta1[key] != meta2[key]:
            raise ValueError("survey changed setup")
    prefix = (short.path/"ticks").read_bytes()
    if not prefix.endswith(b"\n") or not (game.path/"ticks").read_bytes().startswith(prefix):
        raise ValueError(f"survey changed ticks on {game.seed}")
    # The 'roster' arm also has one extra print at handoff.
    full = clean(game.path, game.seat, "scout.roster")
    checked = 0
    for event in clean(short.path, game.seat, observation):
        if event != next(full, None):
            raise ValueError(f"survey changed event on {game.seed} at index {checked}")
        checked += 1
    if not checked:
        raise ValueError("missing survey events")
    return checked


def survey(lines, seat, dog, tx, ty):
    """Union of patches seen and staffed by the player. Sample time is an upper bound."""
    result = dict(map_samples=0, dog_samples=0, exploring=0, furthest_sq=0)
    found = {"iron": {}, "gold": {}}
    sent = {"iron": set(), "gold": set()}
    for line in lines:
        if f" p{seat} next next.print classic_lua scout.map " not in line:
            continue
        match = MAP.search(line)
        ms = int(line.split()[1])
        if not match or ms >= 2_700_000:
            raise ValueError("malformed map report")
        result["map_samples"] += 1
        if int(match[1]) == dog:
            x, y = map(int, match.group(2, 3))
            result["dog_samples"] += 1
            result["exploring"] += int(match[4] == "explore")
            result["furthest_sq"] = max(result["furthest_sq"], (x-tx)**2 + (y-ty)**2)
        for k, text in zip(("iron", "gold"), match.group(5, 6)):
            for site in text.split("/") if text else ():
                uid, xy, workers = site.split(":")
                x, y = map(int, xy.split(","))
                dist = (x-tx)**2 + (y-ty)**2
                found[k].setdefault(int(uid), (ms, dist))
                if int(workers):
                    sent[k].add(int(uid))
    if not result["map_samples"]:
        raise ValueError("no map samples")
    for k, patches in found.items():
        times = sorted(ms for ms, _ in patches.values())
        result[k+"_seen_45"] = len(patches)
        result[k+"_within_24"] = sum(d <= 24**2 for _, d in patches.values())
        result[k+"_staffed_45"] = len(sent[k])
        result[k+"_seen_30"] = sum(t < 1_800_000 for t in times)
        result[k+"_third_ms"] = times[2] if len(times) >= 3 else None
    return result


def survey_arm(arm):
    try:
        return {"roster": "sight", "home": "sight", "draft": "trail", "ring": "track",
                "homescan": "homemap", "surveytime": "timemap"}[arm]
    except KeyError:
        raise ValueError(f"no paired survey overlay for {arm}") from None


def comparison(root, seed, reference, choices, offsets, controls=(), eyes=None):
    arms = {a: (root, () if a == "home" else ("explore.lua",)) for a in [reference, *choices]}
    groups, _ = opening.load_openings(seed, arms, offsets)
    base = groups[reference]
    if controls:
        plain, = [p/"rnghome00"/str(seed) for p in controls if (p/"rnghome00"/str(seed)).exists()]
        audit.check_replay(base[0], plain, observation="scout.roster")
    end = min(max(g.game[2][g.seat]) for group in groups.values() for g in group.values())
    clock = base[0].game[2][base[0].seat][end]["ms"]
    observed = {}
    for arm, games in groups.items():
        for i, game in games.items():
            row = audit.position(game, end)
            if row["sample_ms"] != clock:
                raise ValueError("unequal scout clocks")
            log = game.path/"game.log"
            handoff = commands(audit.LOG.path_lines(log), game.seat, row["end_ms"])
            if arm in ("surveytime", "homescan") and handoff["survey_moves"]:
                if (handoff["survey_moves"] > 4 or
                        handoff["last_survey_ms"] - handoff["first_survey_ms"] > 300000):
                    raise ValueError("scout stayed on the scripted search too long")
            if arm == reference:
                observed[i] = handoff
                if arm == "roster" and handoff["claim_ms"] is not None and not handoff["role"]:
                    raise ValueError("missing roster print")
            before = observed[i]
            for key in ("dog_paid_ms", "dog_id", "claim_ms"):
                if handoff[key] != before[key]:
                    raise ValueError(f"dog acquisition changed on {seed}")
            change = audit.compare(game, base[i], earliest=before["claim_ms"] or clock)
            unchanged = before["claim_ms"] is None or before["role"] == "none" or change["order_ms"] is None
            if arm != reference and unchanged:
                audit.check_replay(base[i], game.path, observation="scout.roster" if reference == "roster" else None)
            epochs = game.game[3][game.seat]
            extra = dict(got_copper_ms=epochs.get(2), got_bronze_ms=epochs.get(3))
            if eyes and i == 0:
                pilot = survey_arm(arm)
                sample = audit.load(eyes, seed, pilot, ("explore.lua",), 0, {}, keep_openings=True)
                extra["survey_events"] = verify_survey(sample, game)
                town = json.loads((game.path/"economy.json").read_text())["towns"][str(game.seat)]
                xy = tuple(map(int, town.split(",")))
                reports = audit.LOG.path_lines(sample.path/"game.log")
                extra.update(survey(reports, game.seat, before["dog_id"], *xy))
            yield row | change | handoff | extra


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("seeds", nargs="+", type=int)
    parser.add_argument("--reference", default="home")
    parser.add_argument("--trial", action="append", required=True)
    parser.add_argument("--offsets", nargs="+", type=int, default=[0])
    parser.add_argument("--controls", type=Path, nargs="+", default=[])
    parser.add_argument("--eyes", type=Path, help="check the corresponding passive mine surveys at offset zero")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--plan", action="store_true")
    group.add_argument("--longer", type=Path)
    args = parser.parse_args()
    if (len(set(args.seeds)) != len(args.seeds) or len(set(args.trial)) != len(args.trial)
            or args.reference in args.trial or sorted(set(args.offsets)) != args.offsets
            or args.offsets[0] != 0 or args.offsets[-1] > 10):
        parser.error("expected distinct seeds and arms and increasing offsets from zero through ten")
    if args.eyes:
        for arm in [args.reference, *args.trial]:
            survey_arm(arm)
    rows = [row for n in args.seeds for row in comparison(
        args.root, n, args.reference, args.trial, args.offsets, args.controls, args.eyes)]
    opening.output(rows, dict.fromkeys([args.reference, *args.trial], args.root),
                   reference=args.reference, plan=args.plan, longer=args.longer)
