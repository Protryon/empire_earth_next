# Buying time at a mine

The first local policy moved just the miner taking a close melee hit if a
mobile defender within nine tiles of the deposit can hurt the
attacker and reach the site. Every ordered step is at most two
tiles. The starting and requested tiles must both be within three
tiles of the assigned deposit. The other workers keep their jobs.
Classic now also accepts [a tower covering the deposit and the
pursuer](CLASSIC_TOWER_DODGE.md) against a small raid when no
mobile defender qualifies. The results below isolate the original
mobile defender rule.

## What the orders do

The engine can replace `gather` with `move` before the script receives
the hit. Follow the [last accepted mineral assignment](../../data/ai/classic_lua/resource.lua)
for a worker still held by the script. The miner prefers to open a
gap to the attacker and move toward help. The [policy](../../data/ai/classic_lua/militia.lua)
checks land, connectivity and remembered tower danger. There is no
peek at the enemy's private orders.

* An enemy soldier with range below three tiles must hit within
  two tiles. A step cannot start for a bystander. The engine retains
  its own individual reactions when there is no suitable guard.
* The script waits at least 900 ms between steps. Once a chase
  starts, it can react to nearby attackers for up to 15 seconds.
  A new hit can start another sequence. Each step needs a guard.
* When the immediate threat has gone, an idle miner or one still
  making that step can return to the same mine if the assignment
  still holds and there is room. A newer job takes precedence.
  The bounds apply to requested moves. Actual movement can differ
  because of collisions, pathfinding and engine flight.

`militia.step` records the worker, site, origin, destination, elapsed
time and guard after an accepted one-worker move. `militia.resume`
records an accepted return. Count these separately from area alarms,
tower route corrections and automatic flight. See the [Lua tests](../../tools/classic_ai/mine_tests.lua).

## Does it distract an attacker?

The [mine raid fixture](../../tools/classic_ai/battles/miners.lua)
runs six citizens at a gold mine with a settlement. Three short
swordsmen, three horsemen, four phalanxes or two spear cavalry
attack after 18 seconds. The attackers focus on workers and can
change targets. Reinforcements are either absent, a lone phalanx at
four seconds, or two more phalanxes than attackers at three, ten
or 21 seconds after the raid spawns. Reverse both seats and the
direction of approach. All units use ordinary movement and combat.
The test harness sets up the encounter and samples both players.
Only the owner runs the worker policy.

Measure the first 30 seconds from the first blow. The scorer samples
each raider's attack target about twice per second. An attacker-second
means one live raider targeting the first victim for one second.
Stop counting on a target switch or either death. Count a later
return to the same victim only while the target matches. The opener
is the soldier who landed the first hit. A separate column measures
time lost to raider deaths. This avoids treating dead attackers as
free to pursue another worker.

Across [160 matched starts](results/classic_miner_raids.csv)
on seeds 1843 and 1961 the [attacker traces](results/classic_miner_targets.csv)
give these totals. End means 150 seconds into the test. Gold is
extracted ore. Settled deliveries are measured in full matches.

| Measure | Area retreat | Engine flight alone | Local dodge | Require two guards |
| --- | ---: | ---: | ---: | ---: |
| Opener seconds on the first miner | 3,594 | 2,599 | 2,640 | 2,564 |
| All raider seconds on that miner | 6,731 | 5,155 | 5,012 | 5,010 |
| Other miners lost within 30 s | 46 | 125 | 141 | 128 |
| Gold in 30 s | 153 | 1,996 | 1,923 | 1,953 |
| Gold by end | 1,446 | 6,916 | 6,954 | 7,146 |
| Miners alive at end of 960 | 374 | 368 | 405 | 402 |
| Raiders alive at end | 134 | 146 | 108 | 146 |

The old retreat kept raiders occupied but effectively stopped the
mine. The local dodge had mixed results on distraction. Relative to
engine flight alone, the opener spent 41 extra seconds targeting
the first miner. Total time across raiders fell by 144 seconds and
38 more attackers died by the end. The other miners took more early
damage. The extra survivors came later.

The first victim died by the end under both policies in 146 paired
fights. Within that subset the opener spent 2,249 versus 2,313 seconds
targeting the worker. All-raider focus fell from 4,680 to 4,648
seconds. Other losses in 30 seconds increased from 114 to 126.
At the end there were 312 versus 339 survivors. This subset is a
description of fatal distractions. Conditioning on survival can
bias a comparison. Use all 160 starts to assess the policy.

Backup timing mattered. With a full force at three seconds, survivors
rose from 116 to 140. At ten seconds they went from 113 to 115. With
no help both sides saved 20 workers in 32 raids. A lone guard gave
three more survivors but cost 179 gold. Waiting for two approaching
defenders improved extraction overall at the expense of raider kills.

The earlier [support screen](results/classic_miner_support.csv) and
[step comparison](results/classic_miner_steps.csv) reuse the **same**
80 starts on seed 1952. Their two common policies matched exactly.
Engine flight saved 190 workers. One move per hit saved 183. Steering
more sharply toward help saved 196. Following threats out to four
tiles saved 203. Repeated short steps against close threats saved
211 and increased focus on the first miner by 50.5 attacker-seconds.
That increase in total focus did not repeat on the two other seeds.

## Full games

Use the [same 16 starts](results/classic_fifth_input.csv) as the
[game five stress test](CLASSIC_GAME_5.md), with both seats, zero
extra random draws and a single changed player against unmodified
Classic. Each comparison ends at its own last common sample, at most
150 minutes. The windows count positive stock credits including
refunds. Deliveries use the actual deposit events. The net lead
subtracts worker and military losses at list prices from both sides'
deliveries before comparing them.

### What the dodge adds

[Against automatic flight](results/classic_miner_dodge.csv) the first
different order was a local step in 14 games. The other two games
repeated exactly. In the [14 affected openings](results/classic_miner_dodge_first.csv)
the first miner survived 206 seconds in aggregate versus 250 with
the dodge, counting up to 30 seconds each. Nine versus seven died.
Nearby losses rose from 12 to 17. Full games log hits. A gap between
hits cannot establish time spent pursuing a particular target.

The [first order for each miner](results/classic_miner_dodge_contacts.csv)
gives 488 accepted steps and 150 distinct workers. The named guard hit
an enemy within six tiles of the deposit in 121 of 150 windows and
while the miner was alive in 80. In 29 of those 80 cases the miner
then died within the window. In total 89 died and six received a new
order for that same mine within 30 seconds. A miner may also be
assigned different work. These overlapping windows describe the
trial and do not identify 150 independent encounters.

| Measure | Automatic flight | Local dodge |
| --- | ---: | ---: |
| Land combat deaths within two minutes of first change | 40 | 32 |
| Land combat deaths within ten minutes | 148 | 130 |
| Fifteen-minute stock credits | 148,706 | 151,731 |
| Citizens and boats lost in those fifteen minutes | 248 | 200 |
| Army losses in those fifteen minutes | 413 | 389 |
| Buildings lost in those fifteen minutes | 35 | 25 |
| Land workers at the last common sample | 1,963 | 2,004 |
| Troops at that sample | 1,051 | 1,007 |
| Land citizen combat deaths through that sample | 1,525 | 1,565 |
| Enemy land citizen combat deaths | 1,105 | 1,060 |
| Deliveries | 1,632,564 | 1,669,075 |
| Military exchange | −21,200 | +10,015 |
| Net lead | −57,754 | +53,282 |

The [income windows](results/classic_miner_dodge_window.csv) start on
the last 30-second sample before the order change. Income rose in nine
of 14 at fifteen minutes. The median gain was 27, the mean 216.
[Death clocks](results/classic_miner_dodge_places.csv) instead start at
the order itself. [End positions](results/classic_miner_dodge_work.csv)
and [earlier jobs](results/classic_miner_dodge_orders.csv) use the common
cutoff. The [net lead](results/classic_miner_dodge_balance.csv) improved
on six of eight maps with a mean gain of 6,940 per pair and median
6,716. Dropping any one map still left at least 4,265 on average.
[Extending one-sided time limits](results/classic_miner_dodge_finishes.csv)
did not change a resolved winner.

### Why one defender is enough to start

The [two-guard trial](results/classic_miner_two.csv) required at
least two defenders close to the mine, attacking or headed toward
it. Its guard search was also one tile shorter. Only one defender
had to remain for follow-up steps. Its [81 miners](results/classic_miner_two_contacts.csv)
and [14 initial contacts](results/classic_miner_two_first.csv)
are a different selection. It improved
[short-term income](results/classic_miner_two_window.csv),
[deliveries](results/classic_miner_two_work.csv) and
[net lead](results/classic_miner_two_balance.csv) over engine flight
with [no winner reversal](results/classic_miner_two_finishes.csv).

For the decision use [matched clocks against the one-guard rule](results/classic_miner_guards.csv).
The two-guard rule lost on [fifteen-minute income](results/classic_miner_guards_window.csv)
in nine of twelve changed games. It cost 15,130 in
[deliveries](results/classic_miner_guards_work.csv) across the full panel
and reduced the [net lead](results/classic_miner_guards_balance.csv)
by 52,542. It lost 22 fewer land citizens, killed 80 fewer enemy
citizens and retained 57 more troops. The
[one unmatched finish](results/classic_miner_guards_finishes.csv)
resolved to the same result. Keep one guard for now. The casualty
tradeoff and limited samples warrant continued testing.

### Compared with the version in game five

[Area retreat versus the combined change](results/classic_miner_home.csv)
captures both keeping crews at their jobs and adding short dodges.

| Measure | Area retreat | Keep working and dodge |
| --- | ---: | ---: |
| Fifteen-minute credits | 121,484 | 126,919 |
| Citizens and boats lost in that window | 99 | 180 |
| Land workers at the last common sample | 1,919 | 2,092 |
| Troops at that sample | 1,057 | 870 |
| Land citizen combat deaths | 1,038 | 1,462 |
| Enemy land citizen combat deaths | 956 | 999 |
| Deliveries | 1,548,574 | 1,640,822 |
| Military exchange | 0 | +4,990 |
| Net lead | −13,524 | +53,021 |

[Income](results/classic_miner_home_window.csv) rose in 13 of 16
at fifteen minutes. [Deliveries](results/classic_miner_home_work.csv)
rose 6%. Over the common horizon the
[net lead](results/classic_miner_home_balance.csv) improved on five of
eight maps. The median pair gained 12,813.5 and the mean gained
4,159. Dropping any map left a positive mean. The
[four continuations](results/classic_miner_home_finishes.csv) repeated
42,176 tick records and 290,950 events before going past 150 minutes.
Both policies had three wins, three losses and ten unresolved games.
The data do not establish better odds of winning.

[After the first order change](results/classic_miner_home_places.csv),
the extra 424 deaths split into 92 fewer within 12 tiles of the
current town, 220 more at distances 13–24, and 296 more at 25+.
Seeds 1951 and 1954 in seat two contributed +204 and +107 overall.
The first had a two-minute stretch with 68 dead and no nearby
soldiers recorded for any of them.

The [accepted job audit](results/classic_miner_home_orders.csv)
uses the whole matched clock, including both sides' twelve earlier
losses. For deaths 25+ tiles from town, 400 of 551 had no friendly
soldier within ten tiles, up from 173 of 255. The last accepted
order before contact or before the intervening recall was a gather
order for 350 of the 551. Only 126 of those orders were less than
or equal to three minutes old at contact.

Look for damage to a different friendly unit within six tiles of
the eventual death, during the 30 seconds **before** a recent gather,
build or repair order. Such cases rose from 53 to 56. Death locations
can be on the way to work. A separate check around the known
mineral destination found only two such recent distant assignments
under the new rule. The old retreat itself can obscure the original
work and move the death site. Check defending established crews and
assembling reinforcements before tightening every new assignment.

The two-guard rule against the old policy also gained income.
Compare its [games](results/classic_miner_cautious.csv),
[windows](results/classic_miner_cautious_window.csv),
[workers](results/classic_miner_cautious_work.csv),
[map balances](results/classic_miner_cautious_balance.csv) and
[extensions](results/classic_miner_cautious_finishes.csv) separately.
Its mean net lead advantage was 743 and could change sign when
dropping a single map.

## Reproduce the policies and raids

Use absolute paths. Set `report` to the checkout that added this
report, `sim` to the PGO simulator used in game five (SHA-256 begins
`c43b19697b56`) and `out` to an empty directory. Run the battle tool in
the report checkout with a prepared data tree. It uses a private
cleared arena. The campaign used the game-five data at `27927bb664`
and the new battle tools. The worker policy is supplied explicitly.
The arena settings, scripts and input hashes go to `setup.json`.
The policy names below identify recorded trials. Only the installed
Classic script plays in a normal game.

```bash
cd "$report"
p="$report/tools/classic_ai/pilots/recovery"
script=data/ai/classic_lua/militia.lua
git show 27927bb664:"$script" >"$out/guardPass.lua"
git show d20cc11644:"$script" >"$out/steadyLabor.lua"
cp "$script" "$out/turnMiner.lua"
echo "adcabb1f95c91065f001d832cf1342852582a5a09d3e8ba23d28799f245774db  $out/turnMiner.lua" | sha256sum -c -
for rule in holdShield tightKite flowMiner onceMiner steerMiner; do
    cp "$out/turnMiner.lua" "$out/$rule.lua"
    patch --batch -F0 "$out/$rule.lua" <"$p/escort_trials/$rule.patch"
done
function run_mine_raids() {
    local group=$1 seeds=$2 rule
    local args=()
    shift 2
    for rule in "$@"; do args+=(--policy "$rule" "$out/$rule.lua"); done
    python3 -IB tools/classic_ai/battles/mines.py "$out/$group" --jobs 2 --exe "$sim" \
        --seeds $seeds "${args[@]}"
}
run_mine_raids raids '1843 1961' steadyLabor turnMiner holdShield guardPass
run_mine_raids steps 1952 steadyLabor turnMiner steerMiner flowMiner onceMiner
run_mine_raids support 1952 steadyLabor turnMiner tightKite holdShield
python3 -IB tools/classic_ai/battles/mines.py "$out/raids" --rescore
```

## Reproduce the game comparisons

Start from the [game five paired runs](CLASSIC_GAME_5.md#reproduce-the-paired-games)
in the same output directory. Reuse `rnghome00` and `rngsteadyLabor00`
and their games. Keep `p` and `pairs` as in that procedure. Use a
separate benchmark checkout at `27927bb664` for the fixed opponent.

```bash
cd "$benchmark"
export EE_AI_EXP=deposits,spending
pairs="$report/docs/Ai/results/classic_fifth_input.csv"
for rule in turnMiner holdShield; do
    policy="rng${rule}00"
    cp -R "$out/rnghome00" "$out/$policy"
    cp "$out/$rule.lua" "$out/$policy/militia.lua"
    while IFS=, read -r seed seat offset; do
        for horizon in 9000 18000; do
            if [[ $horizon == 18000 ]]; then
                if [[ $seed != 1959 && $seed != 1961 ]]; then continue; fi
                if [[ $rule == holdShield && $seed == 1961 && $seat == 1 ]]; then continue; fi
            fi
            python3 -IB tools/classic_ai/local_duel.py "$out/$horizon-$seat/$policy/$seed" \
                --random-civ --exe "$sim" --seconds "$horizon" --seed "$seed" \
                --candidate "$out/$policy" --candidate-seat "$seat"
        done
    done < <(tail -n +2 "$pairs")
done
function compare_miner_policies() {
    local name=$1 base=$2 trial=$3
    local extra=()
    if [[ $base != home ]]; then extra+=(--replace-militia); fi
    python3 -IB "$p"/copper_counterfire.py "$out"/9000-{1,2} "$pairs" "$out/$name.csv" \
        --baseline "$base" --trial "$trial" --modules militia.lua --from-start \
        --longer "$out"/18000-{1,2} --effects "$out/$name-balance.csv" "${extra[@]}"
    python3 -IB "$p"/playtest_economy.py matched "$out"/9000-{1,2} "$out/$name.csv" "$out/$name-work.csv"
    if [[ $base == steadyLabor ]]; then
        python3 -IB "$p"/mine_contacts.py "$out"/9000-{1,2} "$out/$name.csv" "$out/$name-contacts.csv"
    fi
    if [[ $trial == turnMiner ]]; then
        python3 -IB "$p"/copper_casualties.py "$out/$name-places.csv" "$out/$name.csv" \
            --base "$base" --orders --roots "$out"/9000-{1,2}
        python3 -IB "$p"/copper_risk_jobs.py "$out"/9000-{1,2} "$out/$name.csv" "$out/$name-orders.csv"
    fi
}
compare_miner_policies home home turnMiner
compare_miner_policies dodge steadyLabor turnMiner
compare_miner_policies guards turnMiner holdShield
compare_miner_policies two steadyLabor holdShield
compare_miner_policies cautious home holdShield
```
