# Keeping distant crews alive as the town grows

## Decision before confirmation

Compare Classic at `153dd2fa8d` with [the farm release](CLASSIC_FARM_TRANSITION.md)
at `0b94d03296`. Keep all results, including collapses and games that
remain open. Keep the player's map and all development seeds out of
these comparisons.

1. In Standard land openings using job-based hiring, from Copper
   allow workers up to 60% of the working population cap, bounded
   by the personality's maximum without reducing the prior share.
   The target remains reachable jobs plus boats and twelve spare
   residents. Use the same percentage at the military retirement
   check. Leave military demand and every actual population cap alone.
2. After the first crew on a mineral, require a functioning tower
   covering the site or two healthy soldiers within ten tiles for
   another job more than 40 tiles from home. Keep using this rule
   after Bronze. From Dark include stone. Troops moving through or
   attacking do not qualify as a garrison. Idle troops and troops
   on patrol do. Site and approach safety checks still apply.
3. When requesting or paying for mining research, check current
   permission. This fixes a repeat request after a change of age.
   Keep the original five-minute delay between mining requests.

### Two-player strength

Use 52501–52524. Repeat the [same setup](CLASSIC_FARM_TRANSITION.md#test-plan)
with a previous mirror and both changed seats, 72 games on Small
Continental. Use Standard Low and High, 12 maps each, Medium
difficulty and random civilizations. Each player starts with a
population limit of 600. The primary outcome is margin at victory
or minute 300, with open games scoring zero. Pair seats within maps.
Report 150 and 210 minutes too. Give the median, mean, direction counts,
weakest quarter, two-sided sign test, map bootstrap interval and
leave-one-out range.

Measure military strength, workers lost to enemies, metal deliveries,
raw and income-adjusted exchange and net deliveries after stock
growth at the shared endpoint. Inspect weak seats, reversals and
whether any gains are unused wood.

### Employment in three-player games

Use a separate set of 16 Medium Continental maps, 52401–52416.
For each seed run four 150-minute games. Use both 1,200 and
1,800 total population, giving each player 400 or 600. At each
limit compare the previous and candidate scripts in restricted
Blue. Both opponents always use the previous scripts. Examine
the per-map difference between these two policy effects. Use the
Game 6 civilization on even seeds and normal premade selection on
odd seeds. Use High resources for remainders 3 and 0 modulo four
and Low otherwise. This balances resources within each group.
Differences between civilization groups are descriptive because
their maps also differ.

Check the initial stocks, upgrades, players, population, opening
world and RNG, unchanged opponents and ticks before the first
different order. Count an unchanged game as a pair. Require whole
game agreement for such pairs. Identify script errors explicitly.
Do not combine three-player and two-player results.

At minutes 90, 120 and 150 compare land workers, army, combat strength,
food, iron and gold. The main economy measure at minute 150 is the
sum of census credits less positive stock growth for each resource.
It includes replacement spending. Check this against civilian deaths
on the map, mining deaths and the army. The safety measure is enemy
kills of citizens at all land jobs including idle workers.
Exclude garrison removals. Compare the same clock only when both games
reached it and report missing pairs. A higher worker target should
let a crowded town support more troops without a large rise in losses.
Require a credible improvement in employment or safety with no clear
loss of fighting strength before adopting the combined default.

Use the same build and tracing for all runs. Fix the settings and
seeds before starting. The extra limit and the previous scripts are
experimental controls, never inputs to a strategy rule.
