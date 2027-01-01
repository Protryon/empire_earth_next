# Fill open jobs before stopping a miner

## Fresh check on 1 January 2027

On 63101–63124 compare `82d0246caf`, which includes
`a98b196695`, with `c06e977ce2`. The only behavior change is in
the labor review. From Copper on the standard jobs opening, if
enough free land citizens can cover every missing gatherer, keep
a miner who already has an accepted order and is still moving
or gathering. Check the waiting list at a full mine separately.
Leave builders, shelter, dispatch, threat and ordinary gathering
rules in place.

Use the [paid Classic comparison](CLASSIC_RELEASE_COLUMNS.md) with
the same PGO executable, random civilizations and alternating pairs
of Low and High. Begin in Prehistoric and play until defeat or
minute 300. Play the prior mirror and change one seat at a time.
Keep seats without a mine intervention and report interruptions.
Average the two seat effects on each map. Report the mean, median,
signs and largest reversals.

The first question is how many gather orders for gold or iron are
followed by a stop within twelve seconds and before a payment from
that worker, from Copper through minute 150 or the earlier end.
Also follow individual workers whose stop was avoided in the first
changed review. Count metal, other deliveries and deaths over the
next ten minutes. Compare metal delivered, food, wood, worker losses,
workers and army for the town at ten and thirty minutes. Inspect
stockpile growth and the cost of moving workers away from food.
Compare outcomes, time to advance, military exchange and exchange
relative to production over the common game. A worker may keep
contributing while a more important job elsewhere stays empty.

## What broke the trip

The work review checked whether *any* resource needed another
gatherer. It then stopped surplus workers up to its movement limit.
After each stop the worker immediately joined the idle list.
A single vacancy could therefore interrupt several active miners.
Often at least one worker had already been free before the review.

Count open jobs across resources once. Count available citizens again
after a stop. Ignore boats, workers inside a building, builders,
people committed to a ferry and people dispatch cannot assign to
gathering. A mine order still has to be on record. Keep a miner walking
to work or gathering from that site. Someone waiting for an opening
at a crowded mine can change jobs. The review can still move miners
when free workers fall short. A free worker does not guarantee a
reachable vacancy. We check actual payments below.

The [previous handoff test](CLASSIC_MINER_HANDOFF.md) kept productive
miners until another job was ready. Food was a problem there, so this
one keeps the existing rule whenever the idle crew is insufficient.

## Pilot on eight positions

Replay the original seat, civilization and opponent with an identical
command history up to the first change. The pilot compares
`17fbd6a950` and `ac1c787b7f`. On 61522 the opponent hit its
[turn budget](CLASSIC_TURN_BUDGET.md#saving-the-fleet-request-on-61522).
Use the replay with the repaired opponent and label it in the tables.
All 21,096 checks matched the interrupted history. The two tables
labelled seven seats exclude that pair.

In the first changed review 15 people avoided a stop. In the next
ten minutes they delivered 964 metal instead of 379. All resources
rose from 754 to 1,118 with three deaths in each arm. The rest of
the town offset most of the gain. Towns delivered just 101 more
metal and lost 215 food and 987 wood in that interval. At thirty
minutes, six pairs were still playing. Every one had fewer land
workers and less income after subtracting increases in stores.

On 61509 the old review stopped citizen 16777437 and ordered them
back to the same patch, 214. They delivered 19 metal and 30 wood
in ten minutes. Leaving the order alone brought in 57 metal.
The town reached Bronze 7m 47s earlier and Dark 6m 29s earlier.
Its job mix changed too. At minute 60 it had 20 field jobs against
nine, 27 wood jobs against 60 and a target of 125 land workers
against 147. Thirty minutes after the order, the two armies stood
at 74 and 47. This is one sequence of events. An earlier age and
a change in jobs can both affect how many more workers get hired.

## Check the same decision on different starts

Screen the 104 seat histories available at selection time in
62301–62312, 62401–62417, 62201–62213 and 62501–62511. Select every
seat with ten or more unpaid stops within twelve seconds of an
accepted order for iron or gold from Copper through minute 150.
Keep the original opponent in each case. Compare each revision
with the same revision plus the mine change. End at the earlier
finish or minute 170. These are selected seats. Keep them separate
from the 24 fresh paired maps.

That gave **23 seats on 22 maps**. Every seat changed. The same
selection measure over the common window fell from 1,236 stops to
239. It improved on 20 seats, rose on two and tied on one. The
median change was 24 fewer interruptions. A broader count starts
at the first changed order and follows both towns until the common
end. It counts a quick stop even if the worker made a delivery in
between. That count fell from 1,647 to 294. A stop with no other
order on the same update fell from 2,228 to 327. Such a worker
could go back to work on the very next update.

The first review changed stop orders for **41 people**. Over the
next ten minutes they delivered 128 loads against 72. Their metal
rose from 607 to 2,069 and their total deliveries from 1,207 to
2,326. Nine died against eleven. These counts follow the same
people in each pair, including their payments after changing jobs.

| Town after ten minutes | Previous | Keep miners | Mean change | Median change | Seats up / down |
| --- | ---: | ---: | ---: | ---: | ---: |
| Metal | 52,253 | 54,600 | +102 | +114 | 17 / 6 |
| Food | 87,254 | 87,034 | −10 | 0 | 11 / 9 |
| Wood | 28,279 | 28,360 | +4 | 0 | 10 / 11 |
| Deliveries less growth in stores | 118,677 | 131,258 | +547 | +126 | 13 / 10 |

Gold contributed 1,836 of the 2,347 extra metal. One town on
62508 accounted for 10,286 of the 12,581 gain in the last row.
It drew down 2,077 more gold and 2,170 more iron relative to its
control, then reached the next age 30 seconds sooner. The position
of one payment relative to the cutoff can dominate that figure.
The median is more useful here.

Army size rose by 31 across the 23 towns at ten minutes. There
were 16 fewer land workers and 36 fewer citizen deaths. Raw
military exchange rose 1,685 with eleven gains and eleven declines.
After thirty minutes the 16 pairs still playing delivered 230 less
metal, 4,118 less food and 2,172 less wood. Twelve had smaller
armies and twelve had worse raw exchange. The median changes were
−4 soldiers, −530 exchange and −1,015 exchange adjusted for income
after changes in reserves. At the common ends raw exchange was up
3,185 in total and down 110 at the median. There were 283 more
military deaths. These are material costs to investigate.

62404 had 105 fewer workers at thirty minutes and 89 more citizen
deaths. That one town exceeds the net loss of 97 workers. It had
fallen behind before the first order changed at minute 54.5. The
opponent had already reached Copper nearly six minutes earlier.
By minute 60 the opponent had collected 3,059 food in six minutes
against 1,610. The affected miner survived. The next six raids all
retreated or switched to defense. On 62303 the change went the
other way with 72 fewer citizen deaths and 38 more land workers.

Count outcomes only through minute 170 on both sides. Both finished
with three wins, twelve losses and eight games open. The defeat on
62406 moved past the cutoff. On 62202 the town fell before it.

**Decision**. Keep the narrower rule for productive miners. It
delivers more metal when asked to do that job with little immediate
effect on the town's other income in the second test. The later
army and food costs need their own comparisons. Use the fresh maps
to judge general strength. Keep the extra metal and its use separate.

## Reading the evidence

The cash table uses payments after the order through the exact end
of each window. Subtract positive changes in each stock separately
using the last samples at or before its endpoints. This estimates
how much was put to work. It can also include losses. The broader
effects table uses aligned half-minute samples and the campaign's
income and military exchange measures. For both, 300 denotes the
last common observation, even in a shorter game. Worker counts in
the job history include fishing boats. The effects table reports
land workers. The trips table follows the first logged return to
a mine per worker and policy. Those workers can differ across arms.

[Selection](results/classic_pace_miners_scan.csv) ·
[Revisions and shared history](results/classic_pace_miners_checks.csv) ·
[Unpaid stops](results/classic_pace_miners_unpaid.csv) ·
[Same workers](results/classic_pace_miners_first.csv) ·
[Payments and reserves](results/classic_pace_miners_cash.csv) ·
[Resource comparisons](results/classic_pace_miners_resources.csv) ·
[Stops through common end](results/classic_pace_miners_stops.csv) ·
[Resumed orders](results/classic_pace_miners_trips.csv) ·
[Jobs on 61509](results/classic_pace_miners_jobs.csv) ·
[Age orders and completion](results/classic_pace_miners_advances.csv) ·
[Town samples](results/classic_pace_miners_effects.csv) ·
[Workers and orders](results/classic_pace_miners_deliveries.csv) ·
[Town comparisons](results/classic_pace_miners_summary.csv) ·
[Seven seats, workers](results/classic_pace_miners_clean_deliveries.csv) ·
[Seven seats, towns](results/classic_pace_miners_clean_summary.csv)

## Check each deposit in a resource center

An assignment could skip a usable neighbor. The old search stopped
inside the first center as soon as one deposit had room and passed
the approach checks. It then tested enemy influence, recent danger,
claim membership and land connectivity. A rejection skipped the
rest of that center. The land job count already checked each deposit.

`418145b31e` and `4f01ae2c84` apply the complete eligibility test to
each candidate. Keep the first legal job in the usual order. During
the spear opening, compare the trip to storage for every legal iron
deposit within the claim, including two in one center. Construction,
dispatch, job ceilings and the mining limit stay the same.

The [dispatch regression](../../tools/classic_ai/dispatch_tests.lua)
puts two iron deposits two tiles apart and makes the first unreachable.
It failed on the older search. It also checks a danger circle that
includes one deposit, a circle that includes both, the edge of a claim,
and the fallback outside the claim. The [spear opening
test](../../tools/classic_ai/pilots/spear_tests.lua) checks a shorter
trip to storage in the same cluster. These are correctness checks.
There is no estimate of a win rate change or evidence that this caused
Blue's losses in game eight.
