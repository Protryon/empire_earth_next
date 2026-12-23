"""Compare a controlled Classic change and trace each requested Granary."""
import argparse
import csv
from itertools import zip_longest
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import extension_rows as checks
import local_bank as bank
import supply
import territory_rows as territory
import game_log
import sim_oracle


def orders(lines, seat, stop):
    """Keep the last request even if it never started before the common cutoff."""
    pending = []
    for line in lines:
        if " b_granary " not in line or " classic_lua build." not in line:
            continue
        prefix, ms, player, manager, event, script, verb, *_ = line.split()
        if (prefix, player, manager, event, script) != ("EE-AI", f"p{seat}", "next", "next.print", "classic_lua"):
            continue
        ms = int(ms)
        if ms > stop:
            break
        if verb == "build.stalled":
            # cancel_stalled inserts the replacement at the front directly.
            pending.append(ms)
        elif verb == "build.queue":
            if pending:
                raise ValueError(f"overlapping Granary orders at {ms}")
            pending.append(ms)
        elif verb == "build.start":
            if not pending:
                raise ValueError(f"missing Granary order at {ms}")
            yield pending.pop(), ms
    for ms in reversed(pending):
        yield ms, None


def sites(log, seat, stop):
    starts = {r["ms"]: r for r in supply.stores(game_log.path_lines(log), seat, stop=stop)}
    columns = ("store", "x", "y", "planted", "first_ms", "carriers", "deliveries", "food", "food_5m")
    for queued, started in orders(game_log.path_lines(log), seat, stop):
        site = starts.pop(started, {})
        # The queue can drop a request when no builder is available.
        yield dict(queued_ms=queued, dequeued_ms=started, observed_wait_ms=(started or stop) - queued,
                   cutoff_ms=stop, **{k: site.get(k) for k in columns})
    if starts:
        raise ValueError(f"unexpected Granary foundations in {log}")


def skipped_orders(before, after, seat=None, *, blocked=False):
    """Require the same decisions except complete, unplaced backup requests."""
    expected = iter(before)
    line = next(expected, None)
    reason = r"(?:no_home_site|reopened)" if blocked else "no_home_site"
    request = (r"granary\.blocked id=(\d+) fields=(?:[4-9]|10|11)" if blocked
               else r"granary\.second id=(\d+) age=\d+")
    stages = (r"build\.queue b_granary e=\d+", request, rf"granary\.skip id=(\d+) reason={reason}",
              r"build\.start b_granary")
    header = rf"EE-AI \d+ p{seat} next next\.print classic_lua "
    queued = skipped = None
    foundation = None
    count = stage = 0
    for event in after:
        if event == line:
            line = next(expected, None)
            continue
        # A failed request starts the usual minute of cooldown. Require
        # identical report fields and stocks apart from that reason.
        if (blocked and not stage and count and re.match(header + r"demand .+ granary=cooldown\b", event)
                and line == event.replace("granary=cooldown", "granary=unfinished", 1)
                and skipped <= int(event.split()[1]) < queued + 60_000):
            line = next(expected, None)
            continue
        match = re.fullmatch(header + stages[stage], event.partition(" | ")[0].rstrip())
        if not seat or not match:
            raise ValueError(f"unexpected decision on identical ticks: {event!r}")
        ms = int(event.split()[1])
        if stage == 0:
            queued = ms
        elif stage == 1:
            if blocked and ms != queued:
                raise ValueError(f"mismatched request time: {event!r}")
            foundation = match[1]
        elif stage == 2:
            if match[1] != foundation or (blocked and ms < queued):
                raise ValueError(f"unexpected skip: {event!r}")
            skipped = ms
        elif blocked and ms != skipped:
            raise ValueError(f"mismatched skip time: {event!r}")
        stage = (stage + 1) % len(stages)
        if stage == 0:
            count += 1
    if stage or line is not None:
        raise ValueError("incomplete order or missing decision on identical ticks")
    return count


def check_refills(before, after, seat):
    """On identical ticks allow only the tested seat's unpaid citizen bookkeeping."""
    header = rf"EE-AI \d+ p{seat} next next\.print classic_lua "
    queue = re.compile(header + r"labor\.(trim|reopen) pending=(\d+) paid=\d+ (cut|add)=(\d+)")
    summary = re.compile(header + r"t=\d+ .*? need=(-?\d+)/")
    jobs = re.compile(header + r"labor\.jobs ")

    restored = 0

    def decisions(lines, changed, reports):
        nonlocal restored
        withdrawn = 0
        for line in lines:
            if jobs.match(line):
                # The first call for this step prints the job count. It
                # can move before the army log at the same timestamp.
                reports.append(line)
                continue
            match = queue.fullmatch(line.partition(" | ")[0].rstrip())
            if not match:
                yield line
                continue
            pending, n = int(match[2]), int(match[4])
            if match[1] == "trim" and match[3] == "cut" and 0 < n <= pending <= 10:
                withdrawn = withdrawn + n if n < pending else 0
            elif (changed and match[1] == "reopen" and match[3] == "add" and 0 < n <= withdrawn
                  and pending > 0 and pending + n <= 10):
                withdrawn -= n
                restored += n
            else:
                raise ValueError(f"invalid unpaid citizen change: {line!r}")

    a, b = [], []
    for old, new in zip_longest(decisions(before, False, a), decisions(after, True, b)):
        if old == new:
            continue
        x, y = summary.match(old or ""), summary.match(new or "")
        if x and y and old[:x.start(1)] == new[:y.start(1)] and old[x.end(1):] == new[y.end(1):]:
            # The food ledger can differ by up to one ten-citizen batch.
            delta = abs(int(x[1]) - int(y[1]))
            if delta <= 50 * min(restored, 10) and delta % 50 == 0:
                continue
        raise ValueError(f"unexpected decision on identical ticks: {old!r} vs {new!r}")
    if a != b:
        raise ValueError("different job counts on identical ticks")


def check_retirements(before, after, seat):
    """The same commands can have lower needs and fewer empty places in the changed seat."""
    head = rf"EE-AI \d+ p{seat} next next\.print "
    closed = re.compile(head + r"classic_lua army\.retire id=(\d+) held=(\d+) drop=([1-9]\d*) slots=(\d+)")
    gone = re.compile(head + r"group gone id=(\d+) task=defend lost=0")
    summary = re.compile(head + r"classic_lua t=\d+ .+? need=(-?\d+(?:/-?\d+){4}) ")
    army = re.compile(head + r"classic_lua army groups=(\d+) units=(\d+) slots=(\d+) packages=(\d+) allowance=(-?\d+) ")
    empty, retired = set(), 0
    a, b = iter(before), iter(after)
    old, new = next(a, None), next(b, None)
    while old is not None or new is not None:
        if old != new:
            event = (new or "").partition(" |")[0].rstrip()
            if m := closed.fullmatch(event):
                retired += int(m[3])
                if m[2] == m[4] == "0":
                    empty.add(m[1])
                new = next(b, None)
                continue
            # A completely empty group can disappear before the old deadline.
            if (m := gone.fullmatch(event)) and m[1] in empty:
                new = next(b, None)
                continue
            if (m := gone.fullmatch((old or "").partition(" |")[0].rstrip())) and m[1] in empty:
                empty.remove(m[1])
                old = next(a, None)
                continue
            left, right = summary.match(old or ""), summary.match(new or "")
            if left and right:
                costs = zip(map(int, left[1].split("/")), map(int, right[1].split("/")), strict=True)
                if not all(x >= y for x, y in costs) or old != new[:right.start(1)] + left[1] + new[right.end(1):]:
                    raise ValueError("unexpected needs or resource change on identical ticks")
            else:
                left, right = army.match(old or ""), army.match(new or "")
                if not left or not right:
                    raise ValueError(f"unexpected decision on identical ticks: {old!r} vs {new!r}")
                slots = int(left[3]) - int(right[3])
                expected = (new[:right.start(1)] + left[1] + new[right.end(1):right.start(3)] + left[3]
                            + new[right.end(3):right.start(5)] + left[5] + new[right.end(5):])
                if (not 0 <= int(left[1]) - int(right[1]) <= len(empty) or not 0 <= slots <= retired
                        or int(right[5]) - int(left[5]) != slots or expected != old):
                    raise ValueError("unexpected army change on identical ticks")
        old, new = next(a, None), next(b, None)


def without_assembly_reports(lines, seat):
    """Only the changed player can log an assembly point covering a fishing group."""
    report = re.compile(rf"EE-AI \d+ p{seat} next next\.print classic_lua sea\.assemble id=\d+ held=[1-9]\d*"
                        r" boats=(?:[2-9]|1\d|2[0-4]) place=\d+,\d+ d=\d+")
    return (line for line in lines if not report.fullmatch(line.partition(" |")[0].rstrip()))


def without_cutter_reports(lines, seat):
    """Keep command receipts, unexpected fields and every line from the other seat."""
    header = rf"EE-AI \d+ p{seat} (?:next|-) next\.print classic_lua cutters\."
    loss = re.compile(header + r"loss worker=\d+ tree=\d+ order=\d+ until_ms=\d+")
    offer = re.compile(header + r"offer worker=\d+ tree=\d+ dest=\d+ start=\d+,\d+ site=\d+,\d+")
    for line in lines:
        text = line.partition(" |")[0].rstrip()
        if not (loss.fullmatch(text) or offer.fullmatch(text)):
            yield line


def handoff_reports(lines, seat):
    """Rebuild the old seat's cutter reports excluding only off-map removals.

    A second loss on the same tree can still be present, but its warning
    deadline must match the remaining losses. Keep all commands and stocks.
    """
    loss = re.compile(rf"EE-AI (\d+) p{seat} (?:next|-) next\.print classic_lua cutters\.loss "
                      r"worker=(\d+) tree=(\d+) order=\d+ until_ms=(\d+)")
    removed, danger = set(), {}
    for line in lines:
        if "death unit=citizen " in line and (death := game_log.CITIZEN_DEATH.match(line)):
            if int(death[2]) == seat:
                worker = int(game_log.kv(line)["id"])
                if game_log.off_map_citizen(line):
                    removed.add(worker)
                else:
                    removed.discard(worker)
        if "cutters.loss " in line and (event := loss.fullmatch(line.partition(" |")[0].rstrip())):
            ms, worker, tree, _ = map(int, event.groups())
            if worker in removed:
                removed.remove(worker)
                continue
            last, until = danger.get(tree, (None, 0))
            if last is not None and ms - last <= 90_000:
                until = ms + 120_000
            elif last is None or ms - last > 120_000:
                until = 0
            danger[tree] = ms, until
            line = line[:event.start(4)] + str(until) + line[event.end(4):]
        yield line


def check_forage(before, after, seat):
    """The first rejected trip per step is logged. Food checks can now end before tower_risk."""
    pattern = re.compile(
        rf"EE-AI (\d+) p{seat} next next\.print classic_lua tower\.skip kind=(food|gold|iron|stone|wood) "
        r"site=[01] from=\d+,\d+ to=\d+,\d+ tower=\d+,\d+"
    )

    def separate(lines, warnings):
        for line in lines:
            text, _, stock = line.rstrip().partition(" | ")
            match = pattern.fullmatch(text)
            if not match:
                yield line
                continue
            ms, kind = match.groups()
            if ms in warnings:
                raise ValueError(f"repeated tower warning at {ms}")
            warnings[ms] = kind, stock, text

    old, new = {}, {}
    skipped_orders(separate(before, old), separate(after, new))
    changed = 0
    for ms in old.keys() | new.keys():
        if old.get(ms) == new.get(ms):
            continue
        if (ms not in old or old[ms][0] != "food"
                or (ms in new and (new[ms][0] == "food" or new[ms][1] != old[ms][1]))):
            raise ValueError(f"unexpected tower warning on identical ticks at {ms}")
        changed += 1
    return changed


def check_garrisons(before, after, seat):
    """Permit only redelivery of the same crew and failed grants on identical ticks."""
    prefix = rf"EE-AI (\d+) p{seat} next next\."
    members = re.compile(prefix + r"members garrison ")
    accepted = re.compile(prefix + r"cmd garrison n=[1-9]\d* a=(\d+) b=0 ids=[0-9a-f]+ first=\d+ result=ok reason=none$")
    denied = re.compile(prefix + r"garrison_fill id=(\d+) n=[1-9]\d* done=0$")
    expected = iter(after)
    target = next(expected, None)
    batch = []
    seen, destinations = set(), set()
    for event in before:
        body = event.partition(" | ")[0].rstrip()
        if members.match(body):
            batch.append(event)
            continue
        match = accepted.fullmatch(body)
        if batch and not match:
            raise ValueError("unpaired garrison selection")
        block = (*batch, event)
        batch.clear()
        if match:
            # The second order could have a different destination.
            # Require the same time, workers, receipt and stock.
            crew = (*block[:-1], event[:match.start(2)] + event[match.end(2):])
            destinations.add(match.groups())
            if crew in seen and block[0] != target:
                continue
            seen.add(crew)
        grant = denied.fullmatch(body)
        if grant and grant.groups() in destinations and target != event:
            continue
        for line in block:
            if line != target:
                raise ValueError(f"unexpected garrison difference on identical ticks: {line!r}")
            target = next(expected, None)
    if batch or target is not None:
        raise ValueError("incomplete garrison comparison")


def check_militia(before, after, seat):
    """A larger raid may lower the reported odds for the same withdrawal."""
    prefix = rf"EE-AI (\d+) p{seat} (?:next|-) next\.print classic_lua militia"
    count = re.compile(prefix + r"\.count at=\d+,\d+ visible=([12]) force=(\d+) \| f=\d+ w=\d+ s=\d+ g=\d+ i=\d+")
    odds = re.compile(prefix + r" (?:run|fight) citizens=\d+ soldiers=\d+ raiders=([12]) odds=(\d+\.\d{2}) ")
    expected = iter(before)
    last = None
    for line in after:
        event = count.fullmatch(line.rstrip())
        if event:
            if int(event[3]) <= 2 or last and last[0] == event[1]:
                raise ValueError(f"invalid militia count at {event[1]}")
            last = event[1], event[2]
            continue
        old = next(expected, None)
        if old == line:
            continue
        a, b = odds.match(old or ""), odds.match(line)
        if (not a or not b or last != (b[1], b[2]) or float(a[3]) < float(b[3])
                or old != line[:b.start(3)] + a[3] + line[b.end(3):]):
            raise ValueError(f"unexpected militia change on identical ticks: {old!r} vs {line!r}")
    if next(expected, None) is not None:
        raise ValueError("missing decisions on identical ticks")


def check_weapons(before, after, seat):
    """On identical ticks only the printed strength and its ratio may change."""
    prefix = rf"EE-AI \d+ p{seat} next next\.print classic_lua army\.push "
    look = re.compile(prefix + r"look n=\d+ own=(\d+) army=(\d+) towers=(\d+) ratio=(\d+) ")
    sent = re.compile(prefix + r"sent=\d+ enemy=\d+ at=\d+,\d+ town=(?:true|false) own=\d+ army=(\d+) ")
    back = re.compile(prefix + r"back why=\w+ ms=\d+ sent=\d+ alive=\d+ own=\d+ foe=(\d+) ")

    def masked(line):
        if m := look.match(line):
            own, army, towers, ratio = map(int, m.groups())
            if ratio != (100 * own) // max(1, army + towers):
                raise ValueError(f"inconsistent army ratio: {line!r}")
            return line[:m.start(2)] + line[m.end(2):m.start(4)] + line[m.end(4):]
        m = sent.match(line) or back.match(line)
        return line[:m.start(1)] + line[m.end(1):] if m else line

    for a, b in zip_longest(before, after):
        if a != b and (a is None or b is None or masked(a) != masked(b)):
            raise ValueError(f"unexpected attack change on identical ticks: {a!r} vs {b!r}")


def first_change(a, b, audit_seat=None, refill_seat=None, blocked=False, army_seat=None, audit_army=None,
                 cutter_seat=None, forage_seat=None, garrison_seat=None, handoff_seat=None):
    def decisions(root):
        return (line for line in checks.events(root) if " next.save " not in line)
    traces = [sim_oracle.tick_lines(root / "ticks") for root in (a, b)]
    change = sim_oracle.first_tick_difference(*traces)
    if change is None:
        if handoff_seat is not None:
            skipped_orders(handoff_reports(decisions(a), handoff_seat), decisions(b))
            return None, None
        if garrison_seat is not None:
            check_garrisons(decisions(a), decisions(b), garrison_seat)
            return None, None
        if forage_seat is not None:
            return None, check_forage(decisions(a), decisions(b), forage_seat)
        if cutter_seat is not None:
            skipped_orders(decisions(a), without_cutter_reports(decisions(b), cutter_seat))
            return None, None
        if audit_army is not None:
            after = decisions(b)
            if audit_army == "militia":
                check_militia(decisions(a), after, army_seat)
                return None, None
            if audit_army == "weapons":
                check_weapons(decisions(a), after, army_seat)
                return None, None
            if audit_army in ("assembly", "both"):
                after = without_assembly_reports(after, army_seat)
            if audit_army in ("retire", "both"):
                check_retirements(decisions(a), after, army_seat)
            else:
                skipped_orders(decisions(a), after)
            return None, None
        if refill_seat is not None:
            check_refills(decisions(a), decisions(b), refill_seat)
            return None, None
        return None, skipped_orders(decisions(a), decisions(b), audit_seat, blocked=blocked)
    index, _, reason = change
    if reason != "differs":
        raise ValueError(f"one run stops without diverging in {b}")
    return int(traces[1][index][1]["ms"]), None


def check_modules(old, new, expected):
    changed = {k for k in old.keys() | new.keys() if old.get(k) != new.get(k)}
    if changed != set(expected):
        raise ValueError(f"expected changes to {sorted(expected)}, got {sorted(changed)}")


def compare(a, b, prices, label="turngranary", modules=("build.lua",), audit_skips=False, balances=False,
            audit_refills=False, audit_blocked=False, audit_army=None, audit_cutters=False, audit_forage=False,
            audit_garrisons=False, audit_handoff=False):
    cfg = json.loads((b / "config.json").read_text())
    seat = cfg.get("candidate_seat", 1)
    seed, = cfg["seeds"]
    pair = bank.paired_folders(a, b, seed, prices, candidate_seat=seat)
    old, new = (territory.modules(folder, seat) for folder in (a, b))
    check_modules(old, new, modules)
    for folder in (a, b):
        checks.checked_ticks(folder, bank.duel.copper.read_result(folder), cfg["seconds"])
    change, skipped = first_change(a, b, seat if audit_skips or audit_blocked else None,
                                   seat if audit_refills else None, audit_blocked, seat, audit_army,
                                   seat if audit_cutters else None, seat if audit_forage else None,
                                   seat if audit_garrisons else None, seat if audit_handoff else None)
    before, after = pair
    if any(before[k] != after[k] for k in ("first_sample_ms", "last_sample_ms")):
        raise ValueError(f"mismatched samples on {seed}")
    for policy, score, folder in zip(("control", label), pair, (a, b), strict=True):
        log = folder / "game.log"
        position = territory.describe(score, log, seat, policy, withdrawals=True, metal=True,
                                      fishing=True, supply=True, deposits=True, balances=balances)
        position["first_changed_tick_ms"] = change
        if audit_skips or audit_blocked:
            position["extra_skips_same_ticks"] = skipped
        if audit_forage:
            position["food_warnings_changed_same_ticks"] = skipped
        requests = [dict(seed=seed, seat=seat, policy=policy, **r)
                    for r in sites(log, seat, int(score["last_sample_ms"]))]
        yield position, requests


def check_change(first, tick, seed):
    """Allow one logged tick between the order and its first effect."""
    if ((first is None) != (not tick)
            or (first is not None and not 0 <= int(tick) - first < 1000)):
        raise ValueError(f"first order {first} and tick {tick} disagree on {seed}")


def score_pairs(inputs):
    """Read matched scores together with the respective game logs."""
    seen = set()
    for scores, baseline, changed in inputs:
        with scores.open(newline="") as f:
            rows = list(csv.DictReader(f))
        if not rows or len(rows) % 2:
            raise ValueError(f"unpaired scores in {scores}")
        for before, after in zip(rows[::2], rows[1::2], strict=True):
            seed, seat, label = after["seed"], int(after["seat"]), after["policy"]
            if (before["policy"] != "control" or label == "control" or (seed, seat, label) in seen
                    or any(before[k] != after[k] for k in ("seed", "seat", "last_sample_ms", "first_changed_tick_ms"))):
                raise ValueError(f"invalid score pair on {seed} in {scores}")
            seen.add((seed, seat, label))
            yield (before, baseline / seed / "game.log"), (after, changed / seed / "game.log")


def write(path, rows):
    with path.open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def output(positions_file, sites_file, results):
    """An opening may end before a Granary is available. Check every requested table."""
    positions = [row for row, _ in results]
    if not positions or len({(r["seed"], r["seat"], r["policy"]) for r in positions}) != len(positions):
        raise ValueError("empty or duplicate comparison")
    if sites_file:
        requests = [site for _, rows in results for site in rows]
        if not requests or positions_file == sites_file:
            raise ValueError("expected Granary orders and two distinct output files")
        write(sites_file, requests)
    write(positions_file, positions)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pair", required=True, type=Path, action="append", nargs=2, metavar=("OLD", "NEW"))
    parser.add_argument("--positions", required=True, type=Path)
    parser.add_argument("--sites", type=Path, help="also require and write Granary orders")
    parser.add_argument("--label", default="turngranary", help="candidate name in both CSVs")
    parser.add_argument("--module", action="append", help="exact set of changed filenames, default build.lua")
    parser.add_argument("--balances", action="store_true", help="include stock and asset value at the common cutoff")
    audit = parser.add_mutually_exclusive_group()
    audit.add_argument("--audit-skips", action="store_true",
                       help="on identical ticks allow and count only complete extra no_home_site requests")
    audit.add_argument("--audit-blocked", action="store_true",
                       help="on identical ticks check skipped blocked-plot requests and their cooldown reports")
    audit.add_argument("--audit-refills", action="store_true",
                       help="on identical ticks check commands and allow only the unpaid citizen ledger to differ")
    audit.add_argument("--audit-army", choices=("retire", "assembly", "both", "militia", "weapons"),
                       help="on identical ticks check commands and allow the specified army reports")
    audit.add_argument("--audit-cutters", action="store_true",
                       help="on identical ticks allow only the changed seat's extra cutter reports")
    audit.add_argument("--audit-handoff", action="store_true",
                       help="on identical ticks rebuild the changed seat's warning deadlines without off-map losses")
    audit.add_argument("--audit-forage", action="store_true",
                       help="on identical ticks check the changed seat's displaced food warnings")
    audit.add_argument("--audit-garrisons", action="store_true",
                       help="on identical ticks check omitted duplicate garrison orders and denied grants")
    args = parser.parse_args()
    if not args.label or args.label == "control":
        parser.error("choose a distinct name for the changed policy")
    prices = bank.exchange.prices()
    modules = args.module or ["build.lua"]
    results = [record for a, b in args.pair
               for record in compare(a, b, prices, args.label, modules, args.audit_skips, args.balances,
                                     args.audit_refills, args.audit_blocked, args.audit_army, args.audit_cutters,
                                     args.audit_forage, args.audit_garrisons, args.audit_handoff)]
    try:
        output(args.positions, args.sites, results)
    except ValueError as error:
        parser.error(str(error))
