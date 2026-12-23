"""Recheck redundant Classic retreat orders with verified rosters and the paired Copper rolls."""
import argparse
from itertools import zip_longest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import copper_scores as audit
import retreats
import worker_orders

POLICIES = ("attending", "precise", "closeby", "remember")
COURSES = ("course", "holdcourse")


def check_passive(base, changed):
    """A militia notice may be printed outside the ordinary turn, in a hit callback."""
    def trace(g):
        for line in audit.extension_rows.events(g.path):
            if any(f" p{g.seat} {ctx} next.print classic_lua militia.keep " in line for ctx in ("next", "-")):
                continue
            yield line
    if ((base.path/"ticks").read_bytes() != (changed.path/"ticks").read_bytes()
            or any(a != b for a, b in zip_longest(trace(base), trace(changed)))):
        raise ValueError(f"retreat observer changed play at {changed.path}")


def verify_counts(policy, record):
    counts = {k: int(record[k]) for k in ("n", "moving", "close", "same", "kept")}
    if (not 0 <= counts["same"] <= counts["close"] <= counts["moving"] <= counts["n"]
            or not 0 < counts["kept"] <= counts["moving"]):
        raise ValueError("inconsistent withdrawal counts")
    expected = {"precise": counts["same"], "closeby": counts["close"], "remember": counts["kept"]}
    if policy in COURSES:
        turns = int(record["turns"])
        if not 0 <= turns <= counts["kept"] or (policy == "course" and turns != counts["kept"]):
            raise ValueError("inconsistent return count")
        return
    if expected.get(policy) != counts["kept"]:
        raise ValueError("wrong withdrawal rule")


def pressure(report, start, end):
    """Count admitted militia selections, including workers who survived."""
    total = same = redirected = back = groups = 0
    for event in report["evacuations"]:
        if not start <= event["ms"] <= end or event["result"] != "ok":
            continue
        if not event.get("identified") or len(set(event["workers"])) != event["pulled"]:
            raise ValueError("unknown or duplicate citizens on a retreat")
        if not (0 <= len(event["turnbacks"]) <= event["redirected"]
                <= event["pulled"] - event["same_destination"] <= event["pulled"]):
            raise ValueError("invalid retreat history")
        groups += 1
        total += event["pulled"]
        same += event["same_destination"]
        redirected += event["redirected"]
        back += len(event["turnbacks"])
    return dict(orders=groups, selections=total, repeated=same, redirected=redirected, turnbacks=back)


def preceding(histories, selected, first, requested):
    """Did each worker's last admitted order actually ask for this tile?"""
    same = different = other = 0
    for worker in selected:
        orders = histories[worker]["orders"]
        last = next((o for o in reversed(orders) if o["ms"] < first), None)
        if (not last or not last.get("withdrawal") or last["action"] != "move"
                or first - last["ms"] >= worker_orders.REPEAT_MS):
            other += 1
        elif (last["a"], last["b"]) == requested:
            same += 1
        else:
            different += 1
    return dict(prior_same=same, prior_different=different, prior_other=other)


def returning(orders, first, requested):
    """Check the last two distinct accepted withdrawals against the new group goal."""
    last = None
    recent = first
    for order in reversed(orders):
        if order["ms"] >= first:
            continue
        if not order.get("withdrawal") or recent-order["ms"] >= worker_orders.REPEAT_MS:
            break
        pos = order["a"], order["b"]
        if last is None:
            last = pos
        elif last != pos:
            return pos == requested and sum((a-b)**2 for a, b in zip(last, pos, strict=True)) > 144
        recent = order["ms"]
    return False


def origin(game, selected, first, requested):
    def prefix():
        for line in audit.LOG.path_lines(game.path/"game.log"):
            if line.startswith("EE-AI "):
                if int(line.split(" ", 2)[1]) > first:
                    break
                yield line
    report = worker_orders.order_summary(prefix(), game.seat, history_for=selected)
    data = preceding(report["histories"], selected, first, requested)
    if game.arm in COURSES:
        data["prior_return"] = sum(returning(report["histories"][w]["orders"], first, requested)
                                   for w in selected)
    return data


def matched(base, changed, row, unchanged):
    """Follow the first workers personally. All other town metrics cover the entire seat."""
    end = row["sample_ms"]
    policy = changed.arm.removeprefix("iron")
    report, notices, loads = retreats.observe(changed.path, changed.seat, end)
    if policy == "attending" or not row.get("order_ms"):
        check_passive(base, changed)
    if (row.get("order_ms") and any(row.get(k) is not None and row[k] < row["order_ms"]
                                    for k in ("opponent_ms", "tick_ms"))):
        raise ValueError("simulation diverged before the first changed retreat")
    for _, notice in notices:
        verify_counts(policy, notice)
    if not notices:
        if row.get("order_ms") and row["order_ms"] <= end:
            raise ValueError("no skipped retreat before the first changed order")
        return {}
    first, details = notices[0]
    if row.get("order_ms") != first:
        raise ValueError("first omission and order disagree")
    control, control_loads = unchanged
    selected = retreats.cohort(control, report, first, details)
    stop = min(first+120_000, end)
    out = dict(first_ms=first, elapsed_ms=stop-first, original_group=int(details["n"]), x=int(details["x"]),
               y=int(details["y"]), retained=len(selected), workers="/".join(map(str, sorted(selected))),
               groups=len(notices), total_retained=sum(int(n["kept"]) for _, n in notices))
    out.update(origin(changed, selected, first, (out["x"], out["y"])))
    if policy in COURSES:
        out.update(first_turns=int(details["turns"]), total_turns=sum(int(n["turns"]) for _, n in notices))
    for name, events, receipts in (("before_", control, control_loads), ("after_", report, loads)):
        values = retreats.follow(events, receipts, selected, first, stop)
        values.update(pressure(events, first, end))
        out.update({name+key: v for key, v in values.items()})
    return out


def score(root, seed, offsets, arms, iron):
    if any(i not in (0, 1, 5, 10) for i in offsets):
        raise ValueError("unrecognized Copper offset")
    prefix = "iron" if iron else ""
    reference = "ironqueue" if iron else "home"
    first = ("units.lua",) if iron else ()
    seen = {}
    groups = [(reference, first)] + [(prefix+a, (*first, "militia.lua")) for a in arms]
    runs = [audit.load(root, seed, a, modules, i, seen, keep_openings=True)
            for a, modules in groups for i in offsets]
    if any(g.seat != 1+seed%4//2 or g.seconds != 9000 for g in runs):
        raise ValueError("unexpected seat or duration")
    rows = list(audit.score(runs, training=True, versus=reference))
    base, previous, witnesses = {}, {}, []
    for g, r in zip(runs, rows, strict=True):
        if g.arm == reference:
            base[g.offset] = g
            data, changes, receipts = retreats.observe(g.path, g.seat, r["sample_ms"])
            if changes:
                raise ValueError("control omitted workers")
            previous[g.offset] = data, receipts
        else:
            info = matched(base[g.offset], g, r, previous[g.offset])
            if info:
                witnesses.append({k: r[k] for k in ("seed", "seat", "policy", "offset", "sample_ms")} | info)
    return rows, witnesses


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("cases", nargs="+", help="seed or seed,offset")
    p.add_argument("--arms", nargs="+", choices=POLICIES+COURSES, default=POLICIES)
    p.add_argument("--iron", action="store_true")
    args = p.parse_args()
    if (len(set(args.arms)) != len(args.arms) or
            len({int(case.split(",")[0]) for case in args.cases}) != len(args.cases)):
        p.error("repeated policy or seed")
    results, traces = [], []
    for case in args.cases:
        n, _, offset = case.partition(",")
        offsets = list(map(int, offset.split(","))) if offset else [0, 1, 5, 10]
        if len(set(offsets)) != len(offsets):
            p.error("repeated offset")
        paired, detail = score(args.root, int(n), offsets, args.arms, args.iron)
        results.extend(paired)
        traces.extend(detail)
    args.output.mkdir(parents=True, exist_ok=True)
    panel.write(args.output/"games.csv", results)
    panel.write(args.output/"workers.csv", traces, ["seed", "seat", "policy", "offset", "sample_ms"])
