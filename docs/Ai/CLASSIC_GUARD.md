# Who stays when an attack leaves?

In [game three](CLASSIC_GAME_3.md#the-ten-minute-timer-sent-the-last-guard-out),
the last ten defenders went out when the gathering timer expired.
Classic queued just two soldiers in the next seven minutes while
saving for Bronze. A raid can also leave early with 12 soldiers.
The two decisions happen at different times. Closing the recruitment
list starts a final assembly period, during which a group can lose
more soldiers.

## Early departures

**Keep the normal early departure.** In five selected positions
one rule saved 16 land workers and 35 buildings in total. All three
rules gave up production and lost ground on net advantage. A
retained soldier can belong to a useful defense or cost the attack
a win. Simply counting troops near town did not distinguish those
cases.

We screened the control logs for regular land groups closing
recruitment early, after the decision to advance and before payment.
The army count at the last decision sample was close to the size
of the group. We then counted the armed soldiers within 18 tiles
of town twice, at the decision to close recruitment and as the
group was assigned a task. The count excludes garrisoned units.
Soldiers from other groups still count even if they are about to
leave. This is an estimate of available cover.

All five [verified saves](CLASSIC_SUPPLY_TESTS.md#shortages-during-a-siege-and-departures-during-an-advance)
start from Classic against Classic in Prehistoric. The High game
uses the third playtest map with an AI in the human seat. The
other four use Low resources. In each row these are the first
relevant readings after the save in the unchanged game.

| Map and changed seat | Group at early release | Group at task assignment | Of those within 18 tiles | Other armed soldiers nearby | Left on watch with four / six |
| --- | ---: | ---: | ---: | ---: | ---: |
| High, 2 | 13 | 13 | 9 | 3 | 1 / 3 |
| 476, 1 | 12 | 12 | 12 | 4 | 0 / 2 |
| 479, 2 | 13 | 8 | 8 | 2 | 2 / 2 |
| 486, 2 | 12 | 12 | 11 | 1 | 3 / 5 |
| 494, 1 | 19 | 19 | 19 | 0 | 4 / 6 |

Only consider ordinary land attacks from Copper onward while
Classic reserves the whole cost of advancing. Skip Deathmatch,
air and sea groups, forced destinations and Wonder targets.

* `watchguard` records both counts. All 6,527 communication ticks
  agreed with the unchanged reloads.
* `waitsix` keeps the group recruiting if at least four of its
  members are near town and fewer than six others cover it. This
  can block the early release. It cannot extend the ten-minute
  deadline or prevent a completed group from leaving.
* `keepfour` and `keepsix` let recruitment close. At task assignment
  put enough of the nearest group members on defense within 12
  tiles of town to bring cover up to four or six, where possible.
  Keep at least six in the attack. Release the watch after three
  minutes, preserving its last orders.

The [20 replays](results/classic_guard_departures.csv) cover 26,108 ticks.
These are changes against the same seat in each control, summed
over all five windows. Negative losses mean fewer units lost.
Buildings include abandoned foundations. Military exchange values
enemy losses at replacement prices less our own. Net advantage also
accounts for the difference in production and other unit losses.

| Rule | Land lost | Boats lost | Soldiers lost | Buildings lost | Workers left | Gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Wait for six | +6 | −5 | +22 | 0 | −21 | −6,357 | −1,470 | −2,051 |
| Keep four | −16 | +4 | −17 | −35 | +23 | −5,633 | −3,040 | −7,034 |
| Keep six | +1 | −9 | −23 | −42 | +9 | −7,257 | +3,180 | −1,083 |

In High, detaching one soldier saved 11 workers and 29 buildings
relative to the control. Detaching three still saved 29 buildings
but cost 11 more workers. On 479 the attack lost five soldiers
during assembly. Both policies then sent six, costing 3,481
resources and four additional workers. On 494 all 19 were near
town with nobody else there. All three policies reduced building
and worker losses. That one favorable map does not establish a
general rule for an empty town.

## What if the attack runs out of time?

The playtest group had ten members. A rule that only changes
early release at twelve cannot keep any of those ten home. In a
[second set of positions](results/classic_guard_deadlines.csv) we changed
only the later departure decision, for groups of fewer than twelve
whose deadline had passed. We kept the same requirements for
advancement, reserve, troops and town.

* `latefour` leaves up to four defenders including those already
  there, with at least three attackers continuing the mission.
* `latehome` holds the whole group if fewer than four other
  soldiers cover town, at least three group members are nearby
  and they are at least half the group. Both watches last three
  minutes.

We chose the four windows from games before the [pursuit
limit](CLASSIC_MILITIA.md). Both seats in the replays use the
limit. On 490 the opponent's behavior changed and the second
seat instead sent twelve early with seventeen others nearby.
Neither rule fired there. We kept that window in the totals.
All 4,947 observer ticks matched. The twelve replays cover
14,841 ticks.

| Map, seat | First group | Nearby members | Other cover | Held / sent with `latefour` | Change in land losses | Change in gathering |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 477, 2 | 5 | 5 | 0 | 2 / 3 | −2 | −289 |
| 478, 1 | 11 | 10 | 3 | 1 / 10 | −3 | +718 |
| 488, 2 | 8 | 8 | 1 | 3 / 5 | −1 | +756 |
| 490, 2 | 12 | 12 | 17 | 0 / 12 | 0 | 0 |

The last two columns include subsequent orders in the same
window. For example, 478 also detached a second soldier just
before the time limit.

| Rule | Land lost | Boats lost | Soldiers lost | Buildings lost | Workers left | Gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Keep up to four | −6 | 0 | +1 | +4 | −8 | +1,185 | +190 | +2,020 |
| Keep the whole group | +28 | 0 | 0 | +37 | −26 | −4,057 | +1,400 | −7,202 |

Holding the whole group increased citizen losses on every map
where it changed a decision. On 478 it saved six buildings but
cost 21 citizens and 3,626 resources. The smaller watch had
better results for citizens. On 488 its reduction of one death
still left thirteen fewer workers at the cutoff. The starting
positions were selected for thin defenses, so we also tested
how often this mattered from fresh openings.

## Four fresh starts

[Seeds 492–495](results/classic_guard_openings.csv) use the same Prehistoric
starts as the [job tests](CLASSIC_RECALLS.md#the-next-four-maps).
Test one seat at a time, for at most 110 minutes. The controls
and trials covered 81,309 communication ticks in twelve games.
Only the first seats of 492 and 493 changed play. Both reached
the time cap. The other six trials matched the entire control.

| Map, seat | Held / sent | Bronze time change | Land lost | Boats lost | Soldiers lost | Buildings lost | Gathered | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 492, 1 | 3 / 5 | −55.575 s | −22 | +13 | −23 | −3 | +3,756 | +2,960 | +5,461 |
| 493, 1 | 1 / 3 | +0.399 s | −8 | −13 | −6 | −4 | −393 | +3,750 | +31,286 |
| All eight trials | | | −30 | 0 | −29 | −7 | +3,363 | +6,710 | +36,747 |

All four soldiers assigned to the two watches were still with
them when they expired. On 492 the first seat ended with 56
more workers and gathered 2,242 more food, despite losing 13
more boats. On 493 the first seat had 13 fewer workers but 12
more at work. Its army strength rose from 173,437 to 409,299
while enemy gathering fell by 22,079. Most of the total advantage
comes from that second game.

## Four more maps

**Leave the departure rule alone.** On [seeds 496–499](results/classic_guard_holdout.csv)
the 12 games covered 92,844 ticks. Six of eight trials matched
their controls. The first seat on 497 changed with 26 seconds
to go. One extra gatherer was working at the cutoff. On 496
the second seat lost all its land workers.

At 63:02.568 Classic had six Spearmen near town at `(36,70)`.
The control sent all six toward `(72,66)`. The last died at
64:05.901. With the split, all three attackers were gone by
63:46.493. The three guards did fight at home. The last was
gone by 64:24.288. From minute 63 to 66 both versions gathered
1,984 and lost one worker. At minute 68 their cumulative income
since minute 63 was 3,134 and 2,819 respectively, with 26 and
28 losses including fishing boats.

A second problem appeared later in the split game. At 79:00.065
the AI counted one iron worker. At 79:13.175 it withdrew 34
citizens near `(30,68)`. Just 228 ms later it paid for 13
Spearmen and a Super War Raft, taking iron from 731 to 216.
At 79:30.845 the AI counted five on iron. At minute 80 the
control had 1,136 iron and reached Bronze at 84:11.855.
The split game was still in Copper at the end. It spent another
1,175 iron and 1,305 gold on military production in the interval
ending at 101:20, after losing its Town Center. The Capitol fell
at 103:55. A [decision trace](CLASSIC_RESERVES.md) confirmed that taking
the last iron worker off the job released the Bronze savings.
It does not establish how much of the defeat the purchases caused.

| Second seat on 496 at 110 minutes | Control | Split |
| --- | ---: | ---: |
| Land workers | 66 | 0 |
| Fishing boats | 15 | 6 |
| Additional land losses from splitting | | 71 |
| Additional boat losses | | 14 |
| Additional soldier losses | | 31 |
| Additional building losses | | 50 |
| Change in total gathering | | −2,790 |
| Change in military exchange | | −2,810 |
| Change in net advantage | | −10,956 |

Across the two sets of eight comparisons the split cost 41 more
land workers, 14 more boats, two more soldiers and 43 more
buildings. Gathering rose by 573 and net advantage by 25,791,
largely due to 493. That total hides the loss of an entire
economy on 496. Neither policy earns a change to the default.
See [the replay commands](CLASSIC_SUPPLY_TESTS.md#shortages-during-a-siege-and-departures-during-an-advance)
for the maps, overlays and seat swaps.
