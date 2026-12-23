# Which parts of a lucky game can Classic repeat?

On 1194, the best run picked a Simple Bowman, paid for an
effective force, found more iron early and eventually won.
We tried giving the other games the same unit preference, a
different way to search for iron, or both a normal explorer and a
reserve scout. We could reproduce early staffing much more reliably
than the military result.

This is the **discovery** set. The same rolls helped us choose
the experiments. See the [protocol](CLASSIC_ROLL_PROTOCOL.md) for
the separate tests of the resulting hypotheses.

## Change a decision and keep the next draw

We took the [ordinary hospital games](CLASSIC_RANDOM_DRAWS.md)
and ran all three Copper favorites on **every** one of the eleven
offsets. Each time, P2 made the same two natural draws. We only
substituted a class if it was among the available choices. We
changed no later preferences directly. On each offset the forced
choice matching the natural choice reproduced every recorded tick
and gameplay event. All three runs at offset ten matched their
earlier [aligned runs](results/classic_roll_favorite.csv).

The table uses [the 44 games](results/classic_roll_choices.csv).
The ordinary row repeats one of the three forced choices in each
column of the experiment. Leads, troops and workers are at minute
150. The last column is the mean time from the Copper callback
to reaching Bronze. All 44 reached it.

| Preference | Positive balances | Worst balance | Median balance | Mean balance | Mean workers | Mean troops | Minutes to Bronze |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Natural | 5 | −24,242 | −7,055 | +5,395 | 114.3 | 38.5 | 24.3 |
| Horseman | 9 | −15,794 | +13,100 | +10,991 | 120.9 | 39.0 | 23.8 |
| Maceman | 3 | −33,882 | −11,071 | −9,322 | 99.6 | 16.0 | 28.0 |
| Simple Bowman | 5 | −27,731 | −10,108 | +4,197 | 114.4 | 44.3 | 24.0 |

The balance is the [deposit advantage after losses](CLASSIC_ROLL_COMPARISONS.md#results).
Horsemen led on six offsets, Macemen on three and Bowmen on two.
The two highest scores were both Bowman games. Choosing the highest
score *after* each game would yield a mean of +19,437. Even this
impossible strategy trailed on offsets zero and one.

The narrower idea of changing only the three natural Maceman picks
to Horsemen gained on all three and left both excellent Bowman games
intact. Looking up those eleven rows gives a mean of +13,069, a
minimum of −22,151 and seven leads. The other eight picks stay the
same by construction. This is a hypothesis chosen with hindsight.

## What did the towns actually buy?

The [favorite](../../data/ai/classic_lua/main.lua) affects standing
recruitment, [group composition](../../data/ai/classic_lua/army.lua)
and [demand for resources](../../data/ai/classic_lua/econ.lua).
It does not guarantee a purchase. On this map P2 started Copper
with 980 food, 1,456 wood, 576 gold and **11 iron**.

By [list price](../../data/db/dbtechtree.csv), a Spearman and a
Maceman each need 30 food and 30 iron. A Horseman costs 60 food
and 60 gold, a Simple Bowman 40 wood and 30 gold. Classic processes
[requests in epoch order](../../data/ai/classic_lua/units.lua).
In the first ten minutes of Copper, each of the 133 unaffordable
Maceman orders in the forced Maceman games had a paid Spearman
order earlier in the **same update**. On offset three at 3,028,701 ms,
the Spearman left 11 iron. The next Barracks refused the Maceman.

| Orders across eleven starts | Citizens | Spearmen | Bowmen | Horsemen | Macemen | Maceman affordability refusals |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Natural | 224 | 112 | 132 | 36 | 0 | 59 |
| Horseman | 225 | 126 | 83 | 79 | 0 | 38 |
| Maceman | 250 | 133 | 89 | 30 | 0 | 133 |
| Simple Bowman | 211 | 99 | 170 | 17 | 0 | 38 |

This counts accepted training receipts, not completions. A refusal
costs no metal. Picking a unit funded with gold could let the
standing order proceed while the older queue is still consuming
iron. The preference also changes later choices, so these receipts
alone cannot explain the final score.

In [eight more maps](results/classic_roll_riders.csv) we forced
Horsemen at offsets 0 and 10. Seven pairs improved the balance,
six declined and three were unchanged. The mean gain was 11,019
and the median was zero. Leaving out 1202 dropped the mean gain
to 416. In the six cases replacing a Maceman, the gain averaged
only 241 and citizen combat deaths increased by 31 per game.
**Keep the random preference for now.** Test the narrower rule
when iron cannot pay for a Maceman and food and gold can already
pay for a Horseman.

## What the scout found

By the first report around minute 66 on 1194, all five natural games
with a later positive balance had three full iron sites. The other six had
not. This split was found by looking back at the outcomes.
The opening knew iron near (68, 46) and (90, 47). Discovering
the site at (86, 69) could add a third crew. The AI had to
find the site itself. None of the pilots knows its coordinates.

* [Sweep](../../tools/classic_ai/pilots/recovery/roll-survey.patch)
  sends the regular idle land explorer toward nearby unexplored
  land on the home continent during Copper and Bronze.
* [Clear](../../tools/classic_ai/pilots/recovery/roll-clear.patch)
  skips targets in known danger or under enemy influence. A
  safe destination does not establish a safe route.
* [Dog](../../tools/classic_ai/pilots/recovery/roll-dog.patch)
  keeps normal exploration and can buy a second Canine Scout
  after five minutes of Copper. Iron or gold must have two or
  fewer crews, positive demand and no further increase for a
  minute. The purchase also checks defense, citizen orders,
  food, a spare producer and a survey destination.
* [Claim](../../tools/classic_ai/pilots/recovery/roll-claim.patch)
  adds immediate assignment to Dog. On offset four, the army
  drafted the extra dog before the exploration manager acted.
  The dog received 687 accepted attack orders naming it first
  before its first survey. It scored no hits. The first survey came
  38.3 game minutes after purchase. Claim gave that order after
  28.6 seconds, just as training finished.

The [55 rows](results/classic_roll_scouts.csv) include all eleven
rolls per policy. A full site means the AI reported all six slots
assigned. The delivery columns count what arrived at drop sites.
Times below refer to minutes since the game started.

| Policy | Three iron sites by 60 / 75 / 90 | Mean iron | Mean deposits | Mean citizen combat deaths | Mean military exchange | Worst balance | Mean balance |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Natural | 2 / 5 / 5 | 11,745 | 118,383 | 28.7 | +2,313 | −24,242 | +5,395 |
| Sweep | 4 / 5 / 9 | 13,138 | 120,879 | 31.1 | −357 | −20,774 | +4,279 |
| Clear | 8 / 9 / 11 | 12,487 | 117,877 | 22.6 | +1,152 | −22,232 | −1,253 |
| Dog | 2 / 6 / 7 | 12,504 | 120,502 | 26.8 | +1,741 | −33,551 | +8,167 |
| Claim | 3 / 7 / 8 | 12,268 | 119,356 | 33.7 | +2,436 | −22,151 | +7,915 |

Clear solved the staffing problem on every roll by minute 90.
It also cut the two largest leads from 54,948 and 70,907 to
29,588 and 4,903. The median paired gain was 7,395 even though
the mean fell by 6,648. A rule that replaces the normal scout's
route can cost opportunities elsewhere.

Dog and Claim paid for a scout on just three rolls. The eight
others include every game with a positive natural balance.
Claim increased iron deliveries in all three changed games.

| Roll | First three sites, natural → Claim | Extra iron | Citizen combat deaths | Balance change |
| --- | --- | ---: | ---: | ---: |
| 1 | 100½ → 59½ min | +991 | 20 → 98 | −14,096 |
| 3 | Never → 64½ min | +3,671 | 54 → 14 | +29,132 |
| 4 | 107 → 68½ min | +1,086 | 24 → 41 | +12,685 |

On roll one, 94 citizens died in combat after minute 55, six of
them within eight tiles of (86, 69). Of the 94, **63 died
between minutes 100 and 120**. At minute 95 the town had no
army. At minute 107½ the remaining two soldiers had 10,116
strength against 132,342 of visible threat. This is a reason
to test the response to the raid separately from the survey.
It does not prove the survey had no part in the eventual losses.

## Reproduction

Start with the [map comparison](CLASSIC_ROLL_COMPARISONS.md#reproduction)
through its first code block. Use the same shell and directories.
The extra controls below check the forced choices against the
original games, all three aligned histories and every inactive
scouting fallback.

```bash
scout_arm() {
    local name=$1 label=$2 tmp patchfile
    shift 2
    tmp=$(mktemp -d)
    mkdir "$tmp/classic_lua"
    cp "$base/explore.lua" "$tmp/classic_lua/"
    for patchfile in "$@"; do
        (cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-$patchfile.patch")
    done
    overlay "rng$name$label" "$label"
    mv "$tmp/classic_lua/explore.lua" "$scripts/rng$name$label/"
    rmdir "$tmp/classic_lua" "$tmp"
}
for label in {00..10}; do
    overlay "rnghorse$label" "$label" cav03_horseman
    overlay "rngmace$label" "$label" inf03_maceman
    overlay "rngbow$label" "$label" arch03_simple_bowman
    scout_arm sweep "$label" survey
    scout_arm clear "$label" clear
    scout_arm dog "$label" dog
    scout_arm claim "$label" dog claim
    for arm in horse mace bow sweep clear dog claim; do
        run_game "$work/regular" "rng$arm$label" 1194 2 9000
    done
done
rider() {
    scores "$@" --training --check-choices ward --arm ward:build,civ \
        --arm horse:build,civ:cav03_horseman
}
scores "$work/regular" 1194 --training --check-choices ward \
    --arm ward:build,civ --arm horse:build,civ:cav03_horseman \
    --arm bow:build,civ:arch03_simple_bowman --arm mace:build,civ:inf03_maceman >"$work/choices.csv"
scores "$work/regular" 1194 --training --arm ward:build,civ \
    --arm sweep:build,civ,explore --arm clear:build,civ,explore \
    --arm dog:build,civ,explore --arm claim:build,civ,explore >"$work/scouts.csv"
for n in {1201..1208}; do
    for label in 00 10; do
        run_game "$work/first" "rnghorse$label" "$n" "$((1 + n % 4 / 2))" 9000
    done
done
rider "$work/first" {1201..1208} --offsets 0 10 >"$work/riders.csv"
for label in choices scouts riders; do
    cmp "$work/$label.csv" "$dest/classic_roll_$label.csv"
done
python3 -I - "$p" "$work" <<'PY'
import csv, sys
from pathlib import Path
from types import SimpleNamespace
sys.path.insert(0, sys.argv[1])
import copper_scores
work = Path(sys.argv[2])
def folder(name, i):
    return work / "regular" / f"rng{name}{i:02d}" / "1194"
def equal(left, right):
    copper_scores.check_replay(SimpleNamespace(path=left), right)
for name, i in (("horse", 0), ("mace", 3), ("bow", 8)):
    equal(folder(name, 10), folder("land", i))
for row in csv.DictReader((work/"scouts.csv").open()):
    if row["policy"] in {"dog", "claim"} and not row["scout_paid_ms"]:
        i = int(row["offset"])
        equal(folder(row["policy"], i), folder("ward", i))
PY
```
