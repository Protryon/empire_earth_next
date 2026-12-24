"""Vary Lua draws immediately before a known decision on the same map."""
import argparse
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_frontier as frontier
import copper_after as after
import copper_forces as forces

audit = frontier.audit
panel = frontier.panel
SEED, SEAT, AT, SITE = 1728, 1, 6049754, 16778709
ENTRY = b"local function assign_subgroups(view, memory, pk, counter_only)\n"


def tag(base, count):
    if base not in ("home", "postgoal", "farmguard") or not 0 <= count <= 10:
        raise ValueError("unknown case")
    return base if not count else f"{base}case{count}"


def inject(source, count):
    if source.count(ENTRY) != 1 or not 1 <= count <= 10:
        raise ValueError("expected a single dispatch point and 1 to 10 draws")
    extra = f"""    if view.time == {AT} and pk.town == {SITE} then
        R.memo("case_draws", function()
            local draws = {{}}
            for i = 1, {count} do draws[i] = ai.random(0, 65535) end
            print(string.format("classic_lua rng.aid n={count} draws=%s", table.concat(draws, ",")))
            return true
        end)
    end
"""
    return source.replace(ENTRY, ENTRY + extra.encode())


def prepare(root, baseline, change, probe, farmguard=None):
    main = probe.read_bytes()
    roles = [("home", baseline), ("postgoal", change)]
    if farmguard:
        roles.append(("farmguard", farmguard))
    for count in range(1, 11):
        for role, path in roles:
            source = inject(path.read_bytes(), count)
            dest = root/("rng"+tag(role, count)+"00")
            dest.mkdir()
            (dest/"army.lua").write_bytes(source)
            (dest/"main.lua").write_bytes(main)


def evidence(lines, role, count):
    values, decision, fell = [], [], []
    relief = []
    for line in lines:
        if f" p{SEAT} " not in line:
            continue
        if "classic_lua rng.aid " in line:
            match = re.fullmatch(rf"EE-AI {AT} p{SEAT} next next.print classic_lua rng\.aid n={count} draws=([\d,]+)",
                                 line.partition(" | ")[0])
            if not match or values:
                raise ValueError("wrong draw receipt")
            values = list(map(int, match[1].split(",")))
        if f"classic_lua army.aid id=18 town={SITE} units=7 " in line:
            decision.append((int(line.split()[1]), "home"))
        if f"classic_lua aid.empty town={SITE} " in line:
            decision.append((int(line.split()[1]), "postgoal"))
        if "classic_lua aid.farms " in line:
            data = frontier.pressure.game_log.kv(line.partition(" | ")[0])
            relief.append((int(line.split()[1]), *(int(data[k]) for k in ("id", "units", "x", "y", "enemies"))))
        if f"building.lost unit=b_settlement id={SITE} " in line:
            if " built=0 " not in line:
                raise ValueError("settlement completed before destruction")
            fell.append(int(line.split()[1]))
    if len(values) != count or any(not 0 <= d <= 65535 for d in values):
        raise ValueError("missing or invalid draws")
    expected = "postgoal" if role == "farmguard" else role
    if not decision or decision[0] != (AT, expected):
        raise ValueError("wrong first order")
    if role == "farmguard":
        if not relief or relief[0] != (AT, 18, 7, 70, 72, 9):
            raise ValueError("wrong relief group, granary or enemy count")
    elif relief:
        raise ValueError("unexpected order to the granary")
    return values, dict(action=role, decisions=len(decision),
                        sent_later=int(any(a != expected for _, a in decision)), fell_ms=fell[0] if fell else None)


def defense(lines):
    """How long did the same seven soldiers remain on duty? Cap survivors at the last report."""
    before, after, gone = None, [], None
    push, released = {}, 0
    pattern = re.compile(rf"EE-AI (\d+) p{SEAT} next next\.print group (gone )?id=18 (.*)")
    for line in lines:
        if f" p{SEAT} next next.print classic_lua army.push sent=" in line:
            push[int(line.split()[1])] = int(frontier.pressure.game_log.kv(line)["sent"])
        match = pattern.fullmatch(line.partition(" | ")[0])
        if not match:
            continue
        ms = int(match[1])
        fields = frontier.pressure.game_log.kv(match[3])
        if ms < AT:
            before = (ms, fields)
            continue
        if gone is not None or fields.get("task") != "defend":
            raise ValueError("group disappeared or changed duty")
        lost = int(fields["lost"])
        if match[2]:
            # A push can empty a duty group without a death. Do not
            # infer which individuals joined it from the count alone.
            released = 12 - lost
            if (released < 0 or (released and (push.get(ms, 0) < released
                                               or not after or after[-1][1] != released))):
                raise ValueError("unexpected loss total")
            gone = ms
        else:
            n = int(fields["units"])
            if lost + n != 12 or not 0 <= n <= 7 or (after and after[-1][1] < n):
                raise ValueError("roster changed")
            after.append((ms, n, fields))
    if not before or before[0] < AT-31000 or not after:
        raise ValueError("missing guard history")
    if [before[1][k] for k in ("task", "units", "lost")] != ["defend", "7", "5"]:
        raise ValueError("unexpected starting guard")
    last = after[-1][0]
    result = dict(post_x=int(after[0][2]["tx"]), post_y=int(after[0][2]["ty"]),
                  gone_ms=gone, observed_ms=(gone or last)-AT,
                  remaining=0 if gone else after[-1][1], last_report_ms=last)
    if released:
        result["unlost_at_push"] = released
    return result


def army_source(run):
    engine = audit.bank.duel.ENGINES[SEAT-1]
    return (run.path/"scripts"/engine/"army.lua").read_bytes().replace(
        engine.encode()+b".", b"classic_lua.")


def read(root, role, count, seen, first):
    arm = tag(role, count)
    modules = ("army.lua",) if count or role != "home" else ()
    run = audit.load(root, SEED, arm, modules, 0, seen)
    if run.seat != SEAT or run.seconds != 9000:
        raise ValueError("wrong player or cap")
    if count:
        if army_source(run) != inject(army_source(first[role]), count):
            raise ValueError("script changed outside the extra draws")
        audit.compare(run, first[role], earliest=AT)
    lines = list(audit.LOG.path_lines(run.path/"game.log"))
    draws, info = evidence(lines, role, count)
    for i, value in enumerate(draws):
        audit.same(seen, ("at_site", i), value, run.path)
    return run, info | defense(lines)


def measure(root, counts, reference="home", trial="postgoal"):
    if (reference, trial) not in (("home", "postgoal"), ("home", "farmguard"), ("postgoal", "farmguard")):
        raise ValueError("unknown comparison")
    if counts[0] != 0 or counts != sorted(set(counts)):
        raise ValueError("start with the original pair")
    seen, first = {}, {}
    classes = after.battles.classes(after.battles.exchange.TREE.with_name("dbobjects.csv"))
    prices = after.battles.exchange.prices()
    names = frontier.pressure.priority.units()
    for count in counts:
        pairs = [read(root, role, count, seen, first) for role in (reference, trial)]
        a, b = [g for g, _ in pairs]
        if count == 0:
            first.update({reference:a, trial:b})
        delta = audit.compare(b, a, earliest=AT)
        if delta["order_ms"] != AT:
            raise ValueError("first change missed the aid call")
        end = min(max(g.game[2][SEAT]) for g in (a, b))
        rows = [audit.position(g, end) | info | dict(extra=count, order_ms=AT) for g, info in pairs]
        if rows[0]["sample_ms"] != rows[1]["sample_ms"]:
            raise ValueError("unequal sample clocks")
        stop = min(row["end_ms"] for row in rows)
        for row in rows:
            yield "games", row
        windows = [after.measure(root, row, AT, stop, [2, 10, 20], prices, classes, names)
                   for row in rows]
        for pair in zip(*windows, strict=True):
            for window in pair:
                yield "after", window | dict(extra=count)
        for record in forces.summary(root, rows, [2, 10, 20, 50], names):
            yield "forces", record | dict(extra=count)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    make = sub.add_parser("prepare")
    for k in ("out", "baseline", "change", "main"):
        make.add_argument(k, type=Path)
    make.add_argument("--farmguard", type=Path)
    run = sub.add_parser("measure")
    run.add_argument("bank", type=Path)
    run.add_argument("out", type=Path)
    run.add_argument("counts", nargs="+", type=int)
    run.add_argument("--reference", choices=["home", "postgoal"], default="home")
    run.add_argument("--trial", choices=["postgoal", "farmguard"], default="postgoal")
    args = parser.parse_args()
    if args.action == "prepare":
        prepare(args.out, args.baseline, args.change, args.main, args.farmguard)
    else:
        groups = dict(games=[], after=[], forces=[])
        for kind, record in measure(args.bank, args.counts, args.reference, args.trial):
            groups[kind].append(record)
        args.out.mkdir(exist_ok=True, parents=True)
        for kind, rows in groups.items():
            panel.write(args.out/(kind+".csv"), rows)
