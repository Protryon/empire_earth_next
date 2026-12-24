"""Check a seaborne survey against a passive replay of the Copper fishing target."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_invest as invest
import copper_growth as growth
import copper_panel as panel
import copper_scores as audit

DATA = "have want known docks active waiting free idle short wood price pending making delay".split()


def reports(lines, seat, copper, bronze):
    """The boat target is derived from known eligible local fish. Known can also include distant sites."""
    last = None
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.print classic_lua dock.demand " not in line:
            continue
        ms = int(line.split()[1])
        if not copper or ms < copper or (bronze and ms >= bronze) or (last and ms <= last):
            raise ValueError("demand outside Copper or out of order")
        last = ms
        fields = audit.LOG.kv(line)
        data = {k: int(fields[k]) for k in DATA}
        if (any(n < 0 for k, n in data.items() if k != "short") or data["want"] % 2
                or data["want"] > min(32, 2*data["known"]) or max(data["pending"], data["making"]) > 1):
            raise ValueError("inconsistent fishing demand")
        yield dict(ms=ms, **data)


def xy(value):
    x, y = value.split(",")
    return int(x), int(y)


def distance2(a, b):
    return sum((x-y)**2 for x, y in zip(xy(a), xy(b), strict=True))


def navigation(lines, seat, copper, bronze):
    """Match the printed survey to the simulator's order receipt."""
    moved = False
    last = None
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next " not in line:
            continue
        if f" p{seat} next next.cmd " in line:
            last = line
            continue
        if f" p{seat} next next.print classic_lua scout.chart " not in line:
            continue
        ms = int(line.split()[1])
        f = audit.LOG.kv(line)
        x, y = xy(f["to"])
        start = f"EE-AI {ms} p{seat} next next.cmd move n=1 a={x} b={y} "
        if (not last or not last.startswith(start) or audit.LOG.kv(last)["first"] != f["id"]
                or audit.LOG.kv(last)["result"] != f["result"]):
            raise ValueError("no corresponding move receipt")
        if (moved or not copper or ms < copper or (bronze and ms >= bronze)
                or not 0 < int(f["fog"]) <= 8 or int(f["sea"]) <= 0
                or int(f["have"]) < max(4, int(f["want"])) or distance2(f["town"], f["to"]) > 28**2
                or not 8**2 <= distance2(f["from"], f["to"]) <= 36**2):
            raise ValueError("ineligible move")
        moved = f["result"] == "ok"
        yield ms, "scout.chart", f


def summarize(data, start, end):
    within = [r for r in data if start <= r["ms"] < end]
    if not within:
        return dict(readings=0)
    def found(test):
        return next((r["ms"] for r in within if test(r)), None)
    return dict(readings=len(within), first_have=within[0]["have"], first_want=within[0]["want"],
                last_want=within[-1]["want"], peak_want=max(r["want"] for r in within),
                peak_known=max(r["known"] for r in within), last_have=within[-1]["have"],
                first_above_ms=found(lambda r: r["want"] > r["have"]),
                first_making_ms=found(lambda r: r["making"]),
                covered=sum(r["want"] <= r["have"] for r in within),
                committed=sum(bool(r["pending"] or r["making"]) for r in within))


def trace(g):
    lines = list(audit.LOG.path_lines(g.path/"game.log"))
    args = lines, g.seat, g.roll_ms, g.game[3][g.seat].get(3)
    demand = list(reports(*args))
    chart = list(navigation(*args))
    return lines, demand, chart


def measure_pair(runs, rows):
    base = runs[0]
    end = rows[0]["sample_ms"]
    observations = [trace(g) for g in runs]
    order = observations[1][2]
    if observations[0][2]:
        raise ValueError("passive survey moved")
    first = order[0][0] if order else None
    before = [[r for r in data if not first or r["ms"] < first] for _, data, _ in observations]
    if before[0] != before[1]:
        raise ValueError("different demand before the survey")
    clocks, windows = [], []
    for g, row, (lines, data, events) in zip(runs, rows, observations, strict=True):
        clock, stats = invest.measure(g, row, base, events)
        clocks.append(clock)
        row.update(stats, sent=sum(f["result"] == "ok" for _, _, f in events))
        if events:
            row.update({"chart_"+k: v for k, v in events[0][2].items()
                        if k in ("id", "from", "to", "town", "sea", "fog", "have", "want", "result")})
        key = dict(seed=g.seed, seat=g.seat, offset=g.offset, policy=g.arm)
        for start, label, marks in ((g.roll_ms, "copper", growth.MARKS), (first, "order", (5, 10))):
            if not start:
                continue
            actions = growth.history(lines, g.seat, start, end)
            for minutes in marks:
                finish = start+minutes*60_000
                if finish > end:
                    continue
                part = dict(anchor=label, begin_ms=start, minutes=minutes)
                part.update(summarize(data, start, finish))
                part.update(growth.counts(actions, finish-1))
                windows.append(key | part)
    if clocks[0] != clocks[1]:
        raise ValueError("different spending clocks")
    return windows


def channel_receipts(lines, seat):
    signals, hits = [], {}
    current = None
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} " not in line:
            continue
        _, ms, player, body = line.split(" ", 3)
        if player != f"p{seat}":
            continue
        if body.startswith("next next.print classic_lua scout.channels "):
            if current:
                raise ValueError("unmatched coast check")
            f = audit.LOG.kv(body)
            if not 0 <= int(f["possible"]) <= int(f["edge"]) <= int(f["local"]) <= int(f["all"]):
                raise ValueError("inconsistent coast sample")
            current = dict(ms=int(ms), **{k: f[k] for k in ("id", "from", "town", "sea", "island", "have",
                                                          "want", "all", "local", "edge", "possible")})
        elif current and body.startswith("next next.cmd "):
            f = audit.LOG.kv(body)
            if (not body.startswith("next next.cmd explore n=1 ") or int(ms) != current["ms"]
                    or f["first"] != current["id"] or f["result"] != "ok"):
                raise ValueError("unexpected explorer command")
            signals.append(current)
            current = None
        elif body.startswith("combat hit "):
            f = audit.LOG.kv(body)
            hits.setdefault(f["source"], []).append((int(ms), f["x"]+","+f["y"]))
    if current:
        raise ValueError("no command after coast check")
    for observation in signals:
        first, target = next(((t, xy) for t, xy in hits.get(observation["id"], []) if t > observation["ms"]),
                             (None, None))
        yield observation | dict(next_hit_ms=first, target=target)


def channels(root):
    seen = {}
    for i in invest.SELECTED[1240]:
        control = audit.load(root, 1240, "home", [], i, seen)
        g = audit.load(root, 1240, "channels", ["explore.lua"], i, seen)
        audit.check_replay(g, control.path, observation="scout.channels")
        lines = audit.LOG.path_lines(g.path/"game.log")
        for r in channel_receipts(lines, g.seat):
            yield dict(seed=g.seed, seat=g.seat, offset=i, **r)


def study(root, maps, policy):
    seen, games, windows = {}, [], []
    for n, offsets in maps.items():
        runs = []
        for offset in offsets:
            control = audit.load(root, n, "home", [], offset, seen, keep_openings=True)
            base = audit.load(root, n, "demand", ["econ.lua"], offset, seen, keep_openings=True)
            audit.check_replay(base, control.path, observation="dock.demand")
            changed = audit.load(root, n, policy, ["econ.lua", "explore.lua"], offset, seen, keep_openings=True)
            runs.extend((base, changed))
        scores = list(audit.score(runs, versus="demand"))
        for i in range(0, len(runs), 2):
            windows.extend(measure_pair(runs[i:i+2], scores[i:i+2]))
        games.extend(scores)
    return games, windows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--channels", type=Path, help="also check the separate 1240 coast replays")
    parser.add_argument("--policy", choices=("soundings", "shoals"), default="soundings")
    parser.add_argument("seeds", nargs="*", type=int, help="use all four offsets instead of the selected rolls")
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds):
        parser.error("duplicate map")
    maps = dict.fromkeys(args.seeds, growth.OFFSETS) if args.seeds else invest.SELECTED
    if args.channels:
        panel.write(args.channels, list(channels(args.root)))
    games, windows = study(args.root, maps, args.policy)
    args.output.mkdir(exist_ok=True)
    panel.write(args.output/"games.csv", games)
    panel.write(args.output/"windows.csv", windows, ["seed", "seat", "offset", "policy", "minutes"])
