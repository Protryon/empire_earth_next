"""Repeat the two live tower contacts with matched draws right before the first step."""
import argparse
from collections import Counter
import csv
from hashlib import sha256
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import budget_orders
import copper_counterfire as cf
import mine_contacts
import playtest_economy as economy

BASE = "earlyChase"
TOWER = "lightTower"
INSERT = "    local guard = mine_guard(site, foe)\n"


def contacts(rows):
    points = {}
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        if b["policy"] != TOWER:
            continue
        fields = ("seed", "seat", "offset", "order_ms", "worker", "mine", "guard")
        if a["policy"] != BASE or any(a[k] != b[k] for k in fields) or int(a["offset"]):
            raise ValueError("need matched unshifted first contacts")
        seed, seat, _, *details = map(int, (a[k] for k in fields))
        if (seed, seat) in points or seat not in (1, 2) or min(seed, *details) <= 0:
            raise ValueError("invalid or duplicate contact")
        points[seed, seat] = tuple(details)
    if not points:
        raise ValueError("need first contacts")
    return points


def variant(name, draws):
    if name not in (BASE, TOWER) or not 0 <= draws <= 10:
        raise ValueError("unknown policy or draw count")
    return name if not draws else name + "Hit" + str(draws)


def instrument(src, points, draws):
    variant(BASE, draws)
    if src.count(INSERT) != 1:
        raise ValueError("unexpected sidestep function")
    if not draws:
        return src
    checks = [f"(time == {t} and u.id == {i} and site.id == {mine})"
              for t, i, mine, _ in points.values()]
    block = """    if not task and not memory.militia.test_roll and (""" + " or\n            ".join(checks) + """) then
        memory.militia.test_roll = true
        local values = {}
        for i = 1, %d do values[i] = ai.random(0, 65535) end
        print(string.format("classic_lua miner.roll worker=%%d mine=%%d draws=%%s",
            u.id, site.id, table.concat(values, ",")))
    end
""" % draws
    return src.replace(INSERT, block+INSERT)


def prepare(directory, points, draws):
    for name in (BASE, TOWER):
        src = (directory/f"{name}.lua").read_text()
        for n in draws:
            if not n:
                continue
            path = directory/(variant(name, n) + ".lua")
            data = instrument(src, points, n)
            if path.exists() and path.read_text() != data:
                raise ValueError(f"refusing to overwrite {path}")
            path.write_text(data)


def same_prefix(path, original, point, n, seat, history):
    """Only the draw receipt can interrupt the replay at first contact."""
    t, worker, mine, _ = point
    marker = f"EE-AI {t} p{seat} - next.print classic_lua miner.roll worker={worker} mine={mine} draws="
    return check_prefix(path, original, t, n, history, "miner.roll", marker)


def check_prefix(path, original, t, n, history, tag, marker):
    """Check the pre-branch simulation and every earlier draw in this prefix."""
    def early(file):
        with file.open("rb") as f:
            for line in f:
                if int(line.split(b"ms=", 1)[1].split()[0]) >= t:
                    return
                yield line

    if list(early(path/"ticks")) != list(early(original/"ticks")):
        raise ValueError("ticks changed before contact")
    token = f" {tag} "
    receipts = [line for line in economy.log.path_lines(path/"game.log") if token in line]
    if not n:
        if receipts:
            raise ValueError("extra draws in original game")
        return ()
    if len(receipts) != 1 or not receipts[0].startswith(marker):
        raise ValueError(f"missing or mistimed branch receipt at {path}")
    values = tuple(map(int, receipts[0][len(marker):].split()[0].split(",")))
    if len(values) != n or any(not 0 <= v <= 65535 for v in values):
        raise ValueError("missing draws")
    for i, value in enumerate(values):
        if history.setdefault(i, value) != value:
            raise ValueError("different draws on the same hit")
    with (path/"game.log").open("rb") as f, (original/"game.log").open("rb") as ref:
        for line in f:
            if token.encode() in line:
                break
            if line != ref.readline():
                raise ValueError("log diverged before draw")
    return values


def training(lines, start, seat, names):
    """Count accepted training orders before the next minute, including the hit tick."""
    counts = Counter()
    for line in lines:
        if " next.cmd train " not in line:
            continue
        event = budget_orders.worker_orders.EVENT.match(line)
        if not event or int(event[2]) != seat or not start <= int(event[1]) < start + 60_000:
            continue
        command = economy.log.kv(event[5])
        if command["result"] == "ok":
            counts[names[command["a"]]] += int(command["n"])
    return dict(train_total=sum(counts.values()), train_short_sword=counts["inf04_short_sword"],
                train_emissary=counts["emissary"], train_prophet=counts["prophet"],
                train_citizens=counts["citizen"]+counts["female_citizen"])


def record(data, step, row, samples):
    t, _, _, _, site = step
    deaths = data[1]
    if len(deaths) != int(row["land_combat_deaths"]):
        raise ValueError("combat deaths disagree")
    trigger, out = mine_contacts.follow(data, step, int(row["seat"]))
    by_time = sorted((ms, d) for ms, d in samples if ms <= int(row["sample_ms"]))
    index = max(i for i, (ms, _) in enumerate(by_time) if ms <= t)
    out["army_before"] = int(by_time[index][1]["army"])
    for minutes in (1, 5, 10, 15, 20, 25, 30):
        end = t + minutes * 60_000
        if end > int(row["sample_ms"]):
            raise ValueError("window truncated")
        active = [loc for ms, loc in deaths.values() if t <= ms < end]
        prefix = f"m{minutes}_"
        out[prefix+"dead"] = len(active)
        out[prefix+"near"] = sum(mine_contacts.dist(loc, site) <= 36 for loc in active)
        finish = index+2*minutes
        if finish >= len(by_time) or abs(by_time[finish][0] - by_time[index][0] - minutes*60_000) > 100:
            raise ValueError("incorrect sample interval")
        state = by_time[finish][1]
        out[prefix+"army"] = int(state["army"])
        out[prefix+"towers"] = int(state["towers"])
        out[prefix+"workers"] = int(state["citizens"])-int(state["boats"])
        info = economy.economy(by_time, by_time[index][0], by_time[finish][0])
        out[prefix+"credits"] = info["total"]
        out[prefix+"army_lost"] = info["army_lost"]
    return trigger, out


def study(roots, points, draws, folder):
    seen = {}
    units = budget_orders.priority.units()
    for (seed, seat), point in points.items():
        t, worker, mine, guard = point
        history = {}
        for n in draws:
            runs, labels = [], (BASE, TOWER)
            for name in labels:
                arm = variant(name, n)
                run = cf.audit.load(roots[seat-1], seed, arm, ("militia.lua",), 0, seen, from_start=True)
                original = roots[seat-1] / f"rng{name}00" / str(seed)
                src = instrument((folder/f"{name}.lua").read_text(), points, n)
                actual = cf.audit.verified_modules(run.path/"scripts", seat)
                if run.seat != seat or actual["militia.lua"] != sha256(src.encode()).hexdigest():
                    raise ValueError("wrong seat or policy")
                values = same_prefix(run.path, original, point, n, seat, history)
                runs.append(run)
            rows = cf.opening_rows(runs)
            if rows[1]["order_ms"] != t or rows[0]["order_ms"]:
                raise ValueError("wrong first difference")
            end = int(rows[0]["sample_ms"])
            data = [mine_contacts.read(economy.log.path_lines(r.path/"game.log"), seat, end, towers=True)
                    for r in runs]
            if data[0][-1] or not data[1][-1] or data[1][-1][0][:4] != (t, worker, guard, mine):
                raise ValueError("unexpected tower step")
            first = data[1][-1][0]
            triggers = []
            for name, run, row, log in zip(labels, runs, rows, data, strict=True):
                sample = economy.log.read(run.path/"game.log")[2][seat]
                hits, details = record(log, first, row, sample)
                details.update(training(economy.log.path_lines(run.path/"game.log"), t, seat, units))
                triggers.append(hits)
                fields = ("sample_ms", "result", "deposited", "military_exchange",
                          "land_combat_deaths", "workers", "army", "deposit_net_advantage")
                yield dict(seed=seed, seat=seat, policy=name, order_ms=t, count=n,
                           draws="/".join(map(str, values))) | details | {k: row[k] for k in fields}
            if triggers[0] != triggers[1]:
                raise ValueError("different attackers before step")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("scripts", type=Path)
    parser.add_argument("--draws", type=int, nargs="+", default=[0, 1, 5, 10])
    parser.add_argument("--banks", nargs=2, type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    if bool(args.output) != bool(args.banks) or len(set(args.draws)) != len(args.draws):
        parser.error("supply two banks and an output together, with distinct draw counts")
    with args.first.open() as f:
        points = contacts(list(csv.DictReader(f)))
    if not args.banks:
        prepare(args.scripts, points, args.draws)
    else:
        results = list(study(args.banks, points, args.draws, args.scripts))
        cf.panel.write(args.output, results)
        print(len(results)//2, "matched branches across", len(points), "first contacts")


if __name__ == "__main__":
    main()
