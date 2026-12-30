# Keeping a well-fed town's hunters near home

## When to change jobs

A new hunt can take a citizen up to 45 tiles from home. An animal
can wander or flee, taking a hunting party past a tower. In the
normal spear economy from Copper, limit **new** hunts to the 16-tile
core when both conditions hold.

* At least twelve completed fields have a gatherer assigned. This
  matches the maximum number of hunting slots. Count fields, not
  workers on the same plot.
* Food in store covers all three tiers of the purchasing plan,
  including the full lowest tier.

[Resource selection](../../data/ai/classic_lua/resource.lua) and
[worker demand](../../data/ai/classic_lua/econ.lua) use the same rule.
Leave existing orders alone. Reopen longer hunts at the next assessment
if fields or stock fall short. The rule excludes automatic fields,
deathmatch, Prehistoric and Stone. The `hunt.local` message records
changes and both food amounts. The [herd tests](../../tools/classic_ai/herd_tests.lua)
exercise the boundary.

## Selected cases

In the earlier conversion study, both seats on 56018 sent hunters
past towers long after their farms were running. Repeat both of those
games plus 56004 seat 1 and 56024 seat 2 with `8aafade99e` against
the same opponent. The two other games were unchanged. Across all
four pairs, hunters killed by towers fell from 185 to 7 and all
deaths classified as hunting fell from 294 to 36. Land citizen deaths
fell by 107. Other jobs absorbed much of the difference.

Food deposits fell 0.23% and resource use fell 2.55% at equal time.
Armies grew by 60 and one in the two changed seats. One win became
unfinished. A single selected map does not establish a general gain.

## Test registered before 56601–56624

Compare `61ec924398` against `720cc39785` on 24 new maps. Start in
Prehistoric. Play both seats and a reference mirror to minute 300
or game end. Keep the same tower conversion and mine placement
rules in every game.

1. Check when the restriction is active, what changed first, how
   often it reopens and whether it prevents long assignments. Compare
   completed and staffed fields, food stocks and deliveries, workers
   and new orders at five, ten and twenty minutes after the change.
2. At the common end count hunting losses, tower losses, all other
   jobs and all land citizens killed. Check for losses displaced to
   other work and for food shortages or stalled armies. Show the
   most affected maps separately.
3. Average the two seat differences for each map. Keep unchanged
   cases and report means, medians and sensitivity to removing
   either extreme. Check spending, metal, army, raw military exchange
   and exchange adjusted for production after stored wood. Show game
   outcomes through minutes 150, 210 and 300.
