# Closing unpaid Classic requests

An advance can make a training or construction request obsolete.
Classic removed the entry from the queue but left its cost in
the resource manager. For soldiers it also left the waiting
count in place. For example, 674 had seven Spearmen and twenty
Macemen still on that count at the Bronze transition. The
training queue no longer contained either order.

## What changed

* Cancellation, pre-advance pruning and ordinary production now
  release the listed cost and waiting count of the remaining
  unpaid units exactly once. A purchase still counts as paid.
  If two of five requests started, only the remaining three
  are removed. A missing technology record on the update path
  also closes the request.
* Obsolete building requests release their cost both before
  an advance and when the builder visits the queue. An order
  that rotates to the back stays on the books.
* Starting a building already removed its budget. If a blocked
  foundation must be abandoned and replaced, register the new
  expense only after the delete command succeeds. A storage
  site tied to a patch goes back to the placement search.
  Several workers reporting the same blockage still produce
  just one retry.

The numbers here are an internal estimate of needs. They do
not refund spent resources or cancel any training already paid
for. Classic's usual worker assignment reads the live queues
directly. The older personality mode uses the needs ledger and
can choose different jobs. The change prevents new discrepancies.
It does not attempt to reconstruct the ledger from an old save.

## Evidence

The [unpaid request probe](../../tools/classic_ai/pilots/recovery/booktrace.patch)
recorded 135 unstarted units leaving 15 requests in four
[verified continuations](results/classic_pressure_closedbooks.csv).
Three of the units were removed when the next age was ordered.
Another 132 came out in the production loop. Each waiting
counter matched the quantity being dropped.

| Map and seat | Minutes | Requests | Units | Of which pre-advance |
| --- | ---: | ---: | ---: | ---: |
| 674 P1 | 44–76 | 4 | 44 | 0 |
| 698 P2 | 44–76 | 4 | 15 | 1 |
| 702 P1 | 50–82 | 5 | 56 | 2 |
| 1323416794 P2 | 42–90 | 2 | 20 | 0 |

Both `booktrace` and the uninstrumented `clearbook` matched
the control ticks in all four windows. In [four games from
Prehistoric](results/classic_pressure_clearbooks.csv) through 150 minutes,
the cleanup again preserved all ticks. The paired decision check
also compares the commands and the opponent's reports on
identical ticks. The changed seat can report lower needs.

`rebill` adds the blocked building fix. We tested it with
a stalled Archery Range on 715, a Guard Tower on 716, a Farm
on 720 and a Granary on 721. On 722 P2 two Docks stalled in
the same place about twelve seconds apart. All of these were
real construction retries. All five runs matched the control
ticks to their respective cutoffs. The [Lua tests](../../tools/classic_ai/obsolete_requests_tests.lua)
cover a refusal, duplicate workers, storage, partial training,
listed and current prices, cancellation and missing technology.

The army manager keeps its own list of vacancies. Changing the
deadline of a group that cannot fill a vacancy is a separate
tactical experiment.

## Reproduction

Use the [duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and the [window and scoring functions](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
Use release simulator `d5087a365e`, a fresh working directory
and the current report tools and pilot recipes. The High match
uses the third playtest map with Classic in both seats.

```bash
runner=$work/be
mkdir "$runner"
git archive be85afd5a3 data/ai data/db data/lang tools | tar -xf - -C "$runner"
set_base 35237ed6f4
games=()
for spec in "674 1 44 76" "698 2 44 76" "702 1 50 82" "1323416794 2 42 90"; do
    read -r seed seat begin end <<< "$spec"
    play_window books "$seed" "$seat" "$begin" "$end" clearbook booktrace
    for tag in clearbook booktrace; do
        cmp "$work/saves/selfplan/$seed/resume-$((begin*60000))/ticks" "$work/books/$tag/$seed/ticks"
    done
    grep 'request.closed ' "$work/books/booktrace/$seed/game.log"
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${games[@]}"

seeds=(714 717 719 722)
for seed in "${seeds[@]}"; do
    seat=$((1+seed%2))
    play_pressure "$work/saves" selfplan "$seed" "$seat" 9000 2700000
    play_pressure "$work/saves" clearbook "$seed" "$seat" 9000
    cmp "$work/saves"/{selfplan,clearbook}/"$seed/ticks"
done
score_pair "$work/saves" selfplan clearbook clearbooks \
    --module units.lua --module build.lua --audit-army retire

games=()
for spec in "715 2 77" "716 1 125" "720 2 77" "721 2 119"; do
    read -r seed seat end <<< "$spec"
    if [[ ! -d $work/saves/selfplan/$seed ]]; then
        play_pressure "$work/saves" selfplan "$seed" "$((1+seed%2))" 9000 2700000
    fi
    window_pressure retry rebill "$seed" "$seat" 2700000 "$((60*end))"
    file=$work/retry/rebill/$seed/ticks
    cmp -n "$(wc -c < "$file")" "$file" "$work/saves/selfplan/$seed/resume-2700000/ticks"
done
play_pressure "$work/docks" rebill 722 2 2320
file=$work/docks/rebill/722/ticks
cmp -n "$(wc -c < "$file")" "$file" "$work/saves/selfplan/722/ticks"
lua tools/classic_ai/obsolete_requests_tests.lua
```
