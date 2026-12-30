"""Summarise a game log (ee/EEGameLog.h: <data root>/Logs/game-*.log, written by every game unless config.yaml's
debug: game_log is false), for the human and the computer players alike.

  python -I tools/game_log.py [LOG ...] [--every MIN] [--data ROOT] [--json OUT]
                             [--around SECONDS] [--fields] [--citizen-losses] [--attacks]
                             [--workforce FROM_MIN TO_MIN]

With no LOG, the newest log under --data's Logs (default: data/, then build/boot/windowed_f) is read. Per player: who
it is (human or computer, the AI's personality, cheats and engine), the minute it reached every epoch, and a timeline every
--every minutes (default 2): epoch, citizens (the boats among them, idle, gatherers per resource f/w/s/g/i, builders), army, buildings and
towers, stock, income per minute and losses (citizens/army/buildings, and by a human's or a computer's units), and
every chat line with its game minute (notes typed while playing). Income uses the change in
collected_total when available. Older logs only have positive stock credits, which include refunds.
The initial timeline row establishes the baseline and has no income interval. The
computer players' decision trace (the "EE-AI" lines) is in the same file for tools/harness/ai_trace.py and grep.
"""
import argparse
import collections
from itertools import pairwise, repeat
import json
import math
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
from classic_ai import operations

ARMY = re.compile(r"EE-AI (\d+) p(\d+) \S+ next\.print classic_lua army\.(\w+) ([^|\n]+)")
GRANARY_PLAN = re.compile(
    r"EE-AI (\d+) p(\d+) \S+ next\.print classic_lua granary\.site x=(\d+) y=(\d+) plots=(\d+)(?:\s|$)"
)
GRANARY_DEFER = re.compile(
    r"EE-AI (\d+) p(\d+) \S+ next\.print classic_lua granary\.defer plots=(\d+)(?:\s|$)"
)
CITIZEN_DEATH = re.compile(
    r"EE-AI (\d+) p(\d+) (?:next next|cp unit)\.death unit=citizen(?: \S+)*? killer=(-?\d+):([^:\s]+):[^:\s]+(?:\s|$)"
)
DEATH_LOCATION = re.compile(r" x=(-?\d+) y=(-?\d+) d=(-?\d+)\b")
DISTANCE_BANDS = ("land_combat_0_12", "land_combat_13_24", "land_combat_25_plus", "land_combat_unlocated")


# the first player colours (Data/db/dbcolortable.csv labels; read from the data when it is at hand)
COLORS = ["Blue", "Red", "Yellow", "Bright Purple", "Burnt Orange", "Lime Green", "Cyan", "Dark Red", "Lt. Brown",
          "Dark Purple", "Gray", "Light Gray"]


def color_names(roots):
    for r in roots:
        f = pathlib.Path(r) / "Data" / "db" / "dbcolortable.csv"
        if f.exists():
            names = {}
            for line in path_lines(f):
                parts = line.rstrip("\n").split(",")
                if parts and parts[0].isdigit() and len(parts) > 2:
                    label = parts[2]
                    names[int(parts[0])] = label[label.find("(") + 1:label.rfind(")")] if "(" in label else label
            if names:
                return names
    return dict(enumerate(COLORS))


def kv(text):
    return dict(x.split("=", 1) for x in text.split() if "=" in x)


def five(text):
    return [int(v) for v in text.split("/")]


def clock(ms):
    minutes, rest = divmod(ms, 60000)
    return f"{minutes:02d}:{rest // 1000:02d}.{rest % 1000:03d}"


def window_income(first, last, credits):
    """Prefer deliveries. Positive stock credits also include refunds on canceled orders."""
    if "collected_total" not in first or "collected_total" not in last:
        return credits, "got"
    start, stop = (five(sample["collected_total"]) for sample in (first, last))
    if len(start) != 5 or len(stop) != 5 or any(a > b for a, b in zip(start, stop)):
        raise ValueError("expected five nondecreasing collection counters")
    return [b - a for a, b in zip(start, stop)], "collected_total"


def workforce_summary(samples, start_ms, stop_ms):
    """Measure staffing and income between two game samples."""
    rows = []
    credits = [0] * 5
    for t, sample in samples:
        if t < start_ms:
            continue
        if rows and t <= rows[-1][0]:
            raise ValueError("workforce samples must be in game-time order")
        if rows:
            credits = [x + y for x, y in zip(credits, five(sample["got"]), strict=True)]
        rows.append((t, five(sample["gather"]), sample))
        if t >= stop_ms:
            break
    if len(rows) < 2:
        return None
    start, stop = rows[0][0], rows[-1][0]
    # Each 'got' ends at its sample. The first sample is our baseline.
    gathered, source = window_income(rows[0][2], rows[-1][2], credits)
    summary = dict(start_ms=start, end_ms=stop, intervals=len(rows) - 1, income_source=source,
                   no_metal_samples=sum(g[3] == g[4] == 0 for _, g, _ in rows[1:]), resources={})
    for i, resource in enumerate(("food", "wood", "stone", "gold", "iron")):
        labor_ms = rises = falls = 0
        for (a, before, _), (b, after, _) in pairwise(rows):
            labor_ms += (b - a) * (before[i] + after[i]) / 2
            rises += max(0, after[i] - before[i])
            falls += max(0, before[i] - after[i])
        income = gathered[i]
        summary["resources"][resource] = dict(
            first=rows[0][1][i], last=rows[-1][1][i], rises=rises, falls=falls,
            mean_gatherers=round(labor_ms / (stop - start), 2),
            empty_samples=sum(g[i] == 0 for _, g, _ in rows[1:]),
            gathered=income, per_min=round(income * 60000 / (stop - start), 2),
            per_gatherer_min=round(income * 60000 / labor_ms, 2) if labor_ms else None)
        if source == "collected_total":
            summary["resources"][resource]["credited"] = credits[i]
    return summary


def print_workforce(player, summary):
    if summary is None:
        print(f"p{player} fewer than two workforce samples in this window")
        return
    print(f"p{player} workforce {clock(summary['start_ms'])} to {clock(summary['end_ms'])} "
          f"· neither metal staffed for {summary['no_metal_samples']}/{summary['intervals']} samples")
    for resource, row in summary["resources"].items():
        rate = row["per_gatherer_min"]
        measure = "gathered" if "credited" in row else "credited"
        extra = row.get("credited", row["gathered"]) - row["gathered"]
        note = f" · other credits {extra}" if extra else ""
        print(f"  {resource:5} {row['first']} to {row['last']} (+{row['rises']} −{row['falls']}) "
              f"· mean {row['mean_gatherers']} · {measure} {row['gathered']}{note} "
              f"· {row['per_min']}/min · {rate if rate is not None else 'n/a'} per gatherer per minute")


def nearby(path, markers, seconds):
    """Include each event once even where several note windows overlap."""
    from bisect import bisect_left
    times = sorted(t for t, _, _ in markers)
    if not times:
        return
    radius = seconds * 1000
    with path.open(encoding="utf-8", errors="replace") as stream:
        for line in stream:
            match = re.match(r"EE-(?:GAME|AI) (\d+) p\d+ ", line)
            if match:
                t = int(match[1])
                i = bisect_left(times, t - radius)
                if i < len(times) and times[i] <= t + radius:
                    yield line.rstrip("\r\n")


def path_lines(path):
    with open(path, encoding="utf-8", errors="replace") as stream:
        yield from stream


def selection_hash(ids):
    """Fold one word per ID, in receipt order, as CommandTrace::selection_hash does."""
    value = 2166136261
    for uid in ids:
        value = ((value ^ uid) * 16777619) & 0xffffffff
    return f"{value:08x}"


def _deleted_count(pending, line):
    """The engine emits the selected workers' deaths before the delete receipt."""
    if " next next.cmd delete " not in line:
        return 0
    fields = kv(line)
    try:
        n = int(fields["n"])
        if fields.get("result") != "ok" or not 0 < n <= len(pending):
            return 0
        prefix = line.partition(" next next.cmd ")[0]
        parts = pending[-n:]
        if any(event.partition(" next next.death ")[0] != prefix for event in parts):
            return 0
        ids = [int(kv(event)["id"]) for event in parts]
        if min(ids) <= 0 or len(set(ids)) != n or ids[0] != int(fields["first"]):
            return 0
        return n if selection_hash(ids) == fields["ids"] else 0
    except (KeyError, ValueError):
        return 0


def with_deletions(lines):
    """Pair each original line with proof that this seat deleted that worker.

    A previous attacker can remain in killer=. Timestamp alone cannot
    disambiguate a combat loss on the same tick. Missing IDs, interrupted
    batches and older logs without a matching receipt retain their labels.
    """
    pending = []
    for line in lines:
        if " next next.death unit=" in line and line.startswith("EE-AI "):
            pending.append(line)
            continue
        if pending:
            keep = len(pending) - _deleted_count(pending, line)
            for i, event in enumerate(pending):
                yield event, i >= keep
            pending.clear()
        yield line, False
    for event in pending:
        yield event, False


def off_map_citizen(event):
    """A garrison takes the worker off the map before recording its loss.

    The last attacker can still be present. A missing town or an older
    log without coordinates does not have this pair of sentinel values.
    """
    return " x=-10000 y=-10000 " in event


def death_location(event):
    """The trace rounds down distance to the current town. Keep missing locations separate."""
    match = DEATH_LOCATION.search(event)
    if not match:
        return dict(band=DISTANCE_BANDS[-1])
    x, y, d = map(int, match.groups())
    if min(x, y, d) < 0:
        return dict(band=DISTANCE_BANDS[-1])
    return dict(x=x, y=y, d=d, band=DISTANCE_BANDS[0 if d <= 12 else 1 if d <= 24 else 2])


def record_attack(attacks, line):
    """Track first offensive orders separately from recruitment, retargeting and returns."""
    match = ARMY.match(line)
    if not match:
        return
    ms, player = int(match[1]), int(match[2])
    action, details = match[3], match[4].rstrip()
    fields = kv(details)
    if action == "guard":
        try:
            unit, wait = fields["type"], int(fields["wait_s"])
        except (KeyError, ValueError):
            return
        if not unit or wait <= 0:
            return
        seat = attacks.setdefault(player, dict(raids=[], pushes=[], groups={}))
        seat.setdefault("guard_orders", []).append(dict(ms=ms, unit=unit, wait_s=wait))
        return
    if action == "limit":
        try:
            allowed, requested = map(int, fields["order"].split("/"))
            unit, resource = fields["type"], fields["resource"]
            value, rate, minutes = (int(fields[k]) for k in ("value", "per_min", "minutes"))
        except (KeyError, ValueError):
            return
        if not unit or resource not in ("food", "wood", "stone", "gold", "iron"):
            return
        if not 0 <= allowed < requested or min(value, rate) < 0 or minutes <= 0:
            return
        seat = attacks.setdefault(player, dict(raids=[], pushes=[], groups={}))
        seat.setdefault("limits", []).append(dict(ms=ms, unit=unit, resource=resource, allowed=allowed,
                                                  requested=requested, value=value, per_min=rate, minutes=minutes))
        return
    launch = action in ("raid", "push")
    if launch:
        if not details.startswith("sent="):
            return  # A return can also report the original party size.
        keys = ("sent", "enemy")
    elif action == "release":
        keys = ("filled", "cancelled")
    elif fields.get("mission") == "2":
        # size= is the whole selection, repeated on every land, naval and air subgroup.
        keys = ("units",) if action == "task" else ("held", "slots", "target")
    else:
        return
    try:
        event = dict(ms=ms, **{key: int(fields[key]) for key in keys})
        if not launch:
            group_id = int(fields["id"])
    except (KeyError, ValueError):
        return  # Interrupted trace or an older format without the required fields.
    seat = attacks.setdefault(player, dict(raids=[], pushes=[], groups={}))
    if launch:
        seat["raids" if action == "raid" else "pushes"].append(event)
        return
    suffix = details.split()[-1]
    domain = suffix if suffix in ("navy", "sub", "air", "space", "spaceship") else "land"
    group = seat["groups"].setdefault(group_id, dict(domain=domain))
    if action == "task":
        group.setdefault("first_task", event)
    elif action == "release":
        group["release"] = event
    else:
        group["plan"] = dict(event, source=action)


def attack_samples(path, attacks, end_ms):
    """Match land attack decisions to the sampled groups and their combat rosters."""
    land = {(p, n): group for p, seat in attacks.items() for n, group in seat["groups"].items()
            if group["domain"] == "land" and group.get("plan", {}).get("source") == "attack"}
    if not land:
        return
    orders = {key: group.get("first_task", {}).get("ms") for key, group in land.items()}
    for row in operations.inspect(path_lines(path), end_ms, orders):
        group = land.get((row["player"], row["group"]))
        if not group or row["created"] != group["plan"]["ms"]:
            continue
        for key in ("assembly", "empty_ms"):
            if key in row:
                group[key] = row[key]
        if initial := row.get("on_order"):
            expected = group["first_task"]["units"]
            if len(initial["members"]) == len(set(initial["members"])) == expected:
                group["on_order"] = initial
        if row["attack_ms"] is None:
            continue
        sample = dict(ms=row["created"] + row["attack_ms"], units=row["first_force"],
                      fighting=row["fighting"], near_goal=row["near_goal"])
        if row["departure_ms"] is not None:
            sample["departure_ms"] = row["created"] + row["departure_ms"]
        if row["roster"]:
            sample.update(damage=row["damage"], objective_damage=row["objective_damage"])
        group["attack_samples"] = sample


def print_attacks(attacks):
    if not attacks:
        print("No Classic attack decisions recorded.")
    for player, seat in sorted(attacks.items()):
        print(f"p{player} Classic trace · raids sent {len(seat['raids'])} · town pushes {len(seat['pushes'])}")
        if guards := seat.get("guard_orders"):
            print(f"  {len(guards)} guard order{'s' if len(guards) != 1 else ''} while saving for an age "
                  f"· first at {clock(guards[0]['ms'])} · last at {clock(guards[-1]['ms'])}")
        limits = seat.get("limits", [])
        for resource, count in collections.Counter(e["resource"] for e in limits).most_common():
            first = next(e for e in limits if e["resource"] == resource)
            rate = first["per_min"]
            time = f"{first['value'] / rate:.1f} min" if rate else "no recent income"
            print(f"  {resource} limited training in {count} sample{'s' if count != 1 else ''} · first at {clock(first['ms'])} "
                  f"· {first['value']} committed at {rate}/min ({time}) · budget {first['minutes']} min "
                  f"· allowed {first['allowed']}/{first['requested']} {first['unit']}")
        for kind, name in (("raids", "raid"), ("pushes", "town push")):
            for event in seat[kind]:
                print(f"  {clock(event['ms'])} {name} sent {event['sent']} against p{event['enemy']}")
        for number, group in seat["groups"].items():
            parts = [f"p{player} {group['domain']} group {number}"]
            if plan := group.get("plan"):
                target = f" against p{plan['target']}" if plan["target"] else ""
                parts.append(f"{clock(plan['ms'])} {plan['held']} held, {plan['slots']} requested{target}")
            waiting = []
            if before := group.get("assembly"):
                lost = f", {before['lost']} lost" if "lost" in before else ""
                waiting.append((before["ms"], f"assembling ({before['state']}), {before['units']} in group{lost}, "
                                              f"peak observed {before['peak']}"))
            if release := group.get("release"):
                waiting.append((release["ms"], f"released with {release['filled']}, {release['cancelled']} cancelled"))
            parts.extend(f"{clock(ms)} {msg}" for ms, msg in sorted(waiting))
            if task := group.get("first_task"):
                parts.append(f"{clock(task['ms'])} first attack task with {task['units']}")
            else:
                parts.append("no attack task recorded")
            if initial := group.get("on_order"):
                parts.append(f"{initial['lost']} lost by order, {initial['damage']} HP before next sample or task "
                             f"({initial['objective_damage']} near target)")
            if sample := group.get("attack_samples"):
                if "departure_ms" in sample:
                    parts.append(f"{clock(sample['departure_ms'])} seen outside home")
                if sample["near_goal"]:
                    parts.append("seen within 8 tiles of target")
                if "damage" in sample:
                    parts.append(f"{sample['damage']} HP traced from samples, {sample['objective_damage']} near target")
            if "empty_ms" in group:
                parts.append(f"{clock(group['empty_ms'])} group empty")
            print("  " + " · ".join(parts))


def granary_decision(line):
    """Only cramped sites carry a vacancy count or the full food check."""
    info = kv(line.partition("|")[0])
    try:
        if "empty" in info:
            return {"empty_at_order": int(info["empty"])}
        keys = ("food", "need", "orders", "batch", "advance")
        return {"budget": {key: int(info[key]) for key in keys}}
    except (KeyError, ValueError):
        return {}  # Older logs and incomplete decisions still give a plot count.


def read(path, notes=None, fields=None, citizen_losses=None, attacks=None, off_map=None, deleted_citizens=None):
    players, samples, epochs = {}, collections.defaultdict(list), collections.defaultdict(dict)
    head, end, ai_lines, chats = {}, None, 0, []
    plans = {}
    check_deaths = citizen_losses is not None or off_map is not None or deleted_citizens is not None
    lines = path_lines(path)
    events = with_deletions(lines) if check_deaths else zip(lines, repeat(False))
    for line, deleted in events:
        if line.startswith("EE-AI "):
            ai_lines += 1
            if attacks is not None and "army." in line:
                record_attack(attacks, line)
            if fields is not None and "granary.site" in line and (plan := GRANARY_PLAN.match(line)):
                t, p, x, y, plots = map(int, plan.groups())
                plans[p, x, y] = t, plots, granary_decision(line)
            elif fields is not None and "granary.defer" in line and (delay := GRANARY_DEFER.match(line)):
                t, p, plots = map(int, delay.groups())
                fields.append(dict(ms=t, player=p, event="granary.defer", plots=plots, **granary_decision(line)))
            if (check_deaths and "death unit=citizen " in line
                    and (loss := CITIZEN_DEATH.match(line))):
                t, p, killer = map(int, loss.group(1, 2, 3))
                if deleted:
                    if deleted_citizens is not None:
                        deleted_citizens.append(dict(ms=t, player=p, unit=int(kv(line)["id"]), last_attacker=killer))
                elif off_map_citizen(line):
                    if off_map is not None:
                        off_map.append(dict(ms=t, player=p, last_attacker=killer))
                elif citizen_losses is not None and p and killer > 0 and killer != p:
                    # doing= describes the first hit. Only now= identifies the action at death.
                    fields_at_death = kv(line)
                    incident = fields_at_death.get("inc", "")
                    incident_id = int(incident) if incident.isdecimal() else 0
                    citizen_losses.append(dict(ms=t, player=p, killer_player=killer, killer_class=loss[4],
                                               incident=incident_id or None,
                                               now=fields_at_death.get("now") or "unknown", **death_location(line)))
            continue
        m = re.match(r"EE-GAME (\d+) p(\d+) (\w+) ?(.*)", line)
        if not m:
            continue
        t, p, ev, rest = int(m[1]), int(m[2]), m[3], m[4]
        if ev == "chat":
            chats.append((t, p, rest[5:] if rest.startswith("text=") else rest))
        elif ev == "note" and notes is not None:
            notes.append((t, p, rest.removeprefix("text=")))
        elif ev == "start":
            head = kv(rest)
        elif ev == "player":
            players[p] = kv(rest)
        elif ev == "sample":
            samples[p].append((t, kv(rest)))
        elif fields is not None and ev in ("granary", "fields"):
            names = ("x", "y", "planted") if ev == "granary" else ("granaries", "built", "unfinished", "staffed")
            values = kv(rest)
            try:
                counts = {key: int(values[key]) for key in names}
            except (KeyError, ValueError):
                continue  # A live or interrupted log may end mid-sample.
            if ev == "granary":
                # An order can be refused or delayed. Correlate the next pass
                # within one game second and never reuse a plan for a replant.
                plan = plans.pop((p, counts["x"], counts["y"]), None)
                if plan is not None and 0 <= t - plan[0] <= 1000:
                    counts["preview"] = plan[1]
                    counts.update(plan[2])
            fields.append(dict(ms=t, player=p, event=ev, **counts))
        elif ev == "civ":
            details = kv(rest)
            player = players.setdefault(p, {})
            player["civ"] = details.get("name", "-")
            if "upgrades" in details:
                player["upgrades"] = details["upgrades"]
        elif ev == "epoch":
            epochs[p][int(kv(rest)["to"])] = t
        elif ev == "end":
            end = t
    return head, players, samples, epochs, end, ai_lines, chats


def worst_loss_window(losses, duration_ms):
    """Earliest maximum over (end - duration, end], with losses sorted by time."""
    if duration_ms <= 0:
        raise ValueError("loss window duration must be positive")
    start = first = stop = 0
    for i, event in enumerate(losses):
        while event["ms"] - losses[start]["ms"] >= duration_ms:
            start += 1
        if i + 1 - start > stop - first:
            first, stop = start, i + 1
    return losses[first:stop]


def citizen_loss_summary(events, player, until_ms=None):
    """Count land citizen kills by other players in the available AI trace."""
    def counts(rows):
        return dict(total=len(rows), moving=sum(e["now"] == "move" for e in rows),
                    unknown_action=sum(e["now"] in ("?", "unknown") for e in rows),
                    killers=dict(collections.Counter(e["killer_class"] for e in rows).most_common()))

    def span(rows):
        return dict(total=len(rows), moving=sum(e["now"] == "move" for e in rows),
                    first_ms=rows[0]["ms"] if rows else None, last_ms=rows[-1]["ms"] if rows else None)

    losses = sorted((e for e in events if e["player"] == player and (until_ms is None or e["ms"] <= until_ms)),
                    key=lambda e: e["ms"])
    bands = {key: counts([e for e in losses if e["band"] == key]) for key in DISTANCE_BANDS}
    peaks = {f"{seconds}s": span(worst_loss_window(losses, seconds * 1000)) for seconds in (30, 60)}
    incidents = collections.defaultdict(list)
    for event in losses:
        if event.get("incident"):
            incidents[event["incident"]].append(event)
    largest = max(incidents, key=lambda k: len(incidents[k]), default=None)
    return dict(**counts(losses), bands=bands, peaks=peaks,
                largest_incident=dict(id=largest, **span(incidents[largest])) if largest is not None else None)


def print_citizen_losses(summaries):
    if not summaries:
        print("No land citizen kills by other players found in the AI trace.")
    for player, summary in summaries.items():
        print(f"p{player} lost {summary['total']} land citizens to other players in the AI trace.")
        for duration, peak in summary["peaks"].items():
            if peak["total"]:
                print(f"  Worst {duration} ending at {clock(peak['last_ms'])}, "
                      f"{peak['total']} killed, {peak['moving']} moving.")
        incident = summary["largest_incident"]
        if incident:
            print(f"  Largest recorded incident #{incident['id']} lost {incident['total']} citizens, "
                  f"{incident['moving']} moving, from {clock(incident['first_ms'])} to {clock(incident['last_ms'])}.")
        for band, label in zip(DISTANCE_BANDS, ("0–12 tiles", "13–24 tiles", "25+ tiles", "unknown distance")):
            row = summary["bands"][band]
            if row["total"]:
                killers = ", ".join(f"{name} {n}" for name, n in row["killers"].items())
                missing = f", {row['unknown_action']} with unknown action" if row["unknown_action"] else ""
                print(f"  {label} from town, {row['total']} killed, {row['moving']} moving{missing}. Killed by {killers}.")


def field_summary(events, player, until_ms=None):
    """Count the first planting at each location, and sum the periodic staffing observations."""
    first = {}
    built = staffed = unfinished = deferred = 0
    for event in events:
        if event["player"] != player or (until_ms is not None and event["ms"] > until_ms):
            continue
        if event["event"] == "granary":
            first.setdefault((event["x"], event["y"]), event)
        elif event["event"] == "granary.defer":
            deferred += 1
        else:
            built += event["built"]
            staffed += event["staffed"]
            unfinished += event["unfinished"]
    plots = [event["planted"] for event in first.values()]
    previews = [event for event in first.values() if "preview" in event]
    return dict(granary_sites=len(first), initial_plots=sum(plots),
                sites_7_plus=sum(n >= 7 for n in plots), sites_3_or_less=sum(n <= 3 for n in plots),
                granary_previews=len(previews), matching_previews=sum(e["preview"] == e["planted"] for e in previews),
                granary_deferrals=deferred,
                built_farm_samples=built, staffed_farm_samples=staffed, unfinished_farm_samples=unfinished)


def print_fields(events):
    for event in events:
        label = f"{clock(event['ms'])} p{event['player']}"
        detail = ""
        if "empty_at_order" in event:
            detail = f", {event['empty_at_order']} empty fields at order"
        elif budget := event.get("budget"):
            detail = (f", 8+ empty fields, food {budget['food']}/{budget['need']} needed to wait "
                      f"(orders {budget['orders']}, batch {budget['batch']}, advance {budget['advance']})")
        if event["event"] == "granary":
            preview = f" (preview {event['preview']})" if "preview" in event else ""
            print(f"{label} Granary ({event['x']},{event['y']}) planted {event['planted']} new plots{preview}{detail}")
        elif event["event"] == "granary.defer":
            print(f"{label} deferred Granary (plots={event['plots']}){detail}")
        else:
            print(f"{label} granaries={event['granaries']} staffed={event['staffed']}/{event['built']} "
                  f"empty={event['built'] - event['staffed']} unfinished={event['unfinished']}")
    if not events:
        print("No farm planting or staffing records in this log.")
    for player in sorted({e["player"] for e in events}):
        s = field_summary(events, player)
        print(f"p{player} first planting at {s['granary_sites']} sites yielded {s['initial_plots']} plots "
              f"({s['sites_7_plus']} sites with 7+, {s['sites_3_or_less']} with 0-3). "
              f"Staffed {s['staffed_farm_samples']}/{s['built_farm_samples']} completed farm observations.")
        if s["granary_previews"]:
            print(f"p{player} {s['matching_previews']}/{s['granary_previews']} previews matched the first planting.")
        if s["granary_deferrals"]:
            print(f"p{player} Granary deferrals={s['granary_deferrals']}")


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0], epilog=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("log", nargs="*", type=pathlib.Path)
    ap.add_argument("--every", type=float, default=2.0)
    ap.add_argument("--data", type=pathlib.Path)
    ap.add_argument("--json", type=pathlib.Path)
    ap.add_argument("--workforce", nargs=2, type=float, metavar=("FROM_MIN", "TO_MIN"),
                    help="compare staffing and deliveries during a game-time window in minutes")
    ap.add_argument("--fields", action="store_true", help="show Granary previews, actual plantings and farm staffing")
    ap.add_argument("--attacks", action="store_true",
                    help="show Classic training limits, guard orders, raids, town pushes, group assembly and damage")
    ap.add_argument("--citizen-losses", action="store_true",
                    help="show land citizen kills, verified deletions, peak losses and the largest recorded incident")
    ap.add_argument("--around", type=int, metavar="SECONDS",
                    help="include raw AI decisions, orders and samples around chats and local notes")
    a = ap.parse_args()
    if a.workforce and not (0 <= a.workforce[0] < a.workforce[1] and math.isfinite(a.workforce[1])):
        ap.error("--workforce needs two increasing, nonnegative game minutes")
    if a.every <= 0 or (a.around is not None and a.around < 0):
        ap.error("--every must be positive and --around must be nonnegative")
    logs = a.log
    if not logs:
        roots = [a.data] if a.data else [ROOT / "build" / "data-root", ROOT / "build" / "boot" / "windowed_f"]
        found = sorted((p for r in roots for p in (r / "Logs").glob("game-*.log")), key=lambda p: p.stat().st_mtime)
        if not found:
            sys.exit("no game log found: pass LOG or --data ROOT")
        logs = [found[-1]]
    out = []
    colors = color_names([a.data or ROOT / "build" / "data-root", ROOT / "build" / "open_data" / "tree"])
    for path in logs:
        notes = []
        fields = []
        losses = [] if a.citizen_losses else None
        off_map = [] if a.citizen_losses else None
        deleted_citizens = [] if a.citizen_losses else None
        attacks = {} if a.attacks else None
        head, players, samples, epochs, end, ai_lines, chats = read(
            path, notes, fields if a.fields else None, losses, attacks, off_map=off_map, deleted_citizens=deleted_citizens)
        last = max((s[-1][0] for s in samples.values() if s), default=0)
        print(f"== {path.name}: map {head.get('map', '?')} size {head.get('size', '?')} difficulty {head.get('difficulty', '?')}, "
              f"{last / 60000:.1f} game minutes{'' if end is not None else ' (no end line: the game was still running or crashed)'}"
              f", {ai_lines} AI trace lines")
        record = dict(log=str(path), head=head, players={}, ai_lines=ai_lines)
        if a.workforce:
            start, stop = (v * 60000 for v in a.workforce)
            record["workforce"] = {p: workforce_summary(samples[p], start, stop) for p in sorted(samples)}
            for p, summary in record["workforce"].items():
                print_workforce(p, summary)
        if attacks is not None:
            attack_samples(path, attacks, end or last)
            record["attacks"] = attacks
            print_attacks(attacks)
        if losses is not None:
            record["citizen_losses"] = losses
            record["citizen_loss_summary"] = {p: citizen_loss_summary(losses, p)
                                              for p in sorted({e["player"] for e in losses})}
            print_citizen_losses(record["citizen_loss_summary"])
            record["deleted_citizens"] = deleted_citizens
            for player, total in sorted(collections.Counter(e["player"] for e in deleted_citizens).items()):
                print(f"p{player} deleted {total} citizen{'s' if total != 1 else ''}. Excluded from combat counts.")
            record["off_map_citizens"] = off_map
            for player, total in sorted(collections.Counter(e["player"] for e in off_map).items()):
                print(f"p{player} had {total} off-map citizen removal{'s' if total != 1 else ''} excluded from combat counts.")
        if a.fields:
            print_fields(fields)
            record["fields"] = fields
            record["field_summary"] = {p: field_summary(fields, p) for p in sorted({e["player"] for e in fields})}
        for kind, entries in (("chat", chats), ("notes", notes)):
            record[kind] = [dict(ms=t, min=round(t / 60000, 1), player=p, text=x) for t, p, x in entries]
            if entries:
                print(f"\n{kind}")
                for t, p, x in entries:
                    print(f"  {clock(t)} p{p}  {x}")
        if a.around is not None:
            record["context"] = list(nearby(path, chats + notes, a.around))
            for line in record["context"]:
                print(line)
        for p in sorted(samples):
            info = players.get(p, {})
            who = info.get("kind", "?")
            if who == "computer":
                # engine: the AI's id, e.g. boom or classic_lua, none for a seat without one (ee/EECPEngine.h;
                # older logs: classic or classic_cpp for the deleted C++ classic, next)
                who += (f" {info.get('personality', '-')} cheats={info.get('cheats', '-')}"
                        f" engine={info.get('engine', 'classic')}")
            reached = ", ".join(f"e{e} {t / 60000:.1f}m" for e, t in sorted(epochs[p].items())) or "none"
            color = colors.get(int(info["color"]), f"color {info['color']}") if info.get("color", "").isdigit() else "?"
            print(f"\np{p} {color} {who} civ={info.get('civ', '-')}: epochs {reached}")
            if info.get("upgrades", "-") != "-":
                print(f"  upgrades {info['upgrades']}")
            sources = {"deposits" if "collected_total" in s else "credits" for _, s in samples[p]}
            measure = next(iter(sources)) if len(sources) == 1 else "income"
            print(f"   min ep  cit boat idle  gather f/w/s/g/i  bld  army  bldg tow  stock f/w/s/g/i           {measure}/min f/w/s/g/i  lost c/a/b by h/c")
            step = a.every * 60000
            next_t, window = 0.0, collections.Counter()
            previous = None
            lost, by = [0, 0, 0], [0, 0, 0]
            rows = []
            for t, s in samples[p]:
                for r, v in enumerate(five(s["got"])):
                    window[r] += v
                lost = [x + y for x, y in zip(lost, five(s["lost"]))]
                by = [x + y for x, y in zip(by, five(s["lost_by"]))]
                if t + 1 >= next_t:
                    if previous is None:
                        income, source = [0] * 5, "baseline"
                        span = 1
                    else:
                        start, before = previous
                        income, source = window_income(before, s, [window[i] for i in range(5)])
                        span = (t - start) / 60000
                    previous = t, s
                    inc = [round(value / span) for value in income]
                    g = s["gather"]
                    print(f"  {t / 60000:4.0f} {s['epoch']:>2} {s['citizens']:>4} {s.get('boats', '-'):>4} {s['idle']:>4}  {g:<17} {s['build']:>4} {s['army']:>5} "
                          f"{s['buildings']:>5} {s['towers']:>3}  {s['stock']:<26} {'/'.join(map(str, inc)):<21} "
                          f"{'/'.join(map(str, lost))} {by[0]}/{by[1]}")
                    rows.append({**s, "ms": t, "min": round(t / 60000, 1), "income_per_min": inc,
                                 "income_source": source, "lost": list(lost), "lost_by": list(by)})
                    window.clear()
                    lost, by = [0, 0, 0], [0, 0, 0]
                    next_t = (t // step + 1) * step
            record["players"][p] = dict(info=info, epochs={e: t for e, t in epochs[p].items()}, timeline=rows)
        out.append(record)
    if a.json:
        a.json.write_text(json.dumps(out, indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
