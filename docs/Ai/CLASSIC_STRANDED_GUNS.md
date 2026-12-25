# Can a siege group get home after losing its escort?

Four of nine guns survived a retreat that began on a soldier hit.
The original group lost all nine. Most of the additional damage
came from one gun and a long fight at two walls. The retreat cost immediate fire support and several games ended
with a smaller army. This stays an experiment.

## Selection and verification

In the same [128 control games](CLASSIC_SIEGE_RELEASE.md) find
`fort.rescue` events with an attack, push or raid group report no
more than 46 seconds old. Keep a game if the reported membership
was no larger than the gun count on its most recent volley, using
one when there had been no volley. This screen finds likely cases,
including groups that may have changed since the report.

Use the [eight selected pairs](results/classic_gun_fallback.csv)
on six maps for a focused test. The actual `orphans` order
requires every present group member to be a siege weapon and a
visible armed enemy soldier within nine tiles to have hit a gun.
The town must be reachable and more than ten tiles away. Use
the normal group retreat. The first issued move can be a waypoint.

The [first group in each pair](results/classic_gun_struck.csv)
had to share every preceding event, including the same incoming
hit. The longest interval from hit to response was 798 ms.
The very next event had to be an accepted move in the same tick
with the same number, first member and ordered ID fingerprint.
For several guns, rebuild the last roster and remove the dead.
Follow these IDs in both histories until the shared cutoff.
Exclude damage at the decision tick itself.

| Measure | Stay | Retreat |
|---|---:|---:|
| Named guns lost in 60 seconds | 7 | 4 |
| Damage dealt in 60 seconds | 2,492 | 682 |
| Named guns lost by cutoff | 9 | 5 |
| Damage dealt by cutoff | 5,538 | 53,503 |
| Against walls and gates | 587 | 38,478 |
| Against guard towers | 159 | 2,625 |
| Against other units / citizens | 2,479 / 571 | 577 / 65 |
| Against economic buildings / other buildings | 570 / 159 | 4,559 / 6,901 |
| Unclassified | 1,013 | 298 |

Damage is the sum of logged hit amounts, including repeat hits
and damage that can be repaired. A target is classified from its
loss record by cutoff. Economic buildings include settlements,
town centers, capitols, farms and granaries. Unclassified includes
targets still standing. These are contributions to damage. A
different unit may have finished the target.

* On 1846, seat 2, ten draws, the hit Catapult 33556700 died
  after 47 seconds in the control. With retreat it came back to
  land 34 hits for 1,624 HP. The original side got one hit for 10.
* On 1853, seat 1, ten draws, gun 16783035 did all 38,478 wall
  damage across two Bronze sections. One fell to another gun.
* On 1849, seat 1, zero draws, gun 16778727 died about four
  seconds after the decision in both games.

Across both groups and the rest of each army, total guns lost
fell from 21 to 18, enemy towers destroyed rose from 12 to 20 and
deaths to guard towers fell from 490 to 479. Total army at cutoff
fell from 648 to 528, median −1 per pair. The summed military
exchange fell by 8,435 resources, median −375. The summed delivery
lead fell by 17,990, median −312.5. Only two games improved the
delivery lead. The escape can buy another attack, but a long trip
can leave today's battle without a gun.

## After buying range

I also tested [the same rule on the first eight range games](results/classic_gun_second.csv).
Only 1844, seat 1 with zero extra draws, changed. Of the
[three Trebuchets on that order](results/classic_gun_second_struck.csv)
all three originally died within a minute. One died in that minute
with retreat and a second died later. Later damage rose from 865
to 15,821, including 15,478 against economic buildings. Across the
map, army at cutoff fell by 64, military exchange fell by 3,810
and the delivery lead fell by 3,344. This single case is useful
for identifying the tradeoff.

## Reproduce

Use the [range setup](CLASSIC_CATAPULT_RANGE.md#reproduce-the-full-games)
and extract the control `seed,seat,offset` rows from each game
table. Keep separate output directories. For the main test,
apply `escort_trials/orphans.patch` to the base siege module.
For the second test, apply the same patch after
`escort_trials/catSight.patch`. Use `patch -p1 -F0` on private
copies of `data/ai`. Run `copper_counterfire.py` with the following
options, then use the matching `games.csv` with the gun audit.

| Test | Scoring options |
|---|---|
| No escort | `--baseline livegun --trial orphans --modules siege.lua` |
| After range | `--baseline catSight --trial aidless --modules siege.lua --replace-siege` |

```bash
python3 -IB "$p/copper_fallback.py" "$bank1" "$bank2" "$out/games.csv" "$out/guns.csv"
```
