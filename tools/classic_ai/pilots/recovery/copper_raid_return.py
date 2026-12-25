"""Track the members of a raid after its last target disappears, even after release."""
import argparse
from collections import defaultdict
import csv
from itertools import zip_longest
from pathlib import Path
import sys
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_range as siege
import copper_sorties
from raid_parties import Party
from retreat_audit import fingerprint


class Log(NamedTuple):
    parties: dict
    drafts: dict
    releases: dict
    deaths: dict
    guns: dict
    swaps: dict
    order: dict


def history(lines, seat, end):
    parties, releases, deaths = {}, {}, {}
    drafts, guns = defaultdict(list), defaultdict(dict)
    swaps, order = defaultdict(list), defaultdict(list)
    token = f" p{seat} "
    for line in lines:
        if token not in line or not any(k in line for k in (
                "party.sent ", "party.swap ", "army.raid sent=", "army.raid done ", "fort.volley ",
                "cp unit.death ")):
            continue
        e = siege.cf.play.pressure.EVENT.match(line)
        if not e or int(e[2]) != seat or int(e[1]) >= end:
            continue
        ms = int(e[1])
        body = e[5].partition(" |")[0].removeprefix("classic_lua ")
        d = siege.cf.play.KV(body)
        if e[4] == "unit.death":
            deaths[d["id"]] = ms, d["killer"]
        elif body.startswith("party.sent "):
            if ms not in parties:
                parties[ms] = Party(ms, d, "")
            parties[ms].add(ms, d)
            order[ms].extend(d["members"].split(","))
            for u in d["members"].split(","):
                drafts[u].append(ms)
        elif body.startswith("army.raid sent=") and ms in parties:
            parties[ms].launch(ms, d)
        elif body.startswith("party.swap "):
            swaps[d["id"]].append((ms, d["old"], d["new"]))
            drafts[d["new"]].append(ms)
        elif body.startswith("army.raid done "):
            start = ms-int(d["ms"])
            if start not in parties:
                continue  # No roster for earlier ages.
            if start in releases or int(d["sent"]) != parties[start].sent:
                raise ValueError("different raid at release")
            releases[start] = ms, d["why"], int(d["back"])
        elif body.startswith("fort.volley ") and d["task"] == "raid":
            guns[d["group"]][d["gun"]] = ms
    if any(p.sent is None for p in parties.values()):
        raise ValueError("roster without launch")
    return Log(parties, drafts, releases, deaths, guns, swaps, order)


def membership(record, party, start):
    members = record.order[party.at].copy()
    for ms, old, new in record.swaps[party.group]:
        if party.at <= ms <= start:
            if old not in members or new in members:
                raise ValueError("unmatched raid replacement")
            members[members.index(old)] = new
    return members


def window(record, party, seat, start, end, subset=None):
    """At most three minutes. Report separately who already went on a new raid."""
    drafts, deaths, guns, swaps = record.drafts, record.deaths, record.guns, record.swaps
    members = membership(record, party, start)
    available = {u for u in members if u not in deaths or deaths[u][0] > start}
    if subset is not None:
        available.intersection_update(subset)
    shots = [u for u, ms in guns[party.group].items() if ms <= start and u in available]
    casualties = {}
    for u in available:
        if u not in deaths:
            continue
        t, by = deaths[u]
        if t >= min(start+180000, end):
            continue
        casualties[u] = (t-start, by.startswith(f"{3-seat}:b_guard_tower_"),
                         any(start < draft <= t for draft in drafts[u]))
    out = dict(swaps=sum(party.at <= ms <= start for ms, _, _ in swaps[party.group]),
               available=len(available), active_guns=len(shots), observed_ms=min(180000, end-start))
    for s in (60, 180):
        lost = [(tower, drafted) for ms, tower, drafted in casualties.values() if ms < s*1000]
        out[f"lost_{s}"] = len(lost)
        out[f"tower_{s}"] = sum(tower for tower, _ in lost)
        out[f"before_next_{s}"] = sum(tower and not drafted for tower, drafted in lost)
    return out


def sample(row, party, record, start, end):
    done, reason, back = record.releases.get(party.at, (None, None, None))
    return (dict(seed=row["seed"], seat=row["seat"], offset=row["offset"], policy=row["policy"],
                 group=party.group, sent_ms=party.at, sent=party.sent, roster=len(party.members),
                 start_ms=start, released=done, reason=reason, back=back, end_ms=end)
            | window(record, party, int(row["seat"]), start, end))


def survey(rows, roots, policy):
    seen = set()
    for row in rows:
        if row["policy"] != policy:
            continue
        key = tuple(row[k] for k in ("seed", "seat", "offset"))
        if key in seen:
            raise ValueError("repeated control game")
        seen.add(key)
        end = int(row["end_ms"])
        rec = history(siege.source(roots, row), int(row["seat"]), end)
        for t, (ms, _, _) in rec.releases.items():
            yield sample(row, rec.parties[t], rec, ms, end)


def recall(right, i, seat):
    """A partial recall prints its roster only after the move succeeds."""
    ms = int(right[i].split()[1])
    prefix = f"EE-AI {ms} p{seat} next "
    m = siege.cf.play.KV(right[i].partition(" |")[0])
    if m["result"] != "ok":
        raise ValueError("failed partial recall")
    tag, selected = None, []
    for line in right[i+1:]:
        if not line.startswith(prefix+"next.print classic_lua fort.recall "):
            break
        data = siege.cf.play.KV(line.partition(" |")[0])
        selected.extend(data.pop("members").split(","))
        if tag and tag != data:
            raise ValueError("mismatched partial recall chunks")
        tag = data
    if not tag or m["n"] != tag["n"] or len(selected) != int(m["n"]) or not selected:
        raise ValueError("missing partial recall roster")
    if (m["first"] != selected[0] or m["ids"] != fingerprint(list(map(int, selected)))
            or f"{m['a']},{m['b']}" != tag["to"]):
        raise ValueError("wrong partial recall order")
    return dict(prefix=i, ms=ms, group=tag["group"], at=tag["at"], home=tag["to"],
                moved=m["n"], first=m["first"], ids=m["ids"], waypoint=f"{m['a']},{m['b']}",
                selected=",".join(selected))


def first(left, right, seat, row):
    marker = f" p{seat} next next.print classic_lua fort."
    for i, (a, b) in enumerate(zip_longest(left, right)):
        if a == b:
            continue
        partial = b and f" p{seat} next next.cmd move " in b
        if not b or (not partial and not any(marker+k+" " in b for k in ("return", "deadline"))):
            raise ValueError(f"return is not the first change at event {i}")
        ms = int(b.split()[1])
        if any(row.get(k) and int(row[k]) < ms for k in ("tick_ms", "opponent_ms", "order_ms")):
            raise ValueError("return follows a changed battle")
        if partial:
            if ms != int(row["order_ms"]):
                raise ValueError("partial recall is not the first order")
            return recall(right, i, seat)
        d = siege.cf.play.KV(b.partition(" |")[0])
        # At the timeout the group starts retreating when its turn arrives.
        # Other parties can receive orders first, in the very same tick.
        choices = []
        for move in right[i+1:]:
            if not move.startswith(f"EE-AI {ms} "):
                break
            if move.startswith(f"EE-AI {ms} p{seat} next next.cmd move "):
                m = siege.cf.play.KV(move.partition(" |")[0])
                if m["result"] == "ok" and m["n"] == d["n"]:
                    choices.append(m)
            if marker+"return " in b:
                break
        if not choices or ms != int(row["order_ms"]):
            raise ValueError("missing accepted return move")
        if len(choices) > 1:
            raise ValueError("ambiguous order for return")
        m = choices[0]
        return dict(prefix=i, ms=ms, group=d["group"], at=d["at"], home=d["to"],
                    moved=m["n"], first=m["first"], ids=m["ids"], waypoint=f"{m['a']},{m['b']}")
    if any(row.get(k) for k in ("tick_ms", "opponent_ms", "order_ms")):
        raise ValueError("no return in a changed game")
    return None


def interim(events, seat, end, start, original):
    """Value the fighting left behind before each surviving member goes on another raid."""
    party = Party(start, dict(id="0", phase="0", n=len(original)), "")
    party.members = set(original)
    party.opponent = 3-seat
    tick, hits = None, {}
    for ms, who, verb, body, d in siege.cf.escort.events(events, min(start+180000, end)):
        if ms <= start:
            continue
        if ms != tick:
            tick = ms
            hits.clear()
        if who == seat and verb == "next.print":
            if body.startswith("party.sent "):
                party.members.difference_update(d["members"].split(","))
            elif body.startswith("party.swap "):
                party.members.discard(d["new"])
        if verb == "hit":
            hits[int(d["owner"]), d["victim"]] = d["source"], (d["x"], d["y"])
            party.hit(ms, seat, who, d)
        elif verb in ("next.death", "unit.death", "building.lost"):
            party.loss(ms, seat, who, verb, d, hits)
    return {"interim_"+k: party.c[k] for k in ("hits", "incoming", "citizens", "gold", "iron",
                                                  "buildings", "killed", "killed_value", "lost", "lost_value")}


def pressure(events, seat, end, start, original, log):
    """Separate the next party from all attacks launched after this decision."""
    reports = [r for r in copper_sorties.parties(events, seat, end-1, False) if r["at_ms"] > start]
    first = reports[0] if reports else {}
    launch = first.get("at_ms")
    reuse = len(original.intersection(log.order[launch])) if launch else None
    out = dict(next_ms=launch, delay=launch-start if launch else None, reuse=reuse, later=len(reports))
    for k in ("members", "hits", "citizens", "metal_at_work_or_recent", "killed", "lost"):
        out["next_"+k] = first.get(k)
        out["later_"+k] = sum(r[k] for r in reports)
    return out | interim(events, seat, end, start, original)


def compare(rows, roots):
    for seat, a, b in siege.withdraw.games(rows):
        logs = [list(siege.source(roots, row)) for row in (a, b)]
        call = first(*logs, seat, b)
        if not call:
            continue
        end = int(a["sample_ms"])
        if call["ms"] >= end:
            raise ValueError("return outside sample")
        original = None
        for row, events in zip((a, b), logs, strict=True):
            rec = history(events, seat, end)
            parties = [p for p in rec.parties.values() if p.group == call["group"] and p.at < call["ms"]]
            if len(parties) != 1 or call["first"] not in membership(rec, parties[0], call["ms"]):
                raise ValueError("missing party on first order")
            p = parties[0]
            if original and (p.at != original.at or p.members != original.members):
                raise ValueError("different raiders in the two games")
            original = p
            members = [u for u in membership(rec, p, call["ms"])
                       if u not in rec.deaths or rec.deaths[u][0] > call["ms"]]
            selected, subset = members, {}
            if "selected" in call:
                moved = set(call["selected"].split(","))
                selected = [u for u in members if u in moved]
                if rec.releases.get(p.at, ())[:2] != (call["ms"], "nowhere"):
                    raise ValueError("partial recall without a matching release")
                if ",".join(selected) != call["selected"]:
                    raise ValueError("partial recall outside the living roster")
                detail = (window(rec, p, seat, call["ms"], end, moved)
                          | interim(events, seat, end, call["ms"], moved))
                subset = {"selected_"+k: v for k, v in detail.items()}
            exact = int(fingerprint(list(map(int, selected))) == call["ids"] and len(selected) == int(call["moved"]))
            if not exact:
                raise ValueError("return order does not match the living roster")
            yield (sample(row, p, rec, call["ms"], end) | call | dict(exact=exact)
                   | pressure(events, seat, end, call["ms"], set(members), rec) | subset)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", nargs=2, type=Path)
    parser.add_argument("games", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--survey", metavar="POLICY", help="measure every release in a reference arm")
    args = parser.parse_args()
    with args.games.open(newline="") as f:
        games = csv.DictReader(f)
        result = list(survey(games, args.root, args.survey) if args.survey else compare(games, args.root))
    siege.cf.panel.write(args.output, result)
    print(len(result), "parties")
