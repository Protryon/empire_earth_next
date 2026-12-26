# What Classic can learn from Age of AI

The first idea worth trying is to **change the next few purchases to
fit the enemy army**. Keep Classic's targets for income, replacement
time and the number of soldiers on hand. A town facing a cavalry screen
and one facing infantry behind catapults need different reinforcements.

The [port ledger](../../data/ai/ageofai/UPSTREAM) describes a partial
update from 0ac6495 to 7a17182. This review uses Grille's
[upstream source](https://github.com/Grille/Empire-Earth-Age-of-AI/tree/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai)
at f34b1e23. A loss by the Lua player tells us little about routines
missing from the port or disabled in its [settings](../../data/ai/ageofai/settings.lua).
The experiments below implement the ideas independently and keep both
sides on Classic. Only the candidate side gets the change.

## What Classic already uses

There is a second port in [the shared tactics library](../../data/ai/lib/tactics.lua).
Classic [turns on the pool](../../data/ai/classic_lua/main.lua), which
organizes idle soldiers at home. The library also has optional rules for
comparing forces, limiting pursuit, focusing fire, picking a safer post,
pulling wounded soldiers back and dealing with artillery. The original
[mirror tests in section 8.86](AI_RESEARCH.md) found that saving soldiers
didn't reliably win games. Classic has since gained its own
[siege handling](../../data/ai/classic_lua/army.lua). Enabling the library's
siege option would bypass part of that logic. Test the individual decisions
against the current player before changing those switches.

The [weapon query](CLASSIC_WEAPON_FACTORS.md) now exposes the simulator's
damage percentages to both AIs. This fills the port's gap for transport
threats. Classic can use the same data to weigh reinforcements and decide
which tower attacks to abandon.

## What to try, in order

1. **Buy against the next fight.** Upstream [values a batch of each
   candidate](https://github.com/Grille/Empire-Earth-Age-of-AI/blob/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai/armies.c#L2340-L2372)
   and [compares the gain per resource](https://github.com/Grille/Empire-Earth-Age-of-AI/blob/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai/armies.c#L2453-L2537).
   The port has a [fight estimate](../../data/ai/ageofai/stats.lua),
   switched off by default, and lacks this purchasing step. The
   [equal-price tests](CLASSIC_RESERVE_CHOICE.md) found the strongest
   gain against Dark Age attacks. Start with the flexible slots in
   [standing reinforcements](CLASSIC_STANDING_FORCE.md). Protect the
   minimum line, artillery, builder and citizen budgets. Test the same
   budget on a fixed archer order as a control.
   In the [early tower tests](CLASSIC_SAMPSONS.md), adding five more
   Sampsons in place of macemen cost 350, increased casualties and
   left more barracks standing against a single guarded tower.
   In the [next purchases for eight small armies](CLASSIC_TOWER_BUDGET.md),
   one ranged weapon beat a Ram and two archers in seven-minute fights.
   A short cutoff reversed the result for the rear Barracks.
   [Choosing the gun's escort](CLASSIC_TOWER_BUDGET.md#choose-the-escort-from-the-defenders)
   from the defenders' weapons took 159 of 384 mixed positions
   against 141 for the better fixed escort. The test assumes full
   knowledge of the guard. In [544 battles based on live sightings](CLASSIC_GUARD_SIGHTINGS.md),
   one map accounted for 89% of the gain from two minutes of memory.
   Test changes in assignments when the defenders come into view.
   Classic now [funds a second attack's guns](CLASSIC_SECOND_BATTERY.md)
   if it has the soldiers but the first pair is elsewhere. The
   additional siege improved the attack and left a problem to solve
   with keeping the guns alive.
2. **Compare the approaches to two targets.** The port's
   [army](../../data/ai/ageofai/army.lua) uses both visible danger and
   places where the army took more damage than it dealt. Upstream
   [compares routes to different buildings](https://github.com/Grille/Empire-Earth-Age-of-AI/blob/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai/armies.c#L417-L440).
   Classic's [raids](../../data/ai/lib/groups.lua) prefer the newest
   reachable worker sighting away from known towers. A spot can stay
   in memory for a long time if nobody revisits it. Compare the trip
   and likely reward, send a scout to refresh stale sightings and
   log the tower or army that turned the raid back. Upstream's
   [separate rule for the source of incoming fire](https://github.com/Grille/Empire-Earth-Age-of-AI/blob/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai/armies.c#L464-L492)
   is disabled. The [simulator](../../crates/ee_sim/src/ai/units_state/danger.rs)
   already remembers bad trades for about 20 game minutes.
   Classic now [reacts to building fire](CLASSIC_TOWER_RECALL.md)
   when a small army has no siege support. This saved soldiers in
   every one of 32 short comparisons. The cost on new maps was
   leaving some productive worker raids unfinished.
3. **Give a mine raid a specific job.** The port's [detachments](../../data/ai/ageofai/detach.lua)
   distinguish a quick attack on miners, reconnaissance and a force
   that can stay to secure the site. The switch `mine_raids` is off.
   For Classic, value a halt in enemy iron or gold deliveries even
   when the raiders cannot stay. Separately ask whether a safe route,
   escorts and a drop-off are available for our own miners. Verify
   actual [delivery interruptions and recovery](CLASSIC_RAID_ENGINES.md).
   A dead outpost with no recent deliveries is a poor target.
4. **Resupply a siege in groups.** The disabled [mass module](../../data/ai/ageofai/mass.lua)
   can hold distant reinforcements for five soldiers, then three after
   two minutes, then release the rest after four. It also limits how
   far a soldier can chase away from the formation. In
   [544 matched fights](CLASSIC_SIEGE_PURSUIT.md), rallying free
   escorts to their own guns saved 393 attackers. Classic now pairs
   that order with ranged focus fire. Together they saved 592.
   Giving a gun the same pursuit limit as a soldier cost the attack
   firepower.
   [Intercepting cavalry](CLASSIC_CAVALRY_CONTACTS.md) before
   returning to the guns saved weapons on open ground but could
   draw the escort under newly visible towers. A group can issue
   orders before the tower reaches building memory.
   Next test the arrival of reinforcements while the original escort
   is still alive.
   On [74 actual marches](CLASSIC_MARCH_ESCORTS.md), the 11 groups
   with the smallest escorts relative to their guns lost 29 of 30
   weapons. Every one was at the same epoch as the opponent or
   behind. Compare reinforcement orders at the same decision.
   In the [first tests at home](CLASSIC_RAID_REINFORCEMENTS.md), sending
   a productive raid to help the guns could cost most of its kills.
   Soldiers from a raid that had already given up made good escorts
   on the one map where that happened.
   [Changing the destination](CLASSIC_WALL_OBJECTIVES.md) saved
   two guns on the problem map but left fewer workers dead on
   three other maps combined.
   Keep an immediate response for a lone gun in reach at home. The
   [counterattack trials](CLASSIC_COUNTERATTACKS.md) show the cost
   of making every defender wait.
5. **Count the screen before committing riders.** The port already
   enables [counter-fire](../../data/ai/ageofai/tactics.lua).
   Upstream [groups nearby guns and counts their defenders](https://github.com/Grille/Empire-Earth-Age-of-AI/blob/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai/counterfire.c#L1-L32).
   Classic already [flanks](CLASSIC_CAVALRY_FLANK.md). At issue is
   whether the riders can get through, and when to call off a failed
   run. Repeat [screened sieges](CLASSIC_SCREENED_SIEGE.md) against
   four to six catapults with spears between the riders and the guns.
   Track shots prevented, time to first kill and rider cost.
6. **Hold archers behind a closed wall.** Upstream's
   [wall posts](https://github.com/Grille/Empire-Earth-Age-of-AI/blob/f34b1e23a29a8cf638c44d6c19156e9c00bce35b/dll/ai/wallposts.c#L1-L24)
   check that the wall blocks a short walk, keep firing positions
   clear of automatic gates, and release defenders when the enemy
   comes inside. [Testing a finished section](CLASSIC_WALL_POSTS.md)
   found a narrow gain against Pikemen at an untowered wall. Waiting
   hurt against siege with towers in front. A gate, a breach and
   moving shooters along a wall each need separate testing.

## What counts as evidence

Compare the same attack and the same price first. Then test whether
the player actually sees the threat, has a producer and the right
income, makes the purchase, and delivers the troops in time. Measure
local kills, losses, holds and output alongside citizen deaths, deposits
and their lead, age timing, army strength and game outcomes. Count maps
and repeat draws separately. A tactical gain is worth recording even
when a long game ends differently.
