"""Score full Classic games with no credit for added wood stock, on both sides."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import exchange
import hospital
import local_duel as duel

SIDES = ("", "enemy_")
MEASURES = (
    "deposited_gold", "deposited_iron", "deposited_wood", "paid_wood", "stock_wood", "stored_wood",
    "deposits_less_stored_wood", "enemy_deposits_less_stored_wood",
    "net_less_stored_wood", "net_without_wood", "net_less_stored", "relative_exchange_less_stored_wood",
)


def balances(path, seat, end):
    """Read first and matched samples. The last row can belong to a much later game state."""
    if seat not in (1, 2) or end < 30_000:
        raise ValueError("expected a full opening and at least one complete interval")
    names = ("local", "opponent")
    samples = {}
    with path.open(newline="") as stream:
        for r in csv.DictReader(stream):
            ms = int(r["ms"])
            if r["seat"] not in names or (ms >= 30_000 and ms != end):
                continue
            key = (r["seat"], ms == end)
            if key in samples or int(r["seconds"]) != ms // 30_000 * 30:
                raise ValueError(f"invalid balance sample at {ms} in {path}")
            samples[key] = r
    if len(samples) != 4 or samples["local", False]["ms"] != samples["opponent", False]["ms"]:
        raise ValueError(f"expected opening and {end} ms samples for both players in {path}")
    return [(samples[name, False], samples[name, True]) for name in (names[seat - 1], names[2 - seat])]


def metrics(row, samples):
    """Subtract positive stock growth up to deliveries, never award depletion of opening reserves."""
    out = {}
    for p, (first, last) in zip(SIDES, samples, strict=True):
        stored = delivered = stock = 0
        for resource in duel.RESOURCES:
            key = "stock_" + resource
            initial, final = int(first[key]), int(last[key])
            amount = int(row[p+"deposited_"+resource])
            if amount < 0 or amount > int(last[resource]):
                raise ValueError(f"invalid {p}{resource} deliveries")
            saved = min(amount, max(0, final - initial))
            out[p+"opening_"+key] = initial
            out[p+key] = final
            out[p+"stored_"+resource] = saved
            delivered += amount
            stock += final
            stored += saved
        if delivered != int(row[p+"deposited"]) or stock != int(row[p+"stock"]):
            raise ValueError(f"stock or deliveries disagree for {p or 'tested'} side")
        out[p+"stored"] = stored
        out[p+"deposits_less_stored_wood"] = delivered - out[p+"stored_wood"]
    net = int(row["deposit_net_advantage"])
    out["net_less_stored_wood"] = net - out["stored_wood"] + out["enemy_stored_wood"]
    out["net_without_wood"] = net - int(row["deposited_wood"]) + int(row["enemy_deposited_wood"])
    out["net_less_stored"] = net - out["stored"] + out["enemy_stored"]
    relative = exchange.strategic_exchange(out["deposits_less_stored_wood"], out["enemy_deposits_less_stored_wood"],
                                         int(row["military_cost"]), int(row["enemy_military_cost"]))
    out["relative_exchange_less_stored_wood"] = relative["relative_military_exchange"]
    return out


class Spending:
    """Sum the engine's actual debits by resource, independent of the policy's order trace."""
    KINDS = ("citizens", "soldiers", "buildings", "techs", "epochs", "boats", "improve", "other")

    def __init__(self, end):
        self.end = end
        self.enabled = set()
        self.clocks = {1: [], 2: []}
        self.totals = {1: Counter(), 2: Counter()}
        self.by_kind = {1: Counter(), 2: Counter()}

    def observe(self, lines):
        """Share a pass with the order audit. Each spending report covers one period."""
        for line in lines:
            if line.startswith("EE-AI ") and (" cp spend " in line or " cp start " in line):
                _, ms, owner, source, event, body = line.split(maxsplit=5)
                if source == "cp" and owner in ("p1", "p2") and int(ms) <= self.end:
                    player = int(owner[1])
                    if event == "start" and "spending" in duel.game_log.kv(body).get("exp", "").split(","):
                        self.enabled.add(player)
                    elif event == "spend":
                        self.add(player, int(ms), body)
            yield line

    def add(self, player, ms, body):
        self.clocks[player].append(ms)
        fields = hospital.SPEND.findall(body.partition(" |")[0])
        if tuple(k for k, _ in fields) != self.KINDS:
            raise ValueError(f"invalid spending record at {ms}")
        for kind, costs in fields:
            amounts = duel.game_log.five(costs)
            self.totals[player].update(dict(zip(duel.RESOURCES, amounts, strict=True)))
            self.by_kind[player][kind] += sum(amounts)

    def purchases(self, seat):
        """Actual payments through the last complete report, summed across resources."""
        end = self.summary(seat)["paid_through_ms"]
        if end is None:
            raise ValueError(f"no payments recorded for p{seat}")
        return dict(paid_through_ms=end, **{
            "paid_" + kind: self.by_kind[seat][kind] for kind in self.KINDS
        })

    def summary(self, seat):
        """The last period can trail the sample. Leave payments blank for uninstrumented logs."""
        result = {}
        for p, player in zip(SIDES, (seat, 3 - seat), strict=True):
            clock = self.clocks[player]
            if player in self.enabled and not clock:
                raise ValueError(f"missing spending records for p{player}")
            if clock and (clock[0] > 2_000 or self.end - clock[-1] > 32_000 or any(
                    not 0 < b - a <= 32_000 for a, b in zip(clock, clock[1:]))):
                raise ValueError("incomplete spending trace")
            result[p+"paid_through_ms"] = clock[-1] if clock else None
            for r in duel.RESOURCES:
                result[p+"paid_"+r] = self.totals[player][r] if clock else None
        return result


def score(row, folder):
    return metrics(row, balances(folder / "economy.csv", int(row["seat"]), int(row["sample_ms"])))


def historical(root, rows, longer, receipts):
    """Recheck saved panels without the plots, events and tick streams used to build the original."""
    seen, clocks = set(), {}
    for row in rows:
        seed, seat, end = (int(row[k]) for k in ("seed", "seat", "sample_ms"))
        label = row["policy"]
        key = seed, seat, label
        if key in seen or not re.fullmatch(r"[\w-]+", label):
            raise ValueError(f"duplicate or invalid panel entry {key}")
        seen.add(key)
        if label in longer and int(row["matched_checks"]) > 0:
            label = longer[label]
        folder = root / str(seed) / f"{seat}-{label}"
        result = {k: row[k] for k in ("seed", "seat", "policy", "sample_ms", "result", "deposit_net_advantage")}
        for p in SIDES:
            for r in ("", *("_"+x for x in duel.RESOURCES)):
                result[p+"deposited"+r] = row[p+"deposited"+r]
        result.update(score(row, folder))
        if receipts:
            spending = Spending(end)
            for _ in spending.observe(duel.game_log.path_lines(folder / "game.log")):
                pass
            timing = end, spending.clocks
            if clocks.setdefault((seed, seat), timing) != timing:
                raise ValueError(f"spending periods differ on seed {seed}")
            result.update(spending.summary(seat))
        yield result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", type=Path)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--longer", nargs=2, action="append", default=[], metavar=("ORIGINAL", "EXTENSION"))
    parser.add_argument("--payments", action="store_true", help="also read spending traces from game.log")
    args = parser.parse_args()
    if any(not re.fullmatch(r"[\w-]+", v) for pair in args.longer for v in pair):
        parser.error("expected directory labels")
    with args.input.open(newline="") as stream:
        rows = list(historical(args.runs, csv.DictReader(stream), dict(args.longer), args.payments))
    if not rows:
        parser.error("expected a populated full game panel")
    with args.output.open("x", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
