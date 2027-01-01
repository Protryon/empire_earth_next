"""Audit citizen orders in one seat of a Classic game log.

New logs include victim IDs and accepted group selections. Old logs
can still link individual orders to an unambiguous hit. The optional
orders and roads patches add job context and route estimates.
"""
import argparse
from bisect import bisect_left
from collections import Counter, defaultdict
from dataclasses import dataclass
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import game_log
from classic_ai.tower_history import TowerUpgrades

EVENT = re.compile(r"EE-AI (\d+) p(\d+) (\S+) (\S+) (.*)")
MINERALS = {"4": "stone", "5": "gold", "6": "iron"}
LOADS = {"3": "wood", **MINERALS}
COMMANDS = {"repair", "build", "stop", "move", "attack", "gather", "wall", "garrison", "explore"}
REPEAT_MS = 12_000


@dataclass(slots=True)
class Command:
    ms: int
    action: str
    a: int
    b: int
    n: int
    withdrawal: str | None = None
    evacuation: int | None = None
    build_start: str | None = None

    def record(self):
        result = dict(ms=self.ms, action=self.action, a=self.a, b=self.b, n=self.n)
        if self.withdrawal:
            result["withdrawal"] = self.withdrawal
        if self.evacuation is not None:
            result["evacuation"] = self.evacuation
        return result


def last_before(history, ms, *, skip_recalls=False):
    return next((item for time, item in reversed(history)
                 if time < ms and not (skip_recalls and item.withdrawal)), None)


def job_site(order, struck, requests, losses):
    """Match the last construction job before contact to its original building ID."""
    if order is None or order.action not in ("repair", "build"):
        return None
    target = order.a if order.action == "repair" else order.b
    if target <= 0:
        return None
    hits = struck.get(target, ())
    i = bisect_left(hits, order.ms)
    site = dict(id=target, prior_orders=bisect_left(requests.get(target, ()), order.ms),
                previous_hit_age_ms=order.ms - hits[i - 1] if i else None)
    # A replacement can occupy the same tile, and an upgrade can change IDs.
    # Missing loss records leave the original building's fate unknown.
    if target in losses:
        ms, fields = losses[target]
        if ms >= order.ms:
            site.update(lost_ms=ms, unit=fields["unit"], built_at_loss=int(fields["built"]),
                        x=int(fields["x"]), y=int(fields["y"]))
    return site


def recall_reason(body, order, members):
    """Match a recall announced immediately after its move."""
    size = order.n
    if body.startswith("classic_lua flee "):
        if game_log.kv(body).get("n") == str(size):
            return "danger_zone"
    elif body.startswith("classic_lua tower.recall "):
        fields = game_log.kv(body)
        counts = [fields.get(k, "") for k in ("gather", "build", "other")]
        if all(n.isdecimal() for n in counts) and sum(map(int, counts)) == size:
            return "enemy_tower"
    elif body.startswith(("classic_lua fields.pull ", "classic_lua cutters.pull ", "classic_lua cutters.evade ",
                          "classic_lua mine.pull ")):
        fields = game_log.kv(body)
        if not members or fields.get("ids") != ",".join(map(str, members)) or fields.get("n", str(size)) != str(size):
            return None
        kind = body.split()[1]
        target = "home" if kind == "cutters.evade" else "to"
        if fields.get(target) == f"{order.a},{order.b}":
            return {"fields.pull": "farm", "cutters.pull": "wood", "cutters.evade": "ship", "mine.pull": "mine"}[kind]
    return None


def selection(parts, ms, action, receipt):
    """Check the ordered, admitted selection against the next command receipt."""
    members = [unit for _, _, _, ids in parts for unit in ids]
    key = game_log.selection_hash(members)
    if (receipt.get("result") != "ok" or action not in COMMANDS or len(members) < 2
            or len(members) != int(receipt["n"]) or len(set(members)) != len(members)
            or members[0] != int(receipt["first"]) or receipt["ids"] != key
            or any((time, verb, digest) != (ms, action, key) for time, verb, digest, _ in parts)):
        raise ValueError(f"selection disagrees with command receipt at {ms}")
    return members


def command_name(order):
    if not order:
        return "unknown"
    return ("group_" if order.n > 1 else "") + order.action


def repeat_destinations(row, commands, order, members, last_unknown):
    """Compare each worker's last accepted order, even if the new group differs."""
    same = []
    turnbacks = []
    redirected = 0
    for worker in members:
        history = commands[worker]
        if not history:
            continue
        previous = history[-1][1]
        # An intervening militia move without a roster could include this worker.
        if previous.ms <= last_unknown or not previous.withdrawal or order.ms - previous.ms > REPEAT_MS:
            continue
        if (previous.a, previous.b) == (order.a, order.b):
            same.append(worker)
            continue
        redirected += 1
        # Three consecutive withdrawals to A, B, A establish a change
        # in requested destinations. They don't show the path travelled.
        if len(history) > 1:
            first = history[-2][1]
            if (first.ms > last_unknown and first.withdrawal and previous.ms - first.ms <= REPEAT_MS
                    and (first.a, first.b) == (order.a, order.b)):
                turnbacks.append(dict(worker=worker, first_ms=first.ms, first_reason=first.withdrawal,
                                      via_ms=previous.ms, via_reason=previous.withdrawal,
                                      via_x=previous.a, via_y=previous.b))
    row.update(workers=members, same_destination=len(same), redirected=redirected,
               turnbacks=turnbacks, same_before_contact=0, same_before_death=0)
    return same


def interruptions(commands, struck, deliveries, unknown):
    """Count worker selections, including recalls of workers who survive."""
    counts = defaultdict(Counter)
    workers = defaultdict(set)
    quick = []
    for move in unknown:
        if move.withdrawal:
            counts[move.withdrawal]["unidentified"] += move.n
    for worker, history in commands.items():
        previous = last_retreat = None
        for t, order in history:
            if reason := order.withdrawal:
                row = counts[reason]
                workers[reason].add(worker)
                row["identified"] += 1
                if last_retreat is not None and t - last_retreat <= REPEAT_MS:
                    row["repeat"] += 1
                last_retreat = t
                if previous and previous.action == "gather" and t - previous.ms <= 3_000:
                    row["quick_recall"] += 1
                    hits = struck.get(worker, ())
                    hit = bisect_left(hits, t - 3_000) < bisect_left(hits, t + 1)
                    row["recent_hit"] += hit
                    # A load at either timestamp could be from an older job.
                    # Count only intervals with no delivery at all.
                    loads = deliveries.get(worker, ())
                    empty = bisect_left(loads, previous.ms) == bisect_left(loads, t + 1)
                    row["no_delivery"] += empty
                    quick.append(dict(ms=t, worker=worker, reason=reason, x=order.a, y=order.b,
                                      gather_ms=previous.ms, target=previous.a, recent_hit=hit,
                                      no_delivery=empty if deliveries else None))
            previous = order
    totals = {key: dict(workers=len(workers[key]), identified=r["identified"], unidentified=r["unidentified"],
                        repeat=r["repeat"], quick_recall=r["quick_recall"], recent_hit=r["recent_hit"],
                        no_delivery=r["no_delivery"] if deliveries else None) for key, r in counts.items()}
    return totals, sorted(quick, key=lambda r: (r["ms"], r["worker"]))


def target_trips(commands, targets, deaths, through, action="gather"):
    """Follow each admitted selection to its next known order, even on older logs."""
    killed = {int(row["id"]): t for t, _, row in deaths if "id" in row}
    rows = []
    for worker, history in commands.items():
        for i, (start, job) in enumerate(history):
            if job.action != action or job.a not in targets:
                continue
            death = killed.get(worker)
            row = dict(worker=worker, patch=job.a, start=start, end=through, reason="cutoff")
            if action == "repair":
                row["previous"] = history[i - 1][1].record() if i else None
                row["build_start"] = job.build_start
            if death is not None and death >= start:
                row.update(end=death, reason="death")
            if i + 1 < len(history) and history[i + 1][0] <= row["end"]:
                end, order = history[i + 1]
                row.update(end=end, reason=order.withdrawal or order.action, next=order.record())
                # Rebalancing can stop a worker and immediately send it elsewhere.
                if order.action == "stop" and i + 2 < len(history) and history[i + 2][0] == end:
                    row["after_stop"] = history[i + 2][1].record()
            rows.append(row)
    return sorted(rows, key=lambda r: (r["start"], r["worker"]))


class Foundations:
    """Keep one row per accepted build, following explicit tower upgrades."""

    def __init__(self, player):
        self.player = player
        self.sites = {}
        self.upgrades = TowerUpgrades()
        self.by_id = {}
        self.events = []

    def receipt(self, ms, action, fields):
        if action == "build" and int(fields["b"]) > 0:
            target = int(fields["b"])
            self.sites[target] = dict(id=target, class_id=int(fields["a"]), start_ms=ms,
                                      last_ms=ms, orders=1, recalls=0, deaths=0, tower_deaths=0)
        elif action == "repair":
            self.events.append((ms, int(fields["a"]), action))
        elif action == "delete" and fields.get("n") == "1":
            self.events.append((ms, int(fields["first"]), action))

    def resolve(self):
        # A repair can be recorded before the upgrade callback. Follow
        # the full chain once the reader reaches the end of the trace.
        seen = set()
        for target, row in self.sites.items():
            links = self.upgrades.chain(self.player, target, row["start_ms"], seen)
            for n, (_, uid) in enumerate(links):
                self.by_id[uid] = row
                row.update(last_id=uid, upgrades=n)
        for ms, uid, action in self.events:
            row = self.by_id.get(uid)
            if not row or ms < row["start_ms"]:
                continue
            if action == "repair":
                row["orders"] += 1
                row["last_ms"] = ms
            elif action == "recall":
                row["recalls"] += 1
            else:
                row["delete_ms"] = ms

    @staticmethod
    def target(job):
        if job and job.action in ("build", "repair"):
            return job.b if job.action == "build" else job.a

    def recall(self, ms, body, commands):
        history = commands.get(int(game_log.kv(body)["worker"]), ())
        # The builder's move home or stop precedes the recall note.
        # Ignore ambiguous or missing orders in an older trace.
        if len(history) >= 2 and history[-1][0] == ms and history[-1][1].action in ("move", "stop"):
            job = history[-2][1]
            if (uid := self.target(job)) is not None:
                self.events.append((job.ms, uid, "recall"))

    def death(self, job, contact, killer, losses):
        # Count the last known order strictly before first contact.
        # A later repair order or an intervening move cannot inherit a death.
        row = self.by_id.get(self.target(job))
        if not row or row["start_ms"] > job.ms:
            return
        loss = losses.get(row["last_id"])
        if loss and row["start_ms"] <= loss[0] < contact:
            return
        row["deaths"] += 1
        if ":b_guard_tower_" in killer:
            row["tower_deaths"] += 1
        return row["id"]

    def report(self, losses):
        for row in self.sites.values():
            loss = losses.get(row["last_id"])
            if loss and loss[0] >= row["start_ms"]:
                ms, fields = loss
                row.update(lost_ms=ms, unit=fields["unit"], x=int(fields["x"]), y=int(fields["y"]),
                           built_at_loss=int(fields["built"]))
                if "hp" in fields:
                    row["hp_at_loss"] = int(fields["hp"])
        return sorted(self.sites.values(), key=lambda x: (-x["orders"], x["start_ms"], x["id"]))


class MineTransfers:
    """Look for a stop and a new gather in the same update, using confirmed resource types."""

    def __init__(self):
        self.wanted = {}
        self.last_load = {}
        self.resources = defaultdict(set)
        self.changes = []
        self.fallbacks = []
        self.demand = []

    def deposit(self, load, history):
        if not history or history[-1][1].action != "gather":
            return
        worker = int(load["unit"])
        order = history[-1][1]
        # The first deposit on a new job can still be the old cargo.
        # Infer the patch type from subsequent loads under the same order.
        if self.last_load.get(worker) is order:
            self.resources[order.a].add(load["res"])
        self.last_load[worker] = order

    def gather(self, worker, history, receipt):
        if len(history) < 3:
            return
        (_, old), (_, stop), (t, new) = history[-3:]
        if old.action == "gather" and stop.action == "stop" and stop.ms == t and old.a != new.a:
            self.changes.append((t, worker, old.a, new.a, self.wanted, receipt))

    def wood_order(self, t, fields, history, fallback):
        # A save can start mid-job. The old target comes from the
        # rebalancer, the new target from an accepted gather receipt.
        tree = int(fields["tree"])
        if not history or (history[-1][0], history[-1][1].action, history[-1][1].a) != (t, "gather", tree):
            raise ValueError(f"wood order without matching gather receipt at {t}")
        stopped = len(history) >= 2 and history[-2][0] == t and history[-2][1].action == "stop"
        numbers = ("worker", "mine", "crew", "want", "wood", "wantwood", "f", "w", "g", "i")
        rows = self.fallbacks if fallback else self.demand
        rows.append(dict(ms=t, tree=tree, kind=fields["kind"], tail=fields["tail"], stopped=stopped,
                         **{k: int(fields[k]) for k in numbers if k in fields}))

    def confirmed(self):
        for t, worker, source, target, wanted, receipt in self.changes:
            if self.resources.get(target) != {"3"}:
                continue
            for resource, kind in (("5", "gold"), ("6", "iron")):
                if self.resources.get(source) != {resource}:
                    continue
                yield dict(ms=t, worker=worker, mine=source, tree=target, kind=kind,
                           wanted=wanted.get(kind), **{k: int(receipt[k]) for k in ("f", "w", "g", "i") if k in receipt})


class Pursuits:
    """Follow citizens released from a fight until death, a later release or the end of the log."""

    def __init__(self):
        self.last_stop = None
        self.decisions = []
        self.workers = {}

    def note(self, t, verb, body, commands):
        stop, self.last_stop = self.last_stop, None
        if verb != "next.print" or not body.startswith("classic_lua militia.pursuit "):
            return
        fields = game_log.kv(body)
        n = int(fields["stopped"])
        row = dict(ms=t, selected=int(fields["selected"]), stopped=n, code=fields["code"], workers=[])
        # A stop can cover several targets. Keep the diagnostic for
        # the first selection separate from individual order histories.
        if "first" in fields:
            row["first"] = dict(worker=int(fields["first"]), target=int(fields["target"]),
                                at=tuple(map(int, fields["at"].split(","))), elapsed_ms=int(fields["elapsed"]))
        self.decisions.append(row)
        if fields["code"] != "ok":
            return
        if not stop or stop[:2] != (t, n):
            raise ValueError(f"pursuit without matching stop receipt at {t}")
        # A count and a first ID do not identify the rest of the group.
        if not stop[2]:
            row["workers"] = None
            return
        for worker in stop[2]:
            history = commands[worker]
            prior = history[-2][1] if len(history) >= 2 else None
            if worker in self.workers:
                self.workers[worker]["until_ms"] = t
            trip = dict(worker=worker, stop_ms=t, previous=prior.record() if prior else None,
                        gather_ms=None, deposit_ms=None, credited_5m=0, combat_death_ms=None)
            self.workers[worker] = trip
            row["workers"].append(trip)

    def deposit(self, t, load):
        trip = self.workers.get(int(load["unit"]))
        if trip and int(load["amount"]) > 0:
            if trip["deposit_ms"] is None:
                trip["deposit_ms"] = t
            if t - trip["stop_ms"] <= 300_000:
                trip["credited_5m"] += int(load["amount"])

    def finish(self, through, deposits):
        for row in self.decisions:
            for trip in row["workers"] or ():
                trip.setdefault("until_ms", through)
                if not deposits:
                    trip["credited_5m"] = None
        return self.decisions


def order_summary(lines, player, *, capacity_patch=False, per_mine=False, per_death=False, include_interruptions=False,
                  include_evacuations=False, include_returns=False, targets=None, include_transfers=False,
                  include_pursuits=False, history_for=None, include_foundations=False):
    foundations = Foundations(player) if include_foundations else None
    hits = defaultdict(dict)
    struck, commands, jobs, witnesses = (defaultdict(list) for _ in range(4))
    requests, building_losses = defaultdict(list), {}
    deaths, repairs, dispatches = [], [], []
    arrivals = Counter()
    active, last_mine = {}, {}
    wood, withdrawals = [], []
    batch, parts = [], []
    deliveries, unknown = defaultdict(list), []
    missing_groups = 0
    transfers = MineTransfers() if include_transfers else None
    pursuits = Pursuits() if include_pursuits else None
    traced = deposits = False
    militia = last_move = focus = last_repair = None
    evacuations = []
    repeated = set()
    last_unknown = -1
    returns, returning, through = [], {}, 0

    def job(t, worker, kind):
        jobs[worker].append((t, kind))
        if worker in active:
            active.pop(worker).update(end=t, reason=kind)

    for line, deleted in game_log.with_deletions(lines):
        event = EVENT.match(line)
        if not event:
            continue
        t, seat = int(event[1]), int(event[2])
        through = t
        manager, verb, body = event.group(3, 4, 5)
        if (manager, verb) == ("combat", "hit") and seat != player:
            hit = game_log.kv(body)
            if hit.get("owner") == str(player):
                victim = int(hit["victim"])
                struck[victim].append(t)
                if victim in returning:
                    returning[victim]["hits"] += 1
                hits[t, seat, hit["x"], hit["y"]][victim] = int(hit["source"])
            continue
        if seat != player:
            continue
        if pursuits:
            pursuits.note(t, verb, body, commands)
        if foundations and verb == "next.print" and body.startswith("classic_lua tower.swap "):
            foundations.upgrades.add(player, t, game_log.kv(body))
        if foundations and verb == "next.print" and body.startswith("classic_lua builder.recall "):
            foundations.recall(t, body, commands)
        if last_repair is not None:
            # Older logs used build.start for both repairs and empty
            # requests. Require an adjacent accepted repair in either format.
            if (last_repair.ms == t and verb == "next.print"
                    and body.startswith(("classic_lua build.resume ", "classic_lua build.start "))):
                last_repair.build_start = body.split()[2]
            last_repair = None
        if transfers and verb == "next.print" and body.startswith("classic_lua demand "):
            fields = game_log.kv(body)
            if "wanted" in fields:
                transfers.wanted = dict(zip(("food", "wood", "stone", "gold", "iron"),
                                            game_log.five(fields["wanted"]), strict=True))
        elif transfers and verb == "next.print" and body.startswith(("classic_lua crew.fallback ", "classic_lua crew.demand ")):
            fields = game_log.kv(body)
            transfers.wood_order(t, fields, commands[int(fields["worker"])], body.startswith("classic_lua crew.fallback "))
        # The militia announces a retreat before the order. Recalls
        # announce it afterward. Require adjacent events from this
        # player and the same accepted count, even within one update.
        if verb != "next.members":
            announced, militia = militia, None
            previous_focus, focus = focus, None
            if last_move and verb == "next.print":
                order, movers = last_move
                if order.ms == t and not order.withdrawal:
                    order.withdrawal = recall_reason(body, order, movers)
            last_move = None
            if include_evacuations and verb == "next.print" and body.startswith("classic_lua militia.focus "):
                fields = game_log.kv(body)
                focus = (t, fields["pulled"]), int(fields["nearby"])
            elif verb == "next.print" and body.startswith("classic_lua militia run "):
                fields = game_log.kv(body)
                militia = t, fields.get("citizens")
                if include_evacuations:
                    # A partial withdrawal can leave nobody exposed.
                    # Preserve that decision even though no order follows.
                    nearby = previous_focus[1] if previous_focus and previous_focus[0] == militia else None
                    evacuations.append(dict(ms=t, nearby=nearby, pulled=int(fields["citizens"]),
                                            soldiers=int(fields.get("soldiers", 0)), raiders=int(fields.get("raiders", 0)),
                                            result=None, before_contact=0, before_death=0))
        if include_returns and verb == "next.print" and body.startswith(("classic_lua food.return ", "classic_lua tower.local ")):
            fields = game_log.kv(body)
            food = body.startswith("classic_lua food.return ")
            worker = int(fields["worker"])
            target = int(fields["id" if food else "patch"])
            history = commands[worker]
            if not history or (history[-1][0], history[-1][1].action, history[-1][1].a) != (t, "gather", target):
                raise ValueError(f"return without matching gather receipt at {t}")
            trip = dict(start=t, worker=worker, patch=target, resource="food" if food else fields["kind"],
                        hits=0, loads=0, credited=0)
            returns.append(trip)
            returning[worker] = trip
        if (per_death or foundations) and (manager, verb) == ("cp", "building.lost"):
            fields = game_log.kv(body)
            if all(k in fields for k in ("id", "unit", "built", "x", "y")):
                building_losses[int(fields["id"])] = t, fields
        elif match := game_log.CITIZEN_DEATH.match(line):
            killer = int(match[3])
            death = game_log.kv(body)
            worker = int(death.get("id", -1))
            if worker in returning:
                returning.pop(worker).update(end=t, reason="death")
            released = pursuits.workers.pop(worker, None) if pursuits else None
            if released:
                released["until_ms"] = t
            if not deleted and killer > 0 and killer != player and not game_log.off_map_citizen(line):
                deaths.append((t, killer, death))
                if released:
                    released["combat_death_ms"] = t
        elif (manager, verb) == ("next", "next.members"):
            fields = game_log.kv(body)
            parts.append((t, body.partition(" ")[0], fields["ids"], tuple(map(int, fields["units"].split(",")))))
        elif (manager, verb) == ("next", "next.cmd"):
            receipt = game_log.kv(body)
            action = body.partition(" ")[0]
            members = selection(parts, t, action, receipt) if parts else []
            parts.clear()
            evacuation = None
            if include_evacuations and action == "move" and announced == (t, receipt.get("n")):
                evacuation = len(evacuations) - 1
                evacuations[evacuation].update(result=receipt.get("result"), x=int(receipt["a"]), y=int(receipt["b"]),
                                               identified=bool(members) or receipt["n"] == "1")
            if receipt.get("result") != "ok":
                if batch and action in ("attack", "move"):
                    batch.clear()
                continue
            if foundations:
                foundations.receipt(t, action, receipt)
            if batch and action in ("move", "attack"):
                # The patch prints up to ten members per line immediately
                # before issuing the order. Never attribute a partial list.
                expected = "flee" if action == "move" else "fight"
                if (len(batch) != int(receipt["n"]) or batch[0][2] != int(receipt["first"])
                        or any((ms, kind) != (t, expected) for ms, kind, _ in batch)):
                    raise ValueError(f"group members disagree with receipt at {t}")
                for _, kind, worker in batch:
                    job(t, worker, kind)
                batch.clear()
            if receipt.get("n") == "1" and action in COMMANDS:
                members = [int(receipt["first"])]
            if pursuits and action == "stop":
                pursuits.last_stop = t, int(receipt["n"]), members
            if targets and not members and action in COMMANDS and int(receipt["n"]) > 1:
                missing_groups += 1
            # Current traces omit group membership for orders involving
            # only soldiers. An unlisted militia evacuation is ambiguous.
            if evacuation is not None and not members:
                last_unknown = t
            if members or (include_interruptions and action == "move" and int(receipt["n"]) > 1):
                order = Command(t, action, int(receipt["a"]), int(receipt["b"]), int(receipt["n"]))
                if targets and action == "repair" and order.n == 1:
                    last_repair = order
                if per_death and action in ("repair", "build"):
                    requests[order.a if action == "repair" else order.b].append(t)
                if action == "move":
                    last_move = order, members
                    if not members:
                        # Older traces omit the group. Preserve its size
                        # without attributing the move to the first worker.
                        unknown.append(order)
                    if announced == (t, str(order.n)):
                        order.withdrawal = "militia"
                        order.evacuation = evacuation
                if evacuation is not None and members:
                    row = evacuations[evacuation]
                    for worker in repeat_destinations(row, commands, order, members, last_unknown):
                        repeated.add((evacuation, worker))
                for worker in members:
                    commands[worker].append((t, order))
                    if pursuits and action == "gather" and (trip := pursuits.workers.get(worker)):
                        if trip["gather_ms"] is None:
                            trip["gather_ms"] = t
                    if transfers and action == "gather":
                        transfers.gather(worker, commands[worker], receipt)
                    if worker in returning:
                        # A recall can be identified after the receipt.
                        returning.pop(worker).update(end=t, command=order)
                    if action == "repair" and struck[order.a] and 0 <= t - struck[order.a][-1] < 30000:
                        repairs.append((t, worker, order.a))
        elif verb == "next.print" and body.startswith("J.") and not body.startswith("J.maintain "):
            traced = True
            kind, _, args = body.partition(" ")
            fields = game_log.kv(args)
            if kind == "J.run":
                # The militia marks the area around the victim even if
                # the move to the refuge fails. Other sources of danger
                # (and zones active at the checkpoint) aren't in J.run.
                withdrawals = [w for w in withdrawals if t - w[0] <= 30000]
                withdrawals.append((t, int(fields["x"]), int(fields["y"])))
            elif kind in ("J.flee", "J.fight"):
                batch.extend((t, kind[2:], int(w)) for w in fields["ids"].split(","))
            elif kind == "J.walk":
                arrivals[t, fields["target"]] += 1
            elif kind == "J.gather":
                worker, resource = int(fields["id"]), fields["res"]
                job(t, worker, resource)
                if resource in MINERALS.values():
                    count = int(fields["seen"])
                    if not capacity_patch:
                        count += arrivals[t, fields["target"]]
                    trip = dict(start=t, worker=worker, target=fields["target"], resource=resource, reserved=count + 1,
                                credited=0, reason="cutoff", x=fields.get("x"), y=fields.get("y"))
                    active[worker] = trip
                    last_mine[worker] = trip
                    dispatches.append(trip)
                elif resource == "wood":
                    x, y = int(fields["x"]), int(fields["y"])
                    recent = any(0 <= t - ms <= 30000 and (x - a) ** 2 + (y - b) ** 2 <= 100
                                 for ms, a, b in withdrawals)
                    trip = dict(start=t, resource=resource, recent=recent, credited=0, reason="cutoff")
                    active[worker] = trip
                    wood.append(trip)
            elif kind == "J.cover":
                trip = active[int(fields["id"])]
                if trip["start"] != t or trip["target"] != fields["target"]:
                    raise ValueError(f"route and assignment disagree at {t}")
                for key in ("guard", "home", "trip"):
                    trip[key] = tuple(map(int, fields[key].split(",")))
                if "base" in fields:
                    trip["base"] = tuple(map(int, fields["base"].split(",")))
            elif kind == "J.death":
                worker = int(fields["id"])
                witnesses[worker].append((t, int(fields["killer"])))
                # Include subsequent evacuations and reassignments, but
                # count a death only against the latest mineral dispatch.
                mine = last_mine.pop(worker, None)
                if mine and 0 <= t - mine["start"] <= 60_000:
                    mine["recent_death"] = True
                job(t, worker, "death")
            elif kind in ("J.stop", "J.build", "J.repair", "J.move"):
                # These diagnostic records are attempts. Gather is logged
                # after acceptance, group orders are checked above.
                job(t, int(fields["id"]), kind[2:])
        elif verb == "deposit":
            deposits = True
            load = game_log.kv(body)
            if pursuits:
                pursuits.deposit(t, load)
            if transfers:
                transfers.deposit(load, commands.get(int(load["unit"])))
            returned = returning.get(int(load["unit"]))
            if returned and returned["resource"] == ("food" if load["res"] == "2" else MINERALS.get(load["res"])):
                returned["loads"] += 1
                returned["credited"] += int(load["amount"])
            if include_interruptions:
                deliveries[int(load["unit"])].append(t)
            trip = active.get(int(load["unit"]))
            if trip and trip["resource"] == LOADS.get(load["res"]):
                amount = int(load["amount"])
                trip.setdefault("first_load", amount)
                trip["credited"] += amount

    if batch or parts:
        raise ValueError("incomplete group order at end of log")

    if foundations:
        foundations.resolve()
    hot = set(repairs)
    lost = Counter()
    last_jobs = Counter()
    before_hit, before_death, moving = Counter(), Counter(), Counter()
    retreats = {k: Counter() for k in ("before_contact", "before_death", "moving_at_death")}
    casualties = []
    for t, killer, death in deaths:
        age, now = int(death.get("hit", -1)), death.get("now")
        possible = hits[t, killer, death.get("x"), death.get("y")]
        if "id" in death:
            # The simulation identifies the casualty directly, even if a
            # second unit died on the same tile in the same millisecond.
            victim = int(death["id"])
            possible = [victim]
            initial = last_before(commands[victim], t - age) if age >= 0 else None
            foundation = None
            if foundations and initial:
                foundation = foundations.death(initial, t - age, death.get("killer", ""), building_losses)
            final = last_before(commands[victim], t)
            if initial and initial.evacuation is not None:
                evacuations[initial.evacuation]["before_contact"] += 1
                if (initial.evacuation, victim) in repeated:
                    evacuations[initial.evacuation]["same_before_contact"] += 1
            if final and final.evacuation is not None:
                evacuations[final.evacuation]["before_death"] += 1
                if (final.evacuation, victim) in repeated:
                    evacuations[final.evacuation]["same_before_death"] += 1
            before_death[command_name(final)] += 1
            if final and final.withdrawal:
                retreats["before_death"][final.withdrawal] += 1
                if now == "move":
                    retreats["moving_at_death"][final.withdrawal] += 1
            if now == "move":
                moving[command_name(final)] += 1
            if age >= 0:
                before_hit[command_name(initial)] += 1
                if initial and initial.withdrawal:
                    retreats["before_contact"][initial.withdrawal] += 1
            if per_death:
                # Several consecutive militia retreats can hide the job that
                # brought a worker here. Keep ordinary moves and stops intact.
                prior = None
                if initial and initial.withdrawal:
                    prior = last_before(commands[victim], t - age, skip_recalls=True)
                casualties.append(dict(ms=t, worker=victim, killer=death.get("killer"), now=now,
                                       doing=death.get("doing"),
                                       **{k: int(death[k]) for k in ("x", "y", "d", "inc", "tower", "own") if k in death},
                                       contact_ms=t - age if age >= 0 else None,
                                       site=job_site(initial, struck, requests, building_losses),
                                       site_before_recall=job_site(prior, struck, requests, building_losses),
                                       before_recall=prior.record() if prior else None,
                                       before_contact=initial.record() if initial else None,
                                       before_death=final.record() if final else None))
                if foundation is not None:
                    # site.id remains the actual order target, which can be an
                    # intermediate tower ID in a chain of upgrades.
                    casualties[-1]["foundation"] = foundation
        elif witnesses:
            # Older instrumented replays have an attacker/victim pair
            # in the script event received a few ticks after the hit.
            possible = [w for w, source in possible.items() if any(
                0 <= ms - t <= 250 and source == k for ms, k in witnesses[w])]
        if len(possible) != 1 or age < 0:
            continue
        worker = next(iter(possible))
        contact = t - age
        lost["matched"] += 1
        previous = last_before(commands[worker], contact)
        if previous and previous.action == "repair" and (previous.ms, worker, previous.a) in hot:
            lost["after_repair"] += 1
            if contact - previous.ms <= 60000:
                lost["within_minute"] += 1
        if traced:
            before = last_before(jobs[worker], contact)
            last_jobs[before or "unknown"] += 1
            final = last_before(jobs[worker], t)
            if final == "flee" and now == "move":
                lost["moving_after_flee"] += 1

    result = dict(player=player, combat_deaths=len(deaths), linked=lost["matched"],
                  repairs_under_fire=len(repairs), workers_sent=len({r[1] for r in repairs}),
                  repairs_by_target=dict(Counter(r[2] for r in repairs).most_common()),
                  died_after_repair_order=lost["after_repair"], contact_within_minute=lost["within_minute"])
    if foundations:
        result["foundations"] = foundations.report(building_losses)
    if include_interruptions:
        result["interruptions"], result["quick_recalls"] = interruptions(commands, struck, deliveries, unknown)
    if include_evacuations:
        result["evacuations"] = evacuations
    if history_for is not None:
        # A recall reason can arrive after the move receipt. Copy the
        # orders only once every group and its following log have been read.
        result["histories"] = {
            worker: dict(orders=[order.record() for _, order in commands.get(worker, ())],
                         hits=struck.get(worker, []))
            for worker in history_for
        }
    if pursuits:
        result["pursuits"] = pursuits.finish(through, deposits)
    if targets:
        result["unidentified_groups"] = missing_groups
        result["target_trips"] = target_trips(commands, set(targets), deaths, through)
        result["target_repairs"] = target_trips(commands, set(targets), deaths, through, "repair")
    if transfers:
        result["mine_to_wood"] = list(transfers.confirmed()) if deposits else None
        result["mine_fallbacks"] = transfers.fallbacks
        result["mine_wood_demand"] = transfers.demand
    if include_returns:
        for trip in returning.values():
            trip.update(end=through, reason="cutoff")
        for trip in returns:
            if order := trip.pop("command", None):
                trip["reason"] = order.withdrawal or order.action
            if not deposits:
                trip["loads"] = trip["credited"] = None
        result["returns"] = returns
    if before_death:
        result["accepted_commands"] = dict(identified=sum(before_death.values()), before_contact=dict(before_hit),
                                           before_death=dict(before_death), moving_at_death=dict(moving))
        result["withdrawals"] = {key: dict(counts) for key, counts in retreats.items()}
        if per_death:
            result["casualties"] = casualties
    if traced:
        result.update(before_contact=dict(last_jobs), moving_after_flee=lost["moving_after_flee"],
                      mining=mine_totals(dispatches, deposits))
        if wood:
            result.update(wood=work_totals(wood, deposits),
                          wood_near_withdrawal=work_totals([a for a in wood if a["recent"]], deposits))
        covered = [a for a in dispatches if "trip" in a]
        if covered:
            result["enemy_near_route"] = mine_totals([a for a in covered if a["trip"][1] > 0], deposits)
            result["unobserved_route"] = sum(a["trip"][1] < 0 for a in covered)
        if per_mine:
            result["mine_sites"] = mine_sites(dispatches, deposits)
    return result


def work_totals(trips, deposits):
    return dict(orders=len(trips),
                fled=sum(a["reason"] == "flee" for a in trips),
                fled_within_3s=sum(a["reason"] == "flee" and a["end"] - a["start"] <= 3000 for a in trips),
                without_delivery=sum(not a["credited"] for a in trips) if deposits else None,
                credited=sum(a["credited"] for a in trips) if deposits else None)


def mine_totals(trips, deposits):
    return dict(**work_totals(trips, deposits), above_six=sum(a["reserved"] > 6 for a in trips),
                most_reserved=max((a["reserved"] for a in trips), default=0))


def cover_at_order(order):
    """The roads probe counts both towers and nearby soldiers at each sample."""
    if "home" not in order or order["home"][0] < 0:
        return "unknown"
    if order["home"][0] == 0:
        return "route"
    towers, soldiers, _ = order["guard"]
    return "site" if towers or soldiers >= 2 else "exposed"


def mine_sites(orders, deposits):
    """Group accepted assignments by patch and cover at dispatch, keeping return attempts separate."""
    incidents, groups = defaultdict(list), defaultdict(list)
    for order in orders:
        if order["reason"] in ("death", "flee"):
            incidents[order["target"]].append(order["end"])
    for times in incidents.values():
        times.sort()
    for order in orders:
        times = incidents[order["target"]]
        # A drop site or an entire crew can be lost in a single update.
        # Only count new assignments strictly after that interruption.
        i = bisect_left(times, order["start"])
        returning = i > 0 and order["start"] - times[i - 1] <= 90_000
        band = "unknown"
        if "base" in order and order["base"][0] >= 0 and order["x"] is not None and order["y"] is not None:
            x, y = order["base"]
            d2 = (int(order["x"]) - x) ** 2 + (int(order["y"]) - y) ** 2
            band = "0_12" if d2 <= 12**2 else "13_24" if d2 <= 24**2 else "25_plus"
        enemies = order["trip"][1] if "trip" in order else -1
        threat = "unknown" if enemies < 0 else "seen" if enemies else "none"
        key = order["target"], order["resource"], band, cover_at_order(order), returning, threat
        groups[key].append(order)
    rows = []
    for (target, resource, band, cover, returning, threat), trips in sorted(groups.items()):
        # The worker can still be carrying the previous job's load.
        later = sum(t["credited"] - t.get("first_load", 0) for t in trips) if deposits else None
        rows.append(dict(target=target, resource=resource, distance=band, cover=cover, returning=returning,
                         route_threat=threat, workers=len({t["worker"] for t in trips}), **mine_totals(trips, deposits),
                         later_credited=later, died=sum(t["reason"] == "death" for t in trips),
                         death_within_minute=sum(t.get("recent_death", False) for t in trips),
                         open_orders=sum(t["reason"] == "cutoff" for t in trips)))
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("--player", type=int, required=True)
    parser.add_argument("--capacity-patch", action="store_true", help="the pilot already counted arrivals in J.gather")
    parser.add_argument("--per-mine", action="store_true", help="group orders by patch, current cover and recent losses")
    parser.add_argument("--per-death", action="store_true", help="include orders and building targets for each identified casualty")
    parser.add_argument("--foundations", action="store_true", help="group accepted builds, repairs, recalls and deaths by building ID across tower upgrades")
    parser.add_argument("--interruptions", action="store_true", help="count withdrawals and list recalls within three seconds of a gather order")
    parser.add_argument("--returns", action="store_true", help="trace reopened farms and local mine trips to the next order")
    parser.add_argument("--targets", nargs="+", type=int, help="trace gathers and repairs on these IDs to the next known order")
    parser.add_argument("--transfers", action="store_true", help="report miners sent to wood and check changes against repeated deposits")
    parser.add_argument("--evacuations", action="store_true",
                        help="include militia selections, repeated destinations within 12 seconds and linked combat deaths")
    parser.add_argument("--pursuits", action="store_true",
                        help="follow citizens released from militia attacks to new jobs, deliveries and combat deaths")
    args = parser.parse_args()
    report = order_summary(game_log.path_lines(args.log), args.player,
                           capacity_patch=args.capacity_patch, per_mine=args.per_mine, per_death=args.per_death,
                           include_interruptions=args.interruptions, include_evacuations=args.evacuations,
                           include_returns=args.returns, targets=args.targets, include_transfers=args.transfers,
                           include_pursuits=args.pursuits, include_foundations=args.foundations)
    print(json.dumps(report, indent=2))
