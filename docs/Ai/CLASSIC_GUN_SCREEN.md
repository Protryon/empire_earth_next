# Moving a threatened gun behind its escort

In three attacks with four guns each, all twelve guns were lost.
On 57904 seat 2, Phalanxes reached Catapults that were still firing
at a building. The army had escort orders. The target of the
counterattack had no move of its own.

## Tactic

In [siege.lua](../../data/ai/classic_lua/siege.lua), keep the existing
intercept. On a confirmed hit from an armed melee soldier of the
target player within three tiles, let one affected gun move behind
a nearby escort. Require an offensive land mission outside an active
battery line. Never use an older remembered hit to start a new move.

Choose the nearest qualifying soldier within four tiles on the side
away from the attacker. Require a weapon that can hurt that attacker.
Aim two tiles beyond the soldier. Require explored ground, a reachable
destination and room outside the firing ranges of known defenses and
visible armed units. This checks the destination. It cannot guarantee
the path or predict where a pursuing rider will go.

Only an accepted order marks the gun busy. Keep the move while it
still has the same objective and destination. A rejected order leaves
the gun available and the escort can still counterattack. Search
a playtest log for `fort.screen` to see group, gun, opponent, escort
and destination. [Order tests](../../tools/classic_ai/siege_tests.lua)
cover a second attacker, a blocked move and resuming control after
an arrival or a change of objective.

## Full game test registered before launch

Play Classic against Classic from Prehistoric on 58401–58424.
Use the previous policy in both seats for the mirror, then change
one seat at a time against the same opponent. The pinned comparison
is `65681ca4ee` to `1c8ddce466`. Only siege.lua changes during play.
It includes worker relief and leaves the amount of siege requested
unchanged. The playtest branch uses `aeb58e22dc` with the same
tactical code and the newer trainer location trace.

1. Validate the map settings, receipts, replay and common prefix.
   Check whether the first changed command is a withdrawal. Match
   the unit, time and destination. Keep unchanged seats in overall
   estimates and count how often the rule actually applies.
2. For each affected pair, start at that gun's first changed decision.
   Check survival of that gun and the losses and combat value on both
   sides at 1, 5, 10 and 20 minutes where available. Identify kills
   by the soldiers that reached the gun and any lost pressure on
   buildings. Separate cost during the fight from later replacement.
3. At the common finish report workers, troops, citizen deaths, metal,
   deposits less stock growth, military exchange and exchange adjusted
   for income less stored wood. Score results separately at minutes
   150, 210 and 300. Average the seats on each map before reporting
   mean, median, bootstrap interval and sensitivity to either extreme.
   Keep the first engagement distinct from the subsequent campaign.
