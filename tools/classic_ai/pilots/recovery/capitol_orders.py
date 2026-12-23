"""Measure the loss of workers and metal receipts during a Classic Capitol upgrade."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import granary_pairs
import pilot_metrics
import tech_audit
import territory_rows
import window_pairs
import worker_orders


COUNTS = ("fills", "ordered", "repeat_ms", "all_orders", "same_destination", "changed_destination",
          "rejected", "grants", "denied", "off_map", "linked_off",
          "linked_combat", "hires", "canceled", "deposits", "metal_loads", "bonus_loads",
          "carried", "credited", "bonus_gap", "half_loads", "half_carried", "half_credited")


def audit(lines, seat, end, *, bronze=None):
    """Link removals to the last accepted garrison order, never to proximity."""
    orders, routed, seen = {}, set(), set()
    totals, parts = Counter(), []
    choice = pending = None
    last = -1
    receipts = False
    for line in lines:
        if not any(word in line for word in (" capital.", " garrison ", " next.garrison_fill ",
                                              " deposit ", " next.death unit=citizen ",
                                              " next.cmd train ", " next.cmd cancel ")):
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat or (ms := int(m[1])) > end:
            continue
        if ms < last:
            raise ValueError("out of order upgrade trace")
        last = ms
        verb, body = m[4], m[5].partition(" | ")[0]
        d = game_log.kv(body)
        if verb == "deposit" and int(d["amount"]) > 0:
            receipts = True
        if bronze is not None and ms < bronze:
            continue
        if verb == "next.print" and body.startswith("classic_lua capital.select "):
            if choice or bronze is not None:
                raise ValueError("expected a single Capitol choice in the observation window")
            choice = dict(at_ms=ms, **{k: int(d[k]) for k in ("original", "crew", "active", "options", "best",
                                                             "best_crew", "use", "threat", "land")})
            if (not 0 <= choice["active"] <= choice["options"] or not 0 <= choice["crew"] <= choice["best_crew"]
                    or bool(choice["best_crew"]) != bool(choice["active"]) or choice["options"] < 1
                    or choice["use"] not in (0, choice["original"], choice["best"])):
                raise ValueError("invalid Capitol choice")
        elif verb == "next.print" and body.startswith("classic_lua capital.fill "):
            if pending or not choice or not choice["use"] or int(d["id"]) != choice["use"]:
                raise ValueError(f"unexpected fill at {ms}")
            if not 0 < int(d["sent"]) <= int(d["room"]):
                raise ValueError(f"invalid garrison size at {ms}")
            pending = ms, int(d["id"]), int(d["sent"])
        elif verb == "next.members" and body.startswith("garrison "):
            parts.append((ms, "garrison", d["ids"], tuple(map(int, d["units"].split(",")))))
        elif verb == "next.cmd" and body.startswith("garrison "):
            dest = int(d["a"])
            ids = worker_orders.selection(parts, ms, "garrison", d) if parts else []
            parts = []
            if pending and pending[:2] != (ms, dest):
                raise ValueError(f"garrison receipt disagrees with fill at {ms}")
            if d["result"] == "ok":
                if not ids and int(d["n"]) == 1:
                    ids = [int(d["first"])]
                if not ids or (pending and len(ids) != pending[2]):
                    raise ValueError(f"missing or extra workers at {ms}")
                for uid in ids:
                    previous = orders.get(uid)
                    totals["all_orders"] += 1
                    if previous and previous[0] == ms:
                        totals["same_destination" if previous[1] == dest else "changed_destination"] += 1
                    orders[uid] = ms, dest
                if pending:
                    totals["fills"] += 1
                    totals["ordered"] += len(ids)
                    for uid in ids:
                        totals["repeat_ms"] += (ms, uid) in seen
                        seen.add((ms, uid))
                        routed.add(uid)
            elif pending or bronze is not None:
                totals["rejected"] += 1
            pending = None
        elif verb == "next.garrison_fill" and (bronze is not None or choice and int(d["id"]) == choice["use"]):
            totals["grants" if d["done"] == "1" else "denied"] += 1
        elif verb == "next.cmd" and body.startswith(("train ", "cancel ")):
            if d["result"] == "ok" and d["a"] in ("1074", "1451"):
                totals["hires" if body.startswith("train ") else "canceled"] += int(d["n"])
        elif verb == "deposit" and int(d["amount"]) > 0:
            totals["deposits"] += 1
            if worker_orders.MINERALS.get(d["res"]) in ("iron", "gold"):
                totals["metal_loads"] += 1
                totals["carried"] += int(d["carried"])
                totals["credited"] += int(d["amount"])
                if float(d["bonus"]) > 0:
                    totals["bonus_loads"] += 1
                    totals["bonus_gap"] += int(d["amount"]) - int(d["carried"])
                if d["bonus"] == "0.500":
                    totals["half_loads"] += 1
                    totals["half_carried"] += int(d["carried"])
                    totals["half_credited"] += int(d["amount"])
        elif verb == "next.death" and body.startswith("unit=citizen "):
            uid = int(d["id"])
            off = game_log.off_map_citizen(body)
            totals["off_map"] += off
            previous = orders.pop(uid, None)
            if (uid in routed and previous and previous[1] == choice["use"]
                    and ms - previous[0] <= 120000):
                totals["linked_off"] += off
                totals["linked_combat"] += not off and int(d["killer"].split(":")[0]) == 3 - seat
    if parts or pending or not receipts:
        raise ValueError("incomplete upgrade trace or missing deposits")
    if totals["linked_off"] > len(routed):
        raise ValueError("duplicate worker removals")
    empty = dict.fromkeys(("at_ms", "original", "crew", "active", "options", "best", "best_crew", "use",
                          "threat", "land"))
    return dict(**(choice or empty), workers_sent=len(routed), **{k: totals[k] for k in COUNTS})


def group(folders):
    watch, *trials = folders
    cfg, seed, start, end = arrivals.source(watch)
    seat = cfg["candidate_seat"]
    trace = (watch / "ticks").read_bytes()
    if (watch.parent.name != "capgrantwatch" or not trace
            or not (territory_rows.control_folder(cfg) / "ticks").read_bytes().startswith(trace)):
        raise ValueError(f"observer changed play for {seed} p{seat}")
    for trial in trials:
        window_pairs.check(watch, trial, ["civ.lua"])
        _, _, first, until = arrivals.source(trial)
        if first != start:
            raise ValueError("different initial sample")
        end = min(end, until)
    for path in folders:
        yield dict(seed=seed, seat=seat, start_ms=cfg["checkpoint"]["at_ms"], end_ms=end,
                   policy=path.parent.name, **audit(game_log.path_lines(path / "game.log"), seat, end))


def full_games(inputs):
    """Count all promotion attempts from Bronze in games without an observer."""
    tree = tech_audit.read_tree()
    for pair in granary_pairs.score_pairs(inputs):
        for row, path in pair:
            end, seat = int(row["last_sample_ms"]), int(row["seat"])
            bronze = int(row["bronze_ms"] or 0) or end + 1
            result = audit(game_log.path_lines(path), seat, end, bronze=bronze)
            stats = pilot_metrics.inspect(game_log.path_lines(path), seat, bronze, end, tree, True, local=True)
            if (stats["metal_loads"] != result["metal_loads"]
                    or stats["gold_credited"] + stats["iron_credited"] != result["credited"]):
                raise ValueError(f"metal receipt mismatch in {path}")
            yield dict(seed=row["seed"], seat=seat, policy=row["policy"], bronze_ms=row["bronze_ms"], end_ms=end,
                       **{k: stats[k] for k in ("towns_first", "towns_added", "towns_last", "garrison_ok",
                                                "research_ok", "metal_tech_ok", "improve_ok")},
                       **{k: result[k] for k in COUNTS if k not in ("fills", "ordered", "repeat_ms",
                                                                     "linked_off", "linked_combat")})


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument("--group", nargs="+", type=Path, action="append",
                        help="passive observation followed by trials from the same snapshot")
    source.add_argument("--scores", nargs=3, action="append", type=Path, metavar=("CSV", "CONTROL", "TRIAL"),
                        help="all garrison orders from Bronze at the earlier common cutoff")
    args = p.parse_args()
    rows = list(full_games(args.scores)) if args.scores else [r for folders in args.group for r in group(folders)]
    if len({(r["seed"], r["seat"], r["policy"]) for r in rows}) != len(rows):
        p.error("duplicate comparison")
    window_pairs.write(sys.stdout, rows)
