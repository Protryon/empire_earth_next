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
