# More miners killed without reducing the metal supply

**Keep the ordinary raid rule.** On 16 maps the preference
for a staffed mine cost the enemy 17 more recent miners. It
reduced enemy metal deposits by only 266 out of 1,422,372.
One roll per map would have suggested both *fewer* miner
kills and *more* metal delivered.

We repeated the [half-crew rule](CLASSIC_RAID_CONTACT.md#prioritize-a-staffed-mine)
as [planned](CLASSIC_ROLL_DEVELOPMENT.md#repeat-the-half-crew-rule-away-from-the-old-raids).
When a raid sees at least three busy citizens within two tiles
of a mine, it prefers workers in that area over other exposed
citizens. The AI uses visible activity. Only the analysis can
look up the opponent's deposits.

Both seats used hospital Classic from Prehistoric with the
same civilizations, Low resources and Small Continental map.
On each of 1545–1560 we tested one seat, alternating in pairs.
Draw 0, 1, 5 or 10 extra numbers at Copper, the same for
both policies. Only two of the first eight maps changed
orders. The [full sample](results/classic_roll_crews_games.csv)
therefore includes the next eight. In total there were
13 changed pairs across five maps. Two changed after the
last shared sample. The loss before Copper on 1556 repeats
the same game on all four offsets.

## First contact

There were 513 reports of a choice between groups of workers.
Those can repeat the same targets. In the [eleven first changes](results/classic_roll_crews_choices.csv)
inside the common clocks, the same 225 attackers received orders.
The test sent more attackers to recent miners six times, fewer
once and the same number four times.

| At the first different order | Original | Prefer crews |
| --- | ---: | ---: |
| Attacks aimed at recent miners | 102 | 111 |
| Distinct targets, summed across orders | 75 | 70 |
| Of those, recent miners | 30 | 30 |
| Targets hit in two minutes | 34 | 34 |
| Hits on those targets | 82 | 94 |
| Targeted citizens killed | 15 | 14 |
| Metal those targets deposited | 30 | 60 |

A recent miner's last positive delivery in the previous
five minutes was iron or gold. We include all accepted
attacks by that player at the decision and all friendly
hits on those targets in the next two minutes. On 1559
the policy sent 15 attackers instead of 14 at recent miners
on three rolls. It got eleven hits instead of thirteen
and two kills instead of three each time. One extra draw
gave a different fight. Fewer attackers went to recent
miners and kills increased from two to three.

## What survived the rest of the game?

Each map uses the last sample shared by all eight games.
Count kills by the [raiding parties](results/classic_roll_crews_raids.csv)
separately from those by any force. A raid victim can be
working in metal at death or have recently worked in metal.

| Across 64 games per policy | Original | Prefer crews |
| --- | ---: | ---: |
| Raids | 490 | 500 |
| Citizens killed by raiders | 1,220 | 1,200 |
| Metal workers killed by raiders | 219 | 236 |
| Enemy iron deposits | 730,164 | 731,340 |
| Enemy gold deposits | 692,208 | 690,766 |
| All enemy deposits | 5,804,802 | 5,830,039 |
| Own citizen combat deaths | 3,291 | 3,315 |
| Enemy citizen combat deaths | 3,386 | 3,301 |
| Workers left | 8,570 | 8,596 |
| Army left | 2,742 | 2,833 |
| Military exchange | +13,600 | +14,630 |
| Deposit lead after losses | +71,809 | +38,956 |
| Bronze arrivals | 60 | 60 |
| Wins / losses / unresolved after extension | 13 / 4 / 47 | 13 / 4 / 47 |

Across the [16 map means](results/classic_roll_crews_spread.csv),
the change in enemy metal was −4 per game, with a whole-map
bootstrap range of −180 to +160. Offset zero alone gave +224.
The change in miner kills was +0.27 per game against −0.69 at
zero. The adjusted deposit lead gained on one map, fell on four
and changed sign between offsets on three. The mean change was
−513 per game with a range of −1,418 to +281. Dropping any one
map gave −738 to −206. We have no evidence of reliable denial.

The changed number of wins at 150 minutes also disappeared on
[extension](results/classic_roll_crews_extensions.csv). On
1559 +1 the original player won at minute 175.81. Its first
10,544 ticks and 62,351 gameplay events matched. All four
rolls won there under each rule. The crew preference shortened
the slowest win to 146.11 minutes and delayed the fastest
from 94.73 to 130.22. The average win moved from 121.45
to 136.76 minutes. A narrower range alone can hide lost
opportunities.

## Reproduction

Use the [screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the overlay functions. Keep the first and second
sets of eight maps together for the whole-map comparison.

```bash
for off in 00 01 05 10; do
    to="$scripts/rngcluster$off"
    test ! -e "$to"
    mkdir -p "$to/lib"
    cp "$scripts/rnghome$off/main.lua" "$to/"
    cp "$base/lib/groups.lua" "$to/lib/"
done
tmp=$(mktemp -d)
mkdir -p "$tmp/classic_lua/lib"
cp "$base/lib/groups.lua" "$tmp/classic_lua/lib/"
(cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-contact.patch")
(cd "$tmp" && git apply --no-index --whitespace=error "$p/roll-cluster.patch")
for off in 00 01 05 10; do
    cp "$tmp/classic_lua/lib/groups.lua" "$scripts/rngcluster$off/lib/"
done
unlink "$tmp/classic_lua/lib/groups.lua"
rmdir "$tmp/classic_lua/lib" "$tmp/classic_lua" "$tmp"
bank=$work/early_fresh
out=$work/ctWide
for n in {1545..1560}; do
    for off in 00 01 05 10; do
        for arm in home cluster; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_contact.py" "$bank" "$out" {1545..1560} --policy cluster
follow() {
    python3 -I "$p/copper_outcomes.py" "$work/early_fresh_long" \
        --pair "$bank" "$out/games.csv" home cluster "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$work/early_fresh_long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I - "$p" "$out" <<'PY'
import csv, sys
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import copper_panel as panel
import copper_stability as stats
folder = Path(sys.argv[2])
def read(name):
    with (folder/name).open() as f:
        return list(csv.DictReader(f))
rows = []
for game, choice in zip(read("games.csv"), read("choices.csv"), strict=True):
    for key in ("seed", "seat", "policy", "offset", "sample_ms"):
        assert game[key] == choice[key]
    metal = int(game["enemy_deposited_gold"]) + int(game["enemy_deposited_iron"])
    rows.append(game | choice | dict(enemy_metal=metal))
pairs = stats.blocks(rows, "home", "cluster")
extra = "parties citizens metal_at_work_or_recent killed_value lost_value enemy_deposited_iron enemy_deposited_gold enemy_metal".split()
panel.write(folder/"spread.csv", [stats.summarize(pairs, k) for k in stats.METRICS+extra])
PY
cmp "$work/ctWide/games.csv" docs/Ai/results/classic_roll_crews_games.csv
cmp "$work/ctWide/choices.csv" docs/Ai/results/classic_roll_crews_choices.csv
cmp "$work/ctWide/raids.csv" docs/Ai/results/classic_roll_crews_raids.csv
cmp "$work/ctWide/spread.csv" docs/Ai/results/classic_roll_crews_spread.csv
cmp "$work/ctWide/extensions.csv" docs/Ai/results/classic_roll_crews_extensions.csv
```
