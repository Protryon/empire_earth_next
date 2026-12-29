# Paid improvements for the main army

## Question and test plan

Can Classic improve its largest fielded class and a separate battery
before a raid without cutting too far into recruitment or the next
epoch? Test `20c7d72434` against `97c1fe0065` with the same
[paid rules](CLASSIC_PAID_UPGRADES.md) for both sides.

Use 53201–53224 as fresh maps. Alternate Low and High resources in
pairs, random civilizations, Small Continental, 600 population per
player. Run all three games on each map from Prehistoric to victory
or minute 300. The first is a mirror of the previous policy. Change
each seat separately against the same opponent. Require identical
initial state, commands leading up to the change and checksums before
the first differing order. Keep unaffected pairs and time limits.
Use the map as the sampling unit.

First check the bills. Match every `army.primary` to an accepted
`next.cmd improve` for that seat, unit class, attribute and tick.
Check military losses at replacement cost, then their cost relative
to the two economies, along with worker deaths, army size and
strength, actual spending, unspent wood and progress through ages.
Compare the same game time on each pair. Inspect minutes 90 and 120
for early recruiting costs. Check outcomes at 150, 210 and 300,
including the mean, median, weakest quarter, bootstrap interval,
sign test and effect of omitting any one map. Improvements to the
battle exchange and ability to replace losses matter even when
many games remain open. A claim of higher win rate needs independent
outcome evidence.

The initial pilot on 53101–53116, restricted three-player games on
52401–52408 and the [Game 6 rematch](CLASSIC_GAME_6_REMATCH.md)
are development evidence. The pilot queried an empty `siege`
category. Its 29 earlier purchases in the two-player screen benefited
regular troops. Test a real battery separately as well.

## Rule

The [purchasing pass](../../data/ai/classic_lua/purchasing.lua)
checks every 15 game seconds from Copper, after emergency recruiting,
age conversions, tower range and worker research. Use normal
land games with job-based hiring and improvements enabled above Easy.
Count only owned units of the same class. A group qualifies at 12
soldiers or three of the same [anti-tower gun](../../data/ai/lib/tactics.lua).
The [unit API](AI_LUA_UNITS.md) groups both under `soldier`.

Try the battery first. Try range, attack and hit points, through
level two. Spend up to 15% of the group's replacement cost, or
35% on battery range. Keep the price of two citizens in food and
honor the normal building, upgrade and epoch budgets. Stop on the
first accepted order and reread the bank. The existing raid planner
can still order improvements separately.

[Tests](../../tools/classic_ai/primary_upgrade_tests.lua) check the
thresholds, mixed units, cooldown, reserves, refusals and switches.
