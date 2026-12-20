# Classic AI after the second playtest

The [first two changes](CLASSIC_HOME_DEFENSE.md) addressed the scouting
dog, storage at iron mines, Granaries, farm staffing, Temples, local
defense and siege weapons. This follow-up covers the effect of an
unarmed scout on the opposing economy and the limits of the new defenses.

## What the scout changed

The normal-fog AI asks for remembered **armed** enemies when deciding
which resources are safe. The simulator ignored that filter. A scout
with zero attack could keep workers off berries just by passing near town.

On the playtest map at 122,785 ms, player one remembered one enemy,
player two's dog at (89,60). Before the fix, worker 16777226 went to
a spruce at (84,57). With the fix the worker picked berries at (87,56).
The two runs first differed on that order. Logging the contacts and both
resource targets reproduced each decision. A separate check under attack
classified all 101 observations of remembered contacts, 58 armed and
43 unarmed, across 11 samples.

The [filter at `b3dcf8d45e`](AI_LUA_UNITS.md#25-the-enemy-memory-c) uses
the saved unit type and the observer's class data. The standard Classic
opponent uses its usual influence query for land resources. The local
player in this replay has normal fog. Fishing also uses the filter.

## Same map with the filter fixed for both runs

Classic played both sides from Prehistoric on seed 1627443 for 95 minutes.
The game setup used the playtest's positions, civilizations, Expansionism
and spear bonuses, with Standard High resources. Player one ran the
same playtest-era scripts in both games with normal fog and real
garrison costs. Player two ran the two versions below. Both games reached
the time limit. No human orders were replayed.

| Player two at 95 minutes | Playtest scripts (`09e9c10871`) | Updated scripts (`fdeef006cf`) |
| --- | ---: | ---: |
| First five plantings | 2, 3, 1, 5, 4 | 8, 7, 8, 7, 7 |
| Initial plots / distinct sites | 70 / 22 | 65 / 11 |
| Sites with three plots or fewer | 13 | 0 |
| Staffed / completed farm observations | 1,818 / 2,430 (74.8%) | 1,950 / 2,051 (95.1%) |
| Temple starts | 6 | 1 |
| Time to Bronze | 92:47 | 70:13 |
| Food gathered | 20,583 | 22,061 |
| All resources gathered | 54,094 | 49,004 |
| Land workers left | 173 | 224 |
| Citizens killed by the enemy | 54 | 17 |
| Fishing boats lost | 5 | 8 |
| Buildings lost | 24 | 6 |
| Raids sent / largest raid | 6 / 19 | 8 / 24 |
| Enemy citizens killed | 64 | 73 |
| Military units lost / enemy military units lost | 87 / 89 | 67 / 37 |
| Remaining military strength / enemy strength | 82,546 / 182,031 | 38,295 / 73,017 |
| Military exchange | −485 | −1,820 |
| Net production advantage | +19,987 | +20,497 |

Half as many Granaries supplied nearly as many initial plots. More
completed fields had workers. Food income grew 7.2%, while total income
fell 9.4%. More workers survived and both armies were smaller. The
net production figures were close. The updated AI still trailed the
opponent in military strength despite reaching Bronze over 22 minutes
earlier than the old AI.

The updated run reloaded at 2,700,232 ms and matched all 3,517 remaining
tick samples through 5,700,686 ms. The [earlier comparison](CLASSIC_HOME_DEFENSE.md#follow-up-on-the-playtest-opening)
used the old threat query for both runs. Mixing results across the two
simulator versions would change the player-one economy too.

### Check the preview against actual plots

The current `--fields` report pairs each prediction with the next
planting at the same location by that player within one second.
In the 48 games with the staffing change (seeds 216–247 as candidate
and 248–263 as control) and the updated 95-minute replay, all 389
predictions matched the 2,487 plots actually planted at those sites.
That includes all 14 small sites from the long comparison. The AI
knew how little space was available when it chose to build.

Across all 128 benchmark logs from 200–263, 724 of the 725 first
plantings with a recorded prediction matched it exactly. On 206
the first release predicted four plots at (54,35) and
planted five 798 ms later. A rejected order, a human placement and a
later replant have different meanings. The [log guide](CLASSIC_LOCAL_DUEL.md#check-granary-placement-and-staffing)
describes what counts in the comparison.

## Spending on farms

The 150-minute comparison found 14 plantings with at most three plots.
All came after minute 90, on just three of the 16 maps. On 235 and 241
the AI sometimes had thousands of food in stock. On 239 it sometimes
had less than the cost of one worker. A single minimum plot count would
treat these situations alike.

### Requiring a larger food deficit

The `food_budget` experiment ordered an extra Granary only when food
stocks fell below the larger of immediate food demand and half the
next priority's demand.
The ordinary vacancy, builder and staffing checks still applied. This
looked promising on six difficult maps. On the independent set the AI
had less food, fewer active farmers and a weaker army.

| Measure | Six controls | Six trials | 16 fresh controls | 16 fresh trials |
| --- | ---: | ---: | ---: | ---: |
| Wins / losses / time limits | 1 / 0 / 5 | 1 / 0 / 5 | 1 / 6 / 9 | 1 / 6 / 9 |
| Reached Bronze | 5 | 5 | 11 | 11 |
| Granary sites | 80 | 49 | 120 | 92 |
| Sites with at most three plots | 14 | 3 | 0 | 0 |
| Average initial plots | 4.97 | 5.71 | 7.08 | 7.23 |
| Farm occupancy | 79.8% | 86.8% | 82.9% | 78.4% |
| Staffed farm observations | 32,432 | 27,434 | 64,400 | 47,326 |
| Food gathered | 244,825 | 230,385 | 502,864 | 426,293 |
| Total gathered | 621,925 | 655,393 | 1,404,802 | 1,359,807 |
| Citizen combat deaths | 982 | 816 | 1,774 | 1,729 |
| Buildings lost | 394 | 271 | 1,018 | 963 |
| Military exchange | +12,735 | +2,420 | +5,905 | +7,680 |
| Remaining military strength | 1,931,671 | 1,965,570 | 4,405,698 | 2,222,732 |
| Net production advantage | −28,915 | +54,241 | −187,033 | −270,759 |

Four fresh pairs ended before Copper. Seven pairs had identical income.
Of the nine with different income, two improved and seven fell. The
trial did win seed 253 about nine minutes earlier. Across all 2,196
post-Copper observations per policy the trial had zero military
strength 142 times, up from 35. Keep the ordinary food budget.

### Waiting for a better site

The `wait_for_plots` experiment deferred a site with fewer than four plots
for one minute at the claim limit, provided the economy had four
completed farms and 750 food. Low stock bypassed the wait. The three
affected seeds produced no small sites. Total income rose slightly
from 290,365 to 293,055 and citizen combat deaths fell from 675 to
627. Food income fell by 5,614 and the surviving workforce shrank from
572 to 467.
On seed 241 the trial finished with 37,926 military strength, down from
523,960. Keep the fallback for a cramped town.

The `outer_settlements` experiment looked for a better location
around a staffed, connected drop site near the edge of the claim.
It found no better site on any of the three maps. The event logs
were byte-for-byte identical to the controls.

## Home defense under sustained pressure

On 239 at minute 100 the defending town had 222 citizens and an army
of 32 with 30,924 strength. The opponent already had 53 military units
and 203,391 strength. Buying Bronze left ten gold and six iron at 100:04.
By minute 110 the defending side had reached Bronze and had zero military
strength. The enemy had advanced again. This is a case where the score
for reaching Bronze hides the loss of the army.

- **Finish a retreat.** `finish_retreat` left nearby retreating workers
  on their current path during a mass attack. The actual victim could
  still flee again. Across 233, 239 and 241 citizen deaths fell from 831
  to 708. Only one town reached Bronze, down from two. On 233 a timeout
  became a loss at 144 minutes. The trial also lost 95 more military units.
- **Recheck home mines.** `local_mines` let an active, visible gold or
  iron mine close to home with a nearby working drop site pass a local
  danger check during a shortage of both metals. On 233 and 239 the
  simultaneous lack of strength and metals fell from 103 observations
  to 11. Combined deaths within 12 tiles of home rose from 249 to 376.
  Only 21 workers remained, down from 183. The AI lost 233 at 149 minutes.
  Reopening mines during a raid can improve the shortage metric while
  sending miners into danger.
- **Recruit under pressure.** `recruit_twelve` allowed spending from
  epoch reserves from Copper onward when a stronger enemy approached,
  up to twelve soldiers including units in production. On 233 that
  reduced the observations with zero military strength from 43 to 19.
  The surviving workforce fell from 72 to 40, citizen combat deaths rose
  from 267 to 292 and the town still ended without an army. On 239 the rule made no
  difference. Keep the full epoch reserve.

## Fishing under attack

In the updated 95-minute replay, four fishing boats died to War Rafts
and four to Copper Frigates. Two follow-ups tested whether the AI could
keep fishing with fewer losses.

| Player two on 1627443 | Existing behavior | Avoid recent fire | Redirect fishing boats |
| --- | ---: | ---: | ---: |
| Boats lost | 8 | 5 | 13 |
| Citizen combat deaths | 17 | 21 | 17 |
| Buildings lost | 6 | 9 | 7 |
| Total gathered | 49,004 | 50,710 | 50,009 |
| Net production advantage | +20,497 | +19,941 | +19,945 |

`redirect_boats` put boats working exposed fish back through the idle
assignment logic. `avoid_recent_fire` excluded fish in recent danger
zones when assigning idle boats. The latter also ran for 90 minutes
on 216, 245 and 258, selected for earlier naval losses. It reduced
combined boat losses from 71 to 52. Citizen combat deaths went from
154 to 207, income fell from 79,633 to 73,911 and net production
advantage fell from −60,766 to −76,737. Seed 245 was unchanged.
Keep the existing check for known enemy warships.

## When to switch targets during a siege

In the first [Bronze siege tests](CLASSIC_HOME_DEFENSE.md#siege-tests),
a town with at least five nearby soldiers could redirect an infantryman
already fighting the escort to a gun within three tiles. A melee fighter
could lose contact with the escort without reaching the gun.

The first trial, `hold_all`, kept every engaged melee foot soldier on
the escort. On 233 it also suppressed all five direct responses to a
Sampson. That unit shares the siege line with the Catapult but attacks
from 1.3 tiles away. Citizen combat deaths increased from 267 to 286 and
building losses from 108 to 124.

The revised rule, `hold_ranged`, uses the visible weapon's reach. Against
a siege unit with at least three tiles of range, a fighter already in
melee stays on the escort. Riders, shooters with three tiles of range,
idle infantry and soldiers already targeting the weapon can still
respond. The existing group size and distance checks still apply to
switching foot soldiers. Short-range siege units retain the old response.

### Scripted attacks

Each of nine maps received four formations, once 20 seconds after the
start and once after 200 seconds. The attack lasted up to 160 seconds
after deployment. The [individual results](classic_siege_escort.csv)
use the same terrain, facing, starting defender counts and deployment
times for both policies in a pair. A cleared wave lost every Catapult.
The scripted attacker does not load the defender's militia code.

| Totals over 72 attacks per defense | Original response | Revised response |
| --- | ---: | ---: |
| Catapults destroyed out of 234 | 222 | 224 |
| Waves cleared | 63 | 65 |
| Defender citizen losses | 145 | 142 |
| Defender military losses | 365 | 350 |
| Defender building losses | 64 | 63 |
| Defender military exchange | +54,715 | +56,470 |
| Reinforcements ordered | 75 | 68 |
| Direct response orders | 268 | 232 |

The first three maps (1627443, 192 and 194) accounted for the
gain in kills, from 74 to 77 of 78. On the next six maps (196–201),
Catapult kills fell from 148 to 147 of 156. Defenders cleared 42 of
48 waves, up from 41, and lost three fewer citizens, seven fewer military units
and one fewer building. On 195 the larger attacking formation could not
fit on connected land. The entire seed was excluded. The gains are small
and individual fights still get worse.

### Full games with siege weapons

The long comparison on 232–247 had direct siege responses on three
maps. Replaying those three with the revised rule left the entire event
logs unchanged on 233 and 247. Both involved Sampsons. On 236 the first
difference was a Catapult order at 110:12. Citizen combat deaths fell
from 58 to 51. Income rose by 8,328 and net production advantage by
16,183. The cost was two more buildings lost and lower final strength,
from 619,422 to 479,049. Both games reached the 150-minute limit.
The three games cannot establish a change in win rate.

## Reproduce the trials

The [paired positions](classic_playtest_trials.positions.csv) use the
[local bank definitions](CLASSIC_LOCAL_DUEL.md#compare-two-openings-across-maps).
The reported outcomes use the end of the game. The economic and loss
comparisons stop at the last shared half-minute sample. A shorter game
can change the control's totals when a map appears in multiple trials.
Net production deducts worker, support and military losses at list prices
from each side's income, then subtracts the opponent's balance. Building
losses and military strength are separate. All trials use Classic in
both seats.

The [trial patches](../tools/classic_ai/pilots/second_playtest/) apply to
a clean copy of `fdeef006cf`. Each patch is independent. Except for
fishing, the small paired tests use the original 150-minute controls on
232–247 with the playtest scripts in seat two. The food verification and
90-minute fishing tests use `fdeef006cf` as the fixed opponent. Each
pair uses one simulator build, map, pair of civilizations and preset.
The three-map siege check and the original 150-minute pilots predate
the armed filter. The six extra siege maps and the fishing checks
include it. The six-map food pilot and the 16-map food check use the
old threat query. Changes to the engine can alter later reproductions.

Use the data staging and release build from the [local duel guide](CLASSIC_LOCAL_DUEL.md).
The following example runs the food test. Pick the matching patch and
seeds from the CSV for the other pilots. The candidate and control both
need a complete script tree to keep the opponent fixed.

```sh
export EE_AI_EXP=deposits,spending
out=$(mktemp -d)
mkdir "$out/base" "$out/old"
git archive fdeef006cf data/ai/classic_lua | tar -x -C "$out/base"
git archive 09e9c10871 data/ai/classic_lua | tar -x -C "$out/old"
cp -R "$out/base" "$out/test"
old="$out/old/data/ai/classic_lua"
base="$out/base/data/ai/classic_lua"
test_ai="$out/test/data/ai/classic_lua"
patch="$PWD/tools/classic_ai/pilots/second_playtest/food_budget.patch"
(cd "$out/test/data/ai" && git apply "$patch")
python3 -I tools/classic_ai/local_bank.py "$out/pilot" --random-civ \
    --incumbent "$old" --control "$base" --candidate "$test_ai" \
    --jobs 3 --seconds 9000 --seeds 233 234 235 239 240 241
python3 -I tools/classic_ai/local_bank.py "$out/check" --random-civ \
    --incumbent "$base" --candidate "$test_ai" --jobs 3 --seconds 9000 \
    --seeds 248 249 250 251 252 253 254 255 256 257 258 259 260 261 262 263
```

To check the map from the playtest, use the original game log as
the reference for its civilization bonuses. In the following example
the latest scripts defend on the second run. The control uses the
playtest scripts in both seats.

```sh
python3 -I tools/classic_ai/local_duel.py "$out/replay-before" \
    --seed 1627443 --reference "$HOME/game-2.log" --resources high \
    --opponent-civ "Byzantine Rome" --local-player-limits --seconds 5700 \
    --incumbent "$old"
python3 -I tools/classic_ai/local_duel.py "$out/replay-after" \
    --seed 1627443 --reference "$HOME/game-2.log" --resources high \
    --opponent-civ "Byzantine Rome" --local-player-limits --seconds 5700 \
    --incumbent "$old" --candidate-seat 2 --candidate data/ai/classic_lua \
    --verify-save-at-ms 2700000
python3 -I tools/game_log.py "$out/replay-after/game.log" --fields
```

For the siege checks, `--baseline` allows an incomplete defense and
still checks that the attackers deployed and fired. Repeat on 192,
194, 196–201 and 1627443, at 0 and 180 seconds of warm-up.

```sh
python3 -I tools/classic_ai/siege_probe.py "$out/wave-before" --baseline \
    --seed 194 --warmup-seconds 180 --defender "$base"
python3 -I tools/classic_ai/siege_probe.py "$out/wave-after" --baseline \
    --seed 194 --warmup-seconds 180 --defender data/ai/classic_lua
```
