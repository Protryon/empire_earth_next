"""Follow the first gathering job kept after a retreat or a repeated tree order."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_returners as returns

panel = returns.panel
log = returns.food.LOG
KEYS = ("seed", "seat", "offset", "sample_ms")


def offers(lines, seat, start, stop, *, tree=False):
    label = "return.tree" if tree else "return.job"
    prefix = f" p{seat} next next.print classic_lua {label} "
    for line in lines:
        if prefix not in line:
            continue
        when = int(line.split()[1])
        if when > stop:
            break
        d = log.kv(line)
        age = int(d["since"])
        if not (start <= when and 0 <= age < returns.WINDOW and int(d["have"]) > int(d["want"])+1):
            raise ValueError("unexpected transfer")
        prior = (dict(resource="wood", repeated_ms=when-age, tree=int(d["tree"])) if tree
                 else dict(resource=d["resource"], withdrawn=when-age))
        yield dict(ms=when, worker=int(d["worker"]), **prior, have=int(d["have"]), want=int(d["want"]))


def follow(lines, record, case):
    at, worker = case["ms"], case["worker"]
    seat, cutoff = int(record["seat"]), int(record["sample_ms"])
    if not at <= cutoff:
        raise ValueError("late intervention")
    end = min(at+returns.FOLLOW, cutoff)
    history = returns.orders.order_summary(lines, seat, history_for={worker}, include_evacuations=True)
    orders = history["histories"][worker]["orders"]
    before = [o for o in orders if o["ms"] < at]
    if "repeated_ms" in case:
        start = case["repeated_ms"]
        if (len(before) < 2 or before[-1]["ms"] != start or before[-2]["ms"] != start
                or before[-2]["action"] != "stop" or before[-1]["action"] != "gather"
                or before[-1]["a"] != case["tree"]):
            raise ValueError("missing the cutter's previous stop and accepted tree order")
    else:
        start = case["withdrawn"]
        selected = [o for o in before if o.get("withdrawal") == "militia"]
        if not selected or selected[-1]["ms"] != start:
            raise ValueError("did not withdraw this worker")
    job = before[-1]
    events = [o for o in orders if at <= o["ms"] <= end]
    stops = [o for o in events if o["action"] == "stop"]
    again = [o for o in events if o.get("withdrawal")]
    jobs = [o for o in events if o["ms"] == at and o["action"] == "gather"]
    old = job["a"] if job["action"] == "gather" else None
    deaths = list(returns.losses.victims.deaths(lines, seat, end))
    killed = next((t for t, uid, *_ in deaths if int(uid) == worker), None)
    receipts = []
    counters = Counter()
    for line in lines:
        if " - deposit " not in line:
            continue
        event = returns.orders.EVENT.match(line)
        if not event or int(event[2]) != seat or event[4] != "deposit":
            continue
        ms = int(event[1])
        if not start < ms <= end:
            continue
        d = log.kv(line)
        credit, resource = int(d["amount"]), int(d["res"])
        if ms > at:
            counters[resource] += credit
        if int(d["unit"]) == worker and credit > 0:
            receipts.append((ms, credit, resource))
    prior = sum(n for ms, n, _ in receipts if ms <= at)
    loads = [(ms-at, n, r) for ms, n, r in receipts if ms > at]
    return dict(policy=record["policy"], window_ms=end-at, prior_action=job["action"], target=old,
                prior_credit=prior, stop_at=sum(o["ms"] == at for o in stops),
                reassigned=jobs[0]["a"] if jobs else None, same_target=int(bool(jobs and old == jobs[0]["a"])),
                first_return_ms=loads[0][0] if loads else None, first_kind=loads[0][2] if loads else None,
                worker_2m=sum(n for dt, n, _ in loads if dt <= returns.WINDOW),
                worker_5m=sum(n for _, n, _ in loads), killed_ms=None if killed is None else killed-at,
                stops=len(stops), more_recalls=len(again), deaths=sum(at < ms for ms, *_ in deaths),
                delivered=sum(counters.values()), food=counters[2], wood=counters[3],
                stone=counters[4], gold=counters[5], iron=counters[6])


def paired(bank, rows, trial, base="home", second=None):
    def key(r):
        return tuple(int(r[k]) for k in KEYS)
    def read(r):
        return list(log.path_lines(panel.folder_for(bank, r, second)/"game.log"))
    prior = {key(r): r for r in rows if r["policy"] == base}
    for row in rows:
        if row["policy"] != trial:
            continue
        normal = prior.pop(key(row))
        if normal["roll_ms"] != row["roll_ms"] or normal["draws"] != row["draws"]:
            raise ValueError("different random draws")
        seat, end = int(row["seat"]), int(row["sample_ms"])
        changed = int(row["order_ms"] or 0)
        trace = read(row)
        choices = list(offers(trace, seat, int(row["roll_ms"] or 0), end, tree=trial == "repeatwood"))
        if trial == "resumemine" and any(c["resource"] not in ("iron", "gold") or c["want"] <= 0 for c in choices):
            raise ValueError("protected a worker on the wrong resource")
        if not choices:
            if 0 < changed <= end:
                raise ValueError("order changed without a skipped stop")
            continue
        first = choices[0]
        if (first["ms"] != changed or not row["original"].startswith("stop ")
                or f" first={first['worker']} " not in row["original"] or " result=ok " not in row["original"]
                or any(row[k] and int(row[k]) < changed for k in ("opponent_ms", "tick_ms"))):
            raise ValueError(f"wrong first command on {key(row)}")
        a, b = follow(read(normal), normal, first), follow(trace, row, first)
        if a["stop_at"] != 1 or b["stop_at"] or any(a[k] != b[k] for k in ("prior_action", "target", "prior_credit")):
            raise ValueError("worker history differs before the first stop")
        for record in (a, b):
            yield dict(zip(KEYS, key(row), strict=True)) | first | dict(skips=len(choices)) | record
    if prior:
        raise ValueError("unpaired control game")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--trial", default="resumejob")
    parser.add_argument("--second", type=Path)
    args = parser.parse_args()
    games = panel.stats.read([args.folder/"games.csv"])
    rows = list(paired(args.bank, list(games), args.trial, second=args.second))
    panel.write(args.folder/"first.csv", rows, [*KEYS, "policy"])
