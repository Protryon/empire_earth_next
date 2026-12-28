# Can Classic launch what it buys?

The [fleet population check](CLASSIC_FLEET_POPULATION.md#fresh-maritime-games)
found a new failure on 48407. Italy and Japan paid for carriers,
then spent the remaining metal on ground units. Both asked for
fighters but neither had a single armed spacecraft after 75 minutes.
An empty carrier can do very little for an army.

Reserving the price of one requested fighter through the purchase
of its carrier produced a fighter for both players. Each stayed
inside. The simulator reports a space fighter in the soldier list.
Classic admitted parked planes from the air list only. Including
parked fighters formed actual groups. Their move requests then
failed with `cannot_do`. In the old engine, across 48407, 48408
and 48308 we watched 20 distinct space fighters remain parked.
On 48108 and 48308 three Nebulas also stayed at their airports.

## Checks before rollout

Separate three questions on those development games.

* **Production.** With the same engine and group logic, does
  protecting one fighter turn an empty carrier into an equipped one?
  Price the requested pair once. After carrier payment protect only
  one fighter. A paid or live combat ship ends the reserve. Limit
  this to Space Age Deathmatch on a space map with a dock planned.
* **Recruitment.** Do parked planet fighters join groups? Repeat
  with the soldier roster change alone and with the new price.
  Check the selection of land passengers separately.
* **Execution.** Can an aircraft receive a flight order inside
  its base and get onto the map? Compare both engines with the
  same scripts. The group code knows how to set both flight queues.
  Check the Lua admission rules with the actual game commands
  for moves, ground attacks, visible targets and exploration.
  Recheck fog, ordinary cargo, disabled aircraft and invalid bases.

## Fresh starts

Freeze both sides and this plan before opening seeds 48501–48513.
Play each version against itself with its own engine. Keep the same
data, AI settings, logging and profiled repeat check as in
[coverage](CLASSIC_COVERAGE.md#reproduce). Compare 30 game minutes.

| Seeds | Map and players | Difficulty | Starting conditions |
| --- | --- | --- | --- |
| 48501–48508 | Small Planets Earth, 2 | Hard on odd seeds, Medium on even | Space Age Deathmatch |
| 48509 | Small Small Islands, 2 | Hard | Epoch index 10, Deathmatch |
| 48510 | Medium Continental, 3 | Hard | Epoch index 12, Deathmatch |
| 48511 | Small Large Islands, 2 | Hard | Epoch index 11, Deathmatch |
| 48512 | Small Continental, 2 | Hard | Epoch index 12, Deathmatch |
| 48513 | Small Continental, 2 | Medium | Prehistoric, Standard Low |

Primary question on Earth is how many seats put a fighter on the
map after it was observed parked. Include all seats. Separately
show how many fielded a fighter at all, the number of IDs observed
leaving carriers and the map counts. Report both versions on each
map. Keep corvettes, capitals and conventional aircraft separate.

Take a sample about every five seconds in the profiled repeat only.
Require the same owner, ID and class in the hangar and subsequently
outside with nonnegative coordinates. A unit first seen outside
cannot earn credit without a later observed departure. Count an ID
once. This can miss short flights and aircraft that launch on
delivery. Inspect movement and hit events in the same repeat.
The defender reports the last visible attacker in a batch of hits.
Match this ID to a deployed plane. Do not assign it the full damage
in that batch. The meter reuses the list processed by Classic. It can
miss events in the first step when there is no previous list.
Record missing observations, mismatched traces, callback limits,
order or deposit gaps over ten minutes, and accepted non-space and
citizen orders by minute 20. Check 48513 as a negative control.
These checks measure capability. They cannot establish win rates.

```bash
python3 -IB tools/classic_ai/coverage_check.py "$runs" "$runs/games" \
    --prior-exe "$before" --exe "$after" --data "$data" --profile --seeds {48501..48513}
```

### Isolate the fighter budget

Control the simulator, recruitment and opponent for a second
comparison. On 48521–48528 play the same Earth settings as 48501–48508
to minute 20. Keep the new engine and the script at `d151d65d9a` for
the opponent and both baseline seats. Change one player at a time to
`4fb0cf4c85`. Verify the changes are confined to its purchasing module.
Keep each map together. If the first order, an opponent command
or a starting condition differs before purchase decisions can change,
check the cause before attributing the result.

Primary measure is the number of seats with a live combat spacecraft
by the cutoff. Check the number left with only a carrier, actual
launches and hit events, and changes to accepted citizen, other and
ship orders. Count every seat and give the number of maps that
changed. Do not infer a win advantage from twenty-minute production.
Keep the two launch mechanisms separate from a decision to protect
additional metal.

To repeat, stage `prior` and `current` from those two revisions with
their corresponding group and tactics modules under `lib/`. Use
`--exe "$after" --profile --seeds {48521..48528}` and
`--candidate-seat 1`, then `--candidate-seat 2` in separate outputs.

### Frozen inputs

The baseline is `4b6c990427` for scripts and simulator. The engine
change is `222afeded8`. Group selection is `d151d65d9a`, and the
additional fighter budget is `4fb0cf4c85`. The coverage tool and the
fixed-opponent plan are frozen at `4628c71038`. For a price-only
development replay use the baseline scripts with purchasing.lua
from the last version. The main comparison runs each complete
version. The second comparison uses the new simulator throughout.

Both Linux simulators used [the guided build](CLASSIC_GUIDED_BUILDS.md#build-notes)
and the same Rust and Lua profiles, with
`--config 'profile.release.package.ee_sim.codegen-units=16'` on
both builds. Keep executable names beginning with `ee-sim` for
headless mode. Both builds warned about old profile counts for
a few Lua and interface functions. The baseline matched every
command and all 1,057 simulation samples from the earlier guided
simulator over the first 15 minutes of both 48407 and 48308
with the new scripts.

| Executable | SHA-256 |
| --- | --- |
| Before | `4e57620438205061fe0af6e4c20f1188a5246ed7b4cd6345e149ddc5925a4b4d` |
| After | `9ec10009657fe2480e35bc7dfdbc11a486d7883c516a81bf476b7cc54330019b` |

## Results

Ship the engine and recruitment fixes together. The pricing change
also equips a carrier that previously sat empty. That is a narrower
result. We have no evidence for a win advantage or a larger metal
reserve. Every fresh game in the 30-minute comparison hit its cap.

### Replaying the four reports

These are separate 20-minute runs on 48407, 48408, 48308 and 48108,
eight player seats in each row. Count each ID once even if it
returns to base and takes off several times.

| Engine | Changes in Classic | Seats with a combat spacecraft | Parked fighters | Took off | Named by a defender after launch |
| --- | --- | ---: | ---: | ---: | ---: |
| Previous | None | 6 | 24 | 0 | 0 |
| Previous | Both | 8 | 21 | 0 | 0 |
| Updated | None | 6 | 24 | 0 | 0 |
| Updated | Fighter budget only | 8 | 26 | 0 | 0 |
| Updated | Recruitment only | 6 | 18 | 18 | 15 |
| Updated | Both | 8 | 20 | 20 | 16 |

With the previous scripts, both simulators reproduced identical ticks
and orders on all four maps. With both script changes, the first
different command on each of the three maps with parked space fighters
was a refused move becoming an accepted move. The fourth map, 48108,
had no space fighters and reproduced its original game.

| Seed | First changed move, ms | Player | Planes in move | Prior identical commands | First differing simulation check, ms |
| --- | ---: | --- | ---: | ---: | ---: |
| 48308 | 404,008 | P1 | 10 | 593 | 404,803 |
| 48407 | 607,510 | P1 | 1 | 1,130 | 607,624 |
| 48408 | 429,062 | P2 | 8 | 537 | 429,517 |

On 48308, fighter 16777361 was inside carrier 16777345 at
245,501 ms. It led the ten-plane move and appeared at (88, 81)
at 405,030 ms. Player two reported the first hit from that fighter
at 434,516 ms. Its ID also appears as the final attacker when
Watchman 33554626 died at 486,159 ms. Each of the 24 development
games reproduced the same ticks and orders with the meter enabled.

### Fresh launches

On eight Earth maps, **10 of 16 seats launched a space fighter,
up from zero**. Twelve had a parked fighter, up from eleven.
All sixteen fielded a combat spacecraft on both versions.
Seven maps gained a launch and one tied. The other four seats on the
updated version fielded other ship classes. All 72 fighters
observed leaving a carrier moved to another position. Defenders
reported hits from 71 of them.

Each triple shows the number of aircraft seen parked, how many
subsequently took off and how many were named as an attacker
after departure. The columns labelled air exclude space fighters.

| Seed | Fighter launch seats before / after | Fighters before | Fighters after | Air before | Air after |
| --- | ---: | ---: | ---: | ---: | ---: |
| 48501 | 0 / 1 | 10 / 0 / 0 | 11 / 11 / 11 | 2 / 0 / 0 | 1 / 1 / 0 |
| 48502 | 0 / 1 | 10 / 0 / 0 | 10 / 8 / 8 | 0 / 0 / 0 | 0 / 0 / 0 |
| 48503 | 0 / 2 | 11 / 0 / 0 | 11 / 11 / 11 | 3 / 0 / 0 | 7 / 7 / 7 |
| 48504 | 0 / 1 | 13 / 0 / 0 | 8 / 8 / 8 | 0 / 0 / 0 | 2 / 2 / 2 |
| 48505 | 0 / 1 | 12 / 0 / 0 | 10 / 10 / 10 | 5 / 0 / 0 | 3 / 2 / 0 |
| 48506 | 0 / 2 | 18 / 0 / 0 | 12 / 12 / 11 | 0 / 0 / 0 | 0 / 0 / 0 |
| 48507 | 0 / 2 | 13 / 0 / 0 | 12 / 12 / 12 | 3 / 0 / 0 | 2 / 2 / 2 |
| 48508 | 0 / 0 | 0 / 0 / 0 | 1 / 0 / 0 | 6 / 0 / 0 | 6 / 5 / 2 |
| 48509 | 0 / 0 | — | — | 13 / 0 / 0 | 12 / 11 / 1 |
| 48510 | 0 / 0 | — | — | 11 / 0 / 0 | 11 / 11 / 11 |
| 48511 | 0 / 0 | — | — | 22 / 0 / 0 | 20 / 18 / 17 |
| 48512 | 0 / 0 | — | — | 3 / 0 / 0 | 3 / 3 / 2 |
| 48513 | 0 / 0 | — | — | — | — |

Across the 27 seats, the previous version launched none of 68
observed conventional aircraft. The updated version launched 62 of
67 across twelve seats. All 62 moved, and defenders reported hits
from 44 of them. The Prehistoric control matched across versions
for all 2,112 simulation checks and 825 orders.

By minute 20, Earth seats queued 942 → 916 citizens and 1,966 →
1,951 other non-space units, including aircraft. Carriers fell from
27 to 24, fighters from 87 to 72, and corvettes plus capitals rose
from 53 to 54. Across the other five starts, citizen orders went
from 536 to 546, and other non-space units from 1,239 to 1,212.
These are accepted quantities at minute 20. The table follows
aircraft through minute 30.

All 26 fresh games reproduced their ticks and orders in the
instrumented repeat. Each seat had at least 361 hangar readings.
No callback failed. Updated peaks were 1,600 on initialization,
1,596,547 on the regular step and 88,570 on the micro step.
The longest observed order and delivery gaps were 136 and 540
seconds respectively. The three fighters still parked were on
48502 and 48508. Check the scout roster separately from the
military groups.

### What did the extra metal buy?

On the eight additional maps, with the opponent fixed, **15 of 16
seats had a combat spacecraft by minute 20 before the change and
16 of 16 after**. Only 48521 improved on this measure. The seat
that used to have only a carrier postponed a Cyclops II at 83,920 ms.
It had a fighter at 420,370 ms. It launched, but the defender
reported no hits from it by the cutoff.

Twelve of sixteen comparisons were identical. The remaining three
changes were on 48522, 48525 and 48528. After losing the last
fighters the town could again save for one replacement. Each
changed command sequence began with a purchase in the selected
seat. In both seat assignments, all eight baseline maps reproduced
identical ticks and commands. Only the selected purchasing module
changed. All 32 games matched their repeats, with no callback
failure or ten-minute gap.

| Orders and observations on the selected side | Previous price | Updated price |
| --- | ---: | ---: |
| Citizens | 937 | 930 |
| Other non-space units | 2,207 | 2,231 |
| Carriers | 22 | 22 |
| Corvettes and capitals | 78 | 79 |
| Fighters | 45 | 47 |
| Fighters seen leaving their carrier | 35 | 36 |
| Fighters named in hit reports | 34 | 34 |

Keep the price of just one requested fighter, including when
rebuilding from zero. The important result for combat is getting
the aircraft already bought into the fight.

## The scout that stayed in the carrier

On 48502 the first player assembled eight corvettes. The scout
manager asked separately for a fighter. It called for a free,
idle one every 30 seconds. The simulator reports an aircraft at
its base as `inside`, so both paid fighters stayed in the carrier
to minute 30. Planet fighters also lacked the air scout's rule
for ordering a parked plane to explore.

The first trial let scouts recruit any free parked plane. This
changed the other player as well. It took fighter 33554583 at
276,691 ms for scouting while the army was still filling eight
slots. Reserve the requested number for those slots before
selecting a scout. On the revised replay scout 16777433 took
its order at 337,537 ms and appeared outside at 340,605 ms.
The defender named it in a hit at 433,039 ms. The opposing group
still launched eight fighters. On 48108 two Nebulas also left
their airport on exploration orders.

### Check before rollout

Keep the simulator from the flight comparison and the scripts
at `3873527379` on the opposing side. Change only explore.lua on
the test side. Use the same settings as 48501–48513 on 48531–48543
including the Prehistoric control. Change 48540 to two players for
a fixed opponent. Play each seat and its baseline for 30 minutes
and repeat with the flight meter. Require matching full controls
when swapping sides. Run the same coverage command used for the
fighter price with `--seeds {48531..48543}`.

Count the number of **seats that send out a parked scout**.
Require a sample inside no more than 6.1 seconds before an accepted
single-plane explore command and an observation outside within
30 seconds after it. Check ordinary flight and hit counts separately
for evidence that the scout planner depleted an existing group.
Retain the checks on the opening, orders, deposits, and callback
cost. Report seats and maps that did not change.
