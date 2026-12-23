"""Follow an intact raid into the next departure and count regular land attack tasks."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_contact as contact
import copper_handoff as handoff
from copper_contact import panel, raid_parties


def receipts(lines, seat, start, end):
    held, retreats, changes, tasks = {}, {}, [], []
    for ms, verb, text in handoff.metal_crews.events(lines, seat, end):
        if ms < start or verb != "next.print" or not text.startswith("classic_lua "):
            continue
        msg = text.removeprefix("classic_lua ")
        d = panel.audit.LOG.kv(msg)
        if msg.startswith("party.held "):
            at = int(d["at"])
            if at in held or not at <= ms < int(d["till"]) == at+60_000 or int(d["size"]) < 16:
                raise ValueError("bad reservation")
            held[at] = (ms, d)
        elif msg.startswith("army.raid done "):
            if d["task"] == "retreat" and d["sent"] == d["back"] and int(d["back"]) >= 16:
                if ms in retreats:
                    raise ValueError("duplicate return")
                retreats[ms] = ms-int(d["ms"]), int(d["back"])
        elif msg.startswith("party.swap "):
            changes.append((ms, d["id"], d["old"], d["new"]))
        elif msg.startswith("army.task ") and d["mission"] == "2" and not msg.endswith((" air", " navy")):
            tasks.append((ms, int(d["id"]), int(d["units"])))
    if held.keys()-retreats.keys():
        raise ValueError("reservation without intact retreat")
    return held, retreats, changes, tasks


def follow(members, parties, end, held, retreats, changes, tasks):
    """Only count a next departure inside the same observation clock. Keep censoring explicit."""
    sent = {p["at_ms"]: p for p in parties}
    for back, (at, size) in retreats.items():
        ms, detail = held.get(back, (None, {}))
        if at not in sent:
            # A party launched in Stone has no roster in the Copper trace.
            if detail:
                raise ValueError("reserved a party without a roster")
            continue
        this = sent[at]
        roster = set(members[at])
        if len(roster) != size or this["back"] != size or at+this["duration_ms"] != back:
            raise ValueError("invalid departure")
        for t, group, old, new in changes:
            if at <= t <= back and group == this["group"] and old in roster:
                roster.remove(old)
                roster.add(new)
        if len(roster) != size or detail and (int(detail["size"]) != size or detail["id"] not in roster):
            raise ValueError("unit missing from returning party")
        nxt = min((t for t in sent if t > back), default=None)
        party = sent.get(nxt, {})
        delay = nxt-back if nxt else None
        group = int(detail["group"]) if detail else None
        launched = [(t, n) for t, g, n in tasks if g == group and t >= ms] if detail else []
        row = dict(sent_ms=at, return_ms=back, intact=size, held_ms=ms, group=group,
                   withheld_id=detail.get("id"), free_ms=end-back, next_ms=nxt, wait_ms=delay,
                   next_n=party.get("members"), repeat=len(roster.intersection(members[nxt])) if nxt else None,
                   same_id=int(detail["id"] in members[nxt]) if detail and nxt else None,
                   group_task_ms=launched[0][0] if launched else None,
                   group_units=launched[0][1] if launched else None)
        for limit in (60, 120):
            quick = delay is not None and delay <= limit*1000
            row[f"again_{limit}"] = int(quick) if quick or end-back >= limit*1000 else None
        for k in ("why", "flee_ms", "duration_ms", "hits", "citizens", "killed_value", "lost_value"):
            row["next_"+k] = party.get(k)
        yield row


def report(root, seed, offsets, seen, policy):
    base = "cluster" if policy == "joint" else "home"
    mods = ("lib/groups.lua",) if base == "cluster" else ()
    runs = [panel.audit.load(root, seed, arm, changes, i, seen, keep_openings=True)
            for arm, changes in ((base, mods), (policy, (*mods, "army.lua"))) for i in offsets]
    games, extra = panel.score(runs, base, observation="party.held")
    if extra:
        raise ValueError("unexpected third arm")
    changes = {r["offset"]: r for r in games if r["policy"] == policy}
    for g, row in zip(runs, games, strict=True):
        end = row["sample_ms"]
        when = changes[g.offset].get("order_ms")
        start = g.roll_ms if g.roll_ms is not None else g.seconds*1000+1
        lines = list(panel.audit.LOG.path_lines(g.path/"game.log"))
        held, retreats, swaps, tasks = receipts(lines, g.seat, start, g.seconds*1000+1000)
        if g.arm == base and held:
            raise ValueError("control reserved a party")
        first = min((t for t, d in held.values()), default=None)
        if g.arm == policy and when:
            if not first or first > when or any(t is not None and t < first for t in (
                    row["tick_ms"], row["opponent_ms"])):
                raise ValueError(f"order unconnected to any reservation on {g.path}")
        tasks = [r for r in tasks if r[0] <= end]
        held = {at: (ms, d) for at, (ms, d) in held.items() if ms <= end}
        retreats = {at: pair for at, pair in retreats.items() if at <= end}
        members = handoff.trace(lines, g.seat, start, end)[0]
        raids = list(raid_parties.measure(lines, g.seat, end, recent_work=True))
        pushes = list(raid_parties.measure(lines, g.seat, end, pushes=True))
        returns = list(follow(members, raids, end, held, retreats, swaps, tasks))
        key = {k: row[k] for k in contact.KEY}
        summary = key | dict(order_ms=when, held_ms=first, held=len(held), intact=len(returns),
                             by_60=sum(r["again_60"] == 1 for r in returns),
                             by_120=sum(r["again_120"] == 1 for r in returns),
                             censored_120=sum(r["again_120"] is None for r in returns),
                             main_groups=len({g for t, g, n in tasks}), main_tasks=len(tasks),
                             main_units=sum(n for t, g, n in tasks))
        for label, parties in (("raid", raids), ("push", pushes)):
            summary[label+"s"] = len(parties)
            for k in ("members", "citizens", "killed", "lost", "killed_value", "lost_value", "buildings", "hits"):
                summary[label+"_"+k] = sum(r[k] for r in parties)
        summary["miners"] = sum(r["metal_at_work_or_recent"] for r in raids)
        yield row, summary, [key | r for r in returns]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--offsets", type=int, nargs="+", default=[0, 1, 5, 10])
    parser.add_argument("--policy", choices=("joint", "reform"), required=True)
    args = parser.parse_args()
    if len(set(args.seeds)) != len(args.seeds) or args.offsets != sorted(set(args.offsets)):
        parser.error("repeated seed or unordered offsets")
    games, totals, returns, seen = [], [], [], {}
    for seed in args.seeds:
        for row, summary, parties in report(args.root, seed, args.offsets, seen, args.policy):
            games.append(row)
            totals.append(summary)
            returns.extend(parties)
    args.folder.mkdir(parents=True, exist_ok=True)
    panel.write(args.folder/"games.csv", games)
    panel.write(args.folder/"missions.csv", totals)
    panel.write(args.folder/"returns.csv", returns, (*contact.KEY, "return_ms"))
