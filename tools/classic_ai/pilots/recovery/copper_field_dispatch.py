"""Match accepted plot dispatches with the worker's job at first contact in a verified replay."""
import argparse
from collections import Counter, defaultdict
from pathlib import Path
from types import SimpleNamespace
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as victims
import copper_panel as panel

LOG = victims.LOG
MARK = "field.dispatch"
SOURCES = ("queue", "food", "builder")
KEYS = ("seed", "seat", "offset", "policy", "sample_ms")


def dispatches(lines, seat, end):
    """Require the very next command in this seat to send that worker to that plot."""
    prefix = f" p{seat} next next."
    waiting = None
    last = -1
    for line in lines:
        if not line.startswith("EE-AI ") or prefix not in line:
            continue
        ms = int(line.split(maxsplit=2)[1])
        if ms > end:
            break
        if ms < last:
            raise ValueError("out-of-order plot trace")
        last = ms
        body = line.split(prefix, 1)[1]
        if body.startswith("print classic_lua " + MARK + " "):
            if waiting is not None:
                raise ValueError("two plot receipts for one order")
            data = LOG.kv(body)
            if data["via"] not in SOURCES:
                raise ValueError("unknown plot dispatch route")
            x, y = map(int, data["from"].split(","))
            a, b = map(int, data["at"].split(","))
            waiting = dict(ms=ms, worker=int(data["id"]), site=int(data["to"]), via=data["via"],
                           x=x, y=y, a=a, b=b, distance2=(x-a)**2+(y-b)**2, hp=int(data["hp"]),
                           enemy=int(data["enemy"]), recent=int(data["recent"]), busy=int(data["busy"]),
                           wood=int(data["w"]))
        elif waiting is not None and body.startswith("cmd "):
            data = LOG.kv(body)
            if (not body.startswith("cmd repair ") or ms != waiting["ms"] or data["n"] != "1"
                    or int(data["a"]) != waiting["site"] or int(data["first"]) != waiting["worker"]):
                raise ValueError("receipt disagrees with plot order")
            yield dict(waiting, result=data["result"])
            waiting = None
    if waiting is not None:
        raise ValueError("unmatched plot receipt")


def annotate(records, casualties):
    """A death is linked only by an accepted order on that unit and site at that instant."""
    linked = {}
    strikes, deaths = defaultdict(list), defaultdict(list)
    for loss in casualties:
        before = loss["before_recall"] or loss["before_contact"]
        if not before or before.get("action") != "repair":
            continue
        key = before["ms"], loss["worker"], before["a"]
        if key in linked or not before["ms"] < loss["contact_ms"] <= loss["ms"]:
            raise ValueError("invalid victim history")
        strikes[before["a"]].append(loss["contact_ms"])
        deaths[before["a"]].append(loss["ms"])
        linked[key] = loss
    prior = Counter()
    seen = set()
    for r in records:
        ms, worker, site = r["ms"], r["worker"], r["site"]
        loss = None
        if r["result"] == "ok":
            key = ms, worker, site
            if key in seen:
                raise ValueError("duplicate dispatch for one worker at one instant")
            seen.add(key)
            loss = linked.get(key)
        row = dict(r, prior=prior[site],
                   prior_contacts=sum(t < ms for t in strikes[site]),
                   prior_deaths=sum(t < ms for t in deaths[site]),
                   contact_ms=None, death_ms=None, at_contact=None, at_death=None, killer=None)
        if loss:
            row.update(contact_ms=loss["contact_ms"], death_ms=loss["ms"], at_contact=loss["doing"],
                       at_death=loss["now"], killer=loss["killer"])
        if r["result"] == "ok":
            prior[site] += 1
        yield row


def inspect(root, row, observer):
    seed, seat, off, end = (int(row[k]) for k in ("seed", "seat", "offset", "sample_ms"))
    def path(arm):
        return root/f"rng{arm}{off:02d}"/str(seed)
    raw, watched = path(row["policy"]), path(observer)
    run = SimpleNamespace(seat=seat, path=watched)
    panel.audit.check_replay(run, raw, observation=MARK)
    def read():
        return LOG.path_lines(watched/"game.log")
    orders = victims.worker_orders.order_summary(read(), seat, per_death=True)
    lost = [v for v in orders.get("casualties", ()) if v["ms"] <= end]
    if (len(lost) != int(row["land_combat_deaths"]) or
            [(v["ms"], str(v["worker"])) for v in lost] != [d[:2] for d in victims.deaths(read(), seat, end)]):
        raise ValueError(f"wrong set of victims on {watched}")
    identity = {k: row[k] for k in KEYS}
    records = list(annotate(dispatches(read(), seat, end), lost))
    summary = dict(identity, ticks=len((raw/"ticks").read_bytes().splitlines()), citizens_killed=len(lost))
    for source in SOURCES:
        selected = [r for r in records if r["via"] == source and r["result"] == "ok"]
        summary[source] = len(selected)
        for key, match in (
            ("enemy", lambda r: r["enemy"]),
            ("recent", lambda r: r["recent"]),
            ("busy", lambda r: r["busy"] > 0),
            ("after_loss", lambda r: r["prior_deaths"] > 0),
            ("deaths", lambda r: r["death_ms"] is not None),
            ("enemy_deaths", lambda r: r["death_ms"] is not None and r["enemy"]),
        ):
            summary[source+"_"+key] = sum(bool(match(r)) for r in selected)
    return summary, [identity | r for r in records]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--observe", nargs=2, action="append", required=True, metavar=("ARM", "WATCH"))
    parser.add_argument("--offsets", type=int, nargs="+", default=[0, 5])
    args = parser.parse_args()
    arms = dict(args.observe)
    games, trips = [], []
    coverage = Counter()
    for row in panel.stats.read([args.folder/"games.csv"]):
        name = row["policy"]
        off = int(row["offset"])
        if name in arms and off in args.offsets:
            summary, records = inspect(args.root, row, arms[name])
            coverage[int(row["seed"]), int(row["seat"]), name, off] += 1
            games.append(summary)
            trips.extend(records)
    if not coverage or any(coverage[n, s, arm, off] != 1 for n, s, _, _ in list(coverage)
                           for arm in arms for off in args.offsets):
        raise ValueError("incomplete observer coverage")
    panel.write(args.folder/"fields.csv", games)
    panel.write(args.folder/"dispatches.csv", trips, KEYS)
