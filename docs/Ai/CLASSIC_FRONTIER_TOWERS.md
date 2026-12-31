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

## The two kinds of order on 58601–58624

All [72 games](results/classic_pace_frontier_check_games.csv) finished or
reached the cap. Six of the 48 [seat comparisons](results/classic_pace_frontier_check_effects.csv)
changed an order. The [first difference](results/classic_pace_frontier_check_orders.csv)
was always a tower. Five moved a routine order to a working deposit that
already had one guard. The sixth took a vacant iron site. All six towers
[cost 175 stone](results/classic_pace_frontier_check_prices.csv), finished
in 107–211 seconds and together recorded 130 hits, including hits by the
replacement IDs after upgrades. Bronze finished 7–83 seconds earlier
on these six seats.

Within 20 minutes of the order, reports of at least three workers and
two guards at the [chosen site](results/classic_pace_frontier_check_sites.csv)
rose from 82 to 175. At [all other mines](results/classic_pace_frontier_check_other.csv)
that count fell from 697 to 580. Reports of a working crew with at
least one guard rose from 195 to 213 at these six sites and fell from
1,221 to 1,220 elsewhere. In this table `selected=1` means the deposit
of the first different order. Each report counts a staffed location
at an observation, so the same workers can appear many times.

Totals below are from [mine deliveries](results/classic_pace_frontier_check_area.csv)
at the six selected sites after the first difference. They pair
reported work orders with deposits from the same worker. Loads
without a known source cannot be allocated to a mine. Near losses
count citizen combat deaths within eight tiles, whatever their job.

| Through | Own credited metal | Rival credited metal | Near losses |
| --- | ---: | ---: | ---: |
| Next 20 minutes | 4,769 → 5,035 | 0 → 0 | 0 → 8 |
| Next 40 minutes | 9,006 → 10,393 | 721 → 0 | 34 → 24 |
| Game minute 120 | 13,604 → 15,481 | 1,598 → 0 | 39 → 40 |
| Common finish | 40,584 → 38,884 | 10,542 → 1,232 | 50 → 142 |

Across the six towns the [minute 90 window](results/classic_pace_frontier_check_windows.csv)
had 537 more metal and 18 more civilian losses. At 120 there were
3,527 more metal, 82 more land workers, 12 more troops, 117 fewer
civilian losses and 8,639 more resources used. The sum of age indices
fell by two and military exchange fell 7,285. These windows use the
last common town samples before the order and cutoff. Markers with
`m` are game minutes. Bare numbers are minutes after the change.

| Minute | Wins | Losses | Open | Better / tied / worse maps |
| ---: | ---: | ---: | ---: | ---: |
| 150 | 6 | 6 | 36 | 1 / 22 / 1 |
| 210 | 12 | 11 | 25 | 1 / 23 / 0 |
| 300 | 21 | 20 | 7 | 1 / 22 / 1 |

At 300 the [mean outcome difference](results/classic_pace_frontier_check_outcomes.csv)
was +0.021 with a 95% interval of −0.063 to +0.125 and median zero.
Omitting one map at a time gave −0.022 to +0.043. Both seats on
58609 changed from an open game to a win. On 58618 P2 a win became
an open game. No other result changed.

At the common finish, across [all 24 maps](results/classic_pace_frontier_check_summary.csv),
mean workers including boats rose 2.5, army size rose 0.3, civilian
combat deaths rose 0.4, metal rose 62 and resources used rose 1,032.
Stored wood fell 194. Military exchange fell 229 while exchange
adjusted for usable income rose 158. The medians were all zero.

## After fixing guard assignments

[Repeat the same six starts](results/classic_pace_frontier_check_repeat.csv)
with the guard assignment fix in both versions, leaving the opponent
at `e01b328c62`. Compare `762aeef39a` with `675c534a40` for the
combined policy. Then compare `03e2403af2` with the same control,
permitting an early claim on a vacant mine and retaining the previous
priority for second towers. The table variants are `combined` for
the original test, `guard_fix` for the integrated repeat and
`vacant` for the single rule. The six starts were selected by the
first comparison. They cannot estimate frequency or a win rate.

* On 58608 P1 the integrated trial moved the tower from (80,45)
  to the gold at (67,48). It hit six times and fell at 87:10.
  Ten minutes after the order the trial still had 31 troops to
  13 in the control. After 40 minutes it had one to 45. By then
  155 citizens had died in the trial and 39 in the control since
  the order. Both sides eventually lost their separate games.
  The difference at their common cutoff was 246 extra citizen
  deaths, after the original comparison showed 163 fewer. The
  original town tower recorded no hits in the integrated control.
  There is no direct evidence that moving that tower caused the collapse.
* On 58618 P2 the second guard went to gold 46. Iron 114 appeared
  much later. By minute 120 that iron deposit had returned 2,033
  less and there had been no citizen deaths close to the displaced
  town order. By the shared finish deaths near gold rose from six
  to 99. A [scouting test](CLASSIC_SCOUT_METAL.md) follows that
  separate vulnerability.
* After the assignment fix the combined rule on the six starts
  lost 5,729 metal and 114 troops by minute 120 and suffered
  196 more civilian deaths. At the common finish resource use
  was down 7,155 on average. The claim at 58609 P2 still worked.

### Claim the empty mine first

On 58609 both seats can reach the same iron, deposit 101 at (41,85).
In separate replays either player could build at (39,83) first
and keep the opponent off it. The other four starts reproduced
every [recorded tick, command and sample](results/classic_pace_frontier_check_prefix.csv)
through the end. The two changed starts matched up to the tower order.

| Seat | First order | First crew of three | First credited iron | Iron at that mine through minute 120 | Rival iron there through minute 120 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 62:28 | 94:00 → 66:01 | 98:01 → 69:40 | 1,538 → 3,325 | 0 → 0 |
| 2 | 69:07 | None → 73:01 | None → 87:30 | 0 → 1,330 | 1,538 → 0 |

Both claims used one worker and 175 stone. Bronze arrived 21 and
13 seconds earlier. In the second game the rival's credited iron
at this mine went from 11,893 to zero by the paired finish and
the trial took 10,241. The open game became a win at 249:51.
In the first, both timed out. The first player had 65 fewer troops
and 7,760 worse military exchange at the end despite more metal.
Across both seats the earlier claims added 3,648 metal by minute
120 while costing 23 more civilian losses, five close to the mine.
Treat this as evidence of taking land, with a separate question
about defending the income.

Keep the earlier claim. Keep routine town defense and the previous
priority for a second tower. An unprotected crew or gate still
comes first. For a routine tower the claim requires four finished
guards and a quiet home. In an idle pass keep the two-price reserve
unless a Copper town already has four guards and can afford one tower.
A stalled placement with no suitable worker leaves the town order
available. No jobs open from the proposal alone.

### Independent check on 59001–59024

Use the same 72-game design with the assignment fix on both sides,
`9ce63cb1f4` as the reference and `03e2403af2` for the vacant mine.
Freeze the opponent at the reference. Identify changes out of all
48 seats. Check whether crews arrive, how much of the contested
mine each side uses, losses near both the mine and the original
site and the paired ages, army, income and exchange at minutes
75, 90 and 120 and the common finish. Report map-level means,
medians and leave-one-map results at 150, 210 and 300 minutes.

### More opportunities on previously studied maps

Keep seven starts from 57908, 57914, 57919 and 57921 separate
from the fresh panel. Use both seats on the first three maps and
P1 on the last. Compare `675c534a40` and `0a7198ab75` against
`e14da131e0` with the same reference runner in each pair through
minute 120. Only the vacant claim differs in the two script sets.
All games remained open. Only three starts changed, each at iron
118 on its own map. Count deposits credited to that site from the
first changed order through the cutoff. For local losses count
citizens killed by the opponent within eight tiles in the same
window. The two seats on 57914 play separate games.

| Start | Own iron there | Opponent's iron there | Own civilian deaths nearby | Own civilian deaths across the map, change |
| --- | ---: | ---: | ---: | ---: |
| 57914 P1 | 0 → 741 | 2,655 → 1,520 | 0 → 7 | +40 |
| 57914 P2 | 2,507 → 3,211 | 0 → 0 | 0 → 0 | +4 |
| 57919 P2 | 120 → 2,578 | 0 → 0 | 6 → 0 | −16 |

The new tower on 57914 P1 was destroyed at 86:35. That seat
finished with 27 fewer troops, even though exchange improved
by 2,330. The large civilian loss was mostly elsewhere. Watch
for pressure on the original defenses after committing to a
contested site. Across the seven starts mean metal rose 459,
resources used rose 1,661 and military exchange rose 1,375.
Mean civilian deaths also rose four. Each median was zero.

See the [mine deliveries](results/classic_pace_claim_follow_sites.csv),
[tower orders](results/classic_pace_claim_follow_guards.csv),
[civilian losses](results/classic_pace_claim_follow_deaths.csv) and
[seat results](results/classic_pace_claim_follow_seats.csv).

### Results on the 24 new maps

Both players used the ordinary Classic permissions. The earlier
claim changed just two of the 48 seats. Each tower cost 175
stone, took roughly three minutes to build and covered every
sample with three or more assigned miners at the contested site.
In each reference game the same site first paid the opponent.

| Map and deposit | Own metal at 120 | Rival at 120 | Own through the common end | Rival through the common end |
| --- | ---: | ---: | ---: | ---: |
| 59010 P2, gold (71, 61) | 0 → 2,861 | 1,129 → 0 | 0 → 11,697 | 12,149 → 2,920 |
| 59013 P2, iron (77, 76) | 0 → 2,285 | 933 → 0 | 0 → 7,776 | 5,056 → 0 |

* **59013** went from unresolved at 300 to a win at 203:28.
  Bronze took another 68 seconds. The new tower was still standing
  at the common end. One citizen died within eight tiles on each
  policy, with no miners among those deaths. Overall exchange
  improved by 5,985 before and 15,238 after the spending adjustment.
* **59010** still lost, almost nine minutes later. After 102
  recorded hits across the tower and its upgrades, the tower fell
  at 235:44. Local deaths rose from two to 36 including ten miners,
  but across the map deaths fell from 440 to 256. Through the
  common end, spending rose 60,665 and military capital lost rose
  44,685, while enemy losses rose just 390. The exchange got worse
  by 44,295, or 28,363 after accounting for spending. This game
  warrants a separate look at late attacks.

Average changes across the 24 maps were +861 metal, +1,536 spent,
four fewer citizen deaths, −798 raw exchange and −273 adjusted
exchange. All medians were zero. At 150 minutes the trial had
two wins, two losses and 44 open. At 210 it had 13, 12 and 23.
At 300 it had **19 wins, 18 losses and 11 open**. Keep the claim
for the extra income and denial. One changed outcome cannot
establish a general win advantage.

[First change](results/classic_pace_vacant_mine_first.csv) ·
[Towers](results/classic_pace_vacant_mine_post.csv) ·
[Local deliveries and deaths](results/classic_pace_vacant_mine_local.csv) ·
[Games](results/classic_pace_vacant_mine_games.csv) ·
[Matched seats](results/classic_pace_vacant_mine_effects.csv) ·
[Map differences](results/classic_pace_vacant_mine_summary.csv) ·
[Outcomes](results/classic_pace_vacant_mine_outcomes.csv)
