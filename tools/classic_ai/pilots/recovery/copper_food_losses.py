"""Compare worker deaths with the food flow, staffed farms and actual workforce recovery in Classic."""
import argparse
from bisect import bisect_left, bisect_right
from collections import Counter
import csv
from pathlib import Path
from statistics import mean, median
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_casualties as victims
import copper_recruits as purchases

LOG = victims.LOG
MINUTE = 60000
WINDOW = 5 * MINUTE
FOLLOW = 10 * MINUTE
SCORE = ("deposit_net_advantage", "military_exchange", "workers", "army", "deposited", "enemy_deposited")
METRICS = ("pre", "copper_thin", "copper_rich", "later_thin", "later_rich",
           "rich", "rich_cash", "rich_2", "rich_4", "rich_4plots", "rich_16plots")


def supply(samples, price):
    """Mark conditions at the actual sample before a death. No data from the next sample."""
    for s in samples:
        s["per_minute"] = s["food_5"] / (5 * price)
        s["rich"] = s["age"] >= 2 and s["staffed"] >= 8 and s["food_5"] >= 15 * price
        s["cash"] = s["stock"] >= 5 * price


def classify(s, price):
    if s["age"] < 2:
        return ["pre"]
    names = [("copper_" if s["age"] == 2 else "later_") + ("rich" if s["rich"] else "thin")]
    if s["rich"]:
        names.append("rich")
        if s["cash"]:
            names.append("rich_cash")
    for rate in (2, 4):
        if s["staffed"] >= 8 and s["food_5"] >= rate * 5 * price:
            names.append("rich_"+str(rate))
    for plots in (4, 16):
        if s["staffed"] >= plots and s["food_5"] >= 15 * price:
            names.append(f"rich_{plots}plots")
    return names


def ledger(lines, seat, end):
    """Deposits are credited food, including boats. A farm count comes only from a field report."""
    samples, fields = [], {}
    income = {"food": [], "wood": [], "metal": []}
    total = {k: [0] for k in income}
    resources = {"2": "food", "3": "wood", "5": "metal", "6": "metal"}
    paid = []
    for line in lines:
        if f" p{seat} " not in line:
            continue
        if line.startswith("EE-GAME "):
            _, ms, who, action, body = line.split(maxsplit=4)
            ms = int(ms)
            if who != f"p{seat}" or ms > end:
                continue
            if action == "sample":
                report = LOG.kv(body)
                samples.append(dict(ms=ms, age=int(report["epoch"]), workers=int(report["citizens"])-int(report["boats"]),
                                    stock=int(report["stock"].split("/")[0])))
            if action == "fields":
                fields[ms] = int(LOG.kv(body)["staffed"])
        elif line.startswith("EE-AI ") and (" - deposit " in line or " next.cmd train " in line):
            _, ms, who, body = line.split(maxsplit=3)
            ms = int(ms)
            if who != f"p{seat}" or ms > end:
                continue
            if body.startswith("- deposit "):
                d = LOG.kv(body)
                if int(d["t"]) != ms or int(d["amount"]) < 0:
                    raise ValueError("bad receipt")
                res = resources.get(d["res"])
                if res:
                    income[res].append(ms)
                    total[res].append(total[res][-1] + int(d["amount"]))
            else:
                cmd = purchases.orders.TRAIN.match(body)
                if cmd and cmd.groups() == ("1", "1074", "1", "ok", "none"):
                    paid.append(ms)
    if not samples or samples[-1]["ms"] != end:
        raise ValueError("missing last sample")
    if samples[0]["ms"] >= 1000:
        raise ValueError("missing opening sample")
    if any(t != sorted(t) for t in income.values()) or paid != sorted(paid):
        raise ValueError("unordered transactions")
    last = -1
    for sample in samples:
        ms = sample["ms"]
        if not last < ms <= last + 31000:
            raise ValueError("missing or duplicate sample")
        last = ms
        sample["staffed"] = fields.get(ms, 0)
        for res, stamps in income.items():
            sample[f"{res}_5"] = total[res][bisect_left(stamps, ms)] - total[res][bisect_left(stamps, ms-WINDOW)]
    return samples, paid


def measure(samples, price, lost, paid, key):
    if price <= 0 or lost != sorted(lost):
        raise ValueError("bad citizen price or death order")
    supply(samples, price)
    times = [s["ms"] for s in samples]
    counts = Counter()
    episodes, following = [], -1
    for ms in lost:
        index = bisect_left(times, ms) - 1
        if index < 0 or ms > times[-1] or ms-times[index] > 31000:
            raise ValueError("unmatched casualty")
        current = samples[index]
        counts.update(classify(current, price))
        if ms <= following or not current["rich"]:
            continue
        # Start at the first qualifying death. Keep the next ten minutes
        # together, including deaths after the supply or number of farms fell.
        stop = bisect_left(times, ms+FOLLOW)
        if stop >= len(samples):
            following = times[-1]
            continue
        end = samples[stop]
        following = end["ms"]
        dead = bisect_right(lost, following)-bisect_left(lost, ms)
        trained = bisect_left(paid, following)-bisect_left(paid, ms)
        episodes.append(key | dict(ms=ms, age=current["age"], food_5=current["food_5"],
                                   stock=current["stock"], price=price, staffed=current["staffed"],
                                   rate=round(current["per_minute"], 3), until_ms=following,
                                   killed=dead, ordered=trained, workers=current["workers"], after=end["workers"],
                                   change=end["workers"]-current["workers"],
                                   lowest=min(s["workers"] for s in samples[index+1:stop+1]),
                                   wood_5=current["wood_5"], metal_5=current["metal_5"],
                                   after_food_5=end["food_5"], after_wood_5=end["wood_5"],
                                   after_metal_5=end["metal_5"], after_staffed=end["staffed"],
                                   paid_by_stock=int(current["stock"] >= dead*price),
                                   at_least_as_many=int(end["workers"] >= current["workers"])))
    return key | dict(deaths=len(lost), price=price, samples=len(times),
                      rich_samples=sum(s["rich"] for s in samples),
                      citizen_ms=sum((b["ms"] - a["ms"])*a["workers"] for a, b in zip(samples, samples[1:])),
                      rich_citizen_ms=sum((b["ms"] - a["ms"])*a["workers"] for a, b in zip(samples, samples[1:])
                                          if a["rich"]),
                      **{k:counts[k] for k in METRICS}), episodes


def staffing(lines, seat, end, episodes, price):
    """Compare land workers with the land target, keeping boats out of both."""
    jobs, states = {}, {}
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{seat} next next.print classic_lua " not in line:
            continue
        if " classic_lua labor.jobs " not in line and " classic_lua t=" not in line:
            continue
        _, ms, who, body = line.split(maxsplit=3)
        ms = int(ms)
        if who != f"p{seat}" or ms > end:
            continue
        data = LOG.kv(body.partition(" | ")[0])
        if body.startswith("next next.print classic_lua labor.jobs "):
            jobs[ms] = data
        elif body.startswith("next next.print classic_lua t="):
            states[ms] = data
    reports = sorted(jobs.keys() & states.keys())
    for ep in episodes:
        first = bisect_left(reports, ep["ms"]) - 1
        last = bisect_right(reports, ep["until_ms"]) - 1
        gaps = []
        for t in reports:
            if not ep["ms"] < t <= ep["until_ms"]:
                continue
            state, job = states[t], jobs[t]
            citizens, total = map(int, state["cit"].split("/"))
            pop, cap = map(int, state["pop"].split("/"))
            target = int(job["land_target"])
            if target + int(job["boats"]) != total:
                raise ValueError("labor target disagrees with the AI report")
            food = int(state["stock"].split("/")[0])
            gaps.append((target - citizens, cap - pop, food))
        ep.update(views=len(gaps),
                  below=sum(g > 0 for g, _, _ in gaps),
                  below_and_room=sum(g > 0 and r > 0 for g, r, _ in gaps),
                  below_room_food=sum(g > 0 and r > 0 and f >= price for g, r, f in gaps),
                  max_missing=max((g for g, _, _ in gaps), default=None),
                  last_missing=gaps[-1][0] if gaps else None,
                  min_room=min((r for _, r, _ in gaps), default=None))
        for k in ("land_target", "wood", "patches", "hunt", "fields"):
            if first >= 0 and ep["ms"]-reports[first] < 62000 and gaps:
                delta = int(jobs[reports[last]][k]) - int(jobs[reports[first]][k])
            else:
                delta = None
            ep[k+"_delta"] = delta


def analyze(root, r, original=None, *, second=None):
    s, end = int(r["seat"]), int(r["sample_ms"])
    tag = (original if r["policy"] == "control" else r["policy"]) if original else None
    path = victims.panel.folder_for(root, r, second, tag=tag)/"game.log"
    lines = list(LOG.path_lines(path))
    try:
        price = purchases.citizen_price(lines, s, end)
        deaths = [d[0] for d in victims.deaths(lines, s, end)]
        if len(deaths) != int(r["land_combat_deaths"]):
            raise ValueError("casualties disagree with the paired result")
        samples, paid = ledger(lines, s, end)
        key = {k:r[k] for k in ("seed", "seat", "offset", "policy", "sample_ms")}
        if samples[-1]["workers"] != int(r["workers"]):
            raise ValueError("wrong worker population at cutoff")
        result, events = measure(samples, price, deaths, paid, key)
        staffing(lines, s, end, events, price)
        return result, events, samples, deaths
    except ValueError as error:
        raise ValueError(f"{path}: {error}") from error


def paired(left, right):
    """Split the net change in deaths by pre-loss conditions on both sides of the comparison."""
    a, _, base, lost_a = left
    b, _, trial, lost_b = right
    times = [s["ms"] for s in base]
    if times != [s["ms"] for s in trial] or a["price"] != b["price"]:
        raise ValueError("mismatched clocks or prices")
    row = {k:b[k] for k in ("seed", "seat", "offset", "policy", "sample_ms")}
    for col, lost in (("base", lost_a), ("trial", lost_b)):
        counts = Counter()
        for t in lost:
            i = bisect_left(times, t)-1
            if base[i]["rich"] and trial[i]["rich"]:
                counts["both"] += 1
            elif base[i]["rich"] or trial[i]["rich"]:
                counts["mixed"] += 1
            else:
                counts["neither"] += 1
        row.update({col+"_"+k:counts[k] for k in ("both", "mixed", "neither")})
    return row



def review(rows, comparisons, base):
    """Compare totals at every matched clock. Average pairs within a map before averaging maps."""
    result = []
    for policy in sorted({r["policy"] for r in comparisons}):
        games = {(r["seed"], r["seat"], r["offset"], r["policy"]): r for r in rows}
        maps = {}
        change = Counter()
        for pair in comparisons:
            if pair["policy"] != policy:
                continue
            key = pair["seed"], pair["seat"], pair["offset"]
            a, b = games[key+(base,)], games[key+(policy,)]
            maps.setdefault(pair["seed"], []).append(b[SCORE[0]] - a[SCORE[0]])
            for k in ("deaths", *METRICS, *SCORE):
                change[k] += b[k] - a[k]
            for k in ("both", "mixed", "neither"):
                change[k] += pair["trial_"+k] - pair["base_"+k]
        if change["both"] + change["mixed"] + change["neither"] != change["deaths"]:
            raise ValueError("inconsistent paired loss counts")
        leads = [mean(x) for x in maps.values()]
        result.append(dict(base=base, policy=policy, pairs=sum(map(len, maps.values())), maps=len(leads),
                           lead_mean=round(mean(leads), 4), lead_median=round(median(leads), 4),
                           outside=change["deaths"]-change["rich"], **change))
    return result

def compare(root, scores, base, original=None, *, second=None):
    result, episodes, pairs = [], [], []
    groups = {}
    with scores.open() as f:
        for r in csv.DictReader(f):
            if original:
                if int(r["first_sample_ms"]) >= 1000:
                    raise ValueError("expected a full game, not a saved window")
                r.update(offset=0, sample_ms=r["last_sample_ms"])
            key = tuple(r[k] for k in ("seed", "seat", "offset"))
            games = groups.setdefault(key, {})
            if r["policy"] in games:
                raise ValueError(f"duplicate game {key}")
            games[r["policy"]] = entry = analyze(root, r, original, second=second)
            result.append(entry[0] | {k: int(r[k]) for k in SCORE})
            episodes.extend(entry[1])
    if not result:
        raise ValueError("missing games")
    policies = {r["policy"] for r in result}
    for games in groups.values():
        if set(games) != policies or base not in games or len(games) < 2:
            raise ValueError("incomplete comparison")
        for policy, game in games.items():
            if policy != base:
                pairs.append(paired(games[base], game))
    return {"food": result, "episodes": episodes, "paired": pairs, "summary": review(result, pairs, base)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--second", type=Path, help="separate game directory for seat two in a mirrored study")
    parser.add_argument("--study", action="append", nargs=5, required=True,
                        metavar=("NAME", "ROOT", "GAMES", "BASE", "ORIGINAL"),
                        help="Full games by policy name. Set ORIGINAL to the old control folder or '-' for Copper offsets.")
    args = parser.parse_args()
    tables, seen = {}, set()
    for label, root, path, base, original in args.study:
        if label in seen:
            raise ValueError(f"duplicate study {label}")
        seen.add(label)
        source = None if original == "-" else original
        for name, rows in compare(Path(root), Path(path), base, source, second=args.second).items():
            tables.setdefault(name, []).extend(dict(study=label, **r) for r in rows)
    args.out.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        victims.panel.write(args.out/f"{name}.csv", rows, ["study", "seed", "seat", "offset", "policy", "sample_ms", "ms"])


if __name__ == "__main__":
    main()
