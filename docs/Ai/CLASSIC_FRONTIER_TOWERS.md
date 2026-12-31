# A tower for an exposed gold mine or an empty iron mine

## Decision registered before the next 24 maps

Compare the two decisions together on fresh maps 58601–58624.
Keep the worker relief and siege screen defaults on both sides.
Use `e01b328c62` as the reference and `e8db391f8c` as the trial.
Only the purchase planner changes during the game.

1. From Copper the construction pass can consider a known vacant
   iron or gold mine that lacks a guard. Prefer the scarcer resource
   with less than 1,500 in store. The ordinary work and safety checks
   still apply. The mine must have been discovered, be reachable
   and clear of known enemy influence, recent danger and tower fire.
   A tower can go ahead of workers. A proposed tower opens no jobs.
2. In Copper, once four towers are finished, allow an idle construction
   pass to pay for this tower without holding the price of a second
   tower in reserve. Keep the normal price and budget checks. Drop the
   proposal when home is under attack, a guard is queued or unfinished,
   or the other construction work used the pass. Additional cover
   through this idle pass still requires the reserve.
3. A routine Copper tower with no assigned site can also cover an
   exposed working mine first. Keep the first tower for an unprotected
   crew and any gate order ahead of the second tower. Consider a second
   when three or more workers use a mine on the approach to an enemy
   town or near repeated losses. Require the four existing towers and
   no home alert. Try a vacant deposit next. A stalled site or missing
   builder leaves the ordinary local placement available.

Run Standard Prehistoric Classic on Small Continental maps on Medium
difficulty. Alternate High and Low resources in balanced blocks.
Use a reference mirror on each map, then replace each seat separately
and play to a result or 300 minutes. Keep all seats and count how many
changed. Attribute the first difference to a location and a paid order.
Check the builder, completion and first crew at that deposit. Compare
assignments, first delivery, credited metal and nearby worker losses.
Check the rival at the same deposit and other mines that lost coverage.

Use minutes 75, 90 and 120 when both games last that long. Watch for
later Bronze, a weaker army or a gain from stockpiling wood. Report
workers, citizen deaths, metal, deposits less stock growth, military
exchange and exchange adjusted for usable income at the common finish.
Score outcomes at minutes 150, 210 and 300 with wins worth one,
losses minus one and unfinished games zero. Average both seats within
each map before reporting mean, median, uncertainty and sensitivity
to single maps. The first question is whether a working mine stays
productive while the town takes more ground. Inspect the losses even
if one outlier changes the sign of a late result.

## How the choices changed

The [first screen](results/classic_pace_frontier_pilot.csv) used
seven starts from four maps in the earlier 57901–57924 series.
In each, an unguarded deposit had appeared on the player's supply
report after Copper and before Bronze. Neither side had assigned a
worker at that point. These were selected opportunities. We replayed
the games from Prehistoric for 120 minutes. The [control
replays](results/classic_pace_frontier_replay.csv) matched the
original simulation ticks, orders and player samples. We ran a
second control and the final version with worker relief and the
siege screen enabled, on the same seven starts.

The table shows changes per start against the corresponding
control. Count all seven starts each time. Every median is zero.
Metal is iron plus gold. Spending is deposits less growth in stores.
The last two columns give the difference in resources lost by
the opposing armies and the same comparison adjusted for income,
discounting wood left in storage.

| Change | Starts affected | Metal | Civilian deaths | Workers | Troops | Spending | Exchange | Adjusted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Reserve two tower prices for an idle pass | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Use a routine tower for a vacant mine | 1 | −74 | +3.0 | +0.6 | +1.9 | −747 | −823 | −982 |
| Give a working mine priority on that order | 1 | +125 | +0.4 | +2.1 | +2.4 | +363 | −55 | +76 |
| Spend one tower price at a vacant mine on an idle pass | 3 | +175 | −0.7 | +4.3 | +1.1 | +452 | −1,070 | −1,025 |
| Also protect a working mine first on the idle pass | 3 | −149 | −5.1 | +6.1 | +14.3 | −1,546 | −895 | −962 |
| Working mine on routine orders, vacant on idle orders | 3 | +556 | −3.0 | +6.0 | +2.0 | +1,355 | −21 | +154 |
| Final version on the newer control | 3 | +449 | +7.3 | +4.4 | −2.9 | +3,461 | +105 | +1,282 |

The [first orders](results/classic_pace_frontier_orders.csv)
explain why both uses matter. On 57914 P2 a routine tower for
iron 118 gained 703 iron there, while gold 51 lost 1,121 gold.
Putting the same order on the working gold mine first gained 874
iron at 118 and lost 399 gold at 51 instead. The player delivered
873 more metal across all deposits. On the opposite side of the
same map the combined policy produced 1,329 iron from a previously
unused mine while [enemy deliveries](results/classic_pace_frontier_sites.csv)
there fell from 2,840 to 540. Eight local miners died. The player
lost 32 fewer citizens in total.

## Repeat on the playtest build

All three [new towers](results/classic_pace_frontier_guards.csv)
finished within 184 seconds of their order and fired at least four
times. Check the foundation and its successor after any upgrade.
A vacancy is only useful if workers deliver resources. Across the
three [affected locations](results/classic_pace_frontier_deposits.csv)
the first 40 minutes yielded 3,908 metal instead of 1,316 for us
and 482 instead of 1,572 for the opponent. The local death toll
went from zero to seven. At minute 120 those totals were 6,112
against 2,627 for us, 1,622 against 2,655 for the opponent, and
seven deaths against six. Each death counted here happened within
eight tiles of the mine. The report counts a crew as active at
three workers and protected when reported under tower cover.

One start explains the rise in [civilian deaths](results/classic_pace_frontier_jobs.csv).
On 57914 P1 they rose by 55, including 38 additional farm deaths.
The other changes were +11 and −15. The extra farm deaths occurred
in a game that delivered 7,036 more food. Count both results.
The new comparison also revealed a separate loss of orders when
a tower upgraded at a mine under attack.

## Trying to get there in Stone

We also tested earlier activation of a visible deposit within 40
tiles of town, outside the current building claim. We retained
the ordinary checks for danger and blocked it during a home alarm.
There were nine [60-minute starts](results/classic_pace_frontier_early.csv).
Collecting the reports earlier had no effect on the controls.
Only two starts changed with the rule. They lost 51 and 14 workers
relative to the control and delivered 1,858 and 962 less metal.
On 57903 P1, 14 of the 15 additional deaths were miners. Keep
the current Stone restriction while investigating safe routes
and local cover. This remains a separate test from the Copper
tower comparison.

## Keeping a guard at its post through an upgrade

A town's key is the lowest building ID in the cluster. An upgrade
can retire that ID while leaving the very same buildings in place.
The aid manager would consider the old assignment lost. It could
request a new defense group for that post while sending the existing
one away. This also happened at a site with a tower and a town center.

In `d7f68dfbf9` the manager follows a building replacement to its
actual cluster, including any other buildings that joined it.
It carries the existing assignment, its review schedule and its
groups across the change. If the destination already has an
assignment the two groups share it. An unrelated nearby building
cannot inherit it. Destruction and abandoned foundations still
release their guards. [Tests](../../tools/classic_ai/aid_tests.lua)
cover replacement, merging, repeated reports and loss of the site.

The [replay of 57914 P1](results/classic_pace_frontier_detour.csv)
with early Copper towers provides a concrete example. All 5,313
tick records, 5,046 orders and 302 player samples before the
upgrade at 75:28 matched. The old version opened two new counter
groups and changed training two seconds later. At 76:59 an alarm
at home then pulled eighteen soldiers off the iron mine. The
group received three accepted move commands. Forty-two seconds
after leaving, it was assigned to the same mine again.

With the fix the soldiers kept their orders. The last group
report before minute 83 found 17 defenders instead of nine.
Both groups were wiped out by 85:17. The tower lasted ten
seconds longer, the town center 189 seconds longer. Deliveries
from minute 75 to 120 at this mine rose from 551 to 608 and
enemy deliveries fell from 1,622 to 1,520. Six workers died
near the mine in both runs. This example isolates the invalid
reassignment. The change in recruitment prevents attributing
every difference after the upgrade to movement alone.

### Which games changed

We isolated the guard fix both on the playtest build and on the
additional Copper tower trial. [Every recorded tick, command and
player sample](results/classic_pace_post_prefix.csv) matched up
to the first [handover](results/classic_pace_post_changes.csv)
or the last complete second on starts without a handover.

On the playtest rules only 57921 P1 changed. The same site saw
two upgrades. The number of workers at minute 120 rose by eight,
the army fell by three and the military exchange improved by
6,460. The town lost seven citizens and six completed buildings
after the first order changed, against 15 citizens and 20
buildings in the control. This was also one of the three changed
starts with the additional towers. Count this example only once.

Across those three [affected starts](results/classic_pace_post_windows.csv),
in the first 20 minutes after the first different command,
military deaths fell from 174 to 151, civilian combat deaths
from 39 to 36 and completed structures lost from 23 to 12.
The original version paid for 238 units from its four kinds
of land military building, the fix for 209. At minute 120 the
[seven starts](results/classic_pace_post_pairs.csv) averaged
3.4 fewer civilian deaths, 310 more metal, 1,243 less spending
and 1,294 better military exchange. All median differences were
zero. These starts show how obsolete assignments affected orders.
They give little evidence about winning other maps. Ship the
assignment fix separately so it works with either tower policy.
