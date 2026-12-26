# Keeping enough wood for Bronze

**Give the university five minutes of priority when Bronze needs
another qualifying building.** The old three-minute timer expired
seven seconds before the builder could pay in a replay of the
[game five opening](CLASSIC_GAME_5.md). The revised timer brought
Bronze forward by 5–23 game minutes across four random sequences
on this map. It leaves fewer workers and soldiers in the short term.
Keep the exception for a threat near home.

This is one change to the [spear opening](CLASSIC_SPEAR_OPENING.md).
When the advance needs more development, Classic can request a
university once in Copper. The university has to be available and
count toward the advance. A threat prevents initiating the reserve
and suspends it if already active. An existing foundation releases
the materials. The timer runs during a threat and never restarts.
The guard applies to payments that would leave less wood or stone
than the building costs. Other resources and purchases from the
surplus remain available. Direct Town Centers, cheap spearmen and
the player's other bonuses are unnecessary.

## Why a short delay mattered

We ran Classic in the human seat on Small Continental, seed
`336257649`, with high resources and player vision and garrison
limits. The map, capitals, nearby resource sites, opponent
(Kingdom of Israel) and starting upgrades matched the playtest.
The human's recorded orders were never replayed. The computer
opponent here also ran Classic at `f9dfc8d1f2`. Both the human and
the game-five opponent are separate from these two players.

| Time on the shared clock | What happened |
| --- | --- |
| 46m35s | The player seat reached Copper. |
| 51m36s | Classic queued the university with zero wood. It needed 175 wood and 50 stone at list price. |
| 54m36s | The old reserve expired. The highest logged wood stock during the hold was 165. |
| 54m36s | 805 ms after expiry the control paid 40 wood for a bowman and 125 for a galley, leaving no wood. |
| 54m42s | With the longer timer, the builder paid for the university 186.934 seconds after requesting it. |
| 55m41s | The candidate requested Bronze. It had paid for three bowmen since asking for the university. |
| 84m04s | The unshifted control requested Bronze through other qualifying development. It had paid for 102 bowmen since the request. |

For the control, no intervening stock sample in the spending trace
shows both materials available at list price. The checks include
the prices in the game's data and the actual accepted commands.
An order to advance is distinct from payment and arrival. The
[request log](results/classic_university_timing.csv) leaves
unobserved events blank.

## Four sequences from the same start

The same Prehistoric start was played through with 0, 1, 5 or 10
extra random draws on entering Copper. Neither waiting nor the
extra draws changes the preceding opening. These are four views
of one map. The unshifted control matched a plain game without a
draw marker down to every tick and every other log entry.

| Draws | Three minutes, Bronze | Five minutes, Bronze | Three minutes, finish | Five minutes, finish |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 87m13s | 63m53s | Open at 150m | Win at 117m14s |
| 1 | 81m50s | 63m41s | Open at 150m | Win at 108m18s |
| 5 | 69m32s | 64m17s | Win at 126m02s | Win at 128m30s |
| 10 | 72m11s | 64m24s | Win at 117m24s | Win at 124m25s |

The same two wins took longer. Neither open game was counted as
a loss. The other two timer experiments (`bookFirm` and `bookLive`)
kept the reserve during small threats. Each produced the exact
ticks and log of its counterpart at the same duration, across all
four sequences. Retain the simpler rule that responds to any threat.

The longer timer had a cost. Summing the four runs, at five minutes
after the first changed order the field army fell from 171 to 142.
At fifteen minutes it rose from 126 to 161. In those fifteen minutes
income fell from 56,186 to 53,723, land workers fell by 67 and
citizen losses rose by nine, including boats. In the unshifted
game the candidate ordered two citizens during the first five
minutes against 18 in the control. The faster advance took resources
away from recruitment.

At each pair's last common sample, the four candidates had 27 fewer
land worker combat deaths and inflicted 231 more. Their own deposits
fell by 21,001, enemy deposits fell by 48,578 and the military
exchange worsened by 840. The change in the lead after losses
totalled +36,512. Two sequences improved and two got worse. The
reason to keep the timer is reliable completion of an affordable
prerequisite. The late economic and military results remain mixed.

## Other starts

Both seats played the same eight low-resource maps and another
eight high-resource maps. We used random civilizations, default
Classic limits and no extra random draws. Each comparison kept
the opponent and the start fixed. All 16 high-resource pairs and
14 of the 16 low-resource pairs had identical ticks and events.
Six low-resource starts used the reserve. Four already paid within
three minutes. Neither of the two changed games finished by 150
minutes with either timer.

| Seed and seat | Time to buy, old → new | Bronze arrival, old → new | Own deposits | Own worker combat deaths | Enemy worker combat deaths | Military exchange |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 1956 seat 2 | 589s → 188s | 71m45s → 72m06s | +7,949 | −35 | +71 | −6,725 |
| 1959 seat 1 | 493s → 196s | 84m45s → 77m24s | +10,496 | +34 | −19 | −4,960 |

On 1956 both players in the comparison requested Bronze at
the same 3,768,267 ms. Paying for the building early couldn't
speed up the remaining work. On 1959 the control ordered 21
bowmen before the request, compared with three in the trial.
Together these games lost 11 more citizens during the first
15 minutes after divergence. By the common limit the two
armies had 25 fewer units and the combined lead after losses
was up 5,463. Track the cost of suspending recruitment in
follow-up tests.

Each panel names the comparison, including repeated controls for
the alternatives. A blank denotes an unobserved event. Use the
[paired games](results/classic_university_games.csv) for equal-clock
losses, deposits and military exchange. The [work summary](results/classic_university_work.csv)
and [5- and 15-minute windows](results/classic_university_windows.csv)
use positive stock credits including refunds for income. The
[combat table](results/classic_university_combat.csv) keeps the
individual windows and the whole comparison separate.

## Replay

Use the game data and duel harness at `f9dfc8d1f2`. The PGO
simulator's SHA-256 starts with `c43b19697b56`. Start in that
checkout and set absolute paths for the executable `$sim`, a new
output directory `$out` and this report's checkout `$report`.
The private reference is optional. It enables the additional
site and civilization checks. Only the scored summaries belong
on the branch.

```bash
set -euo pipefail
p="$report/tools/classic_ai/pilots/recovery"
mkdir -p "$out/arms"
for draw in 00 01 05 10; do
    base="$out/arms/rnghome$draw"
    python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$base/main.lua" "$draw"
    for arm in bookFive bookFirm bookLive; do
        dir="$out/arms/rng$arm$draw"
        cp -R "$base" "$dir"
        src=data/ai/classic_lua/spears.lua
        if [[ $arm == bookLive ]]; then src="$out/arms/rngbookFive$draw/spears.lua"; fi
        cp "$src" "$dir/spears.lua"
        patch -s -F0 "$dir/spears.lua" < "$p/escort_trials/$arm.patch"
    done
done
export EE_AI_EXP=deposits,spending
run_university_pair() {
    local folder=$1 tag=$2 seed=$3 seat=$4
    shift 4
    python3 -IB tools/classic_ai/local_duel.py "$folder/$tag/$seed" \
        --seed "$seed" --exe "$sim" --seconds 9000 --candidate-seat "$seat" \
        --candidate "$out/arms/$tag" "$@"
}
reference=()
if [[ -f "$HOME/game-5.log" ]]; then reference=(--reference "$HOME/game-5.log"); fi
for draw in 00 01 05 10; do
    for arm in home bookFive bookFirm bookLive; do
        run_university_pair "$out/user5" "rng$arm$draw" 336257649 1 \
            --resources high --opponent-civ 'Kingdom of Israel' --local-player-limits "${reference[@]}"
    done
done
for seed in 1951 1952 1954 1955 1956 1957 1959 1961 {1971..1978}; do
    bank=low
    if (( seed >= 1971 )); then bank=high; fi
    for seat in 1 2; do
        for tag in rnghome00 rngbookFive00; do
            run_university_pair "$out/$bank$seat" "$tag" "$seed" "$seat" --resources "$bank" --random-civ
        done
    done
done
```

Use the checked-in coordinates and panel names. This re-reads the
actual orders, ticks, payments, losses and stocks.

```bash
python3 -IB - "$report/docs/Ai/results/classic_university_games.csv" "$out" <<'PY'
import csv, sys
from pathlib import Path
with open(sys.argv[1]) as f:
    rows = list(csv.DictReader(f))
for panel in dict.fromkeys(r['panel'] for r in rows):
    with (Path(sys.argv[2])/(panel+'.in.csv')).open('w') as f:
        w = csv.writer(f)
        w.writerow(['seed','seat','offset'])
        for r in rows:
            if r['panel'] == panel and r['policy'] == 'home':
                w.writerow([r['seed'],r['seat'],r['offset']])
PY
panels=(bookFiveUser bookFirmUser bookLiveUser bookF9 bookHigh bookHighMore)
for k in "${panels[@]}"; do
    arm=bookFive
    case "$k" in
        bookF9) banks=("$out"/low{1,2}) ;;
        bookHigh*) banks=("$out"/high{1,2}) ;;
        *) banks=("$out/user5" "$out/user5"); arm=${k%User} ;;
    esac
    python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/$k.in.csv" "$out/$k.csv" \
        --baseline home --trial "$arm" --modules spears.lua
    python3 -IB "$p/playtest_economy.py" matched "${banks[@]}" "$out/$k.csv" "$out/$k-work.csv"
    python3 -IB "$p/counter_pressure.py" "${banks[@]}" "$out/$k.csv" "$out/$k-pressure.csv"
    python3 -IB "$p/bronze_materials.py" "${banks[@]}" "$out/$k.timing.csv" "$out/$k.csv"
done
python3 -IB "$p/paired_tables.py" "$out" "$out/classic_university" "${panels[@]}" --extra timing .timing
```
