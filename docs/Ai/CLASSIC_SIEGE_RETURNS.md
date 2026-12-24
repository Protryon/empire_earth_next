# When one escort pulls back, who gets the next order?

There are two ways to break a siege after it has started. A fighter
can receive a move to the enemy right after an attack. A timed raid
can also stop everyone, including a wounded gun, in range of defenders.
This page splits the two decisions using the same five
[raids under tower fire](CLASSIC_COUNTERFIRE.md). The [full games](#full-games)
show why the distinction matters. These are experiments on the proposed
[first gun purchase](CLASSIC_SIEGE_PURCHASE.md).

## Orders during a sortie

A working battery already pulls the infantry behind the gun. If
enemy troops get close, the ordinary target picker takes over. In
**Step**, an armed escort hit by a guard tower moves back behind a
nearby gun that can outrange and hurt that tower. For eight seconds
after the last qualifying hit the affected soldiers keep their own
orders. This protection ends if the task, destination or gun changes.
The main battery can keep everyone back for the rest of a bombardment.
Step also accounts for the tower's collision radius when picking a
firing tile. It checks the current movement destination before
issuing a fresh withdrawal.

With the original group code, a soldier on a separate assignment
could still make the **other** fighters march. The group checked
whether anyone lacked a target, including a soldier just ordered to
cover. If so, it sent a move to everyone without a separate assignment.
For example, at 3,123,190 ms in seed 1713 the same eleven soldiers
received an attack and then a move to (54, 35). The log records two
accepted orders. It cannot say whether the first ever connected.

**Orders** limits that move to units that still need a target and
leaves units with other orders out of ship avoidance. **Both** combines
Orders and Step. All ten-minute replays repeated the complete event
and tick prefixes of their five-minute counterparts, 5,436 checks
across 15 continuations. Follow the original roster even after the
raid ends in the [individual replays](results/classic_escort_orders.csv).

| Elapsed | Rule | Killed by towers | Party deaths | Guns lost | Kills | Citizen kills | Towers down | Completed non-wall buildings down |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| 5 min | Original | 39 | 61 | 2 | 124 | 61 | 1 | 26 |
| 5 min | Step | 25 | 34 | 1 | 146 | 81 | 1 | 24 |
| 5 min | Orders | 39 | 61 | 2 | 124 | 61 | 1 | 26 |
| 5 min | Both | 20 | 29 | 0 | 134 | 71 | 2 | 23 |
| 10 min | Original | 44 | 68 | 3 | 174 | 105 | 2 | 38 |
| 10 min | Step | 28 | 40 | 3 | 188 | 119 | 2 | 35 |
| 10 min | Orders | 44 | 68 | 3 | 174 | 105 | 2 | 38 |
| 10 min | Both | 25 | 41 | 3 | 202 | 131 | 3 | 32 |

The first death column counts escorts. Towers are also in the
completed building column. For Both, two groups on seed 1716 account
for 28 of the net 27 lives saved at ten minutes. In 1713 group 48,
deaths **rose** from five to nine. The gains are concentrated.

## When the timer expires

Classic ordinarily gives a raid seven minutes, with up to two
extra minutes to finish a bombardment or get through an opening.
Releasing the group normally stops it before turning its units over
to the pool. Three guns survived five minutes and died later to
mobile units, one to short swords and two to spear cavalry. Those
deaths came 40, 178 and 561 seconds after the timed releases.
The last loss is weak evidence about the release itself.

[Four of the five parties](results/classic_escort_release.csv) timed
out under Both. The other fled. Test the return order only on those
four, using the same ten minutes after contact. The first four
changes require a gun previously ordered to bombard and an armed
enemy within twelve tiles.

| At timeout | Party deaths | Guns lost | Kills | Citizen kills | Towers down | Cost lost | Cost destroyed |
|---|---:|---:|---:|---:|---:|---:|---:|
| Both | 34 | 3 | 182 | 131 | 3 | 3,900 | 11,335 |
| Stay for up to 90 seconds past the ordinary limit | 35 | 4 | 113 | 69 | 4 | 3,845 | 7,375 |
| Recall the party | 24 | 1 | 60 | 25 | 3 | 2,470 | 4,805 |
| Release without stopping | 34 | 3 | 154 | 106 | 4 | 3,980 | 9,585 |
| Send only the gun home | 43 | 0 | 114 | 73 | 3 | 3,850 | 7,535 |

Group 34 on seed 1716 had all 25 members when it timed out. Its
Catapult had 20 of 160 HP. Bringing them home together kept all 25
alive and preserved the two tower kills. But applying the same
order to group 36 on seed 1713 cost 28 citizen kills. Sending every
gun home alone cost more units overall.

[One narrower test](results/classic_escort_recall.csv) recalled the
party only if a ranged siege weapon was at half health or less with
an armed enemy nearby. This covered group 34 and the Trebuchet in
group 48 at 85 of 215 HP. Across all five parties, casualties fell
from 41 to 36, guns lost from three to two and enemy citizen kills
from 131 to 121. The unit cost exchange improved by 520. Finished
buildings destroyed fell from 32 to 29. Two decisions are too few
to price that trade confidently.

## Full games

The [two-seat Orders comparison](CLASSIC_GROUP_ORDERS.md) follows
the same soldiers and extends all unfinished games on 16 additional
maps. It also shows how the early and late exchanges differ.

Starting from Prehistoric gives earlier orders time to change
everything that follows. Use the [four selected games](results/classic_escort_full_games.csv)
with heavy siege contact for diagnosis. Include both seats across
the sample, with seed 1716 in seat two and 1713, 1780 and 1784 in
seat one. Every row below compares the change to the purchase alone.
Use the last common 30-second sample within each pair. Lead is the
difference in the resource margin after casualties using actual
deliveries. The first two columns give its mean and median change.
The others sum changes over the four games.

| Change | Mean lead | Median lead | Tower kills | Guns lost | Own citizens lost | Enemy citizens lost | Military exchange |
|---|---:|---:|---:|---:|---:|---:|---:|
| Orders | −19,624 | −24,519 | −7 | −5 | +17 | −311 | −8,810 |
| Step | −1,715 | +1,458 | +10 | −2 | +9 | −67 | −3,475 |
| Both | −17,917 | −23,923 | −5 | −4 | +18 | −242 | −4,975 |
| Exempt only waiting soldiers with Step | −9,335 | −7,521 | −1 | −3 | +6 | −260 | −13,390 |
| Allow a second gun for 64 troops after five minutes | −2,554 | +56 | +4 | +1 | +2 | −78 | −5,995 |
| Shorten that delay to a minute while one gun remains | −2,308 | +549 | +5 | 0 | +2 | −58 | −6,075 |

Tower kills here count all completed guard towers destroyed by
that player. Orders removed 14 cases with matching attack and move
selections, covering 133 unit orders. All four games changed before
the first siege volley. Merely ignoring busy units in the check for
a missing target gave the same ticks and logs as Both in all four.
This isolates a change to ordinary combat well before the new
withdrawal. A separate comparison of group orders has to start in
Prehistoric and use zero extra draws. The siege comparison still
requires a matched opening through Copper.

Only seed 1780 ended before the usual limit in any of these pairs.
The two capped sides facing a shorter game both won on extension
at 150:10 and 171:16. Both reproduced 10,544 checks and the original
events. Never infer victory from the margin at the time limit.

## Reproduce the decisions

Start with the scripts and three checkpointed games in
[the original replay recipe](CLASSIC_COUNTERFIRE.md#reproduce-the-saved-raids).
Keep the same `job`, `p`, `exe` and export of `EE_AI_EXP`.
Run in the same harness that produced the checkpoints. The exact
private groups module is required for each replay that changes it.

```bash
mkdir "$job/lib"
cp "$job/classic_lua/lib/groups.lua" "$job/lib/"
(cd "$job" && git apply --no-index --whitespace=error "$p/roll-member-orders.patch")
groups="$job/lib/groups.lua"
while read -r seed seat save group gun start; do
    for seconds in 300 600; do
        out="$job/orders-$seed-$group-$seconds"
        cutoff=$(( (start + 999) / 1000 + seconds ))
        arms=(step orders both)
        if [[ $seconds == 600 ]]; then
            arms+=(weak)
            if [[ $group != 41 ]]; then
                arms+=(stayclose bringback keepfire savegun)
            fi
        fi
        inputs=()
        for arm in "${arms[@]}"; do
            args=()
            if [[ $arm != orders ]]; then
                args+=(--siege-patch "$p/roll-step-back.patch")
            fi
            if [[ $arm != step ]]; then
                args+=(--groups "$groups")
                inputs+=(--groups "$arm" "$groups")
            fi
            case "$arm" in
                weak) args+=(--raid-patch "$p/roll-weak-gun.patch") ;;
                stayclose|bringback|keepfire|savegun)
                    args+=(--siege-patch "$p/roll-watch-gun.patch"
                           --raid-patch "$p/roll-return-$arm.patch") ;;
            esac
            python3 -I "$p/breach_resume.py" "$job/$seed" "$save" "$out-$arm" \
                --exe "$exe" --stop-seconds "$cutoff" "${args[@]}"
            inputs+=(--branch "$arm" "$out-$arm")
        done
        python3 -I "$p/breach_escort.py" "$job/$seed" "$save" "$out.csv" \
            --seat "$seat" --group "$group" --gun "$gun" --at-ms "$start" \
            --seconds "$seconds" "${inputs[@]}"
        if [[ $seconds == 600 ]]; then
            common=()
            for arm in step orders both; do
                common+=(--branch "$arm" "$out-$arm" --earlier "$arm" "$job/orders-$seed-$group-300-$arm")
            done
            python3 -I "$p/breach_escort.py" "$job/$seed" "$save" "$out-prefix.csv" \
                --seat "$seat" --group "$group" --gun "$gun" --at-ms "$start" \
                --seconds 600 "${common[@]}" --groups orders "$groups" --groups both "$groups"
        fi
    done
done <<'PARTIES'
1713 1 6428000 36 16779256 6434504
1716 2 6620000 34 33559152 6626879
1716 2 8150000 41 33565766 8163827
1713 1 7841000 48 16781391 7850384
1784 1 8185000 44 16795925 8196146
PARTIES
```

The stored tables use `fulllegcover` for Both in the return comparisons.
The other `full` names use the corresponding arm above. To compare
the games from the beginning use the same candidate and opponent as
the checkpointed games, plus seed 1780 with the original opponent.
Apply these patches to a fresh copy of that candidate for each run.
The group patches use `lib/groups.lua` relative to the candidate.
The other patches use `classic_lua` relative to its parent.

| Native arm | Patches after the purchase |
|---|---|
| `legonly` | `roll-member-orders.patch` |
| `stepback` | `roll-step-back.patch` |
| `booked` | `roll-step-back.patch` and `roll-member-busy.patch` |
| `legcover` | `roll-step-back.patch` and `roll-member-orders.patch` |
| `guard` | `roll-step-back.patch` and `roll-member-shelter.patch` |
| `quickgun`, `secondgun` | `roll-quickgun.patch` or `roll-secondgun.patch` |

For separate tests against stock Classic, use the
[paired banks](CLASSIC_SIEGE_PURCHASE.md#reproduce-the-single-change)
from the single-purchase comparison. `copper_counterfire.py` takes
two banks and a CSV of `seed,seat,offset`. The program verifies the
opponent, modules, openings, random draws and samples, and reconciles
military losses. It counts a move after an attack only when the
timestamp, player, first unit, count and selection hash match.
A hash match is evidence of a repeated selection. The column
`moved_members` counts orders and can include a unit more than once.

```bash
python3 -I "$p/copper_counterfire.py" "$bank1" "$bank2" "$contacts" "$out.csv" \
    --trial safeplant --modules siege.lua --require-contact
python3 -I "$p/copper_counterfire.py" "$bank1" "$bank2" "$openings" "$out-groups.csv" \
    --baseline home --trial keepaim --modules lib/groups.lua --from-start
```

In the first example, `safeplant` adds Step to `livegun`.
In the second, `keepaim` adds Orders to `home`. Only the latter
allows an earlier difference in Copper timing. Testing the private
module with unchanged orders in seat one on 1841 and seat two on
1842 gave identical game logs and all 19,193 checks.

[Follow the individual assaults](CLASSIC_SIEGE_SORTIES.md) for the
cost of withdrawing an entire group, holding the gun in place and
intercepting enemies near the battery.
