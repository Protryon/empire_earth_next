# Paying for Trebuchets while saving for Renaissance

One payment can convert the guns already on a march. At two Catapults
that is 35 wood and 35 gold per gun in the observed games. If the
factory is available, Classic will now pay the full price from its
stock while reserving gold for Renaissance, provided it recently
delivered the gold price in a minute. This lets an assault benefit
from the research before the age changes.

The exception in `42edf84a83` is limited to ordinary land play with
work-based hiring in Middle Ages, at least two convertible Catapults,
and an otherwise affordable Trebuchet investment blocked by the gold
reserve. The live price determines the threshold. A missing balance,
Irrigation commitment, disabled technology, busy producer or refusal
can still prevent a purchase. `siege.convert` records the budget
decision. Check the accepted research command and `line.paid` for
the actual order. A successful order also needs time to finish.

## Fresh comparison

Fixed before starting the new games on 31 December. Compare
`42edf84a83` with `f706dba074` on seeds 61201–61224, Prehistoric,
random civilizations, balanced Low and High by the standard panel
schedule. Use the same paid PGO executable, data and permissions as
the [release comparison](CLASSIC_RELEASE_COLUMNS.md). Run the
previous policy in both seats, then change one seat at a time through
victory or minute 300. Retain the games in which nothing changed.

The immediate questions are whether the research is paid earlier,
whether the guns actually benefit and how much Renaissance moves.
Measure games at the same time, record cases still waiting for the
age and use paired timing only where both reached it. Compare the
formation's fire and losses separately from the whole economy.
Keep raw exchange, production-adjusted exchange, living force,
workers, worker losses, stock growth and map results. For the two
seats combined use the map as one observation, report mean and
median, keep unfinished results at zero and identify interruptions.
The earlier games below are deliberately selected diagnostics and do
not belong to this comparison.
