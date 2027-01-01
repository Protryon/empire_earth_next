# Finish a raid under tower fire

## Comparison set on 1 January 2027

Compare `db313b6ab4` with `d474d7b00b`. The only change to the
policy is [the raid handoff](../../data/ai/classic_lua/army.lua)
in `69ee54649e`. Keep all other orders including the
[storage rules](CLASSIC_MINE_UNLOADING.md). Play maps
64201–64224 from Prehistoric with Low and High in pairs, random
civilizations, ordinary Classic permissions and the same PGO
simulator. Play a mirror with the previous policy, then change
each seat separately against that policy. Check setup and traces.

The primary tactical measure is the number of soldiers in the
first exposed party killed in two minutes. Match the same IDs in
the mirror and the new game. Require matching movement and combat
through the decision. Report the members already dead at handoff
separately. Include one, five, ten and 20 minutes, recognizing a
new order can reuse a survivor. Report deaths and replacement
cost alongside damage to workers and combatants. Check guards,
the next departure and the home economy even when the original
raid is over. Record unmatched or truncated observations.

Keep all maps in the strength comparison regardless of contact.
Report wins, losses and games open at 150, 210 and 300 minutes.
Average each map's seat scores of +1, −1 or zero before computing
the overall mean and median. Compare population, worker deaths,
military losses and trade adjusted for resources used at the last
shared observation. Show the effect of removing a single map and
keep these results separate from the selected handoffs.

## What happened at the handoff

A party can run out of destinations while it still has an attack
order under a tower. In that case `why=nowhere` gave the group
back to the army immediately. The count in `back` said how many
soldiers changed hands. They could be on the other side of the map.

From Copper, if the party is more than 14 tiles from home with
a visible armed enemy building within 12 tiles of its center,
keep the group together and use the usual forced return. Do
this only when the group is marked arrived. Leave its artillery,
a recent volley or a breach in progress alone. A group can still
be released away from home after breaking contact. The old raid
cooldown starts once, at withdrawal.

### Selected replays

Search 167 archived seats through minute 150 or the result.
There were 92 releases for lack of a destination after reaching
Copper and more than 14 tiles from home. Take the first per seat
if by minute 105, irrespective of losses. Those 24 releases listed
488 soldiers. Within a minute 68 had died. Within two minutes
100 had died, 46 to towers.

Replay these starts by applying the new order to the corresponding
archived policy. Follow the **first actual difference**, which can
be a later party. Seventeen games matched throughout. In the seven
others the command changed at the handoff. All 147 members were
alive. Results track the same soldiers through unit upgrades,
including deaths after new orders. A worker kill requires a
matching hit in the tick of death. Costs use unit prices.

| Minutes | Parties | Killed by enemy | Lost to towers | Replacement cost | Sent out again | Enemy workers killed |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 7 | 46 → 3 | 21 → 1 | 3,635 → 190 | 29 → 30 | 12 → 0 |
| 2 | 7 | 75 → 7 | 29 → 4 | 6,205 → 490 | 82 → 132 | 14 → 3 |
| 5 | 7 | 88 → 37 | 36 → 14 | 7,300 → 3,090 | 84 → 138 | 27 → 26 |
| 10 | 7 | 96 → 62 | 42 → 15 | 7,870 → 5,210 | 86 → 138 | 46 → 57 |
| 20 | 6 | 106 → 88 | 42 → 13 | 8,655 → 6,700 | 65 → 115 | 66 → 66 |

Count a soldier once when it joins a later raid **or push**.
Before either order, two-minute losses were 58 → 3. Six parties
lost fewer members in two minutes. The exception was 62426 P2,
with two deaths becoming three. Its new game ended 13 minutes
after the decision, so omit it from both sides at 20 minutes.
All seven groups handed control back in 10 to 77 seconds.

Keep 62603 P1 separate. That case prompted the investigation.
The roster listed 31. A tower had killed two Phalanxes 969 ms
before release. Of the 29 alive, 14 → 4 died within two minutes
and 18 → 14 within ten. The clean code reproduced the instrumented
trial in all eight changed cases through their common end.

### Where it can still go wrong

At ten minutes, across the seven towns, worker combat deaths went
from ten to three and military exchange rose from +4,245 to
+10,770. The whole army killed fewer workers, 154 → 123. At 20
minutes, across the six remaining towns, worker deaths rose from
30 to 60. Military exchange rose from +6,850 to +7,410 while
exchange adjusted for resources used fell from +17,380 to +9,089.
At the last shared sample across all seven games worker deaths
were 44 → 148 and military exchange +17,925 → +9,910. These
samples span different lengths. They do not show a lasting
advantage for the towns.

On 62419 P1, after saving 31 extra soldiers for two minutes,
strategy sent 30 of the original party out again in a 32-soldier
push without guns just 57 seconds after the decision. This town
alone added 37 worker deaths by minute 20 and 92 by the shared
cutoff. Keep the withdrawal for its immediate effect and test
the reserve for that next departure separately.

Times are simulation milliseconds. In the town table `300` is
the shared end of each replay. In the party table `later`
counts deaths after a new raid or push, `again` counts members
given either order and `next_ms` is the first such departure
by the player, even if it takes no members of this group.

[Screened seats](results/classic_pace_withdrawal_archive.csv) ·
[First qualifying releases](results/classic_pace_withdrawal_selected.csv) ·
[Matched replays](results/classic_pace_withdrawal_traces.csv) ·
[Local contacts](results/classic_pace_withdrawal_nearby.csv) ·
[Surviving rosters](results/classic_pace_withdrawal_soldiers.csv) ·
[Party results](results/classic_pace_withdrawal_parties.csv) ·
[Next orders](results/classic_pace_withdrawal_orders.csv) ·
[Army and economy](results/classic_pace_withdrawal_towns.csv) ·
[Release code checks](results/classic_pace_withdrawal_check.csv)
