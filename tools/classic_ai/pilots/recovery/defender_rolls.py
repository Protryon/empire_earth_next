"""Perturb both replays immediately before the first changed emergency recruit."""
import argparse
import csv
from hashlib import sha256
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_funding as funding

m = funding.m
LINE = "function M.can_afford(view, memory, cost, n, class, is_epoch)\n"
SLOT = "oreSlot"
TRIALS = (SLOT, "oreSingle")


def anchors(games, trial=SLOT):
    if trial not in TRIALS:
        raise ValueError("unknown recruiting policy")
    starts = {}
    for a, b in zip(games[::2], games[1::2], strict=True):
        if (a["policy"] != m.TOWER or b["policy"] != trial or a["order_ms"] or
                int(a["offset"]) or any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms"))):
            raise ValueError("invalid reference panel")
        if b["order_ms"]:
            key = int(a["seed"]), int(a["seat"])
            if key in starts or key[1] not in (1, 2) or int(b["order_ms"]) <= 0:
                raise ValueError("invalid first order")
            starts[key] = int(b["order_ms"])
    if not starts:
        raise ValueError("no purchases changed")
    return starts


def branch(name, start, draws):
    if name not in (m.TOWER, *TRIALS) or not 0 <= draws <= 10:
        raise ValueError("unknown policy or draw count")
    return f"{name}At{start}N{draws}" if draws else name


def instrument(src, start, draws):
    if src.count(LINE) != 1 or start < 1 or not 1 <= draws <= 10:
        raise ValueError("need one affordability function and a valid branch")
    block = """    if view.time == %d and not memory.test_draw then
        memory.test_draw = true
        local draws = {}
        for i = 1, %d do draws[i] = ai.random(0,65535) end
        print("classic_lua reserve.roll draws=" .. table.concat(draws,","))
    end
""" % (start, draws)
    return src.replace(LINE, LINE+block)


def scripts(folder, start, n, trial=SLOT):
    for name, src in ((m.TOWER, "source"), (trial, trial)):
        text = (folder/f"{src}.lua").read_text()
        yield branch(name, start, n), instrument(text, start, n) if n else text


def prepare(folder, starts, draws, trial=SLOT):
    for start in starts.values():
        for n in draws:
            if not n:
                continue
            for arm, code in scripts(folder, start, n, trial):
                file = folder/f"{arm}.lua"
                if file.exists() and file.read_text() != code:
                    raise ValueError(f"script already exists: {file}")
                file.write_text(code)


def measure(path, row, start):
    seat, end = row["seat"], row["sample_ms"]
    data = m.mine_contacts.read(m.economy.log.path_lines(path), seat, end)
    if len(data[1]) != row["land_combat_deaths"]:
        raise ValueError("worker deaths disagree with score")
    samples = m.economy.log.read(path)[2][seat]
    return windows(samples, data[1], start, end)


def windows(samples, deaths, start, end):
    """A late attack may have only a five-minute follow-up. Leave shorter windows blank."""
    times = sorted(t for t, _ in samples if t <= end)
    i = max(j for j, t in enumerate(times) if t < start)
    metrics = {}
    for minutes in (5, 15):
        prefix = f"m{minutes}_"
        keys = ("total", "army", "army_lost", "workers", "buildings_lost")
        if start + 60_000*minutes > end:
            metrics.update({prefix+key: None for key in (*keys, "dead")})
            continue
        if (i+2*minutes >= len(times) or
                abs(times[i+2*minutes]-times[i]-60_000*minutes) > 100):
            raise ValueError("missing samples in complete window")
        state = m.economy.economy(samples, times[i], times[i+2*minutes])
        for key in keys:
            metrics[prefix+key] = state[key]
        metrics[prefix+"dead"] = sum(start <= t < start+60_000*minutes for t, _ in deaths.values())
    return metrics


def study(roots, folder, starts, draws, trial=SLOT):
    seen = {}
    cover = sha256((folder/f"{m.TOWER}.lua").read_bytes()).hexdigest()
    for (seed, seat), start in starts.items():
        history = {}
        original = roots[seat-1]/f"rng{m.TOWER}00"/str(seed)
        for n in draws:
            runs = []
            for arm, src in scripts(folder, start, n, trial):
                changes = ("militia.lua",) if arm == m.TOWER else ("militia.lua", "units.lua")
                run = m.cf.audit.load(roots[seat-1], seed, arm, changes, 0, seen.setdefault(seat, {}))
                actual = m.cf.audit.verified_modules(run.path/"scripts", seat)
                if (run.seat != seat or run.seconds != 9000 or actual["militia.lua"] != cover or
                        actual["units.lua"] != sha256(src.encode()).hexdigest()):
                    raise ValueError("unexpected replay")
                values = m.check_prefix(run.path, original, start, n, history, "reserve.roll",
                                        f"EE-AI {start} p{seat} next next.print classic_lua reserve.roll draws=")
                runs.append(run)
            rows = m.cf.opening_rows(runs)
            if rows[1]["order_ms"] != start or rows[0]["order_ms"]:
                raise ValueError("unexpected order")
            paths = [r.path/"game.log" for r in runs]
            with paths[0].open() as a, paths[1].open() as b:
                funding.before_order(a, b, seat, start, start, same_tick=True)
            keys = ("sample_ms", "result", "workers", "army", "land_combat_deaths", "military_exchange",
                    "deposited", "deposit_net_advantage")
            for name, path, row in zip((m.TOWER, trial), paths, rows, strict=True):
                yield dict(seed=seed, seat=seat, order_ms=start, policy=name, count=n,
                           draws="/".join(map(str, values))) | measure(path, row, start) | {k: row[k] for k in keys}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("games", type=Path)
    p.add_argument("scripts", type=Path)
    p.add_argument("--draws", type=int, nargs="+", default=[0, 1, 5, 10])
    p.add_argument("--trial", choices=TRIALS, default=SLOT)
    p.add_argument("--banks", type=Path, nargs=2)
    p.add_argument("--output", type=Path)
    args = p.parse_args()
    if bool(args.output) != bool(args.banks) or len(set(args.draws)) != len(args.draws):
        p.error("supply banks and output together, and distinct draw counts")
    with args.games.open() as f:
        starts = anchors(list(csv.DictReader(f)), args.trial)
    if not args.banks:
        prepare(args.scripts, starts, args.draws, args.trial)
    else:
        rows = list(study(args.banks, args.scripts, starts, args.draws, args.trial))
        m.cf.panel.write(args.output, rows)
        print(len(rows)//2, "matched recruiting branches")


if __name__ == "__main__":
    main()
