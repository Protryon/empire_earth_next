"""Verify the first withheld builder and compare its ten-minute outcome on the same clock."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import building_pressure as pressure
import copper_casualties as victims
import copper_fields as fields
import copper_panel as panel
import copper_plot_risk as risk

LOG = panel.audit.LOG
DURATION = 600_000
KEY = ("seed", "seat", "offset")


def notices(lines, seat, stop, arm):
    """Check the actual food split or the preceding nearby danger notices in order."""
    history = []
    deaths = []
    first = None
    warnings = pauses = 0
    for line in lines:
        if " next.print classic_lua " not in line or not line.startswith("EE-AI "):
            continue
        _, stamp, player, rest = line.split(maxsplit=3)
        stamp = int(stamp)
        if player != f"p{seat}" or stamp > stop:
            continue
        tag, _, msg = rest.partition(" next.print classic_lua ")
        if tag not in ("-", "next"):
            continue
        kind, _, payload = msg.partition(" ")
        if kind not in ("field.loss", "field.pause", "repair.supply"):
            continue
        data = LOG.kv(payload.partition(" | ")[0])
        if kind == "repair.supply":
            if arm not in ("fed", "thin", "either"):
                raise ValueError("unexpected food split")
            staffed, price, flow, cash, skip = [int(data[k]) for k in ("staffed", "price", "flow", "stock", "skip")]
            rich = staffed >= 8 and price > 0 and flow >= price*3 and cash >= price*5
            if skip != int(arm == "either" or rich == (arm == "fed")):
                raise ValueError("repair blocked in the wrong food bracket")
            warnings += 1
            if not skip:
                continue
        else:
            if arm not in ("fallow", "fallowm", "twice", "retry"):
                raise ValueError("unexpected field notice")
            x, y = map(int, data["at"].split(","))
            site = data["site"]
            if kind == "field.loss":
                sent = int(data["sent"])
                if not 0 <= stamp - sent <= risk.WINDOW:
                    raise ValueError("builder loss outside the warning period")
                history = [r for r in history if stamp < r[1]]
                prior = any((x-px)**2+(y-py)**2 <= 32 for _, _, px, py, _ in history)
                if arm == "retry":
                    # The prior warning may expire while the replacement is walking.
                    deaths = [r for r in deaths if stamp - r[0] < 2*risk.WINDOW]
                    prior = (any(t < sent < t+risk.WINDOW and (x-px)**2+(y-py)**2 <= 32
                                 for t, px, py in deaths)
                             or any(s == site and confirmed for s, _, _, _, confirmed in history))
                    deaths.append((stamp, x, y))
                history = [r for r in history if r[0] != site]
                history.append((site, stamp+risk.WINDOW, x, y, prior))
                warnings += 1
                continue
            valid = [s for s, until, px, py, confirmed in history
                     if s == data["source"] and stamp < until == int(data["until_ms"])
                     and (x-px)**2+(y-py)**2 <= 32 and (arm not in ("twice", "retry") or confirmed)]
            if not valid:
                raise ValueError("pause without an active nearby warning")
        pauses += 1
        if first is None:
            first = stamp, data
    return warnings, pauses, first


def follow(log, seat, begin, start, end, offer):
    """Use the strict unfinished-field link separately from the first worker and site."""
    def events():
        return LOG.path_lines(log)
    cutoff = min(start+DURATION, end)
    report = victims.worker_orders.order_summary(events(), seat, per_death=True)
    dead = list(victims.deaths(events(), seat, end))
    casualties = [v for v in report.get("casualties", ()) if v["ms"] <= end]
    if [(v["ms"], str(v["worker"])) for v in casualties] != [d[:2] for d in dead]:
        raise ValueError(f"unmatched citizen deaths in {log}")
    links = list(risk.losses(casualties, begin))
    # Preserve the half-open casualty window in copper_casualties.
    early = [e for e in links if e["sent"] >= start and e["death"] < cutoff]
    counts = Counter()
    target, worker = offer["id"], offer["worker"]
    first_return = None
    lost = None
    for line in events():
        if f" p{seat} " not in line:
            continue
        match = fields.FIELD.fullmatch(line.strip()) if " fields " in line else None
        if match:
            at, who, _, built, unfinished, staffed = map(int, match.groups())
            if start <= at < cutoff and seat == who:
                counts.update(samples=1, finished=built, unfinished=unfinished, staffed=staffed)
            continue
        event = pressure.worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or not start <= int(event[1]) < cutoff:
            continue
        ms, action, detail = int(event[1]), event[4], event[5]
        if action == "building.lost" and LOG.kv(detail)["id"] == target:
            if lost is not None:
                raise ValueError("duplicate building loss")
            lost = ms
        elif action == "deposit":
            d = LOG.kv(detail)
            if d["res"] == "2":
                counts["food"] += int(d["amount"])
        elif action == "next.cmd" and detail.startswith("repair "):
            d = LOG.kv(detail)
            if d["result"] == "ok" and d["a"] == target:
                counts["repairs"] += 1
                if ms > start and first_return is None:
                    first_return = ms - start
    worker_dead = [ms for ms, who, *_ in dead if start <= ms < cutoff and who == worker]
    return dict(span_ms=cutoff-start, deaths=sum(start <= t < cutoff for t, *_ in dead),
                worker_lost_ms=worker_dead[0] if worker_dead else None,
                target_lost_ms=lost, repairs=counts["repairs"], next_repair_ms=first_return,
                food=counts["food"], samples=counts["samples"], finished=counts["finished"],
                unfinished=counts["unfinished"], staffed=counts["staffed"],
                linked=len(early), repeat=sum(e["repeat"] for e in early),
                all_linked=len(links), all_repeat=sum(e["repeat"] for e in links))


def paired(bank, games, losses, base, trial, *, second=None):
    def key(row):
        return tuple(int(row[k]) for k in KEY)
    def file(row):
        return panel.folder_for(bank, row, second)/"game.log"
    before = {key(r): r for r in games if r["policy"] == base}
    audited = {(key(r), r["policy"]): r for r in losses if r["comparison"] == trial}
    for current in games:
        if current["policy"] != trial:
            continue
        original = before.pop(key(current))
        seed, seat, offset = key(current)
        stop = int(current["sample_ms"])
        if int(original["sample_ms"]) != stop:
            raise ValueError("unequal clocks")
        warnings, pauses, first = notices(LOG.path_lines(file(current)), seat, stop, trial)
        if not current["order_ms"] or int(current["order_ms"]) >= stop:
            continue
        start = int(current["order_ms"])
        if not first or start != first[0]:
            raise ValueError(f"first skipped job does not match first change on {file(current)}")
        record = first[1]
        offer = LOG.kv(current["original"])
        if offer["a"] != record.get("id", record.get("site")) or offer["first"] != record.get("worker", offer["first"]):
            raise ValueError(f"wrong site or worker on {file(current)}")
        command = dict(worker=offer["first"], id=offer["a"])
        how = pressure.verify_repair(pressure.commands(LOG.path_lines(file(original)), seat),
                                     pressure.commands(LOG.path_lines(file(current)), seat), start, command)
        info = dict(seed=seed, seat=seat, offset=offset, sample_ms=stop, trial=trial,
                    start_ms=start, worker=command["worker"], target=command["id"], effect=how,
                    source=record.get("source"), building=record.get("class"), attacker=record.get("enemy"),
                    plots=record.get("staffed"), price=record.get("price"),
                    flow=record.get("flow"), stock=record.get("stock"))
        for row in (original, current):
            outcomes = follow(file(row), seat, int(row["roll_ms"]), start, stop, command)
            check = audited.pop((key(row), row["policy"]))
            if (int(check["early_dead"]) != outcomes["deaths"] or
                    int(check["span_ms"]) != outcomes["span_ms"] or int(check["start_ms"]) != start):
                raise ValueError(f"disagrees with first-loss window on {file(row)}")
            yield info | dict(policy=row["policy"], warnings=warnings if row is current else 0,
                              pauses=pauses if row is current else 0) | outcomes
    if before or audited:
        raise ValueError("unmatched games or casualty windows")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("trial", choices=("fed", "thin", "either", "fallow", "fallowm", "twice", "retry"))
    parser.add_argument("--base", default="home")
    parser.add_argument("--second", type=Path, help="separate game directory for seat two")
    args = parser.parse_args()
    games = list(panel.stats.read([args.folder/"games.csv"]))
    losses = list(panel.stats.read([args.folder/"losses.csv"]))
    result = list(paired(args.bank, games, losses, args.base, args.trial, second=args.second))
    panel.write(args.folder/"builders.csv", result, [*KEY, "trial", "policy", "start_ms"])
