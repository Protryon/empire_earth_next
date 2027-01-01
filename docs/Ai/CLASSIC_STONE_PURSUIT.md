# Bring Stone guards back from tower fire

**Enable the distance check.** In 25 fights where the first different
order named the returning soldiers, 45 of those soldiers died to towers
in the next two minutes under the old orders. With the recall, none did.
The same soldiers scored 89 kills before and 91 after. They killed ten
fewer workers. The gain here is in keeping defenders alive.

## When to turn back

Classic already knew how to avoid pursuing a target under tower fire
in Copper. A Stone defender could keep picking the next enemy and follow
a retreat all the way into an enemy base. The new rule is for Classic
Stone land defense outside Deathmatch. It keeps Stone's usual sight
radius. It applies to a defense group and to the town pool.

* Check the guard's center against **both** its post and its home.
  Keep fighting normally within 14 tiles of either.
* Farther away, check known tower cover. Keep defending an overrun
  post. Only screen a covered target more than 16 tiles from home.
* Answer an exposed enemy within six tiles of the post. Otherwise
  clear the pursuit and send the available defenders one leg back
  toward their post. Leave soldiers committed to other actions alone.
  Keep a matching move in progress.

See [the movement rule](../../data/ai/lib/groups.lua) and
[tests for a pursuit, the two boundaries, a threatened post, a pool
and an attack](../../tools/classic_ai/guard_fire_tests.lua).
The rule never buys units or starts an attack.

## How we selected the fights

The [survey](results/classic_pace_stoneguard_survey.csv) contains 167
Classic seats from five earlier paid comparisons. For each, look for
a Stone military death to a tower at a logged distance of at least 25,
within three game minutes of a defense dispatch. Exclude members of
the tracked raid and events after the first push. Use the first such
loss through minute 80. The latest was at 75:02. This is a search for
likely trouble. It does not prove the dead soldier had been a guard.

There were 56 qualifying seats. Try 21 first and then the other 35.
Keep the original discovery case on 62503, seat 1, separate. In the
files, `first` is that case, `tested` and `extra` are the two groups,
and `survey` combines those groups. The candidate replaced the selected
seat only. Each comparison started in Prehistoric with the same opposing
scripts and the same PGO engine. Runs end at minute 98, or 87 in the
discovery case. [Seven control replays](results/classic_pace_stoneguard_check.csv)
reproduced the recorded checks and events.

An initial version screened protected targets even when the defenders
were close to the post. It changed 28 of 56 runs. Two minutes after the
first change in the 22 with an immediate recall, the 183 listed soldiers
lost 135 members before and 97 after. Across all 28 towns at twenty
minutes, citizen deaths rose from 252 to 291. The six without a recall
on the first changed tick accounted for 63 additional deaths. That was
reason to examine the effect of filtering targets without ordering a
return. We moved the distance test ahead of target selection.

[Initial comparisons](results/classic_pace_stoneguard_trace.csv) ·
[First orders](results/classic_pace_stoneguard_members.csv) ·
[Soldier outcomes](results/classic_pace_stoneguard_combat.csv) ·
[Town outcomes](results/classic_pace_stoneguard_town.csv) ·
[Initial paired differences](results/classic_pace_stoneguard_effect.csv)

## Check the distance rule

Repeat the 28 affected seats and the discovery case with the distance
rule. This is a follow-up on selected failures. We did not replay the
28 unchanged seats a second time. All 28 in the follow-up changed.
The first difference can move later when selection near the post stays
untouched. Compare each version with its control at its own first
difference. The two versions' control totals can therefore differ.

For the 25 with a recall on that tick, follow the same 215 soldiers
on both sides, including replacement IDs after upgrades. Count
enemy-caused deaths. Kills require a hit from the roster on the death
tick. A soldier who dies on a later raid still counts.

| Outcomes after two minutes | Old | Distance rule | Mean change per fight | Median change |
| --- | ---: | ---: | ---: | ---: |
| Soldiers lost | 166 | 110 | −2.24 | 0 |
| Lost to towers | 45 | 0 | −1.80 | −1 |
| Listed replacement cost | 9,960 | 6,600 | −134.4 | 0 |
| Enemy units killed | 89 | 91 | +0.08 | 0 |
| Enemy workers killed | 38 | 28 | −0.40 | 0 |

Sixteen fights lost fewer guards to towers, nine tied. Total deaths
improved in 12, tied in 12 and worsened by one in the remaining fight.
After five minutes deaths were 180 and 134. After twenty minutes, on
the 24 with enough time, deaths were 205 and 188. The large reduction in
immediate losses buys time to fight again.

Include all 28 towns when looking for side effects. At five minutes,
citizen deaths fell from 87 to 63 and military exchange improved by
5,010 in total, median +120. At twenty minutes, 27 towns had full
follow-up. They lost 221 and 191 citizens, median −1. The first group
still lost 22 more, the later group 52 fewer. Total military exchange
improved by 6,130 with a **median of −20**. Adjusting for net resource
use put the median at +50. At the end of these short runs, the army
count was lower by a median of four. Preserve the tactical improvement
and check the wider effect on fresh maps.

Town samples use the last shared half-minute report before the change
and the last one at or before the endpoint. Net use equals deposits
less stock growth. The exchange adjustment uses each town's nonnegative
net use. The 300 row means the common end of the runs. The discovery
case and the three fights without named soldiers on the first tick
remain visible in the files.

[Follow-up comparisons](results/classic_pace_stonereturn_trace.csv) ·
[First returns](results/classic_pace_stonereturn_members.csv) ·
[Matched soldiers](results/classic_pace_stonereturn_combat.csv) ·
[Both towns](results/classic_pace_stonereturn_town.csv) ·
[Paired means, medians and tails](results/classic_pace_stonereturn_effect.csv)
