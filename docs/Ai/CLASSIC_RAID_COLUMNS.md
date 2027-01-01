# When a tower turns back a raid

On [61032, seat two](CLASSIC_RAID_ALERTS.md#what-the-soldiers-did),
six groups left in eleven minutes. Five reported an opposing strength
of 437,500. The repeated retreats were costing time. A second force
already had catapults. Could those raiders take them along?

## The short answers

* Reducing the retreat count alone was easy. One trial launched
  five raids instead of 16. It also launched fewer main attacks.
* A ready force needed a different number of soldiers to leave.
  On 61032 it could keep the full home guard and leave with 25.
  The resulting attack killed the enemy town center at the cost
  of the entire force.
* The first five buildings it destroyed were foundations at one
  hit point each. The catapults could knock down a tower with
  the time those shots cost. Try that again in other battles
  before changing orders for every town attack.

## Try another route or hold the soldiers

Use the paid Classic comparison of `3098eb7f38` against `2b8e411853`.
Select six seats with repeated strength retreats and empty trips.
Use 61012 seat two, 61019 seat two, 61027 seat one, 61029 seat two,
61031 seat two and 61032 seat two. Replay each change from the start
to minute 148. Mark the responsible enemy tower when its side's
nearby guard towers have over 1.5 times the departing force's
reported strength at retreat.

| Trial | First decision | Seats changed | Departures | Retreats | Empty | Damage | Main attacks |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| another | Choose a different work site or wait | 6/6 | 26 → 17 | 21 → 16 | 12 → 8 | 10,582 → 4,821 | 3 → 4 |
| around | Try a wide waypoint | 2/6 | 4 → 3 | 1 → 1 | 0 → 0 | 318 → 3,243 | 0 → 0 |
| reserve | Keep raiders for a force with at least two guns | 5/6 | 16 → 5 | 10 → 2 | 7 → 2 | 4,353 → 2,070 | 4 → 3 |

Each row compares its changed seats to their own earlier orders.
Count departures from the first recorded choice through ten minutes
after the first command or sample changed. For damage, include
only resolved raids. An empty raid withdrew without a recorded hit.
A main attack is an `army.march` order. Do not count a plan or a
request for more soldiers as a departure.

In `another` (`6fc598434e`) our side lost 15 more citizens in the
first ten minutes and killed 13 fewer. At minute 148 it had 51 more
workers and 96 more troops in total and the military exchange was up
75. In `around` (`2cc7a37038`) military exchange fell 6,160 at the
finish despite the extra early damage. In `reserve` (`e6a793e250`)
the final totals were 46 more workers, 30 fewer troops and 16,045
less military exchange. Each selection shares a problem at the
start. These results cannot estimate performance on fresh maps.

[First decisions](results/classic_pace_raid_columns_first.csv) ·
[Counts and economy](results/classic_pace_raid_columns_counts.csv) ·
[Matched records and checks](results/classic_pace_raid_columns_checks.csv)

## What stopped the catapults

At 107:29 on 61032 the waiting formation had 17 members and
wanted 30. The reserve had 20 available, including the 12 required
for home. Requiring 13 reinforcements and 12 left over made the
formation wait. Requiring a full 30 before using the reserve
(`full`, `856ce40f38`) matched every check in all six starts. The
extra logging in `trace` (`087036caff`) left both observed games
unchanged.

With a minimum of 24 after the retreat, `partial` (`9532871321`)
took eight, left 12 and dispatched 19 Phalanxes, three Bronze
Spear Cavalry and three catapults. The first command changed
at 6,449,381 ms and group 35 marched at 6,450,407 ms. Only this
seat changed. The alternative `partial_both` (`72bdb3b94b`)
also changed only this seat.

[Formation and reserve](results/classic_pace_raid_columns_march.csv) ·
[First ten minutes for group 35](results/classic_pace_raid_columns_assault.csv)

## Where the shots went

In the 25-unit attack, five buildings died between 81 and 126
seconds after departure. Each was an unfinished University or
Barracks with one hit point left. A gun dealt the final blow to
each. The town center fell at 186 seconds and all the guns were
lost by 204 seconds.

Aiming the column directly at the remembered tower (`direct`,
`6b1941273e`) still cost 25 units for a single completed building.
In a separate replay start with the same 25 soldiers and let
only this type of combined attack pass one-hit foundations
(`pass`, `4df18a8b7c`). The first changed order came 44 seconds
after departure. The town center fell at 141 seconds, a tower at
241 and a house at 266. The last gun lasted 329 seconds.

| Ten minutes from first different order | Original attack | Pass foundations |
| --- | ---: | ---: |
| Gun damage | 2,889 | 5,997 |
| Completed buildings destroyed | 1 | 3 |
| Troops lost | 25 | 25 |
| Military exchange | −840 | −2,160 |

Military exchange excludes buildings. Here it captures a real
trade. The force destroyed more infrastructure and killed fewer
troops. A result from one attack does not justify a global change.

[Buildings and final blows](results/classic_pace_raid_columns_buildings.csv) ·
[The same members after the first order](results/classic_pace_raid_columns_pass.csv)

Time fields use game milliseconds. In the counts file `minutes=300`
selects the common finish. The first three trials and the attempts
to fill the column compare against the unchanged release. The last
row of the checks file uses the 25-unit attack as its control.
