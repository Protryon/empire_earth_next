# Stop chasing a raider away from work

Classic now ends a citizen's militia attack when the citizen or the
visible target gets more than **15 tiles from the hit that started
that order**. This extends the [Copper rule](CLASSIC_MILITIA.md) to
Prehistoric and Stone in ordinary games. If the target disappears,
only the citizen's position is known. A new order takes precedence.
The army can keep pursuing. An accepted stop lets the economy give
the citizen a job.

This is separate from the [two-tile dodge](CLASSIC_MINER_DEFENSE.md).
That move buys time for military help when a single miner is hit.
In the playtest the workers left the site while following the
attackers. Deathmatch and the decision to call a
militia are unchanged.

## The same workers in three fights

At 26m20s in [game five](CLASSIC_GAME_5.md), 24 citizens took
orders against two of eight spearmen. The [selection audit](results/classic_fifth_chase.csv)
matched both batches of 11 and 13 against the command checksums.
The next militia orders included seven soldiers each. The groups
of eleven and seven citizens in those orders were **18 of the
original 24**. Counting each call as a new force would count those
18 people twice.

* In the first minute, thirteen workers dealt 144 damage. One died
  three tiles from home.
* Within two minutes all 24 had dealt damage, 320 in total. Ten
  more died 25 to 37 tiles from home. Four died to a tower and six
  to spearmen. No one had received a new gather order.
* By three minutes all 13 survivors had a new gather order.
  A gather order alone cannot verify deliveries. The recording has
  no per-worker deposit stream.

The death distances in this log use the town as origin and round
down to whole tiles. They describe where people died. The actual
order limit uses squared distance to the attack site, which can be
a remote resource.

## How far should a worker follow?

The [arena](../../tools/classic_ai/battles/pursuit.lua) starts four
crews of six around separate gold mines and drop sites. At 18 seconds
four clubmen in Prehistoric or four or eight spearmen in Stone
approach. At 27 seconds they either keep attacking or get a single
move order toward a point 10 or 32 tiles from the center of the
mines. A hostile tower is 35 tiles out. After that move there is no
scripted retreat. The engine can take them farther. Crossing the
15-tile circle here is measured from the center of the four mines.
The worker policy still uses the individual hit location.

Each policy also faces four spearmen in Copper as a control. Reverse
the start and repeat as each player. Compare the same deployment,
simulation hashes, crew jobs, attacks and first contact. A second
hash checks for differences before 27 seconds. The six-tile rule
was the only one to change a replay before the withdrawal. It
interrupted 12 Stone openings while raiders were still fighting.

[Five-minute fights](results/classic_chase_raids.csv) on seed 1879
include 12 starts per order before Copper. The totals below cover
those 36 starts. The 12 Copper controls were identical in every arm.

| Limit | Citizens killed | Killed by tower | Raiders killed | Gold extracted | Gold delivered |
| --- | ---: | ---: | ---: | ---: | ---: |
| None before Copper | 117 | 50 | 118 | 16,629 | 8,370 |
| 6 | 73 | 0 | 64 | 20,986 | 11,865 |
| 10 | 67 | 0 | 69 | 20,299 | 11,940 |
| 15 | 67 | 0 | 75 | 19,399 | 11,910 |
| 19 | 67 | 0 | 80 | 18,767 | 11,670 |
| 22 | 67 | 0 | 84 | 18,376 | 11,175 |

With a 15-tile limit the twelve stationary fights matched the
original exactly. On the long withdrawal it prevented all 50 tower
deaths and increased deliveries from 2,070 to 4,305. Only one raider
died instead of 20. On the shorter withdrawal neither side of the
comparison lost a worker. The old policy killed 34 raiders, 27 of
them beyond 15 tiles. The new rule killed ten, one beyond 15 tiles.
Giving workers another four tiles bought five more raider kills at
a cost of 240 gold. A six-tile limit cost six extra workers in the
stationary fights.

An earlier three-minute run on seed 1867 also eliminated all 48
tower deaths and kept local combat intact. Deliveries were still
equal at that point despite 1,645 more gold extracted. The extra
two minutes in the second experiment let workers unload more ore.
The two five-minute runs shared two policies. All 96 repeated
records matched, leaving 384 distinct records from 480 runs. A
separate 80-pair Bronze check with the single-mine fixture
reproduced all worker outcomes and attacker timings.

## Does releasing the workers help in full games?

Use the [eight maps](results/classic_chase_input.csv) already used
for the game five pressure tests. Both players start in Prehistoric.
Change one seat at a time, keeping the opponent, map, civilizations
and random draw count fixed. These are high-pressure starts chosen
for worker tests. They cannot estimate a general win rate.

The [16 pairs](results/classic_chase_games.csv) include 11 identical
replays. The first different order in the other five was a pursuit
stop in Stone. Follow the **same 51 citizens** and the seven distinct
targets of their preceding attack orders on both sides of those five
decisions. Later stops do not add people to that comparison.

| [After the first stop](results/classic_chase_crews.csv) | 5 min old | 5 min limit | 15 min old | 15 min limit |
| --- | ---: | ---: | ---: | ---: |
| Original workers dead | 27 | 0 | 31 | 2 |
| Original workers with a new gather order | 34 | 51 | 34 | 51 |
| Delivered by those workers | 285 | 1,102 | 1,757 | 4,050 |
| Delivered by the player | 9,223 | 9,966 | 32,827 | 34,588 |
| Damage dealt by those workers | 683 | 15 | 683 | 40 |
| Targets killed | 5 | 1 | 6 | 3 |
| Damage by those targets to others | 189 | 261 | 300 | 640 |
| Damage by those targets near the site | 6 | 39 | 117 | 99 |

Both columns at each time are measured after the decision in
the trial, using the same clock in the control. Damage to others
excludes the original workers. Damage near the site counts impacts
within 15 tiles of the first recorded hit site on the stop order.
The measures overlap. Six surviving or returning targets damaged
other units or buildings within 15 minutes, compared with four
without the limit. A worker returning to production can leave a
live enemy for the army to deal with.

Every affected pair lost fewer of the original workers in the
first five minutes. Total deliveries improved in four. The mean
gain was 148.6 and the median was 150. At 15 minutes the mean was
352.2 and the median 589. [All combat losses](results/classic_chase_combat.csv)
include the entire town. Land citizen losses fell from 36 to two
at five minutes and from 76 to 18 at fifteen. The fifteen-minute
military exchange at list cost fell from −370 to −730. Enemy
citizen losses went from 21 to 22.

The [staffing windows](results/classic_chase_windows.csv) start at the
preceding 30-second sample and include refunds in production. Use the
per-worker table above for actual loads. The [full work records](results/classic_chase_jobs.csv)
cover each pair's last common sample up to 150 minutes.

* Citizen combat deaths went from 1,623 to 1,432. Deliveries fell
  from 1,689,746 to 1,682,665, about 0.4%. Army size at the common
  sample totaled 983 versus 976 and the workforce 1,996 versus 1,946.
* Military exchange fell from +10,240 to −14,260. The lead in
  deliveries after worker and military costs fell from +24,708 to
  +6,145. Three affected pairs improved the lead and two lost it.
  The [map analysis](results/classic_chase_effects.csv) gives a zero
  median and a mean decline of 1,160 per pair. The direction of
  the net change depends on which map is omitted. The reduction
  in own citizen deaths and the deterioration in military exchange
  both survive dropping any single map.
* On 1955 seat two, own military losses to enemy troops increased
  from 17,170 to 26,390. On 1959 seat two the enemy lost 11,900 to
  troops instead of 26,680. Classic reached Bronze 12m24s later on
  that start. These two games lost a combined 22,130 of military
  exchange. On 1956 seat one the control lost the town before
  Bronze and the trial still had 54 land workers at the common
  sample. None of these later swings isolates the cost of a
  particular chase.

Keep the existing 15-tile radius. It prevented the observed type
of distant losses, preserved local defense and put the same
workers back to work. The later military cost is a reason to
follow the remaining raiders and the army separately.

## Compare the same workers across all four limits

The first 10-tile stop in a game can free a different set of workers
than the first 15-tile stop. Start the clock at the earliest stop
in each of the [five affected starts](results/classic_chase_limit_input.csv).
Verify the first differing order in each arm was a stop for workers
previously attacking. Use the **same 28 people and five targets** from
the 10-tile decisions in all four games. This is a selected sample.
It is smaller and starts earlier than the 51-person comparison above.

| [After 15 minutes](results/classic_chase_limits.csv) | Original | 10 tiles | 15 tiles | 19 tiles |
| --- | ---: | ---: | ---: | ---: |
| Original workers dead | 20 | 7 | 1 | 6 |
| Delivered by those workers | 780 | 1,890 | 2,185 | 1,592 |
| Delivered by the player | 32,668 | 33,102 | 34,413 | 32,902 |
| Damage dealt by those workers | 351 | 205 | 0 | 35 |
| Targets killed | 5 | 3 | 3 | 3 |
| Damage by those targets to others | 367 | 554 | 435 | 382 |
| Damage by those targets near the site | 111 | 111 | 28 | 17 |

Ten tiles yielded the most worker deliveries in the first five
minutes, 660 versus 498 at 15 tiles. By 15 minutes the 15-tile
limit saved more of these workers and improved their deliveries
over the original on every start. Total deliveries rose on four of
five starts, with mean gain 349 and median gain 589.

For the longer comparison use the last sample shared by **all four**
policies, 116m30s on 1956 seat one and 150 minutes elsewhere. Count
these results once per start. The CSV repeats each final sample on
the three short-window rows for that game.

| Across five games | Original | 10 tiles | 15 tiles | 19 tiles |
| --- | ---: | ---: | ---: | ---: |
| Land citizen combat deaths | 442 | 490 | 346 | 474 |
| Delivered | 555,245 | 503,197 | 542,200 | 486,451 |
| Army at common sample | 377 | 296 | 378 | 280 |
| Military exchange | +15,715 | +4,440 | −5,290 | +15,435 |
| Lead after unit losses | +115,267 | −4,161 | +84,437 | −15,967 |

The 15-tile limit had the best lead of the three changes. Against
the original it gained a median 15,513 on the five maps but lost
a mean 6,166. Drops of 43,590 and 51,089 on 1955 and 1959 outweighed
the three gains. Keep the direct survival benefit visible alongside
this later military risk.

On 1956 seat one the [extended 15-tile game](results/classic_chase_finishes.csv)
repeated all 99,452 events and 10,544 tick records from the initial
150 minutes. Classic lost at 156m58s, about 21m47s later than the
original 135m11s. The original and 15-tile policies each ended
with one win, one loss and 14 unresolved pairs in the 16-game
comparison. We extended only the one uneven finish.

## Replay

Use absolute paths for the report checkout `$report`, an empty
`$out`, a checkout at `4034ebf8ba` for the arena, and `$benchmark`
at `27927bb664` for the live games. The runs used the PGO executable
`$sim` with SHA-256 starting `c43b19697b56`. The arena and live
games used identical militia scripts in the tested seat. In live
games the rest of the AI, including the scout, stayed at the
benchmark version. Use the report's tools and the corresponding
checkout's data root.

```bash
cd "$report"
p="$report/tools/classic_ai/pilots/recovery"
b="$report/tools/classic_ai/battles"
git show 4034ebf8ba:data/ai/classic_lua/militia.lua >"$out/logRiders.lua"
for rule in earlyChase sixChase tenChase longChase wideChase; do
    parent=earlyChase
    if [[ $rule == earlyChase ]]; then parent=logRiders; fi
    cp "$out/$parent.lua" "$out/$rule.lua"
    patch --batch -F0 "$out/$rule.lua" <"$p/escort_trials/$rule.patch"
done
# The first measurement needs the private playtest recording.
python3 -IB "$p"/worker_chase.py playtest "$HOME/game-5.log" "$out/first.csv" \
    --seat 2 --attack-ms 1580384 --seconds 600
```

Run the battle programs in a copy of the arena checkout with the
report's battle tools installed there. Each run checks the policy
file hashes before scoring. Use `--rescore` on completed directories
to check them again. The two longer panels share the first two
policies. Keep one copy of each after verifying equal replay hashes.

```bash
cd "$arena"
b=tools/classic_ai/battles
pair=(--exe "$sim" --policy logRiders "$out/logRiders.lua" --policy earlyChase "$out/earlyChase.lua")
python3 -IB "$b"/pursuit.py "$out/short" "${pair[@]}" --seeds 1867 --seconds 180
python3 -IB "$b"/pursuit.py "$out/narrow" "${pair[@]}" --seeds 1879 --seconds 300 \
    --policy tenChase "$out/tenChase.lua" --policy sixChase "$out/sixChase.lua"
python3 -IB "$b"/pursuit.py "$out/wide" "${pair[@]}" --seeds 1879 --seconds 300 \
    --policy longChase "$out/longChase.lua" --policy wideChase "$out/wideChase.lua"
python3 -IB "$b"/mines.py "$out/bronze" "${pair[@]}" --seeds 1867 --seconds 150
```

```bash
cd "$benchmark"
pairs="$report/docs/Ai/results/classic_chase_input.csv"
python3 -IB "$p"/copper_roll.py data/ai/classic_lua/main.lua "$out/rnghome00/main.lua" 0
export EE_AI_EXP=deposits,spending
for rule in logRiders earlyChase; do
    policy="rng${rule}00"
    cp -R "$out/rnghome00" "$out/$policy"
    cp "$out/$rule.lua" "$out/$policy/militia.lua"
    while IFS=, read -r seed seat offset; do
        python3 -IB tools/classic_ai/local_duel.py "$out/9000-$seat/$policy/$seed" \
            --random-civ --exe "$sim" --seconds 9000 --seed "$seed" \
            --candidate "$out/$policy" --candidate-seat "$seat"
    done < <(tail -n +2 "$pairs")
done
python3 -IB "$p"/copper_counterfire.py "$out"/9000-{1,2} "$pairs" "$out/games.csv" \
    --baseline logRiders --trial earlyChase --modules militia.lua --from-start --replace-militia \
    --effects "$out/effects.csv"
python3 -IB "$p"/playtest_economy.py matched "$out"/9000-{1,2} "$out/games.csv" "$out/jobs.csv"
python3 -IB "$p"/counter_pressure.py "$out"/9000-{1,2} "$out/games.csv" "$out/combat.csv"
python3 -IB "$p"/worker_chase.py matched "$out"/9000-{1,2} "$out/games.csv" "$out/crews.csv"
```

To repeat the four-way comparison and the one later finish, keep
the same environment and working directory.

```bash
active="$report/docs/Ai/results/classic_chase_limit_input.csv"
for rule in tenChase longChase; do
    policy="rng${rule}00"
    cp -R "$out/rnghome00" "$out/$policy"
    cp "$out/$rule.lua" "$out/$policy/militia.lua"
    while IFS=, read -r seed seat offset; do
        python3 -IB tools/classic_ai/local_duel.py "$out/9000-$seat/$policy/$seed" \
            --random-civ --exe "$sim" --seconds 9000 --seed "$seed" \
            --candidate "$out/$policy" --candidate-seat "$seat"
    done < <(tail -n +2 "$active")
done
python3 -IB "$p"/worker_chase.py limits "$out"/9000-{1,2} "$active" "$out/limits.csv"
python3 -IB tools/classic_ai/local_duel.py "$out/18000-1/rngearlyChase00/1956" \
    --random-civ --exe "$sim" --seconds 18000 --seed 1956 \
    --candidate "$out/rngearlyChase00" --candidate-seat 1
python3 -IB "$p"/copper_counterfire.py "$out"/9000-{1,2} "$pairs" "$out/extended.csv" \
    --baseline logRiders --trial earlyChase --modules militia.lua --from-start --replace-militia \
    --longer "$out"/18000-{1,2}
```
