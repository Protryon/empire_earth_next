# Should the escort turn to fight?

**Keep the rally to the guns.** The [tower sighting study](CLASSIC_TOWER_SIGHT.md)
follows up on the delay in recognizing towers. On the first attack order that
changed in a Classic game, eleven Cataphracts had run about 21 tiles
ahead of their guns. Two bowmen came into reach. [Classic](CLASSIC_SIEGE_PURSUIT.md)
sent the riders back. Letting them attack got three more enemy workers
in five minutes on that map. At fifteen minutes all 13 members were
dead, against four under the rally order.

A different decision showed much more potential. On contact with
enemy cavalry, let nearby riders and spearmen fight while everyone
else closes on the guns. This saved **34 of 38 guns lost** when
the guns had been placed well behind the screen on one map.
Against fresh Bronze and Middle Age positions it often led into
tower fire. We followed the guns, towers, workers and whole army separately.

## When the tower becomes a target

In [48 defended positions](results/classic_cavalry_memory.csv)
the army saw 72 enemy towers. For 71, the first orders that could
consult a memory entry came **1,022 or 1,023 ms after** the first
orders that could see the tower. One tower was already in memory.
The combat stats read directly from all 72 towers matched the
observer's class estimate. This test did not include range upgrades.

The [simulator](../../crates/ee_sim/src/ai/units_bind/micro.rs)
refreshes the contacts once per second. A timestamp in the memory
entry can be earlier than the first group update that reads it.
We measured both. The [observer](../../tools/classic_ai/battles/tower_memory.py)
records first sight, first availability and the stored time, checks
the two rosters and site, and rejects changes to the scored battle.
All 48 reproduced the original outcomes.

In 15 two-gun fights the visible tower check changed losses or
exchange. A trace of the rejected attacks found the tower already
visible while building memory was empty. With the check, the
additional escort deaths in the full set fell from 128 to 26.
That is a reason to check live defense information in Classic's
existing orders, even if the new attack rule never ships.

## Separate the reasons to fight

The [battle generator](../../tools/classic_ai/battles/cavalry_contacts.py)
gives the defense a Barracks and Classic's anti-siege response.
Vary the cover between open ground, one tower or two towers and
nine wall sections. Both seats
attack in separate seven-minute battles. Each trial has the same
armies, map and starting site as its
own control. The four sets have 408 control cases reused across
4,512 comparisons. The comparisons reuse two maps and share
controls.

* [Close](results/classic_cavalry_close.csv) starts eleven escorts,
  two guns and five possible defending armies on map 2459 in Dark.
  Four escort mixes, gap 20, no added distance.
* [Trailing](results/classic_cavalry_trailing.csv) puts two guns
  an extra 12 or 22 tiles back. Two escort mixes meet two bowmen,
  three spears or seven Cataphracts on the same map with gap 12.
* [Four guns](results/classic_cavalry_paired.csv) moves to 4027,
  gap 16 and ten cavalry plus four spears. Test both Bronze and
  Middle, against archers, spears, cavalry or a mixed guard. Place
  the battery an extra 0, 10 or 24 tiles back. Require a shared
  footprint so terrain and the other units stay fixed across
  the three distances.
* [Two guns](results/classic_cavalry_light.csv) removes the last
  two guns on those same sites against cavalry and mixed guards.
  Added distance is a deployment change. The distance from the
  guns when fighting starts can differ as units move.

Numbers show control → trial. Losses include guns. Net change is
the sum of enemy troop and building costs destroyed minus own
troop costs lost, compared to the control. The Barracks is the
objective beyond the defense.

| Set and order | Battles | Guns lost | Total lost | Towers down | Barracks down | Net change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Close, let riders chase | 120 | 59 → 68 | 409 → 578 | 108 → 90 | 105 → 94 | −27,895 |
| Close, intercept cavalry | 120 | 59 → 51 | 409 → 402 | 108 → 108 | 105 → 107 | +2,540 |
| Trailing, intercept cavalry | 72 | 38 → 4 | 223 → 181 | 60 → 70 | 63 → 69 | +14,670 |
| Trailing, at most four | 72 | 38 → 48 | 223 → 309 | 60 → 51 | 63 → 58 | −14,220 |
| Trailing, at most six | 72 | 38 → 41 | 223 → 314 | 60 → 48 | 63 → 56 | −14,955 |
| Four guns, intercept cavalry | 144 | 43 → 36 | 423 → 467 | 144 → 144 | 144 → 144 | −2,640 |
| Two guns, intercept cavalry | 72 | 45 → 34 | 280 → 397 | 69 → 65 | 61 → 63 | −9,920 |
| Trailing, check visible towers too | 72 | 38 → 17 | 223 → 209 | 60 → 60 | 63 → 63 | +5,760 |
| Four guns, check visible towers too | 144 | 43 → 39 | 423 → 437 | 144 → 144 | 144 → 144 | −480 |
| Two guns, check visible towers too | 72 | 45 → 36 | 280 → 297 | 69 → 69 | 61 → 61 | +420 |

With four guns the open battles gained 3,960 and the walled ones
lost 6,180. With two guns the same breakdown was +1,500 and −11,000.
On those 24 walled approaches with two guns, tower damage to
escorts rose from 17,396 to 37,706. The first contact rule decides
whether to fight. It leaves the pursuit of a moving opponent unchanged.
Limiting the number of interceptors hurt on both sets that tested
it. These tests do not settle whether to wait for a larger army
before launching a counterattack.

## Check that the decision actually arises

The [full games](results/classic_cavalry_games.csv) use both Classic
players from Prehistoric, the [pursuit release](CLASSIC_SIEGE_PURSUIT.md)
at e252cb0753, a 12,000 second cap and the same PGO simulator.
The controls appear once per comparison. In the [original groups](results/classic_cavalry_groups.csv)
table, count each member only in its own group and read each
horizon separately. We follow the original members after the first
different command. Two identical rosters can issue different batches.
The recorded first unit of a changed batch need not be the unit
that switched targets.

* Broad pursuit changed orders on all four selected starts.
  At five minutes it killed 18 workers against one with 22 losses on
  each side of the comparison. At fifteen minutes it killed 28 against nine and
  lost 49 members against 40, including nine guns either way.
  Two timeouts became wins. This is the promising result to
  revisit if the charge can end before tower range.
* Asking for a three-to-one advantage and six tiles of extra
  clearance changed none of those starts. Reducing the margin to
  two tiles and then adding an initial distance condition changed
  only map 2834, the bowmen at the start of this report.
* Intercepting cavalry changed just one of 16 starts, also 2834,
  but over 29 game minutes later. The group took three towers
  and lost both guns either way. At fifteen minutes the trial had
  killed ten workers against four and gained 1,830 in military
  exchange against 825. It had lost the whole group of twelve
  against three. Eight fresh maps from 2840 to 2847 produced no
  changed orders. Requiring sight two tiles behind the target
  produced the same commands at that first change and identical
  tick and economy files on 2834. In the four-gun battles the
  stricter rule saved 18 escorts in four open fights. It changed
  none of the scored outcomes with two guns.

## Reading the trial names

The [controller patches](../../tools/classic_ai/battles/cavalry_trials/)
apply in the [recorded order](../../tools/classic_ai/battles/cavalry_orders.py).
All begin from the released rule that restricts new pursuits beyond
six tiles from the guns. Units already in reach have a separate
exception.

* `freeRiders` lets cavalry pursue soldiers and citizens unless
  remembered defenses cover the target with a two-tile margin.
  `ahead` needs at least four riders over 12 tiles out, at least
  three per observed soldier, a target in 12 and a six-tile
  margin. `aheadOpen` requires no nearby remembered defenses.
  `wing` uses two tiles of margin and reports the force counts.
* `outrun` requires a lead over 16 and no previous pursuit limit
  or current aim. `outrunDeep` adds target distance of at least
  28 from the guns. `outrunRiders` restricts targets to riders or
  workers. `outrunSeen` checks visible armed buildings too.
* `cutOff` lets a spear or cavalry escort over 12 tiles out
  intercept enemy cavalry within 12 on first contact, outside
  remembered defenses plus two. `cutRange` raises the lead to
  over 20. `cutLine` shortens the attack distance to six.
  `four` and `six` limit the number of interceptors.
  `rideIn` and `moveIn` require the target's action to be
  attack or move respectively. Neither action tells Classic
  who the intended victim is.
* `inside` allows repeat decisions if the enemy is closer to
  the guns than the interceptor or at the same distance.
  `turnBack` adds 144 to the allowed squared distance.
* `cutSeen` checks live tower ranges around the target as
  well. `bare` excludes the whole area around known defenses.
  `peek` adds the check two tiles beyond the opponent.

## Reproduce

Use the [PGO build](CLASSIC_WEAPON_FACTORS.md) as `exe` and a
fresh absolute directory as `bank`. Start at the commit publishing
this study. Use the new harness to place trailing guns and the
pursuit release for all gameplay. The zero-lag cases retain their
original serialized form. Use Python 3, Bash and GNU patch.

```bash
set -euo pipefail
b=tools/classic_ai/battles
p=tools/classic_ai/pilots/recovery
tables=docs/Ai/results
mkdir -p "$bank/live/build" "$bank/arms/rnghome00"
git archive e252cb0753 data/ai data/db data/lang | tar -xf - -C "$bank/live"
git archive HEAD tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/live/build/"
python3 -IB "$b/cavalry_orders.py" --build "$bank/live/data/ai/lib/groups.lua" --scripts "$bank/scripts"
battle() {
    local out=$1 cases=$2
    shift 2
    (cd "$bank/live" && python3 -IB "$b/run.py" "$out" --exe "$exe" --jobs 2 --seconds 420 --replay "$cases" "$@")
}
for panel in close trailing paired light; do
    dir="$bank/$panel"
    mkdir "$dir"
    python3 -IB "$b/cavalry_contacts.py" "$panel" "$dir/home.json"
    python3 -IB "$b/cavalry_contacts.py" "$panel" "$dir/trial.json" --trial
    battle "$dir/home" "$dir/home.json"
    for arm in $(python3 -IB "$b/cavalry_orders.py" --list "$panel"); do
        battle "$dir/$arm" "$dir/trial.json" --trial-groups "$bank/scripts/$arm.lua"
    done
    python3 -IB "$b/cavalry_orders.py" --review "$panel" --scripts "$bank/scripts" \
        --games "$dir" --output "$bank/$panel.csv"
    cmp "$bank/$panel.csv" "$tables/classic_cavalry_$panel.csv"
done
python3 -IB "$b/tower_memory.py" "$bank/watch" "$bank/scripts/cutSeen.lua"
battle "$bank/watch/check" "$bank/watch/cases.json" --trial-groups "$bank/watch/observe.lua"
python3 -IB "$b/tower_memory.py" "$bank/watch" "$bank/scripts/cutSeen.lua" \
    --report "$bank/light/cutSeen" "$bank/memory.csv"
cmp "$bank/memory.csv" "$tables/classic_cavalry_memory.csv"

python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
python3 -IB - "$bank" "$b" <<'PY' > "$bank/plan"
from pathlib import Path
import sys
sys.path.insert(0, sys.argv[2])
from cavalry_orders import FIELD
bank = Path(sys.argv[1])
for name, games in FIELD.items():
    dest = bank / "arms" / f"rng{name}00"
    (dest / "lib").mkdir(parents=True)
    (dest / "lib/groups.lua").write_bytes((bank / "scripts" / (name+".lua")).read_bytes())
    (dest / "main.lua").write_bytes((bank / "arms/rnghome00/main.lua").read_bytes())
    for n, s in games:
        print(n, s, name)
PY
export EE_AI_EXP=deposits,spending
duel() {
    local seed=$1 seat=$2 policy=$3 out
    out="$bank/games$seat/rng${policy}00/$seed"
    mkdir -p "$(dirname "$out")"
    (cd "$bank/live" && python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" \
        --seed "$seed" --seconds 12000 --random-civ --candidate "$bank/arms/rng${policy}00" --candidate-seat "$seat")
}
while read -r seed seat arm; do
    if [[ ! -d "$bank/games$seat/rnghome00/$seed" ]]; then duel "$seed" "$seat" home; fi
    duel "$seed" "$seat" "$arm"
done < "$bank/plan"
python3 -IB "$b/cavalry_orders.py" --field "$bank/games" --scripts "$bank/scripts" --output "$bank"
for kind in games groups; do
    cmp "$bank/classic_cavalry_$kind.csv" "$tables/classic_cavalry_$kind.csv"
done
for file in ticks economy.csv; do
    cmp "$bank/games1/rngcutOff00/2834/$file" "$bank/games1/rngpeek00/2834/$file"
done
```
