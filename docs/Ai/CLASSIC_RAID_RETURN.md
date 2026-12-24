# Should the main army take returning raiders?

**Keep the regular transfers.** On three slow returns we
got the next party out within a minute. All three new
parties fled without landing a hit. A later raid could still
do a lot of damage. It was hard to predict which roll would
benefit.

## The rule

The [earlier trace](CLASSIC_RAID_CONTACT.md) showed open
positions in the main land army consuming up to nine soldiers
from one intact retreat. We [specified one change](CLASSIC_ROLL_DEVELOPMENT.md#keep-one-intact-party-available-until-the-next-raid-decision).
When every soldier returns to the pool alive after a retreat
in Copper or Bronze, hold the first 16 out of requests for
the main land attack until the next ordinary raid decision
or one minute. A home threat cancels the hold. Defense
can still use the entire force. Keep all thresholds and
regular raid orders.

Test the change alone (`reform`) on 895 P1 against ordinary
Classic (`home`). Then combine it (`joint`) with the half-crew
targeting trial on 895 P1, 898 P2, 899 P2 and 902 P2. Compare
the combination to that same targeting trial alone (`cluster`).
All games start in Prehistoric and use zero, one, five or
ten extra draws at Copper. In both comparisons only offsets
five and ten on 895 ever changed orders. The rest matched
every tick and gameplay event. The two comparisons reuse
the same map and are dependent.

## What changed on 895?

The 21 soldiers of the second Copper raid returned at minute
51.39. Each changed roll first diverted an order to fill the
regular land attack. Follow the actual roster IDs through
upgrades, then count how many appear in the next departure.
The requested party size can exceed the final roster.

| Target choice and roll | Wait in minutes | Returning IDs in next raid | Next raid hits | First subsequent land task of affected group, soldiers with hold |
| --- | ---: | ---: | ---: | ---: |
| Ordinary 5 | 21.64 → 0.85 | 1 → 15 | 0 → 0 | 14 |
| Ordinary 10 | 53.10 → 0.85 | 0 → 15 | 72 → 0 | 15 |
| Crew 5 | 0.85 → 0.85 | 17 → 18 | 0 → 1 | 2 |
| Crew 10 | 14.22 → 0.85 | 1 → 15 | 7 → 0 | 15 |

For the next ten minutes across the two ordinary rolls,
the opponent lost one citizen instead of three and our
side lost one instead of zero. With crew targeting, the
same three enemy and zero friendly citizens died. There
was one further intervention at minute 81.83 on crew roll
ten. Fourteen returning soldiers left ten seconds later.
That party landed 80 hits and killed three citizens.

## What happened later?

Use a shared clock for all eight games of one map and
comparison, 150 minutes with ordinary targeting and 125
with crew targeting on 895. Compare through that minute.
These totals cover only offsets five and ten, the only
changed games in each comparison. Count orders assigned
to regular land attack groups separately from raids and
the larger town attacks. A group can receive multiple
tasks. A soldier may serve on more than one raid.

| Across both offsets | Ordinary | With hold | Crew | Crew with hold |
| --- | ---: | ---: | ---: | ---: |
| Distinct land attack groups given tasks | 12 | 12 | 10 | 10 |
| Land attack task assignments | 14 | 14 | 13 | 14 |
| Raid departures from Copper | 8 | 29 | 29 | 38 |
| Actual raid roster entries | 127 | 643 | 515 | 966 |
| Citizens killed by raiders | 2 | 21 | 31 | 57 |
| Miners among those citizens | 2 | 11 | 14 | 16 |
| Citizens killed by town pushes | 0 | 0 | 12 | 48 |
| Friendly / enemy citizen deaths | 21 / 83 | 21 / 164 | 17 / 113 | 10 / 216 |
| Enemy iron and gold delivered | 41,229 | 35,850 | 27,717 | 20,439 |
| Workers at cutoff | 274 | 257 | 314 | 320 |
| Army at cutoff | 64 | 114 | 121 | 112 |
| Military exchange | −1,055 | −1,870 | +1,315 | +9,615 |
| Adjusted deposit lead | +71,025 | +80,042 | +84,704 | +102,080 |

A miner was working metal at death or had last delivered
metal within five minutes. Attribute active raids and
town pushes using the [roster and combat log](../../tools/classic_ai/pilots/recovery/raid_parties.py).
Other units also kill citizens. The final exchange and
adjusted deposit lead include both sides' lost units, as
in the [protocol](CLASSIC_ROLL_PROTOCOL.md).

All four ordinary rolls on each side timed out at 150
minutes. Both versions reached Middle on all four. With
crew targeting both versions won nine games and timed
out seven times across 16. In the [two extensions](results/classic_roll_joint_extensions.csv)
we verified both prefixes through the original timeout.
On offset five the combination won at 221.57 minutes,
much later than 138.66 with crew targeting alone. On
offset ten the combination won at 125.28 while targeting
alone was still undecided at 300. The combination ended
up one win ahead.

The difference in adjusted deposit lead on those crew
rolls was −29,397 on five and +46,773 on ten. Ordinary
targeting gained 18,596 on five and lost 9,579 on ten.
Zero alone would have shown no effect. Neither the extra
win nor the much larger citizen toll replicates away from
this one map. The immediate result was a repeat retreat.
Do not make this the standard way to fill army requests.

* With ordinary targeting see [games](results/classic_roll_reform_games.csv),
  [assignments](results/classic_roll_reform_missions.csv)
  and [returns](results/classic_roll_reform_returns.csv).
* With crew targeting see [games](results/classic_roll_joint_games.csv),
  [assignments](results/classic_roll_joint_missions.csv)
  and [returns](results/classic_roll_joint_returns.csv).
  A blank wait can mean the next raid came after the shared
  cutoff. The 60 and 120 second counts leave unobserved
  windows blank.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Generate the two rules
separately. The only new code for `joint` beyond the
[half-crew trial](CLASSIC_RAID_CONTACT.md) is the
[transfer check](../../tools/classic_ai/pilots/recovery/roll-reform.patch).

```bash
ar=cluster
tmp=$(mktemp -d)
mkdir -p "$tmp/classic_lua/lib"
cp "$base/lib/groups.lua" "$tmp/classic_lua/lib/"
(cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-contact.patch")
(cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-cluster.patch")
for off in 00 01 05 10; do
    to="$scripts/rng$ar$off"
    mkdir -p "$to/lib"
    cp "$scripts/rnghome$off/main.lua" "$to/"
    cp "$tmp/classic_lua/lib/groups.lua" "$to/lib/"
done
unlink "$tmp/classic_lua/lib/groups.lua"
rmdir "$tmp/classic_lua/lib" "$tmp/classic_lua" "$tmp"

campaign_arm reform army all roll-reform
for off in 00 01 05 10; do
    cp -R "$scripts/rngcluster$off" "$scripts/rngjoint$off"
    cp "$scripts/rngreform$off/army.lua" "$scripts/rngjoint$off/"
done
for off in 05 10 00 01; do
    for n in 895 898 899 902; do
        seat=2
        arms=(cluster joint)
        if (( n == 895 )); then seat=1; arms+=(home reform); fi
        for arm in "${arms[@]}"; do
            run_game "$work/contact" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done
for arm in reform joint; do
    if [[ $arm = reform ]]; then
        dir=$work/reformOnly
        base_arm=home
        seeds=(895)
    else
        dir=$work/reformJoint
        base_arm=cluster
        seeds=(895 898 899 902)
    fi
    python3 -I "$p/copper_reform.py" "$work/contact" "$dir" "${seeds[@]}" --policy "$arm"
    follow() {
        python3 -I "$p/copper_outcomes.py" "$work/contact_long" \
            --pair "$work/contact" "$dir/games.csv" "$base_arm" "$arm" "$@"
    }
    follow --plan > "$dir/plan"
    while read -r n seat offset trial; do
        printf -v off '%02d' "$offset"
        run_game "$work/contact_long" "rng$trial$off" "$n" "$seat" 18000
    done < "$dir/plan"
    if [[ -s $dir/plan ]]; then follow > "$dir/extensions.csv"; fi
done
```
