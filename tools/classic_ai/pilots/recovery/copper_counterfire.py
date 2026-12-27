"""Replay complete Classic games with a second change on top of a siege policy."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
from statistics import mean, median
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_escort as escort
import copper_confirm as confirm
import copper_winners as winners

play = escort.play
panel = confirm.panel
audit = panel.audit
HORIZONS = (1800, 9000, 12000, 18000)
BASELINES = {"home": (), "livegun": ("units.lua",), "keepaim": ("lib/groups.lua",),
             "flowJobs": ("econ.lua",),
             "nearCrew": ("lib/groups.lua",), "sightNow": ("lib/groups.lua",),
             "stayBorderAid": ("army.lua", "lib/groups.lua"),
             "stoneColumn": ("civ.lua",),
             "scopepost": ("units.lua", "siege.lua"), "safeplant": ("units.lua", "siege.lua"),
             "catSight": ("units.lua", "siege.lua"), "wideStep": ("units.lua", "siege.lua"),
             "fieldPost": ("siege.lua",), "fieldShelter": ("siege.lua", "lib/groups.lua"),
             "keepCrew": ("siege.lua",), "splitPosts": ("siege.lua",), "splitCrew": ("siege.lua",),
             "holdLine": ("siege.lua", "lib/groups.lua"),
             "pikeLine": ("army.lua",), "saveTown": ("militia.lua",), "steadyLabor": ("militia.lua",),
             "turnMiner": ("militia.lua",), "logRiders": ("militia.lua",),
             "earlyChase": ("militia.lua",), "lightTower": ("militia.lua",),
             "oreSlot": ("militia.lua", "units.lua"), "queueSlot": ("militia.lua", "units.lua"),
             "clearHire": ("units.lua",), "oreSingle": ("units.lua",), "visibleSingle": ("units.lua",),
             "lineTwo": ("units.lua",), "visibleFree": ("units.lua",), "freeFoot": ("units.lua",),
             "steadyIron": ("econ.lua",), "safePlots": ("econ.lua",),
             "fieldLine": ("army.lua", "units.lua"),
             "escortRatio": ("army.lua", "units.lua"),
             "swapCrew": ("army.lua", "units.lua"), "shipPair": ("army.lua", "units.lua"),
             "swapEarly": ("army.lua", "units.lua", "siege.lua"),
             "swapCover": ("army.lua", "units.lua", "siege.lua"),
             "keepDamage": ("army.lua", "units.lua", "siege.lua"),
             "keepAim": ("army.lua", "units.lua", "siege.lua"),
             "stockField": ("units.lua",), "stockWave": ("units.lua",),
             "stoneField": ("econ.lua", "units.lua"), "stoneWave": ("econ.lua", "units.lua"),
             "stockWaveMeet": ("units.lua", "militia.lua"),
             "buyPair": ("army.lua", "build.lua", "units.lua"),
             "battery": ("army.lua", "build.lua", "units.lua"),
             "receipt": ("army.lua", "build.lua", "units.lua"),
             "crewGuns": ("army.lua", "build.lua", "units.lua"),
             "crewLate": ("army.lua", "build.lua", "units.lua"),
             "standoff": ("units.lua", "siege.lua", "lib/groups.lua"),
             "stockCount": ("units.lua", "siege.lua", "lib/groups.lua", "army.lua"),
             "helpBattery": ("army.lua",),
             "bothorders": ("units.lua", "siege.lua", "lib/groups.lua")}


def plan(lines, seat):
    """Eligibility comes only from the reference game. Do not select on the new orders."""
    targets = [v for v in play.volleys(lines) if v["seat"] == seat]
    return dict(contacts=len(targets), first_ms=targets[0]["ms"] if targets else None,
                guard_towers=sum(v["type"].startswith("b_guard_tower_") for v in targets))


def replacements(lines, seat, end):
    """Find a move after a matching attack selection at the same game time."""
    previous, found = set(), Counter()
    stamp = None
    for line in lines:
        if f" p{seat} next next.cmd " not in line:
            continue
        event = play.pressure.EVENT.match(line)
        ms = int(event[1])
        if ms >= end:
            break
        if stamp != ms:
            previous.clear()
            stamp = ms
        body = event[5]
        if not body.startswith(("attack ", "move ")):
            continue
        d = play.KV(body)
        if d["result"] != "ok":
            continue
        ids = (d["first"], d["ids"], int(d["n"]))
        if body.startswith("attack "):
            previous.add(ids)
        elif ids in previous:
            previous.remove(ids)
            found.update(events=1, members=ids[-1])
    return dict(attack_then_move=found["events"], moved_members=found["members"])


def first_move(lines, seat, original, start, end):
    """Follow only the first named member in a changed move, in either game."""
    out = dict(member=None, selected=None, lead_move=0, lead_attack=0, lead_target=None,
               lead_overwrite=0, follow_ms=0, first_hit=None, dealt=0, to_target=0, received=0, died=0)
    if not original or not original.startswith("move "):
        return out
    fields = play.KV(original)
    if fields["result"] != "ok" or start is None or end <= start:
        return out
    unit = fields["first"]
    stop = min(start+60_000, end)
    out.update(member=unit, selected=int(fields["n"]), follow_ms=stop-start)
    for line in lines:
        if " combat hit " not in line and " cp unit.death " not in line and " next next.cmd " not in line:
            continue
        e = play.pressure.EVENT.match(line)
        if not e or int(e[1]) < start:
            continue
        ms, player = int(e[1]), int(e[2])
        if ms >= stop:
            break
        if unit not in line:
            continue
        body = e[5].partition(" |")[0]
        d = play.KV(body)
        if ms == start:
            if (player == seat and e[4] == "next.cmd" and body.startswith(("move ", "attack "))
                    and d["result"] == "ok" and d["first"] == unit):
                if body.startswith("attack "):
                    out["lead_attack"] += 1
                    out["lead_target"] = d["a"]
                else:
                    out["lead_move"] += 1
                    if out["lead_target"] is not None:
                        out["lead_overwrite"] += 1
        elif e[4] == "hit":
            if player == seat and d["source"] == unit and int(d["owner"]) == 3-seat:
                if out["first_hit"] is None:
                    out["first_hit"] = ms-start
                out["dealt"] += int(d["hp"])
                if out["lead_target"] == d["victim"]:
                    out["to_target"] += int(d["hp"])
            elif player == 3-seat and d["victim"] == unit and int(d["owner"]) == seat:
                out["received"] += int(d["hp"])
        elif player == seat and e[4] == "unit.death" and d["id"] == unit:
            out["died"] = 1
    return out


def combat(lines, seat, end):
    volleys = [v for v in play.volleys(lines, before=end) if v["seat"] == seat]
    targeted = {v["target"] for v in volleys if v["hits"] and v["type"].startswith("b_guard_tower_")}
    guns = {str(v["gun"]) for v in volleys}
    losses = [v for v in play.gun_losses(lines) if v["seat"] == seat and v["loss_ms"] < end]
    stats = Counter()
    for _, who, verb, body, d in escort.events(lines, end):
        if who == seat:
            if verb == "next.print" and body.startswith("fort.withdraw "):
                stats.update(withdrawals=1, withdrawn=int(d["n"]))
            if (verb in ("unit.death", "next.death") and d["unit"] != "pathpoint"
                    and d["killer"].startswith(f"{3-seat}:b_guard_tower_")):
                stats.update(fallen=1, fallen_workers=d["unit"] in play.pressure.CITIZENS)
        elif (who == 3-seat and verb == "building.lost" and d["last_owner"] == str(seat)
              and d["built"] == "1" and d["unit"].startswith("b_guard_tower_")):
            stats.update(towers_taken=1, attacked_taken=d["id"] in targeted, last_by_gun=d["last"] in guns)
    out = dict(salvos=len(volleys), guns_dead=len(losses), towers_hit=len(targeted),
               gun_on_tower=sum(v["damage"] for v in volleys if v["type"].startswith("b_guard_tower_")),
               gun_received=sum(v["received"] for v in volleys),
               passages=sum(v["passage_ms"] is not None for v in volleys))
    for k in ("withdrawals", "withdrawn", "fallen", "fallen_workers", "towers_taken", "attacked_taken", "last_by_gun"):
        # A single update may leave a bool in a Counter. Keep CSV counts numeric.
        out[k] = int(stats[k])
    return out | replacements(lines, seat, end)


def cases(reader):
    seen = set()
    for r in reader:
        key = tuple(int(r[k]) for k in ("seed", "seat", "offset"))
        if key in seen or key[1] not in (1, 2) or key[2] not in confirm.OFFSETS:
            raise ValueError("duplicate or invalid comparison")
        seen.add(key)
        yield key
    if not seen:
        raise ValueError("no comparisons")


def recent(run, row, lines):
    """Measure metal delivered during the last ten shared minutes, including drop bonuses."""
    series, seat = run.game[2], run.seat
    end, = (i for i, snap in series[seat].items() if snap["ms"] == row["sample_ms"])
    if end < 20:
        return dict(recent_metal=None, enemy_recent_metal=None, metal_gap=None)
    a, b = (series[k][end-20] for k in (seat, 3-seat))
    if a["ms"] != b["ms"] or abs(row["sample_ms"]-a["ms"]-600000) >= 1000:
        raise ValueError("unmatched metal window")
    past = audit.territory.deliveries(lines, seat, a["ms"], dict(
        gathered=a["gathered"], enemy_gathered=b["gathered"], net_advantage=0))
    totals = {}
    for prefix in ("", "enemy_"):
        totals[prefix+"recent_metal"] = sum(row[prefix+k]-past[prefix+k]
                                            for k in ("deposited_gold", "deposited_iron"))
    totals["metal_gap"] = totals["recent_metal"] - totals["enemy_recent_metal"]
    return totals


def improvements(lines, seat):
    # GiveImprovements can spend resources during group creation, before
    # any next.cmd. Compare the purchase, including its class and price.
    tag = f" p{seat} next next.print classic_lua army."
    for line in lines:
        if line.startswith("EE-AI ") and tag in line:
            event = line.split(tag, 1)[1].partition(" |")[0]
            if event.startswith(("improve bought=", "upgrade class=")):
                yield int(line.split()[1]), event


def old_group_line(line, seat):
    """Translate a validated subgroup count back to the former whole-plan field."""
    if f" p{seat} next next.print classic_lua army." not in line or " goal=" not in line:
        return line
    m = re.search(r" size=(\d+) held=(\d+) slots=(\d+) str=.+? airslots=\d+ goal=(\d+) carriers=", line)
    if not m:
        return line
    if int(m[1]) != int(m[2])+int(m[3]):
        raise ValueError("inconsistent army subgroup size")
    tail = line[m.end(1):].replace(f" goal={m[4]} carriers=", " carriers=", 1)
    return line[:m.start(1)] + m[4] + tail


def same_road_report(reference, trial, seat):
    """A rejected candidate can still leave the accepted job unchanged."""
    notice = re.compile(rf"EE-AI (\d+) p{seat} next next\.print classic_lua road\.wait "
                        r"worker=[1-9]\d* site=\d+ from=\d+,\d+ to=\d+,\d+ hit=\d+,\d+ until=(\d+)"
                        r" \| f=\d+ w=\d+ s=\d+ g=\d+ i=\d+")
    kept, seen = [], set()
    for line in trial:
        if match := notice.fullmatch(line.rstrip("\r\n")):
            now, end = map(int, match.groups())
            if now in seen or not now < end <= now + 60_000:
                return False
            seen.add(now)
        else:
            kept.append(line)
    # Job availability and the population forecast must still match.
    return reference == kept


def same_mine_report(reference, trial, seat):
    """A dangerous walk can lower the labor forecast without changing a single order."""
    if len(reference) != len(trial):
        return False
    head = rf"EE-AI (\d+) p{seat} next next\.print classic_lua "
    site = re.compile(head + r"supply\.mines kind=(?:gold|iron|stone) ")
    jobs = re.compile(head + r"labor\.jobs patches=(\d+) (.*) land_target=(\d+) ")
    target = re.compile(head + r"t=\d+ e=\d+ cit=\d+/(\d+) ")
    routes, vacancies, citizens = set(), {}, {}
    for old, new in zip(reference, trial, strict=True):
        if old == new:
            continue
        if m := site.match(new):
            if re.sub(r":route(?=/| )", ":open", new) != old:
                return False
            routes.add(m[1])
        elif (a := jobs.match(old)) and (b := jobs.match(new)):
            if (a[1] in vacancies or new[:b.start(2)] + a[2] + new[b.end(2):b.start(4)]
                    + a[4] + new[b.end(4):] != old):
                return False
            drop = int(a[2]) - int(b[2])
            if drop <= 0 or int(a[4]) - int(b[4]) != drop:
                return False
            vacancies[a[1]] = drop
        elif (a := target.match(old)) and (b := target.match(new)):
            if a[1] in citizens or new[:b.start(2)] + a[2] + new[b.end(2):] != old:
                return False
            citizens[a[1]] = int(a[2]) - int(b[2])
        else:
            return False
    return vacancies.keys() <= routes and vacancies == citizens


def same_battery(reference, trial, seat, seconds=None):
    """Allow a smaller escort count and unpaid requests on the final update only."""
    if len(reference) != len(trial):
        return False
    plan = re.compile(rf"EE-AI \d+ p{seat} next next\.print classic_lua fort\.mix crew=(\d+) "
                      r"had=(\d+) held=(\d+) rams=(\d+) want=(\d+) changes=\d+ ")
    # A different favorite can change the last unpaid request. A unit
    # purchase, stock change or earlier update must still fail this check.
    forecast = re.compile(rf"EE-AI (\d+) p{seat} next next\.print classic_lua t={seconds} e=\d+ "
                          r".*? centres=\d+ need=(-?\d+(?:/-?\d+){4}) adv=")
    changed_forecast = False
    for old, new in zip(reference, trial, strict=True):
        if old == new:
            continue
        if seconds and not changed_forecast and (before := forecast.match(old)):
            after = forecast.match(new)
            if (not after or int(before[1]) // 1000 != seconds
                    or new[:after.start(2)] + before[2] + new[after.end(2):] != old):
                return False
            changed_forecast = True
            continue
        a, b = plan.match(old), plan.match(new)
        if not a or not b or int(a[1]) <= int(b[1]):
            return False
        if new[:b.start(1)] + a[1] + new[b.end(1):] != old:
            return False
        for row in (a, b):
            crew, had, held, rams, want = map(int, row.groups())
            if (crew < max(12, had+held+rams)
                    or want != max(0, min(6, (crew+3)//6)-held)):
                return False
    return True


def opening_rows(runs, army_logs=None):
    """A change to group orders can affect the game before anyone reaches Copper."""
    base, trial = runs
    end = min(max(g.game[2][g.seat]) for g in runs)
    rows = [audit.position(g, end) | audit.compare(g, base, earliest=0) for g in runs]
    if rows[0]["sample_ms"] != rows[1]["sample_ms"]:
        raise ValueError("unmatched game clocks")
    first = rows[1]["order_ms"]
    if army_logs is not None:
        bought = audit.first_order(*(improvements(log, trial.seat) for log in army_logs))[0]
        rows[0]["improve_ms"], rows[1]["improve_ms"] = None, bought
        if bought is not None:
            first = min(first, bought) if first is not None else bought
    if first is not None and any(rows[1][k] is not None and rows[1][k] < first
                                 for k in ("tick_ms", "opponent_ms")):
        raise ValueError("simulation changed before the first group order")
    return rows


def check_reference(original, anchor, pilot):
    """Ensure the pilot actually keeps every private module already in the baseline."""
    for name in original:
        file = "trial_groups.lua" if name == "lib/groups.lua" else name
        if anchor[file] != pilot[file]:
            raise ValueError(f"reference module changed: {name}")


def ranged_focus(anchor, candidate):
    """An isolated targeting comparison must keep the same rally and siege orders."""
    old = b"if g.focus then"
    new = b'if g.focus or (weapon and ranged and c.kind == "soldier") then'
    if anchor.count(old) != 1 or candidate != anchor.replace(old, new):
        raise ValueError("expected only the ranged focus change")


def policies(baseline, trial, modules, offset, from_start, replace_siege, replace_army=False, replace_after=None):
    original = BASELINES[baseline]
    if (baseline, trial) == ("sightNow", "spotNow"):
        if tuple(modules) != original or offset or from_start or replace_siege or replace_army or replace_after:
            raise ValueError("expected only the visible raid destination check")
        return original, original
    if baseline == "nearCrew":
        if (trial != "nearFocus" or tuple(modules) != original or offset or from_start or replace_siege
                or replace_army or replace_after):
            raise ValueError("expected only the ranged focus change")
        return original, original
    if replace_after:
        # The live training trials already have the tower dodge on both sides.
        if baseline == "oreSlot" and trial == "guardHire":
            original = ("units.lua",)
        # The post-Copper planner trials use the typed departure log on both sides.
        orders = replace_after == "army.lua" and baseline in (
            "receipt", "crewGuns", "crewLate", "fieldLine", "escortRatio", "shipPair", "helpBattery")
        opening = (baseline in ("steadyLabor", "turnMiner", "logRiders", "earlyChase", "lightTower", "stockWaveMeet")
                   and replace_after == "militia.lua")
        if (trial == baseline or replace_siege or replace_army or from_start != opening or (opening and offset) or
                (not orders and replace_after not in ("units.lua", "militia.lua")) or
                replace_after not in original or tuple(modules) != (replace_after,)):
            raise ValueError("only replace a single existing orders, units or militia module on its reference clock")
        return original, original
    if replace_army:
        if (trial == baseline or replace_siege or not from_start or offset or
                "army.lua" not in original or tuple(modules) != ("army.lua",)):
            raise ValueError("only replace an existing army planner from the start")
        return original, original
    if replace_siege:
        # A trial can introduce the private group controller, or keep it
        # fixed and supply attack observations from the army script.
        extra = tuple(modules[1:])
        addition = "army.lua" if "lib/groups.lua" in original else "lib/groups.lua"
        if (baseline == trial or "siege.lua" not in original or not modules or modules[0] != "siege.lua"
                or extra not in ((), (addition,)) or set(extra) & set(original) or from_start):
            raise ValueError("only replace an existing siege module after Copper")
        return original, original + extra
    if trial == baseline or set(modules) & set(original) or len(set(modules)) != len(modules):
        raise ValueError("expected a separate treatment on top of the reference policy")
    general_orders = set(modules) - {"siege.lua"} == {"lib/groups.lua"}
    opening = (baseline == "home" and tuple(modules) in (
        ("militia.lua",), ("econ.lua",), ("civ.lua",), ("resource.lua", "econ.lua", "militia.lua"))
        or (baseline == "home" and trial in (
            "stoneReserve", "stoneSlack", "stoneShielded", "stoneCredit", "stoneResponse")
            and tuple(modules) == ("civ.lua", "units.lua"))
        or (baseline == "stoneColumn" and trial in ("stoneShielded", "stoneCredit", "stoneResponse")
            and tuple(modules) == ("units.lua",))
        or (baseline == "safePlots" and tuple(modules) == ("units.lua",))
        or stone_receipt(baseline, trial, modules) or stone_screen(baseline, trial, modules)
        or (tuple(modules) == ("resource.lua",) and (baseline, trial) in (
            ("home", "stoneTrees"), ("stockWave", "waveTrees"), ("stockWaveMeet", "meetTrees"))))
    if from_start and (offset or not (general_orders or opening or tuple(modules) == ("army.lua",))):
        raise ValueError("only test general group orders, militia, mine staffing, ages or army planning from the opening "
                         "without extra draws")
    return original, original + tuple(modules)


def stone_receipt(baseline, trial, modules):
    return (tuple(modules) == ("units.lua",) and (
        baseline == "home" and trial in ("stockGuard", "stockField", "stockWave", "stockRally", "stockRecover")
        or baseline == "steadyIron" and trial in ("stoneGuard", "stoneField", "stoneWave", "stoneRally", "stoneRecover")))


def stone_screen(baseline, trial, modules):
    return (tuple(modules) == ("militia.lua",)
            and baseline in ("home", "stockField", "stockWave", "stoneField", "stoneWave")
            and trial in (baseline+"Pause", baseline+"Meet", baseline+"Post", baseline+"Shield"))


def passive_marker(baseline, trial, modules):
    """Permit a named decision log when neither side's orders changed."""
    if baseline == "home" and tuple(modules) == ("civ.lua",) and trial in ("oreTown", "oreCapital"):
        return "trial.mine"
    if baseline == "home" and tuple(modules) == ("units.lua",) and trial in (
            "watchLate", "watchBronze", "bowSight", "bowRule", "squadBow", "shieldBow"):
        return "watch.mix"
    if baseline == "home" and tuple(modules) == ("army.lua", "lib/groups.lua") and trial in (
            "rateSites", "oldSites"):
        return "raid.offer"
    # The lead weapon may already be firing on the tower, in which
    # case keeping its aim adds no command. Still compare every tick.
    if tuple(modules) == ("siege.lua",) and (baseline, trial) in (
            ("home", "keepCrew"), ("splitPosts", "splitCrew")):
        return "fort.cover"
    # A distant candidate may also have lost the ordinary target ranking.
    if tuple(modules) == ("lib/groups.lua",) and baseline == "home" and trial in (
            "stayGuns", "stayCrew", "waitCrew", "nearCrew", "nearFocus",
            "freeRiders", "ahead", "cutOff", "peek"):
        return "fort.cover"
    if tuple(modules) == ("lib/groups.lua",) and baseline == "home" and trial in ("wing", "outrun"):
        return ("fort.cover", "fort.wing")
    if tuple(modules) == ("econ.lua",) and baseline == "home" and trial in ("plotAudit", "plotCrew"):
        return "forage.drop"
    if stone_screen(baseline, trial, modules):
        return "militia.assemble"
    if tuple(modules) == ("units.lua",):
        if stone_receipt(baseline, trial, modules):
            return "defense.stone"
        if baseline == "pikeLine" and trial == "bankWood":
            return "fort.lumber"
        if baseline == "lightTower" and trial in ("oreStand", "oreIdle", "oreStep", "oreSlot",
                                                   "idleStep", "oreHead", "oreSingle"):
            return "defense.thin"
        if baseline == "home" and trial in ("oreSlot", "oreStand", "oreSingle"):
            return "defense.thin"
        if baseline == "clearHire" and trial in ("clearIdle", "clearSingle"):
            return "defense.thin"
        if baseline == "oreSingle" and trial in ("copperSync", "copperForce"):
            return "defense.copper"
        if (baseline, trial) in (("lightTower", "workerPace"), ("earlyChase", "payPace")):
            return ("budget.target", "budget.offer")
        if baseline == "freeFoot" and trial in ("wagePace", "wageMines", "wageVacancy"):
            return ("budget.target", "budget.offer")
    return None


def pending_trainer(reference, trial, seat, *, barracks_only=False):
    """Reconcile earlier unpaid requests, one per trainer, until the reference catches up."""
    prefix = rf"EE-AI \d+ p{seat} next next\.print classic_lua "
    queue = re.compile(prefix + r"build\.queue (b_barracks|b_stable|b_archery_range|b_siege_factory) e=\d+ \| .+")
    wood = re.compile(prefix + r"(?:demand t1=|t=\d+ .* need=)-?\d+/(-?\d+)/")
    starts = re.compile(prefix + r"build\.start (\S+) ")
    pending = {}
    matched = set()
    i = 0
    for line in trial:
        while pending and i < len(reference):
            other = queue.fullmatch(reference[i].rstrip("\r\n"))
            if not other or other[1] not in pending:
                break
            del pending[other[1]]
            matched.add(other[1])
            i += 1
        start = starts.match(line)
        if start:
            if start[1] in pending:
                return False
            matched.discard(start[1])
        if i < len(reference) and line == reference[i] and not (pending and wood.match(line)):
            i += 1
            continue
        request = queue.fullmatch(line.rstrip("\r\n"))
        if request:
            trainer = request[1]
            if trainer in pending or trainer in matched or (barracks_only and trainer != "b_barracks"):
                return False
            cost = list_price = escort.exchange.prices(components=(3,))[trainer]
            if not cost or cost != escort.exchange.prices()[trainer]:
                return False
            # The buildings discount in dbcivilization.yaml applies to
            # construction demand as well as the eventual payment.
            if any(item.startswith("EE-GAME ") and f" p{seat} civ " in item
                   and "civ_bldgs_walls_towers.cost" in audit.LOG.kv(item).get("upgrades", "").split(",")
                   for item in reference[:i]):
                cost = cost * 85 // 100
            pending[trainer] = (list_price, cost)
            continue
        demand = wood.match(line)
        if not pending or not demand or i == len(reference):
            return False
        # build.queue adds units.ledger_cost to needs, while t1 records
        # units.cost, including the player's building discount.
        index = 0 if " classic_lua t=" in line else 1
        wood_debt = sum(prices[index] for prices in pending.values())
        before = line[:demand.start(1)] + str(int(demand[1])-wood_debt) + line[demand.end(1):]
        if before != reference[i]:
            return False
        i += 1
    return i == len(reference)


def same_column(reference, trial, seat):
    """A column can die before issuing the first move toward a new destination."""
    if len(reference) != len(trial):
        return False
    note = re.compile(rf"EE-AI (\d+) p{seat} next next\.print classic_lua army\."
                      r"(task|roster) id=(\d+) (mission=2 territory|lost=\d+) at=(\d+,\d+) units=")
    changes = {}
    for before, after in zip(reference, trial):
        if before == after:
            continue
        a, b = note.match(before), note.match(after)
        if not a or not b or a.groups()[:4] != b.groups()[:4] or before[a.end():] != after[b.end():]:
            return False
        key, coords = (a[1], a[3]), (a[5], b[5])
        if a[2] == "task" and a[4] == "mission=2 territory" and key not in changes:
            changes[key] = coords
        elif a[2] != "roster" or not a[4].startswith("lost=") or changes.get(key) != coords:
            return False
    return True


def same_reserve(reference, trial, seat, *, fixed=False):
    """Only the desired mix may differ on an otherwise identical purchase."""
    marker = re.compile(rf"EE-AI (\d+) p{seat} next next\.print classic_lua watch\.mix ")
    receipts = re.compile(rf"EE-AI (\d+) p{seat} next next\.print classic_lua army\.refill ")
    quota = re.compile(r" (want|target)=\d+(?= )")
    at = None
    index = 0
    for line in trial:
        change = marker.match(line)
        if change:
            at = change[1]
            continue
        if index >= len(reference):
            return False
        original = reference[index]
        index += 1
        if line != original:
            order = receipts.match(line)
            if fixed or not order or order[1] != at or quota.sub(r" \1=", line) != quota.sub(r" \1=", original):
                return False
            if quota.findall(original) != ["want", "target"] or quota.findall(line) != ["want", "target"]:
                return False
    return index == len(reference)


def compare(root, seed, seat, offset, trial, baseline, modules, seen, require_contact, from_start=False,
            replace_siege=False, replace_army=False, replace_after=None, seconds=9000):
    original, changed = policies(baseline, trial, modules, offset, from_start, replace_siege, replace_army, replace_after)
    runs = [audit.load(root, seed, arm, files, offset, seen, keep_openings=True, from_start=from_start)
            for arm, files in ((baseline, original), (trial, changed))]
    if seconds not in HORIZONS or any(g.seat != seat or g.seconds != seconds for g in runs):
        raise ValueError("wrong seat or game duration")
    logs = [list(audit.LOG.path_lines(g.path/"game.log")) for g in runs]
    activity = plan(logs[0], seat)
    if require_contact and not activity["contacts"]:
        raise ValueError("selected a game without a reference volley")
    army_plan = from_start and tuple(modules) == ("army.lua",)
    rows = opening_rows(runs, logs if army_plan else None) if from_start else list(audit.score(runs, versus=baseline))
    if rows[1].get("order_ms") is None and rows[1].get("improve_ms") is None:
        if (baseline, trial, tuple(modules)) == ("home", "townGoal", ("army.lua",)):
            if ((runs[0].path/"ticks").read_bytes() != (runs[1].path/"ticks").read_bytes()
                    or not same_column(*logs, seat)):
                raise ValueError("changed more than an unissued land destination")
        elif (baseline, trial, tuple(modules)) == ("home", "roadCrew", ("resource.lua", "militia.lua")):
            if ((runs[0].path/"ticks").read_bytes() != (runs[1].path/"ticks").read_bytes()
                    or not same_road_report(*logs, seat)):
                raise ValueError("changed more than the mining road report")
        elif (baseline, trial, tuple(modules)) == ("home", "mineRoad", ("resource.lua", "militia.lua")):
            if ((runs[0].path/"ticks").read_bytes() != (runs[1].path/"ticks").read_bytes()
                    or not same_mine_report(*logs, seat)):
                raise ValueError("changed more than mine availability and the matching labor forecast")
        elif passive_marker(baseline, trial, modules) == "watch.mix":
            if ((runs[0].path/"ticks").read_bytes() != (runs[1].path/"ticks").read_bytes()
                    or not same_reserve(*logs, seat, fixed=trial in ("squadBow", "shieldBow"))):
                raise ValueError("reserve changed more than the reported training quota")
        elif army_plan and not replace_army:
            # These two replays carry different trace formats. Keep the
            # full log, including all other fields on the changed lines.
            if ((runs[0].path/"ticks").read_bytes() != (runs[1].path/"ticks").read_bytes() or
                    logs[0] != [old_group_line(line, seat) for line in logs[1]]):
                raise ValueError("army control failed to repeat")
        elif (tuple(modules) == ("army.lua",) and
              (baseline, trial) in (("visibleSingle", "noMachine"), ("lineTwo", "linePair"),
                                    ("freeFoot", "fieldGuard"), ("freeFoot", "fieldLine"))):
            if ((runs[0].path/"ticks").read_bytes() != (runs[1].path/"ticks").read_bytes()
                    or not same_battery(*logs, seat, seconds)):
                raise ValueError("favorite trial changed more than the crew count or final unpaid demand")
        elif (tuple(modules) == ("units.lua",) and (
                baseline == "oreSingle" and trial in ("landTrainers", "backTrainers", "lineBarracks", "trainFoot")
                or baseline == "visibleFree" and trial in ("freeTrainers", "freeFoot"))):
            if ((runs[0].path/"ticks").read_bytes() != (runs[1].path/"ticks").read_bytes() or
                    not pending_trainer(*logs, seat, barracks_only=trial in ("lineBarracks", "trainFoot", "freeFoot"))):
                raise ValueError("different game before the replacement building was started")
        else:
            # An unaffordable order may not have started even without
            # the hold. Keep all commands and simulation checks exact.
            audit.check_replay(runs[1], runs[0].path, observation=passive_marker(baseline, trial, modules))
    anchor, pilot = [audit.verified_modules(g.path/"scripts", seat) for g in runs]
    if (baseline, trial) == ("sightNow", "spotNow"):
        # These two snapshots differ only in tower_near and its one caller.
        if (anchor["trial_groups.lua"], pilot["trial_groups.lua"]) != (
            "13c899ccf77a0d4362b61d52b73c09b81b309435b2a36bbad41eb82a3035491f",
            "f78677cfd99a93622d5bf20d0c07a201ed6efc00694fb445eccc5b70dc9ae7d9",
        ):
            raise ValueError("unexpected tower or raid orders")
        check_reference((name for name in anchor if name != "trial_groups.lua"), anchor, pilot)
        original = ()
    elif baseline == "nearCrew":
        script = Path("scripts") / audit.bank.duel.ENGINES[seat-1] / "trial_groups.lua"
        ranged_focus(*[(run.path/script).read_bytes() for run in runs])
        check_reference((name for name in anchor if name != "trial_groups.lua"), anchor, pilot)
        original = ()
    elif "lib/groups.lua" in modules:
        anchor = audit.private_reference(runs[0].path/"scripts"/audit.bank.duel.ENGINES[seat-1], anchor)
    if replace_siege or replace_army or replace_after:
        changed_file = replace_after or ("army.lua" if replace_army else "siege.lua")
        if anchor[changed_file] == pilot[changed_file]:
            raise ValueError(f"the {changed_file} module did not change")
        original = tuple(name for name in original if name != changed_file)
    check_reference(original, anchor, pilot)
    prices = escort.exchange.prices()
    ships = confirm.battles.classes(escort.exchange.TREE.with_name("dbobjects.csv"))
    for run, row, lines in zip(runs, rows, logs, strict=True):
        losses = confirm.military(lines, row, prices, ships)
        # If neither player reached Copper the scorer supplies a
        # replay-checked position without order difference fields.
        lead = first_move(lines, seat, rows[1].get("original"), rows[1].get("order_ms"), row["sample_ms"])
        yield row | activity | losses | recent(run, row, lines) | combat(lines, seat, row["sample_ms"]) | lead


def map_effects(rows, baseline, trial, metrics):
    """Each map votes once after averaging the same draws in both seats."""
    games, layout = {}, {}
    for r in rows:
        n, s, i = (int(r[key]) for key in ("seed", "seat", "offset"))
        key = (n, s, i, r["policy"])
        if key in games or s not in (1, 2) or i < 0 or r["policy"] not in (baseline, trial):
            raise ValueError(f"unexpected game {key}")
        games[key] = r
        layout.setdefault(n, set()).add((s, i))
    draws = {i for pairs in layout.values() for s, i in pairs}
    expected = {(s, i) for s in (1, 2) for i in draws}
    if (len(layout) < 2 or 0 not in draws or any(pairs != expected for pairs in layout.values())
            or len(games) != 2 * len(expected) * len(layout)):
        raise ValueError("need a complete set of matched games in both seats for every map")
    pairs = [(games[n, s, i, baseline], games[n, s, i, trial])
             for n in sorted(layout) for s, i in sorted(expected)]
    if any(a["sample_ms"] != b["sample_ms"] for a, b in pairs):
        raise ValueError("unequal clocks")
    for metric in metrics:
        totals = [sum(int(pair[j][metric]) for pair in pairs) for j in (0, 1)]
        changes = [int(b[metric]) - int(a[metric]) for a, b in pairs]
        size = len(expected)
        maps = [mean(changes[k:k+size]) for k in range(0, len(pairs), size)]
        dropped = [(sum(maps) - v) / (len(maps) - 1) for v in maps]
        yield dict(metric=metric, pairs=len(pairs), maps=len(maps), base=totals[0], trial=totals[1],
                   average=round(mean(maps), 3), median_pair=round(median(changes), 3),
                   median_map=round(median(maps), 3), min_without_one=round(min(dropped), 3),
                   max_without_one=round(max(dropped), 3), higher=sum(v > 0 for v in maps),
                   lower=sum(v < 0 for v in maps))


def finishes(rows, banks, longer, *, all_caps=False):
    """Resolve one-sided limits or all unfinished games, requiring a verified replay in each case."""
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        if a["policy"] == b["policy"] or any(a[k] != b[k] for k in ("seat", "seed", "offset", "sample_ms")):
            raise ValueError("unmatched finish")
        if not all_caps and a["result"] == b["result"]:
            continue
        for row in (a, b):
            if row["result"] != "cap":
                continue
            seat = int(row["seat"])
            run = SimpleNamespace(arm=row["policy"], seed=int(row["seed"]), seat=seat,
                                  path=panel.folder_for(banks[0], row, banks[1]))
            yield dict(seed=run.seed, seat=seat, offset=row["offset"], policy=run.arm,
                       **winners.checked_finish(run, longer[seat-1]))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path, nargs=2, help="first and second seat banks containing both policies")
    p.add_argument("pairs", type=Path, help="CSV with seed, seat, offset")
    p.add_argument("output", type=Path)
    p.add_argument("--trial", required=True)
    p.add_argument("--seconds", type=int, choices=HORIZONS, default=9000,
                   help="require the same configured horizon for both policies")
    p.add_argument("--baseline", choices=tuple(BASELINES), default="livegun")
    p.add_argument("--modules", nargs="+", required=True,
                   choices=("siege.lua", "army.lua", "units.lua", "militia.lua", "build.lua",
                            "spears.lua", "resource.lua", "econ.lua", "civ.lua", "explore.lua", "lib/groups.lua"))
    p.add_argument("--require-contact", action="store_true")
    p.add_argument("--from-start", action="store_true", help="compare opening decisions from Prehistoric without extra draws")
    p.add_argument("--replace-army", action="store_true", help="compare two private army.lua planners from the start")
    after = p.add_mutually_exclusive_group()
    after.add_argument("--replace-militia", action="store_const", const="militia.lua", dest="replace_after",
                       help="compare two private militia.lua defenses on the reference policy's clock")
    after.add_argument("--replace-orders", action="store_const", const="army.lua", dest="replace_after",
                       help="change land orders after Copper with departure rosters on both sides")
    after.add_argument("--replace-units", action="store_const", const="units.lua", dest="replace_after",
                       help="compare two private units.lua production rules after Copper")
    p.add_argument("--replace-siege", action="store_true", help="replace siege.lua, optionally adding lib/groups.lua")
    p.add_argument("--effects", type=Path, help="summarize a balanced set of both seats by map")
    p.add_argument("--longer", nargs=2, type=Path, help="seat banks at 300 minutes for one-sided time limits")
    p.add_argument("--all-caps", action="store_true", help="also verify continuations of mutual time limits")
    a = p.parse_args()
    if a.all_caps and not a.longer:
        p.error("--all-caps needs --longer")
    if a.longer and a.seconds != 9000:
        p.error("--longer needs the 9,000 second panel")
    seen = {1:{}, 2:{}}
    with a.pairs.open(newline="") as source:
        rows = [r for n, s, i in cases(csv.DictReader(source))
                for r in compare(a.root[s-1], n, s, i, a.trial, a.baseline, a.modules, seen[s],
                                 a.require_contact, a.from_start, a.replace_siege, a.replace_army, a.replace_after, a.seconds)]
    panel.write(a.output, rows)
    if a.longer:
        later = list(finishes(rows, a.root, a.longer, all_caps=a.all_caps))
        panel.write(a.output.with_suffix(".finishes.csv"), later,
                    ["seed", "seat", "offset", "policy", "final_result", "final_ms",
                     "verified_events", "verified_ticks"])
    if a.effects:
        metrics = ("attack_then_move", "moved_members", "withdrawals", "withdrawn", "fallen", "fallen_workers",
                   "gun_on_tower", "towers_taken", "last_by_gun", "guns_dead", "workers", "army",
                   "land_combat_deaths", "enemy_land_combat_deaths", "military_exchange", "metal_gap",
                   "deposit_net_advantage")
        panel.write(a.effects, list(map_effects(rows, a.baseline, a.trial, metrics)))
    print(len(rows)//2, "verified pairs")


if __name__ == "__main__":
    main()
