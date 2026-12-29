# Which settlement should become a Town Center?

**Upgrade the settlement beside the busiest worked gold and iron
patches.** In 14 paired games this brought in 26,550 more metal
(+5.8%). Twelve towns gained metal. Both versions won twice and lost
five times. The troop exchange got worse on ten maps. Keep the change
for the extra income and check how the army spends it.

Classic [already upgrades settlements](../../data/ai/classic_lua/civ.lua).
The problem was choosing a site at random. Some towns that
[stalled in Bronze](CLASSIC_DARK_FUNDING.md) already had most
accessible mining jobs filled. Improving the bonus on existing
deliveries gives them another source of income. An
[earlier experiment](CLASSIC_SCREEN.md) raised the priority of
mines for both upgrades and lost more workers. This time, separate
the two choices.

## What changes in a game

From Copper on, when the usual checks allow a new Town Center,
take the sum of the player's assigned miners on nearby gold and
iron patches that still have metal. A mine at an offset of two
tiles by four is on the boundary. Use the reported positions in
hundredths of a tile where available. This distance estimates who
is likely to deliver here. Actual deliveries can go elsewhere.

Only finished settlements reachable from town are candidates.
The existing random draw still breaks ties if its choice shares
the highest score. If that choice scores lower, the first
highest-scoring site wins. No active mine means the random choice
stands. Keep current crew orders, timers, affordability checks,
and the later Town Center to Capitol choice. The
[focused test](../../tools/classic_ai/promotion_tests.lua) also
covers a mod that adds an epoch before Copper.

Look for `classic_lua town.mine` in a playtest log. It records
the chosen store, assigned miners and original draw when the site
changes. A choice alone does not guarantee a successful promotion.

## Where the extra metal comes from

Use the [first six maps](results/classic_promotion_town_games.csv)
from the saving experiments. Then take [eight consecutive new
maps](results/classic_promotion_fresh_games.csv), alternating seats.
Both players run Classic from Prehistoric for up to 200 game
minutes. Only one player's site selection changes. Compare the
same player against their own control. One run per side per map
does not measure sensitivity to later random draws.

The [audit](../../tools/classic_ai/pilots/recovery/mine_promotions.py)
requires a change in accepted garrison destinations on the first
changed command tick. It counts repeated orders to the same site
once. During the ten minutes before that choice, the originally
selected settlements took **71** gold or iron loads. The sites
chosen by the new rule took **313**. Both runs still had the
same income and deaths before that decision.

For each delivery, subtract the amount carried from the amount
credited. Sum that difference at **all** stores for the bonus
columns. This includes partial bonuses and rounding. Store IDs
can change on upgrade. The site columns identify the original
building and cannot follow its successor.

| After first change | Metal bonus | All metal credited | All resources credited | Worker combat deaths | Completed buildings lost |
| --- | ---: | ---: | ---: | ---: | ---: |
| [First six, 15 min](results/classic_promotion_town_income.csv) | 798 → 1,538 | 15,402 → 16,360 | 81,968 → 81,734 | 159 → 180 | 97 → 73 |
| [Fresh eight, 15 min](results/classic_promotion_fresh_income.csv) | 1,284 → 2,310 | 22,027 → 23,030 | 100,956 → 101,481 | 65 → 62 | 31 → 27 |
| All 14, 15 min | 2,082 → 3,848 | 37,429 → 39,390 | 182,924 → 183,215 | 224 → 242 | 128 → 100 |
| All 14, 30 min | 6,901 → 11,373 | 79,858 → 84,395 | 395,622 → 395,771 | 488 → 452 | 246 → 181 |
| Complete 30 min only | 6,755 → 11,218 | 78,393 → 82,834 | 385,046 → 387,133 | 331 → 311 | 157 → 110 |

Stop both sides at the earlier ending. Games 2840 and 2841 had
only 3.23 and 1.22 minutes left. Game 2839 had 26.03. On the
eleven complete 30-minute pairs, the bonus rose on all eleven.
Metal increased by 404 per map on average and 316 at the median.
The increase in bonuses alone was 4,463 across these games, close
to the 4,441 gain in total credited metal. Across all fourteen,
early gains in metal came with lower deliveries of other resources.
The first 15 minutes also cost 18 extra workers in combat. Deaths
exclude citizens consumed by garrisoning.

## The longer games

Count complete games for wins and losses. Compare positions at
the last shared sample in each pair. Report bonuses separately
above because a richer town can gain or lose mines over time.

| Across 14 maps | Previous | Mine first | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Gold credited | 217,033 | 235,403 | +1,312 | +549 |
| Iron credited | 244,625 | 252,805 | +584 | +293 |
| Both metals | 461,658 | 488,208 | +1,896 | +1,438 |
| All deliveries | 1,848,357 | 1,868,334 | +1,427 | +576 |
| Worker combat deaths | 3,520 | 2,900 | −44 | −8.5 |
| Buildings lost | 1,911 | 1,716 | −14 | −10 |
| Workers alive | 1,191 | 1,240 | +3.5 | +1 |
| Army alive | 904 | 856 | −3.4 | +1 |
| Enemy military cost lost minus ours | −11,590 | −38,555 | −1,926 | −1,410 |

Eight towns paid for Dark in both runs. Six of those paid earlier
with the new rule. Across all eight, the median payment came
2.15 minutes earlier. Seven reached Middle against six. The number of games ending
without a winner was seven both times.

* **2845** accounted for 14,400 of the 26,550 extra metal and 393
  of the 620 fewer worker deaths. A loss became a timeout. Removing
  that game still leaves eleven of thirteen towns gaining metal,
  935 on average and 1,384 at the median.
* **2835** went the other way, from timeout to defeat. In **2831**,
  workers alive fell from 118 to 29 and the last 33 troops were
  gone. More income near the decision does not guarantee survival.
* **2847** explains 21,610 of the 26,965 decline in exchange.
  Enemy military losses fell from 65,375 to 45,835 while our losses
  rose from 29,455 to 31,525. The new town still had 213 troops
  against none at the cutoff. Even excluding this match, exchange
  declined on nine of thirteen maps. Across all fourteen, our troop
  losses cost 25,240 more and enemy losses cost 1,725 less.

### Why leave the Capitol alone?

In the [Capitol comparison](results/classic_promotion_capital_games.csv),
five of the six initial towns changed orders. The remaining pair
had identical ticks and economy samples. In [30 minutes on those
five](results/classic_promotion_capital_income.csv), the bonus
rose just 19 and metal fell 516. Town Centers were already
paying a bonus. Leave that upgrade on its usual rule.

## Reproduce

Use the [PGO simulator](CLASSIC_WEAPON_FACTORS.md) as `exe`, a
fresh absolute directory as `bank`, and the scripts and results
from the commit introducing this report. Run both players from
Prehistoric. Start with the same gameplay scripts on both sides
and split the [original patch](../../tools/classic_ai/pilots/mine.patch)
so each trial changes only one call. Hold the simulator, map,
civilizations, seat and number of random draws at the choice fixed.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
tables=docs/Ai/results
mkdir -p "$bank/live/build" "$bank/arms/rnghome00"
git archive e252cb0753 data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/live/build/"
python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
patch -p1 --fuzz=0 -d "$bank/live/data/ai" -o "$bank/dual.lua" < tools/classic_ai/pilots/mine.patch
python3 -IB - "$bank" <<'PY'
from pathlib import Path
import sys
bank = Path(sys.argv[1])
arms = bank / "arms"
divider = "local function choose_fortress(view, memory)"
a, b = (bank / "dual.lua").read_text().split(divider)
old = "local id = candidates[ai.random(1, #candidates)]"
new = "local id = mine_site(view, candidates, candidates[ai.random(1, #candidates)])"
assert a.count(new) == b.count(new) == 1
for arm, code in (("oreTown", a+divider+b.replace(new, old)),
                  ("oreCapital", a.replace(new, old)+divider+b)):
    dest = arms / ("rng"+arm+"00")
    dest.mkdir()
    (dest / "main.lua").write_bytes((arms / "rnghome00/main.lua").read_bytes())
    (dest / "civ.lua").write_text(code)
PY
export EE_AI_EXP=deposits,spending
duel() {
    local seed=$1 seat=$2 policy=$3 out
    out="$bank/games$seat/rng${policy}00/$seed"
    mkdir -p "$(dirname "$out")"
    (cd "$bank/live" && python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" \
        --seed "$seed" --seconds 12000 --random-civ --candidate "$bank/arms/rng${policy}00" --candidate-seat "$seat")
}
printf '%s\n' seed,seat,offset 2835,2,0 2839,2,0 2812,2,0 2825,1,0 2831,2,0 2827,2,0 > "$bank/first.csv"
echo seed,seat,offset > "$bank/next.csv"
for seed in {2840..2847}; do echo "$seed,$((1+seed%2)),0" >> "$bank/next.csv"; done
for set in first next; do
    while IFS=, read -r seed seat offset; do
        if [[ $seed == seed ]]; then continue; fi
        duel "$seed" "$seat" home
        duel "$seed" "$seat" oreTown
        if [[ $set == first ]]; then duel "$seed" "$seat" oreCapital; fi
    done < "$bank/$set.csv"
done
check_site() {
    local name=$1 set=$2 arm=$3
    python3 -IB "$p/copper_counterfire.py" "$bank/games"{1,2} "$bank/$set.csv" "$bank/$name-games.csv" \
        --baseline home --trial "$arm" --modules civ.lua --seconds 12000
    python3 -IB "$p/mine_promotions.py" "$bank/games" "$bank/$name-games.csv" "$arm" > "$bank/$name-income.csv"
    for part in games income; do
        cmp "$bank/$name-$part.csv" "$tables/classic_promotion_${name}_$part.csv"
    done
}
check_site town first oreTown
check_site capital first oreCapital
check_site fresh next oreTown
```

### Check the release code

The release uses the era name so mods with extra epochs still
start this rule at Copper. It logs the original draw, too. In
four replays the selected sites and the miner counts agree with
the experiment, as do the simulation ticks, economic samples and
other game events. Compare the release to the experiment on the
same seat.

```bash
mkdir "$bank/arms/rngoreLive00"
cp "$bank/arms/rnghome00/main.lua" data/ai/classic_lua/civ.lua "$bank/arms/rngoreLive00/"
printf '%s\n' seed,seat,offset 2840,1,0 2841,2,0 2842,1,0 2835,2,0 > "$bank/check.csv"
while IFS=, read -r seed seat offset; do
    if [[ $seed == seed ]]; then continue; fi
    duel "$seed" "$seat" oreLive
done < "$bank/check.csv"
python3 -IB - "$p" "$bank/games" "$bank/check.csv" <<'PY'
import csv
from pathlib import Path
import sys
from types import SimpleNamespace
sys.path.insert(0, sys.argv[1])
import copper_scores

def markers(path, name):
    return [line.replace(name, 'mine').partition(' original=')[0].partition(' | ')[0]
            for line in (path/'game.log').read_text().splitlines() if 'classic_lua '+name+' ' in line]

for row in csv.DictReader(Path(sys.argv[3]).open()):
    root = Path(sys.argv[2]+row["seat"])
    a, b = [root/("rng"+label+"00")/row["seed"] for label in ("oreTown", "oreLive")]
    run = SimpleNamespace(path=b, seat=int(row["seat"]))
    copper_scores.check_replay(run, a, observation=("trial.mine", "town.mine"))
    assert (a/"economy.csv").read_bytes() == (b/"economy.csv").read_bytes()
    m = markers(a, "trial.mine")
    assert m and m == markers(b, "town.mine")
PY
```

## One extra promotion in Copper

The existing choice ranks sites once a promotion is due. For four
personalities the limit of two towns still applies until Bronze.
That includes the starting center. In the 32 mirror openings
49001–49032, 11,967 of 12,659 gold and iron deliveries from minute
60 to 75 earned no bonus. This counts both seats and all ages.
It does not imply every store could become a center.

At the limit, allow one more promotion in Copper at a settlement
with at least one mine crew's worth of assigned workers across
nearby gold and iron. Keep the ordinary safety and hiring gates,
skip a home alarm and Deathmatch, and make no random draw to pick
a substitute. Keep paid five-worker promotions at the old limit.
The standard Classic manifest lets a real worker enter and can
fill remaining places with a grant. This test cannot establish
the price of the same decision for a human.

### Confirmation plan

Use 50101 to 50104 only to develop the rule. On 50101 the first
order at 55m07s went to settlement 16777285. The next full iron
loads from several of its miners paid 19 for 15 at 16777658.
An upgrade can change the identifier. Measure actual receipts
across **all** stores, including unprofitable choices.

Compare `7203580f10` with `87313df88f` in the two seats in
[the coverage runner](../../tools/classic_ai/coverage_check.py).
Use 50501–50524 from Prehistoric on Small Continental at Medium
difficulty, 12 Standard Low and 12 Standard High. Stop at 90
minutes or the earlier finish. Keep the first opponent civilization
and check both starting bonuses. Repeat the mirror and both
challenges with metering. Require identical command streams, checks
and results within each replay. Report any failed map separately.
Expect unchanged orders on 50525–50528, two Bronze and two
Deathmatch controls.

The test is about income. Primary measure is the gold and iron
drop-off bonus, the sum of credited less carried on those deliveries.
Average the two seat differences within a map, including zeroes.
Require positive mean and median, a positive mean after removing
the best map and a gain in total credited metal. Report both starts,
signs, number of changed orders, first promotion, the first ten
minutes of receipts after it and the full window. Check that the
extra purchases do not repeatedly strand crews or block hiring.
Keep raw loads, worker deaths, active land workers, spending,
Bronze timing (including failures to reach it), combat exchange and
income excluding wood alongside. A claim about winning needs
separate long games.

### Copper mine results

**The extra center more than doubled the metal bonus.** Over
[24 fresh maps](results/classic_copper_centers.csv) the bonus
rose on 23, tied on one and fell on none. The average gain per
seat, averaging the two seats within each map, was 287 metal,
with a median of 317. Omitting any one map left a gain of 277 to
299. The weakest six maps averaged +93. The two-sided sign
probability on the 23 non-ties was 0.00000024.

| Gold and iron by minute 90 | Prior | Extra center | Maps up / tied / down |
| --- | ---: | ---: | ---: |
| Carried by miners | 536,035 | 540,764 | 11 / 1 / 12 |
| Bonus at the store | 11,763 | 25,532 | 23 / 1 / 0 |
| Total credited | 547,798 | 566,296 | 20 / 1 / 3 |
| Credited on Standard Low | 259,157 | 267,663 | 10 / 0 / 2 |
| Credited on Standard High | 288,641 | 298,633 | 10 / 1 / 1 |
| Spent | 477,606 | 485,290 | 13 / 1 / 10 |

Credited metal improved by 3.4%. Three quarters of the gain
came from the drop-off bonus. The median gain in credited metal
was 296, versus −1.5 in raw loads. In the 36 complete first
ten-minute windows after the order, the bonus rose from 438 to
4,294 and receipts from 73,113 to 78,009. Two orders came too
late for ten full minutes. All 48 comparisons include the full
90 minutes.

The first changed command was the expected garrison order in all
38 changed seats. The next report of a third center came 6 to
74 seconds later, median 31. Only 25 used a single order for
one worker plus a grant of four. Eight sent more than one order.
There was one promotion without a grant. Repeated orders can
name the same worker. The city totals include the cost of
replacing workers who entered a building. No chosen store
triggered the wait for a blocked promotion. The other ten seats
and all eight control comparisons kept the same commands, checks
and result.

| Other measures across 48 seats | Prior | Extra center |
| --- | ---: | ---: |
| Citizen training orders, counting units | 8,231 | 8,518 |
| Land workers at the end | 6,726 | 6,989 |
| Civilian combat losses | 1,595 | 1,538 |
| Seats in Bronze by the limit | 39 | 41 |
| Spending on military units | 529,841 | 548,047 |
| Army at the end | 2,408 | 2,436 |
| Deliveries excluding wood | 1,747,872 | 1,789,545 |
| Deliveries after discounting stock growth | 2,032,840 | 2,062,637 |

With missing arrivals charged 90 minutes, Bronze came 0.96
minutes earlier on average, median 0.46. Raw military exchange
went from zero to +1,470, split −3,395 on Low and +4,865 on
High. At the last common sample, exchange adjusted for both
incomes rose by 10,383 after discounting stored wood, or 7,441
after discounting increases in every stock, capped at deliveries.
These are secondary measures. Military results remain mixed.

All 84 games and their 84 profiled repeats agreed on 487,728
simulation checks and 535,997 commands. No callback failed.
The largest step used 1,401,652 instructions and the largest
micro callback 115,565. The CSV uses `a` for the mirror,
`b` for the changed seat, and milliseconds for times except
`to_bronze` in minutes. Use `credit`, `carried` and `bonus`
for metal deliveries. The general `metal` and `nonwood` stock
credits can include refunds. The [300-minute comparison](CLASSIC_RELEASE_WORKERS.md#results-of-the-long-check)
confirms the metal bonus in combination with the other worker
changes. It leaves the win rate uncertain. Keep the additional
Copper upgrade for the income.
