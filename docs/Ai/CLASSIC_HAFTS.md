# Buy Hafts for one full stone crew

The [quarry study](CLASSIC_QUARRY_STAFFING.md) found that the AI
often had a tower request and enough workers for one quarry but too
little stone. We matched the spending decisions in those runs to the
live price, staffed mines and research purchases. Each report is a
sample about 30 seconds apart. Repeated samples in one town count
as one trajectory for inference.

Of 1,259 Copper and Bronze samples with a staffed metal outpost
lacking both a tower and an order at the site, no more immediate
alarm or danger, and less than one tower price, 735 had a queued
guard. In 556 the town had six or more stone workers and no Hafts
purchase yet. Only 191 of the 735 had an open quarry job with
staffing already at or above the wanted number. Simply raising
the target cannot supply a new job when the available quarries
are full.

Hafts costs 50 wood and 75 food before civilization adjustments.
It improves the gathering interval for stone. Classic can already
purchase it through ordinary research. The productive crew rule
starts in Copper and normally waits for 12 workers. Test a threshold
of six for Hafts alone. Retain the higher rank for iron and gold,
the ordinary budget, the military emergency check and the threshold
for later stone technology. Use the actual research order.

## Selected cases

The four seats with the most qualifying queued observations before
Hafts were 56313 P2, 56318 P2, 56314 P2 and 56320 P1. Replace
`327899c62b` with `cfd3187f0e` on just that seat against the same
opponent as the quarry trial. All four first differences were Hafts
orders. At 20 minutes from the order, stone deliveries went from
2,607 to 3,113 and completed new towers from eight to nine. At
40 minutes stone went from 5,441 to 6,728, completions from 13
to 19 and worker deaths from 78 to 68. The army at that point fell
from 327 to 263, food deliveries fell from 94,509 to 87,115 and
the long-run raw military exchange fell on all four seats. One
win became an open game. These cases justify testing an economic
effect and checking its military cost on other maps.

## Registration for 56801–56824

Use the prior mirror at `a847ea817b` and `f5aeb018a3` in each seat
against the prior, all beginning in Prehistoric. Hold the games
through the end or 300 minutes. Keep unchanged seats and flag
any first change other than a Hafts order. Report both payment
times, stone deliveries, timing and number of tower foundations
and completions, pending guards short of stone and observed
coverage of metal crews in the following 5, 10, 20 and 40 minutes.
Compare army and civilian losses, food, metal, and Bronze timing.
Pay special attention to displacement of a military order and the
number of active stone workers.

Use the same paired whole-game measures as the quarry study.
Score wins, losses and open games at 150, 210 and 300 minutes.
Report mean and median of the map pairs and the change after
omitting each extreme, including both raw exchange and exchange
relative to usable production. Report a local gain separately
from any evidence of a stronger opening or stronger game.
