"""Score one Classic release on fixed maps, swapping controllers while keeping the seats intact."""
import argparse
import csv
from collections import Counter
from contextlib import contextmanager, nullcontext
from hashlib import sha256
import json
from math import comb
from pathlib import Path
from random import Random
import re
import shutil
from statistics import mean, median
import subprocess
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE / "pilots/recovery")]
import classic_generations as generations
import crew_step
import defense_reach as reach
import labor
import woodline_alerts

panel = generations.panel
duel = panel.duel
bank = panel.local_bank
PRIOR_SLOTS = ((1, "mirror"), (1, "prior"), (2, "prior"))
SLOTS = PRIOR_SLOTS + ((1, "anchor"), (2, "anchor"))
MINUTES = (90, 120, 150)


def read(path):
    return json.loads(path.read_text())


def write(path, rows):
    fields = list(dict.fromkeys(key for row in rows for key in row))
    with path.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def outcome(report, seat):
    value = bank.outcome(report)
    if seat == 2:
        value = {"win": "loss", "loss": "win"}.get(value, value)
    return value


def expected(root, role, seat):
    """Recreate the two private namespaces before checking every staged byte."""
    common = root / ("anchor" if role == "anchor" else "prior")
    current = root / "current" if role != "mirror" else None
    with tempfile.TemporaryDirectory() as tmp:
        scripts = Path(tmp) / "scripts"
        # The oldest player predates some modules. At play time pair.prepare
        # fills those paths from the checkout used for the release. Recreate
        # those bytes from its frozen Classic directory, even when unused.
        base = Path(tmp) / "base"
        shutil.copytree(root / "current", base)
        shutil.copytree(common, base, dirs_exist_ok=True)
        duel.pair.prepare(scripts, current, candidate_engine=duel.ENGINES[seat - 1], common=base)
        return duel.pair.fingerprint(common), duel.pair.fingerprint(current), manifest(scripts)


def manifest(folder):
    return {p.relative_to(folder).as_posix(): sha256(p.read_bytes()).hexdigest()
            for p in folder.rglob("*") if p.is_file()}


def settings(folder, seed, seat, spec):
    cfg = read(folder / "config.json")
    common, current, scripts = spec
    if (cfg.pop("candidate_seat", 1) != seat or cfg.pop("common") != common or
            cfg.pop("candidate") != current or cfg["seeds"] != [seed] or cfg["seconds"] != 18000 or
            cfg["local_player_limits"] or cfg["civ"] or cfg["opponent_civ"] or
            cfg.get("switches") != {"EE_AI_EXP": "deposits,spending"}):
        raise ValueError(f"incorrect settings in {folder}")
    if manifest(folder / "scripts") != scripts:
        raise ValueError(f"staged files differ from the declared players in {folder}")
    return cfg


def recent_metal(lines, samples, seat, minute, end):
    """Compare actual gold and iron receipts at the two sample boundaries."""
    clock = samples[seat]
    if minute * 60000 >= end:
        return None
    if 2 * minute not in clock:
        if end < minute * 60000 + 1000:
            return None
        raise ValueError("missing metal observation")
    if clock[2 * minute]["ms"] >= end:
        return None

    def balance(index):
        own, other = clock[index], samples[3-seat][index]
        at = own["ms"]
        if not 0 <= at - index * 30000 < 1000 or at != other["ms"]:
            raise ValueError("mismatched metal sample clocks")
        score = dict(gathered=own["gathered"], enemy_gathered=other["gathered"], net_advantage=0)
        totals = panel.territory_rows.deliveries(lines, seat, at, score)
        return sum(totals["deposited_" + k] - totals["enemy_deposited_" + k] for k in ("gold", "iron"))

    return balance(2 * minute) - balance(2 * minute - 20)


def failure(folder):
    with (folder / "log").open(errors="replace") as source:
        return next((s.strip() for s in source if "SIM next.error" in s or "budget_exceeded" in s), "")


PACE_MINUTES = (60, 75, 90)


def armed_land(lines, seat, end):
    """Keep the AI's land count separate from the broader game census."""
    result = {}
    for line in lines:
        if " next next.view " not in line or not (trace := bank.TRACE.match(line)):
            continue
        if int(trace[2]) != seat or not trace[3].startswith("next next.view "):
            continue
        ms = int(trace[1])
        minute, offset = divmod(ms, 60000)
        if minute not in PACE_MINUTES or offset >= 1000 or ms >= end:
            continue
        if minute in result:
            raise ValueError(f"duplicate armed land report for player {seat} at minute {minute}")
        count, strength = map(int, duel.game_log.kv(trace[3])["army"].split("/"))
        result[minute] = ms, count, strength
    return result


def stranded(series):
    """Lower bound using only consecutive samples with no land workers or buildings."""
    since = last = None
    for sample in series:
        last = sample["ms"]
        if sample["workers"] or sample["buildings"]:
            since = None
        elif since is None:
            since = sample["ms"]
    return last - since if since is not None else 0


def game(folder, seed, seat, role, config):
    """A time cap remains unresolved even if one side has only one unit."""
    row = dict(seed=seed, seat=seat, opponent=role, resources=config.get("resources", "low"))
    error = failure(folder)
    if error:
        return dict(row, result="error", error=error)
    report = duel.copper.read_result(folder)
    end = report["game_ms"]
    result = outcome(report, seat)
    setup = dict(seed=seed, pt_rate=44, computers=1, game_seconds=18000, cheats="none", sets=[],
                 personality="balanced", engine="classic_lua", local_ai="classic_alt",
                 no_human_defeat=False, human_out=False, local_civ="", opponent_civ="")
    if (not all(report["setup"][k] == v for k, v in setup.items()) or
            (result == "cap" and not 0 <= end - 18000000 < 1000)):
        raise ValueError(f"incorrect report in {folder}")
    ticks = (folder / "ticks").read_bytes()
    if not ticks.endswith(b"\n") or f" ms={end} ".encode() not in ticks.splitlines()[-1]:
        raise ValueError(f"recording ended early in {folder}")
    row.update(result=result, end_ms=end, trajectory=sha256(ticks).hexdigest())
    path = folder / "game.log"
    head, players, samples, _ = duel.read(path)
    if (head["map"] != "Continental" or head["size"] != "1" or head["difficulty"] != "1" or
            int(head["seed"]) != seed or any(samples[p][0]["epoch"] for p in (1, 2))):
        raise ValueError(f"wrong map, start or difficulty in {folder}")
    lines = [s for s in duel.game_log.path_lines(path)
             if " - deposit " in s or " cp start " in s or " next next.view " in s or s.startswith("EE-GAME ")]
    for minute in MINUTES:
        row[f"metal_{minute}"] = recent_metal(lines, samples, seat, minute, end)
    for side, prefix in ((seat, ""), (3-seat, "enemy_")):
        timeline = samples[side]
        if duel.initial(timeline[0]) != duel.STARTING_STOCK[row["resources"]]:
            raise ValueError(f"wrong starting stock in {folder}")
        row[prefix + "civilization"] = players[side]["civ"]
        land = armed_land(lines, side, end)
        for minute in PACE_MINUTES:
            stamp, count, strength = land.get(minute, (None, None, None))
            row[f"{prefix}armed_ms_{minute}"] = stamp
            row[f"{prefix}armed_land_{minute}"] = count
            row[f"{prefix}land_strength_{minute}"] = strength
            sample = timeline.get(2 * minute)
            for k in ("workers", "army", "epoch"):
                row[f"{prefix}{k}_{minute}"] = sample[k] if sample and sample["ms"] < end else None
        final = timeline[max(timeline)]
        for k in ("workers", "army", "boats", "buildings", "epoch", "strength"):
            row[prefix + k] = final[k]
        row[prefix + "stranded_ms"] = stranded(timeline.values())
    return row


def paid_citizens(lines, seat, start, stop):
    """Measure orders, not requests. Preserve repeated orders in the same callback."""
    for ms, verb, body in crew_step.cover.events(lines, seat, stop - 1):
        if ms >= start and verb == "next.cmd" and accepted_hire(body):
            yield ms, int(crew_step.cover.kv(body)["n"])


def accepted_hire(command):
    if not command.startswith("train "):
        return False
    fields = crew_step.cover.kv(command)
    return fields["result"] == "ok" and fields["a"] in labor.CITIZENS


def hire_summary(lines, seat, at, stop):
    paid = list(paid_citizens(lines, seat, at, stop))
    return dict(next_hire_ms=paid[0][0]-at if paid else None,
                orders_1=sum(n for ms, n in paid if ms < at + 60000))


def farm_crew(lines, seat, ms, command):
    """A note from a different move on the same turn cannot identify the crew."""
    if not command.startswith("move ") or not any(" classic_lua fields.pull " in line for line in lines):
        return ()
    previous = None
    for at, verb, body in crew_step.cover.events(lines, seat, ms):
        if at != ms:
            continue
        if previous == command and verb == "next.print" and body.startswith("classic_lua fields.pull "):
            note = crew_step.cover.kv(body)
            ids = tuple(map(int, note["ids"].split(",")))
            move = crew_step.cover.kv(command)
            digest = crew_step.cover.retreat_audit.fingerprint(ids)
            if (not 1 <= len(ids) <= 6 or len(set(ids)) != len(ids) or int(move["n"]) != len(ids)
                    or int(move["first"]) != ids[0] or move["ids"] != digest or move["result"] != "ok"
                    or note["to"] != move["a"] + "," + move["b"]):
                raise ValueError(f"invalid farm crew or move receipt at {ms}")
            return ids
        previous = body if verb == "next.cmd" else None
    return ()


def crew_windows(lines, seat, start, end, ids):
    """Keep a complete short observation even when the ten-minute window is censored."""
    result = dict.fromkeys(("crew_dead_1", "crew_dead_5", "crew_dead_10", "crew_lost_5", "crew_off_map_5",
                            "crew_wood_5", "crew_nonwood_5"))
    if ids and start is not None:
        for minutes in (1, 5, 10):
            stop = start + minutes * 60000
            if stop <= end:
                window = crew_step.cover.outcomes(lines, seat, start, stop - 1, ids)
                result[f"crew_dead_{minutes}"] = window["combat_dead"]
                if minutes == 5:
                    result.update(crew_lost_5=window["dead"], crew_off_map_5=window["off_map"],
                                  crew_wood_5=window["wood"], crew_nonwood_5=window["other"])
    return result


def foundation_sites(lines, seat, end):
    """Pair the post-build note with the issued foundation on the same tick."""
    sites = {}
    for line in lines:
        if " classic_lua tower." not in line and " classic_lua trainer.site " not in line:
            continue
        row = line.partition(" |")[0].split(None, 6)
        if (len(row) != 7 or row[0] != "EE-AI" or row[2] != f"p{seat}"
                or row[3:6] != ["next", "next.print", "classic_lua"]
                or not row[6].startswith(("tower.outpost ", "tower.place ", "tower.claim ", "trainer.site "))
                or int(row[1]) > end):
            continue
        note = crew_step.cover.kv(row[6])
        trainer = row[6].startswith("trainer.site ")
        x, y = map(int, note["at" if trainer else "site"].split(","))
        key = int(row[1]), note["id"]
        if key in sites:
            kind = "trainer" if trainer else "tower"
            raise ValueError(f"duplicate {kind} placement receipt")
        sites[key] = f"{x},{y}"
    return sites


def first_order(logs, seat, end):
    # The two arguments of a build command are class and foundation ID.
    # The same builder can place that ID on a different tile. A note on
    # only one side cannot prove that the destination actually changed.
    left, right = (foundation_sites(lines, seat, end) for lines in logs)
    shared = left.keys() & right.keys()

    def orders(lines, sites):
        for ms, order in reach.target_windows.commands(lines, seat, end + 1):
            if shared and order.startswith("build "):
                fields = crew_step.cover.kv(order)
                key = ms, fields.get("b")
                if fields.get("result") == "ok" and key in shared:
                    order += " site=" + sites[key]
            yield ms, order

    return reach.first_order(orders(logs[0], left), orders(logs[1], right))


def first_change(logs, ticks, seat, end):
    """Verify the prefix and report both orders, using an empty string for a missing one."""
    delta, commands = first_order(logs, seat, end)
    crew_step.cover.joined_fights.verify_ticks(*ticks, delta)
    other, _ = first_order(logs, 3-seat, end)
    if other is not None and (delta is None or other < delta):
        raise ValueError("opponent moved first in the matched pair")
    if delta is None:
        return None, "same", (), commands
    recalls = dict(woodline_alerts.recalls(logs[1], seat, delta))
    command = commands[1]
    if farmers := farm_crew(logs[1], seat, delta, command):
        return delta, "farm", farmers, commands
    if delta in recalls and command.startswith("move "):
        group = recalls[delta]
        fields = crew_step.cover.kv(command)
        if (fields["result"] == "ok" and fields["ids"] == crew_step.cover.retreat_audit.fingerprint(group)
                and int(fields["n"]) == len(group) and int(fields["first"]) == group[0]):
            return delta, "crew", group, commands
    if command.startswith("garrison "):
        fields = crew_step.cover.kv(command)
        if fields.get("result") == "ok":
            select = f"EE-AI {delta} p{seat} next next.print classic_lua town.copper store={fields['a']} "
            if any(line.startswith(select) for line in logs[1]):
                return delta, "copper", (), commands
    if accepted_hire(command):
        return delta, "hire", (), commands
    if accepted_hire(commands[0]):
        return delta, "prior_hire", (), commands
    return delta, "other", (), commands


def copper_crew(lines, seat, end):
    """Follow the first optional Copper site for two minutes in its own game."""
    start = store = wait = None
    crew = set()
    sent = grants = 0
    for ms, verb, body in crew_step.cover.events(lines, seat, end):
        if start is None:
            if verb == "next.print" and body.startswith("classic_lua town.copper "):
                start, store = ms, crew_step.cover.kv(body)["store"]
        elif ms >= start + 120000:
            break
        elif verb == "next.cmd" and body.startswith("garrison "):
            order = crew_step.cover.kv(body)
            if order["a"] == store and order["result"] == "ok":
                sent += int(order["n"])
                # Group orders expose only the first ID and a digest.
                crew.add(int(order["first"]))
        elif verb == "next.garrison_fill":
            fill = crew_step.cover.kv(body)
            if fill["id"] == store and int(fill["done"]):
                grants += int(fill["n"])
        elif verb == "next.print" and body.startswith("classic_lua promote.wait "):
            if crew_step.cover.kv(body)["id"] == store:
                wait = ms - start
    fields = dict(copper_start=start, copper_store=store, copper_sent=None, copper_known=None,
                  copper_grants=None, copper_lost=None, copper_off_map=None, copper_wait_ms=wait)
    if start is not None and start + 120000 <= end:
        crew_result = crew_step.cover.outcomes(lines, seat, start, start + 119999, crew)
        fields.update(copper_sent=sent, copper_known=len(crew), copper_grants=grants,
                      copper_lost=crew_result["combat_dead"], copper_off_map=crew_result["off_map"])
    return fields


def worker_flow(lines, seat, score):
    """Actual metal loads and naval worker losses, ending at the common census."""
    end = score["sample_ms"]
    counts = Counter()
    result = dict(metal_90=None, carried_90=None, bonus_90=None, bronze_90=None)
    bronze = None
    owner = f" p{seat} "
    for line in lines:
        if owner not in line:
            continue
        if line.startswith("EE-GAME ") and (" sample " in line or " epoch to=" in line):
            _, ms, player, event, body = line.split(maxsplit=4)
            if player != f"p{seat}":
                continue
            at = int(ms)
            if event == "epoch" and duel.game_log.kv(body)["to"] == "3":
                bronze = at
            if event != "sample":
                continue
            # A deposit later in this tick belongs to the next interval.
            if 5400000 <= at < 5401000:
                if result["metal_90"] is not None:
                    raise ValueError("duplicate minute 90 observation")
                paid = counts["gold_credited"] + counts["iron_credited"]
                carried = counts["gold_carried"] + counts["iron_carried"]
                result.update(metal_90=paid, carried_90=carried, bonus_90=paid-carried,
                              bronze_90=int(bronze is not None and bronze <= 5400000))
            if at == end:
                break
        elif (" - deposit " in line or ".death unit=" in line) and (trace := bank.TRACE.match(line)):
            if int(trace[2]) != seat or int(trace[1]) > end:
                continue
            body = trace[3]
            if body.startswith("- deposit "):
                bank.pilot_metrics.count_metal_load(counts, body)
            elif ((death := bank.exchange.DEATH.match(body)) and death[1] in ("citizen", "female_citizen")
                  and not duel.game_log.off_map_citizen(body)):
                killer = duel.game_log.kv(body).get("killer", "")
                if killer.startswith(f"{3-seat}:") and killer.endswith(":n"):
                    counts["naval"] += 1
    else:
        raise ValueError(f"missing common census at {end}")
    if end >= 5400000 and result["metal_90"] is None:
        raise ValueError("missing minute 90 observation")
    for resource in ("gold", "iron"):
        if counts[resource + "_credited"] != score["deposited_" + resource]:
            raise ValueError(f"{resource} receipts differ from credited loads")
    bonus = sum(counts[r + "_credited"] - counts[r + "_carried"] for r in ("gold", "iron"))
    return dict(result, bonus=bonus, naval=counts["naval"])


def exchange_less_stored(score):
    """Apply the same store allowance to both sides of the military exchange."""
    return bank.exchange.strategic_exchange(
        score["deposited"] - score["stored"], score["enemy_deposited"] - score["enemy_stored"],
        score["military_cost"], score["enemy_military_cost"])["relative_military_exchange"]


def tower_receipts(base, replay):
    """Recover missing coordinates only from an otherwise identical control game."""
    ticks = (base / "ticks").read_bytes()
    if not ticks or ticks != (replay / "ticks").read_bytes():
        raise ValueError("tower replay has different ticks")
    added = []
    builds = set()
    placement = re.compile(rb"EE-AI (\d+) (p[12]) next next\.print classic_lua tower\.place "
                           rb"id=(\d+) site=\d+,\d+(?: \|[^\r\n]*)?\r?\n?")
    # Keep the original log untouched. Require all its lines in order, including
    # resource samples, both seats' commands and any existing placement notes.
    with (base / "game.log").open("rb") as old, (replay / "game.log").open("rb") as new:
        line = next(old, None)
        for record in new:
            if record == line:
                if b" next next.cmd build " in record and b" result=ok" in record:
                    fields = record.partition(b" |")[0].split()
                    if (fields[0] == b"EE-AI" and fields[3:6] == [b"next", b"next.cmd", b"build"]
                            and b"result=ok" in fields):
                        for field in fields[6:]:
                            if field.startswith(b"b="):
                                builds.add((fields[1], fields[2], field[2:]))
                line = next(old, None)
            elif match := placement.fullmatch(record):
                if match.groups() not in builds:
                    raise ValueError("tower replay lacks a matching accepted build")
                builds.remove(match.groups())
                added.append(record.decode("utf-8"))
            else:
                raise ValueError("tower replay changed an existing event")
        if line is not None:
            raise ValueError("tower replay omitted events")
    return added


def effects(base, trial, seed, seat, prices, *, placements=()):
    """Follow one changed seat against its own mirror on the same clock."""
    rows = bank.paired_folders(base, trial, seed, prices, candidate_seat=seat)
    paths = (base, trial)
    logs = [list(duel.game_log.path_lines(f / "game.log")) for f in paths]
    ticks = [(f / "ticks").read_bytes().splitlines() for f in paths]
    end = min(x["end_ms"] for x in rows)
    # first_order joins placements by time, seat and accepted foundation ID.
    # Only the order comparison needs the supplemental notes.
    comparison = [logs[0] + placements, logs[1]] if placements else logs
    start, kind, ids, orders = first_change(comparison, ticks, seat, end)
    labels = ("previous", "current")
    for folder, label, row, lines, order in zip(paths, labels, rows, logs, orders, strict=True):
        score = panel.exchange_row(row, folder, seat, label, prices)
        score.update(panel.stockpiles.score(score, folder))
        record = {k: score[k] for k in (
            "seed", "seat", "policy", "result", "sample_ms", "end_ms", "epoch", "bronze_ms",
            "workers", "army", "strength", "land_combat_deaths", "military_cost", "enemy_military_cost",
            "military_exchange", "relative_military_exchange", "relative_exchange_less_stored_wood",
            "deposit_net_advantage", "net_without_wood", "net_less_stored", "stored", "stored_wood",
            "deposited_gold", "deposited_iron", "deposited_food", "deposited_wood", "deposited_stone",
        )}
        record.update(worker_flow(lines, seat, score))
        record.update(copper_crew(lines, seat, row["end_ms"]))
        record.update(relative_less_stored=exchange_less_stored(score))
        record.update(nonwood=score["deposited"] - score["deposited_wood"],
                      change_ms=start, first=kind, first_order=order, crew=",".join(map(str, ids)))
        for note in ("labor.priority", "labor.refill", "cutters.pull", "fields.pull", "town.copper"):
            record[note] = sum(f" p{seat} " in line and f" classic_lua {note} " in line for line in lines)
        record.update(dict.fromkeys(("civilians_10", "enemy_civilians_10", "delivered_no_wood_10",
                                     "exchange_10", "orders_10", "cancels_10", "orders_1", "next_hire_ms")))
        record.update(crew_windows(lines, seat, start, end, ids))
        if start is not None and start + 600000 <= end:
            stop = start + 600000
            battle = reach.stops.town.window(lines, seat, start, stop, prices)
            for key in ("civilians", "enemy_civilians", "delivered_no_wood", "exchange"):
                record[key + "_10"] = battle[key]
            hires = labor.measure(lines, seat, start, stop - 1)
            record.update(orders_10=hires["orders"], cancels_10=hires["cancels"])
            record.update(hire_summary(lines, seat, start, stop))
        yield record


def knockout(original, trial, seat, kind, prices):
    """Remove one hiring exception and measure the same ten minutes from its first use."""
    import labor_recovery

    guard = {"priority": b"um.enabled or rebuilding_workers(view, memory)",
             "refill": b'workers and reason == "reserve_food" and release_worker_food(view, memory)'}[kind]
    paths = original, trial
    cfgs = [read(p / "config.json") for p in paths]
    for cfg in cfgs:
        cfg.pop("seconds")
        cfg["candidate"].pop("purchasing.lua")
    if cfgs[0] != cfgs[1] or cfgs[0].get("candidate_seat", 1) != seat:
        raise ValueError("knockout settings differ")
    scripts = [p / "scripts" for p in paths]
    before, after = [manifest(s) for s in scripts]
    module = duel.ENGINES[seat-1] + "/purchasing.lua"
    for files in (before, after):
        files.pop("sources.json")
        files.pop(module)
    body, changed = [(s / module).read_bytes() for s in scripts]
    if before != after or body.count(guard) != 1 or body.replace(guard, guard+b" and false") != changed:
        raise ValueError("expected only the specified hiring switch")
    logs = [list(duel.game_log.path_lines(p / "game.log")) for p in paths]
    marker = f" p{seat} next next.print classic_lua labor.{kind} "
    start = next(int(s.split()[1]) for s in logs[0] if marker in s)
    stop = start + 600000
    end = min(duel.copper.read_result(p)["game_ms"] for p in paths)
    until = min(end, stop)
    delta, commands = reach.first_order(*(reach.target_windows.commands(lines, seat, until) for lines in logs))
    other, _ = reach.first_order(*(reach.target_windows.commands(lines, 3-seat, until) for lines in logs))
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    crew_step.cover.joined_fights.verify_ticks(*ticks, delta if delta is not None else until)
    if other is not None and (delta is None or other < delta):
        raise ValueError("opponent changed play first")
    header = dict(seed=cfgs[0]["seeds"][0], seat=seat, kind=kind, at_ms=start,
                  change_ms=delta, complete=end >= stop, early=delta is not None and delta < start)
    for label, path, lines, cmd in zip(("current", "off"), paths, logs, commands, strict=True):
        row = dict(header, policy=label, first=cmd.partition(" ")[0])
        if header["complete"] and not header["early"]:
            timeline = duel.read(path / "game.log")[2][seat]
            row.update(worker_sample(timeline, start))
            row.update(hire_summary(lines, seat, start, stop))
            row.update(labor_recovery.budget(lines, seat, start, stop))
            fight = reach.stops.town.window(lines, seat, start, stop, prices)
            row.update({k: fight[k] for k in ("civilians", "enemy_civilians", "exchange", "delivered_no_wood")})
        yield row


def worker_sample(timeline, start):
    """Use exactly one census per half-minute interval, excluding boats."""
    indices = sorted(i for i, row in timeline.items() if start <= row["ms"] < start + 600000)
    readings = [timeline[i] for i in indices]
    if (len(indices) != 20 or indices[-1] - indices[0] != 19 or
            any(not 0 <= timeline[i]["ms"] - i*30000 < 1000 for i in indices)):
        raise ValueError("missing regular census")
    return dict(worker_minutes=sum(r["workers"] for r in readings)/2, workers=readings[-1]["workers"],
                epoch=readings[-1]["epoch"], army=readings[-1]["army"])


def score_map(root, specs, seed, prices, *, prior_only=False, tower_replay=None, resources=None):
    cfgs, starts, rows, cases = [], [], [], []
    for seat, role in PRIOR_SLOTS if prior_only else SLOTS:
        folder = root / f"{seat}-{role}"
        cfg = settings(folder, seed, seat, specs[seat, role])
        cfgs.append(cfg)
        row = game(folder, seed, seat, role, cfg)
        rows.append(row)
        if row["result"] == "error":
            continue
        meta = read(folder / "economy.json")
        with (folder / "opening").open() as stream:
            opening = generations.starting_resources.opening(stream)
        starts.append((opening, {k: meta[k] for k in
                                 ("local_civ", "enemy_civ", "upgrades", "enemy_upgrades", "map", "towns")}))
    if any(x != cfgs[0] for x in cfgs) or any(x != starts[0] for x in starts):
        raise ValueError(f"settings, opening or civilization mismatch on {seed}")
    expected_preset = ("high" if seed % 4 in (0, 3) else "low") if resources is None else resources
    if expected_preset not in ("low", "high") or cfgs[0].get("resources", "low") != expected_preset:
        raise ValueError(f"incorrect resource preset on {seed}, expected {expected_preset}")
    placements = []
    if tower_replay is not None:
        replay, spec = tower_replay
        if settings(replay, seed, 1, spec) != cfgs[0]:
            raise ValueError(f"tower replay settings mismatch on {seed}")
        placements = tower_receipts(root / "1-mirror", replay)
    ok = {(r["seat"], r["opponent"]) for r in rows if r["result"] != "error"}
    for seat in (1, 2):
        if (1, "mirror") in ok and (seat, "prior") in ok:
            cases.extend(effects(root / "1-mirror", root / f"{seat}-prior", seed, seat, prices,
                                 placements=placements))
    return rows, cases


def result_at(row, minute):
    if row["result"] == "error":
        return "error"
    return row["result"] if row["end_ms"] <= minute * 60000 else "cap"


def margins(games, role, minute):
    """One observation per complete map, even when the same policy wins both seats."""
    if role not in ("anchor", "prior"):
        raise ValueError("expected an opposing release")
    by_seed = {}
    for row in games:
        if row["opponent"] != role:
            continue
        pair = by_seed.setdefault(row["seed"], {})
        seat = row["seat"]
        if seat not in (1, 2) or seat in pair:
            raise ValueError("duplicate or invalid seat")
        pair[seat] = result_at(row, minute)
    value = {"win": 1, "loss": -1, "cap": 0, "draw": 0}
    return {n: (value[pair[1]] + value[pair[2]]) / 2
            for n, pair in sorted(by_seed.items()) if len(pair) == 2 and "error" not in pair.values()}


def sign_probability(won, lost):
    """Two-sided sign test on maps with nonzero margins."""
    n = won + lost
    if not n:
        return None
    return min(1.0, 2 * sum(comb(n, k) for k in range(min(won, lost) + 1)) / 2**n)


def describe(data):
    values = list(data.values())
    if not values:
        return dict(maps=0)
    n = len(values)
    up = sum(m > 0 for m in values)
    down = sum(m < 0 for m in values)
    result = dict(maps=n, mean=mean(values), median=median(values), positive=up, tied=n-up-down,
                  negative=down, p_sign=sign_probability(up, down))
    if n > 1:
        rng = Random(48001)
        means = sorted(sum(rng.choices(values, k=n)) / n for _ in range(10000))
        result.update(lower=means[249], upper=means[9749], omit_low=(sum(values) - max(values))/(n-1),
                      omit_high=(sum(values) - min(values))/(n-1))
    return result


def accuracy(games, role, minute):
    """Every distinct trajectory counts once. Keep unsettled games and ties in the tally."""
    seen = set()
    counts = dict(correct=0, wrong=0, tied=0, unknown=0)
    for row in games:
        if row["opponent"] != role or row["result"] == "error":
            continue
        gap = row[f"metal_{minute}"]
        key = row["seed"], row["trajectory"]
        if gap is None or key in seen:
            continue
        seen.add(key)
        if row["result"] not in ("win", "loss"):
            counts["unknown"] += 1
        elif gap == 0:
            counts["tied"] += 1
        elif (gap > 0) == (row["result"] == "win"):
            counts["correct"] += 1
        else:
            counts["wrong"] += 1
    return counts


def reversals(games, minute):
    """Did a different recent-metal leader predict a different winner on the same map?"""
    mirrors = {r["seed"]: r for r in games if r["opponent"] == "mirror" and r["result"] != "error"}
    seen = set()
    tally = Counter()
    for row in games:
        base = mirrors.get(row["seed"])
        if not base or row["opponent"] != "prior" or row["result"] == "error":
            continue
        key = row["seed"], row["trajectory"]
        old, new = base[f"metal_{minute}"], row[f"metal_{minute}"]
        if old is None or new is None or key in seen:
            continue
        seen.add(key)
        if base["trajectory"] == row["trajectory"]:
            tally["identical"] += 1
            continue
        if any(r["result"] not in ("win", "loss") for r in (base, row)):
            tally["unknown"] += 1
            continue
        # The mirror always reports seat one. Express both margins in the changed seat's terms.
        old_win = base["result"] == "win"
        if row["seat"] == 2:
            old, old_win = -old, not old_win
        flipped = old_win != (row["result"] == "win")
        if old == 0 or new == 0:
            tally["tied"] += 1
        elif (old > 0) == (new > 0):
            tally["missed_flip" if flipped else "stable"] += 1
        elif not flipped:
            tally["false_flip"] += 1
        else:
            tally["correct_flip" if (old > 0) == old_win else "backwards_flip"] += 1
    return tally


def complete(games, role):
    """Use the same complete maps for both seat counts and map-level statistics."""
    seeds = margins(games, role, 300)
    return [r for r in games if r["opponent"] == role and r["seed"] in seeds]


def paired_metrics(games, effects):
    """Compare each seat to itself, then weight each fully observed map once."""
    effect_fields = ("metal_90", "carried_90", "bonus_90", "bronze_90", "land_combat_deaths",
                     "naval", "nonwood", "military_exchange", "relative_military_exchange",
                     "relative_less_stored", "net_less_stored")
    snapshots = [f"{name}_{minute}" for minute in PACE_MINUTES
                 for name in ("workers", "army", "armed_land", "land_strength")]
    sources = {}
    for g in games:
        if g["opponent"] == "anchor" or g["result"] == "error":
            continue
        mirror = g["opponent"] == "mirror"
        for seat in ((1, 2) if mirror else (g["seat"],)):
            key = g["seed"], seat, "previous" if mirror else "current"
            if key in sources:
                raise ValueError(f"duplicate game for {key}")
            sources[key] = g, "" if seat == g["seat"] else "enemy_"
    rows = {}
    for row in effects:
        key = int(row["seed"]), int(row["seat"]), row["policy"]
        if key in rows or key not in sources:
            raise ValueError(f"duplicate or unmatched effect for {key}")
        game_row, prefix = sources[key]
        if int(row["end_ms"]) != game_row["end_ms"]:
            raise ValueError(f"incorrect game duration for {key}")
        # metal_90 in games.csv is a recent lead, not this seat's credited total.
        rows[key] = {k: row[k] for k in effect_fields}
        rows[key].update({k: game_row[prefix + k] for k in snapshots})
    seeds = sorted({n for n, _, _ in sources})
    for field in snapshots + list(effect_fields):
        delta = {}
        previous = current = 0
        for seed in seeds:
            a, b = [[rows.get((seed, seat, policy), {}).get(field) for seat in (1, 2)]
                    for policy in ("previous", "current")]
            if any(x in (None, "") for x in a + b):
                continue
            old, new = sum(map(float, a)), sum(map(float, b))
            previous += old
            current += new
            delta[seed] = (new - old) / 2
        yield field, dict(previous=previous, current=current, **describe(delta))


def summarize(games):
    for row in games:
        if row["result"] == "error":
            print("excluded", row["opponent"], row["seed"], row["seat"], row["error"])
    clean = []
    for role in ("prior", "anchor"):
        rows = complete(games, role)
        clean.extend(rows)
        for minute in (150, 210, 300):
            counts = Counter(result_at(r, minute) for r in rows)
            print(role, minute, dict(counts), describe(margins(rows, role, minute)))
    clean.extend(r for r in games if r["opponent"] == "mirror" and r["result"] != "error")
    for role in ("prior", "anchor", "mirror"):
        for minute in MINUTES:
            print("recent metal", role, minute, accuracy(clean, role, minute))
    for minute in MINUTES:
        print("metal leader and winner changes", minute, dict(reversals(clean, minute)))


def read_games(path):
    """Read only the fields needed to reproduce the outcome tables from the published CSV."""
    with path.open(newline="") as stream:
        rows = list(csv.DictReader(stream))
    for row in rows:
        row["seed"], row["seat"] = int(row["seed"]), int(row["seat"])
        if row["result"] == "error":
            continue
        row["end_ms"] = int(row["end_ms"])
        for minute in MINUTES:
            name = f"metal_{minute}"
            row[name] = int(row[name]) if row[name] else None
    return rows


def unpack_game(stream, name, dest):
    """Accept a single local_duel output directory, with no links or other game slots."""
    with tarfile.open(fileobj=stream, mode="r|") as archive:
        for entry in archive:
            path = Path(entry.name)
            if (not path.parts or path.parts[0] != name or ".." in path.parts or
                    not (entry.isfile() or entry.isdir())):
                raise ValueError(f"unexpected entry in {name}: {entry.name}")
            archive.extract(entry, dest, filter="data")


def map_folder(folder, *, prior_only=False):
    """Score one map at a time, from ordinary directories or per-game .tar.zst files."""
    slots = [f"{seat}-{role}" for seat, role in (PRIOR_SLOTS if prior_only else SLOTS)]
    return game_folders(folder, slots)


@contextmanager
def game_folders(folder, slots):
    if not any((folder / f"{name}.tar.zst").exists() for name in slots):
        yield folder
        return
    if any((folder / name).exists() for name in slots):
        raise ValueError(f"mixed archived and unpacked games in {folder}")
    with tempfile.TemporaryDirectory() as tmp:
        for name in slots:
            path = folder / f"{name}.tar.zst"
            if not path.is_file():
                raise ValueError(f"missing game {path}")
            with subprocess.Popen(["zstd", "-dcq", "--", path], stdout=subprocess.PIPE) as proc:
                unpack_game(proc.stdout, name, Path(tmp))
                # Read through the compression checksum and check the exit code.
                while proc.stdout.read(65536):
                    pass
                if proc.wait():
                    raise ValueError(f"could not decompress {path}")
        yield Path(tmp)


def collect(root, output, seeds, *, prior_only=False, tower_replays=None, resources=None):
    """Read the selected local_duel directories and verify all policies in each game."""
    if not seeds or len(set(seeds)) != len(seeds):
        raise ValueError("expected distinct seeds")
    specs = {k: expected(root, k[1], k[0]) for k in (PRIOR_SLOTS if prior_only else SLOTS)}
    replay_spec = expected(tower_replays, "mirror", 1) if tower_replays else None
    prices = bank.exchange.prices()
    all_games, effects_rows = [], []
    reference = None
    for n in sorted(seeds):
        with map_folder(root / "games" / str(n), prior_only=prior_only) as folder:
            cfg = read(folder / "1-mirror/config.json")
            runtime = (cfg["exe"], cfg["overlay"])
            if reference and reference != runtime:
                raise ValueError(f"runtime changed on {n}")
            reference = runtime
            mirror = (game_folders(tower_replays / "games" / str(n), ["1-mirror"])
                      if tower_replays else nullcontext())
            with mirror as marked:
                replay = (marked / "1-mirror", replay_spec) if marked else None
                games, cases = score_map(folder, specs, n, prices, prior_only=prior_only,
                                         tower_replay=replay, resources=resources)
        all_games.extend(games)
        effects_rows.extend(cases)
    output.mkdir(parents=True)
    write(output / "games.csv", all_games)
    if effects_rows:
        write(output / "effects.csv", effects_rows)
    summarize(all_games)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="script directories and games/ (raw or .tar.zst), or games.csv with --read")
    parser.add_argument("output", nargs="?", type=Path, help="new directory for games.csv and effects.csv")
    parser.add_argument("--seeds", nargs="+", type=int)
    parser.add_argument("--resources", choices=("low", "high"),
                        help="require one starting preset on all maps (default follows the paired Low/High schedule)")
    parser.add_argument("--tower-replays", type=Path,
                        help="control mirror reruns with legacy tower coordinates logged, identical ticks and events")
    parser.add_argument("--prior-only", action="store_true",
                        help="score a predecessor mirror and both changed seats, without the historical opponent")
    parser.add_argument("--read", action="store_true", help="summarize a saved games CSV")
    parser.add_argument("--effects", type=Path, help="include paired measures from an effects CSV with --read")
    args = parser.parse_args()
    if args.effects and not args.read:
        parser.error("--effects requires --read")
    if args.read:
        if args.output or args.seeds or args.prior_only or args.tower_replays or args.resources:
            parser.error("--read takes a games CSV and optionally --effects")
        games = read_games(args.root)
        summarize(games)
        if args.effects:
            with args.effects.open(newline="") as stream:
                for field, stats in paired_metrics(games, csv.DictReader(stream)):
                    print(field, stats)
    elif not args.output or not args.seeds:
        parser.error("need an output directory and --seeds to score raw or archived games")
    else:
        collect(args.root, args.output, args.seeds, prior_only=args.prior_only,
                tower_replays=args.tower_replays, resources=args.resources)


if __name__ == "__main__":
    main()
