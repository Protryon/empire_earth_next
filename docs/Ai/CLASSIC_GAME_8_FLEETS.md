# A fishery with two warships in 135 minutes

In the [all-updated Game 8 rematch](CLASSIC_GAME_8_COLUMNS.md#if-the-opponents-also-get-the-escort),
Blue launched a Stone war raft at 28:44 and a Bronze frigate at 78:22.
Those were the only two new warships. At the end Blue had 19,260 wood,
1,169 iron and five gold in stock. Why did the docks remain quiet?

## Count the launches

Match each ship creation against class upgrades by the new ID. A ship
that changes class can appear in both lists. In this run Yellow had 62
battleship creation reports. Of those, 41 were upgrades, leaving **21
new battleships**. Adding the two frigates and two cruisers gives 25
new warships. Blue had requests for ships, sometimes for many more
than the two sought by the maintenance rule.

Log each reviewed ship request during the regular spending report.
Log the hulls in service and the remaining requests separately.
Record Blue alone (`desk`), then all three players (`bills`). Both
reproduced all 9,492 checks and 21,060 commands and samples in the
unmodified rematch. Keep the reports separate from the actual
training receipts. A persistent request can recur in many reports.

* Between minutes 40 and 70, 93 of 99 Blue reviews lacked wood.
* From minute 95 through 135, **76 of 83** were blocked by the iron
  reserve for the next age. The other seven lacked iron outright.
  There were no wood refusals in this interval.
* The available response was plausible. The Bronze Galley costs
  125 wood and 125 iron. In the [game data](../../data/db/dbobjects.csv)
  the galley is the first counter to a Renaissance Galleon. The
  [family table](../../data/db/dbfamily.csv) gives it 380% damage
  against the Galleon and the Galleon 25% against the galley.
  The Galleon still has greater range and substantially more health.

[Control checks](results/classic_pace_escort8_sea_proof.csv) ·
[Requests](results/classic_pace_escort8_sea_requests.csv) ·
[Group and fleet counts](results/classic_pace_escort8_sea_groups.csv) ·
[Ships and upgrades](results/classic_pace_escort8_sea_ships.csv)

## Try a limited release of iron

Start from Prehistoric with the same settings. Keep both opponents
on `281239517c`. Change only Blue. Test one already requested
non-transport combat ship on an idle production line when the
**only reported refusal is reserved iron**. Use the regular payment
and population checks. Require Bronze through Industrial, eight
fishing boats, at least 12 units by the army count and a full
age reserve with at least three minutes still to earn at the
current rates. Include hulls already training against the limit.

* **Single** allows the first ship if the town produces its iron
  price in two minutes.
* **Minute** allows up to three at a time if one minute of iron
  production covers the ship.
* **Refill** (`slack`) allows up to three if every resource used by
  the ship can still reach the next age's cost by the forecast
  deadline. Estimate this from current income, capped at ten minutes.

| Blue | Extra payments | New warships | Dark | Middle | Workers lost | Buildings lost | Land workers | Army | Metal delivered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Normal | 0 | 2 | 97:24 | — | 94 | 70 | 66 | 1 | 18,474 |
| Single | 1 | 4 | 98:03 | 121:24 | 52 | 22 | 116 | 37 | 21,909 |
| Minute | 8 | 10 | 99:40 | 133:49 | 35 | 11 | 135 | 15 | 20,413 |
| Refill | 8 | 10 | 104:18 | 131:10 | 22 | 14 | 133 | 36 | 22,123 |

All four reached Bronze at 72:19. Count all losses from **75 to
135** here, including fishing boats among workers and losses from all
causes. Land workers, army and cumulative metal are at 135. The army
count includes ships. The ship counts cover the full game.

Blue lost 12 boats and 18 citizens to ships in that interval under
the normal rule, three boats and six citizens under Refill. Under
Minute it lost **19 boats** despite launching the same number of
warships as Refill. Both bought three Copper galleys, four Bronze
galleys and a Bronze frigate using reserved iron. The first special
payment came 15 seconds earlier under Minute. Changing a purchase also
changes the opposing fleet, the land war and subsequent draws.

The forecast protected the next age at the time of each purchase.
Actual Dark arrival still slipped 6:54 under Refill. Yellow remained
ahead in every case. Check other maps and distinguish a safe launch
from an improvement in the whole game before changing the budget.

[Special payments](results/classic_pace_escort8_sea_paid.csv) ·
[Age arrivals](results/classic_pace_escort8_sea_ages.csv) ·
[Towns at minute 135](results/classic_pace_escort8_sea_town.csv)

In the towns file `reserve_iron` and `wood` count sampled refusals
from minute 95, and require instrumentation on that seat. The
`boat` and `citizen` fields count Blue losses to ships. The
`building` field counts Blue buildings for which a ship ID was
observed as the last attacker. Those three fields apply to Blue only.

## Nine other fisheries

Screen 144 archived seats for towns with money for a Bronze galley,
at least eight boats, a military count of at least 12 and fewer than
three combat ships. Require at least six qualifying samples from
Bronze through Middle and at least six samples with **zero** ships
from Bronze onward. Ignore samples before minute 45. The two sets
can overlap. Nine seats qualify. Replay from Prehistoric to minute
135 or the common end, with a single policy change in the archived
version for that seat. Use `6c4e5e7d48` for 624xx, `82d0246caf`
for 632xx and `22944dd305` for 640xx.

The first changed command in each affected game pays for the ship.
Compare like intervals from that point in both games. Two Minute
and three Refill pairs reproduced the original game. The two rules
can trigger at different times. Compare each rule with its own
control. Fish is food delivered by fishing boats. Count new combat
hulls separately from conversions. The two columns of maritime
losses count our ships destroyed by the opponent and our boats
lost to enemy combat ships respectively.

| Rule | Horizon | Changed | Special payments | New hulls | Damage by our ships | Warships lost | Boats lost to ships | Fish |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Minute | +20 min | 7 | 27 | 8 → 30 | 1,233 → 18,111 | 4 → 17 | 23 → 29 | 13,300 → 12,720 |
| Refill | +20 min | 6 | 19 | 5 → 23 | 6,467 → 24,619 | 5 → 14 | 19 → 17 | 11,620 → 12,240 |
| Minute | End | 7 | 39 | 34 → 71 | 61,153 → 124,760 | 21 → 51 | 68 → 73 | 34,417 → 30,881 |
| Refill | End | 6 | 31 | 29 → 51 | 54,941 → 102,297 | 18 → 44 | 64 → 45 | 25,717 → 27,104 |

Show town changes as totals with paired medians. Resources used
subtract the entire change in stock from deposits. The adjusted
exchange uses those flows for each side. In the town and fleet files
`minutes=300` denotes the end of the pair.

| Rule | Horizon | Own citizen deaths | Workers | Army | Resources used | Military exchange | Adjusted |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Minute | +20 min | −44 (−10) | +61 (+6) | +34 (−1) | +7,476 (+984) | +8,220 (+615) | +9,760 (+1,045) |
| Refill | +20 min | −13 (−5) | −16 (−0.5) | −62 (+2.5) | +10,026 (+1,864) | −2,805 (+703) | +4,553 (+686) |
| Minute | End | +113 (−5) | −28 (+6) | −59 (+22) | −8,592 (+710) | +7,845 (+1,145) | +862 (−2,287) |
| Refill | End | −57 (−10.5) | −29 (+5) | −145 (−21.5) | −12,353 (−1,698) | −190 (−418) | −3,494 (−2,469) |

One town accounts for 191 extra citizen deaths under Minute (62419)
and another for 114 under Refill (62401). Refill lost 57 soldiers on
the army count in 62430 and 54 in 63208. The military shortfall
therefore merits a separate check even if we set the worst civilian
loss aside. Keep testing how the ships are used.

[Replays](results/classic_pace_coast_pairs.csv) ·
[Ships and fish](results/classic_pace_coast_fleet.csv) ·
[Costs and military outcomes](results/classic_pace_coast_cities.csv)

## Give small patrols a job

After the existing fishing raid and remembered enemy checks, a
group can be sent to a random point at sea. When the group has up
to three surface ships, try replacing a distant patrol point with
the position of a boat in the densest local cluster. Require at
least eight boats in total and four within ten tiles of that boat
on the same water. Break ties by proximity to the group. Keep the
original point if it is within the guard radius. This experiment
covers normal continental games from Bronze through Industrial.

Repeat the Game 8 trials with a patrol. At 86:41 the first patrol
has three ships. Its original destination is on the far side of the
sea. Refill sends the group to (64,129) instead of (145,72).
Minute sends it to (56,120) instead of (134,65). Under the normal
budget no patrol changed. All 9,492 checks and 21,060 records match.

| Rule with patrol | Special payments | New warships | Dark | Middle | Boat / citizen deaths to ships | All workers lost | Buildings lost | Land workers | Army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Normal | 0 | 2 | 97:24 | — | 12 / 18 | 94 | 70 | 66 | 1 |
| Minute | 3 | 5 | 99:40 | 127:57 | 8 / 11 | 47 | 22 | 116 | 45 |
| Refill | 3 | 5 | 99:40 | — | 3 / 2 | 31 | 23 | 121 | 42 |

As above, count losses from minute 75 through 135. Both spending
rules used five fewer exceptional payments. Under Refill, only two
citizens died to ships but the town lost more buildings and had yet
to reach Middle. Other sources of pressure changed as well.

[Control checks](results/classic_pace_patrol_proof.csv) ·
[Fleet reviews](results/classic_pace_patrol_groups.csv) ·
[Requests](results/classic_pace_patrol_requests.csv) ·
[Payments](results/classic_pace_patrol_paid.csv) ·
[Ships](results/classic_pace_patrol_ships.csv) ·
[Epochs](results/classic_pace_patrol_ages.csv) ·
[Towns](results/classic_pace_patrol_town.csv)

### Smaller fleets and an extra minute of savings

Two further replays of Blue use Refill and the patrol. Limiting
the early payments to **two** ships at once protected most fishing
boats but cost 28 more workers overall than three. Requiring that
the ship's resources be back a minute **before** the forecast
deadline still left Blue in Bronze until 108:09. In a replay a
stricter condition can result in more purchases later. Neither
alternative clearly improved on the original combination.

| Rule | Special payments | New warships | Dark | Middle | Boats / citizens lost to ships | All workers lost | Buildings lost | Land workers | Army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Two | 2 | 4 | 99:31 | — | 1 / 1 | 59 | 19 | 97 | 33 |
| Extra minute | 6 | 8 | 108:09 | 133:40 | 19 / 10 | 34 | 9 | 132 | 42 |

[Checks](results/classic_pace_spare_proof.csv) ·
[Groups](results/classic_pace_spare_groups.csv) ·
[Requests](results/classic_pace_spare_requests.csv) ·
[Payments](results/classic_pace_spare_paid.csv) ·
[Ships](results/classic_pace_spare_ships.csv) ·
[Epochs](results/classic_pace_spare_ages.csv) ·
[Towns](results/classic_pace_spare_town.csv)

## Nine fisheries with a patrol

Repeat each of the nine historical starts with three different
budgets. First compare the patrol with the previous movement on
**the same budget**, from the first changed command. Count losses
to enemy warships using the final blow. Hulls lost include our
combat ships destroyed by the opponent.

| Budget | Changed | New warships | Hulls lost | Boats lost to ships | Citizens lost to ships | Fish delivered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Normal | 6 | 27 → 11 | 19 → 10 | 51 → 53 | 34 → 42 | 16,237 → 13,613 |
| Refill | 7 | 44 → 22 | 45 → 22 | 47 → 42 | 41 → 31 | 25,884 → 27,006 |
| Minute | 7 | 58 → 48 | 51 → 44 | 60 → 49 | 50 → 20 | 27,041 → 26,700 |

The patrol on its own lost more boats even though fewer friendly
warships died. With Refill it cut warship losses by 23, but it
also reduced ship damage to enemies from 107,506 to 67,698.
A patrol can keep ships alive simply by fighting less.

[Replay checks](results/classic_pace_order_pairs.csv) ·
[Same budget and different routes](results/classic_pace_order_fleet.csv) ·
[Town effects](results/classic_pace_order_cities.csv)

### Compare the whole policy with the original

Restart the comparison at the first change from **normal budget and
movement**. For each changed seat this was a patrol or an iron
payment. The two sets of controls therefore have different start
times. The pilots use a large distance penalty for a smaller cluster.
In the default, ties between equally dense clusters use distance
directly, even on a very large map.

| Policy | Time | Changed | Extra payments | New warships | Hulls lost | Boats lost to ships | Citizens lost to ships | Fish delivered |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Refill and patrol | +20 min | 7 | 13 | 8 → 22 | 7 → 14 | 25 → 15 | 17 → 5 | 12,460 → 12,791 |
| Minute and patrol | +20 min | 8 | 22 | 9 → 24 | 5 → 13 | 29 → 26 | 20 → 6 | 13,940 → 13,280 |
| Refill and patrol | End | 7 | 18 | 32 → 32 | 21 → 24 | 70 → 46 | 64 → 32 | 28,377 → 30,886 |
| Minute and patrol | End | 8 | 39 | 35 → 62 | 22 → 45 | 74 → 68 | 49 → 22 | 34,937 → 31,300 |

Total differences with median within-seat differences in parentheses.

| Policy | Time | Own citizen deaths | Workers | Army | Resources used | Military exchange | Adjusted |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Refill and patrol | +20 min | −10 (0) | −16 (−3) | −12 (+2) | +6,773 (+990) | +3,960 (−150) | +3,101 (−147) |
| Minute and patrol | +20 min | −20 (−0.5) | +36 (+1) | +2 (+0.5) | +7,797 (+418) | +5,365 (+1,660) | +6,642 (+2,197) |
| Refill and patrol | End | −176 (−30) | +25 (+4) | −64 (0) | −20,600 (−2,943) | +12,880 (+1,305) | +12,171 (+2,457) |
| Minute and patrol | End | +37 (−8.5) | −76 (+4.5) | −157 (−5.5) | −16,009 (−1,522) | +10,475 (+2,725) | +10,593 (+1,654) |

**Default in `298c5a6e8b`.** Use Refill and the patrol together in
the Standard land economy. At the common end, six of the seven
changed seats lost fewer boats to ships. The towns put more hulls
in the water early and delivered 2,509 extra fish without increasing
the total number of combat hulls built. These selected seats test
the purpose of the change. They cannot establish a win rate.

[Purchasing](../../data/ai/classic_lua/purchasing.lua) handles payment.
[Army movement](../../data/ai/classic_lua/army.lua) can redirect a
random patrol to a fishing cluster when its assigned point would
miss the cluster by more than 12 tiles. Keep enemy fisheries,
other attack orders, submarines and space missions separate.
[Regression tests](../../tools/classic_ai/fishery_cover_tests.lua)
check the producer, active and paid queues, population allowance,
income, sea and target.

### What happened to the missing land army?

Across seven Refill pairs, receipts rose by 1,132. Of that change,
wood rose by 12,862 and food fell by 15,243. The towns spent 12,075
less food, in part because they hired 157 fewer citizens while
losing 176 fewer. Metal delivered rose by 757 but spending on gold
and iron fell by 7,074.

On 63208 seat two the army fell from 104 to 38 at minute 135, enough
to account for the total gap. Both had reached Renaissance. In the
trial, the town paid for one unit in the last ten minutes. The final
purchase review deferred 34 orders on reserved iron. The town had
2,062 gold, 1,858 iron and 35,032 food. Check whether the metal that
will be replenished first can pay for troops on idle production
lines while the town is saving. Keep measuring time to the next age.

[Control checks](results/classic_pace_combined_check.csv) ·
[Payments and movement](results/classic_pace_combined_notes.csv) ·
[Ships](results/classic_pace_combined_fleet.csv) ·
[Towns](results/classic_pace_combined_cities.csv) ·
[Allocation and spending under Refill](results/classic_pace_combined_ledger.csv)

## A raider inside the Stone fishery

`37c00e4e82` lets the first war raft defend working boats even when
the land guard has fewer than eight soldiers or the town is under
attack. Keep the ordinary opening rules unless a visible armed ship
can damage a fishing boat within twelve tiles on the same sea.
Require at least four boats, an available dock and no existing or
paid ship. Emergency purchases keep their turn. When the town is
already advancing to Copper, pay for a ready defender but do not
start saving for one that is about to go obsolete.

### What changed in the games

Select ten seats where ships killed at least twenty boats in the
first ninety minutes of the [earlier archer comparison](CLASSIC_RELEASE_ARCHERS.md).
Replay both `8b98ac7243` and `37c00e4e82` against the original
`82d0246caf` opponent. The original selection predates both policies.
Use the same paired Prehistoric settings and score each pair through
its last shared sample. Eight pairs retained every command and sample
through the comparison, including one where the new path paid for
the same ship on the same turn.

| Changed seat | Sample | Boat deaths to ships | Boats left | Land workers | Food deposited | Final loss time |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64021 first | 90 min | 21 → 6 | 1 → 10 | 3 → 33 | 13,199 → 17,294 | 92:46 → 101:48 |
| 64022 first | 88 min | 35 → 6 | 0 → 8 | 2 → 47 | 7,976 → 12,051 | 88:12 → 102:36 |

Only **64022** shows the defender itself stopping the raid.
The town paid at 39:10 with three soldiers and twelve boats. The
raft launched at 40:22 and sank the raider at 41:45. An enemy
tower sank the raft at 47:35. On **64021**, a tower killed the
raider at 39:41, nearly eleven minutes before the defending ship
launched. Earlier saving changed the orders. Copper also came
4:49 later. Do not attribute that whole recovery to naval combat.

Across the two changed seats from the first different order,
land citizen deaths fell by 27, metal deliveries rose by 2,826 and
spending rose by 16,666. Military exchange improved by 125 raw,
1,933 relative to income and 2,182 relative to spending. Both
still ended with a badly depleted army and both eventually lost.
Across all ten pairs the median change in each of those measures
was zero. Treat this as a response to an observed raid. The test
does not estimate a general win rate.

[Replay checks](results/classic_pace_raft_check.csv) ·
[Boats and towns](results/classic_pace_raft_fishery.csv) ·
[Changes over time](results/classic_pace_raft_changes.csv) ·
[Final results and raider deaths](results/classic_pace_raft_end.csv) ·
[Purchase checks](../../tools/classic_ai/fishery_tests.lua)

## Check the water at the destination

A shore gatherer's last position can pass the old eight-tile check
while the water beside it is already inside a tower's range. The
[fleet](../../data/ai/classic_lua/sea.lua) now checks the actual
approach to a remembered gathering spot or dock. Reuse the
[landing check](../../data/ai/classic_lua/coast.lua) against the
lead ship. The calculation uses hostile armed buildings in memory,
whether they can damage this hull, their base range and three extra
tiles for hulls, footprints and range upgrades. Keep looking for
another destination when the closest one is covered. A ship already
fighting continues to fight. This check says nothing about the
intervening path or a submarine formation's own patrol orders.

### Six late games

Select six ship-heavy seats with tower losses from 653xx and 654xx.
Replay `8b98ac7243` with and without the destination check on the
same PGO build, keeping the opponent and seat fixed. The merged rule
in `d4150bb4d9` shares its helper with the newer island tactics.
These are selected cases. None of the first six rejected destinations
came from a submarine as lead ship.

| Measure | Previous | Check destination |
| --- | ---: | ---: |
| Won before 300 minutes | 2 | 3 |
| Still playing at 300 | 4 | 3 |
| Warship orders | 414 | 364 |
| Warships lost to a tower or fortress | 154 | 149 |
| Submarines among those losses | 30 | 50 |
| Enemy fishing boats killed by ships | 263 | 265 |

Count orders and losses through each pair's shorter game. Two open
games became wins (65314 and 65304), one win became unfinished
(65408), and one win came six minutes later (65402). In the first
ten minutes after the first changed order, total military exchange
improved by 11,410, a median of 2,890 per seat. Adjusting for income
gives +9,941 and a median of +2,083. Through the shared end the
medians were +6,760 and +5,737. But the median army was 20 smaller
and submarine losses to towers increased. Do not read the exchange
gain as proof of safer navigation for every ship.

On 65314 a different formation, submarine group 85, had a patrol
destination at (23,46). It passed (79,90) and lost a Nautilus at
(64,103) to a tower five tiles away while moving to that destination.
A safe endpoint alone cannot fix this.

[Replay checks](results/classic_pace_shoreguns_checks.csv) ·
[Orders and losses](results/classic_pace_shoreguns_fleet.csv) ·
[Matched windows](results/classic_pace_shoreguns_effects.csv) ·
[Approach tests](../../tools/classic_ai/fleet_approach_tests.lua)

## Submarine patrols past towers

The destination check left a separate problem. A submarine group
can choose a random patrol or a known ship across the bay. It gave
the full destination to the engine even with enemy towers in between.
From `860e5e41f8`, Classic asks for water waypoints when a remembered
battery can hurt the lead submarine. This uses the existing danger
map and its 30-second route refresh, with avoidance weight 12.
Ship targets, formation size and torpedo orders are unchanged.
The ordinary destination still works if no waypoint is returned.
A route can still come under fire. The playtest log records
`sea.route` on the initial search with waypoints.

### Check on the same six maps

Use the six destination replays as controls. Add the patrol change
alone on the same PGO runner, same seat and opponent. On the first
four seats the experiment logged each detour. The released trace
logs only the first search. The other two seats used the final
logging rule and both had identical commands to their controls.
Here the endpoint is the earlier finish of each **new** pair, so
a previously truncated game can contribute more orders.

| Through each paired endpoint | Destination check | Also route submarines |
| --- | ---: | ---: |
| Won / lost / still playing at 300 | 3 / 0 / 3 | 3 / 0 / 3 |
| Warships ordered | 367 | 423 |
| Submarines ordered | 62 | 88 |
| Military hulls lost to enemy fire | 314 | 288 |
| Submarines among those losses | 55 | 18 |
| Military hulls lost to towers or fortresses | 149 | 128 |
| Submarines among those losses | 50 | 6 |
| Enemy fishing boats killed by submarines | 40 | 104 |

All four affected seats lost fewer submarines to shore defenses.
Across those four games, ten minutes after the first different
command, military exchange fell by 1,650, or 3,283 adjusted for
income. Through the paired end it improved by 32,350, median
8,395, or 36,115 adjusted, median 5,029. Adjusted exchange
improved in all four. Extra spending was 45,971 against 27,862
in additional deposits. One win came about seven minutes later.
The decision rests on navigation and submarine survival. These
ship-heavy games were selected for losses.

[Replay checks](results/classic_pace_submarine_route_checks.csv) ·
[Ships](results/classic_pace_submarine_route_fleet.csv) ·
[Effects](results/classic_pace_submarine_route_effects.csv) ·
[Orders test](../../tools/classic_ai/fishery_cover_tests.lua)

### Isolate the original 65314 loss

Both arms above had already won 65314 before submarine group 85
appeared in the original. To reproduce it, replay `8b98ac7243`
against `cccb322ebd` with only the shared battery helper and
submarine routing. Group 85 took a different path on its very
first order at 12,571,010 ms, via (74,30) on the way to (10,59).
This is earlier than the patrol on which the original loss occurred.

Both games ran to 300 minutes. Enemy fire killed 38 submarines
before and 25 after. Towers accounted for 38 and 20. The fleet
ordered 46 submarines before and 32 after. Submarines sank 12
fishing boats before and 16 after. Total exchange improved by
4,680 at 20 minutes after the change, then finished 1,080 worse
with ten more citizen deaths. Other hull losses to towers rose.
The next question is how to keep a ship that acquires a target
in mid-patrol from chasing it under a gun.

[First change](results/classic_pace_submarine_route_alone_checks.csv) ·
[Ships](results/classic_pace_submarine_route_alone_fleet.csv) ·
[Effects](results/classic_pace_submarine_route_alone_effects.csv)

## Count a raft even when nobody requested a scout

The Stone fishery can pay for a war raft before a scout request
exists. That purchase already debited the player's stock. The
resource manager missed the corresponding demand for replacement
wood and iron. A normal request adds its listed cost when queued.

`1a8034e23d` shares the receipt for an immediate purchase with the
landing fleet. Consume a matching request if there is one. Otherwise
add its listed cost exactly once, after successful training. A refused
order changes neither record. The stock price still includes the
player's discounts. The `raft.train` log now includes `requested`
in `89c43013e1` so a playtest can distinguish these paths.

Repeat the opening through minute 42 on `5f57809f3a` with the same
opponent as the [food comparison](CLASSIC_OPENING_CREW.md). Change
only purchasing for the selected player.

| Map and seat | Order time in ms | Requested | First following needs sample, wood | Iron |
| --- | ---: | ---: | ---: | ---: |
| 65905 second | 1,477,724 | 0 | 1,795 → 1,920 | 2,060 → 2,185 |
| 65901 first | 1,607,229 | 1 | 2,205 → 2,205 | 2,143 → 2,143 |

The unrequested raft now accounts for 125 wood and 125 iron. Each
comparison matched all 2,957 simulation checks. Commands and samples
also matched across 2,149 records in the first case and 1,924 in
the second. The correction concerns the unmet needs reported to the
planner. Neither replay demonstrates a change in playing strength.

[Purchase tests](../../tools/classic_ai/fishery_tests.lua) include
a discounted price, a refused order, a repeat call and a request
already recorded in the ledger.
