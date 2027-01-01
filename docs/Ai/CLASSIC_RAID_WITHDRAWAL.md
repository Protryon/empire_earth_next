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
