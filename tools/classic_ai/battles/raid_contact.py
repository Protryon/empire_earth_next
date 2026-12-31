"""Recreate three raiding parties on open ground against a guarded crew."""

import argparse
from collections import Counter
from dataclasses import replace
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bombardment
import scenarios as s
import score
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import game_log

SECONDS = 180
# Order in the unit lists matters for deployment and for movement receipts.
V, C, P, L = "inf05_viking", s.CATAPHRACT, s.PIKEMAN, s.LONGBOW
F, T, A, R = s.PIKE, s.TREBUCHET, "arch06_cavalry_archer", s.ROYAL
# Party 29 on 57913 used the experimental Pikeman purchase.
# Party 40 on 57913 and party 47 on 57912 used ordinary purchases.
PARTIES = {
    "mounted": (V, V, V, V, V, P, L, P, P, V, P, P, C, C, C, C, C, P,
                C, V, V, P, V, C, V, V, C, C, C, V, C, C, C, C, V, V),
    "archers": (P, V, L, L, V, P, L, A, A, A, V, A, P, L, L),
    "battery": (F, F, T, F, A, F, F, F, F, F, F, A, A, A, T, F, F,
                R, T, F, T, F, F, A, T, R, F, F, F, F, F, F, F, F),
}


def panel():
    """Vary the guard's head count and weapons independently of the raider policy."""
    for party, troop in PARTIES.items():
        for share in (50, 75, 100):
            n = len(troop) * share // 100
            guns = 3 if n >= 10 else 2
            groups = dict(pikes=(P,)*n, horse=(s.KNIGHT,)*n,
                          mixed=((s.KNIGHT, P, L)*n)[:n],
                          cannon=(P,)*(n-guns) + (s.BASILISK,)*guns)
            for arm, guards in groups.items():
                age = 6 if party == "battery" or arm == "cannon" else 5
                for p, site, facing in [(1, 1843, 1), (2, 1982, -1)]:
                    yield s.Battle(f"{party}_{arm}_{share}", site, troop, guards + ("citizen",)*6,
                                   response="hunt", seat=p, facing=facing, start_epoch=age, raid=True)


def artillery_panel():
    """Check a second field against guards with and without a battery."""
    for name, attackers in PARTIES.items():
        for share in (75, 100):
            n = len(attackers) * share // 100
            k = max(2, n // 7)
            for arm, gun in (("pikes", None), ("catapults", s.GUN), ("trebuchets", T)):
                guns = (gun,) * k if gun else ()
                for escort in ("infantry", "combined"):
                    line = (P,) if escort == "infantry" else (P, L, s.KNIGHT)
                    guards = (line * n)[:n-len(guns)] + guns + ("citizen",) * 6
                    for seat, seed, width in ((1, 2412, 8), (2, 2437, 11)):
                        label = f"{name}_{arm}_{escort}_{share}"
                        yield s.Battle(label, seed, attackers, guards, gap=16, width=width, response="hunt",
                                       seat=seat, facing=1 if seat == 1 else -1,
                                       start_epoch=6 if name == "battery" else 5, raid=True)


def schedule(remote=False, artillery=False):
    cases = artillery_panel() if artillery else panel()
    if remote:
        # Keep the first encounter fixed. Give both versions the
        # same extra ground to withdraw across after contact.
        cases = (replace(b, retreat_tiles=18) for b in cases)
    return [b for original in cases for b in (original, replace(original, order="groups"))]


def withdrawal(lines, seat, size):
    """Distinguish an early break from the original raw strength test."""
    sent, fled, changed, back = [], [], [], []
    moves = Counter()
    roster = []
    dead = set()
    for line in lines:
        parts = line.removeprefix("debugstring ").partition(" |")[0].split()
        if len(parts) < 7 or parts[0] != "EE-AI" or parts[2] != f"p{seat}":
            continue
        ms = int(parts[1])
        fields = dict(x.split("=", 1) for x in parts[6:] if "=" in x)
        if parts[3:5] == ["cp", "unit.death"]:
            dead.add(int(fields["id"]))
        elif parts[4:7] == ["next.print", "classic_lua", "party.sent"]:
            roster.extend(int(n) for n in fields["members"].split(","))
        elif parts[4:6] == ["next.cmd", "move"] and fields.get("result") == "ok":
            alive = [n for n in roster if n not in dead]
            if alive and int(fields["n"]) == len(alive) and int(fields["first"]) == alive[0] and (
                    fields.get("ids") == game_log.selection_hash(alive)):
                moves[ms, len(alive)] += 1
        elif parts[4:7] == ["next.print", "group", "flee"]:
            fled.append(ms)
        elif parts[4:7] == ["next.print", "classic_lua", "raid.break"]:
            changed.append((ms, int(fields["left"])))
        elif parts[4:7] == ["next.print", "classic_lua", "army.raid"]:
            if "sent" in fields and parts[7] == "done":
                back.append(int(fields["back"]))
            elif "sent" in fields:
                sent.append(int(fields["sent"]))
    if (sent != [size] or len(roster) != size or len(set(roster)) != size
            or max(len(fled), len(changed), len(back)) > 1):
        raise ValueError("expected one raiding party")
    if fled and sum(count for (ms, _), count in moves.items() if ms == fled[0]) != 1:
        raise ValueError("missing or duplicate move for the surviving raiders")
    if changed:
        ms, n = changed[0]
        if fled != [ms] or moves[ms, n] != 1 or not 0 < n < size:
            raise ValueError("missing party withdrawal order")
    return dict(fled_ms=next(iter(fled), None), recalled_ms=changed[0][0] if changed else None,
                left=changed[0][1] if changed else None, at_disband=next(iter(back), None))


def delayed(lines, seat):
    """One marker when the group first decides to keep fighting."""
    seen = []
    for line in lines:
        fields = line.removeprefix("debugstring ").split()
        if (fields and fields[0] == "EE-AI" and
                fields[2:7] == [f"p{seat}", "next", "next.print", "classic_lua", "raid.hold"]):
            seen.append(int(fields[1]))
    if len(seen) > 1:
        raise ValueError("duplicate hold decision")
    return next(iter(seen), None)


def validate_change(old, new, change, hold=False, defer=False):
    if old["initial"] != new["initial"] or old["recalled_ms"] is not None:
        raise ValueError("incorrect reference or deployment")
    if hold and defer:
        raise ValueError("choose one policy")
    if defer:
        if old["deferred_ms"] is not None or new["recalled_ms"] is not None or change != new["deferred_ms"]:
            raise ValueError("a delayed withdrawal must explain the first different order")
        if change is None:
            if new["fled_ms"] != old["fled_ms"]:
                raise ValueError("withdrawals disagree without an order change")
        elif old["fled_ms"] != change or (new["fled_ms"] is not None and new["fled_ms"] <= change):
            raise ValueError("the trial must postpone the original withdrawal")
        return
    if hold:
        if new["fled_ms"] is not None or change != old["fled_ms"]:
            raise ValueError("the first changed order must be the omitted withdrawal")
    elif change != new["recalled_ms"]:
        raise ValueError("the first changed order must be the early recall")


def compare(root, remote=False, hold=False, defer=False, artillery=False):
    cases = schedule(remote, artillery)
    actual = [s.Battle.read(row) for row in json.loads((root / "cases.json").read_text())]
    setup = json.loads((root / "setup.json").read_text())
    if actual != cases or setup["seconds"] != SECONDS:
        raise ValueError("unexpected raid schedule or time limit")
    code = "trial_groups.lua"
    if hashlib.sha256((root / code).read_bytes()).hexdigest() != setup["harness"][code]:
        raise ValueError("group controller changed")
    records = score.score(root, quiet=True)
    for i in range(0, len(cases), 2):
        orders = []
        for j in (i, i+1):
            b = cases[j]
            lines = (root / f"{j:05d}" / "trace").read_text().splitlines()
            orders.append(bombardment.activity(lines, b.seat)[0])
            records[j].update(withdrawal(lines, b.seat, len(b.attack)))
            if defer:
                records[j]["deferred_ms"] = delayed(lines, b.seat)
        old, new = records[i:i+2]
        change = bombardment.difference(*orders)
        try:
            validate_change(old, new, change, hold, defer)
        except ValueError as exc:
            raise ValueError(f"raid {i+1} at {change}: {exc}") from exc
        old["changed"] = new["changed"] = change
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--score", type=Path)
    policy = parser.add_mutually_exclusive_group()
    policy.add_argument("--hold", action="store_true", help="check a trial that removes only the raid strength retreat")
    policy.add_argument("--defer", action="store_true", help="check a trial that can postpone a strength retreat")
    parser.add_argument("--remote", action="store_true", help="send survivors 18 tiles beyond their starting line")
    parser.add_argument("--artillery", action="store_true", help="use the second field with siege crews")
    args = parser.parse_args()
    if args.score:
        score.csv_file(args.out, compare(args.score, args.remote, args.hold, args.defer, args.artillery))
    else:
        if args.hold or args.defer:
            parser.error("a policy check requires --score")
        args.out.write_text(json.dumps([g.record() for g in schedule(args.remote, args.artillery)]))


if __name__ == "__main__":
    main()
