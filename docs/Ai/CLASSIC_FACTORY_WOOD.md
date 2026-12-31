# Paying for the first siege factory

Classic can put six Catapults on the shopping list for an assault,
pay for another archer and send the soldiers out without a single
gun. The missing purchase on 61015 was the building. A new rule in
[purchasing](../../data/ai/classic_lua/purchasing.lua) protects one
foundation's wood while a land army is hiring siege. Its price comes
from the player's own cost, including any civilization discount.
The order still has to pass the usual construction, site and
affordability checks.

## Fresh comparison

Fixed before the first game of this comparison on 31 December.
Compare `b3af92afa2` against `03e34a4bd8` on 61401–61424,
Prehistoric through victory or minute 300. Use the random
civilizations, balanced Low and High schedule, paid PGO executable,
ordinary Classic permissions and map scoring from the
[release comparison](CLASSIC_RELEASE_COLUMNS.md). Start with a
control with the previous version on both sides, then substitute
the new version in each seat in turn. Keep unaffected cases.
Use the paired map for inference, count unfinished games as zero,
and identify any interrupted simulations.

Measure the times of the first foundation and first accepted gun
order, reporting missing events as well as paired means and medians.
Count land attacks with at least two guns and track what the guns
hit in ten minutes. Check for costs to civilian staffing, fishing
and the next ages. Keep the raw military exchange, the exchange
adjusted for production, deliveries excluding accumulating wood,
worker deaths, surviving force and map results at matched times.
The six earlier examples are selected for diagnosis and do not count
toward the new comparison.
