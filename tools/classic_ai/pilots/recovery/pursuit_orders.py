"""Follow the original army from a matched decision about a target far from its guns."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import march_support as support

rolls, escort, march = support.rolls, support.escort, support.march


def distance(a, b):
    x, y = (int(n) for n in a.split(","))
    u, v = (int(n) for n in b.split(","))
    return (x-u)**2 + (y-v)**2


def decision(logs, seat, at):
    """Check the actual candidate, the previous departure and all its members."""
    traces = [[(ms, d) for ms, _, d in march.decisions(lines, seat, prefixes=("fort.cover ",))
               if ms <= at] for lines in logs]
    if traces[0] or len(traces[1]) != 1 or traces[1][0][0] != at:
        raise ValueError("first pursuit limit did not coincide with the first changed order")
    _, mark = traces[1][0]
    group = int(mark["id"])
    dist = distance(mark["gun_at"], mark["at"])
    if dist <= 36:
        raise ValueError("target too close to restrict")
    original = None
    for lines in logs:
        (row, members), = [(r, ids) for r, ids in escort.deployments(lines, seat) if r["group"] == group]
        if not row["guns"] or at < row["march_ms"]:
            raise ValueError("missing siege group at the decision")
        if original is not None and original != (row, tuple(members.items())):
            raise ValueError("different departure roster")
        original = row, tuple(members.items())
        swaps = [line for line in lines if ".swap " in line and int(line.split()[1]) <= at]
        types, _ = march.members_after_upgrades(swaps, seat, group, row["march_ms"], members)
        if mark["member"] not in types:
            raise ValueError("skipped candidate belongs to a different army")
    return (row | dict(member=mark["member"], kind=types[mark["member"]], target=mark["target"],
                       battery=mark["gun_at"], position=mark["at"], distance_sq=dist), members)


def check_order(info, policy, old, new):
    """Targets are issued in batches. The first excluded target may be ordered third."""
    def attackers(orders):
        for cmd in orders:
            fields = rolls.cf.play.KV(cmd)
            if cmd.startswith("attack ") and fields.get("result") == "ok" and fields.get("a") == info["target"]:
                yield (fields["first"], fields["n"], fields["ids"])

    before = sorted(attackers(old))
    if not before or before == sorted(attackers(new)):
        raise ValueError("first excluded target was not the original attack")
    if policy != "stayGuns" and info["kind"] in march.GUNS:
        raise ValueError("escort rule affected a gun")


def focus_decision(logs, seat, at, batches, *, release=False):
    """Identify the army from the first changed attack batch in each log."""
    original = None
    for left, right in zip(*batches):
        if left != right:
            break
    else:
        raise ValueError("missing pair of different orders on the decision turn")
    a, b = (rolls.cf.play.KV(cmd) for cmd in (left, right))
    rally = release and left.startswith("move ")
    if not (left.startswith("attack ") or rally) or not right.startswith("attack ") or not (
            a.get("result") == b.get("result") == "ok"):
        raise ValueError("expected two successful attacks")
    if not rally and all(a[k] == b[k] for k in ("first", "ids", "n", "a")):
        raise ValueError("unchanged attack")
    for lines in logs:
        swaps = [s for s in lines if ".swap " in s and int(s.split()[1]) <= at]
        found = []
        for row, team in escort.deployments(lines, seat):
            if row["march_ms"] > at or not row["guns"]:
                continue
            kinds, _ = march.members_after_upgrades(swaps, seat, row["group"], row["march_ms"], team)
            if a["first"] in kinds and b["first"] in kinds:
                found.append((row, team, kinds[a["first"]], kinds[b["first"]]))
        if len(found) != 1:
            raise ValueError("changed orders must identify one siege group")
        row, team, old_kind, new_kind = found[0]
        if original and original != found[0]:
            raise ValueError("different departure roster or upgrades")
        original = found[0]
    # A batch gives the first ID and a digest of all IDs. If the
    # membership changed we cannot infer which individual switched.
    if release:
        row = row | dict(original_order="move" if rally else "attack",
                         rally_at=f"{a['a']},{a['b']}" if rally else "")
    return (row | dict(member=a["first"], kind=old_kind, target="" if rally else a["a"], count_before=a["n"],
                       next_member=b["first"], next_kind=new_kind, next_target=b["a"], count_after=b["n"]), team)


def gun_losses(lines, seat, team, departed, start, end):
    """Follow the original escort through upgrades. Survivors can be far away or reassigned."""
    _, member = march.members_after_upgrades(lines, seat, None, departed, team)
    guns = {uid for uid, kind in team.items() if kind in march.GUNS}
    escorting = set(team) - guns
    fired = set()
    for ms, who, verb, _, data in march.escort.events(lines, end):
        if ms < departed or who != seat:
            continue
        if verb == "hit" and ms >= start and int(data["owner"]) == 3-seat:
            fired.add(member.get(data["source"]))
        if verb != "unit.death":
            continue
        uid = member.get(data["id"])
        escorting.discard(uid)
        if uid in guns and ms >= start:
            yield ms, len(escorting), uid in fired, data["killer"].split(":")[1]


def cover(losses, end, expected):
    deaths = [row for row in losses if row[0] <= end]
    if len(deaths) != expected:
        raise ValueError("gun roster disagrees with scored casualties")
    return dict(no_escort=sum(n == 0 for _, n, _, _ in deaths),
                few_escorts=sum(n <= 4 for _, n, _, _ in deaths),
                no_gun_hit=sum(not shot for _, _, shot, _ in deaths),
                killers=" ".join(unit for _, _, _, unit in deaths))


def measure(root, seed, seat, at, a, b, counts, seconds, periods=(120, 300, 900, 1800)):
    prices = march.escort.exchange.prices()
    schedule = rolls.load_pairs(root, seed, seat, at, a, b, counts, seconds, decision="march")
    previous = None
    for n, pair in schedule.items():
        runs = [run for _, run, _ in pair]
        scores = rolls.cf.opening_rows(runs)
        rolls.first_change(scores[1], b, at)
        logs = [(run.path/"game.log").read_text().splitlines() for run in runs]
        batches = tuple(rolls.turn_orders(runs, at))
        # Focus can change a shot before the first excluded pursuit.
        # If both happen together, anchor on the excluded target.
        combined = (a["policy"], b["policy"]) == ("home", "nearFocus")
        first_shot = combined and not any(ms <= at for ms, _, _ in march.decisions(
            logs[1], seat, prefixes=("fort.cover ",)))
        if b["policy"] in ("freeRiders", "ahead", "wing", "outrun", "cutOff", "peek"):
            info, team = focus_decision(logs, seat, at, batches, release=True)
        elif a["policy"] == "nearCrew" or first_shot:
            info, team = focus_decision(logs, seat, at, batches)
        else:
            info, team = decision(logs, seat, at)
            check_order(info, b["policy"], *batches)
        if previous and previous != (info, tuple(team.items())):
            raise ValueError("different contact or roster after extra draws")
        previous = info, tuple(team.items())
        stop = min(r["sample_ms"] for r in scores)
        deaths = [list(gun_losses(lines, seat, team, info["march_ms"], at, stop)) for lines in logs]
        for sec in periods:
            end = at+1000*sec
            if end > stop:
                continue
            clock = None
            for (name, run, draws), lines, score, losses in zip(pair, logs, scores, deaths, strict=True):
                result = march.fight(lines, seat, team, at, end, prices, follow=True,
                                     departed=info["march_ms"], structures=True)
                result.update(cover(losses, end, result["guns_lost"]))
                town = support.economy(run, at, end)
                interval = town["before_ms"], town["after_ms"]
                if clock is not None and interval != clock:
                    raise ValueError("different income samples")
                clock = interval
                yield dict(seed=seed, seat=seat, count=n, draws="/".join(map(str, draws)), policy=name,
                           order_ms=at, seconds=sec, **info, **result, **town,
                           **{"final_"+k: score[k] for k in support.FINAL})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="prefix of duel folders without seat number")
    parser.add_argument("scores", type=Path, help="verified paired copper_counterfire scores")
    parser.add_argument("--policy", default="stayGuns")
    parser.add_argument("--combined", action="store_true",
                        help="compare nearFocus with the original Classic instead of the rally alone")
    parser.add_argument("--seconds", type=int, default=12000)
    parser.add_argument("--seeds", type=int, nargs="+")
    parser.add_argument("--counts", type=int, nargs="+", default=[0])
    parser.add_argument("--prepare", type=Path)
    args = parser.parse_args()
    if args.combined and args.policy != "nearFocus":
        parser.error("only nearFocus combines the rally and ranged targeting")
    if (0 not in args.counts or len(set(args.counts)) != len(args.counts)
            or any(n not in range(11) for n in args.counts)):
        parser.error("need unique counts from zero to ten including zero")
    with args.scores.open() as f:
        games = list(csv.DictReader(f))
    wanted = set(args.seeds or [])
    only = {(int(row["seed"]), int(row["seat"])) for row in games if int(row["seed"]) in wanted}
    if {s for s, _ in only} != wanted:
        parser.error("requested seed missing from verified pairs")
    rows = []
    for seed, seat, at, a, b in rolls.cases(games, only):
        expected = "nearCrew" if args.policy == "nearFocus" and not args.combined else "home"
        if a["policy"] != expected or b["policy"] != args.policy:
            raise ValueError("different pursuit policy")
        root = Path(f"{args.root}{seat}")
        if args.prepare:
            plans = rolls.plan(root, seed, seat, at, a, b, args.counts, args.seconds, decision="march")
            rolls.prepare(args.prepare, plans)
        else:
            rows.extend(measure(root, seed, seat, at, a, b, args.counts, args.seconds))
    if not args.prepare:
        if not rows:
            parser.error("no qualifying decisions")
        fields = dict.fromkeys(k for r in rows for k in r)
        writer = csv.DictWriter(sys.stdout, list(fields), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    main()
