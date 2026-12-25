"""Repeat an identified staffing, purchase or militia decision with matched draws at that update."""
import argparse
import csv
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import defender_rolls as recruit

rolls = recruit.m
cf = rolls.cf
HOOKS = {"train": ("units.lua", recruit.LINE),
         "build": ("build.lua", "function M.update(view, memory)\n"),
         "siege": ("militia.lua", "function M.counter_siege(view, memory)\n"),
         "forest": ("resource.lua", "local function safer_tree(view, memory, unit, first, tx, ty)\n"),
         "march": ("army.lua", "    G.step(view, a, U.tree_work(view), classic_land, "
                   "classic_land and not TAC.opts.siege and SIEGE)\n"),
         "screen": ("militia.lua", "local function militia(memory, victim, attacker_player, time)\n"),
         "gather": ("resource.lua",
                    "function M.find_resource_target(view, memory, r, unit, backwards, claim_pass)\n")}
TAG = "decision.roll"


def event(row):
    policy = row.get("policy", "")
    if policy in ("coastShelter", "coastTimber", "coastStaff"):
        original = row["original"].split()
        if not original or original[0] != "gather" or "result=ok" not in original:
            raise ValueError("expected a gathering order to the original tree")
        return HOOKS["forest"]
    if policy in ("newerEngine", "paidEngine", "paidField"):
        # Draw after the groups have issued their orders. Preserve both
        # the exact move and the rival command which replaces it.
        original = row["original"].split()
        if not original or original[0] != "move" or "result=ok" not in original:
            raise ValueError("expected a move by the original group")
        return HOOKS["march"]
    if policy == "lineTwo":
        # The trial leaves this order unpaid. The next command on the
        # same turn can be an unrelated gather, attack or purchase.
        cmd = row["original"].split()
        if (not cmd or cmd[0] != "train" or "result=ok" not in cmd or
                not {"a=4038", "a=4094", "a=6037", "a=7024", "a=9013"}.intersection(cmd)):
            raise ValueError("expected a paid field weapon in the reference")
        return HOOKS["train"]
    if policy.endswith("Meet") and cf.stone_screen(policy[:-4], policy, ("militia.lua",)):
        if not row["original"].startswith("attack ") or "result=ok" not in row["original"].split():
            raise ValueError("expected a worker defense order")
        return HOOKS["screen"]
    name = row["changed"].split()[0] if row["changed"] else ""
    if name not in ("train", "build", "gather") or "result=ok" not in row["changed"].split():
        raise ValueError("expected an accepted purchase or gathering order")
    return HOOKS[name]


def cases(rows, only):
    seen = set()
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        key = int(a["seed"]), int(a["seat"])
        if (key in seen or key[1] not in (1, 2) or a["policy"] == b["policy"] or int(a["offset"]) or a["order_ms"]
                or any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms"))):
            raise ValueError("invalid pair")
        seen.add(key)
        if only and key not in only:
            continue
        if b["order_ms"]:
            start = int(b["order_ms"])
            if not 0 < start <= int(b["sample_ms"]):
                raise ValueError("decision outside matched window")
            yield *key, start, a, b
        elif only:
            raise ValueError("specified opening has no changed order")
    if only - seen:
        raise ValueError("requested game not found")


def alter(body, hook, time, n):
    if hook not in [line for _, line in HOOKS.values()] or not 1 <= n <= 10 or time < 1:
        raise ValueError("unexpected event, timestamp or perturbation")
    if body.count(hook.encode()) != 1 or TAG.encode() in body:
        raise ValueError("ambiguous or repeated draw point")
    clock = "time" if hook == HOOKS["screen"][1] else "view.time"
    text = """    if %s == %d and not memory.test_draw then
        memory.test_draw = true
        local draws = {}
        for i = 1, %d do draws[i] = ai.random(0,65535) end
        print("classic_lua decision.roll draws=" .. table.concat(draws,","))
    end
""" % (clock, time, n)
    return body.replace(hook.encode(), (hook+text).encode())


def template(root, seed, seat, policy, seconds=9000):
    if not policy.isascii() or not policy.isalnum():
        raise ValueError("unexpected name")
    original = root/f"rng{policy}00"/str(seed)
    cfg = json.loads((original/"config.json").read_text())
    mods = cf.audit.verified_modules(original/"scripts", seat)
    if (cfg.get("candidate_seat", 1) != seat or cfg["seeds"] != [seed] or cfg["seconds"] != seconds
            or not cfg["candidate"] or "main.lua" not in cfg["candidate"]
            or any(mods.get(k) != v for k, v in cfg["candidate"].items())):
        raise ValueError(f"unexpected source game in {original}")
    return original, set(cfg["candidate"]), mods


def source(original, seat, name):
    module = cf.audit.bank.duel.ENGINES[seat-1]
    return (original/"scripts"/module/name).read_bytes().replace(module.encode()+b".", b"classic_lua.")


def plan(root, seed, seat, time, a, b, counts, seconds=9000):
    filename, hook = event(b)
    for row in (a, b):
        policy = row["policy"]
        original, files, hashes = template(root, seed, seat, policy, seconds)
        plain = {name: source(original, seat, name) for name in sorted(files | {filename})}
        for n in counts:
            arm, modules = policy, dict(hashes)
            data = {k:plain[k] for k in files}
            if n:
                data[filename] = alter(plain[filename], hook, time, n)
                modules[filename] = sha256(data[filename]).hexdigest()
                arm = f"{policy}At{time}R{n}"
            yield policy, original, arm, n, data, modules


def prepare(folder, plans):
    for _, _, arm, n, data, _ in plans:
        if n:
            write_arm(folder, arm, data)


def write_arm(folder, arm, data):
    out = folder/f"rng{arm}00"
    out.mkdir(parents=True, exist_ok=True)
    if {p.name for p in out.iterdir()} - data.keys():
        raise ValueError(f"extra modules in {out}")
    for name, content in data.items():
        file = out/name
        if file.exists():
            if file.read_bytes() != content:
                raise ValueError(f"conflicting policy in {file}")
        else:
            with file.open("xb") as f:
                f.write(content)


def first_change(actual, template, start):
    expected = (start, template["original"], template["changed"])
    if (actual["order_ms"], actual["original"], actual["changed"]) != expected:
        raise ValueError("did not repeat the same first order")


def measure(root, seed, seat, time, a, b, counts, seconds=9000):
    seen, history = {}, {}
    screen = event(b) == HOOKS["screen"]
    phase = "-" if screen else "next"
    marker = f"EE-AI {time} p{seat} {phase} next.print classic_lua {TAG} draws="
    records = {n: [] for n in counts}
    for policy, original, arm, n, data, modules in plan(root, seed, seat, time, a, b, counts, seconds):
        run = cf.audit.load(root, seed, arm, tuple(k for k in data if k != "main.lua"),
                            0, seen, keep_openings=True, from_start=True)
        if run.seat != seat or run.seconds != seconds or cf.audit.verified_modules(run.path/"scripts", seat) != modules:
            raise ValueError(f"incorrect pilot in {run.path}")
        values = rolls.check_prefix(run.path, original, time, n, history, TAG, marker)
        records[n].append((policy, run, values))
    for n in counts:
        bundle = records[n]
        runs = [r for _, r, _ in bundle]
        rows = cf.opening_rows(runs)
        first_change(rows[1], b, time)
        if screen:
            expected = f"EE-AI {time} p{seat} - next.print classic_lua militia.assemble "
            if not any(line.startswith(expected) for line in rolls.economy.log.path_lines(runs[1].path/"game.log")):
                raise ValueError("missing regroup order")
        for orig, row, (name, run, values) in zip((a, b), rows, bundle, strict=True):
            keys = ("sample_ms", "end_ms", "result", "army", "workers", "land_combat_deaths",
                    "enemy_land_combat_deaths", "military_exchange", "deposited", "deposit_net_advantage",
                    "deposited_gold", "deposited_iron", "copper_ms", "bronze_ms")
            if not n and any(str(row[k] if row[k] is not None else "") != orig[k] for k in keys):
                raise ValueError("anchor changed")
            yield dict(seed=seed, seat=seat, order_ms=time, policy=name, count=n,
                       draws="/".join(map(str, values))) | recruit.measure(run.path/"game.log", row, time) | {
                           k:row[k] for k in keys}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path)
    parser.add_argument("roots", type=Path, nargs=2)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--score", type=Path)
    parser.add_argument("--only", type=int, nargs=2, metavar=("SEED", "SEAT"), action="append", default=[])
    parser.add_argument("--counts", type=int, nargs="+", default=[0, 1, 5, 10])
    parser.add_argument("--seconds", type=int, choices=(9000, 18000), default=9000)
    args = parser.parse_args()
    ns = args.counts
    if 0 not in ns or len(set(ns)) != len(ns) or not all(0 <= i <= 10 for i in ns):
        parser.error("use unique counts from 0 to 10 including 0")
    with args.games.open() as f:
        jobs = list(cases(list(csv.DictReader(f)), set(map(tuple, args.only))))
    if not jobs:
        parser.error("no changed orders")
    rows = []
    for seed, seat, start, a, b in jobs:
        root = args.roots[seat-1]
        if args.prepare:
            prepare(args.prepare, plan(root, seed, seat, start, a, b, ns, args.seconds))
        else:
            rows.extend(measure(root, seed, seat, start, a, b, ns, args.seconds))
    if args.score:
        cf.panel.write(args.score, rows)
    print(len(jobs), "decisions", len(ns), "draw counts")


if __name__ == "__main__":
    main()
