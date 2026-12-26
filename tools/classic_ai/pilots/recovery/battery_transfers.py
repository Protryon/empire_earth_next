"""Match a raid escort transfer to the same soldiers' attacks, kills and losses in both games."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import assault_draws
import center_exits
import copper_batteries
import decision_rolls

march = copper_batteries.march


def observe(source):
    """Record identities at transfer when the next gun is still being trained."""
    marker = "                    g.raid_help = true\n"
    if source.count(marker) != 1 or "army.handoff " in source:
        raise ValueError("expected one uninstrumented transfer")
    return source.replace(marker, marker + """                    local names = ai.get(g.units, {"type"}).type
                    for i, id in ipairs(g.units) do
                        print(string.format("classic_lua army.handoff id=%d at=%d unit=%d name=%s",
                            g.id, i, id, names[i] or "-"))
                    end
""")


def observed_team(lines, seat, at, group):
    team = {}
    for t, _, d in march.decisions(lines, seat, prefixes=("army.handoff ",)):
        if t == at:
            if (d["id"] != group or int(d["at"]) != len(team)+1 or not d["unit"].isdecimal()
                    or d["unit"] in team or d["name"] in ("", "-")):
                raise ValueError("invalid transfer roster")
            team[d["unit"]] = d["name"]
    return team


def observer_arm(key, policy):
    _, _, at, n = key
    return policy + (f"At{at}R{n}" if n else "")


def prepare(folder, games):
    for key, (_, trial) in assault_draws.decisions(games):
        arm = observer_arm(key, trial["policy"])
        source = folder/f"rng{arm}00"
        data = {p.relative_to(source).as_posix(): p.read_bytes() for p in source.rglob("*.lua")}
        data["army.lua"] = observe(data["army.lua"].decode()).encode()
        decision_rolls.write_arm(folder, arm+"Roster", data)


def party(lines, seat, at):
    team = set()
    group = size = None
    for when, _, data in march.decisions(lines, seat, prefixes=("party.sent ",)):
        if when != at:
            continue
        if group is None:
            group, size = data["id"], int(data["n"])
        if data["id"] != group or int(data["n"]) != size:
            raise ValueError("ambiguous infantry party")
        members = data["members"].split(",")
        if set(members) & team or len(members) != len(set(members)):
            raise ValueError("repeated raider")
        team.update(members)
    if len(team) != size:
        raise ValueError("missing or incomplete infantry party")
    return group, team


def return_time(lines, seat, at):
    done = [d for ms, _, d in march.decisions(lines, seat, prefixes=("army.raid done ",)) if ms == at]
    if len(done) != 1 or done[0]["why"] != "nowhere" or not 0 < int(done[0]["ms"]) <= 30000:
        raise ValueError("not an aborted raid")
    return at - int(done[0]["ms"])


def pooled(before, after, seat, at):
    """The marching side logs classes, the side releasing them logs the same IDs."""
    event = next(march.decisions(after, seat, prefixes=("army.gun_pool ",)), None)
    if not event or event[0] != at:
        raise ValueError("first changed command must release a battery")
    fields = event[2]
    group = fields["id"]
    guns, crew, ready = (int(fields[k]) for k in ("guns", "crew", "ready"))
    team = copper_batteries.teams(before, seat).get((at, int(group)))
    if (not team or list(team) != fields["units"].split(",") or len(team) != ready
            or guns < 1 or not 0 <= crew < 6 or guns + crew != ready
            or guns != sum(unit in march.GUNS for unit in team.values())):
        raise ValueError("the original battery does not match the release")
    return dict(raid="", raid_at_ms="", party=0, group=group, march_ms=at,
                guns=guns, crew=crew, joined=0), team


def transfer(before, after, seat, at, policy, *, observed=None):
    if policy == "poolGuns":
        return pooled(before, after, seat, at)
    help_order = next(march.decisions(after, seat, prefixes=("raid.help ",)), None)
    if not help_order or help_order[0] != at or policy not in ("helpBattery", "backBattery", "lateCover"):
        raise ValueError("first changed raid must be an escort transfer")
    group = help_order[2]["id"]
    guns, crew, joined = (int(help_order[2][k]) for k in ("guns", "crew", "joined"))
    start = at if policy == "helpBattery" else return_time(before, seat, at)
    source, raiders = party(before, seat, start)
    if start != at and (return_time(after, seat, at) != start or party(after, seat, start) != (source, raiders)):
        raise ValueError("different abort or departing rosters")
    # Only infer a team from a prompt, unchanged departure. For a later
    # departure, require an independent record at handoff to exclude new hires.
    forces = copper_batteries.teams(after, seat)
    matches = [(t, team) for (t, g), team in forces.items() if g == int(group)]
    if len(matches) != 1 or matches[0][0] < at:
        raise ValueError("expected a single departure after the transfer")
    if observed is None and matches[0][0] >= at+5000:
        raise ValueError("expected an immediate siege departure")
    sent, team = matches[0]
    if observed is not None:
        first = observed_team(observed, seat, at, group)
        if not first or not first.items() <= team.items():
            raise ValueError("handoff missing from departure")
        team = first
    if (joined < 1 or guns < 1 or crew < 0 or len(team) != guns + crew + joined
            or len(team.keys() & raiders) != joined
            or sum(name in march.GUNS for name in team.values()) != guns):
        raise ValueError("changed or missing escorts in the departing army")
    return dict(raid=source, raid_at_ms=start, party=len(raiders), group=group, march_ms=sent, guns=guns,
                crew=crew, joined=joined), team


def wall_targets(lines, seat, start, end):
    """Lower bound from identified walls and gates in this player's volley records."""
    return {d["target"] for t, _, d in march.decisions(lines, seat, prefixes=("fort.volley ",))
            if start <= t < end and d["type"].startswith(("b_wall_", "b_gate_"))}


def compare(roots, games, periods=(300, 600, 900, 1800), *, observed=False):
    prices = march.escort.exchange.prices()
    for key, pair in assault_draws.decisions(games):
        seed, seat, at, count = key
        if pair[0]["policy"] != "home":
            raise ValueError("wrong reference")
        logs = [assault_draws.draw_lines(roots, key, source) for source in pair]
        extra = None
        if observed:
            arm = observer_arm(key, pair[1]["policy"])
            old, new = [roots[seat-1] / f"rng{arm}{tag}00" / str(seed) for tag in ("", "Roster")]
            center_exits.verify(old, new, seat, ("handoff",), group="army")
            extra = (new / "game.log").read_text().splitlines()
        detail, team = transfer(*logs, seat, at, pair[1]["policy"], observed=extra)
        for seconds in periods:
            stop = at + seconds * 1000
            if stop > int(pair[0]["sample_ms"]):
                continue
            for lines, source in zip(logs, pair, strict=True):
                walls = wall_targets(lines, seat, at, stop)
                combat = march.fight(lines, seat, team, at, stop, prices, follow=True, walls=walls)
                yield dict(seed=seed, seat=seat, order_ms=at, trial=pair[1]["policy"], count=count,
                           policy=source["policy"], seconds=seconds, **detail, **combat)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path)
    parser.add_argument("roots", nargs="*", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare", type=Path, help="add a passive handoff log to the selected private arms")
    mode.add_argument("--observed", action="store_true", help="require a verified handoff replay")
    args = parser.parse_args()
    with args.games.open() as stream:
        games = list(csv.DictReader(stream))
    if args.prepare:
        if args.roots:
            parser.error("omit game roots when preparing scripts")
        prepare(args.prepare, games)
        sys.exit(0)
    if len(args.roots) != 2:
        parser.error("specify the two game roots in seat order")
    records = list(compare(args.roots, games, observed=args.observed))
    if not records:
        parser.error("no complete battle windows")
    writer = csv.DictWriter(sys.stdout, fieldnames=list(records[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(records)
