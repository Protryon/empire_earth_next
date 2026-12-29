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

### Parked scout results

The fixed opponent used `3873527379`. The candidate used
`b6328be9cc`. All 52 ordinary games matched their metered repeats.
The two copies of each of the 13 controls also matched. Here and
below the counts refer to the seat under test. Each seat played
both policies on the same map.

| 30-minute measure | Before | With reservations |
| --- | ---: | ---: |
| Seats launching a parked scout | 0/26 | 12/26 |
| Scouts launched from an airport or sea carrier | 0 | 11 |
| Scouts launched from a space carrier | 0 | 6 |
| Planet fighters launched / seen parked | 50/60 | 51/51 |
| Planet fighters named in a hit after launch | 46 | 46 |
| Other aircraft launched / seen parked | 71/80 | 66/75 |
| Other aircraft named in a hit after launch | 57 | 47 |
| Earth seats with a combat spacecraft | 16/16 | 16/16 |

The first differing order in all twelve changed games was a single
explore command. Follow that particular aircraft in both runs. In the
old game four were never seen outside afterward. The other eight
waited another 130–1,197 seconds for the first outdoor sample
(median 734 seconds). With the change all twelve appeared outside
within 5.2 seconds (median 2.6 seconds). Eight subsequently appeared
as attackers in the opponent's hit reports. The scout counter measures
a launch, not how much new terrain the scout revealed.

Both seats were unchanged on 48539, 48541 and 48543. One or both
changed on the other ten maps. In the test seats the maximum order
gap stayed at 199,821 ms. The largest deposit gap remained 600,011 ms
on 48540 player two. The candidate step and micro peaks were 1,689,171
and 120,275 instructions. The unchanged peak step leaves only 16%
of the step budget to spare.

### What did the old requests buy?

On 48531 player one the first five regular bombers left by 851
seconds on both paths. Five late bombers never launched on the
new path. On 48542 player two the old path launched nine Avengers
and the new one three. All nine and all three appeared in hits.
This accounts for six of the ten fewer conventional shooters.
The first scout here was free. No open slot requested its class.
The old path kept asking for the scout every 30 seconds and
unintentionally equipped a combat group.

The fleet check revealed the underlying problem. At 253,171 ms
the Navy had a Nexus carrier with fifteen berths. The fleet planner
reported **zero** carriers to purchasing on both paths. The engine
correctly exposes the carrier as a mobile building in the sea domain.
The planner only looked through `category = "ship"`. This also
prevented the carrier from joining the normal naval roster.
Two extra instrumented replays matched the scout games' tick
histories. The check used the actual naval report and the class,
ID and capacity of the carrier.

## The sea carrier as a flight deck

The default Hard Deathmatch target is twenty carrier fighters.
Each of the three ordinary carrier fighters takes one berth. The
Enterprise and Nexus each have fifteen. Count the carrier in
the naval roster, cap the fleet's replenishment target at total
capacity and subtract the aircraft already in training. This cap
only controls replenishment. Combat and scouting can still request
units independently. Paid training stays paid.

A first pass on 48542 player two restored launches from three to
fifteen. Ten aircraft appeared as attackers, up from three. Counting
the carrier without the cap launched 21 over the whole game,
including replacements. At one check fifteen were present and nine
more waited in the unpaid queue. On 48540 the capped version took
carrier launches from one to fifteen. These were development
games with the scout fix on both sides.

### Check before rollout

Use the fixed-opponent procedure above against `b6328be9cc` with
`--seeds {48551..48564}`. Both scripts already know how to scout
with a free aircraft. Change only army.lua and purchasing.lua.
Play 30 minutes with two players. Start in Deathmatch for the first
thirteen. Repeat 48540 (Medium Continental) and 48542 (Small
Continental) on four new maps each.
Interleave four Large Islands starts at Digital. Alternate the
difficulty between Hard and Medium on each map type. Finish with one
Earth map and a Prehistoric Continental control at Standard Low.

Count seats launching a conventional carrier fighter, and how many
of those fighters appear as attackers. Report the results for all
maps including the ones with no launches. Compare flight totals,
order and deposit gaps, and callback peaks. Check whether one map
dominates the difference. Keep separate counts for sea and space
carriers. This is a check on fleet readiness. No 30-minute score
will establish that a stronger navy wins more games.

### First breadth check

All 56 ordinary games matched their metered repeats. Both copies
of each control agreed. The same simulator and scripts were used
for the two development replays above and this check. The candidate
files were staged before the run. The plan was committed at
`fb68281e2c`. The Lua files at `97074154e1` were committed after
the first results arrived. Treat this set as development evidence.

Only 48552 player one changed. Both paths launched one carrier
fighter and that fighter appeared in a hit. Another four Avengers
were paid and ready but never got a combat order. The last
observation on the first idle one, at 1,770 seconds, still showed
it unassigned while the open air slots called for thirteen Wyverns,
eleven Titans and two Nebulas. Across the 28 seats under test, 68
conventional planes launched and 51 engaged on both paths.
The maximum order and deposit gaps were unchanged at 367,738 and
540,017 ms. The candidate step and micro peaks were 1,424,433 and
86,230 instructions.

An unshipped trial filled flexible air requests with spare carrier
fighters before choosing a favorite. It launched two of those four
idle fighters. Neither appeared in a hit. On 48542 fighter launches
stayed at fifteen and the number of shooters fell from ten to five.
A useful follow-up is a defensive patrol with a real target.

### Fresh carrier check

Keep `97074154e1` unchanged and use `b6328be9cc` for the control
and the opponent. Test 48565–48576. Repeat the two Continental
setups above, alternating Medium and Small map sizes. Use Hard,
Digital, Deathmatch, 45 minutes and both seats. Count launches
per seat and distinct shooters across **all** maps. Record the
number of changed maps even if only one game changes. Keep the
same checks on openings, matched repeats, pauses and callback
cost. Retain the correct deck count even if carrier availability
remains too rare to judge the effect in combat. Leave the
selection of a combat patrol for a separate experiment.

### Carrier results

All 48 ordinary games matched their profiled repeats on simulator
commands and ticks. The duplicate controls agreed on all
twelve maps. Twenty-one of 24 seat comparisons had identical
commands and ticks across policies. Both on 48568 changed, as did
the first on 48570.

| By 45 minutes, seats under test | Prior | Count and cap |
| --- | ---: | ---: |
| Seats launching from a sea carrier | 3 | 3 |
| Seats with a carrier fighter named in a hit | 1 | 2 |
| Carrier fighters launched / seen parked | 11/14 | 38/42 |
| Carrier fighters named in a hit | 4 | 30 |
| All conventional aircraft launched / seen parked | 51/59 | 80/89 |
| Conventional shooters after launch | 32 | 58 |

All the increase in carrier launches came from **one map**, 48568.
On each side the first differing order bought an Avenger. On
48570 the first player's pending purchases changed at 510 seconds.
At 624 seconds it chose a different gathering target. It never paid
for an Avenger. On 48576 player one only one of four parked fighters
flew on either path. The maximum order and deposit gaps stayed at
154,360 and 480,023 ms. The step and micro peaks for the changed
policy were 1,007,321 and 65,650 instructions in the 24 test seats.

| Changed seat | Carrier launches | Citizen deaths | Gold + iron | Ending citizens | Ending army |
| --- | --- | --- | --- | --- | --- |
| 48568 p1 | 6 → 15 | 11 → 98 | 8,476 → 7,454 | 210 → 143 | 38 → 53 |
| 48568 p2 | 4 → 22 | 19 → 19 | 10,712 → 12,376 | 167 → 117 | 64 → 34 |
| 48570 p1 | 0 → 0 | 42 → 25 | 6,401 → 5,561 | 64 → 40 | 22 → 14 |

For 48568 player one, 51 reports named a Centurion, 20 a guard
tower and 11 a Gladiator as the last attacker. Replenishing the
carrier worked, but the town needed a land defense. A change in
recruitment can shift the entire war. These short games give no
reliable estimate of the effect on wins.

### Extending the three changed comparisons

After seeing the short results, continue both maps to 300 minutes.
The two seat comparisons on 48568 share a control. All five longer
games reproduced the entire original command and tick prefix and
ran without script errors. Times are rounded to the nearest second.

| Player changed | Previous | Count and cap |
| --- | --- | --- |
| 48568 player one | Won at 126m14s | Won at 144m29s |
| 48568 player two | Lost at 126m14s | Won at 92m27s |
| 48570 player one | Open at 300m | Lost at 199m06s |

The first town on 48568 recovered from its land losses. The other
player overturned a defeat. On 48570 the changed player had launched
no carrier fighters by minute 45. We cannot price a carrier from
these outcomes. They come from just two maps selected for activation.

## A paid fighter and a closed scout budget

On Standard Low, 50601 player two bought one fighter. The carrier
held it for the last 33 minutes of a 90-minute game. Replaying with
the flight meter gave the original commands and simulation checks.
In a second repeat, every one of the 66 half-minute observations
with a fighter showed the same situation. The engine had one spare,
the army had no matching slot and there was room for one space
explorer. The scout budget was closed. There was no flight.

In the development replay with `995a36f9c0`, the existing fighter
first appeared inside at 3,400,527 ms, accepted an explore command
at 3,420,957 ms and appeared outside at 3,425,043 ms. The enemy
subsequently named it in a hit report. This one example cannot
measure how often the problem occurs.

### Standard flight check

Compare **`bc1d4828f5`** against **`d497302689`**. Both have
the same [Standard ship budget](CLASSIC_COVERAGE.md#standard-ship-plan)
and the local plot builder. During a scout purchase pause, allow a
spare parked space fighter to explore. Preserve the existing scout
cap and army reservations. If the engine refuses, return ownership.
Leave aircraft in the field, other domains and Deathmatch alone.
Make no new purchases. Retry with an existing scout that has docked.

Use [the coverage runner](../../tools/classic_ai/coverage_check.py)
with `--match-opponent-civ`. For 51201–51212 play Hard Small
Planets Earth for 90 minutes from the Space Age, alternating Standard
Low and High. Keep both seats of the mirror, swap one at a time and
repeat all games under the flight meter. Play four controls, 51213–51216,
on the same Deathmatch and Continental settings as 50613–50616.
Require equal opening bonuses, verified scripts, commands, simulation
checks and results between original and profiled repeats. Confirm
that any changed order first launches an available fighter. Retain
interrupted games separately. Use the same PGO simulator and tracing
as the Standard purchase comparison.

Use every valid map and average its two seats. Count seats that
launch at least one parked **space scout**, using an accepted order
between an inside sample and an outside sample within the [previous
limits](#check-before-rollout). Report every launch, movement,
hits, lingering aircraft and actual losses too. Require improvement
on more than one map after keeping existing flights in the count,
no changed orders on the controls, and check that army flights do
not repeatedly disappear. Show signs, mean, median, sensitivity to
one map, income and deaths. A better launch rate alone says nothing
about victories. If too few fighters appear, extend the same check
on fresh maps before deciding.

### Results for spare Space fighters

The extra order got fighters into the air. **Keep it as a trial**
while we address the losses to missile towers. Of the ten fighters
that first received a different order, eight died in the trial,
up from three in the same positions. Six of the ten also flew
eventually under the old rule. Some of the new orders simply sent
a fighter out sooner.

On 51203 and 51207, a newly arrived fighter was first sampled
inside its carrier at the exact time of the accepted exploration
order. The flight meter runs after strategy. Reading in file order
missed both, because the command came first. The
[report](../../tools/classic_ai/coverage_check.py) now accepts
an inside sample for the same player and unit at the same game
timestamp, in either order. It still requires an outside position
within 30 seconds. Counting only earlier log lines would give
12 → 18 scout departures and three → five other departures.
The correction changes neither the number of seats with at least
one scout nor the total number of departures.

| Across the 24 tested seats | Usual flights | Spare allowed |
| --- | ---: | ---: |
| Seats launching a parked Space scout | 8 | 11 |
| Fighters observed inside | 21 | 24 |
| Fighters launched and moving | 15 | 23 |
| Of those, scouts | 12 | 20 |
| Of those, other flights | 3 | 3 |
| Fighters with a recorded hit | 14 | 21 |
| Scouts with a recorded hit | 12 | 19 |
| Fighter training orders in units | 22 | 25 |
| Kills by fighters, including workers | 12 | 40 |
| Of those, workers | 6 | 12 |
| Military value destroyed by fighters | 1,940 | 4,270 |
| Fighters lost to enemy fire | 12 | 19 |
| Military value destroyed less fighter losses | −2,260 | −2,380 |
| Own civilian deaths to enemy fire | 858 | 755 |
| Enemy civilian deaths to our fire | 858 | 878 |
| Stock credits excluding wood | 986,223 | 994,470 |
| Spending on soldiers | 609,273 | 603,228 |
| Military exchange, all units | 0 | −9,050 |
| Exchange adjusted for both incomes | 0 | −5,874 |

Three maps gained a seat launching a scout, nine tied and none
lost one. The mean change in the fraction of seats was +0.125,
median zero. Removing one map gives +0.091 to +0.136 and the
two-sided sign probability is 0.25. Counting individual launched
fighters, six maps gained and six tied. The mean increase per seat
was 0.33, the median 0.25 and the sign probability 0.031. There
was no loss of ordinary departures on any map.

Every fighter death on either side of the comparison was to a
missile tower. Each replacement costs 350 at list prices. The
first ten fighters affected by the change destroyed 1,080 → 2,110
of identifiable military value, leaving +30 → −690 after losses.
Over the first five minutes, nine had complete observation.
Two → six died for 680 → 650 of military value destroyed.
A worker death names the class of the attacker but can lack the
attacker ID. Count those kills in the full totals only.

The last two maps accounted for 22 of the 28 extra fighter
kills. On 51211 one town also lost 69 fewer workers. Removing
that map still saves 34 workers across all the others. The
whole-army exchange fell on six maps, rose on three and tied on
three, with a mean of −377 and a median of −87.5 per seat.
The mean stayed negative on removing any one map. The adjusted
exchange had a median of zero. Stock credits include automatic
food and can include refunds. Only 51208 ended with a winner
and the same seat won all three games. The spare flights are
worth keeping for a test of how to avoid defended approaches.

Ten first changes were accepted orders to explore. All eight
control seats were unchanged. All 48 games and 48 metered repeats
passed the comparison, covering 253,563 checks and 329,886
commands in ordinary games. Maximum instruction counts for
initialization, micro and strategy were 1,600, 115,355 and
887,957 respectively.

The [seats](results/classic_spare_fighters.csv) include controls.
The [fighter details](results/classic_spare_fighters_pilots.csv)
exclude controls. Use `a` for the original and `b` for the
[trial](../../tools/classic_ai/pilots/recovery/spare_fighters.patch).
The `strict` fields retain the earlier file-order count. A number
after the prefix in the fighter table measures that many minutes
from the first different order for the same fighter ID. Zero runs
to the common finish. With no number the totals cover all fighters.
The last parked time uses only samples strictly before the order,
so it is blank for the first changed fighter on 51207. Times are
in milliseconds.
