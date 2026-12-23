# Finding a third mine and protecting wall crews

We [registered two follow-ups](CLASSIC_ROLL_DEVELOPMENT.md#follow-the-first-scout-through-the-third-patch)
to the [first screen](CLASSIC_ROLL_SCREEN.md). Limiting local
exploration to a shortage retained most of the benefit on the
maps that motivated it. Trying to find a woodcutter near a
damaged wall did nothing on these five maps. These are separate
experiments on selected openings. Neither is a final test.

## When to send the explorer

[Third](../../tools/classic_ai/pilots/recovery/roll-third.patch)
uses the [same route](../../tools/classic_ai/pilots/recovery/roll-clear.patch)
as the earlier survey. It only takes an idle land explorer in
Copper or Bronze if Classic reports positive need and less than
three crews' worth of assignments to iron or gold. That is
fewer than 18 workers for a limit of six per site. The test
counts workers on a metal. It does not require a new mine to
exist or expose hidden deposits.

The [five shortage maps](results/classic_roll_third_shortage.csv)
use offsets zero and five. Eight of ten games changed. On
1204 both replayed exactly. The other four maps gained in
average balance, though two had opposite signs across rolls.

| Across ten games | Original | Third |
| --- | ---: | ---: |
| Three iron sites full by minute 90 | 3 | 8 |
| Three gold sites full by minute 90 | 4 | 5 |
| New iron sites reaching full crews in the first 30 minutes of Copper | 5 | 10 |
| New gold sites reaching full crews in that window | 2 | 4 |
| Iron delivered in that window | 19,495 | 22,696 |
| Gold delivered in that window | 23,641 | 22,939 |
| Iron delivered by the shared sample | 81,591 | 99,147 |
| Gold delivered by the shared sample | 84,821 | 93,634 |
| All deposits by the shared sample | 842,966 | 948,317 |
| Citizen combat deaths | 955 | 892 |
| Military exchange at list price | +38,330 | +17,365 |
| Workers left | 795 | 911 |
| Soldiers left | 194 | 207 |

At the last common sample deposits after worker and military
losses, relative to the opponent, improved by 144,290 across
the ten starts. Soldiers lost rose from 1,727 to 1,806. Both
versions had eight towns in Bronze or later by the comparison
clock, two defeats and eight time limits. On 1211 P2 at five
extra draws the survey led to 1,882 more iron delivered but
104 more citizen deaths, a nine-minute Bronze delay and a
14,401 lower balance. Keep both the mining improvement and
the loss visible.

On the [two supplied maps](results/classic_roll_third_supplied.csv)
at offsets zero, five and ten, the unconditional survey had
delayed two wins. Third left five games unchanged. In the sixth
(1217 P1, five draws), it diverted once at minute 72.3. That
pair ended with four fewer citizen deaths, 15 more soldiers
lost and a 6,648 higher balance. Both versions won four and
timed out twice. This small sample was used to choose what to
test on [the next maps](CLASSIC_ROLL_DEVELOPMENT.md#second-independent-comparison).

## What happens to the wall?

The [original delay](CLASSIC_ROLL_RETESTS.md) left the idle
worker at home when a completed wall or gate was under fire
and required a trip of more than twelve tiles.
[Help](../../tools/classic_ai/pilots/recovery/roll-help.patch)
first looks for a woodcutter within eight on the opposite
side from the attacker. All 17 games were identical to the
delay on every tick and gameplay event. No substitute order
was attempted. We cannot infer how a substitute would perform.

The [historical cases](results/classic_roll_help_history.csv)
and [three later maps](results/classic_roll_help_screen.csv)
repeat the original comparison. The [first trip audit](results/classic_roll_help_trips_history.csv)
and [second trip audit](results/classic_roll_help_trips_screen.csv)
verify the observer against the control. We link a death to
the last accepted repair job before contact using the
[original trip rules](CLASSIC_REPAIR_CREWS.md). This is an
association. A change in orders can also change later fights.

| Total over all rolls | 1124 and 1135, original → delay | 1221, 1223 and 1224, original → delay |
| --- | ---: | ---: |
| Accepted wall trips | 76 → 26 | 197 → 113 |
| Trips under fire | 51 → 4 | 98 → 11 |
| Deaths linked to repairs | 28 → 2 | 39 → 9 |
| Other citizen deaths | 746 → 754 | 813 → 804 |
| Deaths in ten minutes after a changed order | 100 → 63 | 173 → 96 |
| First disputed wall lost | 3 → 4 | 4 → 5 |
| All buildings lost | 762 → 720 | 651 → 755 |
| All deposits | 604,615 → 611,444 | 840,990 → 824,067 |

The first disputed wall on 1221 P1 with ten draws held for
51.5 more game minutes in the original and 10.6 with the
delay. That game lost 40 fewer citizens and 24 more buildings.
On 1224 P1 at zero the original wall stood to the limit. The
delayed wall fell after 21.6 minutes without any difference
in total citizen deaths. Every game here ran to the limit on
both policies. We will check how reliably workers survive and
what their town loses in the independent comparison.

## Reproduce these tests

Continue the [first screen](CLASSIC_ROLL_SCREEN.md) in the
same Bash session. These 100 configurations reuse 58 originals
and earlier variants. The five shortage cases use two offsets,
the two supplied cases use three and the repair trials keep
their original opponents and offsets. The commands include
the observer replays. They expect an empty `$walls` directory.

```bash
campaign_arm third explore all roll-clear roll-third
campaign_arm help civ all breachwatch breachfire roll-help
for n in 1194 1204 1207 1211 1216 1217 1218; do
    if ((n < 1217)); then field=$short; offsets=(00 05)
    else field=$screen; offsets=(00 05 10); fi
    for off in "${offsets[@]}"; do
        run_game "$field" "rngthird$off" "$n" "$((1 + n % 4 / 2))" 9000
    done
done
args=(--training --keep-openings --versus home --arm home --arm third:explore)
scores "$short" 1194 1204 1207 1211 1216 "${args[@]}" --offsets 0 5 >"$work/third_shortage.csv"
scores "$screen" 1217 1218 "${args[@]}" --offsets 0 5 10 >"$work/third_supplied.csv"
walls=$work/walls
for n in 1124 1135 1221 1223 1224; do
    if ((n < 1217)); then
        field=$past
        offsets=(00 01 05 10)
        seat=1
        if ((n == 1124)); then seat=2; fi
        reuse=(home hold watch)
    else
        field=$screen
        offsets=(00 05 10)
        seat=$((1 + n % 4 / 2))
        reuse=(home hold)
    fi
    for off in "${offsets[@]}"; do
        for arm in "${reuse[@]}"; do
            tag="rng$arm$off"
            mkdir -p "$walls/$tag"
            ln -s "$field/$tag/$n" "$walls/$tag/$n"
        done
        if ((n >= 1217)); then run_game "$walls" "rngwatch$off" "$n" "$seat" 9000; fi
        run_game "$walls" "rnghelp$off" "$n" "$seat" 9000
    done
done
for group in history screen; do
    if [[ $group == history ]]; then args=(1124 1135 --offsets 0 1 5 10)
    else args=(1221 1223 1224 --offsets 0 5 10); fi
    scores "$walls" "${args[@]}" --arm home --arm hold:civ --arm help:civ \
        --training --versus home >"$work/help_$group.csv"
    python3 -I "$p/copper_walls.py" "$walls" "$work/help_$group.csv" \
        --trial help >"$work/help_trips_$group.csv"
done
python3 -I - "$p" "$work" "$walls" "$short" "$screen" <<'PY'
import csv, sys
from pathlib import Path
from types import SimpleNamespace
sys.path.insert(0, sys.argv[1])
import copper_scores as audit
work, walls, short, screen = map(Path, sys.argv[2:])
for tag, root in (("help_history", walls), ("help_screen", walls),
                  ("third_shortage", short), ("third_supplied", screen)):
    for r in csv.DictReader((work/f"{tag}.csv").open()):
        def run(k):
            return root/("rng"+k+r["offset"].zfill(2))/r["seed"]
        if r["policy"] == "help":
            pilot, control = "help", "hold"
        elif r["policy"] == "third" and not r["order_ms"]:
            pilot, control = "third", "home"
        else:
            continue
        audit.check_replay(SimpleNamespace(path=run(pilot), seat=int(r["seat"])), run(control))
PY
for table in third_shortage third_supplied help_{history,screen} help_trips_{history,screen}; do
    cmp "$work/$table.csv" "docs/Ai/results/classic_roll_$table.csv"
done
```
