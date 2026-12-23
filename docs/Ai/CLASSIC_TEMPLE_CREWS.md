# Who is using the temple?

The [Copper spending study](CLASSIC_COPPER_GAPS.md#who-paid-for-the-reserve)
found a town paying 1,075 gold for seven Priests and a Prophet
during a delay at the mines. That could still have been good
defense if the units had been working.

## What the orders bought

Across [both seats of 64 full games](results/classic_pressure_templestarts.csv)
on 729–792, 62 of the 128 players paid for at least one Prophet.
They placed 177 successful orders, worth 35,400 food and 35,400
gold at base prices. Classic issued **zero** spell commands.
Of 54 Prophet deaths, 48 had a move goal and six had none.
For Priests the same count was 373 orders in 79 towns, with
98 deaths including 46 with an attack goal. Priests can
convert a target with an attack command.

An order in this table is a training receipt. Some never
produce a living unit. The base prices are a comparison across
civilizations. They leave out bonuses, cancellations and the
value of training time.

We replayed three high-spending positions twice, watching one
side at a time. From minute 45 we asked for each unit's current
action and owner of its orders every ten game seconds. Both
[the selected sides](results/classic_pressure_spy_temple.csv) and
[their opponents](results/classic_pressure_defect_temple.csv) matched
the original simulation ticks through the end of each replay.

| Unit | Distinct IDs across sides | Idle | Moving | Other actions |
| --- | ---: | ---: | ---: | ---: |
| Prophet | 19 | 2,731 | 59 | 0 |
| Priest | 30 | 5,399 | 29 | 8 |

Every Prophet observation showed the engine still in control.
Short actions can fall between samples. The full command trace
also contained no cast attempt. A [live conversion](CLASSIC_ARMY_IDS.md#when-an-id-changes-sides)
delivered `swapped` to both players. The observer's
`converted_away` field counts only explicit `converted` events,
so a zero cannot rule out a conversion. See the [selected scores](results/classic_pressure_spy.csv)
and [opposing scores](results/classic_pressure_defect.csv).

## Why a lower cap failed

Both classes are eligible as special counter picks. That
route bypasses the dedicated population limit for temple
units. Both report the `priest` category. The army's ordinary
pool cannot collect them into the waiting groups. One group
can request a unit and still be short of that unit after a
successful training order.

[Instrumenting the picker](results/classic_pressure_squads_temple.csv)
recorded 96 Prophet counter picks and 102 Prophet requests.
For Priests it recorded 89 picks and 92 requests. These are
different stages, with no one-to-one attribution. The picker
logs only from Copper and a group can be discarded or split
before making any request. [The replay](results/classic_pressure_squads.csv)
again matched the original ticks.

For the next tests we changed one player from minute 45.
The positions were 768 P2 through minute 105, 776 P2 through
116 and 783 P1 through 150. Outcomes can describe longer
games. Compare the paired counts at their shared last sample.
For instance, the original P2 lost 776 at minute 139,
after the short test ended.

* [Zero or one Prophet](results/classic_pressure_prophets.csv) in the
  dedicated allocation took the total from 16 to **22**
  [paid orders](results/classic_pressure_prophets_temple.csv). A
  [three-Priest limit](results/classic_pressure_priestlimit.csv) on
  top left [the same totals](results/classic_pressure_priestlimit_temple.csv).
* [Falling through to a regular counter](results/classic_pressure_nooracles.csv)
  when the special pick was a Prophet stopped those
  [purchases](results/classic_pressure_nooracles_temple.csv). With a
  zero limit, deposits fell from 156,467 to 145,333. The
  towns had 23 troops between them instead of 43.
* We then [restricted both counter picks](results/classic_pressure_templeroles.csv).
  `truesupport` can still pick Priests through the separate quota.
  `fieldtroops` blocks both. There were [two Priest receipts](results/classic_pressure_templeroles_temple.csv)
  even with both blocked. A change to group creation leaves
  earlier requests intact.
* Finally we [removed the new slots](results/classic_pressure_templedrop.csv)
  at group creation, after selection and before improvements.
  This preserves the initial random selection and avoids
  substituting a different purchase. `skipprophet` removes
  just the Prophet. `skiptemple` takes out Priests as well.
  [The receipts](results/classic_pressure_templedrop_temple.csv) show
  that the first still paid for 15 Priests.

| In the three positions | Bronze | Workers left | Combat deaths of land citizens | Troops left | Military deaths | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary | 2 | 249 | 228 | 43 | 396 | 156,467 |
| `truesupport` | 2 | 314 | 166 | 48 | 286 | 160,482 |
| `fieldtroops` | 2 | 299 | 181 | 42 | 345 | 157,702 |
| `skipprophet` | 3 | 313 | 157 | 40 | 322 | 161,335 |
| `skiptemple` | 3 | 311 | 199 | 33 | 352 | 161,701 |

On 776 `skipprophet` advanced just before minute 90 and
still had 14 troops at the cutoff. On 783 it left only
four troops and 7,111 fewer deliveries by value. Removing
waste in one place can put the army in trouble elsewhere.

## Six different spenders

The [follow-up](results/classic_pressure_parish.csv) also picks towns
that had paid for Prophets. All three versions reached Bronze in
five of the six positions. Both alternatives eliminated new
[Prophet purchases](results/classic_pressure_parish_temple.csv) here.

| In the six positions | Priests paid | Workers left | Combat deaths of land citizens | Troops left | Military deaths | Deposits | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary | 21 | 693 | 299 | 165 | 520 | 293,764 | +21,665 |
| `skipprophet` | 24 | 729 | 334 | 130 | 561 | 297,938 | +4,945 |
| `truesupport` | 4 | 753 | 240 | 117 | 523 | 300,292 | +14,680 |

The 59 fewer combat deaths with `truesupport` include 53
on 780, where the town lost 38 extra troops. On 790 it
lost eight more workers to combat, ended with six troops
instead of 29 and deposited 15,904 less. Military counts
include support units. A smaller army deserves a look at
strength, the cost of losses and how well the town held.

## Last unit on 763

The [long control](results/classic_pressure_topforce.csv) still had
two players at minute 210. We ran P1 with the observer from
Prehistoric. All ticks matched. From 187:30 there were 46
successive samples showing no citizens, boats, buildings or
unfinished foundations, one military unit and five population.
The observer saw the same idle Prophet at (57,27) in all
132 checks during that period. P2 had 152 military units at
the end. It sent five more groups of 48 to the old town
at (24,61). Four had already run out of targets by the limit.
The unit's position comes from its owner's log. P2 has to
find it through ordinary scouting.

The [follow-up search](CLASSIC_TOWN_SEARCH.md) found it in
under 72 seconds. We also tested [the two training changes](CLASSIC_TOWN_DEFENSE.md#temple-requests)
from Prehistoric on 16 fresh maps and kept the original
purchase policy.

## Reproduction

Start with the [raid controls](CLASSIC_RAID_TARGETS.md#reproduction)
for 729–760 and [town controls](CLASSIC_TOWN_ATTACKS.md#reproduction)
for 761–792. These are the original Low, random-civilization
Prehistoric games. The survey reads all orders in each log,
including both sides. Pass separate numbered directories if
the control sets are stored apart. Do not include earlier
sets or other seeds. For the windows keep `run299`,
`e362e762cc` and `set_base 854ad8df6b`. Each score has the
common sample time. Orders count everything through that time,
including any purchases just before the save.

```bash
python3 -I "$p/temple_orders.py" --controls "$work/saves/selfplan" >"$work/templestarts.csv"

temple_results() {
    results "$1"
    python3 -I "$p/temple_orders.py" "${games[@]}" >"$work/${1}_temple.csv"
}
three_towns() {
    local label=$1 dir=$2 other=0
    shift 2
    if [[ $label == defect ]]; then other=1; fi
    games=()
    play_window "$dir" 768 "$((2-other))" 45 105 "$@"
    play_window "$dir" 776 "$((2-other))" 45 116 "$@"
    play_window "$dir" 783 "$((1+other))" 45 150 "$@"
    temple_results "$label"
}
three_towns spy saints supportwatch
three_towns defect defectors supportwatch
three_towns squads saints squadwatch
three_towns prophets saints nocalamity oneoracle
three_towns priestlimit saints lowtemple
three_towns nooracles saints nooracle justone
three_towns templeroles saints fieldtroops truesupport
three_towns templedrop saints skipprophet skiptemple

games=()
for spec in "761 1 104" "763 1 122" "771 1 120" "773 1 106" "780 2 135" "790 2 131"; do
    read -r n seat end <<< "$spec"
    play_window parish "$n" "$seat" 45 "$end" skipprophet truesupport
done
temple_results parish

play_pressure "$work/remnant" supportwatch 763 1 12600
cmp "$work/townlate/selfplan/763/ticks" "$work/remnant/supportwatch/763/ticks"
grep 'p1 .*support.seen ' "$work/remnant/supportwatch/763/game.log" |
    awk '$2 >= 11250035 {print $8,$9,$10,$11,$12,$13}' | sort | uniq -c
lua "$p/temple_slots_tests.lua" "$work/scripts"
python3 -I "$p/temple_orders_tests.py"
```
