# Do research orders spend wood already committed this turn?

**Yes. A live balance check protected the 100 wood
reserve in all three cases.** The two Metal Working
orders went through 31–52 seconds later. Hardened
Chisel took nearly eight minutes longer. These are
selected failures and controls from the [paired upgrade
study](CLASSIC_JOINT_RESEARCH.md) and its [repeat](CLASSIC_JOINT_REPEAT.md).
The test measures the purchase rule. It cannot tell us
whether earlier mining wins more games.

## Two Metal Working failures, one cause

The [mining rule](CLASSIC_MINING_REPLAY.md) looks for a
mining upgrade with eight or more workers on the affected
resource. Both at selection and at payment it requires
enough to have 150 food and 100 wood left afterwards.
With [Hand Axe](CLASSIC_JOINT_RESEARCH.md) the special
wood upgrade has the same reserve. In both policies the
second check still uses the balance at the beginning of
the AI step. A different command earlier in that step
can spend the margin. The game correctly charges both
orders and checks that each can be afforded.

| First affected Metal Working order | 1643 P2 | 1645 P1 |
|---|---:|---:|
| Extra draws on reaching Copper | 0 | 1 |
| Miners at selection | 29 | 18 |
| Wood at request | 340 | 224 |
| Earlier order on payment step | Archery range | Train a Chariot Archer |
| Wood left by that order | 115 | 164 |
| Wood after immediate payment | 15 | 64 |
| [Delay with current balance](results/classic_roll_payment_cases.csv) | 52.326 s | 30.780 s |
| Wood after later payment | 101 | 112 |

Both research policies encountered the same failure
on 1645. Count this as one failure repeated twice.
The [probe](../../tools/classic_ai/pilots/recovery/stock-query.patch)
adds a read of the active player's own five resources
to a separate simulator build. A [one-step test](../../tools/classic_ai/pilots/recovery/stock.lua)
queries them before and after training a citizen, checks
the exact price and makes sure editing the result changes
neither the view nor the game. Existing callback numbers
are preserved.

The [mining](../../tools/classic_ai/pilots/recovery/roll-paymine.patch)
and [combined](../../tools/classic_ai/pilots/recovery/roll-payboth.patch)
changes use that query only when attempting an upgrade
selected under the special rule. Keep the selection
thresholds, upgrade queue and ordinary orders unchanged.
Leave the [mirrored mining test](CLASSIC_ROLL_PROTOCOL.md#frozen-mining-check)
on the original policy. The patched build and overlays
are experiments.

## Did anything else change?

The [five planned comparisons](CLASSIC_ROLL_DEVELOPMENT.md#check-the-mining-balance-after-another-purchase)
use the same Low Continental maps from Prehistoric,
Classic in both seats. First reproduce the unchanged
policy with the patched simulator. In all five, settings,
game reports apart from timing, 10,544 tick checks per
game and every gameplay event matched the original
through 150 minutes. Then change only the research
module in the tested seat.

* On 1641 P1 with zero extra draws, both controls still
  match through the end after the script change.
* On 1643 and 1645 the first difference was omitting the
  purchase. All three delayed games saved after that
  omission and before payment. Reloads reproduced the
  remaining 5,293, 5,420 and 5,420 ticks respectively.
  Recording the save also preserved the full run's
  checksums and events apart from the save receipts.
* The [ledger](results/classic_roll_payment_ledger.csv)
  includes 20 mining purchases and two Hand Axe purchases
  in each set. Of the 22, one Hand Axe was ordinary research.
  All 21 special requests were paid on each side. Purchases
  below the margin fell from three to zero. On 1645 the two
  later mining upgrades traded places. The change can affect
  subsequent play.

## What if the town has to wait longer?

On a [second set of maps](CLASSIC_JOINT_REPEAT.md) the
same problem appeared with Hardened Chisel. On 1663 P2
with ten extra Copper draws, twelve iron miners triggered
the request with 342 wood in stock. Building a barracks
left 117. Buying the upgrade immediately left 17.

In the [replay](results/classic_roll_chisel_reserve.csv)
the patched simulator repeated the original 10,544 ticks
and 90,960 gameplay events. Switching to the live check
then kept the same orders through the barracks and
deferred the upgrade for 468.882 seconds. This time
Classic paid with 200 wood available and kept exactly
100. The [orders](results/classic_roll_chisel_ledger.csv)
show all four upgrades still got paid. A save during
the delay reproduced the 5,027 remaining ticks. This
is one selected failure, separate from the estimate
of the effect of earlier research.

## What if training comes first?

On 1628 P2 with ten extra draws in the [two-seat test](CLASSIC_MINING_BOTH_SEATS.md),
Classic had 18 gold miners and requested Metal Working
with 207 wood. On the following turn, training left 162.
Spending 100 immediately would leave just 62.

The [old orders](results/classic_roll_train_reserve.csv)
matched on both builds for 10,544 ticks and 81,027 events.
With the live check the first change was the skipped
purchase. The next combat hit 285 milliseconds later
still showed the balance after training. Classic bought
the upgrade 3.078 seconds later and had 107 wood left.
A save between training and research reproduced the
remaining 4,643 ticks. All [four mining upgrades](results/classic_roll_train_ledger.csv)
were paid for and left at least 100 wood.

## Reproduction

Use the [mining setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game`. Start with a fresh directory. These runs
used [guided builds](CLASSIC_GUIDED_BUILDS.md#build-notes)
from `7284b8dc55` with identical training profiles.
The commands below also allow ordinary release builds.
Keep `trace` files for the save checks. If compressing
them after play, unpack them before running the reader.
Use a Lua 5.4 interpreter for the isolated script tests.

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
make_arm dual roll-mining roll-mining-axe
make_arm paymine roll-mining roll-paymine
make_arm payboth roll-mining roll-mining-axe roll-payboth
old=$exe
(cd "$src" && git apply --no-index --whitespace=error "$p/stock-query.patch")
(cd "$src" && CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_TARGET_DIR="$work/target-payment" \
    cargo build --release --locked -p ee_game --bin ee-sim)
new=$work/target-payment/release/ee-sim
mkdir "$work/probes"
cp "$p/stock.lua" "$work/probes/"
EE_AI_NEXT_SCRIPT=stock python3 -I tools/sim.py --data build/data-root --exe "$new" \
    --ai-scripts "$work/probes" --slot test-classic-stock -- \
    --seed 54 --engine next,classic --difficulty Hard --cheats none \
    --game-seconds 10 --ai-trace --trace "$work/balances.trace"
for id in 2 3; do
    test "$(grep -c " p$id next next.print stock.check passed " "$work/balances.trace")" = 1
done
lua5.4 "$p/ore_tests.lua" "$work/arms/rngpaymine00/research.lua" payment
lua5.4 "$p/ore_tests.lua" "$work/arms/rngpayboth00/research.lua" joint-payment

while read -r seed seat off base trial at; do
    exe=$old
    game "$work/woodpair" "rng$base$off" "$seed" "$seat" 9000
    exe=$new
    game "$work/reserve" "rng$base$off" "$seed" "$seat" 9000
    game "$work/reserve" "rng$trial$off" "$seed" "$seat" 9000
    if (( at )); then
        game "$work/reserve_reload" "rng$trial$off" "$seed" "$seat" 9000 --verify-save-at-ms "$at"
    fi
done <<'CASES'
1643 2 00 mining paymine 4474000
1645 1 01 mining paymine 4366000
1645 1 01 dual payboth 4366000
1641 1 00 mining paymine 0
1641 1 00 dual payboth 0
CASES

bank="$work/woodpair"
python3 -I "$p/copper_payment.py" "$bank" "$work/reserve" "$work/reserve_reload" \
    "$old" "$new" "$work/stockproof"
cmp "$work/stockproof/cases.csv" docs/Ai/results/classic_roll_payment_cases.csv
cmp "$work/stockproof/ledger.csv" docs/Ai/results/classic_roll_payment_ledger.csv

exe=$old
game "$work/polish" rngmining10 1663 2 9000
exe=$new
game "$work/polishpay" rngmining10 1663 2 9000
game "$work/polishpay" rngpaymine10 1663 2 9000
game "$work/polishsave" rngpaymine10 1663 2 9000 --verify-save-at-ms 4702000
python3 -I "$p/copper_payment.py" --chisel "$work/polish" "$work/polishpay" "$work/polishsave" \
    "$old" "$new" "$work/pqReport"
cmp "$work/pqReport/cases.csv" docs/Ai/results/classic_roll_chisel_reserve.csv
cmp "$work/pqReport/ledger.csv" docs/Ai/results/classic_roll_chisel_ledger.csv

exe=$old
game "$work/mining2" rngmining10 1628 2 9000
exe=$new
game "$work/verifycash" rngmining10 1628 2 9000
game "$work/verifycash" rngpaymine10 1628 2 9000
game "$work/verifycashsave" rngpaymine10 1628 2 9000 --verify-save-at-ms 5030000
python3 -I "$p/copper_payment.py" --train "$work/mining2" "$work/verifycash" "$work/verifycashsave" \
    "$old" "$new" "$work/mcBudget"
cmp "$work/mcBudget/cases.csv" docs/Ai/results/classic_roll_train_reserve.csv
cmp "$work/mcBudget/ledger.csv" docs/Ai/results/classic_roll_train_ledger.csv
```
