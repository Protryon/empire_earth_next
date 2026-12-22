# How many citizens can Classic put to work?

## Why the old rule kept buying

The [third playtest rematch](CLASSIC_SINCE_GAME3.md) with the
shipped scripts had a population cap of 540 and
`citizen_k=450`. In `ab0824fb50` the
[unit manager](../data/ai/classic_lua/units.lua) started the
target at 45% of the cap. It could raise that number to fit the
untapped resource sites, up to the personality ceiling, 70% for
Balanced. Even if it lost every field and mine, the target was
still 243 workers. Its worker count includes fishing boats.

At minute 81 there were 114 citizens on land. At 109 there
were 171. In between, the town [ordered 75](classic_workforce_cost.csv)
at 50 food each, consuming 3,750 food. That is gross spending
on accepted orders. It covers growth and replacements. Sixty-two
purchases left less than 30 food. In seven steps eight subsequent
training orders failed the affordability check. Other costs can
also cause a refusal.

At 104:13.187 the town received 15 food and had 60. At
104:13.415 it paid for citizen tech 1074, leaving 10 food,
7,126 wood and 30 iron. The very next command failed to train a
Short Sword, tech 4023. It costs 30 food and 30 iron. The town
had enough of both before buying the citizen.

The [16 shipped Low seats](classic_workforce_old.csv)
ordered 4,994 citizens. Of those, 1,551 were in orders that
left less than 30 food. On 879 of 2,233 planning reports the
AI had at least 400 wood and at least ten more woodcutters
than requested. These reports run roughly once a minute. The
thresholds describe the observations.

There is a second use of the population cap. Every 30 seconds
the [army manager](../data/ai/classic_lua/army.lua) compares
citizens, fishing boats and outstanding worker requests with
the population share. On 507, 508, 510, 516 and 519 it issued
44 accepted delete commands for 46 workers. All 44 were
followed in the same step by a population count more than
50 below the cap. On 508 at 94:39.368 the removed unit was
cutting wood. The population immediately afterwards was
287 of 540.

The counts use the whole games and one test seat per map.
The [reader](../tools/classic_ai/pilots/recovery/labor.py)
pairs each announcement with the actual deletion command.
A citizen order is an accepted queue addition. Cancels and
unpaid requests removed by the AI are reported separately.
