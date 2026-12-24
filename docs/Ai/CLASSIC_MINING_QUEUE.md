# Does a queue fix change Classic's random choices?

**Check for a repeat when issuing a request.** Filtering
a list before shuffling it made a different game on one
of the first eight checks, even though the pending upgrade
was paid before the next ordinary choice. Checking the
request itself preserved 517,856 events across all eight
games, including that one.

## A duplicate in a short test

With eight gold miners and 300 food at turn start,
Classic requested Metal Working. With 299 food by the
time it tried to pay, it kept the request queued. An
epoch change rebuilt the list of candidates. In the
[isolated test](../../tools/classic_ai/pilots/recovery/ore_tests.lua)
we advanced the clock past the five-minute interval,
still with 299 food at payment. The AI could now have
two copies of the same upgrade waiting, each contributing
to the budget.

The [first fix](../../tools/classic_ai/pilots/recovery/roll-mineonce.patch)
removed pending mining upgrades when rebuilding that
list. The [second](../../tools/classic_ai/pilots/recovery/roll-checkmine.patch)
keeps the list in its ordinary order. Skip queued
technologies when choosing an early mining upgrade.
If ordinary research asks for a pending special upgrade,
leave the original request and its payment check intact.
That also preserves the original charge against the
research budget. Both are additions to the [live payment
rule](CLASSIC_RESEARCH_PAYMENT.md).

## The game that changed

Use the [first checkpoint](CLASSIC_ROLL_PROTOCOL.md#check-the-research-queue-at-an-age-change),
1681 from both seats with 0, 1, 5 and 10 draws. Classic
plays Classic from Prehistoric on Low Continental with
random civilizations. Only the measured seat uses the
mining rule. Each comparison lasts up to 150 game minutes.

On P2 with ten extra draws, both players being compared
[requested Hardened Chisel](results/classic_roll_ore_queue_requests.csv)
at 75.50 minutes with 24 iron miners. Dark age arrived at
86.05 minutes. Both orders started at 90.75 minutes.
The upgrade was waiting when the list changed, but it
had already been paid for by the first different command,
at 100.32 minutes. Ordinary research chose the flaming
Composite Bow upgrade (5081) with the live rule and
Mysticism (1078) with the list filter. The next age
order was six seconds later in both.

| At the common cutoff of 117.50 minutes | Live check | Filter list |
| --- | ---: | ---: |
| Delivery lead after unit losses | +52,255 | +52,418 |
| Workers remaining | 157 | 150 |
| Enemy workers remaining | 28 | 0 |
| Soldiers remaining | 107 | 96 |
| Enemy soldiers remaining | 1 | 1 |
| Citizens killed by the enemy | 0 | 0 |
| Enemy citizens killed | 219 | 242 |
| Military exchange | −6,575 | −7,275 |
| Eventual winning minute | 144.47 | 117.88 |

Nearly the same economic lead hid two very different
enemy workforces. The [attack counts](results/classic_roll_ore_queue_sorties.csv)
show three pushes and eight raids in each game, with
55 versus 47 citizen kills attributed to pushes and
20 versus 24 to raids. Looking only at those counts
misses the change in overall pressure. The [other seven
pairs](results/classic_roll_ore_queue_games.csv) kept the
same orders and ticks. This one faster win is insufficient
evidence to prefer Mysticism or change the shuffle.

## Check the narrower fix

Checking only at request time gave the [same reports,
ticks and gameplay](results/classic_roll_ore_queue_first.csv)
in every case on 1681. Both the [list filter](results/classic_roll_ore_queue_filter.csv)
and [request check](results/classic_roll_ore_queue_pending.csv)
also repeated the payment delay on 1628 P2 +10. In each
case the save while waiting replayed the remaining 4,643
ticks. The [reader](../../tools/classic_ai/pilots/recovery/copper_mining_once.py)
compares staged scripts, settings, simulation reports,
tick hashes and the full event sequence. Keep the full
16-map live comparison separate and verify its trial
games against the request check before deployment.

## Reproduction

Use the [mining setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game` in a new directory, applying [the stock
query](../../tools/classic_ai/pilots/recovery/stock-query.patch)
in `src` before compiling. Set `exe` to the [guided build](CLASSIC_GUIDED_BUILDS.md#build-notes)
of the modified `7284b8dc55`. Keep the traces for the saves.

```bash
make_arm() {
    local name=$1
    shift
    local off path patch file
    for off in 00 01 05 10; do
        path="$work/arms/rng$name$off"
        mkdir -p "$path/classic_lua"
        cp "$work/arms/rnghome$off/main.lua" "$path/classic_lua/"
        for patch in "$@"; do
            while read -r file; do
                if [[ ! -f $path/$file ]]; then
                    mkdir -p "$path/$(dirname "$file")"
                    cp "$work/classic/${file#classic_lua/}" "$path/$file"
                fi
            done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
            (cd "$path" && git apply --no-index --whitespace=error "$p/$patch.patch")
        done
        for file in "$path/classic_lua/"*; do mv "$file" "$path/"; done
        rmdir "$path/classic_lua"
    done
}
make_arm paymine roll-mining roll-paymine
make_arm mineonce roll-mining roll-paymine roll-mineonce
make_arm checkmine roll-mining roll-paymine roll-checkmine
for mode in queued payment; do
    lua5.4 "$p/ore_tests.lua" "$work/arms/rngcheckmine00/research.lua" "$mode"
done
for seat in 1 2; do
    for tag in paymine mineonce checkmine; do
        for i in 00 01 05 10; do
            game "$work/liveore$seat" "rng$tag$i" 1681 "$seat" 9000
        done
    done
done
game "$work/verifyonce" rngpaymine10 1628 2 9000
for tag in mineonce checkmine; do
    game "$work/verifyonce" "rng${tag}10" 1628 2 9000 --verify-save-at-ms 5030000
done

bank="$work/liveore"
out="$work/queue_final"
mkdir "$out"
old="$work/arms/rngpaymine00/research.lua"
fix="$work/arms/rngcheckmine00/research.lua"
filter="$work/arms/rngmineonce00/research.lua"
for s in 1 2; do
    python3 -I "$p/copper_panel.py" score "$bank$s" "$work/onlyOnce$s" 1681 --offsets 0 1 5 10 \
        --arm paymine:research --arm mineonce:research --versus paymine
done
{
    head -1 "$work/onlyOnce1/games.csv"
    for s in 1 2; do tail -n +2 "$work/onlyOnce$s/games.csv"; done
} > "$out/games.csv"
python3 -I "$p/copper_sorties.py" "${bank}1" "$out" --second "${bank}2"
python3 -I "$p/copper_mining_once.py" "$work/verifyonce" "$old" "$filter" "$exe" "$out/filter.csv" --pending --filter
python3 -I "$p/copper_mining_once.py" "$work/verifyonce" "$old" "$fix" "$exe" "$out/pending.csv" --pending
python3 -I "$p/copper_mining_once.py" "$bank" "$old" "$fix" "$exe" "$out/first.csv" --seeds 1681
python3 -I - "$p" "$bank" "$out" <<'PY'
import csv,sys,json
from pathlib import Path
sys.path.insert(0,sys.argv[1])
import copper_mining as ore
out=Path(sys.argv[3])
rows=[]
with (out/"games.csv").open() as source:
    for row in csv.DictReader(source):
        seat,seed,off,end=(int(row[k]) for k in ("seat","seed","offset","sample_ms"))
        d=Path(sys.argv[2]+str(seat))/f"rng{row['policy']}{off:02d}"/str(seed)
        history=ore.history(ore.LOG.path_lines(d/"game.log"),seat,end)
        epochs=json.loads((d/"report.json").read_text())["epoch_ms"][str(seat)]
        for r in ore.ledger(history):
            if r["request_ms"] is not None and r["paid_ms"] is not None:
                ages=[t for t in epochs if r["request_ms"]<t<r["paid_ms"]]
                rows.append(dict(seed=seed,seat=seat,offset=off,policy=row["policy"],
                                 advances="/".join(map(str,ages)),**r))
ore.panel.write(out/"requests.csv",rows)
PY
cmp "$work/queue_final/games.csv" docs/Ai/results/classic_roll_ore_queue_games.csv
cmp "$work/queue_final/sorties.csv" docs/Ai/results/classic_roll_ore_queue_sorties.csv
cmp "$work/queue_final/requests.csv" docs/Ai/results/classic_roll_ore_queue_requests.csv
cmp "$work/queue_final/filter.csv" docs/Ai/results/classic_roll_ore_queue_filter.csv
cmp "$work/queue_final/pending.csv" docs/Ai/results/classic_roll_ore_queue_pending.csv
cmp "$work/queue_final/first.csv" docs/Ai/results/classic_roll_ore_queue_first.csv
```
