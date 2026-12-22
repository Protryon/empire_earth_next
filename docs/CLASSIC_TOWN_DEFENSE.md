# What held up on sixteen new towns?

We carried four ideas from selected replays into fresh Classic
matches. The strongest result was at remote construction sites.
When someone was walking to a foundation, skipping a second
long trip cut civilian combat deaths by 108. The army was
also smaller. We are checking which part came from the change
in worker assignments.

## What we compared

All 16 maps, seeds 793–808, started in Prehistoric with Low
resources, random civilizations and Classic on both sides.
We changed P1 on even seeds and P2 on odd seeds. Each game
ran for 150 game minutes or until victory. The baseline was
the same across the four comparisons. We also made a save
at 45 minutes in each baseline and matched all 116,344
remaining checksum records on resume.

Each score uses the last common sample of the pair. Results
use the game's actual end. The control had one win and
15 unfinished games. Every tested seat reached Bronze in
every policy. With that many unfinished games we need to
look at the position as well as the result.

| Policy | Land losses | Killed in combat | Workers left | Troops left | Buildings lost | Deposits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Current | 1,140 | 747 | 2,433 | 1,133 | 529 | 1,820,780 |
| [One distant helper per foundation](classic_pressure_frontfull.csv) | 1,048 | 639 | 2,371 | 865 | 507 | 1,811,681 |
| [Skip Prophet requests](classic_pressure_skipfull.csv) | 1,037 | 668 | 2,316 | 842 | 629 | 1,766,244 |
| [Replace temple counter picks](classic_pressure_truefull.csv) | 1,329 | 924 | 2,070 | 539 | 690 | 1,702,465 |
| [Allow a full attack from Dark](classic_pressure_darkfull.csv) | 1,130 | 737 | 2,419 | 1,104 | 529 | 1,821,416 |

The first two numbers refer to land citizens. A military
exchange is the other side's lost military replacement
cost minus ours. The last column compares each side's
deposits after deducting the replacement costs of lost
workers, troops and support units. It leaves out buildings,
training time and the value of territory.

| Policy | Our troops lost | Their troops lost | Their land citizens lost | Military exchange | Net deposit advantage |
| --- | ---: | ---: | ---: | ---: | ---: |
| Current | 3,086 | 3,242 | 1,241 | −1,705 | +300,875 |
| Foundation | 3,116 | 3,172 | 1,284 | −15,515 | +333,335 |
| Skip Prophet | 3,053 | 3,270 | 1,370 | +4,585 | +228,054 |
| Replace counters | 3,268 | 3,147 | 1,178 | −18,320 | +99,757 |
| Full attack | 3,102 | 3,241 | 1,209 | −3,460 | +297,760 |

## Long repair walks

[Following the first helper](CLASSIC_REPAIR_WALKS.md) worked
on selected problem sites, then cost an extra town on the
next maps. Here `frontbuild` only delays a second helper
when the building is unfinished, the new worker would
walk over 15 tiles and another worker is still on the way.
It applies from Copper. A nearby worker can join immediately.

In the [order histories](classic_pressure_frontfull_crew_losses.csv),
repair orders fell from 4,839 to 4,429. Combat deaths at least
25 tiles from home fell from 310 to 244. Of these, the
number with repair as the last job before contact or recall
fell from 113 to 51, while gathering went from 150 to 149.
The number of those repair deaths associated with a wall or
gate fell from 55 to 14. We lost 313 completed buildings
instead of 334, including 75 completed wall or gate pieces
instead of 62.

The lower military headcount came despite [spending](classic_pressure_frontfull_spend.csv)
391,391 on soldiers against 386,225 for the control. Deposits
fell by 9,099 overall. That includes 20,995 less food and
12,451 more wood. Counting workers saved and checking which
resource they brought home give different answers. Compare
the same rule restricted to unfinished walls and gates.

## Temple requests

[The earlier test](CLASSIC_TEMPLE_CREWS.md) had six towns
selected for high temple spending. Here only seven of the
16 control seats ordered a Prophet. Removing the request
still changed the army plan even when the order would never
be funded. On 798, for instance, the counter party at
2,680,881 ms asked for 25 slots instead of 27. The first
changed command was a different research order.

* [Skip Prophet](classic_pressure_skipfull_temple.csv)
  removed Prophet slots from Copper on. Paid orders fell
  from 17 to one. The towns [spent](classic_pressure_skipfull_spend.csv)
  3,789 more gold overall. They delivered 65,267 less food,
  lost 100 more buildings and failed to finish 805 in time.
* [Replace counters](classic_pressure_truefull_temple.csv)
  used ordinary soldiers when the counter picker asked for
  Priests or Prophets. It also disabled the separate Prophet
  quota from Copper. The separate Priest quota remained.
  Priest orders fell from 55 to six. [Soldier spending](classic_pressure_truefull_spend.csv)
  dropped by 43,304. On 798 alone, 312 extra land citizens
  died in combat and deposits fell by 74,957. Excluding that
  map still leaves a deficit of 43,358 in deposits.

Keep the ordinary requests while testing orders for the
idle temple units themselves. Neither comparison measures
how much a Prophet can do when it actually casts a spell.

## Full parties

[An extra opportunity from Dark](CLASSIC_FULL_ATTACKS.md)
changed three games. The [attack logs](classic_pressure_darkfull_push.csv)
and [expenses](classic_pressure_darkfull_spend.csv) cover
the common sample. The win on 805 came at 128:43 instead of
126:11. The two other changed games reached the limit.
We extended both pairs to [210 minutes](classic_pressure_darklater.csv)
and checked the earlier ticks against the original runs.

* On 796 the victory came at 184:49 instead of 174:19.
* On 803 both games continued to the limit. The attacking
  town reached epoch 10 against 9 under the original rule.
  It retained 151 troops against 71. Its opponent had
  33 workers left against 71.

[Attacks](classic_pressure_darklater_push.csv) and
[raiding parties](classic_pressure_darklater_raid_parties.csv)
cover the longer games.

## Playing 803 to victory

We [ran both games to the end](classic_pressure_darkfinish.csv)
with a limit of 270 minutes. All earlier ticks matched.
Both won. The trial took 229:36 and the control took 266:24,
a saving of 36 minutes 48 seconds.

Both sides of the comparison sent 28 troops twice, at
55:13 and 86:51. The [ordinary attack rule](classic_pressure_darkfinish_push.csv)
then waited until 240:47 to launch again. The extra rule
first fired at 145:32. The opponent had reached epoch 5
against our 7. Our party's strength was 890,250 and the
sum of remembered fixed defenses was 1,047,347. The ordinary
rule wanted twice the value of the defenses plus the enemy
army. Even a very large army could wait a long time here.

The [five extra parties](classic_pressure_darkfinish_parties.csv)
accounted for 37 enemy citizens, 67 completed buildings,
16 foundations and 36 military units by the last common
sample. They lost 50 troops. Their military exchange was
−680, before counting workers or buildings. The ordinary
attack at 220:57 got another 32 citizens in the trial.
Waiting for a better military exchange would have missed
how much these attacks did to the enemy's economy.

On both 796 and 805 the extra opportunity was the first
departure, in epoch 6 or 4. On 803 the army had already
returned twice. Check those distinctions on more maps
before making a general exception.

## Reproduction

Use the [Bash duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and [window helpers](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction)
including `set_base`, `play_window` and `score_pair`. The installation
uses the `run299` files from the [raid study](CLASSIC_RAID_TARGETS.md#reproduction).
Set `exe` to the release `ee-sim` at `d4dd23706e`. Use a new work
directory with the current pilot recipes. Report labels drop
the `classic_pressure_` prefix in these commands.

```bash
runner=$work/run299
mkdir -p "$runner"
git archive e362e762cc data/ai data/db data/lang tools | tar -xf - -C "$runner"
set_base f8700e0ed2
seeds=({793..808})
for n in "${seeds[@]}"; do
    seat=$((1+n%2))
    play_pressure "$work/saves" selfplan "$n" "$seat" 9000 2700000
    for tag in frontbuild logskipprophet logtruesupport darksent; do
        play_pressure "$work/saves" "$tag" "$n" "$seat" 9000
    done
done
defense_scores() {
    local dir=$1 tag=$2 label=$3 module=$4 report=$5
    score_pair "$work/$dir" selfplan "$tag" "$label" --module "$module.lua"
    python3 -I "$p/$report.py" --scores "$work/$label.csv" \
        "$work/$dir/selfplan" "$work/$dir/$tag" >"$work/${label}_${report%_orders}.csv"
}
defense_scores saves frontbuild frontfull civ crew_losses
defense_scores saves logskipprophet skipfull army temple_orders
defense_scores saves logtruesupport truefull army temple_orders
defense_scores saves darksent darkfull army push_orders

seeds=(796 803)
for n in "${seeds[@]}"; do
    for tag in selfplan darksent; do
        play_pressure "$work/darklate" "$tag" "$n" "$((1+n%2))" 12600
        ticks=$work/saves/$tag/$n/ticks
        cmp -n "$(wc -c <"$ticks")" "$ticks" "$work/darklate/$tag/$n/ticks"
    done
done
defense_scores darklate darksent darklater army push_orders
python3 -I "$p/raid_parties.py" --scores "$work/darklater.csv" \
    "$work/darklate/selfplan" "$work/darklate/darksent" >"$work/darklater_raid_parties.csv"

seeds=(803)
for tag in selfplan darksent; do
    play_pressure "$work/darkfinish" "$tag" 803 2 16200
    ticks=$work/darklate/$tag/803/ticks
    cmp -n "$(wc -c <"$ticks")" "$ticks" "$work/darkfinish/$tag/803/ticks"
done
defense_scores darkfinish darksent darkfinish army push_orders
python3 -I "$p/raid_parties.py" --scores "$work/darkfinish.csv" \
    "$work/darkfinish/selfplan" "$work/darkfinish/darksent" --pushes >"$work/darkfinish_parties.csv"
```
