# Why the second fishing boat never arrived

A town can have one fishing boat for 40 minutes for two
different reasons. On 1263 two more boats were already paid
for. The first was working fish just outside the launch.
On 1264 the first boat was delivering food but the town
had no orders for another. We tested those decisions separately.

## Clear a paid launch

On [1263 P2](results/classic_roll_dock_1263.csv) Classic
paid for the first boat at minute 20.5 and two more at 21.3.
The first boat was working fish at (20,44) next to its dock
at (22,47). The [launch search](../../crates/ee_sim/src/units/searches/uu_place.rs)
can reject a channel occupied by another boat. The
[production code](../../crates/ee_sim/src/units/classes/uc_body/mod.rs)
retries after five seconds. On this coast the second boat
appeared just as the first left for another patch.

The [probe](../../tools/classic_ai/pilots/recovery/roll-berthwatch.patch)
requires a single boat gathering within six tiles of its
nearest built dock. The dock must be producing a fishing boat,
with population room, at checks spanning at least 90 seconds.
This is a heuristic. We observe production and position,
not a collision flag.

* The [first attempt](../../tools/classic_ai/pilots/recovery/roll-berth.patch)
  sent the boat exploring once. The economy manager assigned
  it back to fish 2.05 seconds later. The second boat still
  appeared at minute 65.0.
* With a short [assignment delay](../../tools/classic_ai/pilots/recovery/roll-depart.patch)
  the boat could clear the dock. The delay ended 105 seconds
  after the first qualifying check. On 1263 the next gathering
  order came 22.5 seconds after departure, the second boat
  appeared by minute 23.5, and both delivered before minute 26.

These [three runs](results/classic_roll_launch_1263.csv)
illustrate why a direct check matters. The first attempt
reached Copper 24 minutes earlier even though the boat
was still blocked. Only allowing time to sail out increased
fishing receipts by minute 60, from 400 to 920.

## Eight old stalls

We selected eight [historical openings](CLASSIC_ROLL_DEVELOPMENT.md#confirm-dock-access-on-old-maps)
before running the intervention. These are deliberately
difficult cases. All eight reproduced the long wait on the
current baseline. The [queue observer](results/classic_roll_dock_queued.csv)
confirmed training with a nonempty queue on all eight.
Changing demand reproduced every tick and event.

[Clearing the launch](results/classic_roll_launch_old.csv)
brought forward the first sample with at least two boats
on every map. The mean fell from minute 61.4 to 26.3. The
latest such sample was 35.4 seconds after the order.
In the next 20 minutes the first boats delivered 240 less
food across the eight openings. Other boats delivered 2,720
more. The third boat also came earlier on every map, though
it often waited for the first patch to run out.

| Map | Two boats by minute | Fish delivered by 60 | Bronze minute | Citizen combat deaths |
| --- | ---: | ---: | ---: | ---: |
| 1212 | 64.5 → 26.5 | 400 → 1,040 | missed → 100.3 | 169 → 104 |
| 1210 | 55.5 → 25.0 | 570 → 1,860 | 111.9 → 81.9 | 103 → 40 |
| 1075 | 63.0 → 29.0 | 400 → 1,400 | 83.1 → 81.4 | 69 → 88 |
| 1044 | 58.0 → 27.5 | 480 → 2,080 | 92.4 → 81.7 | 59 → 12 |
| 949 | 71.0 → 29.5 | 320 → 880 | 84.6 → 77.2 | 90 → 55 |
| 971 | 60.5 → 22.0 | 440 → 1,880 | 75.6 → 70.9 | 28 → 44 |
| 1090 | 56.0 → 26.0 | 520 → 2,260 | 93.3 → 72.7 | 65 → 38 |
| 1088 | 63.0 → 24.5 | 420 → 1,980 | 84.1 → missed | 16 → 172 |

By minute 60 fishing deposits rose from 3,550 to 13,380.
Total food gathered increased on every map, from 60,153
to 71,808 overall. Wood gathered rose from 31,521 to 32,439.
At the last common sample on each map, total deposits
increased by 82,098 and the balance after unit losses
improved by 167,685. There were 46 fewer citizen combat
deaths and 126 more military losses.

Both policies lost 1212, at minutes 128.3 and 230.3 respectively.
The longer run repeated 10,544 ticks and 80,804 events from
the first 150 minutes. Both policies hit the time limit on
the other seven maps. On 1088 the town lost its entire
army and then released its Bronze savings when the gold
crew left. We kept this failure in the totals and registered
[a separate defense test](CLASSIC_ROLL_DEVELOPMENT.md#the-fall-of-1088-p2).

## When the town never orders the second boat

On [1264 P1](results/classic_roll_dock_1264.csv) with the
[scout handoff](CLASSIC_SCOUT_HANDOFF.md), fish 209 was
8.5 tiles from a dock but 34.7 from town. The land opening
counts only fish within 30 tiles of town. When demand is
zero the [working boat pilot](../../tools/classic_ai/pilots/recovery/roll-catch.patch)
counts known live patches within 30 tiles of a dock where
a boat is already fishing. It requests up to three boats
per patch under the existing first fleet limit.

This brought forward the next payment from minute 66 to 24.
By minute 45 fishing receipts rose from 220 to 600 and
total food from 5,334 to 6,394. Remaining wood fell from
130 to five. Bronze came at 72.4 instead of 94.3.
The [corrected fleet counts](CLASSIC_DOCK_COSTS.md)
also show a heavy replacement bill through the shared
cutoff. The player paid for 98 boats instead of 27 and
lost 78 instead of eight.

We then replayed [four old cases](results/classic_roll_dock_unpaid.csv)
where the first boat used to deliver food long before the
second purchase. In two cases the control now bought the
second boat promptly, and the pilot exactly replayed those
games. On 875 and 979 the pilot raised fishing deposits at
minute 45 by 320 and 120. Bronze came 4.7 and 8.4 minutes
later. Both sides of the 875 comparison ran to the limit.
Both policies won 979, at 216.7 and 125.9 minutes respectively.
The extension matched 10,544 ticks and 58,793 events.

These results support testing launch clearance on
[unselected maps](CLASSIC_ROLL_DEVELOPMENT.md#unselected-coasts).
Keep the change to demand separate. It can increase the wood
bill without increasing total food at the same point in play.

## Reproduce the observations

Use the [handoff recipe](CLASSIC_SCOUT_HANDOFF.md#reproduce-the-two-comparisons)
through the `kennel` games. Run the following in the same
Bash session. Keep offset zero, hospital Classic and the
original player seats. Fish comes from recorded deposits
by fishing boats. The first regular sample with two or
three boats gives an upper bound on arrival. All passive
surveys are checked against the control's ticks and events.

```bash
campaign_arm shore spears all roll-coast
campaign_arm harbor spears all roll-coast roll-harbor
campaign_arm catch spears all roll-catch
campaign_arm wharf spears all roll-berthwatch
campaign_arm berth spears all roll-berth
campaign_arm leave econ all roll-depart
for off in 00 01 05 10; do
    for arm in shore catch; do
        cp -R "$scripts/rng$arm$off" "$scripts/rngd$arm$off"
        cp "$scripts/rngdraft$off/explore.lua" "$scripts/rngd$arm$off/"
    done
    cp -R "$scripts/rngberth$off" "$scripts/rngdepart$off"
    cp "$scripts/rngleave$off/econ.lua" "$scripts/rngdepart$off/"
done
port=$work/shore
old=(1212 1210 1075 1044 949 971 1090 1088)
late=(687 875 979 767)
for n in "${old[@]}" "${late[@]}"; do
    case $n in
        1090|687|875) seat=1 ;;
        *) seat=2 ;;
    esac
    run_game "$port" rnghome00 "$n" "$seat" 9000
    run_game "$port" rngcatch00 "$n" "$seat" 9000
    run_game "$port" rngharbor00 "$n" "$seat" 4500
done
run_game "$port" rngcatch00 1263 2 9000
run_game "$port" rngharbor00 1263 2 4500
run_game "$port" rngdcatch00 1264 1 9000
run_game "$port" rngdshore00 1264 1 4500
run_game "$port" rngberth00 1263 2 9000
for n in 1263 "${old[@]}"; do
    seat=2
    if ((n == 1090)); then seat=1; fi
    run_game "$port" rngdepart00 "$n" "$seat" 9000
    run_game "$port" rngwharf00 "$n" "$seat" 4500
done
demand() { python3 -I "$p/copper_fishing.py" "$port" "$@"; }
launch() { python3 -I "$p/copper_launch.py" "$port" "$@"; }
demand 1263 --controls "$work/kennel" >"$work/dock_1263.csv"
demand 1264 --controls "$work/kennel" --draft >"$work/dock_1264.csv"
launch 1263 --controls "$work/kennel" --single >"$work/launch_1263.csv"
demand "${old[@]}" >"$work/dock_queued.csv"
demand "${late[@]}" --plan >"$work/dock.plan"
launch "${old[@]}" --plan >>"$work/dock.plan"
while read -r n seat off arm; do
    run_game "$work/shore_long" "rng$arm$(printf '%02d' "$off")" "$n" "$seat" 18000
done <"$work/dock.plan"
demand "${late[@]}" --longer "$work/shore_long" >"$work/dock_unpaid.csv"
launch "${old[@]}" --longer "$work/shore_long" >"$work/launch_old.csv"
for table in dock_1263 dock_1264 dock_queued dock_unpaid launch_1263 launch_old; do
    cmp "$work/$table.csv" "docs/Ai/results/classic_roll_$table.csv"
done
```
