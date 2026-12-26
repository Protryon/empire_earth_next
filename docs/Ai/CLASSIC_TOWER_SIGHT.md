# Acting on a visible tower

**Groups now check the defenses they can see before consulting
building memory.** Previously the army could receive a target under
a visible tower before the tower reached that list. In the
[contact tests](CLASSIC_CAVALRY_CONTACTS.md), the gap lasted one
group update on 71 of 72 sightings. It was just over a second.

The [group code](../../data/ai/lib/groups.lua) uses current coordinates
and weapon range for a visible armed building. It skips walls, gates,
anti-air emplacements and weapons with at most one tile of reach.
It adds the caller's existing safety margin to whole tiles of range.
It uses class estimates for remembered buildings in the fog and checks
IDs so a single tower never counts as two overlapping defenses. The
change affects callers of the shared group code. The games below only
test Classic.

There is a second decision when a raid selects a destination. The old
nine-tile exclusion around a known armed building now includes visible
ones. One sight check serves the whole list of gathering sites. The
town remains a fallback. [Tests](../../tools/classic_ai/tower_sight_tests.lua)
exercise each rule, including a visible tower with a range upgrade.

## Results from Prehistoric starts

In [16 paired Classic games](results/classic_sight_both.csv), the
combined changes saved 406 workers and left more troops alive on
eight maps. Both versions won twice, lost three times and reached
the 200-minute limit eleven times. They reached Bronze in 15 games,
Dark in 12, Middle in 11 and Renaissance in nine at the shared
samples. These matchups do not establish a change in win rate.

| At the last common sample | Previous | Both checks | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Workers killed by the enemy | 3,503 | 3,097 | −25.4 | 0 |
| Enemy workers killed | 2,340 | 2,241 | −6.2 | 0 |
| Military exchange | −8,000 | 24,240 | +2,015 | 0 |
| Resources delivered | 2,403,470 | 2,427,348 | +1,492 | 0 |
| Delivery lead over opponent | −267,210 | −200,886 | +4,145 | 0 |
| Workers alive | 1,497 | 1,638 | +8.8 | 0 |
| Military units alive | 1,044 | 1,283 | +14.9 | +1.5 |
| Guns lost | 165 | 152 | −0.8 | 0 |
| Deaths to towers | 1,332 | 1,280 | −3.2 | 0 |
| Enemy towers destroyed | 66 | 56 | −0.6 | 0 |

Totals use the last shared half-minute sample in each pair.
Results use the actual finish. Military exchange is the replacement
cost of enemy troops killed less the cost of our troops killed.
Workers and buildings are separate. Deaths to towers include workers.

Six pairs never changed an order. Of the other ten, five lost
fewer workers, three lost more and two tied. The median change on
those ten alone was 14.5 fewer workers lost and 3,990 more resources
in military exchange. Removing the largest absolute change for each
measure separately still leaves 224 fewer worker deaths and 18,835
more resources in military exchange. The apparent reduction in
deaths to towers is more fragile. Omitting 2855 gives 47 more deaths.

### Split the decisions

* [Current coverage alone](results/classic_sight_games.csv) changed
  orders on ten maps. Worker deaths fell to 3,112. The change in
  military exchange was +33,125.
* [Adding the destination check](results/classic_sight_destinations.csv)
  reproduced the same events on 15 maps. On 2856 both raids chose
  (63,48) and sent the same 14 units to (58,46). The first difference
  at 8,480,348 ms was an extra single-unit move. At that update, the
  [group scheduler](../../data/ai/lib/groups.lua) stopped after
  six of seven groups with the first check alone. It processed all
  seven with both. The first run had used 1,101,115 of its 2,000,000
  budget after six groups, over the 55% cutoff for starting another.
  The two schedules agreed on every previous step.
  Both versions won. The comparison gives no evidence that avoiding
  a different raid destination helped. The two-choice Lua test
  covers that decision.
* Each comparison has its own ending sample. The difference between
  two totals can change when the faster game finishes earlier.
  Use the direct comparison for the combined effect.

## What happened at the first order

The [order table](results/classic_sight_orders.csv) follows both
players from the first difference in group orders. It includes
a command arriving one update earlier, even if the older script
issues the same command later. Each period covers all combat in
that game. A second fight away from the tower can affect it.

| Time since change | Pairs | Military exchange gain, mean / median | Military cost lost to towers, previous → current | Worker deaths | Enemy worker deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 min | 10 | +58 / +5 | 1,555 → 2,195 | 10 → 6 | 50 → 65 |
| 5 min | 10 | +112 / +380 | 2,645 → 4,635 | 16 → 20 | 100 → 110 |
| 15 min | 10 | −179 / −97.5 | 7,850 → 9,195 | 34 → 65 | 248 → 242 |
| 30 min | 9 | +259 / +1,845 | 13,535 → 15,240 | 156 → 166 | 346 → 320 |

Only nine pairs had a full 30 minutes remaining. The added destination
check on 2856 first affected orders after the last window on that map.

On 2858 the old order sent 38 raiders after a single worker. The
new raid moved away and called its escape 5.13 seconds earlier.
The worker survived and each version lost one cavalryman to the tower.

On 2861 a group of 42 had waited on a trebuchet at a tower.
It took a second tower in about 29 seconds. At the third
it sent 41 troops to attack, while the group
with the trebuchet was still about 13 tiles away. Two soldiers
died to the tower. The enemy repaired it and upgraded it at the
same site. The attackers took it about 32 seconds after the order.
Compare the cost and delay against keeping siege nearby before
telling every attacking party to wait.

## Repeating the same decision

We also repeated the four affected maps among the first eight
starts. The [16 comparisons](results/classic_sight_rolls.csv)
use 0, 1, 5 and 10 extra draws for each player under test, at the
group update where coverage first changed an order. Each comparison
checks both histories, the exact draws, the scripted change, the
first differing order and the sample clocks. The four originals
are in both samples. Do not count this as 16 more independent maps.

**The worker result reversed.** At the shared samples, 2,281 deaths
became 2,529, a mean increase of 15.5 and a median increase of 14.
The delivery lead fell 23,369, with a median loss of 9,056 per
pair. Military exchange improved in 11 of 16, by 1,623 on average
and 1,767.5 at the median. Wins within the cap fell from four to one
and losses rose from three to four. The games include only the
first coverage check. Keep the correction to the information the
army uses. Review which fights it chooses and whether it finishes
the job.

| Seed | Worker deaths, change | Military exchange, change | Delivery lead, change | Wins, previous → current | Losses |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2848 | +68 | +33,140 | +30,721 | 0 → 0 | 0 → 0 |
| 2850 | +82 | +11,090 | −32,115 | 0 → 0 | 3 → 4 |
| 2852 | −17 | +2,430 | +63,434 | 3 → 1 | 0 → 0 |
| 2855 | +115 | −20,685 | −85,409 | 1 → 0 | 0 → 0 |

The two-minute exchange improved on ten of the 16 comparisons.
At five minutes it improved on six. At 30 minutes the median gain
was 807.5 while the mean change was −371. These swings are why
we need the time windows as well as the game results.

## Finishing a town

On 2856 the previous game timed out and the new one won at 179m00s.
On 2862 both won but the win slowed from 115m56s to 162m49s.
On 2852 a win at 172m51s became a timeout. The [longer replay](results/classic_sight_extended.csv)
on 2852 matched all 14,053 tick records and 105,567 events through
the cap. Classic won at 202m33s. The timeout stays in the table.
One assault opened a wall, selected another building and spent
nearly five minutes on an adjacent section before returning home.
Reusing a confirmed opening and allowing time to exploit it are
separate tests.

## Reading local defense orders

The [militia script](../../data/ai/classic_lua/militia.lua) now logs
the number of visible attackers as `raiders` and the number whose
stats determined the odds as `assessed`. Classic's existing `sees_all`
setting lets that estimate include land units outside vision. The
AI still targets visible units. Both `fight` and `militia.hold`
show the attack site and whether the existing outpost check applied.
In a normal game that check starts in Copper and requires a site
**more than 24 tiles** from the known town center. A zero in
`remote` can also mean the check did not apply yet.

On 2848 the first changed push went after a tower one update earlier.
The four roll pairs all lost 720 more in military exchange over the
next two minutes. In the original draw the first fight cost six
spearmen against five before. The remaining 660 came from a
second engagement during withdrawal. At 60m48.865s the local controller sent 22
spearmen to one of four visible targets at a stone mine. Its
strength estimate already counted 16 attackers. Twelve spearmen
died there within a minute, including seven killed by bowmen.
One enemy maceman died.
The army was five to eleven tiles from the hit when dispatched.
This is a separate test of when to divert an army defending an outpost.

The [four recorded replays](results/classic_sight_defense.csv) have
178 decisions to fight and 297 to hold. The two counts differed in
38 fights and 154 holds. After removing only the extra fields,
all 414,645 log lines and all 55,397 periodic tick records match.
The logging change leaves orders alone.

```bash
python3 -IB tools/classic_ai/militia_odds.py "$HOME/game-5.log" --seat 2
```

The [report](../../tools/classic_ai/militia_odds.py) also reads older
games. Missing fields stay empty. A fight records selections before
command acceptance. Ten fights in these four replays selected no
one. A hold records nearby forces and can still send a small screen.
The following minute covers all the player's land worker deaths to
opponents, regardless of which workers joined the defense. Check
`follow_ms` for short windows. Do not sum those deaths across
overlapping windows. They overlap the preceding decision in 376
of the 475 rows.

## Reproduce

Use the [PGO simulator](CLASSIC_WEAPON_FACTORS.md) as `exe`, a new
absolute directory as `bank` and this report's commit. Both players
start in Prehistoric with the rules from 60c8f51611. Only the named
seat gets the candidate scripts. The zero-draw hook records Copper.

```bash
set -euo pipefail
p=tools/classic_ai/pilots/recovery
tables=docs/Ai/results
mkdir -p "$bank/live/build" "$bank/arms/rnghome00"
git archive 60c8f51611 data/ai data/db data/lang tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/live/build/"
python3 -IB "$p/copper_roll.py" "$bank/live/data/ai/classic_lua/main.lua" "$bank/arms/rnghome00/main.lua" 0
python3 -IB - "$bank" <<'PY'
from pathlib import Path
import sys
bank = Path(sys.argv[1])
arms = bank / "arms"
name = "data/ai/lib/groups.lua"
old = (bank / "live" / name).read_text()
new = Path(name).read_text()
start = old.index("-- [attack.c] the known defences near")
stop = old.index("local function defended(")
check = new[new.index("-- Building memory refreshes"):new.index("local function defended(")]
for arm, text in [("sightNow", old[:start]+check+old[stop:]), ("spotNow", new)]:
    dest = arms / ("rng"+arm+"00")
    (dest / "lib").mkdir(parents=True)
    (dest / "lib/groups.lua").write_text(text)
    (dest / "main.lua").write_bytes((arms / "rnghome00/main.lua").read_bytes())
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
    for name in home sightNow spotNow; do duel "$seed" "$seat" "$name"; done
done
for choice in "games home sightNow" "destinations sightNow spotNow" "both home spotNow"; do
    read -r label control trial <<< "$choice"
    python3 -IB "$p/copper_counterfire.py" "$bank/games"{1,2} "$bank/panel.csv" "$bank/$label.csv" \
        --seconds 12000 --baseline "$control" --trial "$trial" --modules lib/groups.lua
    cmp "$bank/$label.csv" "$tables/classic_sight_$label.csv"
done
python3 -IB "$p/tower_orders.py" "$bank/games" "$bank/games.csv" > "$bank/orders.csv"
cmp "$bank/orders.csv" "$tables/classic_sight_orders.csv"
head -n 17 "$bank/games.csv" > "$bank/first.csv"
python3 -IB "$p/tower_orders.py" "$bank/games" "$bank/first.csv" --counts 0 1 5 10 --prepare "$bank/arms"
while IFS=, read -r seed seat count draws policy ms seconds rest; do
    if [[ $seconds != 120 ]]; then continue; fi
    for n in 1 5 10; do duel "$seed" "$seat" "${policy}At${ms}R$n"; done
done < <(awk -F, '$1 >= 2848 && $1 < 2856' "$bank/orders.csv")
python3 -IB "$p/tower_orders.py" "$bank/games" "$bank/first.csv" --counts 0 1 5 10 > "$bank/rolls.csv"
cmp "$bank/rolls.csv" "$tables/classic_sight_rolls.csv"
duel 2852 1 sightNow 16200 extended
python3 -IB - "$bank" <<'PY' > "$bank/extended.csv"
from pathlib import Path
import csv, sys
sys.path.insert(0, "tools/classic_ai")
import extension_rows as e
bank = Path(sys.argv[1])
short, long = [bank / d / "rngsightNow00/2852" for d in ("games1", "extended1")]
row = e.describe(short, long, 2852, "sightNow")
writer = csv.DictWriter(sys.stdout, list(row), lineterminator="\n")
writer.writeheader()
writer.writerow(row)
PY
cmp "$bank/extended.csv" "$tables/classic_sight_extended.csv"
```

### Check the defense fields

Use the same directory and shell functions. Give the selected seat
the two tower checks and the extra fields.

```bash
cp -r "$bank/arms/rngspotNow00" "$bank/arms/rngmineSight00"
cp data/ai/classic_lua/militia.lua "$bank/arms/rngmineSight00/"
for seed in 2848 2850 2852 2855; do duel "$seed" "$((1+seed%2))" mineSight; done
python3 -IB - "$bank/games" <<'PY' > "$bank/defense.csv"
from pathlib import Path
import csv,sys
sys.path.insert(0,"tools/classic_ai")
import militia_odds as m
out = csv.DictWriter(sys.stdout, ["seed",*m.FIELDS], lineterminator="\n")
out.writeheader()
for seed in (2848,2850,2852,2855):
    seat = 1+seed%2
    game = Path(sys.argv[1]+str(seat))
    before,after = [game / ("rng"+arm+"00") / str(seed) for arm in ("spotNow","mineSight")]
    lines = m.verified(before,after,seat)
    for row in m.decisions(lines,seat):
        out.writerow(dict(seed=seed,**row))
PY
cmp "$bank/defense.csv" "$tables/classic_sight_defense.csv"
```

### Check the scheduling difference on 2856

Add a counter after the group loop. Check that both probes give the
same original events through the affected update and the only
difference in work allocation through that point is the final group.

```bash
python3 -IB - "$bank/arms" <<'PY'
from pathlib import Path
from shutil import copytree
import sys
arms = Path(sys.argv[1])
for original, probe in (("sightNow","traceSight"), ("spotNow","traceSpot")):
    path = copytree(arms / f"rng{original}00", arms / f"rng{probe}00") / "lib/groups.lua"
    s = path.read_text()
    point='        mem.step_next = first + done'
    assert s.count(point)==1
    s=s.replace(point,point+'''
        local used, budget = ai.used()
        print(string.format("classic_lua trial.sight first=%d done=%d groups=%d max=%d used=%d step=%d share=%d budget=%d",
            first, done, #all, max, used, used-(setup or 0), mem.step_used_k or -1, budget))
''')
    path.write_text(s)
PY
duel 2856 1 traceSight 8521
duel 2856 1 traceSpot 8521
python3 -IB - "$bank/games1" <<'PY'
from pathlib import Path
import re, sys
root = Path(sys.argv[1])
def schedule(original, probe):
    def trace(name):
        events, work = [], {}
        for line in (root / f"rng{name}00/2856/game.log").read_text().splitlines():
            t = int(line.split()[1])
            if t > 8481348:
                break
            if ' trial.sight ' in line:
                assert name == probe and t not in work
                work[t] = tuple(map(int, re.findall(r'=(-?[0-9]+)', line.split(' | ')[0])))
            else:
                events.append(line)
        return events, work
    events, work = trace(probe)
    assert events == trace(original)[0]
    return work
a = schedule("sightNow","traceSight")
b = schedule("spotNow","traceSpot")
assert a.keys() == b.keys()
assert [t for t in a if a[t][:4] != b[t][:4]] == [8480348]
print(a[8480348], b[8480348])
PY
```
