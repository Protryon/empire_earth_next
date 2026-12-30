# Can the town fund the army and its next age together?

## A lost source of gold

On [53814 in the first seat](CLASSIC_JOB_HANDOFF.md), a town with
a strong army lost two gold crews. It requested Dark at minute
79.6 and then paid another 3,795 gold for soldiers without funding
the advance. Holding back more gold is risky in a losing fight.
Try buying ordinary infantry with a different metal first.

## Decision and limits

At `ec5db3effe`, [purchasing](../../data/ai/classic_lua/purchasing.lua)
compares the cost of the next advance plus four ordinary recruits
with the same bill using four phalanxes in Bronze or Dark, or four
pikemen in Middle. For each resource, divide the missing amount by
credits in the last minute and round the time up to a whole second.
The last resource to arrive sets the estimate. Treat a shortfall
without income as an indefinite wait.

Check every ten seconds for the Standard land plan, only with a
gold recruit and a paid next age available in the rules. Require
a finished producer, a current class and four recruits' food and
iron already in stock. Change the ordinary preference if the second
bill comes due at least fifteen seconds sooner. Keep paid units,
existing specialist requests, siege slots and the gun infantry
transition. The rule neither reserves funds nor orders four soldiers.
A change can affect more than four later purchases. Log the decision
as `army.substitute`. The [recruit tests](../../tools/classic_ai/land_recruit_tests.lua)
include exhausted mines, a shared food constraint, a missing producer,
the age limit and the fifteen-second boundary.

## Fresh comparison

Use the [release protocol](CLASSIC_ROLL_PROTOCOL.md) against
`110c871f15` on 54001–54024. Start in Prehistoric on Small
Continental, Medium, Standard, random civilizations, 600 population
per player, twelve Low and twelve High starts. Use the same PGO
simulator for the control mirror and each replacement. End on a
result or at 300 game minutes. Keep open games unresolved.

Check the first substitution on each affected seat. At five and
twenty minutes compare actual gold and iron paid for soldiers,
troop numbers, military strength and age. The main question is
whether the change frees gold for development while keeping enough
soldiers in the field. Check Dark and Middle arrival, including
towns that do not reach them. Check the danger of trading a diverse
force for troops the enemy can counter. Compare losses, worker
survival, raw military exchange, exchange relative to production
after growth in stores and matched results by map. Record both the
mean and median, sensitivity to one map, the weak end of the
distribution and the cost in unused resources. Keep development
games separate from these results.
