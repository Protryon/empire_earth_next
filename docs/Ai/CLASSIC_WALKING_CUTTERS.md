# Why a cutter turned back before delivering wood

**Default in `0578db1955`.** From Bronze, Classic now checks the
active gather order underneath a walking citizen before releasing
them from the tree crew. Keep the [existing transfer policy](CLASSIC_CUTTER_ORDER.md).
Offer an actual vacancy to a surplus cutter first. If the job is
missing, unsafe or refused, leave the original order in place.

## Evidence from repeated trips

The starting question was whether some towns needed more cutters
in Bronze. In 22 such games, follow new orders for the first five
minutes from the [staffing experiment](#is-the-crew-too-small).
Allow at least two minutes of follow-up. Identify likely resources
by destination ID within one game and seat. Require at least two
receipts on assignments older than 30 seconds, all for the same
resource. Receipts can include old cargo. Use this rule for screening
only. Of 1,476 assignments we could classify 1,385, including 484
likely tree jobs.

* 194 of the 484 paid wood before the next order and three paid a
  different resource. The other 287 had no receipt. Of these, 105
  ended with a stop and 47 immediately got the same target again at
  the same game time.
* Trace five of those games through minute 103, with a log at the
  call to stop the worker. Each matched the original checkpoints and
  commands through its common end. Of 53 intercepted unpaid stops, 33
  gave the worker the same assignment again. All 33 workers showed
  `move` with no target. The rule for working cutters required
  `gather` and a visible target.
* [The simulator](../../crates/ee_sim/src/ai/units_bind/routes.rs)
  can identify the active gathering order while the worker walks.
  [Read the existing assignment cache](../../data/ai/classic_lua/resource.lua)
  to check the job and its resource. Ignore future queued orders,
  cargo and unconfirmed destinations. Retain the ferry, shore retreat,
  clearing, waiting and water map rules. The [assignment tests](../../tools/classic_ai/cutter_jobs_tests.lua)
  check that a transfer updates both crew counts exactly once.

[Screen](results/classic_pace_wood_origins.csv) ·
[Inferred trips](results/classic_pace_wood_tasks.csv) ·
[Observer replay checks](results/classic_pace_journey_traces.csv) ·
[Intercepted stops](results/classic_pace_journey_stops.csv)

## What changed for the town?

Select ten seats with repeat orders. Replay each from Prehistoric
through minute 134 or the earlier common end, changing just the
walking rule in that game's version. All ten first differences
coincided with a confirmed walking job. Of 16 workers at that first
difference, all 16 previously got a stop and eight got the same
target straight back. With the fix, ten immediately took a real
assignment and none of the 16 got a stop. Fifteen delivered a resource
within five minutes, up from twelve. They delivered 120 wood, down
from 135. A transfer can benefit another job.

The tables compare the same game times after the first command
difference. Count interruptions of gather jobs across **all**
resources by worker ID. A repeat means an explicit stop followed
by a gather at the original target with no time elapsed. An unpaid
repeat also requires no deposit since the gather order. Town totals
use the last common samples on the half-minute clock. The end
window has `minutes=300` in the tables.

| Elapsed | Stops | Repeats | Unpaid repeats | Wood delivered | Wood spent | Food delivered | Gold and iron delivered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 min | 122 → 21 | 64 → 0 | 64 → 0 | 11,858 → 12,246 | 11,224 → 11,652 | 23,110 → 22,769 | 14,009 → 14,034 |
| 20 min | 386 → 111 | 162 → 13 | 158 → 8 | 68,396 → 70,809 | 62,702 → 65,038 | 109,755 → 111,798 | 60,039 → 59,923 |
| End | 849 → 179 | 334 → 39 | 330 → 33 | 271,640 → 292,797 | 140,561 → 147,855 | 442,892 → 434,989 | 210,677 → 215,372 |

Total change, with the median of the ten paired changes in parentheses.
Resources used subtract all inventory growth. Adjusted exchange
accounts for both players' rates of resource use.

| Elapsed | Workers | Citizen losses | Army | Resources used | Military exchange | Adjusted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 5 min | +25 (+0.5) | −22 (−0.5) | −8 (0) | +1,573 (+175) | +485 (+30) | +788 (+12) |
| 20 min | +57 (+3.5) | −105 (−3) | −31 (−3) | +3,858 (+732) | +3,965 (−825) | −568 (−306) |
| End | +89 (+12) | −373 (−15.5) | +11 (+3) | −15,468 (+45.5) | +15,495 (−685) | +11,366 (−1,530) |

Field staffing matters because [giving idle workers first choice](CLASSIC_CUTTER_TRANSFERS.md)
previously hurt food production. Weight each field survey by the time
until the next report or cutoff. The largest gap was 60.534 seconds.
Mean staffed fields per town changed by −0.42 at five minutes, +0.13
at twenty and +0.35 over the full interval. The final food shortfall
was 1.8%. Towns paid for 286 fewer replacement and expansion workers.
Total army size recovered by the end, but the median exchange fell
and the towns finished two age steps lower in aggregate. Keep the
correction to repeated orders. Check farm staffing and reserve
spending on new maps before drawing conclusions about strength.

[First differences](results/classic_pace_journey_proof.csv) ·
[Affected workers](results/classic_pace_journey_crew.csv) ·
[Field surveys](results/classic_pace_journey_fields.csv) ·
[Town outcomes](results/classic_pace_journey_city.csv)

## Is the crew too small?

Use the archived Classic versions for all the trials here. Seeds
622xx use `ca627430f9`, 623xx and 624xx `6c4e5e7d48`, 625xx
`9808cbdb9a`, 626xx `06fedef598`, 631xx `82d0246caf` and
635xx `6c3f7411ae`. Keep the other player unchanged.

Test extra room in the allocation of jobs when a Bronze town has
under 150 wood, at least 1,200 food, a full normal wood crew and
positive wood demand. The first eight seats (`fell`) and a further
14 (`leaf`) triple the available wood slots. At five minutes the
22 towns have paid for 140 extra citizens, spent 3,395 extra wood
and collected 2,084 less metal. At twenty minutes, 21 pairs remain.
The first seven spent 8,579 extra wood with 38 more metal. The next
14 spent 6,204 extra wood with **3,736 less metal**. By the common
end, total extra wood receipts were 43,977 but only 9,498 extra wood
was used. Keep the original staffing cap while investigating which
production lines actually need the material.

* Protecting the smaller of the existing and allowed mineral crews
  (`save`) matched all eight initial town comparisons. Limiting the
  extra slots to existing workers (`hand`) or doubling the slots
  (`pair`) cut 20-minute use of both wood and metals in aggregate.
  These variants share controls. Avoid adding them as independent
  games.
* In a separate six-seat test, try replacing a crowded tree with one
  closer to a drop. Three first destinations changed. In 62504 the
  first receipt arrived 5.529 seconds earlier but that worker brought
  in 15 wood within five minutes instead of 30. In the other two
  cases the first affected worker delivered no wood in either run.
  Keep the earlier choice of tree.

[Staffing replays](results/classic_pace_wood_starts.csv) ·
[Staffing outcomes](results/classic_pace_wood_labor.csv) ·
[Tree test](results/classic_pace_wood_trial.csv) ·
[First destinations](results/classic_pace_wood_trips.csv) ·
[Tree test outcomes](results/classic_pace_wood_towns.csv)
