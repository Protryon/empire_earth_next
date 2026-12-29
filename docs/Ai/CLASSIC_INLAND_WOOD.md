# Moving cutters away from a warship

Classic now sends threatened woodcutters to trees farther
from shore. The [coastal watch](CLASSIC_SHORE_WATCH.md)
looks for a lethal ship near a small crew when the town has
surplus wood and workers. It checks up to four people with a
way home. It leaves an existing safe gathering order alone.
After four seconds it may [help a different crew find a tree](#results-with-the-original-trip-home).
An order home still uses the twelve-second schedule.

A new tree must be inside the 16-tile core, within 24 tiles
of the worker and within 13 tiles of a working drop site.
Seek two tiles more clearance from the nearest known shore,
or get beyond coastal range. Leave a margin of 3½ tiles
beyond the attacking ship's reach. [Head away from the ship](#check-the-direction-of-the-first-steps)
when starting a new trip. Check capacity, enemies,
recent losses, land access and the worker dispatch rules.
Send the remaining workers home together. A second warning
within three minutes sends someone already moved back to cover.
See [the crew results](#use-the-workers-current-job) and
[the route test](#check-the-direction-of-the-first-steps).

## Measuring the original crew

The [crew reader](../../tools/classic_ai/pilots/recovery/inland_cutters.py)
matches each new job to an accepted gather order for that worker
and tree on that tick. For a partial move it matches the remainder
to a separate accepted order home. Check simulation ticks up to the
first different assignment and compare the **same worker IDs**.
A first wood deposit may be carried cargo. The second deposit is
better evidence that the worker kept cutting. Count off-map
removals separately from deaths.

The [first trials](results/classic_inland_trials.csv) use nine
starts with a coastal alarm on the earlier lethal-shot rule
(`quayhit`). Only some found new jobs. Read each line as a
[paired comparison](results/classic_inland_crews.csv) of the
people in the first affected group on those starts. The two
numbers show returning home followed by going inland. Each
observation covers ten minutes of play.

| Search | Games | Workers | Deaths | Repeated wood deliveries, people | Wood | Other deposits |
| --- | ---: | ---: | --- | --- | --- | --- |
| [Another stand](../../tools/classic_ai/pilots/campaign/woodturn.patch) | 8 | 25 | 8 and 5 | 13 and 23 | 634 and 1,170 | 216 and 108 |
| [Closer to town](../../tools/classic_ai/pilots/campaign/woodcore.patch) | 7 | 22 | 4 and 10 | 12 and 15 | 578 and 995 | 266 and 105 |
| [Short walks and hauls](../../tools/classic_ai/pilots/campaign/woodroute.patch) | 7 | 22 | 4 and 4 | 12 and 15 | 578 and 1,125 | 266 and 266 |
| [Wait before redirecting again](../../tools/classic_ai/pilots/campaign/woodonce.patch) | 8 | 25 | 8 and 6 | 13 and 20 | 634 and 930 | 216 and 222 |
| [Outside coastal range](../../tools/classic_ai/pilots/campaign/wooddry.patch) | 4 | 13 | 3 and 8 | 9 and 8 | 424 and 375 | 0 and 0 |
| [Coastal range plus a shorter haul](../../tools/classic_ai/pilots/campaign/woodbank.patch) | 6 | 15 | 1 and 5 | 10 and 8 | 480 and 495 | 197 and 201 |
| [Inside the core](../../tools/classic_ai/pilots/campaign/woodgrove.patch) | 3 | 12 | 2 and 2 | 6 and 5 | 278 and 326 | 95 and 181 |

## Later alarms and new danger

The workers exposed to later alarms can differ between games.
For a separate check follow each person from their first alarm
for three full minutes. Count each person once. The control had
seven deaths among 87 observed workers. Another stand had 17
among 101. Ranking by the walk and haul had 17 among 126 and
raised the total alarm count from 29 to 52. Of 87 people sent
directly to trees on their first alarm, 24 received a different
gather order within 30 seconds.

The short move into the core kept the trip to 20 tiles, required
a working drop site within eight tiles, checked for nearby armed
enemies and sought a tree farther from the known shore on the
same sea. It preserved a margin beyond the ship's current range.
Fifteen people went to new trees. None received another gathering
destination within 30 seconds. Six of the 96 people followed
after any move died. Across these nine starts the [naval
contact totals](results/classic_inland_contacts.csv) stayed at
33 woodcutters killed by ships. Use [the order time](results/classic_inland_orders.csv)
to follow the rest of the game, including casualties outside the
crew.

## Should a lone worker stay put?

On [five starts](results/classic_shore_pairs.csv) where the
usual rule had recalled someone alone, require
[at least two cutters](../../tools/classic_ai/pilots/campaign/quaypair.patch)
before recalling anyone. Compare against the original policy
without a watch. The [first crews](results/classic_shore_pairs_crews.csv)
lost four instead of eight in five minutes. All games still
timed out. The usual watch made 20 moves involving 54 worker
orders on these starts. Requiring a pair raised these counts to
26 and 95. Removing small orders can change who faces the next
volley. See the [fighting](results/classic_shore_pairs_orders.csv)
and [ship contacts](results/classic_shore_pairs_contacts.csv).

## Reproduce

Use the opponents and seats in [the shoreline study](CLASSIC_SHORE_WATCH.md).
Apply each trial to `quayhit`, except that `woodonce` follows
`woodturn` and `wooddry` follows both. Compare `quaypair`
against `nearhull` or `hullswap` on the indicated seat.
Pass the runs directory, output file and paired scores to
`inland_cutters.py` for the direct moves or `cutter_cover.py`
for the minimum crew trial. Split repeated starts by policy.
Use `shore_contacts.py` and `defense_reach.py` for both.
The campaign scripts are in [pilots/recovery](../../tools/classic_ai/pilots/recovery).

## Adding standing archers to the control

Use the nine starts with accepted recalls among the 32 games
on [the combined bow line](CLASSIC_BOW_LINE.md). These are
selected cases with an opportunity to intervene. The opponents
and seats are fixed within each pair. Earlier battles have
changed where the crews and enemy troops are, so these are
different comparisons from the earlier nine.

[The same people](results/classic_inland_bow_crews.csv) over
the first ten minutes of each intervention give these totals.
With the strict coastal test, two of the 22 still received
orders home when the new stand filled or no order was available.

| Rule | Workers | Deaths | At least two wood deposits | Wood | Other deposits |
| --- | ---: | --- | --- | --- | --- |
| [Beyond coastal range](../../tools/classic_ai/pilots/campaign/archdry.patch) | 22 | 10 and 4 | 2 and 11 | 90 and 630 | 576 and 396 |
| [One inland group per three minutes](../../tools/classic_ai/pilots/campaign/archspace.patch) | 22 | 10 and 5 | 2 and 10 | 90 and 570 | 576 and 434 |
| [Short move into the core](../../tools/classic_ai/pilots/campaign/archgrove.patch) | 6 | 3 and 2 | 0 and 4 | 15 and 225 | 294 and 75 |

Longer trips changed eight games. Of 94 cutters sent directly
to a new tree on their own first alarm with a full three minutes
to follow, 13 got a different gathering target within 30 seconds.
By the end of that window, three had delivered food, two iron
and one gold after the change. Seven delivered nothing. Across all
workers followed after their first alarm, deaths rose from six
among 129 to 13 among 123. Seven of the latter deaths came on
3882, where land forces reached other groups of workers.

### The rest of the town

The [wider fighting](results/classic_inland_bow_orders.csv)
starts at the first change on each map. Counts through ten minutes
sum the complete windows, with controls first. Means use all
[nine pairs](results/classic_inland_bow.csv) at their last common
sample. Ship kills of cutters come from the [contact report](results/classic_inland_bow_contacts.csv).

| Rule | Civilian deaths in ten minutes | Military exchange in ten minutes | Cutters killed by ships over the game | Mean workers left, change | Mean lead change excluding wood |
| --- | --- | --- | --- | ---: | ---: |
| Beyond coastal range | 194 and 249 | −8,755 and +1,580 | 63 and 71 | −19.2 | −5,018 |
| Space out moves | 194 and 265 | −8,755 and −3,245 | 63 and 72 | −12.0 | −7,090 |
| Move into the core | 18 and 39 | +725 and +2,340 | 63 and 63 | −0.8 | +240 |

The short route only changed three games. It avoided the large
loss on 3923. In the spaced version of the long route a land
attack killed 21 other cutters in the first five minutes on that
map. Other jobs were also exposed. On 3920, for example, 24
farmers and 12 iron workers died in the same interval.

### Who came to replace a crew?

For three minutes after an alarm, remember the firing position
of the last ship. If the next tree is still covered, try a
different stand or skip the extra trip. Keep the usual job
count and allow a new assignment if the stock or the number of
cutters falls short. A [separate reader](../../tools/classic_ai/pilots/recovery/shore_refills.py)
matches the first warning to workers who received accepted
orders to that tree in the control. Count how long each person
remained on the map, including idle time. The [worker report](results/classic_inland_replacements.csv)
keeps on-map deaths and garrison removals separate. A warning
logs a search. The number of workers ordered to the tree can
be much smaller.

On 3877, four workers sent back to tree 609 died to the same
Imperial Battleship in under 20 seconds. With the pause on top of
the spaced rule, none went straight back. All four got orders
to tree 706 about 21 seconds later. They delivered 180 wood
before land units killed them between 408 and 422 seconds after
the first warning. The four had 1,661 seconds on the map instead
of 56 seconds in that ten-minute window.

Another 19 workers received orders to tree 609 during the same
window. Eleven delivered wood and 14 were killed by Grenadiers.
Two workers sent directly to an inland tree later died to a
different ship. One got the order at (55,35), made three wood
deposits and died at (71,33). The safety of the tree does not
establish that the worker's whole route stays safe.

Use [four starts](results/classic_inland_guards.csv) with
repeated alarms. Compare each pause with its own direct orders
without the pause. All games timed out. Below are means over
four for the last common sample and total
[ship kills of cutters](results/classic_inland_guard_contacts.csv).

| Candidate | Ship kills | Workers | Civilian deaths | Raw exchange | Adjusted exchange less stored wood | Lead excluding wood |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [Spaced with pause](../../tools/classic_ai/pilots/campaign/archrest.patch) | 59 and 36 | +14.8 | −18.0 | +1,005 | +923 | +1,325 |
| [Short with pause](../../tools/classic_ai/pilots/campaign/archsafe.patch) | 53 and 42 | −19.5 | +15.0 | +1,744 | +1,955 | +2,378 |
| [Short and check every coast](../../tools/classic_ai/pilots/campaign/groveall.patch) | 53 and 42 | −19.5 | +15.0 | +1,744 | +1,955 | +2,378 |
| [Spaced and check every coast](../../tools/classic_ai/pilots/campaign/archall.patch) | 59 and 36 | +9.5 | −10.8 | +2,888 | +2,591 | +2,273 |

Checking every known coastline gave the same ticks on the four
short routes. On the longer routes the check could already change
the crew before the first blocked replacement. Omit that combined
variant from the paired worker report. Keep the [town-wide
windows](results/classic_inland_guard_orders.csv) for all four
rules. In the first ten minutes the spaced pause cost 39 lives
across three changed games. The same pause with a shorter trip
saved 35 across three changed games. Longer results reverse
both comparisons.

### Reproduce the later comparisons

Apply `archdry` or `archgrove` separately to `4140d84d2d`.
The longer chain adds `archspace`, then `archrest`, then
`archall`. The short chain adds `archsafe` then `groveall`.
Use the policies, opponent schedules and seats in the paired
files. Each return game uses the opposite seat. Run the reader
on the comparison before joining policy tables. The short rule
logs one warning per tree per update while the longer rule logs
each search.

## What cancels the walk?

Classic releases surplus workers from the end of each job list
when a different resource is short. A new gathering order puts
the worker at the end. A cutter leaving a ship's range can be
the first person stopped by the next economy pass, even if the
AI has nowhere else for that worker to go.

On 3929 seat one the alarm at 5,876,360 ms sent three citizens
to tree 489 and one to tree 334. All orders were accepted.
The economy stopped three after 8.208 seconds and the fourth
after 18.468. They were later garrisoned. Simply keeping the
list positions stopped two of the four. Protecting the first
30 seconds kept all four moving. In ten minutes, the ordinary
recall and the four interrupted orders each delivered 28 wood.
Keeping list order delivered 147. The protected walk delivered
180. No one in the four was killed in that interval.

The [crew reader](../../tools/classic_ai/pilots/recovery/inland_cutters.py)
now checks **stop orders** as well as a change of gathering
target. Count only accepted single-worker stops with matching
IDs. A stop before the gathering order in the same update
does not count. A homeward move can be protected earlier than
the first new tree order. In that case verify equal ticks to
the interrupted move's first different stop (`effect_ms`),
and follow people from the original shared alarm (`at_ms`).
Require the same crew on that alarm in both games.

### First affected crew on each map

Use [the fresh sixteen starts](CLASSIC_BOW_VOTES.md) on the
shipped gun reserve. Nine games had a coastal withdrawal on
either side. Five had one for the player under study. Include
all nine in the first check and use the five in the next
comparison. Also repeat the protected walk on the earlier
nine alarms against the original standing archers.

| Ten-minute totals | Affected games | People | Killed | At least two wood deposits | Wood | Other |
| --- | ---: | ---: | --- | --- | --- | --- |
| Short route, every coast | 1 | 1 | 0 and 0 | 1 and 1 | 30 and 60 | 0 and 0 |
| Wider search in the core | 3 | 6 | 0 and 0 | 1 and 1 | 58 and 100 | 57 and 0 |
| Keep list order, two selected games | 1 | 4 | 0 and 0 | 0 and 2 | 28 and 147 | 0 and 0 |
| Protect 30 seconds, fresh | 4 | 8 | 0 and 0 | 1 and 5 | 58 and 312 | 159 and 0 |
| Protect 30 seconds, earlier | 5 | 13 | 8 and 5 | 1 and 6 | 45 and 315 | 418 and 218 |

On the fresh starts six of the first eight workers got new
tree orders. The other two went home on 3935. The control
canceled both moves 1.026 seconds later. The
[crew records](results/classic_inland_walk_crews.csv)
also cover all later alarms. Over three minutes from each
person's first alarm there were no single-worker stops or
changes of gathering target among 14 direct moves in the
fresh games or 39 in the earlier games. This still leaves
other ways of losing a worker. On 3929 two cutters assigned
to (46,81) died at (44,88) after 12 seconds. On 3920 two
assigned to (31,60) died at (36,73) and (34,71). A tree with
more clearance cannot guarantee the route or the next job.

Across all observed crews in those three-minute windows the
fresh counts went from two deaths among 53 to three among 62.
The earlier counts went from six among 129 to twelve among
131. [Town-wide fighting](results/classic_inland_walk_orders.csv)
also varied. Over 20 minutes in five earlier games civilian
deaths fell from 232 to 196. In three fresh games with a full
window they rose from 92 to 95. On the
[common samples](results/classic_inland_walk.csv) the protected
walk gained 4.4 workers on average on the earlier nine, and
lost 12.2 on the fresh five. Outcomes stayed the same. Raw
exchange moved by −1,560 and +3,297 respectively. Adjusted
exchange excluding stored wood moved by −1,486 and +2,239.
The change in lead excluding wood was −370 and −4,146.
See the [contact totals](results/classic_inland_walk_contacts.csv)
for ship and land deaths by job.

### Reproduce

Start from `704fb2105e`. Apply
[midgrove](../../tools/classic_ai/pilots/campaign/midgrove.patch)
to check all shores, then
[midnear](../../tools/classic_ai/pilots/campaign/midnear.patch)
to allow a drop within 13 tiles and a walk of at most 24
within the core search. The second version allows a tree
farther from town if it is still inside the core. Add
[midplace](../../tools/classic_ai/pilots/campaign/midplace.patch)
or [midwalk](../../tools/classic_ai/pilots/campaign/midwalk.patch)
separately to that wider search. The earlier `archwalk` uses
the same three patches starting at `4140d84d2d`. Follow the
earlier reader instructions for each pair.

### What if the replacements are already there?

Expand the short route with the replacement pause to the nine
earlier starts. Compare `archgrove` with `groveall`. The first
eleven affected replacement workers lost five people in three
minutes in the control and one with the pause. Across five
changed starts the [first ten minutes](results/classic_inland_holds_orders.csv)
saw 204 civilian deaths fall to 119. At the last common sample
[ship kills of cutters](results/classic_inland_holds_contacts.csv)
fell from 63 to 52 but civilian combat deaths rose by 81.

For four fresh starts on 3929 and 3935 compare
[midsafe](../../tools/classic_ai/pilots/campaign/midsafe.patch)
directly against `704fb2105e`. Neither side found a new tree on
the original alarm before the first interrupted assignment.
The pause reduced the first three minutes of accepted orders
to the original tree from 51 to eight. The same five
[replacement workers](results/classic_inland_holds_crews.csv)
lost two people before and three after. Two were killed by a
battleship in both cases.

On 3935 the blocked assignments left two workers idle at the
shore. With [midleave](../../tools/classic_ai/pilots/campaign/midleave.patch)
on top of `midsafe`, issue a move home if there is no other job
and the worker is already in the last known range of the ship.
All three orders succeeded. Two workers still died after 2.964
seconds. The first warning was already 11.286 seconds old.
One of two [games with a changed order](results/classic_inland_holds.csv)
turned a timeout into a loss. Keep that rule experimental.

## Use the worker's current job

In the first replay of 3935 seat two the watch called back
two cutters at 9,516,095 ms. Another three had already accepted
tree 546. They still reported iron. The economy had logic to
check what a worker was going to gather. The watch only looked
at the cargo. Both now check the active target first. A farm
counts as food. A worker on a move or building order is ineligible.

This changes who gets the first warning. At 8,891,261 ms two
workers had just accepted tree 678. Both were still carrying
food. A second later a warship could kill either of them.
The earlier version missed this alarm. Calling them home cost
a life. The [comparison](results/classic_inland_default_crews.csv)
follows both people from 8,892,287 ms for ten minutes.

| Response | Killed | Wood | Other resources |
| --- | ---: | ---: | ---: |
| Previous watch | 0 | 60 | 30 |
| Identify cutters by target and recall them | 1 | 30 | 0 |
| Issue new orders to inland trees | 0 | 105 | 0 |
| Keep their safe trips to tree 678 | 0 | 150 | 0 |

This is why an existing safe job outranks a closer new one.
The worker's reservation counts once even at a full tree.
`cutters.keep` records that decision. Only a newly accepted
gather order produces `cutters.inland`. Only a confirmed
group move home produces `cutters.evade`. On the same start,
the original move home at 9,516,095 ms ended in two stop
orders 1,026 ms later. Both a gather and a retreat now get
30 seconds before the economy can pick a surplus cutter to
stop. Another worker can take that worker's place.

### First crews and whole games

Use [16 paired Prehistoric starts](results/classic_inland_default.csv),
seeds 3928–3935 in both seats, through victory or 210 minutes.
Compare at the last common sample. Four starts had a changed
alarm. The [reader](../../tools/classic_ai/pilots/recovery/shore_jobs.py)
takes the union of the workers selected on either side at that
alarm and verifies the earlier simulation ticks. When both sides
first recall the same people, it checks for an earlier stop
during the protected walk as well.

* Of eight workers at the four alarms, five received a new
  inland tree, two kept a safe trip and one was on a different
  job. Their ten-minute wood deliveries rose from 118 to 342.
  Two workers made repeated wood deliveries before and five
  after. Other deposits changed from 87 to 76. No on-map
  death occurred in either set. Off-map removals fell from
  four to one.
* In [the first ten minutes](results/classic_inland_default_orders.csv)
  after the first changed order or tick, total civilian deaths
  were 85 and 86. Total military exchange improved by 3,520
  and the lead excluding wood improved by 3,130.
* Both finished with six wins, six losses and four timeouts.
  The paired medians were all zero. Means fell by 7.6 workers
  and 5.1 soldiers. Civilian deaths rose by two per game.
  Raw exchange improved by 310. The income-adjusted exchange
  discounting stored wood fell by 501. The lead excluding
  wood fell by 3,580. Seed 3929 seat one accounts for 41,245
  of the total decline of 57,283. The first crew's productivity
  is a much narrower finding than an economic win.

[Ship kills of citizens](results/classic_inland_default_contacts.csv)
rose from 65 to 120. On the four changed starts the count
in the ten minutes after the first alarm fell from five to
three. Later it rose from 24 to 81. Across all starts the
reported jobs for naval casualties went from 12 to 38 on
farms, 19 to 46 at metal, 15 to 12 at stone and six to ten
on wood. These are the death log's job labels. An assignment
can have changed while a worker still carries another resource.
Two later inland orders led into the same ship's fire on 3929.
A safe destination alone cannot establish that the route is safe.

### Reproduce the job comparisons

Use the [fresh seat schedule](CLASSIC_BOW_VOTES.md) and
the same frozen Classic opponent. The starting policy is
`704fb2105e` (`midsteel`). Use `5d796dfa66` for the active
target check (`midkind`) and `96bd743675` for the protected
inland orders (`midstay`). For the [intermediate comparisons](results/classic_inland_job_checks.csv)
apply [midjobs](../../tools/classic_ai/pilots/campaign/midjobs.patch)
to `midstay` to reissue safe orders. Its seven starts include
3928 seat two, both seats of 3929 and 3935 and seat two on 3931
and 3932. Only 3935 seat two changed when safe orders were left
alone. For [the two interrupted moves](results/classic_inland_job_home.csv)
try [midcover](../../tools/classic_ai/pilots/campaign/midcover.patch)
directly on `midsteel` to protect a walk home without a tree search.

Run `shore_jobs.py` on the five comparisons involving the current
job check. Use `inland_cutters.py` for the two protected moves home.
The other readers are `shore_contacts.py` and `defense_reach.py`.
Each takes the directory of games, a new output CSV and one or more
paired results from `dispatch_panel.py`. The `ship_before`,
`ship_during` and `ship_after` fields cover starts with a changed
alarm only. The `ship_home`, `ship_inland` and `ship_keep` fields
count deaths within three minutes of the most recent decision for
that worker across all alarms.

## Check the direction of the first steps

On 3929 seat one at 8,808,668 ms a ship at (39, 92) could
fire seven tiles. The newly assigned tree at (46, 81) was
well outside its range. Two cutters at (48, 91) walked past
(44, 88), where the same ship had already hit the iron crew.
They died together after 12.369 seconds.

From `96bd743675` apply [midbearing](../../tools/classic_ai/pilots/campaign/midbearing.patch)
to print ship positions and nearby drop sites. It reproduced
every tick on [three starts through 9,630 seconds](results/classic_inland_bearing.csv).
Try [midturn](../../tools/classic_ai/pilots/campaign/midturn.patch)
separately to require the new tree to lie within 60 degrees
of the direction home. On 3929 the earlier four workers still
reached the same two stands. At the later alarm the four went
home instead. No one died during the first three minutes,
down from two. [Ten minutes after that alarm](results/classic_inland_bearing_crews.csv)
they had delivered 90 wood and 90 other resources, up from
60 wood alone. Two died on land after moving to farms, down
from three deaths in the original crew.

Returning toward home also changed a useful route on 3931.
The current rule (`12525924db`) measures the 60 degrees from
the direction directly away from the ship. Only new assignments
have that heading requirement. It reproduced the homeward
trial through the end of the short comparison on 3929 and
kept the original trips on 3931 and 3935. The angle estimates
the first steps from the destination. Terrain and drop-off
choices can still bend the route.

## Check the released rule from the beginning of the game

Compare `704fb2105e` with `12525924db` on [25 starts](results/classic_inland_release.csv).
The first 16 are the fresh starts above. The other nine are a
separate stress test selected for coastal fighting. Use the
[earlier opponents](CLASSIC_RELIEF_POSTS.md) on those nine and
the same resource schedule and time limit. Run the same readers
as for the protected inland orders.

Ten first decisions differed. [Follow the original workers](results/classic_inland_release_crews.csv)
for ten minutes, including people sent home or left in place.
Counts are totals across the affected crews. Each cell shows
the previous rule followed by the release.

| Sample | Workers | Wood deposited | Other resources | At least two wood deposits | Killed | Off map |
| --- | ---: | --- | --- | --- | --- | --- |
| Fresh, four decisions | 8 | 118 → 342 | 87 → 76 | 2 → 5 | 0 → 0 | 4 → 1 |
| Earlier, six decisions | 18 | 66 → 231 | 410 → 256 | 1 → 4 | 11 → 10 | 1 → 2 |

On the earlier starts extra wood largely replaced other income.
Across all alarms there were still two ship kills within three
minutes of a new inland job, both on the earlier starts. Also
check the workers sent home. Ships killed nine of those within
three minutes, up from one on those starts. In the [full games](results/classic_inland_release_contacts.csv)
naval deaths of workers went from 65 to 117 on the fresh starts
and 272 to 313 on the earlier ones. The increases on the fresh
starts were mainly on farms and metal. The death log recorded
six woodcutters before and nine after.

### When did the military losses change?

Use the [first different command or tick](results/classic_inland_release_windows.csv)
as the origin for both sides of each comparison. Sum killed
enemy military cost less own military cost over the complete
windows. At ten minutes the change was +3,520 across the four
fresh games and −2,895 across the six earlier games. At twenty
minutes the changes were +425 across the three fresh games
still comparable and −18,520 across the six earlier games.

In those six earlier games, non-wood deposits rose from 72,435 to
73,763 in twenty minutes. Military losses 17–25 tiles from home
rose from 11,275 to 26,020 in resource cost. Losses inside the
core fell from 18,245 to 14,925. This points to a fight at the
edge of town worth replaying. The changed orders can also shift
subsequent random draws. The comparison cannot establish that
a cutter's new job caused the fighting.

| At the common sample, change per game | Fresh 16 mean | Median | Earlier 9 mean | Median |
| --- | ---: | ---: | ---: | ---: |
| Workers | −5.6 | 0 | −1.8 | 0 |
| Soldiers | −4.9 | 0 | −10.3 | 0 |
| Civilian deaths | +8.0 | 0 | +4.1 | 0 |
| Military exchange | +24 | 0 | −3,198 | −2,440 |
| Income-adjusted exchange discounting stored wood | −565 | 0 | −3,390 | −3,243 |
| Lead excluding wood | −3,122 | 0 | −3,807 | −1,854 |

Both versions finished with six wins, six losses and four
timeouts on the fresh starts. Both had three losses and six
timeouts on the stress test. All six earlier games with a
different decision lost ground in military exchange. The early
benefit is more cutters making repeat deliveries. A gain in
whole-game strength remains unproven.

## Can a second crew get away from the same ship?

### Development encounters

An order to move inland or to leave the shore originally delayed
the next response for twelve seconds across the entire town.
Allowing another crew to leave after four seconds can also
interrupt the first crew. On 49013 three cutters took inland
orders and almost immediately received new orders. Try the
shorter interval for the town while keeping the original twelve
seconds for each person. A worker can still use an inland tree
or head home under the original rules. This does not reduce the
three-minute rest from assigning exposed trees.

The following are development cases from the
[previous release comparison](CLASSIC_RELEASE_COVERAGE.md).
Replay the same position with and without the change. For each
changed pair, identify the people in the first additional order
and compare those IDs in both games. Check the preceding commands
and simulation checks. Use the same five-minute interval from the
order in both games. These are overlapping selections. In
particular, two episodes came from 49011 and both seats from
49032. A change to which people go first changes the control
totals as well.

| Policy | Changed / played | First crew size in total | Killed | Delivered | Town worker deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| Shorter interval for everyone | 7 / 7 | 24 | 9 → 6 | 240 → 148 | 211 → 162 |
| Extra inland orders only | 3 / 7 | 6 | 2 → 0 | 75 → 98 | 115 → 64 |
| Shorter interval for other workers | 7 / 13 | 24 | 9 → 6 | 176 → 238 | 179 → 168 |

The additional six games were quiet. With the individual rest
rule, no worker received two of these orders inside twelve
seconds. Six changed episodes ran at least another ten minutes.
Of 21 affected people, 12 → 7 died. Their deliveries went from
417 to 673. These few cases merit a separate test.

Earlier attempts to prevent the initial dispatch did less.
Diverting a woodcutter who would otherwise enter a warship's
range plus two tiles changed six cases. Among 14 affected people
six died in each arm, and deliveries fell from 276 to 214 over
five minutes. Rejecting approaches to other jobs as well changed
13 cases. Seven of 33 died instead of six. Looking within 12
tiles for a safe working tree with a drop within eight tiles
found five options in 120 offers and changed two cases. One
worker survived instead of dying and deliveries held at 90.
Relaxing the wood requirement to cover two Copper encounters
saved nobody and reduced receipts from 68 to 49.

### Independent check

Use the unmodified `3e586b94b2` mirrors on 50101–50164 from the
farm study, before checking the outcome of the new response on
those maps. Replay every seat with an accepted inland or home
order from the coastal watch. That first order is necessary
before the delay can affect the next one. Add the first four
different maps with an inactive seat as controls, taking the
lower numbered inactive seat on each. Keep the full 64-map
denominator and report selected seats separately. Retain the
150-minute limit, original opponent and simulation settings.
Only change the tested player's `militia.lua` to the version
from `d399129872`. The original militia code in the mirrors is
identical to the parent of this change. Keep the mirrors' version
of purchasing. Repeat with the instruction meter and verify
the opening bonuses, command and simulation histories, results
and callback limits. Exclude failures and report them.

Primary measure is civilian deaths among the workers in the
first additional order over five minutes, comparing the same
people in both versions. Verify the first changed command and
the whole preceding sequence. Flag incomplete windows. Average
seats within maps, report mean, median, signs and the range on
omitting one map. Also show deliveries, actual kills by ships
and all civilian combat losses over one, three, five and ten
minutes. Check for repeated orders within twelve seconds.
Need fewer losses beyond one map, no repeated early interruption
and evidence of resuming work. If few crews encounter this
situation, collect further evidence on different starts.

### Second crews under fire

Keep the twelve-second town delay for now. The earlier response
saved eight of 39 workers in the first additional orders by five
minutes, but sent many of them home with no other job. Test the
earlier response only when the crew can keep working inland.

Of 128 seats on the 64 maps, 29 on 28 maps had a coastal order.
The command sequence changed for 12 seats on 12 maps. The other
17 and all four controls reproduced their original commands,
checks and results. Every first difference was an accepted
gather (eight) or move (four). The player command sequences agreed
for 72,380 orders before those differences in total. No one
received two coastal orders inside twelve seconds, including
orders to keep a tree. No check redirected more than four people.

| Minutes since the extra order | Maps | Workers | Crew deaths | Of those, killed by ships | Crew deliveries in resources | Workers who delivered | Town civilian deaths | Of those, killed by ships |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 12 | 39 | 4 → 1 | 4 → 1 | 240 → 45 | 16 → 3 | 19 → 19 | 13 → 13 |
| 3 | 12 | 39 | 7 → 2 | 4 → 1 | 591 → 299 | 29 → 17 | 100 → 86 | 23 → 26 |
| 5 | 12 | 39 | 12 → 4 | 5 → 1 | 899 → 577 | 30 → 25 | 155 → 164 | 29 → 27 |
| 10 | 10 | 31 | 12 → 9 | 4 → 1 | 1,239 → 1,359 | 25 → 27 | 220 → 278 | 28 → 38 |

The same worker IDs are followed in both games. The five-minute
death difference averaged −0.67 per map, median zero. Five maps
improved, six tied and one worsened. Dropping one map gives
−0.82 to −0.45. With only six non-ties, a two-sided sign test
gives 0.219. Maps 50101 and 50143 had 419 and 592 seconds of
shared time and contribute only through five minutes.

* Among the 20 assigned trees, deaths fell from 11 to three.
  Sixteen delivered something, up from 13. Deliveries rose from
  398 to 413 in five minutes, including 379 → 375 wood.
* Among the 19 sent home, one died in each version. Nine delivered
  something, down from 17. Deliveries fell from 501 to 164,
  including 381 → 104 wood.

Two maps had both kinds of orders. Access to a tree depends on
the position, so these groups are a clue for a separate trial.
The town losses also warrant caution. On the ten maps with time
remaining, 85 → 140 civilians died in minutes five to ten alone.
Land units accounted for 77 → 125 of those deaths. Over the
shared duration of all 29 selected pairs, the ships killed
227 → 236 civilians and total enemy kills of civilians went
from 3,105 to 3,159. Shorter response times did not give the
town sustained protection.

The 33 ordinary runs and their 33 metered repeats all passed.
Checks and commands matched within each pair of repeats
(345,104 checks and 560,916 commands across the ordinary runs).
Peak initialization, micro and strategy costs were 1,600,
138,700 and 1,394,406 instructions respectively.

See the [selection](results/classic_cutter_delay_selection.csv),
[paired cases](results/classic_cutter_delay.csv),
[workers](results/classic_cutter_delay_people.csv) and
[trial patch](../../tools/classic_ai/pilots/recovery/cutter_delay.patch).
Column prefix `a` is the original and `b` the trial. Numbers after
the prefix are minutes from the first changed order. Empty
windows have insufficient observation or no changed order.
In the worker table, death and first delivery times are offsets
in milliseconds. The patch includes the focused Lua tests.

### Follow-up with the original trip home

When this test began, the first eleven encounters above had 18 workers
redirected to trees and 17 told to return home. After five
minutes, deaths fell from 11 to three among the former. There
was one death either way among the latter and they delivered
149 resources instead of 456. Assignment type was selected by
what the game allowed. We cannot tell which policy would have
worked best by splitting the recipients into groups.

Try `0129849cf8` on the fresh [worker release](CLASSIC_RELEASE_WORKERS.md)
starts 51001–51032. The additional response after four seconds
may keep or assign a safe tree. Preserve the original deadline
for an order home. Wait twelve seconds before interrupting an
individual again. Give the ordinary land watch a chance if no
inland job succeeds.

Use each of the two games per seed with the release candidate
`0d2064827f` facing its predecessor. Screen the candidate seat
for its first accepted coastal order, including a retained safe
tree. Select every such seat in the first 210 minutes that still
has ten minutes of observation after that order. This uses a
condition before the policies can differ. Record the denominator,
exclusions, controls and unchanged games. Hold the opponent and
all other modules fixed. Substitute only the new militia file on
that seat. Repeat to the first order plus 30 minutes or the
earlier finish, once normally and once with callback metering.
Check the civilizations and advantages, previous simulation checks
and commands, exact source differences, repeated commands,
repeat checks and script budgets. Include two quiet controls,
the first two inactive seats on different maps, for 90 minutes.

Require an accepted inland gather at the first changed order.
Keep other changes visible. Compare the original workers by ID for
one, three, five and ten minutes. Primary outcome is five-minute
deaths in that crew. Require fewer deaths across more than one map
and evidence of returning to work. Average seats within maps.
Check deliveries, town-wide losses, fresh trips home, supply by
resource, repeated interruptions and military strength separately.
Retain games with no response and mark incomplete windows. A small
number of changed encounters limits any claim of general benefit.

### Results with the original trip home

**Use the earlier check for an inland job.** At five minutes
all 13 affected cutters had made a delivery. With the original
check, seven had. There were three fewer deaths. The gain came
on three maps, and one worker died who was still alive with
the previous orders at five minutes. This is evidence for
moving the second crew, with little precision about the size
of that benefit.

[All 64 seats](results/classic_cutter_inland_delay_selection.csv)
were screened. Twenty on 16 maps qualified. Forty-three had no
coastal order, and the first one on 51029 player two came after
minute 237. Keep the two
quiet controls alongside the 20. Seven seats on six maps changed.
In every case the first change was an accepted order to gather
inland. All seven had ten minutes of follow-up. There were no
changed commands in the other 13 eligible seats or the controls.

| Map and seat | Crew | Crew deaths at 5 min | Crew deliveries at 5 min | Town civilian deaths at 10 min | Town workers at 10 min |
| --- | ---: | ---: | ---: | ---: | ---: |
| 51003 P1 | 1 | 1 → 0 | 0 → 30 | 28 → 12 | 159 → 175 |
| 51013 P2 | 2 | 1 → 0 | 30 → 30 | 37 → 29 | 102 → 111 |
| 51015 P2 | 1 | 0 → 0 | 30 → 15 | 39 → 20 | 71 → 97 |
| 51025 P1 | 1 | 0 → 0 | 0 → 30 | 3 → 0 | 128 → 131 |
| 51026 P1 | 4 | 0 → 1 | 165 → 105 | 23 → 9 | 81 → 87 |
| 51026 P2 | 1 | 0 → 0 | 0 → 30 | 46 → 14 | 92 → 97 |
| 51027 P2 | 3 | 2 → 0 | 30 → 90 | 48 → 39 | 65 → 69 |
| Total | 13 | 4 → 1 | 255 → 330 | 224 → 123 | 698 → 767 |

Average the seats on 51026 first. Across six maps, the average
change in five-minute crew deaths was −0.58, median −0.50. Omitting
each map in turn leaves −0.80 to −0.30. Three maps improved,
two were unchanged and one got worse (two-sided sign probability
0.625). Deliveries in this crew rose by 15 at both the mean and
median. The other 13 eligible seats with unchanged orders are
absent from these comparisons of affected people.

At ten minutes six of the [same cutters](results/classic_cutter_inland_delay_people.csv)
had died with the old orders, all to ships. With the new orders
two died, one to a cannon on 51026 and one to a musketeer on
51013. Both delivered before dying. The total delivered went
from 540 to 635. Unlike the five-minute result, the median
change in deliveries was negative (−6.5).

#### What happened beyond the first crew

Across the seven affected towns in ten minutes, ships killed
46 civilians instead of 94. Deaths recorded on wood jobs fell
from 102 to 23, including deaths to land units. Total civilian
deaths fell on all six maps. These changes include later orders
and changes in combat after the first difference.

The towns delivered more wood (16,777 → 17,838). Deliveries
excluding wood fell by 478 in five minutes, then ended up
1,113 higher at ten minutes. Within that gain, food rose 786,
iron rose 670 and stone rose 361. **Gold fell by 704**, including
437 on 51013. Watch whether the town can still staff gold.
The army census went from 257 to 262 but the median change
was −1.5. The raw military exchange improved from −10,970 to
−6,130 and remained negative.

Over the common duration of the [20 eligible pairs](results/classic_cutter_inland_delay.csv),
the towns lost 2,707 civilians instead of 2,824, with 278
instead of 345 killed by ships. The new rule made 146 inland
gather orders instead of 85. It also sent people home 175
times instead of 142. No extra check between normal rescues
ordered a trip home. Later ordinary rescues could still send
them back. No worker received two rescue orders within twelve
seconds, and the largest group was four.

#### Timing and replay checks

In `0129849cf8` the four-second timer after an extra assignment
could run past the deadline for the ordinary rescue. The two
reviews need not be exactly four seconds apart. The
[regression test](../../tools/classic_ai/shore_watch_tests.lua)
puts a job at 232,920 ms with an ordinary rescue due at
236,000. It caught the delay. In `78a61d7713`, keep the earlier
of the two deadlines. The twelve-second limit per worker still
applies.

The 22 games matched their 22 metered repeats on all
256,035 simulation checks, 433,895 commands and game results.
The peaks were 1,600 instructions at initialization, 135,245
in the fast callback and 1,532,452 in strategy. On 51001 and
51008 player one the outer checkout hash differed from the
expected one. Reopened both saved runs, verified success
and checked the actual staged files against the original
games. The only changed gameplay file in each was the intended
militia file. The metered repeats also change the two entry
points for counting instructions.

Nine extra checks would have placed the next review after
the original deadline. They occurred on 51015 player two
and both seats of 51026. Replay those three with the corrected
deadline, both normally and with instruction counting. All
three ordinary game logs matched the original trial byte for
byte. All six runs reproduced the trial's simulation checks,
commands and results. The focused test covers the timing
difference that the actual replay clocks missed.

The seat table uses `a` for the original and `b` for the trial.
`start_ms` marks the first response, `first` the first changed
command and `gap` the clock of the first different simulation
check. The worker table uses milliseconds relative to `first`
for deaths and first deposits.

### Can a fully staffed crew work inland?

In a separate hiring replay, 51013 player two sent three new
citizens to tree 412. Each left a clear exit. The nearest
visible armed ship was 19, 21 and 11 tiles from the tree when
each order was placed. Each nearest ship had eight tiles of
range. Royal battleships killed all three before any delivery.
The town had over 8,000 wood. Its crew at those decisions was
14, 17 and 18 against a target of 15. This suggests a new
case for the shore watch.

Keep the wood stock requirement and the eight extra cutters for
a trip home. When the number of cutters reaches the staffing
target, allow the same inland tree orders. If that fails, do not
call anyone home unless the original eight extra cutters are
present. Keep the ordinary timing for all other decisions.

Use the replay with the earlier inland check as the comparison.
Among the 20 eligible seats, four had a death on a wood job
attributed to a ship with at least 1,250 wood and fewer than
eight extra cutters at the last staffing report. On 51015 P2
only 86 seconds remained. Replay the other three, 51014 P2,
51026 P1 and 51027 P2, through the same stop. Use 51032 P2
from the 43 quiet seats, the one with the same signal through
minute 210 and time for ten minutes of follow-up. Also include
the other two quiet seats with a loss to a ship on wood with
the same stock and clock requirements, 51007 P1 and 51012 P1.
These three originally had no shore response so the earlier
check could not have applied. End ten minutes after the first
qualifying loss in the last three seats. Match the PGO build,
opponent, settings, civilizations and callback repeats used above.

These are selected cases. Look at the first affected crew
through five and ten minutes. Check the time of the original
death and the rest of town too. Keep inactive cases and other
changes. Require the new order to stay on wood and lower
crew deaths on multiple maps before testing wider.

### Staffing threshold results

Keep the eight extra cutters for now. In the [six replays](results/classic_cutter_surplus_panel.csv)
only 51027 P2 changed. Its first 25,525 commands matched.
At 10,432,313 ms two cutters took inland jobs and delivered 51
wood in five minutes instead of 45. Neither version lost one
of [these two](results/classic_cutter_surplus_people.csv) in combat
on the map during the next ten minutes. Both delivered 96 total
in that time. One worker in each version was removed off the
map during the ten minutes. Both are excluded from combat deaths.

The important loss was in a later crew. In the original, one
battleship killed 33556493, 33556628 and 33556647 at 10,488,572 ms.
In the trial all three took inland jobs 20 seconds before that
time. Each delivered 75 wood by the ten-minute mark. All three
were killed by land troops more than 13 minutes after the
original deaths.

| From the first change on 51027 P2 | Five minutes | Ten minutes |
| --- | ---: | ---: |
| Distinct workers sent inland in the trial | 11 | 12 |
| Killed on the map among those IDs, released → trial | 4 → 1 | 5 → 1 |
| Removed off map among those IDs | 0 → 1 | 2 → 1 |
| Wood delivered by those IDs | 150 → 201 | 285 → 471 |
| All citizen deaths on the map | 31 → 31 | 42 → 45 |
| Killed by ships | 16 → 14 | 23 → 27 |
| Other resources delivered by the town | 1,979 → 2,088 | 4,156 → 4,131 |
| Army | 25 → 20 | 29 → 20 |

The [later groups](results/classic_cutter_surplus_later.csv)
are exploratory. Membership depends on the trial. One worker
had already died on the released side by the time the trial
redirected them. Deliveries and deaths use the shared start
above. Over the entire replay the town lost 319 citizens instead
of 354 and 61 to ships instead of 77. One changed map gives
little evidence about the wider effect.

The [trial patch](../../tools/classic_ai/pilots/recovery/staffed_cutters.patch)
includes its tests and applies to `1088815175`. All six games
matched their instrumented repeats on 73,473 checks and 126,703
commands, with no callback failures. The peak strategy step was
1,106,330 instructions. The comparison script initially looked
for three original recordings under the wrong archive prefix.
After correcting the reader, all staged scripts and openings
checked out against the preserved games.
