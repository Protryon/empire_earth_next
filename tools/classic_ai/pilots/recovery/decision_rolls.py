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
         "standing": ("units.lua", "local function standing(view, memory, um, room, workers)\n"),
         "departure": ("army.lua", "local function update_groups(view, memory)\n"),
         "rally": ("army.lua", "local function raid_step(view, memory)\n"),
         "development": ("civ.lua", "function M.update(view, memory)\n"),
         "hire": ("civ.lua", "function M.update(view, memory)\n"),
         "allocation": ("econ.lua", "function M.update(view, memory)\n"),
         "redirect": ("econ.lua", "function M.update(view, memory)\n"),
         "retarget": ("econ.lua", "function M.update(view, memory)\n"),
         "flee": ("militia.lua", "function M.flee(view, memory)\n"),
         "demand": ("econ.lua", "local function split_by_demand(view, memory)\n"),
         "build": ("build.lua", "function M.update(view, memory)\n"),
         "siege": ("militia.lua", "function M.counter_siege(view, memory)\n"),
         "battery": ("siege.lua", "function M.battery(g, recs, view)\n"),
         "forest": ("resource.lua", "local function safer_tree(view, memory, unit, first, tx, ty)\n"),
         "march": ("army.lua", "    G.step(view, a, U.tree_work(view), classic_land, "
                   "not TAC.opts.siege and battery,\n"
                   "           M.dispatch.objective_filter(memory))\n"),
         "screen": ("militia.lua", "local function militia(memory, victim, attacker_player, time)\n"),
         "gather": ("resource.lua",
                    "function M.find_resource_target(view, memory, r, unit, backwards, claim_pass)\n")}
# Archived candidates use the old filenames and function names.
# Recognize the runtime entry point even when an overlay has extra files.
PURCHASE_HOOKS = {
    HOOKS["train"]: ("purchasing.lua", recruit.LINE.replace("M.", "P.")),
    HOOKS["standing"]: ("purchasing.lua", HOOKS["standing"][1]),
    HOOKS["development"]: ("purchasing.lua", "function P.step(view, memory)\n"),
    HOOKS["build"]: ("purchasing.lua", "function P.construct(view, memory)\n"),
}
TAG = "decision.roll"


def formation(original, changed):
    """Keep the lead engine and destination fixed while adding escorts."""
    old, new = original.split(), changed.split()
    if any(x[:1] != ["move"] or "result=ok" not in x for x in (old, new)):
        raise ValueError("expected two accepted moves at a breach")
    a, b = (dict(v.split("=", 1) for v in x[1:]) for x in (old, new))
    if (not {"a", "b", "first", "n"} <= a.keys() & b.keys() or
            not 2 <= int(a["n"]) < int(b["n"]) or
            any(a[k] != b[k] for k in ("a", "b", "first"))):
        raise ValueError("expected a larger formation moving to the same tile")


def event(row):
    policy = row.get("policy", "")
    if policy in ("avoidLoss", "avoidLight", "reviewLoss"):
        commands = [row[k].split() for k in ("original", "changed")]
        if not any(c[:1] == ["move"] and "result=ok" in c for c in commands):
            raise ValueError("expected a changed waypoint")
        # The replan can remove a waypoint. The next command in the log
        # can then belong to another unit on a later turn.
        return HOOKS["march"]
    if policy in ("squadBow", "shieldBow", "rearRank"):
        # A busy barracks can leave a cavalry order first in line.
        pairs = {("4029", "5031"), ("6022", "6020")}
        if policy == "rearRank":
            pairs.add(("5025", "5031"))
        orders = (row["original"], row["changed"])
        fields = tuple(cf.play.KV(cmd) for cmd in orders)
        if (not all(cmd.startswith("train ") and d.get("result") == "ok"
                    and d.get("n") == d.get("b") == "1" for cmd, d in zip(orders, fields, strict=True))
                or tuple(d.get("a") for d in fields) not in pairs):
            raise ValueError("expected the paired paid orders for an archer substitution")
        return HOOKS["standing"]
    if policy == "poolGuns":
        old = row["original"].split()
        if not old or old[0] not in ("move", "attack") or "result=ok" not in old:
            raise ValueError("expected the original battery to march or attack")
        return HOOKS["departure"]
    if policy in ("helpBattery", "backBattery", "lateCover"):
        old, new = row["original"].split(), row["changed"].split()
        expected = "move" if policy == "helpBattery" else "stop"
        if (old[:1] != [expected] or not new or any("result=ok" not in cmd for cmd in (old, new))
                or (expected == "move" and new[0] not in ("attack", "move"))):
            raise ValueError("expected a raid order changed by the escort transfer")
        if expected == "stop":
            before, after = (cf.play.KV(cmd) for cmd in (row["original"], row["changed"]))
            if new[0] != "stop" or not 0 < int(after["n"]) < int(before["n"]):
                raise ValueError("expected fewer returning raiders to stop")
        return HOOKS["rally"]
    if policy in ("plotCrew", "plotOnce", "plotSpare", "plotEdge"):
        original = row["original"].split()
        if original[:1] == ["gather"] and "result=ok" in original:
            return HOOKS["allocation"]
        if original[:2] != ["build", "n=1"] or not {"a=43", "result=ok"}.issubset(original):
            raise ValueError("expected an accepted settlement order")
        return HOOKS["build"]
    if policy in ("coastShelter", "coastTimber", "coastStaff", "treeLocal", "treePath"):
        original = row["original"].split()
        if not original or original[0] != "gather" or "result=ok" not in original:
            raise ValueError("expected a gathering order to the original tree")
        return HOOKS["forest"]
    if policy in ("gunRecall", "shipCrew"):
        sent = row["changed"].split()
        if sent[:2] != ["move", "n=1"] or "result=ok" not in sent:
            raise ValueError("expected an accepted move by one engine")
        return HOOKS["march"]
    if policy in ("soloPost", "soloTurn", "soloJoin", "soloTeam", "soloTwin", "soloLane", "soloRim"):
        old, new = row["original"].split(), row["changed"].split()
        if (old[:2] != ["attack", "n=1"] or new[:2] != ["move", "n=1"]
                or "result=ok" not in old or "result=ok" not in new
                or not any(k.startswith("first=") and k in new for k in old)):
            raise ValueError("expected the same lone defender to regroup instead of attacking")
        return HOOKS["siege"]
    if policy in ("lineShot", "lineForce", "linePass", "lineRush", "lineRiders",
                  "lineHold", "lineSnap", "guardShots", "guardForce", "soloWait"):
        cmd = row["original"].split()
        if not cmd or cmd[0] != "attack" or "result=ok" not in cmd:
            raise ValueError("expected the original attack on a siege weapon")
        return HOOKS["siege"]
    if policy in ("wallEarly", "wallCover", "wallArchers"):
        sent = row["changed"].split()
        if sent[:1] != ["attack"] or "result=ok" not in sent:
            raise ValueError("expected an attack on a worker at the wall")
        return HOOKS["march"]
    if policy in ("stoneDemand", "stoneShare", "stoneRates"):
        if not any(s.startswith(("gather ", "stop ")) and "result=ok" in s.split()
                   for s in (row["original"], row["changed"])):
            raise ValueError("expected a worker reassignment")
        return HOOKS["allocation"]
    if (policy in ("stoneColumn", "stoneCrew", "stoneGranary")
            or policy in ("stoneReserve", "stoneSlack") and row["original"].startswith("gather ")):
        if not any(s and "result=ok" in s.split() for s in (row["original"], row["changed"])):
            raise ValueError("expected an accepted opening order")
        return HOOKS["development"]
    if policy in ("darkTwelve", "darkEight", "darkSlow", "holdTwelve", "holdEight", "holdSlow",
                  "stoneReserve", "stoneSlack"):
        old = row["original"].split()
        if old[:1] == ["train"]:
            if old[:2] != ["train", "n=1"] or "result=ok" not in old:
                raise ValueError("expected a paid standing soldier")
            return HOOKS["standing"]
        if not policy.startswith("hold"):
            raise ValueError("expected a paid standing soldier")
    if policy in ("stayBorderAid", "holdTwelve", "holdEight", "holdSlow"):
        if not any(s.split()[:1] in (["move"], ["attack"]) and "result=ok" in s.split()
                   for s in (row["original"], row["changed"])):
            raise ValueError("expected an accepted defense order")
        return HOOKS["march"]
    if policy in ("keepDamage", "keepAim", "keepLead", "keepStation", "keepFiring", "keepCrew",
                  "splitPosts", "splitCrew", "shieldRider", "splitShield", "exposedCrew"):
        # Suppressing a group move or changing its members can expose an
        # unrelated order next. Require the original or new military order.
        orders = (row["original"].split(), row["changed"].split())
        if not any(cmd and cmd[0] in ("move", "attack") and "result=ok" in cmd for cmd in orders):
            raise ValueError("expected an accepted military order near a tower")
        return HOOKS["march"]
    if policy in ("passTrail", "passRear"):
        sent = row["changed"].split()
        if sent[:1] != ["move"] or "result=ok" not in sent or int(cf.play.KV(row["changed"]).get("n", 0)) < 3:
            raise ValueError("expected an accepted move by the trailing escort")
        return HOOKS["march"]
    if policy in ("passForm", "passAxis", "passLine", "passCover", "passStop", "passStage", "shipPass"):
        formation(row["original"], row["changed"])
        return HOOKS["march"]
    if policy in ("newerEngine", "paidEngine", "paidField", "groupBattery", "escortRatio",
                  "marchPair", "pairDirect"):
        # Draw after the groups have issued their orders. Preserve both
        # the exact move and the rival command which replaces it.
        original = row["original"].split()
        if not original or original[0] != "move" or "result=ok" not in original:
            raise ValueError("expected a move by the original group")
        return HOOKS["march"]
    if policy == "fieldLine":
        # A preceding purchase can consume the last iron on this update.
        # Replay the failed attempt too. first_change checks its exact receipt.
        cmd = row["changed"].split()
        if (cmd[:2] == ["train", "n=0"] and {"a=4029", "a=6022"}.intersection(cmd)
                and {"result=refused", "reason=cannot_afford"}.issubset(cmd)):
            return HOOKS["train"]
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
    allowed = set(HOOKS.values()) | set(PURCHASE_HOOKS.values())
    if hook not in {line for _, line in allowed} or not 1 <= n <= 10 or time < 1:
        raise ValueError("unexpected event, timestamp or perturbation")
    if hook == HOOKS["march"][1]:
        # Earlier variants handled land batteries only. The oldest
        # also predate the retirement filter. Draw after the entire call.
        land = hook.replace("not TAC.opts.siege and battery,", "classic_land and not TAC.opts.siege and SIEGE,")
        old = land.split("SIEGE,")[0] + "SIEGE)\n"
        found = [call for call in (hook, land, old) if call.encode() in body]
        if len(found) != 1:
            raise ValueError("ambiguous march")
        hook = found[0]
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
    if hook == HOOKS["battery"][1]:
        # Each group sees the same view on this update. Draw just once,
        # even if several groups have siege equipment.
        text = text.replace("memory.test_draw", "view.test_draw")
    return body.replace(hook.encode(), (hook+text).encode())


def template(root, seed, seat, policy, seconds=9000):
    if not policy.isascii() or not policy.isalnum():
        raise ValueError("unexpected name")
    original = root/f"rng{policy}00"/str(seed)
    cfg = json.loads((original/"config.json").read_text())
    mods = cf.audit.verified_modules(original/"scripts", seat)
    candidate = cfg["candidate"]
    if (cfg.get("candidate_seat", 1) != seat or cfg["seeds"] != [seed] or cfg["seconds"] != seconds
            or not candidate or "main.lua" not in candidate
            or not cf.audit.overlay_files(candidate, mods) <= mods.keys()
            or any(sha256(source(original, seat, k, "lib/groups.lua" in candidate)).hexdigest() != v
                   for k, v in candidate.items())):
        raise ValueError(f"unexpected source game in {original}")
    return original, set(cfg["candidate"]), mods


def source(original, seat, name, private=False):
    module = cf.audit.bank.duel.ENGINES[seat-1]
    if name == "lib/groups.lua":
        return (original/"scripts"/module/"trial_groups.lua").read_bytes()
    data = (original/"scripts"/module/name).read_bytes().replace(module.encode()+b".", b"classic_lua.")
    if private:
        # The config hashes the inputs, the manifest hashes the staged imports.
        data = data.replace(b'require("classic_lua.trial_groups")', b'require("lib.groups")')
    return data


def plan(root, seed, seat, time, a, b, counts, seconds=9000, *, decision=None):
    point = event(b) if decision is None else HOOKS[decision]
    for row in (a, b):
        policy = row["policy"]
        original, files, hashes = template(root, seed, seat, policy, seconds)
        private = "lib/groups.lua" in files
        current = b'require("classic_lua.strategy")' in source(original, seat, "main.lua", private)
        filename, hook = PURCHASE_HOOKS.get(point, point) if current else point
        plain = {name: source(original, seat, name, private) for name in sorted(files | {filename})}
        for n in counts:
            arm, modules = policy, dict(hashes)
            data = {k:plain[k] for k in files}
            if n:
                data[filename] = alter(plain[filename], hook, time, n)
                staged = cf.audit.private_imports(data[filename]) if private else data[filename]
                modules[filename] = sha256(staged).hexdigest()
                arm = f"{policy}At{time}R{n}"
            yield policy, original, arm, n, data, modules


def prepare(folder, plans):
    for _, _, arm, n, data, _ in plans:
        if n:
            write_arm(folder, arm, data)


def write_arm(folder, arm, data):
    out = folder/f"rng{arm}00"
    out.mkdir(parents=True, exist_ok=True)
    if {p.relative_to(out).as_posix() for p in out.rglob("*") if p.is_file()} - data.keys():
        raise ValueError(f"extra modules in {out}")
    for name, content in data.items():
        if name != "lib/groups.lua" and (Path(name).name != name or not name.endswith(".lua")):
            raise ValueError(f"invalid script name {name}")
        file = out/name
        file.parent.mkdir(exist_ok=True)
        if file.exists():
            if file.read_bytes() != content:
                raise ValueError(f"conflicting policy in {file}")
        else:
            with file.open("xb") as f:
                f.write(content)


def purchase_insert(control, trial):
    """Identify a pure block of extra hires. Keep their order, unit IDs and trainers."""
    pos = 0
    for old, new in zip(control, trial):
        if old != new:
            break
        pos += 1
    count = len(trial) - len(control)
    if count <= 0 or trial[pos+count:] != control[pos:]:
        return None
    added = trial[pos:pos+count]
    if any(not cmd.startswith("train ") or "result=ok" not in cmd.split() for cmd in added):
        return None
    return control[:pos], added


def turn_orders(runs, start):
    for run in runs:
        commands = []
        for ms, cmd in cf.audit.orders(cf.audit.LOG.path_lines(run.path/"game.log"), run.seat):
            if ms > start:
                break
            if ms == start:
                commands.append(cmd)
        yield commands


def first_change(actual, template, start, *, runs=None, original=None):
    expected = (start, template["original"], template["changed"])
    observed = (actual["order_ms"], actual["original"], actual["changed"])
    if observed == expected:
        return
    # first_order zips complete streams. For a pure insertion it can pair
    # the new hire with an unrelated order several seconds later. A draw
    # might instead add a move after the hire on BOTH sides. Accept that
    # only if removing the same paid orders restores the entire control turn.
    if (template.get("policy") == "fieldLine" and observed[0] == start
            and observed[2] == expected[2] and runs and original):
        inserted = purchase_insert(*turn_orders(original, start))
        if inserted and inserted[1][0] == expected[2] and purchase_insert(*turn_orders(runs, start)) == inserted:
            return
    raise ValueError(f"did not repeat the same first order, expected {expected}, got {observed}")


def militia_phase(lines, seat, time):
    """A militia call can run on a hit or during the regular strategy update."""
    prefix = f"EE-AI {time} p{seat} "
    phases = []
    for line in lines:
        if line.startswith(prefix):
            phase, _, receipt = line[len(prefix):].partition(" next.print classic_lua ")
            if receipt.startswith(("militia fight ", "militia.screen ")):
                phases.append(phase)
    if len(phases) != 1 or phases[0] not in ("-", "next"):
        raise ValueError("expected a single reference militia order")
    return phases[0]


def load_pairs(root, seed, seat, time, a, b, counts, seconds=9000, *, decision=None):
    """Require matching histories, effective modules and draw sequences for both policies."""
    seen, history = {}, {}
    hook = event(b) if decision is None else HOOKS[decision]
    phase = "-" if hook == HOOKS["screen"] else "next"
    if decision == "screen":
        log = root/f"rng{a['policy']}00"/str(seed)/"game.log"
        phase = militia_phase(cf.audit.LOG.path_lines(log), seat, time)
    marker = f"EE-AI {time} p{seat} {phase} next.print classic_lua {TAG} draws="
    records = {n: [] for n in counts}
    for policy, original, arm, n, data, modules in plan(
            root, seed, seat, time, a, b, counts, seconds, decision=decision):
        run = cf.audit.load(root, seed, arm, tuple(k for k in data if k != "main.lua"),
                            0, seen, keep_openings=True, from_start=True)
        if run.seat != seat or run.seconds != seconds or cf.audit.verified_modules(run.path/"scripts", seat) != modules:
            raise ValueError(f"incorrect pilot in {run.path}")
        values = rolls.check_prefix(run.path, original, time, n, history, TAG, marker)
        records[n].append((policy, run, values))
    if any(len(pair) != 2 or pair[0][2] != pair[1][2] for pair in records.values()):
        raise ValueError("unmatched draw sequences")
    return records


def measure(root, seed, seat, time, a, b, counts, seconds=9000):
    screen = event(b) == HOOKS["screen"]
    records = load_pairs(root, seed, seat, time, a, b, counts, seconds)
    for n in counts:
        bundle = records[n]
        runs = [r for _, r, _ in bundle]
        rows = cf.opening_rows(runs)
        first_change(rows[1], b, time, runs=runs, original=[run for _, run, _ in records[0]] if n else None)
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
    parser.add_argument("--seconds", type=int, choices=(9000, 12000, 18000), default=9000)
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
