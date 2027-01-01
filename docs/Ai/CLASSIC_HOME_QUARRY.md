# When a town cannot pay for a replacement tower

## Rule under test

A regional alarm can keep workers off a quarry inside town even
when the raiders are out of range. If current stone stock is below
the player's price for a single guard tower, try the local safety
checks used for [a protected metal mine](CLASSIC_GUARDED_METAL.md).
This affects the available jobs, staffing plan and dispatch together.
The purchase planner still sets the demand for stone and pays
for every tower. The rule adds no job at an unknown deposit.

Use the land opening with job-based hiring, Copper through Industrial.
The site must be within 18 tiles of home. Check the completed tower's
attack and reach, recent danger, known enemy towers, visible threats,
home alarm strength and travel safety. A different worker can still
fail the route check. Leave an ordinary regional exclusion intact when
the price is missing or stock already pays for the tower. No clock
forces a return.

Only an accepted assignment produces `quarry.resume`. The
`quarry.hold` report means local defenders were outnumbered while
the home alarm was active. The pilots wrote `metal.resume` and
`metal.hold` with `kind=stone`. Keep the mineral type for these
older logs. The [territory report](../../tools/classic_ai/territory_rows.py)
now distinguishes a worker hold from a group stationed at a mine.
Only the latter gives the group size `n`. The reporting regression
test covers two holds and one guard. None of the 387 published
tables containing `mine_guards` changed between the introduction
of worker holds in `c0f2ec216e` and `98115b8da1`.

## Fresh comparison registered on 1 January 2027

Freeze `cefab9ed83` against `98115b8da1` before the first game.
Use 62001–62024, a previous mirror and each seat against the
previous opponent. Keep the paid PGO executable, ordinary Classic
permissions, random civilizations, Prehistoric start and alternating
pairs of Low and High resources used for the
[previous comparisons](CLASSIC_RELEASE_COLUMNS.md). Run through
defeat or 300 minutes. Report every seat, errors, unchanged orders,
wins, losses and games still open. Average paired seat differences
on each map and give the mean, median and signs across maps.

Use stone actually spent on buildings as the primary measure.
Count the first thirty minutes from the first command or sample
difference, ending early if either game stops. Give seats with
no difference zero. Report the sign of each map's average and
the exact two-sided sign test on nonzero maps. Keep the deliveries
and safety checks alongside that result.

Check the first order, the next
ten and thirty minutes and the common finish. Count samples with
no stone crew, stone deposited, stone spent on buildings, staffed
land workers and towers. Count actual orders separately from a
hire that changes because the job became available. Check for
deaths of returning workers within five minutes, loss of land
workers overall, army, gold and iron delivered, net use, age
and both military exchange measures. Separately show the seats
with actual quarry orders. Such a subset is diagnostic. Keep the
whole panel as the estimate of the effect in play.

## Replay the stone shortage

Start from the three [game eight rematches](CLASSIC_GAME_8_REMATCHES.md)
with Blue on `9dd62fbcf9`. Change only Blue. In `recent` both other
players use that package and in `blue` they use `e01b328c62`. In
`ordinary` everyone uses the recent package with ordinary sight and
real garrison occupants. The other two setups allow enemy reports and
garrison credits for Yellow and Red. These games share a map and a start.
The variants are diagnostic replays of one opening.

The table shows Blue at 112:30. Stone is the amount delivered and the
amount charged to buildings **since minute 50**. Empty counts half-minute
samples with nobody assigned to stone over the same interval. Deaths
include all land citizens killed by opponents from the start.

| Setup | Rule | Empty out of 125 | Stone in / built | Towers | Land workers | Deaths | Army | Gold + iron |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| recent | normal | 103 | 338 / 253 | 5 | 124 | 62 | 42 | 15,694 |
| recent | price | 0 | 2,599 / 2,281 | 10 | 188 | 49 | 40 | 18,006 |
| blue | normal | 0 | 2,185 / 1,857 | 8 | 101 | 80 | 17 | 12,905 |
| blue | price | 5 | 2,052 / 1,875 | 6 | 92 | 88 | 16 | 12,107 |
| ordinary | normal | 0 | 2,470 / 2,130 | 13 | 104 | 86 | 32 | 15,459 |
| ordinary | price | 0 | 2,413 / 1,999 | 10 | 129 | 70 | 12 | 14,314 |

On the recent start, at 51:39 the same worker went to stone 371 instead
of gold 374. Blue started a tower at iron 466 at 55:59 and reported it
armed at 58:30. The earlier version could pay for the tower at 58:17.
By then all four uncovered metal sites with six assigned miners failed
the regional enemy check. Their nearest visible armed opponents were
10.3, 15.2, 7.3 and 11.7 tiles away. Only distant iron 459 qualified.
Its one remaining miner started building. Ranking staffed mines first
gave the same 9,492 checks and 24,368 command and sample records. The
timing of the purchase mattered before the ranking did.

At 135 minutes the army on that start was 80 versus 30. The other two
setups already had stone crews. Their armies were 31 versus 64 and
30 versus 31. A faster return can change who works and what gets
funded even when stone production never stops.

[All three setups at 112:30 and 135:00](results/classic_pace_home_stone_summary.csv)
include `normal`, `open` (ignore price), `price` (below one tower price),
`partial` (also fewer than half a crew assigned elsewhere) and `alone`
(no other crew). The four pilots use `335dfcb8b8`, `08087ed4c4`,
`e1432c7b59` and `03e47911e7`. Under the last rule the first change
waited until 63:54 on the recent start. At 135 Blue had no land workers
left. In the file `orders` counts accepted returns since minute 50,
`paid` counts distinct subsequent stone deliveries by those workers
within five minutes of an order and `recent` counts deaths within that
time. A subsequent delivery could come from a different quarry.

## Selected starts with a covered quarry

Search the first 18 maps of each of two earlier comparisons. Through
minute 112, require at least two reports of enemy influence at a covered
home quarry with less than a tower price in the bank. This uses the
original reports without looking at the result of a change. Keep both
seats when both qualify. The first set has six seats on five maps from
61601–61618, the second four on four maps from 61701–61718. Only
61615 seat one reported a warning with nobody assigned to stone.

In the first set change the side on `7f9721b1e7` against `c0f2ec216e`.
Run the open, price, partial and alone rules as `dde83fb0ec`,
`ea4af21aeb`, `a94b589e6b` and `ca60314bc6`. In the second set
change `a2c3e6b0c6` against `3098eb7f38` with the price rule
`6e516b9a90`. All games use ordinary permissions. Stop at the earlier
finish or minute 133. Compare the first thirty minutes after the first
different command or sample. The figures below sum paired differences.
A positive death count means more losses.

| Starts | Rule | Changed | Seats with orders | Stone delivered | Stone in buildings | Worker deaths | Army | Net use | Raw military exchange |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 616 | open | 5/6 | 4 | +66 | +733 | +98 | +36 | +4,175 | +455 |
| 616 | price | 5/6 | 4 | +264 | +317 | +76 | +39 | +7,984 | +3,395 |
| 616 | partial | 3/6 | 3 | +373 | +558 | +81 | +9 | −1,007 | +3,280 |
| 616 | alone | 2/6 | 2 | +504 | +725 | −10 | −6 | +4,989 | +3,235 |
| 617 | price | 3/4 | 1 | +482 | +1,167 | −12 | −18 | +3,808 | +6,850 |

Of the eight starts that changed with the price rule, six spent more
stone on buildings and two spent less. The median change was +197
stone. Seven improved raw military exchange. At the common finish the
median changes were +74 stone in buildings, +1 tower, +1,619.5 metal
and −2.5 troops. These starts were selected for a warning, so the
[registered comparison](#fresh-comparison-registered-on-1-january-2027)
is needed to measure how often this matters in normal play.

* In 61604 seat one, the first thirty minutes cost 196 land workers
  against 119. No returning worker died within five minutes of the
  order. Trebuchets killed 72 workers in the trial. At the common
  finish the difference in land deaths was +11.
* In 61615 seat one, the common finish saved 265 land workers.
  This one game accounts for most of the saving on the first set.
* In 61717 seat one, our side lost three fewer land workers
  in the first thirty minutes, but a catapult killed three returning
  workers at quarry 182 between 83:53 and 84:05. They had received
  orders at 81:40. The preceding report had nine stone workers for
  six requested positions. Check surplus jobs separately.

[All starts and first differences](results/classic_pace_home_stone_controls.csv) ·
[Accepted orders and later deposits](results/classic_pace_home_stone_receipts.csv) ·
[Deaths within five minutes](results/classic_pace_home_stone_loss.csv) ·
[Accounts for each side](results/classic_pace_home_stone_bills.csv) ·
[Paired changes](results/classic_pace_home_stone_deltas.csv)

The accounts and changes cover the affected starts. `minutes=300`
selects the common finish, even for these shorter games. `workers`
counts land citizens at the last common sample. `land` counts deaths
to opponents in the window. `net_income` is deliveries less growth in
all five stockpiles. `clean_exchange` weights military losses by this
measure of use. Economic totals use the last shared samples before
the change and the end. Stone deliveries and itemized charges use
their event times. No win rate is estimated from this selection.

## Did an extra job send three miners to their deaths?

On 61717 seat one, the report at 81:30 showed nine workers for six
requested jobs. Ten seconds later, when dispatch made the decision,
demand had risen to **12**. The three workers filled the last three
positions. The stock was 123 stone. Eleven defenders with at least
half health were inside 16 tiles and the nearest visible armed
opponent was just over 18 tiles away. There was no active home alert.

A second pass recorded the state at each order. It matched all
9,351 checks and 12,590 command and sample records through minute
133. The first diagnostic attempt for the separate tower ranking
check used a unit ID as a record and failed. It contributed no data.
The corrected tower trace matched all 9,492 checks of its control.

In the `slots` variant, keep the price rule and reject a new trip
into an enemy warning whenever assigned workers already meet demand.
This gave eight changed starts out of ten. Of those, only three
issued a protected quarry order. At thirty minutes the gains in
stone used on buildings shrank from 1,484 to 478 and net resource
use changed from +11,792 to −3,470. The common finish showed
2,085 extra stone used on buildings, against 1,747 with price alone.
The median metal gain fell from 1,619.5 to 214.

On 61717 the first change was at 65:26. None of the returning
workers died within five minutes in this version but total land
deaths rose from 27 to 59 against the price rule. This cannot
measure the effect of withholding three orders at 81:40. A job
limit would have approved all three at that moment.

In the recent rematch, the first worker diverted from the quarry
by this limit went to gold at 52:40 with six stone jobs filled
and 68 stone in stock. At 112:30 Blue had no land workers left.
With ordinary permissions for all three seats, the limit instead
left 150 land workers and 33 troops against 129 and 12. A single
replay can change direction dramatically with the next order.

The variants used `7575d0338b` for the rematches, `c7daae6448`
on the 616 series and `2b04603787` on the 617 series. Keep price
alone in the registered test. Separately check the response to the
second attack under a continuous alarm.

[All nine tower candidates](results/classic_pace_home_stone_tower.csv) ·
[Actual assignments on 61717](results/classic_pace_home_stone_dispatch.csv)

Distances in these two files are squared tile distances. The dispatch
file reports the crew and total stone workers just after each accepted
order. An empty nearest distance means no qualifying armed opponent
was visible. The first two workers sent beyond requested demand went
to the site more than fifteen minutes before the fatal attack.

## Decision

Enable the price rule in `cefab9ed83`. It gives a town that cannot pay
for a replacement tower a way to use its own guarded quarry. On the
replay where every stone worker disappeared, the crew kept delivering
and the extra stone reached buildings. The same rule can cost workers
when the front reaches the mine. Keep the local safety checks and
count deaths among returning workers separately from deaths elsewhere.
The fresh maps below show how rarely that rescue applied. Keep the
local option. Do not expand it on the strength of the game eight replay.

## Result on fresh maps

The rule did **not** raise stone spending in the registered window.
The 30-minute change averaged −13.19 stone spent on buildings per
seat. Three maps gained, fourteen tied and seven lost. The median
was zero and the exact sign test gave p = 0.344. The mean rose to
+54.42 at the common finish, split five ahead and five behind.

All 72 games ran without AI errors. Both sides used the frozen files
for their own release. Of 48 changed-policy seats, 35 matched their
mirror through the common end. Orders or samples changed on 13 seats
across eleven maps. Include them all. Six seats issued an order to
return a miner. A site can also change job capacity or hiring without
receiving a worker. A change in those other seven games on its own
does not prove what caused it.

| Minute | Wins | Losses | Open | Maps ahead / even / behind |
| --- | ---: | ---: | ---: | ---: |
| 150 | 9 | 10 | 29 | 0 / 23 / 1 |
| 210 | 18 | 15 | 15 | 3 / 21 / 0 |
| 300 | 20 | 20 | 8 | 0 / 24 / 0 |

At 300 minutes Low ended 9–9 with six open, High 11–11 with two
open. These are the two candidate games per map. The previous mirror
controls starting position and opponent. A tied map can have two
decided games won by opposite policies.

### What the miners delivered

The log confirms 14 successful gather orders for 14 different workers.
Eight made a stone delivery within five minutes. Five of these had
delivered by ten minutes after the first change. Two died in that
five-minute follow-up, both on 62018 in seat two. One was moving
on a wood job when killed by a Musketeer, the other was idle when
killed by a Basilisk Cannon. Neither had deposited stone. These
orders show exposure to danger, with no way to tell if either worker
would have lived on a different job.

Totals below compare each policy against the same seat in the mirror.
Use the earlier end if the game stops, which happened on two changed
seats by ten minutes and three by thirty. Dry counts half-minute
samples with nobody on stone. Construction counts actual stone spent
on buildings. Used counts deposits less stock growth across resources.
Adjusted exchange uses both sides' deposits during this window.

| Seats | Minutes | Dry | Stone in | Construction | Towers | Citizen deaths | Workers | Army | Metal | Used | Exchange | Adjusted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All 48 | 10 | +1 | −424 | −44 | −2 | +21 | −26 | −47 | −300 | −4,269 | −9,280 | −9,939 |
| All 48 | 30 | +24 | −1,181 | −633 | +4 | +29 | +49 | −28 | −6,225 | −4,800 | −3,385 | −3,434 |
| All 48 | Shared end | +27 | −2,025 | +2,612 | −15 | +347 | +19 | −38 | −7,441 | +11,130 | +16,495 | +34,053 |
| Six with orders | 10 | 0 | −363 | −144 | 0 | +12 | −31 | −8 | +89 | −4,222 | −4,875 | −4,748 |
| Six with orders | 30 | +23 | −1,787 | −836 | +1 | −15 | +42 | +33 | −2,816 | −8,399 | +4,485 | +6,431 |

Keep the six-seat split diagnostic. At thirty minutes, 62006 seat
one accounted for eight extra towers and 73 fewer worker deaths.
62018 seat two accounted for 23 extra empty samples, and 62021 seat
two lost 964 stone income. Every seat with a return order still had
at least four workers on stone in the preceding sample. The game
eight failure involved a town with none. Check how many local jobs
can take a new worker before spending effort moving anyone else.

At the last common sample, mean metal was −155 and net use +243.
Mean raw exchange was +358, exchange adjusted by relative spending
+710 and net advantage after stock growth +1,936. All five medians
were zero. Time windows recalculate the adjustment for that period.
Whole-game samples include everything from the start.

[Games](results/classic_pace_quarry_release_games.csv) ·
[Results](results/classic_pace_quarry_release_result.csv) ·
[Map margins](results/classic_pace_quarry_release_maps.csv) ·
[Unfinished games](results/classic_pace_quarry_release_open.csv) ·
[Samples](results/classic_pace_quarry_release_samples.csv) ·
[Seat differences](results/classic_pace_quarry_release_seats.csv) ·
[Map statistics](results/classic_pace_quarry_release_effect.csv)

[Matched prefixes](results/classic_pace_quarry_release_checks.csv) ·
[First changes](results/classic_pace_quarry_release_change.csv) ·
[Initial crew and orders](results/classic_pace_quarry_release_first.csv) ·
[Confirmed jobs](results/classic_pace_quarry_release_orders.csv) ·
[Deaths](results/classic_pace_quarry_release_deaths.csv) ·
[Windows](results/classic_pace_quarry_release_windows.csv) ·
[Paired changes](results/classic_pace_quarry_release_pairs.csv) ·
[All local measures](results/classic_pace_quarry_release_stats.csv)

Times use milliseconds. The value 300 in the window tables means
the actual common finish. A blank mark in the paired changes denotes
an unchanged game. The first table records the first unequal command
for the policy seat, including blanks for an omitted order. A hold
there means the threat check refused a site with too few defenders.
