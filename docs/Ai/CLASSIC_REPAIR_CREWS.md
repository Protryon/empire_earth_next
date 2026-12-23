# Who gets through when a wall is under attack?

**Keep the ordinary repair rule.** Stopping long walks into combat
reduced the number of workers killed after wall orders. On 1124 the
attackers broke through 25 minutes sooner. Across all eight tests
the town-level citizen toll went up by six and the armies finished
42 soldiers smaller. A repair trip can buy time for other workers,
even when the person sent there is in danger.

## Where the workers died

The [orders preceding combat deaths](results/classic_pressure_walllosses.csv)
cover both seats in 16 Low Pre starts from minute 60. For 283 of
1,826 land citizen combat deaths, repair was the last accepted job
before first contact or before the associated recall. In 43 cases a
later building loss identified that target as a wall or gate. The
building had taken a hit during the 31 seconds before 42 of those
orders. Another 50 repair targets had no identifying loss record.
These are associations. The record does not require a worker to
reach the site or die on that tile.

[Direct observation](results/classic_pressure_walltrips.csv) from eight saved
games identifies a completed wall or gate at dispatch even when the
building survives. Every observer matched the original ticks through
its cutoff. Count only accepted single-worker repairs that match the
building, worker and exact time. Count a linked death only when that
dispatch was the last job before contact, looking past a recall.
The observer's `under_fire` means the last attacker was still visible,
attacking and within weapon range plus three tiles of the structure.
It might have switched targets. The game uses no hidden enemy data
for this check.

On 1124 the hottest section, 33555777, received 38 accepted orders
and accounted for 18 linked deaths. One worker started at (88,63)
and died at (66,62) on the way to (50,62). The first cancelled trip
was at 6,314,975 ms. With the pause, the wall fell at 7,065,893 ms.
It was still standing at the matched cutoff of 8,580,041 ms in the
control. Its actual fall at 8,587,907 ms comes from the uninterrupted
game. At the common sample the town had ten fewer citizen deaths,
12 more military deaths, 15 more workers and 24 fewer soldiers.

## Changing the dispatch

Starting in Copper outside Deathmatch, try skipping the repair when
the nearest eligible idle worker is over 12 tiles away and the last
attacker is still firing nearby. A second version skips it only
without friendly soldiers within eight tiles. The two rules produced
identical ticks in the [first four](results/classic_pressure_breachfire.csv).
The [next four](results/classic_pressure_breachcheck.csv) include 1078, where
these rules cost 43 and 34 more citizens respectively.

| Eight saved games | Wall orders | Linked deaths | Town citizen deaths Δ | Military deaths Δ | Workers Δ | Army Δ | Deposits Δ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 181 | 80 | 0 | 0 | 0 | 0 | 0 |
| Wait during active fire | 54 | 16 | +6 | +46 | +25 | −42 | −1,095 |
| Wait only without guards | 73 | 20 | −3 | +52 | +13 | −45 | +5,341 |

The second rule kept more jobs and saved three citizens overall,
but cost another epoch step on 1116 and 3,060 military exchange in
total. Both tests changed the course of the fight. Neither isolates
the value of a single repair.

## Attacks between town and the wall

In the original eight games, 45 direct segments passed within six
tiles of a raid warning under 30 seconds old, projected between
the worker and the wall, with the warning more than six tiles from
the destination. Of these, 26 orders preceded a death. The other
136 had 54 linked deaths. The direct segment is a rough estimate
of the worker's route.

In [four tests](results/classic_pressure_wallroad.csv), when the trip was
longer than 12 tiles we tried a different idle worker with a clear
approach, reachable on land and at most twice the squared distance.
The replacement rule found 12 alternatives in 45 warnings. It
reduced linked deaths from 67 to 57 and added 6,113 deposits, but
the towns lost three more citizens and 45 more soldiers. Enemy
armies grew by 74. Waiting whenever no alternative qualified cut
linked deaths to 27 but added 211 citizen deaths overall, with
140 on 1078 alone. There is no evidence here for giving up repairs
based only on a recent fight along the route.

## Adding a tower

[Redirecting a worker to a tower](results/classic_pressure_breachgun.csv)
placed three foundations behind exposed wall sections on four maps.
On 1126 and 1116 the tower was destroyed unfinished. On 1078 it
hit enemies 25 times, while that town lost 83 more citizens.
Combined, citizen deaths rose by 64 and military exchange fell
by 1,025. [Checking gates earlier](results/classic_pressure_gatecover.csv)
in the two-minute builder pass added no purchases and reproduced all
four tick histories. Classic already considers gates in ordinary tower
placement. The extra pass gives no estimate for a completed tower
in place before an assault.

## Reproduction

Use [branch60 and blades](CLASSIC_TOWER_ASSAULTS.md#reproduction),
[canopy](CLASSIC_TOWER_CREWS.md#reproduction),
[shade](CLASSIC_BACKUP_DEFENDERS.md#reproduction),
[foam](CLASSIC_GUARD_TARGETS.md#reproduction) and
[field_score](CLASSIC_FIELD_SAFETY.md#reproduction).
Prepare the overlays from this revision and reuse the controls.
Gate coverage has no repair observer, so its repair columns are
unmeasured. The `wall` column follows the first target skipped by
`breachfire` across the instrumented variants.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
p=tools/classic_ai/pilots/recovery
group_base f08cefafd3
branch60 "$work/foam" wallside 'breachwatch breachfire breachpost' '1124 2 143' '1126 2 113' '1135 1 130' '1128 2 99'
group_base 53d0f81f6d
branch60 "$work/shade" wallside 'breachwatch breachfire breachpost' '1116 1 119'
group_base e3ad66656c
branch60 "$work/canopy" wallside 'breachwatch breachfire breachpost' '1104 1 135'
group_base 258c8fd9c8
branch60 "$work/blades" wallside 'breachwatch breachfire breachpost' '1078 2 146' '1076 2 141'
group_base f08cefafd3
branch60 "$work/foam" wallside 'breachgun gatecover wallpass wallpause' '1124 2 143' '1126 2 113'
group_base 53d0f81f6d
branch60 "$work/shade" wallside 'breachgun gatecover wallpass wallpause' '1116 1 119'
group_base 258c8fd9c8
branch60 "$work/blades" wallside 'breachgun gatecover wallpass wallpause' '1078 2 146'
field_score breachfire wallside 'breachfire breachpost' 1124 1126 1135 1128
field_score breachcheck wallside 'breachfire breachpost' 1116 1104 1078 1076
field_score breachgun wallside breachgun 1124 1126 1116 1078
field_score gatecover wallside gatecover 1124 1126 1116 1078
field_score wallroad wallside 'wallpass wallpause' 1124 1126 1116 1078
python3 -I "$p/wall_orders.py" --controls "$work/foam/selfplan/"{1121..1136} >"$work/walllosses.csv"
d="$work/wallside"
args=()
for n in 1124 1126 1135 1128 1116 1104 1078 1076;do
    for t in breachwatch breachfire breachpost;do args+=("$d/$t/$n");done
done
for n in 1124 1126 1116 1078;do
    for t in breachgun gatecover wallpass wallpause;do args+=("$d/$t/$n");done
done
python3 -I "$p/wall_orders.py" --saved "${args[@]}" >"$work/walltrips.csv"
d="$work"
grep -F "EE-AI 8587907 p2 cp building.lost unit=b_wall_bronze id=33555777 " "$d/foam/selfplan/1124/game.log"
for n in 1124 1126 1135 1128;do cmp "$d/wallside/breachfire/$n/ticks" "$d/wallside/breachpost/$n/ticks";done
for name in walllosses breachfire breachcheck breachgun gatecover wallroad walltrips;do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/wall_orders_tests.py"
```
