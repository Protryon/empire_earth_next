# Rebuilding a Stone army and keeping it together

**An army of one and an army of seven need different responses.**
In a replay of the [game five opening](CLASSIC_GAME_5.md), spending
some of the Copper budget on spearmen saved a town with one soldier
left. In another opening it helped send the next soldier into a
losing fight. Telling the militia to wait did little for that recruit.
The army could still give him an attack order on its next update.

These are experiments against Classic at `f9dfc8d1f2`. None of
the rules below is part of that build. The playtest supplied a
map and starting conditions. Classic played both seats, including
the human seat. The [university change](CLASSIC_BRONZE_MATERIALS.md)
is a separate decision.

## The iron experiment

On the player map, seed 336257649, Classic reached Copper at 46m35s
with ordinary jobs. Asking for a full crew at the first iron mine in
Stone when food demand exceeded 18 brought that forward by two
minutes. The town lost its army, saved for the advance and failed
to replace the dead in time. At minute 40 it had 1,572 food, 692
iron and no soldiers. It lost at 104m54s. The ordinary opening
survived the 150-minute limit. Both the staffing change and its
interaction with combat matter here.

The `steadyIron` pilot shifted up to six desired jobs from food to
iron, within available mine capacity. A separate rule, `holdIron`,
just stopped moving the first six miners off iron during ordinary
rebalancing. The second rule survived, but delivered 12,027 fewer
resources than ordinary jobs. Keep the initial collapse as a
deliberate stress test.

## Which replacement orders helped?

All the tests below use the existing training requests. Under the full
Copper reserve, an idle barracks can start one spearman if enough
food remains for two citizens. Count living military units and
already paid military production toward a limit of eight. Ordinary
purchases and other openings are unchanged. A log message from an
affordability check alone is insufficient evidence of a purchase.

| Rule on top of `steadyIron` | Copper | Bronze | Workers | Troops | Citizen combat deaths | Result |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Existing spending | 44m33s | — | 0 | 2 | 246 | Lost |
| Wait for superior threat | 52m49s | 77m35s | 76 | 27 | 64 | Open |
| Replace up to eight | 55m13s | 83m01s | 172 | 49 | 22 | Open |
| Stop after eight reserve purchases | 52m28s | 75m56s | 156 | 78 | 29 | Open |
| Also replace below four | 62m26s | — | 47 | 9 | 125 | Lost |
| Keep replacing for two minutes after falling below four | 62m23s | — | 97 | 11 | 109 | Open |

Workers, troops and deaths use the shared sample at 104m30s. Open
means that the game was still running at the limit. The last two
rules also allow purchases under superior threat. In these experiments
the four-unit threshold checks the living army, while the eight-unit
limit includes paid orders. Neither the threat-only nor the proactive
rule changed a single order on the player map with ordinary jobs.

### Two other maps

We tried both seats of Low starts 1951 and 1952 without changing any
jobs. These are sums across the four pairs, including unchanged games.
A positive change in military exchange favors the tested seat. Net
lead incorporates deliveries by both sides and their losses.

| Rule | Changed | Citizen combat deaths | Workers | Army | Own deposits | Military exchange | Net lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Threat | 2 | −50 | −1 | +1 | +9,423 | −9,365 | +3,035 |
| Replace up to eight | 4 | +116 | −57 | −103 | −38,138 | +2,370 | −60,942 |
| Eight purchases total | 4 | +150 | −57 | −100 | −35,746 | +895 | −60,341 |
| Threat or below four | 2 | +6 | −31 | −25 | −1,615 | +5,470 | −17,960 |
| Two-minute extension | 2 | +350 | −134 | −79 | −37,787 | −9,780 | −111,249 |

On 1951 in seat two the first extra spearman was ordered with seven
soldiers still alive. The town then spent its way through 65 emergency
orders and died before Copper. The cap of eight purchases still lost
that game. The table compares each policy with its own control at
their earlier last sample. Comparing totals between rows with
different clocks can mislead.

### Repeat the decision

The [draw test](../../tools/classic_ai/pilots/recovery/decision_rolls.py)
plays from Prehistoric and consumes 0, 1, 5 or 10 extra random draws
in each seat under test immediately before its first changed decision.
The other seat still runs the reference AI. Verify the earlier ticks,
the entire log prefix of each replay, the draw values and the first
changed order. These are four branches per case, including the original,
and **two starting positions**. The threat rule acts at a later time
and has its own matched controls.

The [purchase branches](results/classic_stone_draws.csv) separate
the opening minutes from the later outcome. Each entry is a sum of
four differences, except the last two columns which give the mean
and median change per pair. All deaths here are citizens killed in
combat. Income in the 15-minute column counts stock credits, which
can include refunds.

| Position and rule | Deaths at 5 min | Deaths at 15 min | Troops lost at 15 min | Income at 15 min | Net lead, mean | Net lead, median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Player map, proactive | −15 | −17 | +20 | +2,153 | +48,239 | +51,764 |
| Player map, eight purchases | −15 | −3 | +27 | +2,689 | +27,178 | +26,762 |
| Player map, threat | +14 | +30 | +27 | +2,324 | +21,715 | +28,413 |
| 1951, proactive | −13 | +11 | +49 | +942 | −65,395 | −63,239 |
| 1951, eight purchases | −13 | +23 | +34 | +70 | −27,602 | −29,175 |
| 1951, threat | −16 | −2 | +20 | +630 | −34,178 | −51,094 |

On the player map the proactive policy survived four times, the
capped policy three and the threat rule twice. The extra-iron controls
lost every time. On 1951 the ordinary controls survived every time.
Both proactive variants lost once and the threat-only policy survived
all four. All three experiments impaired the later economic or military
position on that map.

## How many defenders actually arrived?

The [recruit observer](../../tools/classic_ai/pilots/recovery/recruit_followup.py)
records paid orders, new soldiers and the positions of friendly
soldiers outside buildings. Strip only those three reports from the
tested seat and require byte-identical logs and ticks. A soldier first
seen in the window can have been in training before it began. Exclude
the soldier himself. Use the latest position sample before or at his
first hit dealt or received. Leave a missing or stale sample blank.
All the first contacts summarized here had a sample less than one
second old.

| First 15 minutes after the order | New soldiers | Reached combat | Alone within six tiles | At least three allies | Died |
| --- | ---: | ---: | ---: | ---: | ---: |
| Player map, proactive | 15 | 15 | 1 | 11 | 5 |
| Player map, eight purchases | 14 | 14 | 1 | 6 | 14 |
| Player map, threat | 12 | 10 | 1 | 5 | 10 |
| 1951, proactive | 13 | 11 | 8 | 2 | 10 |
| 1951, eight purchases | 8 | 8 | 6 | 2 | 8 |
| 1951, threat | 7 | 6 | 3 | 1 | 5 |

The [orders and losses](results/classic_stone_troops.csv) and
[positions](results/classic_stone_positions.csv) include overlapping
five- and 15-minute windows. Count a recruit once per window. On 1951
the eight capped replacements absorbed 40 hits from 12 attackers.
Seven struck an enemy. All six who arrived alone died. Mere proximity
does not establish that a teammate was fighting the same target.

## A soldier assigned twice

On 1951 seat two with the eight-purchase rule, a spearman first
appeared at 2,539,403 ms. He was the only soldier in the last
roster before the militia sent him to cover 25 workers against 12
raiders. Three replays agree through that call at 2,542,411 ms.

* The militia sent him straight in. He died 35.809 seconds later.
* Suppressing the dispatch left him available to the army. It ordered
  him to attack the same enemy **56 milliseconds later**. He died
  32.347 seconds after the original call.
* Moving him to the town and reserving his orders for nine seconds
  at a time kept him alive until 3,524,980 ms. His next attack order
  came 85.465 seconds after the first call. It included five citizens.

The first experiment is `Pause`. The second is `Meet`. Both change
the Stone response to more than four visible raiders when fewer
than four eligible soldiers would be dispatched. Keep the original
order if any selected soldier is close enough to fight or there are
already two friendly soldiers within six tiles of the target.
`Meet` tries to pull eligible troops within 12 tiles back to town
and uses the militia timer to keep the group planner from immediately
overriding that order. It can also reserve a distant soldier who never
moves to the meeting point. That is a flaw to test separately.

The [regrouping branches](results/classic_stone_rally.csv) repeat
the affected dispatch under four draw counts. Each row sums four
differences against the same recruiting policy. Positive army values
are additional living troops. Positive death values are extra citizen
losses. The income measure is stock credits in the 15-minute window.

| Start and recruiting rule | Deaths at 5 min | Army at 5 min | Deaths at 15 min | Income at 15 min | End military exchange | End net lead | Median net lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1951, eight purchases | −88 | +30 | −127 | +2,600 | −4,000 | +121,866 | +31,454 |
| 1951, proactive | −104 | +28 | −124 | +4,605 | −14,720 | +146,850 | +37,621 |
| 1951, ordinary | −12 | +12 | −12 | +794 | +460 | +6,319 | +12,471 |
| Player map, proactive with extra iron | +11 | +15 | +15 | −1,114 | −21,295 | −144,278 | −34,976 |

Both emergency policies hit the same crisis on 1951, so the eight
comparisons are **one crisis**. Without regrouping all eight games
were lost. With regrouping seven reached the time limit and the last
one lasted 44m45s longer. In the ordinary opening on this map the
first change concerned two soldiers, eight raiders and a single
worker. It saved three workers in the first 15 minutes in each
branch. A later swing of 205 additional citizen deaths in the
ten-draw case made the final total 131 worse.

On the player map, ten soldiers were alive even though just one was
eligible to answer the call. The troop count near the target, the
size of the available response and the size of the entire army can
be very different. The first decision changed at 3,037,668 ms.
The eight-purchase player replay never activated this response.

## Did the citizens help?

At 2,627,876 ms the same spearman and 13 citizens received orders
to attack six raiders. We repeated just this call and then withheld
citizen orders for 30 seconds in a third game. Both interventions
are timing probes confined to the test. The first changed log line
is the militia roster. The spearman kept his original target.

The [mixed defense audit](../../tools/classic_ai/pilots/recovery/mixed_response.py)
verifies the group receipts, identifies the single soldier in the
original game by his typed death record and follows the same 13 worker
IDs in every run. Of those 13, five shared his attack target. All five
hit an enemy and one died.

| Orders | Citizen damage in 60s | Deaths in 60s | Crew deposits in 5 min | Town deposits in 5 min |
| --- | ---: | ---: | ---: | ---: |
| Original | 128 | 3 | 210 | 1,767 |
| Skip one call | 40 | 1 | 225 | 1,792 |
| Wait 30 seconds | 41 | 2 | 120 | 1,762 |

Only one worker had made a delivery during the minute before the call.
None delivered anything in the following minute in any of the three
games. Skipping one call still allowed a second call that mobilized
ten citizens. The [worker histories](results/classic_stone_workers.csv)
report actual deposits beginning at the order. The regular economy
windows start at the preceding sample and include refunds. The two
methods measure different intervals and quantities.

Compared to the original order, the town had nine fewer troops five
minutes after skipping a call and ten fewer after waiting 30 seconds.
At 15 minutes the gaps were five and one respectively. A gain of two
workers over 30 seconds is insufficient to settle the decision.

## Why there was so little wood

Seven of the 13 citizens had most recently been sent to tree 442.
Two earlier cutters assigned there died at 2,585,143 and 2,587,413 ms.
The log recorded a warning until 2,707,413 ms. At 2,588,435 ms
three more citizens were ordered to the same tree. Classic records
these losses in Stone but the [alternate forest search](CLASSIC_CUTTER_LOSSES.md)
starts in Copper.

We enabled the same search one age earlier. Each first redirected
order had a reachable alternative near a completed drop point,
outside the recorded danger and away from visible armed enemies.
The [first cutters](results/classic_stone_trees.csv) are the same
IDs on both sides. Count wood until the worker receives a new order
or five minutes pass, whichever comes first.

| Start | Tree change | Wood delivered on the original job | Wood on the new job | Town wood at 5 min | Town income at 15 min |
| --- | --- | ---: | ---: | ---: | ---: |
| 1951 and 1952, ordinary, both seats | 442 → 526 and 414 → 515 | 30 | 60 | +56 | −302 |
| 1951, eight purchases | 442 → 521 | 0 | 30 | +323 | +440 |
| 1951, eight purchases and regrouping | 442 → 521 | 0 | 30 | +97 | −293 |

The two ordinary first seats and the player opening never changed.
The last two rows concern the same worker under two defensive policies.
In one control he died. In the other he was reassigned. The destination
worked in both replays. The two ordinary starts that changed together
ended with 155 more citizen combat deaths. Keep testing how workers
reach safe jobs and how many other workers follow them.

## How to reproduce a decision

The [paired games](results/classic_stone_games.csv) identify all
48 comparisons. The [economy](results/classic_stone_work.csv),
[first changed windows](results/classic_stone_windows.csv) and
[combat](results/classic_stone_combat.csv) tables use the same
panel keys. A panel can reuse a control. Do not pool the panels as
independent trials. Windows use 30-second economy samples. The
individual hit and death times in the decision study are exact
simulation times. Blank fields indicate missing events or incomplete
windows.

For the game data, simulator and player-map settings follow the
[university replay](CLASSIC_BRONZE_MATERIALS.md#replay). The same PGO
simulator was used for every game in this study. The following
example reproduces the lone spearman in seat two of 1951. Start
in the `f9dfc8d1f2` checkout. Set absolute paths for `sim`, a fresh
`out` directory and this report's checkout `report`.

```bash
set -euo pipefail
p="$report/tools/classic_ai/pilots/recovery"
mkdir -p "$out/arms" "$out/seat1" "$out/seat2"
single="$out/arms/rngstockWave00"
meet="$out/arms/rngstockWaveMeet00"
mkdir "$single"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$single/main.lua" 0
cp data/ai/classic_lua/units.lua "$single/"
for name in stoneGuard stoneField stoneWave; do
    patch -s -F0 "$single/units.lua" < "$p/escort_trials/$name.patch"
done
cp -R "$single" "$meet"
cp data/ai/classic_lua/militia.lua "$meet/"
for name in stonePause stoneMeet; do
    patch -s -F0 "$meet/militia.lua" < "$p/escort_trials/$name.patch"
done
export EE_AI_EXP=deposits,spending
run_stone_trial() {
    local tag=$1
    python3 -IB tools/classic_ai/local_duel.py "$out/seat2/$tag/1951" \
        --seed 1951 --exe "$sim" --seconds 9000 --candidate-seat 2 \
        --candidate "$out/arms/$tag" --random-civ
}
run_stone_trial rngstockWave00
run_stone_trial rngstockWaveMeet00
printf 'seed,seat,offset\n1951,2,0\n' > "$out/case.csv"
python3 -IB "$p/copper_counterfire.py" "$out/seat1" "$out/seat2" \
    "$out/case.csv" "$out/meet.csv" --from-start --baseline stockWave \
    --trial stockWaveMeet --modules militia.lua
repeat_stone_decision() {
    python3 -IB "$p/decision_rolls.py" "$out/meet.csv" "$out/seat1" "$out/seat2" "$@"
}
repeat_stone_decision --prepare "$out/arms"
for branch in "$out"/arms/rng*At*R*00; do
    run_stone_trial "${branch##*/}"
done
repeat_stone_decision --score "$out/draws.csv"
```

For the other purchases, apply `stoneGuard` for threat only, then
`stoneField` for proactive replacement. Apply `stoneWave` for the
eight-purchase cap or `stoneRally` for the low-army rule. The
two-minute extension adds `stoneRecover` to `stoneRally`.
The `stock` variants keep ordinary jobs. The `stone` variants add
`steadyIron` to the tested player's economy on both sides
of each comparison. The opponent always runs ordinary Classic. Each of
`holdIron` and `steadyIron` changes the unmodified `econ.lua`.
`stoneTrees` changes the original `resource.lua`.

For the single-call and 30-second measurements, add `skipCrew` or
`waitCrew` directly to the regrouped militia file. Compare with
`stockWaveMeet` using `--replace-militia --from-start`. Pass
the verified pair, seat folders, soldier ID `33554729`, unit type
`inf02_spearman` and output path to the mixed defense audit.
Use the recruit observer with the same prepare and score arguments
as the draw test to check first contact on a purchase pair. Run
the generated `*Team00` scripts between those two commands.
