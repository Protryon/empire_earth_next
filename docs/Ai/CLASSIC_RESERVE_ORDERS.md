# When does a second order cancel the defense?

In a [defense against escorted artillery](CLASSIC_SCREENED_GUNS.md),
the home reserve can include soldiers already dispatched by the
militia. The group gives these soldiers no attack order. An empty
target on even one of them can trigger a fallback walk for **all
the other soldiers**. They receive an attack and a walk on the
same tick.

There are two decisions to check. Count the soldiers still available
when deciding whether to attack. Then issue one order to each of
those soldiers. For a distant target, closing as a group can work
better than letting everyone charge individually.

## Measure the overlap

Run [guard_orders.py](../../tools/classic_ai/pilots/recovery/guard_orders.py)
on an existing two-seat panel, using the scored run directory, a
new CSV path and one or more paired panel CSVs. It stops at each
pair's common census. A match requires accepted commands in the
same millisecond for the same player, the same first soldier,
selection size and ordered ID digest. Count a different selection
with the same first soldier separately as an overlap. Each move
consumes at most one prior attack. Other orders can intervene.
The log cannot identify every shared soldier. Some moves may be
deliberate retreats. The count covers every group.

Use the [same four positions](CLASSIC_SCREENED_GUNS.md#check-the-damage-table-before-withholding-the-reserve)
and the same 300, 600 and 1,200 second intervals for the
[late decisions](results/classic_reserve_decisions.csv). The
`posttrace` observer reproduced all four original tick streams.
On 3925 seat two, the `poststafflog` observer saw eight reservists
at 7,093,709 ms. At 7,101,917 and 7,104,995 ms only one was free.
A decision at 7,102,943 ms treated all eight as available.

On 3923 seat one, at 5,780,942 ms, the reserve sent 13 soldiers
against a Cataphract at (43,66), then the same 13 toward (37,61).
Both receipts named soldier 16778838 first and digest `a7ecdb8b`.
The observer saw five soldiers committed elsewhere, nobody in range and
17 enemies near the target, including 12 shooters.

| 3923 at the 20-minute census | Soldiers | Workers | Civilian deaths | Buildings lost | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 65 | 117 | 24 | 9 | +995 |
| Keep the attack, postwalk | 36 | 115 | 30 | 12 | −1,235 |
| Also check the screen, poststand | 26 | 113 | 41 | 16 | −3,265 |
| Approach together, postheld | 74 | 120 | 14 | 8 | +215 |
| Also approach without a split reserve, postclose | 50 | 125 | 35 | 19 | +1,935 |

## Go back to Copper

Playing from Prehistoric changed earlier orders. Recreate the
[Copper positions](results/classic_reserve_copper.csv) with the same
procedure and released control. All four reloads matched the
uninterrupted game through the end. The observer also matched
every control tick.

| Seed | Seat | End seconds | Requested ms | Actual ms | Decision ms | Matched ticks |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 3923 | 1 | 4,569 | 3,310,000 | 3,310,579 | 3,348,942 | 1,477 |
| 3927 | 1 | 4,350 | 3,090,000 | 3,090,105 | 3,129,319 | 1,480 |
| 3886 | 1 | 5,293 | 4,040,000 | 4,040,100 | 4,072,164 | 1,467 |
| 3925 | 2 | 5,941 | 4,690,000 | 4,690,076 | 4,720,571 | 1,464 |

* 3923 had 14 guards aiming at a horseman. Only 13 needed a new
  order. Checking that every available guard wanted the same
  target allowed all 14 to advance together. Buildings lost
  fell from 18 with `postheld` to eight with `postmarch`.
  Both lost four civilians. The original lost six buildings
  and 11 civilians.
* On 3925 a Simple Bowman was told to attack a Short Swordsman
  and then walk to its tile. The observer saw 24 hostiles and
  two friendly soldiers nearby. A walk for every out-of-range
  soldier (`postpush`) changed the game before the chosen decision.
  Omit this position from its fixed-decision comparison.
* On 3886 the first different move was the response to a ship.
  Keep that escape available when there is no land target.
  `postland` matched this control through the whole interval.

In the [original cannon fight](results/classic_reserve_cannon.csv)
all three tested versions sent two trebuchets, killed the gun
in 98 seconds and retained 44 soldiers at five minutes. The
original took 58 seconds and retained 22. There were three
additional building losses.

## Play the changes separately

The [pilots](results/classic_reserve_trials.csv) use the same
four earlier starts and six later ones as the damage-table
comparison. `postwalk` alone cost two of the three timeouts
on the four earlier starts. The table below gives mean and median
paired changes on all ten. A timeout leaves the result undecided.
[First-order windows](results/classic_reserve_windows.csv)
and [artillery use](results/classic_reserve_artillery.csv) can
cover different intervals in different trials.

| Policy | Wins / losses / timeouts | Workers | Soldiers | Exchange | Income-adjusted exchange | Lead without wood |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 1 / 3 / 6 | | | | | |
| poststrength | 1 / 4 / 5 | −7.8 / 0 | −2.4 / 0 | −83 / +520 | −1,708 / 0 | −7,142 / −2,756 |
| poststand | 2 / 4 / 4 | +11.3 / +6 | +11.4 / +1 | −150 / −3,135 | +1,839 / −3,816 | +8,868 / +3,253 |
| postheld | 2 / 3 / 5 | +17.1 / −2 | +14.8 / +0.5 | +2,839 / +778 | +5,368 / +1,781 | +14,372 / +4,867 |
| postmarch | 3 / 4 / 3 | +3.7 / −2 | +15.6 / −0.5 | +2,686 / +3,620 | +4,853 / +2,679 | +12,423 / +4,867 |
| postland | 3 / 4 / 3 | +3.8 / −2 | +15.6 / −0.5 | +2,112 / +750 | +4,916 / +2,996 | +13,206 / +4,867 |

[Repeated orders](results/classic_reserve_orders.csv) dropped in
all ten `postheld` games. Matching batches fell from 72 to 44
and the sum of their sizes fell from 631 to 289. Count repeated
orders on a soldier multiple times. A change to command order can
also change the random draws for the rest of the game.

### Recreate the variants

Use the [campaign patches](../../tools/classic_ai/pilots/campaign/).
Apply `poststafflog` and `poststaffed` separately to `postshield`.
The latter counts available armed reservists. `poststrength` on
`poststaffed` also excludes unarmed soldiers from the vulnerable
count. Start `posttrace` and `postwalk` independently on the
released control. `poststand` adds the same fallback change as
`postwalk` to `poststrength`.

The four approaches start from `poststand`. Keep active shots
and use a normal, interruptible waypoint for an out-of-range
soldier. `postheld` requires one soldier committed elsewhere
and at least eight others all receiving a new attack beyond
the 14-tile march distance. `postclose` removes the first condition.
`postmarch` also requires a split reserve but lets soldiers already
aiming at that target join the other eight. `postpush` allows a
nearby or single-unit approach. Apply `postland` to `postmarch`
to leave the handling of ship-only threats intact.

## Check the candidate on two schedules

Choose `postland` for a new series. For 3936–3951 start both
players on the released control. Repeat with just the candidate
seat changed, seat one on even seeds and seat two on odd seeds.
Start in Prehistoric with high resources on remainders zero and
three modulo four, low on one and two. Stop at 12,600 game seconds.
Use the same [PGO runner and frozen scripts](CLASSIC_INLAND_WOOD.md)
for the 25 earlier games with their original opponents. Those
25 include the ten pilot starts.

| Measure | [Earlier 25](results/classic_reserve_all.csv) | [Fresh 16](results/classic_reserve_holdout.csv) |
| --- | ---: | ---: |
| Wins / losses / timeouts | 6 / 9 / 10 → 8 / 11 / 6 | 2 / 6 / 8 → 2 / 7 / 7 |
| Workers, mean / median change | −3.7 / 0 | −8.8 / −1 |
| Soldiers | +7.2 / 0 | −4.9 / 0 |
| Military exchange | +1,514 / 0 | +301 / 0 |
| Income-adjusted exchange | +2,272 / 0 | −572 / 0 |
| Lead without wood | +4,228 / 0 | −4,957 / 0 |
| Matching batches | 114 → 93 | 84 → 48 |
| Orders to individual soldiers in these batches | 863 → 612 | 823 → 323 |

Check the [earlier](results/classic_reserve_all_orders.csv) and
[fresh](results/classic_reserve_holdout_orders.csv) command totals
alongside the artillery records for [earlier](results/classic_reserve_all_artillery.csv)
and [fresh](results/classic_reserve_holdout_artillery.csv) games.

Across 17 complete [earlier intervals](results/classic_reserve_all_windows.csv)
of 20 minutes, deaths 17–25 tiles from home fell from 387 to 333,
civilian deaths from 338 to 315 and exchange improved by 5,295.
Across 11 complete [fresh intervals](results/classic_reserve_holdout_windows.csv),
military deaths there fell from 341 to 245, civilian deaths rose
from 190 to 214 and exchange fell by 1,700. These are totals after
the first different order or tick. In the fresh set only 3951
first changed at a logged screen. Test the artillery decision
without the new march before adopting the combined policy.

## Separate the reserve decision from the fallback walk

Keep the normal fallback in `poststrength`. Use the same 41 starts,
including the ten pilots in the earlier set. The common census moves
with the shorter game in each pair. Compare within columns.

| Measure | [Earlier 25](results/classic_reserve_earlier.csv) | [Later 16](results/classic_reserve_only.csv) |
| --- | ---: | ---: |
| Wins / losses / timeouts | 6 / 9 / 10 → 6 / 10 / 9 | 2 / 6 / 8 → 2 / 6 / 8 |
| Workers, mean / median change | −4.3 / 0 | +4.9 / 0 |
| Soldiers | +0.4 / 0 | +7.6 / 0 |
| Military exchange | +77 / 0 | +684 / 0 |
| Income-adjusted exchange | −724 / 0 | +335 / 0 |
| Lead without wood | −4,040 / 0 | −387 / 0 |
| Matching batches | [116 → 123](results/classic_reserve_earlier_orders.csv) | [84 → 79](results/classic_reserve_only_orders.csv) |

Across the [ten earlier](results/classic_reserve_earlier_windows.csv)
and [eight later](results/classic_reserve_only_windows.csv) changed
games, compare the five minutes from the first different order or tick.
Deaths of soldiers 17–25 tiles from town fell from 356 to 201.
Military exchange improved from −16,745 to −7,505. Civilian deaths
fell from 207 to 196. Check actual battery participation in the
[earlier](results/classic_reserve_earlier_artillery.csv) and
[later](results/classic_reserve_only_artillery.csv) games.

Ten minutes in, civilian deaths rose from 443 to 504. Two cases
contributed 58 of the net increase of 61. Inspect land deaths to
the opponent with the same filter as the window report. Count the
last recorded job (`doing`) separately from the current action.

* On 3886 seat one from 8,500,868 ms, deaths rose from 21 to 51.
  In minutes five through ten, 35 of 39 deaths in the trial were
  within 16 tiles of home. The log lists 22 cutters and 13 idle
  workers. Arquebusiers killed 20 civilians and a frigate nine.
* On 3931 seat two from 8,404,937 ms, deaths rose from 36 to 64.
  In the same later interval, 41 of 42 were within 16 tiles of home.
  Twelve were cutters and 14 were idle. Arquebusiers killed 27
  and a Basilisk cannon 11.

The guard preserved soldiers outside town but left a later problem
inside it. Keep both variations experimental. Test protection of
the workers in those positions and check when the guard reengages.
