# When should Classic save for the next age?

## What was on a clock

[Opening the mines](CLASSIC_OPENING_MINES.md) replaced the schedule
up to the Bronze order for the Prehistoric land economy. From Bronze
on, an advance still depended on a personality timer. Meeting the
standing army ratio could move the deadline forward to five game
minutes after arrival. A rival ahead could override the wait.

Use the 48 changed seats from the [training comparison](CLASSIC_TRAINING_FORECAST.md)
to separate the decision to save from the time to pay. Keep one row
for every age entered from Bronze. An order is the first
`classic_lua epoch.advance` for the next age. Payment is the accepted
research command for that age. Completion comes from `epoch to`.
Leave unobserved events blank. At each pre-order `next.view`, check
the outstanding prerequisites and compare each stock against its
share of the price. Use the actual epoch spending record. For an
unpaid order use the requested amounts, then the unique price observed
elsewhere for that age under the same rules if available. Confirm the
request matches the price wherever both exist.

The [order and payment history](results/classic_pace_town_wait.csv)
has 235 ages entered, with 193 observed payments, 31 prices from
pending requests and nine prices inferred from other games. Two
entries into Space have no later age. Times in the table below are
game minutes. The two medians use all observed intervals in each
column. The logs sample the town every thirty game seconds.

| Age entered | Towns | Next orders | Paid | Median to order | Median from order to payment |
| --- | ---: | ---: | ---: | ---: | ---: |
| Bronze | 44 | 43 | 35 | 9.23 | 11.23 |
| Dark | 35 | 35 | 33 | 5.02 | 12.64 |
| Middle | 33 | 31 | 27 | 5.19 | 11.65 |
| Renaissance | 26 | 26 | 25 | 5.61 | 12.62 |
| Imperial | 25 | 24 | 21 | 9.85 | 12.35 |
| Industrial | 20 | 18 | 14 | 5.03 | 14.90 |

Across those six ages no pre-order sample had both the prerequisites
and the money. In Bronze, 31 of 44 towns had the prerequisites for
at least one sample before ordering. Median time to cover the
slowest resource at the last reported income was 855 seconds at the
Dark order. A rule requiring the whole price to be within a few
minutes of income would rarely start saving. The decision under test
is when a town can afford to divert income from training.

### Development rule

At `ccbabacd46`, test the [purchasing decision](../../data/ai/classic_lua/purchasing.lua)
from a Prehistoric start on land. Keep the opening rules for Stone,
Copper and Bronze. From Bronze, start preparing the next advance when
any of these conditions holds.

* An enemy is ahead, or every resource is already in the bank.
* The home alarm is clear, land employment covers the hiring target
  less the twelve spare workers and the standing guard is full.
* With the same home and employment checks, half the guard is in the
  field and current stock plus recent deliveries would cover every
  resource in seven, ten or twelve minutes on Easy, Medium or Hard.

These are income forecasts. The age of the town in minutes is
irrelevant. The guard target is the existing standing army ceiling,
36 in Bronze and four more per era, up to a quarter of the population
cap. Boats are already counted in the worker budget. Remove them
from both sides of the employment check.

Readiness permits commissioning missing prerequisites. The order
still needs the prerequisites and a built Capitol or Town Center.
Protect the price once ordered and keep the existing replacement
allowances. Other starts and special modes retain their scheduling
rules. A draw at arrival keeps the shared random stream aligned.
There is no scheduled time for a later manager to consult in the land
plan. [Tests](../../tools/classic_ai/copper_timing_tests.lua) cover
early and late deadlines, shortages, alarms, small population caps,
changes in difficulty, the producer and duplicate requests.

### First comparison

Replace one seat on 54001–54008, the first seat on odd maps and
the second on even ones. Compare at minute 120 or the earlier finish.
Use the same PGO executable, civilizations and unchanged opponent as
in the training comparison. Check the first divergent command against
the time of Bronze, how often towns reach Dark and Middle and the
time spent ahead. For each age from Dark onward count the minutes
from arrival until the common cutoff, or zero if it was never reached.
Sum those minutes over ages and subtract the reference sum. This gives
one extra minute for each age of lead sustained for a minute. Check
workforce, field strength, losses, exchange and production after
changes in stored resources on that same cutoff. Short games are
development evidence only.
