"""Link members of Classic raids or town attacks to hits and losses in local games."""
import argparse
from collections import Counter
import csv
from functools import cache, partial
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses
import exchange
import game_log
import granary_pairs
import worker_orders


@cache
def prices():
    return exchange.prices()


def final_hit(hits, player, event):
    """Use an exact victim ID. Older soldier traces have only a tile and time."""
    if "id" in event:
        key = player, event["id"]
    else:
        tile = event["x"], event["y"]
        matches = [k for k, (_, xy) in hits.items() if k[0] == player and xy == tile]
        if len(matches) != 1:
            return None
        key, = matches
    hit = hits.pop(key, None)
    if not hit or event.get("last", hit[0]) != hit[0]:
        return None
    return hit[0], key[1]


class RecentWork:
    """Use the victim's last positive delivery in the log, including time before launch."""
    fields = ("delivered", "last_gold", "last_iron", "metal_moving", "metal_at_work_or_recent")

    def __init__(self, miner_deaths=None):
        self.last = {}
        self.miner_deaths = miner_deaths

    def deposit(self, ms, player, d):
        if int(d["amount"]) > 0:
            self.last[player, d["unit"]] = ms, d["res"]

    def count(self, ms, player, victim, counters):
        resource = victim.get("doing")
        active = resource in ("gold", "iron")
        recent = self.last.get((player, victim.get("id")))
        if recent and 0 <= ms - recent[0] <= 300000:
            counters["delivered"] += 1
            kind = worker_orders.MINERALS.get(recent[1])
            if kind in ("gold", "iron"):
                counters["last_" + kind] += 1
                counters["metal_moving"] += victim.get("doing") == "move"
                if not active:
                    resource = kind
                active = True
        counters["metal_at_work_or_recent"] += active
        if active and self.miner_deaths is not None:
            self.miner_deaths.append((ms, player, resource, victim))


class Withdrawal:
    """Split roster events at the command, even when two events have the same timestamp."""

    counts = ("incoming", "hits", "lost", "lost_value", "killed", "killed_value", "citizens", "buildings")

    def __init__(self):
        self.at = None
        self.why = self.alive = self.own = self.foe = ""
        self.before = Counter()
        self.early = self.moving = self.towers = 0

    def start(self, party, ms, fields, pushes):
        if self.at is not None or party.sent is None or ms < party.at:
            raise ValueError(f"invalid withdrawal at {ms}")
        if pushes:
            self.alive = int(fields["alive"])
            if (int(fields["sent"]) != party.sent or not 0 <= self.alive <= party.sent
                    or int(fields["ms"]) != ms - party.at):
                raise ValueError(f"inconsistent returning roster at {ms}")
        self.at = ms
        self.why = fields["why"] if pushes else "flee"
        self.own = int(fields["own"])
        self.foe = int(fields["foe" if pushes else "enemy"])
        self.before = party.c.copy()

    def loss(self, ms, fields):
        if self.at is None:
            return
        if ms < self.at:
            raise ValueError("death precedes withdrawal")
        self.early += ms - self.at <= 10000
        self.moving += fields.get("goal") == "move"
        self.towers += fields["killer"].split(":")[1].startswith("b_guard_tower_")

    def fields(self, party):
        return dict(retreat=self.why, alive=self.alive, own=self.own, foe=self.foe,
                    lost_10s=self.early, lost_moving=self.moving, lost_to_towers=self.towers,
                    **{"after_" + k: party.c[k] - self.before[k] if self.at is not None else 0
                       for k in self.counts})


class Party:
    def __init__(self, ms, fields, aim, work=None, returns=False):
        self.work = work
        self.withdrawal = Withdrawal() if returns else None
        self.at = ms
        self.group = fields["id"]
        self.phase = int(fields["phase"])
        self.expected = int(fields["n"])
        self.aim = aim
        self.members = set()
        self.contacts = set()
        self.strikers = set()
        self.first = self.flee = self.back = ""
        self.sent = None
        self.c = Counter()

    def add(self, ms, fields):
        ids = fields["members"].split(",")
        if (self.sent is not None or ms != self.at or fields["id"] != self.group
                or self.expected != int(fields["n"]) or self.phase != int(fields["phase"])
                or any(not i.isdecimal() for i in ids)
                or len(set(ids) - self.members) != len(ids)):
            raise ValueError(f"bad roster for party at {self.at}")
        self.members.update(ids)

    def launch(self, ms, fields):
        n = int(fields["sent"])
        if ms != self.at or self.sent is not None or len(self.members) != self.expected or self.expected > n:
            raise ValueError(f"incomplete roster for party at {self.at}")
        self.sent = n
        self.opponent = int(fields["enemy"])

    def hit(self, ms, seat, player, h):
        if player == seat and int(h["owner"]) == self.opponent and h["source"] in self.members:
            if self.first == "":
                self.first = ms - self.at
            self.contacts.add(h["victim"])
            self.strikers.add(h["source"])
            self.c["hits"] += 1
        if player == self.opponent and int(h["owner"]) == seat and h["victim"] in self.members:
            self.c["incoming"] += 1

    def loss(self, ms, seat, player, verb, fields, hits):
        own = player == seat
        if not own and player != self.opponent:
            return
        killer = fields.get("last_owner") if verb == "building.lost" else fields["killer"].partition(":")[0]
        if int(killer) != (self.opponent if own else seat):
            return
        matched = final_hit(hits, player, fields)
        if not matched:
            return
        source, victim = matched
        if (victim if own else source) not in self.members:
            return
        if verb == "building.lost":
            self.c["buildings" if fields["built"] == "1" else "foundations"] += 1
        elif verb == "next.death":
            if fields["unit"] == "boat":
                self.c["boats"] += 1
            else:
                self.c["citizens"] += 1
                if fields.get("doing") in ("iron", "gold"):
                    self.c[fields["doing"]] += 1
                if self.work and not own:
                    self.work.count(ms, player, fields, self.c)
        elif fields["unit"] != "pathpoint":
            name = fields["unit"]
            price = prices().get(name)
            if not price:
                raise ValueError(f"unknown replacement price for {name}")
            self.c["lost" if own else "killed"] += 1
            self.c["lost_value" if own else "killed_value"] += price
            self.c["by_tile"] += "id" not in fields
            if own and self.withdrawal:
                self.withdrawal.loss(ms, fields)

    def finish(self, ms, why):
        if self.sent is None:
            raise ValueError(f"no send for party at {self.at}")
        return dict(at_ms=self.at, group=self.group, phase=self.phase, aim=self.aim,
                    sent=self.sent, members=self.expected, swaps=self.c["swaps"],
                    first_ms=self.first, contacts=len(self.contacts), hits=self.c["hits"],
                    incoming=self.c["incoming"], flee_ms=self.flee, duration_ms=ms - self.at,
                    why=why, back=self.back, citizens=self.c["citizens"], iron=self.c["iron"],
                    gold=self.c["gold"], boats=self.c["boats"], buildings=self.c["buildings"],
                    foundations=self.c["foundations"], killed=self.c["killed"], lost=self.c["lost"],
                    killed_value=self.c["killed_value"], lost_value=self.c["lost_value"],
                    by_tile=self.c["by_tile"],
                    **({k: self.c[k] for k in self.work.fields} if self.work else {}),
                    **(self.withdrawal.fields(self) if self.withdrawal else {}))


def measure(lines, seat, end, *, pushes=False, recent_work=False, returns=False, miner_deaths=None,
            split_metal=False, participation=False):
    role, roster = ("army.push ", "push.") if pushes else ("army.raid ", "party.")
    work = RecentWork(miner_deaths) if recent_work or miner_deaths is not None else None
    if split_metal and not (work and returns):
        raise ValueError("splitting miner deaths requires recent work and withdrawal tracking")

    def finish(party, ms, why):
        row = party.finish(ms, why)
        if participation:
            row["strikers"] = len(party.strikers)
        if split_metal:
            # The final hit and withdrawal can share a timestamp. Use
            # the counters at the command, in the original event order.
            key = "metal_at_work_or_recent"
            w = party.withdrawal
            row["after_metal"] = party.c[key] - w.before[key] if w.at is not None else 0
        return row

    active = aim = None
    hits = {}
    tick = last = None
    for line in lines:
        m = worker_orders.EVENT.match(line)
        if not m:
            continue
        ms, player, verb = int(m[1]), int(m[2]), m[4]
        if end is not None and ms > end:
            continue
        last = ms
        if work and verb == "deposit" and player != seat:
            work.deposit(ms, player, game_log.kv(m[5]))
        elif player == seat and verb == "next.print":
            msg = m[5].partition(" | ")[0].removeprefix("classic_lua ")
            if not msg.startswith((role, "group gone ", "group flee ", roster)):
                continue
            d = game_log.kv(msg)
            if msg.startswith("push.edge "):
                aim = ms, None, "edge"
            elif msg.startswith("party.aim "):
                aim = ms, d["id"], d["reason"]
            elif msg.startswith(roster + "sent "):
                if active is None:
                    if pushes:
                        tag = "edge" if aim and aim[0] == ms else "ordinary"
                    else:
                        tag = aim[2] if aim and aim[:2] == (ms, d["id"]) else ""
                    active = Party(ms, d, tag, work, returns)
                active.add(ms, d)
            elif active and msg.startswith(role + "sent="):
                active.launch(ms, d)
            elif active and pushes and msg.startswith("army.push back "):
                active.flee = ms - active.at
                if returns:
                    active.withdrawal.start(active, ms, d, True)
            elif active and msg.startswith(role + "done "):
                active.back = int(d["back"])
                yield finish(active, ms, d["why"])
                active = None
            elif active and d.get("id") == active.group:
                if msg.startswith("group gone "):
                    active.back = 0
                    yield finish(active, ms, "gone")
                    active = None
                elif msg.startswith("group flee ") and active.flee == "":
                    active.flee = ms - active.at
                    if returns:
                        active.withdrawal.start(active, ms, d, False)
                elif msg.startswith(roster + "swap ") and d["old"] in active.members:
                    active.members.remove(d["old"])
                    active.members.add(d["new"])
                    if d["old"] in active.strikers:
                        active.strikers.remove(d["old"])
                        active.strikers.add(d["new"])
                    active.c["swaps"] += 1
        elif active and active.sent is not None:
            if ms != tick:
                hits.clear()
                tick = ms
            if verb == "hit" and m[3] == "combat":
                h = game_log.kv(m[5])
                hits[int(h["owner"]), h["victim"]] = h["source"], (h["x"], h["y"])
                active.hit(ms, seat, player, h)
            elif verb in ("next.death", "unit.death", "building.lost") and not game_log.off_map_citizen(m[5]):
                active.loss(ms, seat, player, verb, game_log.kv(m[5]), hits)
    if work and not work.last:
        raise ValueError("no positive opponent deposits, enable EE_AI_EXP=deposits for recent work")
    if active:
        yield finish(active, last if end is None else end, "cutoff")


def sites(lines, seat, end):
    """Summarize partywatch samples, including parties already away at Copper."""
    groups = {}
    retreats = []
    for line in lines:
        if "party.look " not in line and "army.raid escape " not in line:
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat or m[4] != "next.print":
            continue
        ms = int(m[1])
        if end is not None and ms > end:
            continue
        d = game_log.kv(m[5])
        group = d["id"]
        if "army.raid escape " in line:
            if group in groups:
                row = groups[group]
                x, y = map(int, row["last_position"].split(","))
                row["escaped"] = 1
                row["repeat"] = int(any(0 <= ms - t < 360000 and (x - a)**2 + (y - b)**2 <= 100
                                        for t, a, b in retreats))
                retreats.append((ms, x, y))
            continue
        row = groups.setdefault(group, dict(group=group, first_ms=ms, soldiers=d["n"], first_target=d["target"],
                                             age_ms=d["age"], samples=0, nearby=0, at_goal=0, water=0,
                                             unreachable=0, last_position="", last_ms=0, escaped=0, repeat=0))
        row["samples"] += 1
        row["last_position"], row["last_ms"] = d["at"], ms
        row["nearby"] |= int(d["nearby"]) > 0
        row["at_goal"] |= int(d["workers"]) > 0
        row["water"] |= d["kind"] == "2"
        row["unreachable"] |= d["walk"] == "0"
    yield from groups.values()


def records(args):
    report = sites if args.sites else partial(measure, pushes=args.pushes, recent_work=args.recent_work,
                                             returns=args.returns)
    if args.trial:
        def read(folder, seat, end):
            return dict(parties=list(report(game_log.path_lines(folder / "game.log"), seat, end)))

        for row in crew_losses.rows(args.trial, True, reader=read):
            for party in row.pop("parties"):
                yield row | party
    elif args.scores:
        for pair in granary_pairs.score_pairs(args.scores):
            for row, path in pair:
                seat, end = int(row["seat"]), int(row["last_sample_ms"])
                for party in report(game_log.path_lines(path), seat, end):
                    yield dict(seed=row["seed"], seat=seat, policy=row["policy"], through_ms=end, **party)
    else:
        for seat, path in args.log:
            for party in report(game_log.path_lines(Path(path)), int(seat), None):
                yield dict(log=Path(path).name, seat=seat, **party)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    sources = ap.add_mutually_exclusive_group(required=True)
    sources.add_argument("--trial", nargs=2, action="append", metavar=("LABEL", "FOLDER"))
    sources.add_argument("--scores", nargs=3, action="append", type=Path, metavar=("CSV", "CONTROL", "TRIAL"))
    sources.add_argument("--log", nargs=2, action="append", metavar=("SEAT", "LOG"))
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument("--sites", action="store_true", help="read partywatch target samples instead of launch records")
    mode.add_argument("--pushes", action="store_true", help="read town attack rosters")
    ap.add_argument("--recent-work", action="store_true",
                    help="include the last resource delivered in the five minutes before each citizen death")
    ap.add_argument("--returns", action="store_true", help="split combat at the first withdrawal order")
    opts = ap.parse_args()
    if (opts.recent_work or opts.returns) and opts.sites:
        ap.error("--recent-work and --returns require a raid or town attack roster")
    rows = list(records(opts))
    if not rows:
        ap.error("no matching party observations")
    output = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    output.writeheader()
    output.writerows(rows)
