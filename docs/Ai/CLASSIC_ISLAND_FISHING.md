# Island fishing under shore fire

In [game 9](CLASSIC_GAME_9.md#other-contacts), Blue killed 155 AI
fishing boats. Towers accounted for 92, warships 62 and one grenadier
the last. Of those boats 143 died while fishing. The diagnosis concerns
AI assignments, including automatic changes of school by a working
boat. No orders change for a human player.

## Recover the trip

* `767808bf69` checks a proposed trip from the boat and the nearest
  dock to the school. A known armed building must actually be able to
  hurt that hull. Reject a school in range or on the far side of a
  firing arc. The straight segments approximate the route. A path
  around land or a different drop site can still bring a crew into fire.
* Recheck the current gather target at the normal ten-second assignment
  pass, including a gathering trip hidden by a move order. Use a safe
  alternative, stop short if none is available, or pull a boat already
  in range clear. Release a job only after an accepted order. A launch
  or a retreat under friendly cover keeps control.
* `5a1baf0ba8` accepts shallow water on the same sea even when it also
  has a land region. Look up to six steps in eight directions and
  compare clearance from overlapping guns. Two boats at (58,108) on
  67026 had stopped in range at a shallow edge. Both got out on the
  replay. [Tests](../../tools/classic_ai/boat_tests.lua) also cover a
  lost dock, an idle boat and reopening a job after a gun disappears.

## What changed by 120 minutes

Both sides used the same profile-guided simulator built from
`341ef3cd99`. All players ran the same policy in each lobby. Compare
each seed against itself with the same upgrades and the new warship
rally behavior in both runs. The eleven seats share just four
independent maps. This is a test of work and exposure
under the new orders. It does not measure wins against the old policy.

| Map | Catch before → after | Boat losses | To towers | To ships | Died fishing |
| --- | ---: | ---: | ---: | ---: | ---: |
| Game 9 with AI Blue | 31,911 → 30,154 | 81 → 74 | 3 → 5 | 78 → 66 | 64 → 56 |
| 67004 | 17,240 → 17,246 | 20 → 22 | 1 → 1 | 19 → 21 | 16 → 10 |
| 67024 | 16,649 → 16,649 | 23 → 23 | 0 → 0 | 23 → 23 | 20 → 20 |
| 67026 | 22,979 → 23,270 | 58 → 32 | 47 → 7 | 11 → 25 | 34 → 4 |
| Total | 88,779 → 87,319 | 182 → 151 | 51 → 13 | 131 → 135 | 134 → 90 |

The mean change per lobby was −7.75 losses and −365 fish delivered.
The medians were −3.5 and +3. The tower result rests on 67026.
At minute 90 losses were **higher**, 59 → 70, even though tower kills
fell from five to zero. By 120 the total food change was +0.3%, metal
+0.6% and land workers +27. Army count including ships was 1,259 →
1,158, with 87 of that drop on the playtest map. The new rule pays
for itself in the repeated tower crossing. Fleet strength and losses
to moving ships still need work.

The [paired rows](results/classic_pace_fish_batteries.csv) cover
minutes 90 and 120. All starts are Standard Prehistoric. Use the
[game 9 lobby](CLASSIC_GAME_9.md#pay-for-staffed-crews) with Babylon in
seats two and four, plus Small Islands at Small / Medium difficulty
with two seats (67004 High and 67024 Low) and Medium / Hard with
three seats (67026 High). Blue is an AI substitute. These games
cannot reproduce the human player's raid.

## Earlier probes

[Probe rows](results/classic_pace_fish_probes.csv) use the earlier
engine and the paid crew research opening. Each row below sums those
four maps through 120 minutes. Several runs reproduce the same
opening. Do not add those to the sample size.

| Rule | Catch | Losses | To towers | To ships | Repeated tiles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Crew research | 88,779 | 182 | 51 | 131 | 32 |
| Reject new routes across remembered ships or batteries | 91,165 | 214 | 62 | 145 | 10 |
| Also interrupt active trips | 84,791 | 173 | 4 | 158 | 10 |
| Interrupt only for batteries, before shallow water fix | 88,838 | 177 | 24 | 145 | 16 |

The wider interruption rule issued 685 withdrawals, often reacting
to a ship that might already have sailed away. The default keeps
the previous exclusion around ship sightings when choosing a school.
Moving contacts need fresher information before interrupting a trip.

`catch` counts deposited food from fishing boats. `boat_minutes`
integrates the sampled number afloat, including idle and exploring
boats. `fishing` records the activity at death. `gather_loss` and
`explore_loss` use the last successful move, stop, gather or explore command seen as
first unit in the log. The engine can switch targets after that
command. `same_tile` counts deaths after the first at a given tile
for that seat. `skips` counts rate-limited reports, `peels` accepted
stops and moves. `metal` adds gold and iron delivered. `metal_used`
subtracts the change in those stockpiles.
