# Game nine ships

## Renaissance galleon sound

The player selected a Renaissance galleon at game time 6,499,059 ms and
mentioned a sound mismatch at 6,529,064 ms. The log records orders and chat,
so the specific sound the player heard is uncertain.

The model has sails and oars. Its movement animation used the paddleboat
loop from the Copper and Bronze galleys. It now uses the Imperial galleon's
sail-and-oar loop. The captain voices, cannon shot and other ships are unchanged.

Run `python3 -I tools/eedata/eedata.py check` to validate the table links.
To check by ear, select a stationary Renaissance galleon, send it through
open water and then order it to fire. The new loop should play while sailing.

## Ships circling a shared dock rally

The game nine orders at 5,224,619 ms sent four docks to the same rally
point. Each dock handed new ships a separate move order. The placement
search allowed other movable ships to pass through that point. A ship
already on its way had no reservation, even for another dock finishing
on the same tick. After one ship arrived, the rest kept steering around
it and turning back toward its centre.

The regression uses Large Islands seed 833845691 and the four dock sites
at (69,53), (57,36), (61,36) and (64,38). It starts in the Dark Age,
places the docks, sets one rally at (67,63) and pays to train three
Byzantine galleys at each. This isolates the order with no enemy pressure.
The original playtest had earlier launches and combat.

Run `python3 -I tools/path_rally.py --exe build/rust/debug/ee-sim` from
a checkout with the game data installed. The test checks that all twelve
galleys get distinct points, finish their orders within 360 game seconds
and stay near the rally with room between hulls.

The dock now checks the owner's stationary warships and the destinations
of ships already underway. It includes pending launches from the same tick.
The existing terrain search continues to another legal position when a
ship needs that space. The minimum centre spacing is the average of
the two ships' outer collision sizes. The check runs once per inherited location order.
Ships keep their usual steering and combat behaviour. Transports, fishing
boats, submarines and manually issued movement orders use their existing
rules.

| Four docks, three ships each | Distinct destinations | Finished by 360 seconds |
| --- | ---: | ---: |
| Original behaviour | 1 | 1 of 12 |
| Checking ships already on the player list | 5 | 5 of 12 |
| Including pending launches and using the active destination | 12 | 12 of 12 |

With the fix the last order ended at 263.34 game seconds. The closest pair
finished 1.957 tiles apart and the largest distance to an assigned point
was 0.049 tile. An extra run to 600 game seconds confirmed the original
eleven ships continued to circle. Simply allowing a ship to stop alongside
a friendly hull left two ships only 0.044 tile apart. That trial was dropped.

A longer check added seven paid ships to the first dock's queue,
matching the extra orders before the player selected all four docks.
All 19 ships finished by 746.53 game seconds with at least 1.957 tiles
between centres. Both checks used the same terrain.

Run `cargo test -p ee_sim --features test-rng --lib -- new_warship the_placement_turns`
for the pending launch, stationary ship and placement checks. No message
or save fields changed. Rally destinations affect the simulation, so all
peers in a multiplayer game should use the same build.
