"""Check formation of new towns, repair orders and military spending under pressure."""
import argparse
from collections import Counter
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import training_receipt
import copper_confirm as confirm
import playtest_pressure as pressure

panel = confirm.panel
audit = panel.audit
MODULES = {"settled": ("army.lua",), "sitecase": ("army.lua",), "loneaid": ("army.lua",),
           "foreman": ("build.lua", "civ.lua"), "rearm": ("units.lua",), "pace": ("units.lua",),
           "outaid": ("army.lua",), "oneguard": ("units.lua",),
           "postcare": ("militia.lua", "army.lua"), "postgoal": ("army.lua",)}
MESSAGES = {"settled": ("aid.site",), "sitecase": ("aid.site",), "foreman": ("repair.held",),
            "loneaid": ("aid.skipped",), "outaid": ("aid.skipped",),
            "oneguard": ("guard.budget", "guard.soldier"), "rearm": ("guard.rearm",), "pace": ("guard.rearm",),
            "postcare": ("aid.empty",), "postgoal": ("aid.empty",)}
AFTER_GUARD = ("standpay", "drypay", "faithpay")
MODULES["bridge"] = MODULES["pace"]
MESSAGES["bridge"] = MESSAGES["pace"]
for variant in AFTER_GUARD:
    MODULES[variant] = ("units.lua",)
    MESSAGES[variant] = ("reserve.defer",)


def refill(d, old, paid, late=None):
    """Reconstruct a single purchase from charged amounts and pre-purchase balances."""
    amounts = [audit.LOG.five(d[k]) for k in ("rates", "stock", "goal")]
    if any(len(vec) != 5 or min(vec) < 0 for vec in amounts):
        raise ValueError("invalid refill inputs")
    rate, stock, goal = amounts
    lag = max((min(5000, (g-s)*1000//r) if r else 5000
               for r, s, g in zip(rate, stock, goal) if g > s), default=0)
    if int(d["delay"]) != lag or not any(g > s+2*r for r, s, g in zip(rate, stock, goal)):
        raise ValueError("unexpected age delay")
    draws = False
    current = list(late) if late is not None else None
    for i, (r, s, g, a, b) in enumerate(zip(rate, stock, goal, old, paid, strict=True)):
        cost = b - a
        if not 0 <= cost <= s:
            raise ValueError("unaffordable replacement")
        if cost and g > s-cost:
            draws = True
            if (g-s+cost)*1000 > (lag-1000)*r:
                if current is None or current[i]+cost > r:
                    raise ValueError("spending the last window")
                current[i] += cost
    if not draws:
        raise ValueError("purchase did not require a reserve exception")
    if current is not None and current != list(audit.LOG.five(d["late"])):
        raise ValueError("incorrect charge to the scarce resource")
    return current


def decisions(lines, seat, arm, names):
    """Match the guard allowance to accepted orders, and reassignments to a prior build."""
    spent, limits, late = Counter(), {}, {}
    previous = {}
    labels = tuple("classic_lua "+s+" " for s in MESSAGES[arm])
    for line in lines:
        if "next.cmd " not in line and not any(msg in line for msg in labels):
            continue
        event = pressure.EVENT.match(line)
        if not event:
            continue
        ms, verb, msg = int(event[1]), event[4], event[5]
        if verb == "next.cmd" and int(event[2]) == seat:
            d = audit.LOG.kv(msg)
            if d["result"] == "ok":
                op = msg.split()[0]
                if op in ("build", "repair") and d["n"] == "1":
                    previous[d["first"]] = (ms, d["b"] if op == "build" else d["a"])
                if op == "train":
                    spent[(ms, d["a"])] += training_receipt.accepted(d["n"], d["b"])
            continue
        if verb != "next.print" or not msg.startswith(labels):
            continue
        if int(event[2]) != seat:
            raise ValueError("unexpected decision by the other seat")
        d = audit.LOG.kv(msg.split(" |")[0])
        label = msg.split()[1]
        if label == "aid.site":
            if min(int(d[k]) for k in ("town", "sites", "others")) <= 0:
                raise ValueError(f"cannot omit this town at {ms}")
            if arm == "sitecase" and ms < 6042572:
                raise ValueError("premature intervention")
        elif label == "aid.skipped":
            if int(d["town"]) <= 0 or (int(d["group"]) > 0) != (int(d["count"]) > 0):
                raise ValueError(f"inconsistent aid order at {ms}")
        elif label == "aid.empty":
            if int(d["town"]) <= 0 or min(int(d[k]) for k in ("x", "y")) < 0:
                raise ValueError(f"invalid foundation at {ms}")
        elif label == "reserve.defer":
            if d["missing"] not in ("iron", "gold") or int(d["n"]) <= 0:
                raise ValueError(f"invalid deferral at {ms}")
            if arm == "faithpay" and d["class"] not in ("priest", "prophet", "emissary"):
                raise ValueError(f"unexpected deferral at {ms}")
        elif label == "repair.held":
            if previous.get(d["worker"]) != (ms, d["site"]):
                raise ValueError(f"expected a successful earlier order for {d} at {ms}")
        else:
            n = d["to"]
            if int(d["start"]) < 16 or int(d["ready"])*2 >= int(d["start"]):
                raise ValueError(f"guard above threshold at {ms}")
            if label == "guard.rearm":
                since = int(d["since"])
                count = spent[ms, d["tech"]]
                if not 0 < since < ms or int(n) < 4 or count <= 0 or names[d["tech"]] != d["class"]:
                    raise ValueError(f"unmatched replacement at {ms}")
                spent[ms, d["tech"]] -= 1
                credit = audit.LOG.five(d["credit"])
                paid = audit.LOG.five(d["paid"])
                old = limits.get((n, since), [0]*5)
                if (len(credit) != 5 or len(paid) != 5 or list(paid) == list(old)
                        or not all(p <= q <= c for p, q, c in zip(old, paid, credit, strict=True))):
                    raise ValueError(f"over budget at {ms}")
                if arm == "pace":
                    refill(d, old, paid)
                elif arm == "bridge":
                    late[n, since] = refill(d, old, paid, late.get((n, since), [0]*5))
                limits[n, since] = paid
            elif label == "guard.budget":
                left = audit.LOG.five(d["limit"])
                if n in limits or len(left) != 5 or min(left) < 0:
                    raise ValueError(f"invalid or repeated limit at {ms}")
                limits[n] = left
            else:
                tech = d["tech"]
                if names[tech] != d["class"] or spent[ms, tech] <= 0:
                    raise ValueError(f"unmatched defender at {ms}")
                spent[ms, tech] -= 1
                left = audit.LOG.five(d["left"])
                if n not in limits or left == limits[n] or not all(
                        0 <= x <= y for x, y in zip(left, limits[n], strict=True)):
                    raise ValueError(f"invalid spending at {ms}")
                limits[n] = left
        yield dict(ms=ms, label=label) | d


def package_changes(original, trial, seat, first):
    """A canceled aid package with no troops changes the army report but can leave every order intact."""
    notice = f" p{seat} next next.print classic_lua aid.empty "
    report = re.compile(rf"(EE-AI (\d+) p{seat} next next\.print classic_lua army "
                        r"groups=\d+ units=0 slots=\d+ packages=)(\d+)( .*)")
    count = 0
    for a, b in zip(original, (row for row in trial if notice not in row), strict=True):
        if a == b:
            continue
        left, right = report.fullmatch(a.rstrip("\n")), report.fullmatch(b.rstrip("\n"))
        if (not left or not right or int(left[2]) < first or left[1] != right[1]
                or left[4] != right[4] or int(right[3]) >= int(left[3])):
            raise ValueError(f"unexpected event change: {a!r} to {b!r}")
        count += 1
    return count


def score(root, seeds, arm, offsets, seconds=9000, seat=None):
    costs = confirm.battles.exchange.prices()
    ships = confirm.battles.classes(confirm.battles.exchange.TREE.with_name("dbobjects.csv"))
    records = dict(games=[], events=[], orders=[], aid=[], saving=[])
    names = pressure.priority.units()
    ref = "oneguard" if arm in AFTER_GUARD else "home"
    for seed in seeds:
        variants = {ref: (root, MODULES.get(ref, ())), arm: (root, MODULES[arm])}
        groups, _ = confirm.opening.load_openings(seed, variants, offsets)
        for offset in offsets:
            a, b = groups[ref][offset], groups[arm][offset]
            if a.seconds != seconds or b.seconds != seconds or (seat and a.seat != seat):
                raise ValueError("wrong player or duration")
            end = min(max(g.game[2][g.seat]) for g in (a, b))
            reference = a.game[2][a.seat][end]["ms"]
            for g in (a, b):
                lines = list(audit.LOG.path_lines(g.path/"game.log"))
                key = dict(seed=seed, seat=g.seat, policy=g.arm, offset=offset)
                events = list(decisions(lines, g.seat, arm, names))
                if g is a and events:
                    raise ValueError("experimental diagnostics on the baseline")
                first = events[0]["ms"] if events else None
                before = first if first is not None else reference
                if arm in ("oneguard", "rearm", "pace", "bridge", "loneaid", "outaid", "postcare", "postgoal", *AFTER_GUARD):
                    if a.roll_ms != b.roll_ms or a.draws != b.draws or (
                            first is not None and (not g.roll_ms or first < g.roll_ms)):
                        raise ValueError("guard trial changed the opening")
                delta = audit.compare(g, a, earliest=before) if g is b else {}
                if g is b and delta["order_ms"] is None and events and arm in ("postcare", "postgoal"):
                    if (g.path/"ticks").read_bytes() != (a.path/"ticks").read_bytes():
                        raise ValueError("ticks changed without an order")
                    delta["empty_reports"] = package_changes(audit.extension_rows.events(a.path),
                                                             audit.extension_rows.events(g.path),
                                                             g.seat, first)
                elif g is b and delta["order_ms"] is None:
                    audit.check_replay(g, a.path, observation=MESSAGES[arm])
                if g is b and delta["order_ms"] is not None and not events:
                    raise ValueError("changed without a decision")
                pos = audit.position(g, end)
                if arm in ("rearm", "pace", "bridge") and first is not None and (
                        not pos["bronze_ms"] or first < pos["bronze_ms"]):
                    raise ValueError("replacements started before Bronze")
                if pos["sample_ms"] != reference:
                    raise ValueError("unequal cutoffs")
                records["events"].extend(key | e for e in events)
                row = pos | confirm.military(lines, pos, costs, ships) | delta
                row.update(first_ms=first, receipts=len(events), active=sum(e["ms"] < reference for e in events))
                for label, items in [("orders", pressure.construction_orders(lines, g.seat)),
                                     ("aid", pressure.aid(lines, g.seat)),
                                     ("saving", pressure.training_gaps(lines, g.seat, names))]:
                    start = "start_ms" if label == "saving" else "ms"
                    count = 0
                    for event in items:
                        records[label].append(key | event)
                        count += event[start] < reference
                    row[label+"_to_sample"] = count
                records["games"].append(row)
    return records


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("policy", choices=MODULES)
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0])
    parser.add_argument("--seconds", type=int, default=9000)
    parser.add_argument("--seat", type=int, choices=(1, 2))
    args = parser.parse_args()
    result = score(args.root, args.seeds, args.policy, args.offsets, args.seconds, args.seat)
    args.out.mkdir(exist_ok=True, parents=True)
    for name, rows in result.items():
        panel.write(args.out/(name+".csv"), rows, ["seed", "seat", "policy", "offset"])
    games = result["games"]
    with (args.out/"plan").open("w") as stream:
        base = "oneguard" if args.policy in AFTER_GUARD else "home"
        for case in confirm.opening.unfinished(games, False, reference=base):
            print(*case, file=stream)
    print(len(games)//2, "pairs,", sum(bool(r["active"]) for r in games), "active,",
          sum(r.get("order_ms") is not None for r in games), "changed")
