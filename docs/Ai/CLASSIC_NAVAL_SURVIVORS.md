# Finish the ships a patrol has found

When an enemy disappears, the [offshore search](CLASSIC_FINAL_TARGETS.md#finding-the-last-warship)
can send an idle warship exploring. A ship can fire on its own as it
passes a target. In one late game it sailed away with several enemies
still on the same patch of water.

## Selected game

On [54002 in the second seat](CLASSIC_TRAINING_FORECAST.md), the
winner took 266.65 minutes to finish. The other player spent at least
the last 102 minutes without a land worker or building. At minute
180 it had no fishing boats and three Bronze galleys. They died
at minutes 182.41, 228.72 and 266.64 at (109, 55), (109, 56)
and (111, 56). The winning navy brought a Dreadnought, then a
Bismarck and finally a Leviathan to the same spot.

At `c5b94c1a82`, [the scout controller](../../data/ai/classic_lua/explore.lua)
orders the patrolling ship to attack a visible enemy ship or fishing
boat already within its live gun range. It checks the target type,
weapon compatibility and any pause on attacking there. This uses the
existing [final search](../../data/ai/classic_lua/strategy.lua)
for one remaining opponent whose town was located, with no remembered
buildings or urgent defense. A land scout cannot take this order.
The [tests](../../tools/classic_ai/scout_patrol_tests.lua) include
a ship on the range boundary, a hidden vessel, a busy scout and a
target its weapon cannot hurt.

In the replay from Prehistoric the first changed command at 171.75
was the Dreadnought's accepted attack on galley 16779732. The same
ship sank all seven remaining galleys between minutes 172.18 and
174.10. The game ended at 174.10 with the same winner. The 92.55
minutes saved are specific to this game.

## Fresh scope check

Use 54101–54112 against `59b4a411ac`. Play a control mirror and
change each seat independently, through 300 minutes or a result.
Use the frozen PGO simulator, Small Continental, Medium, Standard,
random civilizations, Prehistoric, 600 population per player,
six Low and six High starts. Check for controller errors, earlier
changes before the final search, a patrol pulled into a losing fight,
a lost win, and new stalls after the opponent's town falls. Compare
orders to the mirror. Record the time of the first changed command
and who attacked whom when an order changes. A game with the same
orders checks scope only. Keep the selected previous games separate.
