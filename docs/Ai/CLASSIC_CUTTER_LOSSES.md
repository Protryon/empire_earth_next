# Where to send the next woodcutter after a raid

Classic now tries another stand after two recent deaths among
citizens sent to the same tree. Across **24 Low starts**, the
change prevented 193 land combat deaths in total. Of that
difference, 184 were within 12 tiles of town. The last eight
starts alone cost 23 more lives. The evidence is strongest
for trying a different destination after repeated losses near
home. It does not establish that the new route is safe.

## Why repeated losses matter

The worker log can identify the last accepted gathering order
before contact, or before a recall interrupted the job. For
each citizen killed by the enemy, count earlier victims sent to
that same target who were already dead when this citizen was
dispatched. Look back three minutes at dispatch. This excludes
other members of a crew sent out together and then wiped out.

| Both seats, orders at or after minute 45 | [809–824](results/classic_pressure_cvtseries_gather.csv) | [825–840](results/classic_pressure_quicker_gather.csv) |
| --- | ---: | ---: |
| Located deaths after gathering orders | 1,135 | 1,410 |
| Prior death at dispatch | 454 | 523 |
| Of those, deposited nothing before contact | 371 | 393 |
| Three or more prior deaths | 275 | 358 |
| Of those, deposited nothing before contact | 253 | 278 |

This first count includes **all gathering targets**. A worker
can die on approach, on another job or in retreat. A deposit
can come from a previous load. We selected victims, so this
table cannot tell us what fraction of the trips succeeded.
[Earlier trials](CLASSIC_TREE_CREWS.md) split busy crews
based on head count alone.

## Rule in play

* Remember a worker's last accepted gathering order if it was
  wood. Clear it on a different gathering job, unit replacement
  or death. Count a death only with a recorded killer and a
  wood order at most 90 seconds old. A refusal leaves the
  previous assignment intact.
* Two such deaths within 90 seconds put that tree on watch for
  two minutes. The warning applies to **new** jobs from Copper
  onward. Existing workers stay at their posts. Deathmatch
  does not participate. The workforce estimate keeps its usual
  tree probe.
* At most once per decision step, check up to 60 trees within
  30 tiles of town. Require a completed non-Granary drop
  building within eight tiles, no recorded danger at either
  end and no visible armed enemy within eight tiles of the
  tree. Skip other trees under warning.
* Prefer the nearest eligible tree to the worker, more than
  eight tiles from the rejected one. Keep the normal reach and
  tower checks. A batch uses the worker leading that choice.
  Keep the original job if the search fails. A known-danger
  check on two points is weaker than guarding the entire walk.

[Dispatch tests](../../tools/classic_ai/pilots/recovery/cutter_losses_tests.lua)
cover expiry, mixed orders, a duplicate death, a replaced unit,
danger near the drop, a blocked walk, a tower and a refusal.
The [reader](../../tools/classic_ai/pilots/recovery/cutter_losses.py)
pairs each `cutters.offer` with the next command receipt.
A `dest=0` offer records a failed search. `cutters.loss`
gives the order time and the deadline for the tree.

## Replaying losses

On eight selected games from verified minute-45 saves, `cutwatch`
reported the alternative but kept the original destination.
It matched the unchanged checksum history throughout each
window. `cutaway` took the alternative. Follow each named
worker once after their first accepted offer with an available
alternative and five full minutes of follow-up. Count wood only
before the next order. Count deaths anywhere in the interval.

| Four games per row | Wood returned by workers, usual → new | Workers killed, usual → new | Town deposits, change | Citizen combat deaths, change |
| --- | ---: | ---: | ---: | ---: |
| [809, 815, 823, 824](results/classic_pressure_cutfirst.csv) | [27/164 → 54/134](results/classic_pressure_cutfirst_cutter_losses.csv) | 32 → 18 | −1,581 | +25 |
| [826, 827, 834, 837](results/classic_pressure_cutnext.csv) | [16/365 → 53/262](results/classic_pressure_cutnext_cutter_losses.csv) | 92 → 48 | +20,249 | −156 |

These later dispatches differ in count and identity. The
[first changed orders](results/classic_pressure_cuttwins.csv) compare
the same workers at the same time. The reader requires identical
offers until the first change, verifies the first differing
command across both players and allows up to two sampled
checksums for the change to affect the world.

There were 70 such workers on 15 of the 17 replays. After
five minutes, **17 brought wood back before reassignment
instead of six**, delivering 465 instead of 135. Hits fell
from 27 to 21 workers, and deaths from 14 to 11. In the
first two minutes 65 of 70 were reassigned under the old
rule and 49 under the new one. The named worker may be
leading a batch. This count omits any followers without
their own offer. It covers one dispatch per game. On 864
the same citizen returned 30 wood either way, even though
the later fighting went badly.

## From Prehistoric

`cutclear` also drops old warnings and replaced worker IDs.
It reproduced all 152,755 sampled checksums of `cutaway` across
841–856. The first series used scripts at `7abc1c2273`. The
second used `eaf883cd64` on eight further seeds. Both used
`aa31a60a73` for the simulation, Low stock, random civilizations
and a 150-minute limit. Change P1 on even seeds and P2 on odd
ones, keeping the other player's scripts fixed.

| Same seat through the earlier shared sample | [841–856](results/classic_pressure_woodclean.csv) | [857–864](results/classic_pressure_woodverify.csv) |
| --- | ---: | ---: |
| Changed games | [6/16](results/classic_pressure_woodclean_cutter_losses.csv) | [3/8](results/classic_pressure_woodverify_cutter_losses.csv) |
| Land combat deaths of citizens | 1,633 → 1,417 | 443 → 466 |
| Within 12 tiles | 781 → 662 | 193 → 128 |
| 13–24 tiles | 641 → 539 | 192 → 276 |
| 25 tiles or farther | 211 → 216 | 58 → 62 |
| Workers left | 1,701 → 1,768 | 875 → 874 |
| Deposits | 1,311,971 → 1,342,757 | 758,669 → 756,252 |
| Soldier spending | [289,581 → 298,449](results/classic_pressure_woodclean_spend.csv) | [147,788 → 147,168](results/classic_pressure_woodverify_spend.csv) |
| Army left | 678 → 710 | 442 → 446 |
| Army losses | 2,662 → 2,763 | 1,310 → 1,283 |
| Military exchange at list prices | +14,965 → +15,300 | −15,775 → −13,355 |
| Wins / losses / capped | 3 / 3 / 10 → 3 / 3 / 10 | 1 / 2 / 5 → 1 / 1 / 6 |

The reduction in land combat deaths held on seven of nine
changed maps. The combined gain was 28,369 in deposits and
36 soldiers left, with 74 extra soldiers lost. The number
reaching Bronze stayed at 19. On 846 defeat came 13:46 later.
On 854 it came 7:43 earlier. On 863 the town survived to the
cap with 20 workers, zero soldiers and 127 enemy soldiers.
That is a delay, with little chance of a comeback. On 864 the
town lost 25 more citizens and deposited 4,653 less. Check the
approach to the alternate stand on that map before extending
this rule to other workers.

The [High game](results/classic_pressure_woodhigh.csv) on 1323416794
used the player restrictions and civilizations from the
[third playtest](CLASSIC_GAME_3.md) with `eaf883cd64` on
both sides. Changing player two produced [no offers](results/classic_pressure_woodhigh_cutter_losses.csv).
Checksums and [payments](results/classic_pressure_woodhigh_spend.csv)
matched throughout the two hours.

On 845 the save at 5,750,276 ms had an active warning on
tree 381 until 5,865,431. The save at 3,700,451 ms on 854
had one death on tree 291. The second death at 3,721,789
led to an order for tree 475. The reloads matched all
3,801 and 1,908 remaining checksums respectively.

The live version, `cutowned`, additionally forgets the previous
assignment when an enemy converts a worker. A conversion by
itself never counts as a death. The fixture covers that event.
The final comparison below checks both reloads plus 864 against
`cutclear`.

## Reproduction

Start with a clean work directory and `play_pressure` from the
[duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction).
Use the [window helpers](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction)
and the frozen `run299` plus `group_base` from the
[rematch](CLASSIC_PLAYTEST_RECHECK.md#reproduction). Keep
`EE_AI_EXP=deposits,spending`. Output names drop the
`classic_pressure_` prefix. Start with `exe` pointing to the
release simulator from `caa65b9f5c`.

```bash
set -eo pipefail
pairs=()
wood_bank() {
    local n
    for n in "$@"; do
        play_pressure "$work/saves" selfplan "$n" "$((1+n%2))" 9000 2700000
    done
}
watch_tree() {
    local group=$1 seed=$2 seat=$3 end=$4
    games=()
    play_window "$group" "$seed" "$seat" 45 "$end" cutwatch cutclear
    pairs+=(--pair "$work/$group/cutwatch/$seed" "$work/$group/cutclear/$seed")
    if [[ $group == cutfirst || $group == cutnext ]]; then
        play_window "$group" "$seed" "$seat" 45 "$end" cutaway
        cmp "$work/$group/cutclear/$seed/ticks" "$work/$group/cutaway/$seed/ticks"
    fi
}
wood_early() {
    local group=$1 n t
    shift
    games=()
    for n in "$@"; do
        for t in cutwatch cutaway; do
            games+=(--trial "$t" "$work/$group/$t/$n")
        done
    done
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${games[@]}" >"$work/$group.csv"
    python3 -I "$p/cutter_losses.py" "${games[@]}" >"$work/${group}_cutter_losses.csv"
}
count_losses() {
    local label=$1 n
    shift
    mkdir -p "$work/$label"
    for n in "$@"; do ln -s "$work/saves/selfplan/$n" "$work/$label/$n"; done
    python3 -I "$p/cutter_losses.py" --controls "$work/$label" >"$work/${label}_gather.csv"
}
group_base 9c7ba6631f
wood_bank {809..824}
count_losses cvtseries {809..824}
watch_tree cutfirst 809 1 145
watch_tree cutfirst 815 2 150
watch_tree cutfirst 823 2 145
watch_tree cutfirst 824 1 86
wood_early cutfirst 809 815 823 824
```

For the remaining games set `exe` to the release build at
`aa31a60a73`.

```bash
group_base 7abc1c2273
wood_bank {825..856}
count_losses quicker {825..840}
watch_tree cutnext 826 1 144
watch_tree cutnext 827 1 116
watch_tree cutnext 834 2 145
watch_tree cutnext 837 1 150
wood_early cutnext 826 827 834 837
for n in 845 846 851 853 854 856; do watch_tree treeplay "$n" "$((1+n%2))" 150; done

wood_score() {
    local label=$1 dir=$work/saves n
    shift
    local args=(--label cutclear --module resource.lua --module militia.lua --audit-cutters)
    for n in "$@"; do args+=(--pair "$dir/selfplan/$n" "$dir/cutclear/$n"); done
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" \
        --positions "$work/$label.csv" --sites "$work/$label-sites.csv"
    python3 -I "$p/matched_spending.py" "${args[@]}" >"$work/${label}_spend.csv"
    python3 -I "$p/cutter_losses.py" --scores "$work/$label.csv" \
        "$dir/selfplan" "$dir/cutclear" >"$work/${label}_cutter_losses.csv"
}
for n in {841..856}; do
    seat=$((1+n%2))
    checkpoint=
    if [[ $n == 845 ]]; then checkpoint=5750000; fi
    if [[ $n == 854 ]]; then checkpoint=3700000; fi
    play_pressure "$work/saves" cutaway "$n" "$seat" 9000
    play_pressure "$work/saves" cutclear "$n" "$seat" 9000 "$checkpoint"
    cmp "$work/saves/cutaway/$n/ticks" "$work/saves/cutclear/$n/ticks"
    if [[ -n $checkpoint ]]; then
        play_pressure "$work/saves" cutowned "$n" "$seat" 9000 "$checkpoint"
        cmp "$work/saves/cutowned/$n/ticks" "$work/saves/cutclear/$n/ticks"
    fi
done
wood_score woodclean {841..856}

group_base eaf883cd64
wood_bank {857..864}
for n in {857..864}; do play_pressure "$work/saves" cutclear "$n" "$((1+n%2))" 9000; done
wood_score woodverify {857..864}
play_pressure "$work/saves" cutowned 864 1 9000
cmp "$work/saves/cutowned/864/ticks" "$work/saves/cutclear/864/ticks"
for n in 857 863 864; do watch_tree freshcuts "$n" "$((1+n%2))" 150; done
python3 -I "$p/cutter_losses.py" "${pairs[@]}" >"$work/cuttwins.csv"
play_pressure "$work/saves" selfplan 1323416794 2 7200 2700000
play_pressure "$work/saves" cutclear 1323416794 2 7200
wood_score woodhigh 1323416794

python3 -I "$p/cutter_losses_tests.py"
python3 -I "$p/granary_pairs_tests.py"
python3 -I "$p/matched_spending_tests.py"
for f in docs/Ai/results/classic_pressure_{cvtseries_gather,quicker_gather,cuttwins,cutfirst*,cutnext*,woodclean*,woodverify*,woodhigh*}.csv; do
    cmp "$f" "$work/${f#docs/Ai/results/classic_pressure_}"
done
```
