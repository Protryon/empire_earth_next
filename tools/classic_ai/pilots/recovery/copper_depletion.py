"""Separate unavailable metal jobs, idle training and budget holds as a home mine goes empty."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_panel as panel
import copper_orders as orders
import copper_resupply as money

RES = ("food", "wood", "stone", "gold", "iron")
INTERVAL = 300_000
STATES = ("training", "no_producer", "no_stock", "no_request", "other_class", "permitted", "held", "reserve")
DANGER = ("enemy", "recent")


def classify(row, options):
    if row["queued"]:
        return "training"
    ready = [c for c in options if c["production"] and c["free"]]
    if not ready:
        return "no_producer"
    cash = [c for c in ready if c["cash"]]
    if not cash:
        return "no_stock"
    if not any(c["requests"] for c in options):
        return "no_request"
    asks = [c for c in cash if c["requests"]]
    if not asks:
        return "other_class"
    if any(c["budget"] for c in asks):
        return "permitted"
    if row["share"] == 1000 and any(
            price > 0 and stock-price < goal
            for c in asks for price, stock, goal in zip(c["cost"], row["stock"], row["goal"], strict=True)):
        return "reserve"
    return "held"


def iron_jobs(lines, seat):
    last = -1
    for ms, event, fields in orders.supply.records(lines, seat):
        if event != "supply.mines" or fields["kind"] != "iron":
            continue
        if ms <= last:
            raise ValueError("unordered supply reports")
        last = ms
        x, y = map(int, fields["from"].split(","))
        local = [r for r in orders.supply.mines([(ms, event, fields)])
                 if (x-r["x"])**2 + (y-r["y"])**2 <= 20**2]
        yield dict(ms=ms, sites=len(local), workers=sum(r["workers"] for r in local),
                   danger_mines=sum(r["status"] in DANGER for r in local),
                   full=sum(r["status"] == "full" for r in local), omitted=int(fields["omitted"]),
                   assigned=int(fields["assigned"]))


def jobs(lines, seat, end):
    for line in lines:
        if " forces.jobs " not in line or not line.startswith("EE-AI "):
            continue
        _, t, player, body = line.split(" ", 3)
        if int(t) > end or player != f"p{seat}" or not body.startswith("next next.print classic_lua forces.jobs "):
            continue
        fields = panel.audit.LOG.kv(body)
        counts = {k: int(fields[k]) for k in ("land", "waiting", "other", "later")}
        heads = [] if fields["heads"] == "-" else fields["heads"].split(",")
        domains = Counter()
        producers = set()
        for head in heads:
            producer, tech, domain = head.split(":")
            if producer in producers or min(int(producer), int(tech)) < 1:
                raise ValueError("invalid producer")
            producers.add(producer)
            domains[domain] += 1
        if min(counts.values()) < 0 or domains != Counter(land=counts["land"], other=counts["other"]):
            raise ValueError("incomplete queue heads")
        actual = tuple(int(fields[k]) for k in "fwsgi")
        yield int(t), counts | dict(heads=fields["heads"], actual=actual)


def fronts(samples, observations):
    for (row, choices), (t, check) in zip(samples, observations, strict=True):
        if t != row["ms"] or sum(check[k] for k in ("land", "waiting", "other", "later")) != row["queued"]:
            raise ValueError("different production snapshot")
        yield row | check, choices


def survey(samples, reports):
    last, idx = -1, -1
    for row, choices in samples:
        ms = row["ms"]
        if ms <= last or row["size"] < 0 or row["queued"] < 0:
            raise ValueError("invalid production sample")
        last = ms
        while idx+1 < len(reports) and reports[idx+1]["ms"] <= ms:
            idx += 1
        match = reports[idx] if idx >= 0 and ms-reports[idx]["ms"] <= 45_000 else None
        status = classify(row, choices)
        danger = int(row["threat"] > row["strength"])
        ready = [u for u in choices if u["production"] and u["free"]]
        allowed = [u for u in ready if u["cash"] and u["budget"]]
        idle = not row["queued"]
        missing = []
        spare = bool(allowed) and all(not u["requests"] for u in allowed)
        alt = idle and spare
        land = row.get("land", row["queued"])
        actual = row.get("actual", row["stock"])
        land_state = classify(row | dict(queued=land), choices)
        jobs = {k: row.get(k) for k in ("land", "waiting", "other", "later", "heads")}
        if status == "no_stock":
            missing = sorted({k for c in ready for k, price, have in
                              zip(RES, c["cost"], actual, strict=True) if price > have})
        yield dict(ms=ms, era=row["epoch"], size=row["size"], danger=danger, bare=int(danger and not row["size"]),
                   idle=int(idle), idle_danger=int(idle and danger), state=status, alternative=int(alt),
                   alt_threat=int(alt and danger), short="/".join(missing), share=row["share"],
                   stock="/".join(map(str, row["stock"])), income="/".join(map(str, row["rate"])),
                   after="/".join(map(str, actual)), **jobs, land_state=land_state, no_land=int(not land),
                   busy_other=int(not land and not idle), idle_land_danger=int(not land and danger),
                   land_alt=int(not land and spare and danger),
                   site_ms=match["ms"] if match else None,
                   **{k: match[k] if match else None for k in ("sites", "workers", "danger_mines", "full",
                                                               "omitted", "assigned")})


def summaries(samples):
    groups = {}
    for s in samples:
        groups.setdefault(s["ms"]//INTERVAL, []).append(s)
    for interval, rows in groups.items():
        states = Counter(r["state"] for r in rows)
        matched = [r for r in rows if r["site_ms"] is not None]
        seen = [r for r in matched if r["sites"] and not r["omitted"]]
        empty = [r for r in seen if not r["workers"]]
        counts = {k: sum(r[k] for r in rows) for k in
                  ("idle", "danger", "bare", "idle_danger", "alternative", "alt_threat", "no_land",
                   "busy_other", "idle_land_danger", "land_alt")}
        yield dict(begin=interval*5, end=(interval+1)*5, samples=len(rows), epoch=rows[-1]["era"], **counts,
                   **{k: states[k] for k in STATES}, with_report=len(matched), known=len(seen),
                   two_crews=sum(r["full"] >= 2 for r in seen), vacant=len(empty),
                   unsafe=sum(r["danger_mines"] == r["sites"] for r in empty),
                   vacant_blocked=sum(r["state"] == "no_stock" for r in empty),
                   vacant_alt=sum(r["alternative"] for r in empty),
                   vacant_all=sum(r["assigned"] == 0 for r in empty),
                   first_stock=rows[0]["stock"], last_stock=rows[-1]["stock"])


def verify(root, probe, seed, offset, seen):
    game = panel.audit.load(root, seed, "home", (), offset, seen)
    watch = panel.audit.load(probe, seed, "quiet", ("army.lua", "units.lua"), offset, seen)
    if watch.seconds != 9000:
        raise ValueError("wrong horizon")
    panel.audit.check_replay(game, watch.path, observation=money.SUPPLY)
    queues = panel.audit.load(probe, seed, "frontline", ("army.lua", "units.lua"), offset, seen)
    panel.audit.check_replay(watch, queues.path, observation="forces.jobs")
    lines = list(panel.audit.LOG.path_lines(queues.path / "game.log"))
    reports = list(iron_jobs(lines, game.seat))
    samples = money.force_supply.options(lines, game.seat, 8999999)
    key = dict(seed=seed, seat=game.seat, offset=offset)
    data = list(survey(fronts(samples, jobs(lines, game.seat, 8999999)), reports))
    if not data or not reports:
        raise ValueError("missing production or iron history")
    return [key | d for d in data], [key | t for t in summaries(data)]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("probe", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0, 5, 10])
    args = parser.parse_args()
    if len(set(args.seeds)) < len(args.seeds) or len(set(args.offsets)) < len(args.offsets):
        parser.error("duplicate game")
    details, rows, seen = [], [], {}
    for seed in args.seeds:
        for i in args.offsets:
            data, windows = verify(args.root, args.probe, seed, i, seen)
            details.extend(data)
            rows.extend(windows)
    args.output.mkdir(parents=True, exist_ok=True)
    panel.write(args.output / "samples.csv", details)
    panel.write(args.output / "intervals.csv", rows)
