# Who kept sending workers to the same farm?

**The food planner sent most of them.** On the High
rematch, Rome gave 500 new orders to help build a field
after at least one citizen assigned there had already
been killed. The periodic builder check added another
74. A simple check at the head of the construction
queue would have missed both groups.

## How the order was identified

Replay P2 in the [two affected openings](CLASSIC_MINING_HIGH.md),
first with ordinary research and then with mining enabled.
The [observer](../../tools/classic_ai/pilots/recovery/roll-fieldwatch.patch)
prints a record immediately before each farm construction
order. The [reader](../../tools/classic_ai/pilots/recovery/copper_field_dispatch.py)
requires a matching command in the same seat, instant,
worker and target. All 1,115 commands were accepted. All
42,176 simulation ticks and gameplay records matched each
original after removing the diagnostic messages and the
usual random draw receipts.

The engine uses a repair command to put a citizen to
work on an unfinished farm. Link a death to the last
accepted job preceding first contact in that fight.
If there was a retreat immediately before contact, look
back through the retreat orders. Keep other moves and
stop commands. This assigns a previous job, without
proving the worker was killed at the site or because
of the order. Of 151 matches, 135 deaths came within
two minutes of the order.

| [Order source](results/classic_roll_mining_high_fields.csv) | Accepted | Armed enemy near plot in AI memory | Builder already active | After a loss there | Deaths linked | Of those, after a loss there |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Food assignment | 813 | 0 | 387 | 500 | 125 | 110 |
| Periodic builder pass | 284 | 0 | 0 | 74 | 26 | 10 |
| Construction queue | 18 | 16 | 6 | 0 | 0 | 0 |

Here a previous loss means a matched worker died before
the dispatch to the same field ID. The count spans the
whole game. It does not time out. The field itself might
look clear even while the worker must cross a battle.
The observer records the result of the same local check
Classic uses in regular play.

## How concentrated were the losses?

| P2 research | Extra draws | All citizen deaths | Linked to unfinished farms | After earlier death on same plot |
| --- | ---: | ---: | ---: | ---: |
| Ordinary | 0 | 97 | 3 | 0 |
| Mining | 0 | 132 | 42 | 25 |
| Ordinary | 5 | 119 | 38 | 32 |
| Mining | 5 | 161 | 68 | 63 |

On five draws the two plots at (43,47) and (41,47)
accounted for 25 deaths with ordinary research and 35
with mining. In the [dispatch list](results/classic_roll_mining_high_dispatches.csv)
for mining, Rome sent citizens from (51,23), (51,24)
and (52,24) to (43,47) in 31 seconds. At least one
builder was already working on that field at all three
decisions. Rome held over 1,000 wood. The foundation
still had a single hit point when destroyed seconds later.

[Past experiments](CLASSIC_FARM_HELPERS.md#when-food-is-plentiful)
show that a helper can be useful elsewhere. Test a
[short pause after a loss](CLASSIC_ROLL_DEVELOPMENT.md#who-keeps-sending-farm-builders)
and count food, completed plots and deaths separately.
This is a selected map and the two versions share long
identical stretches before mining. These totals measure
the incidents on those replays.

## Reproduction

Continue in the same shell after the [High rematch](CLASSIC_MINING_HIGH.md#reproduction).
The `arm` function is also used by the follow-up comparisons.

```bash
arm() {
    local name=$1
    shift
    local staging="$work/patch-$name" off dir
    mkdir -p "$staging/classic_lua"
    for patch in "$@"; do
        while read -r file; do
            if [[ ! -f $staging/$file ]]; then cp "$work/classic/${file##*/}" "$staging/$file"; fi
        done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
        (cd "$staging" && git apply --no-index --whitespace=error "$p/$patch.patch")
    done
    for off in 00 01 05 10; do
        dir=$work/arms/rng$name$off
        mkdir "$dir"
        cp "$work/arms/rnghome$off/main.lua" "$staging/classic_lua/"*.lua "$dir/"
    done
}
arm spy roll-fieldwatch
arm spymining roll-fieldwatch roll-mining
for off in 00 05; do
    for arm in spy spymining; do
        game "$work/high" "rng$arm$off" 1323416794 2 9000
    done
done
python3 -I "$p/copper_field_dispatch.py" "$work/high" "$work/metalHigh" \
    --observe home spy --observe mining spymining
cmp "$work/metalHigh/fields.csv" docs/Ai/results/classic_roll_mining_high_fields.csv
cmp "$work/metalHigh/dispatches.csv" docs/Ai/results/classic_roll_mining_high_dispatches.csv
```
