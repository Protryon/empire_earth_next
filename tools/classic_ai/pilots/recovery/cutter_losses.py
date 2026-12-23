"""Trace gathering orders after losses, then follow the first cutter considered at each choice."""
import argparse
from bisect import bisect_left
from collections import Counter, defaultdict
import csv
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import copper
import crew_losses
import game_log
import metal_crews
import sim_oracle
import territory_rows
import tree_choices
import worker_orders


def destinations(lines, seat, start=2_700_000):
    """Report victims selected by their last gathering order before contact or withdrawal.

    Deliveries count all resources after that order until contact. A gather
    order doesn't imply that the worker reached the site or was still working
    there when attacked. This counts deaths, not all assignments to a site.
    """
    drops = defaultdict(list)

    def observed():
        for line in lines:
            if " deposit " in line:
                event = worker_orders.EVENT.match(line)
                if event and int(event[2]) == seat:
                    d = game_log.kv(event[5].partition(" | ")[0])
                    drops[int(d["unit"])].append((int(event[1]), int(d["amount"])))
            yield line

    report = worker_orders.order_summary(observed(), seat, per_death=True)
    deaths = defaultdict(list)
    for row in sorted(report.get("casualties", ()), key=lambda r: r["ms"]):
        order = row["before_recall"] or row["before_contact"] or {}
        if order.get("action") != "gather" or "x" not in row:
            continue
        target, t = order["a"], order["ms"]
        previous = deaths[target]
        recent = bisect_left(previous, t) - bisect_left(previous, t - 180_000)
        previous.append(row["ms"])
        if t < start:
            continue
        contact = row["contact_ms"] or row["ms"]
        value = sum(n for ms, n in drops[row["worker"]] if t < ms < contact and n > 0)
        yield target, recent, value, row["d"], contact - t


def summarize(rows):
    by_target = defaultdict(Counter)
    for target, recent, paid, distance, delay in rows:
        c = by_target[target]
        c["deaths"] += 1
        c["deposited"] += paid
        c["home"] += distance <= 12
        c["far"] += distance >= 25
        for key, minimum in (("repeat", 1), ("three", 3)):
            if recent >= minimum:
                c[key] += 1
                c[key + "_unpaid"] += paid == 0
                c[key + "_deposited"] += paid
                c[key + "_within_minute"] += delay <= 60_000
    return by_target


def controls(directory):
    for f in sorted(directory.iterdir()):
        if not f.name.isdecimal() or not f.is_dir():
            continue
        for seat in (1, 2):
            groups = summarize(destinations(game_log.path_lines(f / "game.log"), seat))
            total = sum(groups.values(), Counter())
            biggest = max(groups, key=lambda key: (groups[key]["repeat"], groups[key]["deaths"], -key),
                          default=None)
            counts = groups[biggest] if biggest else Counter()
            fields = ("deaths", "deposited", "home", "far", "repeat", "repeat_unpaid", "repeat_deposited",
                      "repeat_within_minute", "three", "three_unpaid", "three_deposited", "three_within_minute")
            yield dict(seed=int(f.name), seat=seat, **{k: total[k] for k in fields},
                       top_target=biggest, top_deaths=counts["deaths"], top_repeat=counts["repeat"],
                       top_deposited=counts["deposited"])


def decisions(lines, seat, end):
    """Require a single named first worker and the following command receipt at the same time."""
    pending = None
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if verb == "next.print" and body.startswith("classic_lua cutters.offer "):
            if pending:
                raise ValueError("another choice before the worker received an order")
            d = game_log.kv(body)
            pending = ms, int(d["worker"]), int(d["tree"]), int(d["dest"])
            if pending[2] <= 0 or pending[3] < 0 or pending[2] == pending[3]:
                raise ValueError(f"invalid tree choice at {ms}")
        elif pending and verb == "next.cmd":
            t, worker, old, new = pending
            d = game_log.kv(body)
            if (t != ms or not body.startswith("gather ") or int(d["first"]) != worker
                    or d["n"] != "1" or int(d["a"]) not in (old, new) or int(d["a"]) <= 0):
                raise ValueError(f"order disagrees with the choice at {ms}")
            yield t, worker, old, new, d["result"] == "ok", int(d["a"])
            pending = None
    if pending:
        raise ValueError("missing command receipt")


def warnings(lines, seat, end):
    """Compare the reported tree warnings with the same losses excluding removals off the map.

    Keep actual later orders and losses fixed. A different choice could change
    them, so this checks which orders relied on a warning, not their effect.
    """
    off_map, last, until, reported = {}, {}, {}, {}
    counts = dict(removals=0, off_map=0, off_map_enemy=0, cutter_losses=0, off_map_cutters=0,
                  warnings=0, extended_by_removal=0, redirects=0, without_combat_pair=0)

    def observed():
        for line in lines:
            if "death unit=citizen " in line and (match := game_log.CITIZEN_DEATH.match(line)):
                if int(match[2]) == seat and int(match[1]) <= end:
                    worker = int(game_log.kv(line)["id"])
                    off_map[worker] = game_log.off_map_citizen(line)
                    counts["removals"] += 1
                    counts["off_map"] += off_map[worker]
                    counts["off_map_enemy"] += off_map[worker] and int(match[3]) == 3 - seat
            elif "cutters.loss " in line and (event := worker_orders.EVENT.match(line)):
                ms = int(event[1])
                if (int(event[2]) == seat and ms <= end and event[4] == "next.print"
                        and event[5].startswith("classic_lua cutters.loss ")):
                    data = game_log.kv(event[5])
                    worker, tree, deadline = (int(data[k]) for k in ("worker", "tree", "until_ms"))
                    if worker not in off_map:
                        raise ValueError(f"no matching removal for cutter {worker} at {ms}")
                    removed = off_map.pop(worker)
                    counts["cutter_losses"] += 1
                    counts["off_map_cutters"] += removed
                    if not removed:
                        if tree in last and ms - last[tree] <= 90_000:
                            until[tree] = ms + 120_000
                        last[tree] = ms
                    if deadline > max(ms, reported.get(tree, 0)):
                        counts["warnings"] += 1
                        counts["extended_by_removal"] += deadline > until.get(tree, 0)
                    reported[tree] = deadline
            yield line

    for t, _, tree, _, ok, dest in decisions(observed(), seat, end):
        if ok and dest != tree:
            if t >= reported.get(tree, 0):
                raise ValueError(f"no active warning for tree {tree} at {t}")
            counts["redirects"] += 1
            counts["without_combat_pair"] += t >= until.get(tree, 0)
    return counts


def warning_rows(folders):
    for folder in folders:
        report = copper.read_result(folder)
        seed = report["setup"]["seed"]
        if int(folder.name) != seed:
            raise ValueError(f"wrong seed in {folder}")
        for seat in (1, 2):
            row = warnings(game_log.path_lines(folder / "game.log"), seat, report["game_ms"])
            yield dict(seed=seed, seat=seat, **row)


def read(folder, seat, end):
    log = folder / "game.log"
    choices = list(decisions(game_log.path_lines(log), seat, end))
    accepted = [r for r in choices if r[4] and r[3] > 0]
    orders = [(t, worker, target, target, True) for t, worker, _, _, _, target in accepted]
    first = next(iter(orders), None)
    out = dict(offers=len(choices), no_alternative=sum(r[3] == 0 for r in choices),
               refused=sum(not r[4] for r in choices), accepted=len(orders),
               changed=sum(r[2] != r[5] for r in accepted), first_ms=first[0] if first else None,
               first_worker=first[1] if first else None, first_target=first[2] if first else None)
    for minutes in (2, 5):
        out.update(tree_choices.follow_cutters(game_log.path_lines(log), seat, end, orders,
                                               bypass=False, minutes=minutes))
    return out


def first_batch(before, after):
    """Select the same workers named on the first orders that could change."""
    changed = next((r[0] for r in after if r[4] and r[3] > 0 and r[2] != r[5]), None)
    if changed is None:
        if before != after:
            raise ValueError("different choices without a new destination")
        return None, [], []
    a, b = [[r for r in history if r[0] <= changed] for history in (before, after)]
    if [r[:5] for r in a] != [r[:5] for r in b]:
        raise ValueError("different offers before the first redirection")
    if any(r[5] != r[2] for r in a):
        raise ValueError("observation redirected a worker")
    indices = [i for i, r in enumerate(b) if r[0] == changed and r[4] and r[2] != r[5]]
    if len({b[i][1] for i in indices}) != len(indices):
        raise ValueError("worker received two different orders at the first change")
    return changed, [a[i] for i in indices], [b[i] for i in indices]


def check_dispatch(before, after, seat, end, old, new, at):
    """Check both players' command histories up to the first changed receipt.

    An accepted gather order can take until the second 15-step checksum
    sample to affect the world. Check the actual order rather than inferring
    it from the sample time.
    """
    def commands(lines):
        for line in lines:
            if " next.cmd " in line and (m := worker_orders.EVENT.match(line)) and int(m[1]) <= end:
                yield int(m[1]), int(m[2]), m[5]

    first = next(((a, b) for a, b in zip_longest(commands(before), commands(after)) if a != b), None)
    if not old:
        if first or at is not None:
            raise ValueError("changed orders or checksums without redirection")
        return
    if not first or None in first or at is None:
        raise ValueError("missing order or checksum change")
    (ms, player, body), other = first
    if ((ms, player) != (old[0][0], seat) or not 0 <= at - ms < 2000
            or not body.startswith("gather ") or int(game_log.kv(body)["first"]) != old[0][1]
            or other != (ms, player, body.replace(f" a={old[0][5]} ", f" a={new[0][5]} ", 1))):
        raise ValueError(f"unexpected first command difference at {ms}, checksum at {at}")


def paired(watch, trial):
    """Keep full five-minute windows and allow shorter replays of a verified save."""
    a, seed, start, end = arrivals.source(watch)
    b, n, first, until = arrivals.source(trial)
    if (n, first) != (seed, start) or any(a[k] != b[k] for k in ("source", "checkpoint", "candidate_seat")):
        raise ValueError(f"mismatched checkpoints on {seed}")
    seat, end = a["candidate_seat"], min(end, until)
    baseline = territory_rows.control_folder(a)
    check = (watch / "ticks").read_bytes()
    ticks, changed = [sim_oracle.tick_lines(f / "ticks") for f in (watch, trial)]
    if (not (baseline / "ticks").read_bytes().startswith(check)
            or any(not rows or int(rows[-1][1]["ms"]) < end for rows in (ticks, changed))):
        raise ValueError(f"incomplete or changed observation on {seed}")
    events = [list(decisions(game_log.path_lines(f / "game.log"), seat, end)) for f in (watch, trial)]
    ms, old, new = first_batch(*events)
    delta = sim_oracle.first_tick_difference(ticks, changed)
    at = int(changed[delta[0]][1]["ms"]) if delta and delta[2] == "differs" else None
    check_dispatch(game_log.path_lines(watch / "game.log"), game_log.path_lines(trial / "game.log"),
                   seat, end, old, new, at)
    for tag, path, batch in (("observed", watch, old), ("redirected", trial, new)):
        orders = [(t, worker, tree, dest, True) for t, worker, tree, dest, _, _ in batch]
        row = dict(seed=seed, seat=seat, policy=tag, through_ms=end, first_order_ms=ms,
                   first_changed_tick_ms=at, workers=len(batch))
        for minutes in (2, 5):
            row.update(tree_choices.follow_cutters(game_log.path_lines(path / "game.log"), seat, end, orders,
                                                   bypass=tag == "observed", minutes=minutes))
        yield row


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    source = ap.add_mutually_exclusive_group(required=True)
    source.add_argument("--controls", metavar="FOLDER", type=Path)
    source.add_argument("--warnings", nargs="+", type=Path, metavar="GAME",
                        help="audit off-map removals and tree choices in complete two-seat games")
    source.add_argument("--trial", nargs=2, action="append", metavar=("LABEL", "FOLDER"))
    source.add_argument("--scores", nargs=3, action="append", type=Path, metavar=("CSV", "CONTROL", "TRIAL"))
    source.add_argument("--pair", nargs=2, action="append", type=Path, metavar=("WATCH", "TRIAL"))
    args = ap.parse_args()
    if args.controls:
        data = list(controls(args.controls))
    elif args.warnings:
        data = list(warning_rows(args.warnings))
        if len({(r["seed"], r["seat"]) for r in data}) != len(data):
            ap.error("duplicate seed")
    elif args.scores:
        data = list(crew_losses.paired_rows(args.scores, reader=read))
    elif args.pair:
        data = [row for watch, trial in args.pair for row in paired(watch, trial)]
        if len({(row["seed"], row["seat"], row["policy"]) for row in data}) != len(data):
            ap.error("duplicate worker comparison")
    else:
        data = list(crew_losses.rows(args.trial, True, reader=read))
    if not data:
        ap.error("no games")
    writer = csv.DictWriter(sys.stdout, data[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(data)
