# Paid upgrades for working crews

## Plan before the fresh games

Compare `5a55144617` with `fda7764fef`, the [first granary](CLASSIC_FIRST_GRANARY.md)
release. Both pay for conversions, Irrigation, primary troop improvements and
tower range. Use the same game data, PGO simulator, library and permissions.
Keep the separate tests of Copper reinforcements and fishing boats out of
this comparison.

The question is whether advancing a town with miners in place lets it
start producing more metal sooner. Measure **both Hardened Chisel and
Metal Working paid within five minutes of reaching Bronze**. Use every
switched seat through the shared sample, with the number of towns reaching
Bronze, those with a full five minutes and those buying each technology.
Report both the fraction of eligible towns and the count over all seats.
Late arrivals, early losses and stalls must stay visible. Measure iron
and gold credited by minute 120 against the extra cost. Use payments in
the command log. Recheck the delivery intervals of the same workers.
Report the time of each order and distinguish it from completion.

Freeze 53601–53624 before playing. Start in Prehistoric on Small
Continental with Standard rules, random civilizations, twelve Low and
twelve High starts and a 600 population limit. Play a mirror of the prior
release and switch each seat separately against the same prior opponent.
Verify start, command prefix and tick checksums. Use the map as the
sampling unit and average the two seat differences within it. Keep all
72 games through the 300-minute cap, including unresolved games.
Use the [campaign protocol](CLASSIC_ROLL_PROTOCOL.md) for changes in
wins at 150, 210 and 300, means and medians, direction counts, lower
quarter, map resampling, sign tests and sensitivity to dropping a map.

Look for a delay in Irrigation, late Bronze, loss of land workers,
a smaller army, heavier civilian casualties or poor military exchange.
Show the raw exchange and the exchange scaled by each economy. Count
deposits separately from spending and wood left unspent. Check minute
90 and 120 as well as the last common sample. Early research can occupy
a Town Center that would otherwise be training citizens. Keep a paid
priority if the timing and production evidence holds without a clear
loss of military performance or worker recovery. Treat a claim about
wins as a separate question.

## Purchase order

The [central spending pass](../../data/ai/classic_lua/purchasing.lua)
keeps Irrigation first. Emergency spending, conversions and tower range
still precede other crew research. In a Standard land opening, review
the new tools every five game seconds for the first two minutes of an
age and every fifteen seconds thereafter. Pay for at most one through
this rule per review. Give preference to the larger eligible metal
crew, then the largest other eligible crew, then the University.
Try another producer or option when a higher choice cannot be placed.

* Six assigned miners justify their first or later tool. Allow the
  price of one newly unlocked metal tool to accumulate during those
  first two minutes when a producer stands. Drop the hold on a home
  alert. During that alert buy only a metal tool in the initial window
  and only with at least twelve troops. Allow emergency citizen
  replacement through the hold.
* Other trades need twelve workers. Count staffed plots for plows and
  later farm research. Only workers targeting game or berries justify
  hunting or forage upgrades. Count neither fishing crews nor farmers
  for those upgrades.
* University research covers vision, buildings and the philosophy
  line. Availability, the player's actual price and the producer queue
  still apply. An order refused by the simulator earns no payment or
  credit in the needs ledger.

The [Lua tests](../../tools/classic_ai/crew_research_tests.lua) cover
arrival, prerequisites, competing prices, refusal, stale requests,
recovery and pressure. The [log reader](../../tools/classic_ai/upgrade_orders.py)
matches payments to accepted commands. With `--gather-returns` it
compares consecutive 15-unit deliveries to the same drop by the same
worker. Use at least two intervals in the six minutes before payment
and two between minutes three and nine after payment. Exclude order
windows extending beyond the shared sample in the panel analysis.
The gap leaves room for the producer queue and research. It does not
establish a completion tick or a causal estimate for the entire economy.

## Development checks

Use 53101–53116 for short alternating-seat trials through minute 120.
Use 52401–52408 for the [restricted three-player test](CLASSIC_PAID_RECOVERY.md)
and the recorded [Game 6 opening](CLASSIC_GAME_6_REMATCH.md) to check
behavior under pressure. These are development checks only. Keep them
separate from the fresh comparison.

## Why these research rules?

The [development table](results/classic_pace_working_pilot.csv)
contains both sides of each short duel. The same 16 control seats
appear in multiple experiments. Use the five-minute clock from
the start of Bronze for both metal tools and from Copper for Irrigation.
Read the [defense and fishing notes](CLASSIC_COPPER_PRESSURE.md)
for the other trials and the restricted games.

| Trial | Seats | Both metals in five minutes | Irrigation in five minutes | Crew orders | University orders through the new rule |
| --- | ---: | ---: | ---: | ---: | ---: |
| First granary default | 16 | 5 | 16 | 23 | 0 |
| Broader list, `trades` | 16 | 6 | 16 | 100 | 51 |
| Save for one tool, `hold` | 16 | 8 | 16 | 90 | 54 |
| Frozen candidate, `tools` | 16 | 8 | 16 | 90 | 54 |

Counts of crew and university orders follow the purchasing labels.
The control can still buy the same technologies through its ordinary
research queue. The control bought both tools eventually in 15 seats.
The median wait among buyers fell from 351 to 108 seconds for Hardened
Chisel and from 217 to 92 for Metal Working. Of the
[matched worker and drop-off pairs](results/classic_pace_working_trips.csv),
72 of 72 gold and 62 of 63 iron pairs delivered sooner under the
candidate after the order, with median changes of −22.2 and −22.3
seconds per return. The same effect appeared in the controls when
they bought the tools. This checks what buying earlier can do.

At the shared stop, iron rose by 526 per seat on average and 107
at the median. Gold changed by −4 and +24. Wood increased by 3,997
on average and 3,142 of that was still on hand. Production less
stock growth rose 2.6%. Army count rose 17.5%, civilian deaths fell
9.1%, and the raw military exchange improved by 1,488 on average
and 2,655 at the median. The corresponding adjusted changes were
+2,588 and +2,509. Fifteen games were open and one was lost under
each policy. Use the fresh maps for the decision.

## Fresh comparison and decision

**Keep the crew and University priority.** Both tools were ordered
within five minutes of Bronze in 26 of 46 eligible towns, up from
20 of 46. The margin is small enough to be uncertain. The increase in
deliveries, staffed plots and money put to use makes a stronger case
for keeping the rule. The games tied. The evidence leaves open how
much of the economic gain will turn into wins.

The runtime in `85a44c1e8b` is `5a55144617`. The subsequent
[collection accounting fix](CLASSIC_GAME_6_REMATCH.md#distinguishing-food-collection-from-queue-refunds)
did not change the player. All [72 games](results/classic_pace_working_games.csv)
passed the start, command prefix and checksum comparison. All 24 maps
completed both comparisons. No callback errors or replay mismatches
were reported. All 48 switched seats and their controls reached Copper.
The same 46 reached Bronze by minute 90, each with a full five-minute
observation window by the shared stop. Among those, mean Bronze time
moved from 70.08 minutes to 69.69.

### What the towns bought

Use [the first orders](results/classic_pace_working_learn.csv) through
each shared stop. Counts include orders placed through the ordinary
queue. The median among buyers starts at the age that unlocks the
technology. Seats within five minutes must have a full five minutes
of observation. For example, additional late Middle Ages arrivals
can place an order without contributing to that column.

| Technology | Buyers, prior → current | Median seconds | Within five minutes |
| --- | ---: | ---: | ---: |
| Irrigation | 48 → 48 | 48.6 → 46.5 | 48 → 48 |
| Hardened Chisel | 44 → 45 | 257.6 → 87.3 | 22 → 29 |
| Metal Working | 44 → 46 | 242.2 → 81.8 | 24 → 28 |
| Hand Axe | 3 → 45 | 2,402 → 1,275 | 0 → 3 |
| Oil Lamp | 16 → 47 | 1,233 → 1,229 | 0 → 0 |
| Philosophy | 5 → 45 | 464.7 → 245.3 | 2 → 28 |
| Shaft Mining | 36 → 38 | 309.1 → 5.4 | 9 → 36 |
| Amalgamation | 34 → 38 | 22.9 → 0.3 | 24 → 35 |

Over **all 48 seats** the rate for both Bronze mining tools in five
minutes rose from 41.7% to 54.2%. Ten seats gained the pair and four
lost it. Eight maps improved, three declined and thirteen tied.
The map median was zero. The bootstrap interval for the mean change
was −2.1 to +27.1 percentage points. By the shared stop 45 seats
had bought both, up from 44. The earlier payment matters more here
than the eventual buyer count. Oil Lamp remains slow.

* [Granary readiness](results/classic_pace_working_first.csv),
  [balances](results/classic_pace_working_entry.csv) and
  [receipts](results/classic_pace_working_receipts.csv) agree.
  All 48 new seats paid 75 food and 75 wood, with no refusals.
  Twenty-three paid immediately. Of the others, 24 lacked wood alone
  and one lacked both resources. Median wait from granary readiness
  was 4.09 seconds, maximum 77.63. Every order followed the first
  observed affordable balance within 965 milliseconds.
* [The order audit](results/classic_pace_working_orders.csv) includes
  Irrigation and every technology on the crew and University lists.
  Prices use food, wood, stone, gold and iron in that order. All 91
  Bronze mining orders in the new seats match a debit of 150 food
  and 100 wood each. Of 1,217 accepted orders across both versions,
  1,210 matched the balance change since the preceding entry and
  four more matched a single research bill. Three fell into pooled
  bills with other research. Leave their individual prices unverified.
* [Matched deliveries](results/classic_pace_working_returns.csv)
  improved for 263 of 263 gold and 241 of 241 iron worker and
  drop-off pairs after the Bronze orders under the new rules.
  The median changes were −22.3 and −22.1 seconds per return. The
  42 gold and 45 iron seats with matches can contribute multiple
  observations. Use the map comparison below to judge output.

### What changed in the economy?

At minute 90 all 48 paired seats remained observable. Iron rose 1.8%,
gold 0.1% and food 0.5%. At 120, 40 seats remained in the
[paired measurements](results/classic_pace_working_rollup.csv).
Food rose 4.1%, iron 2.1%, gold 1.3% and all nonwood deliveries 3.8%.
[Staffed fields](results/classic_pace_working_towns.csv) averaged
54.05 instead of 47.05. Read `*_collected` for production.
The `*_credits` columns include refunds. Small differences between
the town census and deposit totals at the minute boundary are expected.

Nineteen maps still had both seats observable at 120. On these
[complete maps](results/classic_pace_working_maps.csv) the mean and
median changes were +292 and +170 iron, +166 and +300 gold, +1,787
and +2,430 food, +8.5 and +6 land workers. Army count rose by three
on average but fell by four at the median, with six increases, twelve
declines and one tie. Civilian deaths fell by 2.6 on average and 2.5
at the median.

[Each seat's final comparison](results/classic_pace_working_effects.csv)
ends at the last common sample for that pair. The following
[summary](results/classic_pace_working_summary.csv) uses all 24 maps.
Changes average the two switched seats on each map. Intervals are
the central 95% of 10,000 map resamples. The table also records sign
tests, the lowest quarter and the result of leaving each map out.

| Measure | Change in total | Mean change | Median change | Higher / lower maps | Interval for mean |
| --- | ---: | ---: | ---: | ---: | ---: |
| Food | +15.6% | +11,317 | +9,418 | 21 / 3 | +6,034 to +16,753 |
| Iron | +4.5% | +1,085 | +1,473 | 18 / 6 | −353 to +2,277 |
| Gold | +3.1% | +791 | +1,044 | 16 / 8 | −644 to +2,078 |
| Production less stock growth | +4.0% | +5,351 | +7,179 | 18 / 6 | −934 to +11,008 |
| Workers | +14.3% | +14.2 | +22 | 18 / 5 | −5.1 to +30.8 |
| Army | +12.8% | +8.8 | +9 | 14 / 10 | −7.2 to +24.7 |
| Military exchange | — | +929 | −366 | 12 / 12 | −1,327 to +3,334 |
| Exchange adjusted for production less stock growth | — | +836 | +1,162 | 14 / 10 | −2,648 to +4,065 |

Wood deliveries increased by 11,066 per seat while stored wood rose
by 11,041. That leaves only 25 extra wood per seat after allowing for
the stockpile. Keep this separate from the food and metal gains.
[Gross payments](results/classic_pace_working_payments.csv) increased
4.5%. That measure includes orders that can later be refunded. Research
payments rose 51.6%, age payments 6.3% and troop orders 3.1%.
Unit improvements fell 7.7%. Check the trade between spending on
workers' tools and military upgrades again when changing the budget.

### Did this win more games?

| Minute | Wins | Losses | Open | Map margin | Positive / tied / negative maps |
| --- | ---: | ---: | ---: | ---: | ---: |
| 150 | 8 | 6 | 34 | +0.042 | 2 / 22 / 0 |
| 210 | 12 | 12 | 24 | 0 | 1 / 22 / 1 |
| 300 | 17 | 17 | 14 | 0 | 3 / 18 / 3 |

[Margins](results/classic_pace_working_outcomes.csv) score a win as
+1, a loss as −1 and an open game or draw as zero. The final median
was zero, the interval was −0.104 to +0.104 and omitting any one map
left the mean within ±0.022. Keep the game result separate from the
evidence for faster deliveries.
