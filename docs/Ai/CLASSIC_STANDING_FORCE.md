# Replacing missing troops

During [Yellow's Industrial saving gap](CLASSIC_GAME_4.md), Classic
paid for 54 citizens and no military units in 14 minutes 48 seconds.
The new production pass can train even without an attack request
or visible enemy. In the [focused test](../../tools/classic_ai/standing_tests.lua),
Yellow's recorded income supports 35 grenadiers. With an idle barracks
and 24 troops, it starts one while saving for WWI. This isolates the
decision. The original 2v1 has not been replayed.

The [Bronze funding tests](CLASSIC_DARK_FUNDING.md) follow the
cost of this rule through a long defense. They compare five ways
to limit replacements while saving for Dark.

## The standing order

From Bronze through Industrial, the [land recruit rule](CLASSIC_LAND_RECRUITS.md)
lets a trainable escort take the place of a field weapon in the
preferred land slot. The separate ranged engine target remains in place.

Classic checks every five seconds from Bronze through Industrial
in land games using job-based hiring. It needs 12 workers and
three free slots and leaves food for two citizens. At full income
the targets begin at 24 phalanxes, eight riders and four catapults.
Each age adds four places in the line. A quarter of the population
cap limits the total. Each of four rounds allocates line troops,
then cavalry, then one ranged engine from the same six windows of
income. A window covers the last 60 AI steps. A stockpile alone
cannot raise the target.

Existing armed land troops and paid military production count toward
the total. Living and paid units of each chosen class count toward
its share. A missing producer, an obsolete class or a shortage can
lower the target. The first affordable deficit gets one idle producer
ahead of the normal queue. Artillery needs 12 troops in the field.
Only successful orders consume an existing request or charge new
demand. Look for `army.refill` in the game log. Ordinary recruitment
can still take the army above the target.

## First results

[Sixteen paired games](results/classic_standing_force.csv) compared
this change alone with `a32414effa` on 1951–1958, both seats. Each
game started in Prehistoric and changed one Classic player at Copper.
The first purchase changed orders in 11 games. Across their first
[15 minutes after intervention](results/classic_standing_response.csv),
field strength rose from 3,852 to 4,979 troop-minutes.

At matched times up to 150 minutes, citizen combat deaths fell from
1,079 to 787. Workers rose from 1,779 to 1,933. Military exchange
fell from +70 to −40,820 at list prices. Gun losses rose from 48
to 77. [Paired effects](results/classic_standing_force_effects.csv)
show that leaving out any one map preserves both the worker gain
and the military cost. The median map gained 10.25 workers per seat
and lost 1,800 in military exchange. Protecting the additional
troops and measuring whether they arrive together are open questions.
The [first battle replays](CLASSIC_FIELD_COLUMNS.md) compare these
departures with the same forces given extra infantry or guns.
