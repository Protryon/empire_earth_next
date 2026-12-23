# Game 3 rematch with both seats

On the original High map the newer Classic recovered from the
loss of its farms and reached Dark by two hours. Classic in the
human seat still deposited over twice as much. On 16 Low maps the
newer version beat the playtest version three times, lost once and
ran out of time 28 times. These are all Classic games starting in
Prehistoric. The [human playtest](CLASSIC_GAME_3.md) is a separate
record.

Both versions used the same simulator at `aa31a60a73`. The earlier
scripts are `6f249e5364` and the newer ones `7abc1c2273`, including
the matching group code for each. This covers the changes through
the [town search](CLASSIC_TOWN_SEARCH.md). It predates the
[last visible target](CLASSIC_LAST_ATTACK.md) change. The
[first rematch](CLASSIC_SINCE_GAME3.md) used different scripts
and maps.

## High on Continental 1323416794

The first player is the playtest version with Expansionism, all
six spear perks and local player restrictions. Only the second
player, Byzantine Rome, changes scripts. In the [score
table](results/classic_pressure_returnhigh.csv), `control` means the
playtest version and `benchsweep` means the newer one.

| Second player | Playtest | Newer |
| --- | ---: | ---: |
| Deposits by minute 72 | 23,747 | 21,377 |
| Deposits by minute 91 | 31,667 | 31,506 |
| Staffed / completed farms at 91 | 1 / 15 | 28 / 30 |
| Deposits from 91 to 120 | 10,723 | 21,295 |
| Gold deposited from 91 to 120 | 45 | 2,803 |
| Deposits by 120 | 42,390 | 52,801 |
| Bronze | Still Copper at 120 | 92:39 |
| Workers alive at 120 | 73 | 124 |
| Army at 120 | 9 | 27 |
| Citizens killed in land combat | 113 | 71 |
| Army losses | 212 | 140 |
| Opposing army losses | 108 | 167 |
| Enemy less own military replacement cost | −5,840 | +7,310 |

The [intervals](results/classic_pressure_returnhigh_econ.csv) show a
late recovery. At 91 minutes the new town had only 34 wood.
Through 120 it [spent](results/classic_pressure_returnhigh_spend.csv)
16,142 advancing instead of 4,394. The opponent advanced to
Bronze at 59:41, deposited 114,133 and still had 67 military
units. Classic in Rome launched [two raids](results/classic_pressure_returnhigh_push.csv)
and no full town attack. That leaves a large gap. Both games
hit the cap. [Worker orders](results/classic_pressure_returnhigh_crew_losses.csv)
are available for both.

## Low from both sides

Each of the 16 seeds, 825–840, used three games with random
civilizations. The first had the newer version on both sides.
The other two put the playtest version in each seat against the
newer opponent. The [first comparison](results/classic_pressure_returnlow.csv)
uses player one on even seeds and player two on odd seeds. The
[other comparison](results/classic_pressure_returnopp.csv) reverses the
assignment. **Here `control` is newer**. `benchgame3` and
`benchopp` are the playtest version.

A pair compares the same seat, opponent scripts, seed and clock
through the last common 30-second sample. The opponent can respond
differently. Each control game contributes two different seats,
sometimes at different cutoffs. Count 16 maps, not 32 independent
maps. All 16 controls reproduced every one of the 118,016 checksum
samples after reloading at minute 45. Scores use the original
uninterrupted games.

### Which side was stronger in the actual fights?

Use just the 32 mixed games. Read the playtest rows and the
`enemy_` columns in those rows. This compares opponents in the
same game and avoids counting the self-play controls.

| Combined across the two seats on each map | Playtest | Newer | Maps favoring newer |
| --- | ---: | ---: | ---: |
| Land worker losses including garrisons | 4,220 | 2,366 | 15 |
| Buildings lost including unfinished sites | 2,164 | 1,161 | 15 |
| Workers left | 6,090 | 4,314 | 3 |
| Resources deposited | 3,843,554 | 3,400,234 | 4 |
| Army left | 1,628 | 1,773 | 11 |
| Army strength left | 15,946,093 | 19,684,437 | 9 |
| Army losses | 6,416 | 6,475 | 8 |
| Military replacement cost | 514,565 | 506,765 | |

The newer side won 826, 830 and 840. It lost 831 as player two,
ending the last shared sample with zero workers. The strengths
are summed simulation scores, sensitive to age and composition.
Those totals and the near-even military exchange do not establish
a win rate for the 28 unfinished games.

### What changed in the same seat?

Now pair each playtest row with its `control`. This keeps the
opponent version fixed. The lost production was concentrated
in wood. Of the 543,095 fewer deposits, 519,410 were wood.
Wood left in stock fell by 441,559. Excluding wood, deposits
fell 1.0%, while gold and iron deliveries together rose 35,753.
Stock changes include other income and expenses, so the stock
difference is only a check on scale.

| Across 32 comparable seats | Playtest | Newer |
| --- | ---: | ---: |
| Land combat deaths of citizens | 3,508 | 2,078 |
| Of those, at least 25 tiles from town | 952 | 442 |
| Of the distant deaths, last job repair | 329 | 106 |
| Buildings lost, completed only | 1,084 | 984 |
| Workers left | 6,090 | 3,894 |
| Resources deposited | 3,843,554 | 3,300,459 |
| Food including fish | 1,415,516 | 1,349,540 |
| Wood | 1,501,055 | 981,645 |
| Gold and iron | 730,585 | 766,338 |
| Wood in stock | 826,637 | 385,078 |
| Citizen spending | 489,070 | 314,620 |
| Building spending | 660,054 | 519,855 |
| Spending on soldiers | 697,360 | 709,238 |
| Research and unit improvements | 26,258 | 37,829 |
| Age advancement | 705,040 | 765,628 |
| Bronze by 90 minutes | 24 | 27 |
| Dark by 110 minutes | 15 | 22 |
| Raids sent | 331 | 369 |
| Full attacks sent | 16 | 14 |
| Army left | 1,628 | 1,266 |
| Army losses | 6,416 | 6,563 |
| Opponent army left | 1,773 | 1,222 |

Combat deaths improved on 15 maps after adding the two seats.
Fewer workers also means fewer potential victims. The figures
do not measure individual risk. The reduction in building losses
includes 703 fewer unfinished sites. Spending excludes the short
tail from the last spending report to the shared cutoff on both
sides. The older version used population targets. The spending
reader verifies the older trace for that side and still requires
the newer job records on the other.

The first 45 minutes were close at 373,718 against 375,881
deposited. From 45 to 75, the new side put 5,303 fewer worker
minutes into wood and had 882 troops left against 1,066.
By minute 100 the order had reversed, with 1,206 against 1,139.
The large drop in final army size came later. The next test
should check why the lead slipped after 110, especially where
a town still had food and wood but could no longer train a
useful counter. Raising the citizen count alone would miss
that question.

| Paired Low detail | First seating | Opposite seating |
| --- | --- | --- |
| Fixed time intervals | [825–840](results/classic_pressure_returnlow_windows.csv) | [825–840](results/classic_pressure_returnopp_windows.csv) |
| Spending | [825–840](results/classic_pressure_returnlow_spend.csv) | [825–840](results/classic_pressure_returnopp_spend.csv) |
| Jobs before distant losses | [825–840](results/classic_pressure_returnlow_crew_losses.csv) | [825–840](results/classic_pressure_returnopp_crew_losses.csv) |
| Attacks sent | [825–840](results/classic_pressure_returnlow_push.csv) | [825–840](results/classic_pressure_returnopp_push.csv) |

## Reproduction

Use a clean work directory and the [duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction)
with `play_pressure` and `EE_AI_EXP=deposits,spending`. Use
`set_base` from the [storage study](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction)
and the release `ee-sim` at `aa31a60a73` for all games. Use
current readers and the frozen runner below. Output names
omit `classic_pressure_`.

```bash
set -eo pipefail
runner=$work/run299
mkdir -p "$runner"
git archive e362e762cc data/ai data/db data/lang tools | tar -xf - -C "$runner"
group_base() {
    set_base "$1"
    mkdir -p "$base/lib"
    git show "$1:data/ai/lib/groups.lua" >"$base/lib/groups.lua"
}
copy_side() {
    mkdir -p "$work/scripts/$1/classic_lua"
    cp -r "$base/." "$work/scripts/$1/classic_lua/"
}
rematch() {
    local dir=$1 tag=$2 label=$3 past=$4 n m
    local file=$work/$label
    shift 4
    local -a args=(--label "$tag")
    for m in army build civ econ explore ferry main militia research resource sea spears trial_groups tune units walls; do
        args+=(--module "$m.lua")
    done
    for n in "$@"; do
        args+=(--pair "$dir/selfplan/$n" "$dir/$tag/$n")
    done
    python3 -I "$p/granary_pairs.py" --balances "${args[@]}" \
        --positions "$file.csv" --sites "$file-sites.csv"
    python3 -I "$p/matched_spending.py" --pre-jobs "$past" "${args[@]}" >"${file}_spend.csv"
    local -a inputs=(--scores "$file.csv" "$dir/selfplan" "$dir/$tag")
    python3 -I "$p/crew_losses.py" "${inputs[@]}" >"${file}_crew_losses.csv"
    python3 -I "$p/push_orders.py" "${inputs[@]}" >"${file}_push.csv"
    if [[ $past == trial ]]; then
        python3 -I "$p/economy_windows.py" "${inputs[@]}" --window 0 2700 \
            --window 2700 4500 --window 4500 6000 --window 6000 6600 >"${file}_windows.csv"
    fi
}

group_base 7abc1c2273
copy_side benchsweep
group_base 6f249e5364
copy_side benchgame3
copy_side benchopp
high=$work/play3new
n=1323416794
for tag in selfplan benchsweep; do play_pressure "$high" "$tag" "$n" 2 7200; done
rematch "$high" benchsweep returnhigh control "$n"
python3 -I "$p/economy_windows.py" --seat 2 \
    --game before "$high/selfplan/$n/game.log" --game after "$high/benchsweep/$n/game.log" \
    --window 0 4320 --window 0 4800 --window 0 5460 --window 0 7200 \
    --window 5460 7200 >"$work/returnhigh_econ.csv"

group_base 7abc1c2273
low=$work/quicker
for n in {825..840}; do
    play_pressure "$low" selfplan "$n" "$((1+n%2))" 9000 2700000
    play_pressure "$low" benchgame3 "$n" "$((1+n%2))" 9000
    play_pressure "$low" benchopp "$n" "$((2-n%2))" 9000
done
rematch "$low" benchgame3 returnlow trial {825..840}
rematch "$low" benchopp returnopp trial {825..840}
for f in docs/Ai/results/classic_pressure_return{high,low,opp}*.csv; do
    cmp "$f" "$work/${f#docs/Ai/results/classic_pressure_}"
done
```
