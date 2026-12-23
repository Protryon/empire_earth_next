# Keeping upgraded soldiers in Classic armies

The hospital experiment kept offering treatment to the same guard.
On 649 P1 the army still listed 16778368, while looking it up returned
a Phalanx with ID 16778434. At 4,720,058 ms the script recorded a
visit using the new ID. Five seconds later it checked the old ID for
a pending visit and found none.

That mismatch can last much longer than a hospital visit.
[The simulator transfers script ownership](../../crates/ee_sim/src/ai/units_state.rs)
to the new unit on a swap. It forwards queries for the old ID for ten
game minutes. Once that period expires, the ordinary
[group update](../../data/ai/lib/groups.lua) reads a missing unit,
removes it from the list and counts it as lost. The live replacement
is still held by Lua. The pool only recruits soldiers held by the
engine, so that unit can sit idle outside any group.

## What changed

In [Classic's army step](../../data/ai/classic_lua/army.lua), once every
30 game seconds, look up the current ID and owner in group order
before filling the pool. Update the entry only when the current unit
belongs to this player and its ID changed. Drop the obsolete aim
key. Preserve the new aim, the other members, group order, roles and
orders. Skip a busy step above 70% of the instruction budget and try
again next step. A save with a still-valid forwarding entry can recover
on the next check. The code cannot reconnect an old entry that has
already expired. This changes no save format, Lua bindings or group
logic shared with other AIs.

## Six short replays

[Observed membership](results/classic_pressure_roster_report.csv) covers six
existing saves from the repair and construction tests. `rosterwatch`
observed the old behavior. `keeptrace` observed the change. The tick
files matched the corresponding plain continuation and `keepup`
respectively. Each observer sampled at roughly 30-second intervals
until the common cutoff. Count a stale entry when an owned lookup
returns a different live ID. Count a missing soldier when a living,
on-map soldier held by Lua has no matching live entry in any group.
A scout on a separate assignment can be missing by this definition.
The last measure adds the requirement that the unit is idle.

| Total over 312 observations on each side | Original | Refresh IDs |
| --- | ---: | ---: |
| Stale entries | 1,425 | 0 |
| Multiple entries for the same live ID | 0 | 0 |
| Soldiers held outside groups | 1,284 | 435 |
| Idle soldiers held outside groups | 1,184 | 416 |

A soldier can count in many consecutive observations. These totals
can measure how long an issue lasts. On **674 P1** there were
15 stale entries and no missing soldiers at 4,621,562 ms. At 4,837,022
ms the stale entries were gone, but 15 held soldiers were sitting
idle outside the groups. The observation sum for that seat fell from
617 idle to zero with the refresh. On 671 seven soldiers were already
idle outside their groups at the start. Both runs kept those seven.

The [short game scores](results/classic_pressure_roster.csv) were mixed.
Land losses fell from 54 to 50 and soldiers lost rose from 209 to
229. One of five Bronze advances moved beyond the cutoff. The
change also made idle soldiers available for combat. The full test
starts before upgrades to measure the whole effect.

## Complete games 681–696

One side used the change, P1 for even seeds and P2 for odd seeds.
Controls used unchanged Classic on both sides. Compare each tested
seat to itself through the earlier paired sample. The [score table](results/classic_pressure_keepgrid.csv)
and [spending](results/classic_pressure_keepgrid_spend.csv) share cutoffs.
The result column refers to the whole game.

| Measure | Control | Refresh IDs |
| --- | ---: | ---: |
| Wins / losses / time limits | 2 / 2 / 12 | 2 / 2 / 12 |
| Reached Bronze / Dark / Middle | 14 / 14 / 12 | 14 / 14 / 11 |
| Land citizens lost | 1,072 | 980 |
| Land citizens killed by opponent | 732 | 643 |
| Fishing boats lost | 217 | 181 |
| Soldiers lost | 2,834 | 2,667 |
| Buildings lost | 757 | 596 |
| Workers remaining | 2,029 | 2,034 |
| Army remaining / opposing army | 856 / 898 | 851 / 813 |
| Strength / opposing strength | 8,032,042 / 7,475,534 | 8,080,858 / 6,332,613 |
| Deposits / opposing deposits | 1,562,295 / 1,413,081 | 1,573,503 / 1,401,782 |
| Military exchange at replacement cost | −18,990 | −12,725 |
| Income advantage after unit replacement | +147,690 | +177,528 |

Land losses fell in 12 seats, rose in two and tied in two.
On 686 the gain of almost three minutes to Bronze still went with
38 more land losses, 45 more buildings lost and 11,130 fewer
deposits. On 693 and 696 the tested town missed Middle, while 687
gained it. Each individual result stayed the same. Keep the group refresh. It fixes a reproduced loss of control and
the aggregate gains held up from Prehistoric.

## Reproduction

Use the [duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction) and
[window and pair functions](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Prepare the overlays with the current tools. The army file in
`f6357610ca` is the parent of all three overlays. Use a clean work
directory, release builds and the simulator specified before each
group. Each `play_window` starts in Prehistoric and verifies the save
against the uninterrupted playthrough before testing a change.

```bash
set_base f6357610ca
games=()
roster_test() {
    play_window roster "$@" rosterwatch keepup keeptrace
}
# d4fec742cd
roster_test 649 1 73 92
# ff7724b1a5
roster_test 671 2 67 93
roster_test 673 2 62 88
roster_test 674 1 77 103
# 414ed5236a
roster_test 677 2 69 100
roster_test 679 2 86 117
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${games[@]}"
rosters=()
for seed in 649 671 673 674 677 679; do
    rosters+=(--trial "$work/roster"/{rosterwatch,keepup,keeptrace}/"$seed")
done
python3 -I "$p/army_roster.py" "${rosters[@]}"

# ff7724b1a5
bank=$work/full
seeds=({681..696})
for seed in "${seeds[@]}"; do
    for tag in selfplan keepup; do
        play_pressure "$bank" "$tag" "$seed" "$((1+seed%2))" 9000
    done
done
score_pair "$bank" selfplan keepup keepgrid --module army.lua
```

The [Lua check](../../tools/classic_ai/upgrade_group_tests.lua)
models an upgrade, a transfer to another owner, a dead unit, existing
aims and the expiry of an alias. It compares membership after the
old ID stops resolving. [Report tests](../../tools/classic_ai/pilots/recovery/army_roster_tests.py)
cover cutoffs, seat isolation and unrelated raid rosters.

## When an ID changes sides

The ID of a soldier converted by a Priest can resolve to a
visible enemy. The army already skipped that ID when refreshing
an upgrade. The shared group code still counted the enemy in
its head count, center and strength every time it read the
group. It now checks the owner on each read. A conversion costs
the original group one member as soon as it observes the change.

We put two stationary Clubmen next to a Priest. At 27,562 ms the
first Clubman belonged to the Priest's player and the second
could still see him. The [live test](../../tests/ai_units/conversion_group.lua)
reported two members and zero losses before the change.
It now reports one member and one loss, and verifies that the
remaining member alone determines position and strength.
The [Lua test](../../tools/classic_ai/upgrade_group_tests.lua)
also checks the next read does not count the loss a second time.

Use a release `ee-sim` with the local scripts. The test requires
both computer seats and explicit fixture spawning. Check for
the success marker because a script assertion can be logged
without a failing simulator exit code.

```bash
EE_AI_TEST_SPAWN=1 EE_AI_NEXT_SCRIPT=conversion_group \
    python3 -I tools/sim.py --slot conversion-group --exe "$exe" \
    --ai-scripts tests/ai_units -- --seed 2 --difficulty Hard --engine next \
    --game-seconds 80 --cheats none --report "$work/conversion.json" \
    --ai-trace --trace "$work/conversion.trace"
grep 'conversion.pass' "$work/conversion.trace"
if grep -q 'next.error' "$work/conversion.trace"; then exit 1; fi
lua tools/classic_ai/upgrade_group_tests.lua
```
