"""Verify spare-income defender orders in Stone or Copper on stalled Classic openings."""
import argparse
from pathlib import Path
import re
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_openings as opening
import copper_scores as audit


RECEIPT = re.compile(r"next next\.print classic_lua relief\.train class=(\w+) tech=(\d+) army=(\d+) "
                     r"age=[12] slow=(\w+) draw=(\w+) cost=(\d+) income=(\d+) ")


def payments(lines, seat, *, receipts=None, age=1, end=None):
    """Check for an accepted order in the same update with exactly matching balances."""
    if age not in (1, 2):
        raise ValueError("expected Stone or Copper")
    name = "stone_defenders" if age == 1 else "copper_defenders"
    first = dict(paid_ms=None, first_unit=None, army_at_payment=None, slow=None, draw=None,
                 price=None, income=None)
    first[name] = 0
    pending = None
    for line in lines:
        if not line.startswith("EE-AI "):
            continue
        _, time, player, body = line.split(" ", 3)
        if player != f"p{seat}":
            continue
        ms = int(time)
        if end is not None and ms > end:
            continue
        if body.startswith("next next.cmd "):
            order = audit.copper_orders.TRAIN.match(body)
            stock = audit.copper_orders.STOCK.search(body)
            pending = None
            if order and stock and order[1] == order[3] == "1" and order[4] == "ok":
                pending = (ms, int(order[2]), stock.groups())
        if "relief.train " not in body or f" age={age} " not in body:
            continue
        r = RECEIPT.match(body)
        stock = audit.copper_orders.STOCK.search(body)
        if not r or not stock or pending != (ms, int(r[2]), stock.groups()):
            raise ValueError(f"unmatched defender payment at {ms}")
        pending = None
        if int(r[3]) >= 8 or int(r[6]) <= 0 or int(r[7]) < 2*int(r[6]):
            raise ValueError("unaffordable relief or enough defenders")
        if receipts is not None:
            receipts.append((ms, r.groups(), stock.groups()))
        if not first[name]:
            first.update(paid_ms=ms, first_unit=r[1], army_at_payment=int(r[3]), slow=r[4],
                         draw=r[5], price=int(r[6]), income=int(r[7]))
        first[name] += 1
    return first


def relief_window(game, start, end):
    """Record the ordinary player samples and receipts during the same ten minutes."""
    finish = min(start+600_000, end)
    soldiers = [r["army"] for r in game.game[2][game.seat].values() if start <= r["ms"] < finish]
    food = 0
    lines = list(audit.LOG.path_lines(game.path/"game.log"))
    info = audit.copper_orders.observations(lines, game.seat, start, finish, start)
    for line in lines:
        if not line.startswith("EE-AI ") or f" p{game.seat} - deposit " not in line:
            continue
        _, ms, _, body = line.split(" ", 3)
        if start <= int(ms) < finish:
            r = audit.copper_orders.DEPOSIT.match(body)
            if not r:
                raise ValueError("unrecognized resource receipt")
            if r[1] == "2":
                food += int(r[2])
    return dict(dead=info["dead"], kills=info["kills"], deposits=info["deposits"], food=food,
                samples=len(soldiers), empty=sum(n == 0 for n in soldiers),
                army_last=soldiers[-1] if soldiers else None)


def collect(root, controls, seed, offsets, draft):
    reference = "draft" if draft else "roster"
    variants = ["teamaid", "teamwatchman"] if draft else ["aid", "watchman"]
    arms = {reference: (controls, ("explore.lua",))}
    modules = ("units.lua", "explore.lua") if draft else ("units.lua",)
    arms.update({key: (root, modules) for key in variants})
    games, _ = opening.load_openings(seed, arms, offsets, single=(reference, variants[0]))
    baseline = games[reference][0]
    if baseline.roll_ms is not None or games[variants[0]][0].roll_ms is not None:
        raise ValueError("a single control only works for a stalled town")
    if len(offsets) > 1 and games[variants[1]][0].roll_ms is None:
        raise ValueError("no roll variation before Copper")
    runs = [game for group in games.values() for game in group.values()]
    end = min(max(g.game[2][g.seat]) for g in runs)
    clock = baseline.game[2][baseline.seat][end]["ms"]
    for game in runs:
        row = audit.position(game, end)
        if row["sample_ms"] != clock:
            raise ValueError("unequal sample times")
        receipt = payments(audit.LOG.path_lines(game.path/"game.log"), game.seat)
        start = receipt["paid_ms"]
        if not start:
            audit.check_replay(baseline, game.path, observation="scout.roster")
        change = audit.compare(game, baseline, earliest=start or clock)
        if start is not None and (start != change["order_ms"] or start >= (game.roll_ms or row["end_ms"])):
            raise ValueError(f"Stone comparison did not start with a paid defender on {seed}")
        earlier, later = {}, {}
        if start is not None and start < clock:
            earlier, later = [relief_window(g, start, clock) for g in (baseline, game)]
            if earlier["samples"] != later["samples"]:
                raise ValueError("different observation windows")
        epochs = game.game[3][game.seat]
        more = dict(got_copper_ms=epochs.get(2), got_bronze_ms=epochs.get(3),
                    duration_ms=min(600_000, clock-start) if earlier else None,
                    reference=reference, version="control" if game.arm == reference else game.arm.removeprefix("team"))
        more.update({"before_"+k: v for k, v in earlier.items()})
        more.update({"after_"+k: v for k, v in later.items()})
        yield row | change | receipt | more


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("controls", type=Path)
    p.add_argument("seed", type=int)
    p.add_argument("--draft", action="store_true")
    p.add_argument("--offsets", nargs="+", type=int, default=[0])
    group = p.add_mutually_exclusive_group()
    group.add_argument("--plan", action="store_true")
    group.add_argument("--longer", type=Path)
    args = p.parse_args()
    if sorted(set(args.offsets)) != args.offsets or args.offsets[0] != 0 or args.offsets[-1] > 10:
        p.error("expected increasing offsets from zero through ten")
    rows = list(collect(args.root, args.controls, args.seed, args.offsets, args.draft))
    key = rows[0]["reference"]
    directories = {row["policy"]: args.root for row in rows}
    directories[key] = args.controls
    opening.output(rows, directories, stalled=True, reference=key, plan=args.plan, longer=args.longer)
