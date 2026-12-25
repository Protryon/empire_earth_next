# Can one miner buy time under a tower?

When a miner takes a close melee hit, Classic first looks for a
mobile defender that can reach the deposit and hurt the attacker.
If none qualifies, it can use a completed, armed tower within nine
tiles instead. The tower must be able to hurt the attacker. Its
**current** range must cover both the attacker and the deposit.
Classic counts visible armed enemy soldiers within ten tiles of the
deposit. With more than four, it leaves the engine's existing escape
order alone. It rechecks those conditions at each step.

Keeping one miner at work could also delay the next soldier.
The [reserve follow-up](CLASSIC_MINE_RESERVES.md) traces the
first blocked purchase and tests the new emergency allowance.

The [two-tile limit, three-tile leash and job checks](CLASSIC_MINER_DEFENSE.md)
stay in effect. Only the miner under attack gets a new move. A
`militia.step` with `cover=tower` records an accepted order.
A tower in range can have another target. Check actual hits before
crediting it for the defense.

## Two ways to make the attack less productive

Raider time spent pursuing a doomed worker can spare someone else.
A tower that kills a raider early can also **shorten** that pursuit.
In the small scripted fights the second effect was important.

* Start one clock at the first hit on a miner. For 30 seconds,
  sample each attacker's actual attack target. Clip at each death
  and count a return to the target only when the attacker reacquires
  it. Also count the time lost to attacker deaths before the window
  ends. Track work and losses of the five other miners separately.
* Start a second clock at the raid spawn. For one minute, count live
  worker time, observed gathering time, ore removed, damage and
  casualties, including raids stopped before a miner gets hit.
  Gathering requires a gather action on this deposit, an adjacent
  tile and no wait. Clip the observed work intervals at death.
* Count survivors and extracted ore at 150 seconds. Extraction includes
  the same opening work in each arm. A carried load can still be lost.
  Full games measure actual deliveries.

### Small raids

The [paired results](results/classic_tower_raids.csv) compare the
existing mobile guard rule with the four-enemy limit on tower cover.
Each fight has six miners, a settlement, a Bronze guard tower, and
two to four raiders of one type. There are 224 attacks from the
front and 448 from the sides. The attacking script focuses on the
nearest visible worker and tries to keep that target until it
disappears. The defenders either fight without reinforcements or
get pikes 21 seconds after the raid starts. The engine resolves
movement and combat. Both seats and both orientations are represented.

| Across 672 fights | Soldier cover | Soldier or tower |
| --- | ---: | ---: |
| First miner killed by the end | 509 | 447 |
| Attacker-seconds targeting that miner in 30 s | 15,659 | 14,883 |
| Attacker-seconds lost to deaths in 30 s | 16,006 | 18,356 |
| Other miners lost in 30 s | 442 | 452 |
| All miners killed in the first minute | 1,215 | 1,067 |
| Attackers killed in the first minute | 1,730 | 1,830 |
| Worker-minutes spent gathering in the first minute | 2,671 | 2,852 |
| Gold extracted in the first minute | 14,612 | 15,825 |
| Miners alive at end | 2,679 | 2,864 |
| Gold extracted at end | 36,694 | 39,448 |
| Attackers alive at end | 87 | 72 |

Twenty raids ended without a hit on any miner. The first-hit
statistics cover the other 652. The 336 starts without any mobile
help gained 142 survivors and 1,953 gold. The other 336 gained 43
survivors and 801 gold. Across the two approaches, 164 starts gained
survivors, 60 lost survivors and 448 tied. For ore the counts were
308 better, 106 worse and 258 tied.

In the **427 encounters where the first target died in both arms**,
the rest of the crew finished with 90 more survivors and extracted
1,425 more gold. Attacker time on the first worker fell from
12,002 to 11,716 seconds. The other five workers suffered 345 losses
within 30 seconds in either case. Across the minute, 73 more raiders
died. Losing a worker and losing the encounter are separate outcomes.
This subset conditions on the result, so use all starts to compare
the policies.

### More attackers

The same three tower positions face six, ten or twenty enemies.
Half of the 96 starts per size have six pikes arriving after 21
seconds. The limit uses the current local count. If a group thins
out, a miner can start dodging later.

| Initial attackers | Soldier only | Unrestricted tower | One new dodger per 15 s above four | Tower at four or fewer |
| --- | ---: | ---: | ---: | ---: |
| 6 | 213 / 3,699 | 216 / 3,682 | 234 / 3,803 | 228 / 3,830 |
| 10 | 81 / 2,681 | 72 / 2,388 | 69 / 2,468 | 81 / 2,678 |
| 20 | 0 / 1,596 | 0 / 1,456 | 0 / 1,532 | 0 / 1,596 |

Entries are surviving miners and extracted gold. Unrestricted
tower cover cost 450 gold. Allowing one new dodger per deposit
every 15 seconds above four enemies killed 30 additional attackers,
but 93 more coworkers died early and extraction fell by 173. The
four-enemy limit saved 15 workers and 128 gold while killing 13 more
attackers, with the same 133 towers lost. Twenty attackers still
wiped out every mine.

### Coverage matters

The first trial put towers over five tiles from the deposit.
A passing enemy could be in range with the crew exposed. With the
usual step direction this saved one worker, killed seven more
raiders and cost 32 gold in 96 fights. Favoring a larger gap,
steering inside the tower circle or insisting on a widening gap
also cost gold. In the wider seven-position frontal test, requiring
coverage of both the pursuer and deposit gained 60 survivors and
853 gold. All of the gain came from the 128 starts inside five
tiles. The outer 96 repeat the original positions.

These tests cover **960 distinct scripted starts**. Nine panels
reuse many of them. The [summary tool](../../tools/classic_ai/battles/tower_raids.py)
checks repeated controls, both policy files and the same opening and
first hit within each pair. Front and side reruns with the limit
matched the unrestricted results against small raids. Movement and
combat are correlated across the mirrored starts. Do not treat the
number of trace files as the number of independent maps.

## Full games

These are Classic versus Classic from Prehistoric through the last
common sample, up to 150 minutes. The game-five benchmark, map,
civilization and opponent stay fixed within each pair. The
[games](results/classic_tower_cover_games.csv),
[work](results/classic_tower_cover_work.csv),
[windows](results/classic_tower_cover_windows.csv) and
[combat](results/classic_tower_cover_combat.csv) use the same
measurement rules as the [soldier trials](CLASSIC_MINER_DEFENSE.md).

First we tested two unrestricted rules on four selected games.
Under the rule requiring cover of both the attacker and mine, 22 of
23 miners died within 30 seconds of their first tower step.
The tower landed a nearby hit in every case, including 16 while
the miner was still alive. Use the [first order change per pair](results/classic_tower_cover_first.csv)
for the direct comparison. Remaining lifetime in the three changed
games went from 19.8, 11.4 and 5.0 seconds to 8.7, 5.8 and 6.0 seconds.
The later workers faced different battles.

With the limit, [two of 16 games](results/classic_tower_cover_contacts.csv)
changed. Both first miners survived the next 30 seconds in both arms.
No coworker died within six tiles in that interval. In 1961 seat one,
the miner took zero further hits from the opening attacker instead of
two and received a return order to the same mine. In 1951 seat one,
both arms took one more hit. The tower hit an enemy near the mine
after 1.54 and 1.31 seconds respectively.

Across all 16 games the change reduced deposits by 737 resources
and 2,955 in military exchange. Own citizen combat deaths rose by
85, including 84 on 1961 seat one. First contact there was at
111m25s. The next five minutes saw no nearby citizen deaths. Between
25 and 30 minutes later, the new line lost 62 citizens outside the
mine radius as the army fell to five. This is a serious outcome,
with little evidence by itself on the quality of a two-tile move.

### Repeating the same hit

[Matched branches](results/classic_tower_branches.csv) keep the two
original starts and change the quantity of random draws immediately
before the first step. The [tool](../../tools/classic_ai/pilots/recovery/mine_rolls.py)
checks identical tick histories up to that hit, the byte prefix of
each rerun's log against its original, the script hashes and the
actual draw sequence. It rejects a missing or extra draw, unequal
attackers at the hit or a different first order change. The range
is zero through ten draws, giving eleven repeats per encounter.
This measures sensitivity to game randomness at two specific
decisions. It adds no independent maps.

| Effect of allowing tower cover | 1951 seat one | 1961 seat one |
| --- | ---: | ---: |
| Further hits by the first attacker in 30 s, totals | 11 → 11 | 22 → 0 |
| Return orders to the same deposit in 30 s | 0 → 0 | 0 → 11 |
| Citizen combat deaths within six tiles in five minutes | 41 → 2 | 0 → 0 |
| Own citizen combat deaths anywhere in five minutes | 46 → 13 | 33 → 55 |
| Median change in army at five minutes | +2 | −20 |
| Median change in own citizen combat deaths by the end | −5 | +16 |
| Range of those final changes | −36 to +11 | −56 to +84 |
| Mean change in deposits | +850 | +282 |
| Median change in deposits | +1,481 | +688 |
| Mean change in net lead after losses | +6,999 | −3,785 |
| Median change in net lead after losses | +4,700 | −3,505 |

Deaths use the hit clock. Army and worker levels use samples
30 seconds apart, starting with the last sample at or before the
order. On 1961 the five-minute army deficit was 18 to 20 across
all eleven repeats. In the next minute after the hit, the original
ordered 28 short swordsmen, 11 Emissaries, a Prophet and 11 citizens
every time. Tower cover ordered none of those except one citizen.
Both trained a phalanx and a cavalry unit in the unperturbed runs.

This is a second case of the [last-miner spending rule](CLASSIC_RESERVES.md).
At 6,716,654 ms both lines had 1,028 iron, needed 1,650, and measured
zero recent iron income. The original counted no iron workers.
The variant kept one working, which prevented the release of the
full age reserve in a town under attack. The additional logging
replayed both games exactly after removing the extra trace lines,
including all 10,544 tick records per game.

Keep the small-raid tower rule on its local evidence. A mine crew
should be able to survive and get back to work without relying on
an empty mine to unlock the town's defense budget. The funding
tests use a separate change. No replay coordinates, observer code
or deliberate random draws enter the default policy.

## Reproduce

Use the [same arena, data trees, PGO simulator and benchmark
setup](CLASSIC_WORKER_PURSUIT.md#replay). The fixed arena checkout
is `4034ebf8ba`, the full game checkout is `27927bb664` and the
executable SHA-256 starts `c43b19697b56`. Use the analysis tools in
this report. Start with absolute paths, the unmodified `rnghome00`
candidate, `earlyChase.lua` and its 16 complete games. Prepare the
additional policies in the same directory.

```bash
p="$report/tools/classic_ai/pilots/recovery"
b="$report/tools/classic_ai/battles"
results="$report/docs/Ai/results"
for rule in towerStep towerGap towerLine towerCut towerCover towerReady lightTower oneMiner; do
    case "$rule" in
        towerStep|towerReady) parent=earlyChase ;;
        lightTower|oneMiner) parent=towerReady ;;
        *) parent=towerStep ;;
    esac
    cp "$out/$parent.lua" "$out/$rule.lua"
    patch --batch -F0 "$out/$rule.lua" <"$p/escort_trials/$rule.patch"
done
```

Run from the arena checkout with the report's battle tools.
`--towers` covers the original outer sites, `--placement` adds
four interior sites and `--sides` changes both approach and
layout. `--mass` uses three interior sites. The fixture records
the actual tower, its range, damage done and received, mine orders
and every soldier. The scorer allows the rally point of a destroyed
building to disappear at the same time and tile. Any unmatched
rally point is an error.

```bash
cd "$arena"
panels=()
run_mine_panel() {
    local label=$1 flag=$2 seed=$3
    shift 3
    local arms=() policy
    for policy in earlyChase "$@"; do
        arms+=(--policy "$policy" "$out/$policy.lua")
    done
    python3 -IB tools/classic_ai/battles/mines.py "$out/$label" \
        --exe "$sim" --seeds "$seed" "$flag" "${arms[@]}"
    panels+=(--study "$label" "$out/$label")
}
run_mine_panel edge --towers 1981 towerStep towerGap towerLine towerCut
run_mine_panel attacker --placement 1981 towerStep
run_mine_panel front --placement 1981 towerReady
run_mine_panel side --sides 1987 towerCover
run_mine_panel large --mass 1993 towerReady
run_mine_panel limit_large --mass 1993 lightTower
run_mine_panel limit_side --sides 1987 lightTower
run_mine_panel limit_front --placement 1981 lightTower
run_mine_panel one_miner --mass 1993 oneMiner
python3 -IB "$b/tower_raids.py" "$out/towers.csv" --rescore "${panels[@]}"
```

Run the same full-game policy pairs. The two four-game screens
include some of the same encounters as the final 16. Each input
below is one row per pair. The first two screens are in launch order.

```bash
cd "$benchmark"
export EE_AI_EXP=deposits,spending
printf 'seed,seat,offset\n1951,1,0\n1955,2,0\n1959,2,0\n1954,2,0\n' >"$out/screen.csv"
{
    head -1 "$results/classic_fifth_input.csv"
    tail -n +2 "$results/classic_fifth_input.csv" | sort -t, -k1,1n -k2,2n
} >"$out/starts.csv"
run_mine_policy() {
    local rule=$1 pairs=$2 policy="rng${1}00" seed seat offset
    cp -R "$out/rnghome00" "$out/$policy"
    cp "$out/$rule.lua" "$out/$policy/militia.lua"
    while IFS=, read -r seed seat offset; do
        python3 -IB tools/classic_ai/local_duel.py "$out/9000-$seat/$policy/$seed" \
            --random-civ --exe "$sim" --seconds 9000 --seed "$seed" \
            --candidate "$out/$policy" --candidate-seat "$seat"
    done < <(tail -n +2 "$pairs")
}
banks=("$out/9000-1" "$out/9000-2")
for rule in towerStep towerCover lightTower; do
    pairs="$out/screen.csv"
    if [[ $rule == lightTower ]]; then pairs="$out/starts.csv"; fi
    run_mine_policy "$rule" "$pairs"
    python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$pairs" "$out/$rule.csv" \
        --baseline earlyChase --trial "$rule" --modules militia.lua --from-start --replace-militia
    python3 -IB "$p/playtest_economy.py" matched "${banks[@]}" "$out/$rule.csv" "$out/$rule-work.csv"
    python3 -IB "$p/counter_pressure.py" "${banks[@]}" "$out/$rule.csv" "$out/$rule-pressure.csv"
    python3 -IB "$p/mine_contacts.py" "${banks[@]}" "$out/$rule.csv" "$out/$rule-contacts.csv" --towers
done
```

Replay the two contacts with this report's first-contact table or
the locally generated `lightTower-contacts.first.csv`. Only the
test scripts consume extra draws. Each arm of a pair consumes
the same numbers at the same hit.

```bash
first="$out/lightTower-contacts.first.csv"
printf 'seed,seat,offset\n1951,1,0\n1961,1,0\n' >"$out/branch.csv"
python3 -IB "$p/mine_rolls.py" "$first" "$out" --draws {0..10}
for draws in {1..10}; do
    for policy in earlyChase lightTower; do
        run_mine_policy "${policy}Hit$draws" "$out/branch.csv"
    done
done
python3 -IB "$p/mine_rolls.py" "$first" "$out" --draws {0..10} \
    --banks "${banks[@]}" --output "$out/branches.csv"
```

Verify the zero-draw budget observation in the same benchmark checkout.
This last overlay only prints the reserve and staffing at a payment check.

```bash
git show 27927bb664:data/ai/classic_lua/units.lua >"$out/oreProbe.lua"
patch --batch -F0 "$out/oreProbe.lua" <"$p/escort_trials/oreProbe.patch"
for rule in earlyChase lightTower; do
    anchor="rng${rule}00"
    policy="rng${rule}Probe00"
    cp -R "$out/$anchor" "$out/$policy"
    cp "$out/oreProbe.lua" "$out/$policy/units.lua"
    a="$out/9000-1/$anchor/1961"
    b="$out/9000-1/$policy/1961"
    python3 -IB tools/classic_ai/local_duel.py "$b" --random-civ --exe "$sim" \
        --seconds 9000 --seed 1961 --candidate "$out/$policy" --candidate-seat 1
    cmp "$a/ticks" "$b/ticks"
    diff -q "$a/game.log" <(grep -v ' budget.iron ' "$b/game.log")
    grep '6716654 p1 next next.print classic_lua budget.iron ' "$b/game.log"
done
```
