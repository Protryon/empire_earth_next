# When should escorts intervene?

**Keep the current response to a hit.** A smaller rescue crew looked
good in the [original staged fights](CLASSIC_BATTERY_RESCUE.md).
It saved one gun and 27 escorts across 408 attacks. In real battles
most of the threatened guns were already doomed. Sending help
before the first hit improved survival for a particular small
battery on open ground. Larger pike formations lost enough
escorts to outweigh the saved guns.

## Follow the actual group

[Sixteen Classic mirrors](results/classic_rescue_games.csv) ran up to
200 game minutes from Prehistoric. The original policy can send
up to four nearby fighters. `stayReady` requires a fighter to be
within its own weapon range plus two tiles of the attacker.
Both use the [same information about tower ranges](CLASSIC_TOWER_SIGHT.md).
Only the selected seat changes. Ten starts produced a different
order. The other six repeated the control.

The trial raised wins from two to three with three losses in
each arm. Eleven controls and ten trials reached the time limit.
Land worker combat deaths fell from 3,129 to 2,887. One map,
2854, accounted for 225 of those 242 saved workers. On that map
all 24 members of the original group died within five minutes
of the decision, up from nine. Across the ten changed games
the first five minutes cost 97 members instead of 76 and 17
weapons instead of 16. Eight of the ten guns that prompted the
call died under each rule.

[The roster reader](../../tools/classic_ai/pilots/recovery/rescue_orders.py)
checks the rescue target and the first changed order against
the latest known column. It follows those same units through
upgrades, deaths and later assignments. On 2862 an escort was
already attacking. The change let it join a gun's move. The
reader checks the selection IDs and the preceding attack within
the eight-second rescue window. The assailant type comes from
a later death of that exact enemy ID in either game. The live AI
doesn't see that extra evidence.


## Repeat at first contact

We took the same ten decisions and inserted zero, one, five
or ten extra simulation draws before the order in both arms.
These are 40 pairs on ten maps. Each pair shares the orders
leading up to the decision. The repeats test sensitivity to
chance on those maps.

[Following just the departing group](results/classic_rescue_columns.csv)
gives the following counts. A kill belongs to the group if the
unit that delivered the last hit was in the original roster.
A positive exchange means that the opponent lost more military
resources. Own casualties include siege weapons.

| In the first five minutes | Current | Within range plus two |
| --- | ---: | ---: |
| Threatened gun died | 30 | 32 |
| Guns lost | 61 | 63 |
| All members lost | 320 | 344 |
| Damage dealt | 184,467 | 201,489 |
| Workers killed | 40 | 32 |
| Towers destroyed | 6 | 1 |
| Military exchange | −9,065 | −8,550 |

The extra damage deserves a look. It rose in 32 of 40 pairs,
with a median gain of 378 hit points. The group killed more
military value but spent almost as much in additional casualties.
Median change in its exchange was zero.

[Across the whole army](results/classic_rescue_windows.csv),
the five-minute exchange improved by an average of 71 resources
and fell by a median of 35. After 15 minutes both measures
improved, by 381 and 385 respectively. Worker deaths rose from
690 to 829 in those 15 minutes. One map, 2857, added 208.
Removing it reverses the sign.

At game end the smaller response saved 337 workers across the
40 pairs. Map 2854 alone saved 703. Median change was zero.
The lead in resources deposited improved by a mean of 5,617
and fell by a median of 1,043. These later effects justify
tracking the extra damage. The lack of an improvement in gun
survival and the drop in tower kills argue for leaving the
current rescue rule in place.

## Intercept before the first hit

[The staged tests](../../tools/classic_ai/battles/gun_contacts.py)
start with the controller after [breach reuse](CLASSIC_PUSH_OPENINGS.md).
Each runs for seven game minutes. Both sides use the same armies,
terrain and deployment in the pair. Defenders hunt the siege.
This is a separate experiment from the full games above.

The pilot uses the nearest visible armed soldier of the intended
opponent that can hurt a gun. It applies only outside a siege
line when there is no active rescue. It keeps the ordinary check
against chasing a target under a tower.

* [Sixteen preliminary fights](results/classic_first_hit_small.csv)
  used two guns. At six tiles gun deaths rose from 12 to 13.
  At nine they fell to six, with total deaths steady at 53.
  Sending two soldiers at most saved no guns. Excluding soldiers
  already attacking saved two.
* [All 72 light batteries](results/classic_first_hit_light.csv)
  used ten riders, four foot soldiers and two guns against
  cavalry or mixed defenders. At nine tiles deaths of guns fell
  from 45 to 32 but total deaths rose from 280 to 305.
* [The four-gun tests](results/classic_first_hit_paired.csv)
  also include ranged and infantry defenders. Acting at nine
  tiles saved six guns at the cost of 51 escorts, two fewer
  towers destroyed and three fewer barracks destroyed.

The `field` variant also stays out when it knows of a defense
within 24 tiles of the assailant. The money columns below are
changes in military exchange measured in resources per fight.
A positive number favors intervention. Deaths include the guns.

| Starts | Guns lost | Total lost | Barracks destroyed | Mean | Median |
| --- | ---: | ---: | ---: | ---: | ---: |
| 72 two-gun columns | 45 → 34 | 280 → 286 | 61 → 61 | +18.3 | 0 |
| 144 four-gun columns | 43 → 37 | 423 → 438 | 144 → 144 | −3.8 | 0 |
| [80 based on observed rosters](results/classic_first_hit_observed.csv) | 36 → 41 | 204 → 232 | 65 → 63 | −41.9 | 0 |
| [32 large pike columns](results/classic_first_hit_large.csv) | 57 → 48 | 305 → 385 | 32 → 32 | −82.5 | −90 |

Only the open ground changed in the first two rows. The guarded
sites kept all 69 and 144 tower kills respectively. Restricting
interception to mounted enemies saved eight guns with the small
army and seven with the large one. In the large army this still
cost 83 extra escorts and two missed barracks.

The last two panels test transfer. The ten rosters come from
the actual rescues. Only one assailant was mounted. Each staged
attack uses the recorded group against two or six copies of
that assailant, in both seats with zero or ten tiles of gun lag.
The experiment recreates neither the original terrain nor the
remaining enemy army. The large test uses 30 phalanxes and four
catapults or 40 and six, plus equivalent pikemen and trebuchet
formations. Defenders are 16 riders or eight riders, six foot
soldiers and eight shooters. Across the five panels there are
712 paired comparisons. Preliminary fights overlap the light
panel and several policies use the same controls.

## Reproduce

Use the [PGO simulator](CLASSIC_WEAPON_FACTORS.md) as `exe`, a new
absolute directory as `bank` and this report's commit. Both players
start in Prehistoric with the rules from 60c8f51611. Only the named
seat gets the candidate scripts. The zero-draw hook records Copper.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
tables=docs/Ai/results
b=tools/classic_ai/battles
mkdir -p "$bank/live/build" "$bank/arms/rnghome00"
git archive 60c8f51611 data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/live/build/"
python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
git show 5a240f75b3:data/ai/lib/groups.lua > "$bank/known.lua"
python3 -IB - "$bank" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0, "tools/classic_ai/battles")
import battery_rescue
bank = Path(sys.argv[1])
arms = bank / "arms"
name = "data/ai/lib/groups.lua"
old = (bank / "live" / name).read_text()
new = (bank / "known.lua").read_text()
start = old.index("-- [attack.c] the known defences near")
stop = old.index("local function defended(")
check = new[new.index("-- Building memory refreshes"):new.index("local function defended(")]
text = old[:start]+check+old[stop:]
for arm in ("sightNow", "stayReady"):
    dest = arms / ("rng"+arm+"00")
    (dest / "lib").mkdir(parents=True)
    (dest / "lib/groups.lua").write_text(text)
    (dest / "main.lua").write_bytes((arms / "rnghome00/main.lua").read_bytes())
base = (bank / "live/data/ai/classic_lua/siege.lua").read_bytes()
(arms / "rngstayReady00/siege.lua").write_bytes(battery_rescue.scripts(base, text.encode())["stay"])
PY
export EE_AI_EXP=deposits,spending
duel() {
    local seed=$1 seat=$2 policy=$3 seconds=${4:-12000} root=${5:-games} out
    out="$bank/$root$seat/rng${policy}00/$seed"
    mkdir -p "$(dirname "$out")"
    (cd "$bank/live" && python3 -IB tools/classic_ai/local_duel.py "$out" --exe "$exe" \
        --seed "$seed" --seconds "$seconds" --random-civ --candidate "$bank/arms/rng${policy}00" --candidate-seat "$seat")
}
echo seed,seat,offset > "$bank/panel.csv"
for seed in {2848..2863}; do
    seat=$((1+seed%2))
    echo "$seed,$seat,0" >> "$bank/panel.csv"
    for name in sightNow stayReady; do duel "$seed" "$seat" "$name"; done
done
python3 -IB "$p/copper_counterfire.py" "$bank/games"{1,2} "$bank/panel.csv" "$bank/games.csv" \
    --seconds 12000 --baseline sightNow --trial stayReady --modules siege.lua
cmp "$bank/games.csv" "$tables/classic_rescue_games.csv"
python3 -IB "$p/tower_orders.py" "$bank/games" "$bank/games.csv" --policies sightNow stayReady > "$bank/orders.csv"
python3 -IB "$p/tower_orders.py" "$bank/games" "$bank/games.csv" --policies sightNow stayReady \
    --counts 0 1 5 10 --prepare "$bank/arms"
while IFS=, read -r seed seat count draws policy ms seconds rest; do
    if [[ $seconds != 120 ]]; then continue; fi
    for n in 1 5 10; do duel "$seed" "$seat" "${policy}At${ms}R$n"; done
done < "$bank/orders.csv"
python3 -IB "$p/tower_orders.py" "$bank/games" "$bank/games.csv" --policies sightNow stayReady \
    --counts 0 1 5 10 > "$bank/windows.csv"
python3 -IB "$p/rescue_orders.py" "$bank/games" "$bank/games.csv" --counts 0 1 5 10 > "$bank/columns.csv"
cmp "$bank/windows.csv" "$tables/classic_rescue_windows.csv"
cmp "$bank/columns.csv" "$tables/classic_rescue_columns.csv"
```

Use the post-breach controller for the tests before contact. The
generator checks the source hash. The scorer also checks the script
in each trial, map, deployment, simulator, duration and opposing army.

```bash
mkdir -p "$bank/field/build"
git archive 80dd8bc83f data/ai data/db data/lang tools tests/ai_units | tar -xf - -C "$bank/field"
ln -s "$PWD/build/data-root" "$bank/field/build/"
d="$bank/trials"
siege="$bank/field/data/ai/classic_lua/siege.lua"
python3 -IB "$b/gun_contacts.py" "$siege" "$d"
engage() {
    local panel=$1 name=$2
    local -a args=(--replay "$d/home-$panel.json")
    if [[ $name != home ]]; then
        args=(--replay "$d/$panel.json" --trial-siege "$d/$name.lua")
    fi
    (cd "$bank/field" && python3 -IB "$b/run.py" "$d/$name-$panel" --exe "$exe" --jobs 2 \
        --seconds 420 "${args[@]}")
}
for panel in small light paired observed large; do engage "$panel" home; done
for name in close wide two wait; do engage small "$name"; done
for name in wide field rider; do engage light "$name"; done
for name in wide field; do engage paired "$name"; done
engage observed field
for name in field rider; do engage large "$name"; done
python3 -IB "$b/gun_contacts.py" "$siege" "$d" --score "$bank/scores"
for f in "$bank"/scores/*.csv; do cmp "$f" "$tables/${f##*/}"; done
```
