# Should a raid reinforce a siege?

**Keep a raid that has a destination.** If it has already given up
and its soldiers are still home, try offering them to an attack with
the same enemy. The latter was excellent on one map. We need to see
it on another map before treating it as a general improvement.

The [Age of AI mass module](../../data/ai/ageofai/mass.lua) can collect
reinforcements into small groups before sending them to an army. These
Classic trials ask a narrower question first. Can we get enough soldiers
to the guns before they leave town? All changes here are pilot scripts.

## What happened to the guns?

The building totals below include individual wall sections and farms.
The [destination trials](CLASSIC_WALL_OBJECTIVES.md) separate those
from towers and other structures and track both groups on one clock.

The [departure records](results/classic_battery_columns.csv) cover
both seats in 16 Low openings and the High opening from game five.
Of 60 marches with ranged siege weapons and known classes, 50 had ten
minutes left to observe. Count the other members of that same column.
An unrelated raid can be nearby at the start and then head elsewhere.

| Other members | Marches | Median assembly | Guns lost | Towers destroyed | Workers killed |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0–5 | 9 | 601 s | 15 of 16 | 0 | 17 |
| 6 or more | 41 | 226 s | 55 of 74 | 36 | 298 |

Those nine small groups had already waited ten minutes. Some towns
were under attack. Comparing the two rows alone cannot tell us what
happens if we change the orders.

## Three decisions at home

* **On departure**, [find extra escorts](../../tools/classic_ai/pilots/recovery/relief_guns.patch)
  for a thin column. In six selected openings there was no change in
  orders. Trying to leave another six eligible soldiers at home made
  this hard to use.
* **At the muster deadline**, [release the group](../../tools/classic_ai/pilots/recovery/pool_guns.patch)
  if fewer than twelve units are ready, including guns and fewer than
  six other members. Across 16 pairs on four maps, this cut ten-minute
  losses of the original guns from 26 to 14 of 28. Their damage also
  fell from 52,803 to 11,712. Neither side of the comparison destroyed
  a tower with these units. Saving artillery is only part of the job.
* **Before a raid leaves**, [transfer some of its soldiers](../../tools/classic_ai/pilots/recovery/early_escort.patch)
  to a waiting attack. Require two guns, leave six eligible soldiers at
  home, skip active defenders and send at least three. Aim for ten per
  gun up to 32, with at least twelve units total. This changed five of
  16 openings. A reserve at home helps only if the two groups want to
  go to the same place.

The [battle results](results/classic_battery_fights.csv) follow the
original guns, crew and transferred soldiers **by ID in both games**,
even if they went to different places. Each row below totals four
draw counts. Times begin at the handoff. Each arrow runs from ordinary
orders to the proposed transfer.

| Map | Minutes | Guns + crew + transfers | Guns lost | Workers killed | Towers destroyed | Own deaths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2760 | 5 | 3 + 0 + 13 | 0 → 0 | 4 → 4 | 0 → 0 | 8 → 52 |
| 2766 | 15 | 2 + 8 + 12 | 8 → 2 | 41 → 297 | 3 → 35 | 59 → 52 |
| 2767 | 15 | 2 + 0 + 20 | 8 → 8 | 27 → 6 | 0 → 4 | 78 → 88 |
| 2770 | 15 | 3 + 0 + 18 | 12 → 11 | 48 → 74 | 0 → 1 | 71 → 78 |
| 2774 | 15 | 2 + 9 + 11 | 0 → 0 | 99 → 3 | 1 → 0 | 8 → 0 |

Only five minutes were available on every draw on 2760. On 2767 a
third gun joined after the transfer. A passive replay logged the
handoff to exclude it. On 2774 the combined force put at least 186,951
of 196,934 points of gun damage into walls and gates, up from 83,512
of 150,953. This counts only hits on targets identified in that
player's volley reports within the window. The attack had a wall
tile as its destination at (45,81). In the first run it opened a
gap at (45,72) and fired at the gate at (45,77) nine seconds later.
At 30 minutes both sides had lost all eight guns, and workers killed
still favored ordinary orders 175 to 101. Test the choice of destination
before asking the player to commit more escorts.

## Try the soldiers who are already coming back

[Wait for a failed raid](../../tools/classic_ai/pilots/recovery/idle_escort.patch)
that found nowhere to go in the first 30 seconds. Offer spare soldiers
before the stop order. On 2766 that happened about ten seconds after
the earlier decision. In four draws the same 22 units killed 41 → 289
workers, destroyed 3 → 36 towers and lost 8 → 1 guns in fifteen minutes.
Their military exchange improved by 2,762.5 resources on average
and 2,605 at the median. An [implementation with extra checks](../../tools/classic_ai/pilots/recovery/late_cover.patch)
also protects untuned scenarios and excludes busy soldiers. The
unperturbed game matched every tick and log line on 2766. Testing
that version again on the later field-tower build changed no orders on
2766, 2770, 2774 or the High map.

Here are the [paired game results](results/classic_battery_draws.csv).
The first three numeric columns give **mean / median change per
pair**. Exchange is the enemy military replacement cost lost minus
ours. Deposit lead compares the two players' deliveries. Both stop at
a common sample. Wins use the actual outcome by 9,000 game seconds.

| Decision | Maps × draws | Military exchange | Our deposits | Deposit lead | Own citizen combat deaths | Wins |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Release at deadline | 4 × 4 | +329 / −110 | +682 / +598 | +1,330 / +1,063 | 2,159 → 2,147 | 1 → 2 |
| Divert before leaving | 5 × 4 | −821 / +452.5 | −1,412 / −327.5 | −2,331 / +460 | 795 → 868 | 2 → 4 |
| Wait for a failed raid | 1 × 4 | +1,230 / +1,385 | −590 / −872.5 | +12,925 / +11,801 | 64 → 69 | 0 → 1 |

These are selected opportunities. Repeating one map does not give
four independent maps. Even on the promising map the broader economic
lead came from denying the opponent income. Our own deposits fell.

## Reproduce the comparison

Use the [simulator setup](CLASSIC_FARM_CAPACITY.md) with executable
hash beginning `ad6d5443232b`. Run from the checkout at `df1f25e161`.
Set `report` to the checkout with these tools, `sim` to the executable
and `out` to a fresh absolute directory. Both players use Classic from
Prehistoric. The High run used game five for the extra comparison
series. The reference log is optional for the battle records.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
a="$out/arms"
roots=("$out/low1" "$out/low2")
mkdir -p "$a/rnghome00" "${roots[@]}" "$out/high1" "$out/high2"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$a/rnghome00/main.lua" 0
for job in helpBattery:early_escort backBattery:idle_escort poolGuns:pool_guns reliefGuns:relief_guns lateCover:late_cover; do
    folder="$a/rng${job%:*}00"
    mkdir -p "$folder"
    cp "$a/rnghome00/main.lua" "$folder/"
    patch -s -F0 -o "$folder/army.lua" data/ai/classic_lua/army.lua <"$p/${job#*:}.patch"
done
play_column() {
    local seed=$1 arm=$2 seat=$((1 + $1 % 2)) bank=low
    local flags=(--random-civ)
    if [[ $seed == 336257649 ]]; then
        bank=high
        flags=(--resources high --opponent-civ "Kingdom of Israel" --local-player-limits)
    fi
    local dest="$out/$bank$seat/rng${arm}00/$seed"
    if [[ -s $dest/report.json ]]; then return; fi
    mkdir -p "$(dirname "$dest")"
    python3 -IB tools/classic_ai/local_duel.py "$dest" --exe "$sim" --seed "$seed" \
        --seconds 9000 "${flags[@]}" --candidate-seat "$seat" --candidate "$a/rng${arm}00"
}
echo seed,seat,offset >"$out/low.csv"
for seed in {2760..2775}; do
    play_column "$seed" home
    echo "$seed,$((1+seed%2)),0" >>"$out/low.csv"
done
play_column 336257649 home
printf 'seed,seat,offset\n336257649,2,0\n' >"$out/high.csv"
for bank in low high; do
    python3 -IB "$p/battery_columns.py" "$out/$bank.csv" "$out/$bank"{1,2} >"$out/$bank-columns.csv"
done
try_column() {
    local arm=$1
    shift
    local plan="$out/$arm-input.csv" full="$out/$arm-full.csv"
    echo seed,seat,offset >"$plan"
    for seed in "$@"; do
        play_column "$seed" "$arm"
        echo "$seed,$((1+seed%2)),0" >>"$plan"
    done
    python3 -IB "$p/copper_counterfire.py" "${roots[@]}" "$plan" "$full" \
        --baseline home --trial "$arm" --modules army.lua
    if [[ $arm == reliefGuns ]]; then return; fi
    python3 -IB "$p/decision_rolls.py" "$full" "${roots[@]}" --prepare "$a"
    while read -r seed at; do
        for n in 1 5 10; do
            play_column "$seed" "homeAt${at}R$n"
            play_column "$seed" "${arm}At${at}R$n"
        done
    done < <(python3 -IB - "$full" <<'PY'
import csv,sys
for row in csv.DictReader(open(sys.argv[1])):
    if row["policy"] != "home" and row["order_ms"]:
        print(row["seed"], row["order_ms"])
PY
)
    python3 -IB "$p/decision_rolls.py" "$full" "${roots[@]}" --score "$out/$arm.csv"
}
try_column helpBattery 2762 2766 2772 2774 2770 2760 2773 2767 2771 2768 2761 2763 2764 2765 2769 2775
try_column backBattery 2766 2767 2760
try_column poolGuns 2770 2762 2773 2768
try_column reliefGuns 2760 2762 2770 2773 2768 2771
try_column lateCover 2766
awk -F, 'NR==1||$1==2767' "$out/helpBattery.csv" >"$out/delayed.csv"
awk -F, '$1!=2767' "$out/helpBattery.csv" >"$out/immediate.csv"
python3 -IB "$p/battery_transfers.py" "$out/delayed.csv" --prepare "$a"
for arm in helpBattery{,At6269831R1,At6269831R5,At6269831R10}; do
    play_column 2767 "${arm}Roster"
done
for arm in immediate backBattery poolGuns; do
    python3 -IB "$p/battery_transfers.py" "$out/$arm.csv" "${roots[@]}" >"$out/$arm-fights.csv"
done
python3 -IB "$p/battery_transfers.py" --observed "$out/delayed.csv" "${roots[@]}" >"$out/delayed-fights.csv"
```

Use the [roster checks](../../tools/classic_ai/pilots/recovery/late_cover_tests.lua)
with the patched `army.lua` as the first argument. For the four later
openings, prepare the same `late_cover` trial and zero-draw controls
from `51c995230d`. Use the High flags for 336257649.
