# Using the Priests already in town

**Leave target selection and positioning unchanged for now.**
Direct orders really did bring enemy soldiers over. On three
late defenses the towns acquired 25 units instead of two.
Most of the change came from one town. The same order lost the
defending side on 839 before the time limit. Sending idle
Priests to towers could also hurt without producing a single
conversion. Separate this result from deciding [how many
Temple units to train](CLASSIC_TEMPLE_CREWS.md).

## Telling an order from a conversion

With ordinary fog of war, an idle engine-controlled Priest
or Emissary with 50 power can try to convert a visible soldier
in range. Every three seconds from Copper, choose the highest
HP times attack among eligible targets. Keep two Priests off
the same target, never take over a busy Priest and give control
back on completion. Stop a chase after six tiles from the
start or 18 seconds. The first tests use whole tiles. The
stricter versions below require precise range.

The optional Prophet test requires 100 power, three enemies
within two tiles of the target and no known friendly unit in
four tiles. It tries `zzzfamine_leprosy`. Power spent says
nothing about the damage dealt. Neither experiment changes
purchases, the number of Temples or slots for soldiers.

[priest_orders.py](../../tools/classic_ai/pilots/recovery/priest_orders.py)
measures accepted orders, observed ownership at release and
transfers separately. In the second pass a passive observer
prints the old and new unit IDs on a swap. It counts changes
of player involving our seat and ignores same-owner upgrades.
`targeted_swaps` counts distinct units both targeted and
subsequently seen changing sides. That overlap alone cannot
attribute a particular conversion to a particular caster.
The observer sees ordinary automatic conversions too. A
zero in `joined` without the observer is unmeasured.
For comparisons use the matching seed, seat **and cutoff**.
A shorter game gets its own copy of the control through the
last shared sample. Results and end times cover the whole run.

## First four late defenses

Each row sums four different windows. Deaths are land citizens
killed in combat. Workers and army are standing counts at the
cutoff. Deposits are actual deliveries during the window.
The controls and order-free checks agreed on every sampled
tick. On 805 both sides of the comparison lost the town.

| Orders | Citizens killed | Workers | Army | Military deaths | Deposits | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Default | 252 | 205 | 27 | 151 | 59,982 | +15,270 |
| Priest | 230 | 232 | 68 | 178 | 62,640 | +14,375 |
| Prophet | 253 | 204 | 28 | 150 | 59,952 | +16,305 |
| Both | 219 | 231 | 68 | 177 | 62,787 | +15,225 |

Both versions using Priests accepted 51 conversion orders.
At release, 25 targets belonged to us. The Prophet spent power
twice alongside the Priests and once on its own.

## Which towns benefited

On 796, 801 and 804 together, the observer recorded two
incoming units worth 175 at listed prices with automatic
targeting and 25 worth 2,160 with orders. Twenty of the 25
came on 801. Stationing a free Priest at an existing healthy
tower during a lull gave ten worth 830 across the three towns.
That test looks for at least three citizens near a tower
within 14 tiles of town. It checks danger, reach and existing
coverage, moves at most one Priest per 20 seconds and releases
it immediately. It also uses the nearby conversion orders.

| Town | Orders | Joined | Citizens killed | Workers | Army | Military deaths | Deposits |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 801 P1 | Automatic | 1 | 46 | 79 | 6 | 19 | 14,226 |
| 801 P1 | Nearby | 20 | 44 | 87 | 16 | 45 | 13,498 |
| 801 P1 | Tower | 8 | 27 | 72 | 5 | 29 | 14,444 |
| 823 P2 | Automatic | 7 | 131 | 36 | 3 | 117 | 42,007 |
| 823 P2 | Nearby | 15 | 132 | 63 | 2 | 93 | 38,687 |
| 823 P2 | Tower | 18 | 166 | 26 | 1 | 92 | 34,547 |

On six of seven windows from the next maps the direct
intervention never acted. On the seventh, 823, direct orders
targeted 14 of the 15 units that changed sides. Posting to
towers targeted 15 of 18. On 819 ten tower moves produced
no conversions. Citizens killed rose from 19 to 30 and
deposits fell from 62,966 to 52,139.

In the latest three replays, nearby orders did nothing on
834. Two units still joined automatically. Sending Priests
to towers gained another three units but left two workers
instead of 39. On 826 and 839 the direct orders together cost
93 more citizens in combat. On 839 the defending side lost
at 147:20. The control had 47 workers at the matching
sample and 54 at minute 150. A narrower trigger required a
target in precise range already attacking, stopped when the
target disappeared and cut pursuit to five tiles. It still
lost 839 at 147:12. Matching the speed of the target as
well eliminated all new orders on the six checks.

Conversions can be valuable even if a town eventually falls.
Here the improvement in ownership was rare outside the first
few replays and the failures occurred in the very towns the
rule was meant to protect. Next isolate enemies threatening
a worker or finished drop point and measure the damage they
would otherwise have inflicted.

## Data

| Window | Outcomes | Temple activity | Orders and swaps |
| --- | --- | --- | --- |
| Combined | [vigil](results/classic_pressure_vigil.csv) | [Temple](results/classic_pressure_vigil_temple.csv) | [Orders](results/classic_pressure_vigil_priest.csv) |
| Separate | [vsingle](results/classic_pressure_vsingle.csv) | [Temple](results/classic_pressure_vsingle_temple.csv) | [Orders](results/classic_pressure_vsingle_priest.csv) |
| First four new maps | [nearfresh](results/classic_pressure_nearfresh.csv) | [Temple](results/classic_pressure_nearfresh_temple.csv) | [Orders](results/classic_pressure_nearfresh_priest.csv) |
| Next three | [nearattack](results/classic_pressure_nearattack.csv) | [Temple](results/classic_pressure_nearattack_temple.csv) | [Orders](results/classic_pressure_nearattack_priest.csv) |
| Tower observation | [postobserve](results/classic_pressure_postobserve.csv) | [Temple](results/classic_pressure_postobserve_temple.csv) | [Orders](results/classic_pressure_postobserve_priest.csv) |
| Early swap checks | [turnstaff](results/classic_pressure_turnstaff.csv) | [Temple](results/classic_pressure_turnstaff_temple.csv) | [Orders](results/classic_pressure_turnstaff_priest.csv) |
| Later swap checks | [turnstudy](results/classic_pressure_turnstudy.csv) | [Temple](results/classic_pressure_turnstudy_temple.csv) | [Orders](results/classic_pressure_turnstudy_priest.csv) |
| Faster simulator | [turnquick](results/classic_pressure_turnquick.csv) | [Temple](results/classic_pressure_turnquick_temple.csv) | [Orders](results/classic_pressure_turnquick_priest.csv) |
| Precise range | [holdold](results/classic_pressure_holdold.csv) | [Temple](results/classic_pressure_holdold_temple.csv) | [Orders](results/classic_pressure_holdold_priest.csv) |
| Precise range again | [holdnew](results/classic_pressure_holdnew.csv) | [Temple](results/classic_pressure_holdnew_temple.csv) | [Orders](results/classic_pressure_holdnew_priest.csv) |
| Precise range on 823 | [holdextra](results/classic_pressure_holdextra.csv) | [Temple](results/classic_pressure_holdextra_temple.csv) | [Orders](results/classic_pressure_holdextra_priest.csv) |

## Reproduction

Use a fresh work directory with the [town defense
setup](CLASSIC_TOWN_DEFENSE.md#reproduction), `run299`,
the current pilot recipes and `results`. Set `exe` to
the release simulator at `caa65b9f5c`. Do not reuse
saves made by a different executable. Keep the same
`EE_AI_EXP=deposits,spending` throughout. The last
two groups use the faster build as marked below.

```bash
priest_scores() {
    local script
    results "$1"
    for script in temple priest; do
        python3 -I "$p/${script}_orders.py" "${games[@]}" >"$work/${1}_$script.csv"
    done
    games=()
}
set_base f8700e0ed2
games=()
first_towns() {
    local group=$1
    shift
    play_window "$group" 796 2 121 148 "$@"
    play_window "$group" 801 1 114 143 "$@"
    play_window "$group" 804 2 102 147 "$@"
}
first_towns vigil vigilwatch vigil
play_window vigil 805 1 96 127 vigilwatch vigil
priest_scores vigil
first_towns vsingle convertnear castnear
play_window vsingle 805 1 96 127 convertnear castnear
priest_scores vsingle
play_window postobserve 801 1 114 143 towerpriestwatch
priest_scores postobserve
first_towns turnstaff turnwatch turnnear towerpriest
priest_scores turnstaff
first_towns holdold holdold slowold
priest_scores holdold

save_town() {
    local n commit=$1
    set_base "$commit"
    shift
    mkdir -p "$base/lib"
    git show "$commit:data/ai/lib/groups.lua" >"$base/lib/groups.lua"
    for n in "$@"; do
        play_pressure "$work/saves" selfplan "$n" "$((1+n%2))" 9000 2700000
    done
}
save_town 9c7ba6631f 809 811 814 818 819 822 823
play_window nearfresh 809 2 45 120 convertnear vigil
play_window nearfresh 811 2 45 120 convertnear vigil
play_window nearfresh 814 2 45 118 convertnear vigil
play_window nearfresh 818 1 45 134 convertnear vigil
priest_scores nearfresh
play_window nearattack 819 1 45 122 convertnear vigil
play_window nearattack 822 2 45 122 convertnear vigil
play_window nearattack 823 2 45 145 convertnear vigil
priest_scores nearattack
play_window turnstudy 818 1 45 134 turnwatch turnnear towerpriest
play_window turnstudy 819 1 45 122 turnwatch turnnear towerpriest
play_window turnstudy 823 2 45 145 turnwatch turnnear towerpriest
priest_scores turnstudy
play_window holdextra 823 2 45 145 holdold slowold
priest_scores holdextra

# Set exe to the release build at aa31a60a73 here.
save_town 7abc1c2273 826 834 839
play_window turnquick 826 1 45 145 swapwatch swapnear swappost
play_window turnquick 834 2 45 145 swapwatch swapnear swappost
play_window turnquick 839 1 45 150 swapwatch swapnear swappost
priest_scores turnquick
play_window holdnew 826 1 45 145 holdnew slownew
play_window holdnew 839 1 45 150 holdnew slownew
priest_scores holdnew
lua "$p/temple_defense_tests.lua" "$work/scripts"
python3 -I "$p/priest_orders_tests.py"
```

## Priest Towers on the way into town

A Priest Tower has zero ordinary attack and can still convert a
raider. Would avoiding its range help more than changing orders
for mobile Priests? Replay the same battle from each side with
passive observers. Match the former ID, replacement ID, class and
transfer time. Use the receiving player's observation of its own
towers. Check the distance against the actual tower range in
hundredths of a tile.

On four selected maps the two logs agree on [59 transfers](results/classic_priest_tower_range.csv).
Of those, 54 were within the nearest observed Priest Tower's range.
That includes 30 of the 33 transfers from a named raid or push.
A nearby tower establishes exposure. A Priest could have made the
conversion. Never infer the caster just from the distance.

| Map | Transfers | Within tower range | Raid or push members | Members in range |
|---|---:|---:|---:|---:|
| 1713 | 1 | 0 | 0 | 0 |
| 1719 | 32 | 28 | 18 | 15 |
| 1722 | 2 | 2 | 0 | 0 |
| 1724 | 24 | 24 | 15 | 15 |

### Where should the next raid go?

Compare four responses on the ordinary random stream in the
[three games with exposure](results/classic_priest_reactions.csv).
None changes an order on 1722. All use the zero attack check
in `ward`, which counts a remembered Priest Tower as a defense
when picking a route or a resource to raid.

* `veer` also redirects a land raid approaching a destination
  covered by a Priest Tower. It sends the party home when no
  alternative looks safe.
* `rideby` adds a check against redirecting to a destination
  the party has already reached.
* `spire` adds a check on the fallback choice of an enemy town.
  An opportunity to raid an uncovered resource can still qualify it.

| Response and map | Troops converted away | Listed cost lost | Own citizens killed | Enemy citizens killed | Military exchange | Delivery lead |
|---|---:|---:|---:|---:|---:|---:|
| ward 1719 | 32 → 16 | −530 | −3 | +39 | −8,580 | −2,606 |
| ward 1724 | 24 → 18 | −910 | +5 | +13 | −2,570 | −4,514 |
| veer 1719 | 26 → 26 | +60 | +1 | +21 | −515 | +13,981 |
| veer 1724 | 24 → 15 | −780 | +11 | −5 | −420 | −5,296 |
| rideby 1719 | 32 → 15 | −1,165 | −6 | −53 | +2,705 | −15,567 |
| rideby 1724 | 24 → 15 | −780 | +11 | −5 | −420 | −5,296 |
| spire 1719 | 32 → 31 | +550 | −8 | −4 | +560 | −6,522 |
| spire 1724 | 24 → 13 | −1,220 | +18 | +32 | −800 | −3,278 |

Each row ends at its own common sample. The cost column measures
only the listed cost of troops lost through conversion. Keep
the [ownership changes](results/classic_priest_reactions_changes.csv)
separate from military deaths. The [redirects](results/classic_priest_reactions_routes.csv)
record whether a party continued raiding or went home.

On 1719, `veer` won at 141:38, shortening that comparison. The
[control also won](results/classic_priest_reactions_finish.csv),
at 172:56, after matching 10,544 checks and 95,606 events in
the continuation. Other pairs remained unresolved at minute 150.
Avoiding conversions sometimes worked at the cost of enemy
pressure. Keep the target-selection changes experimental. Look for
another exposed resource or a way for siege to remove the tower
before repeatedly sending the party home.

### Replay the observations

Use the [response pilot scripts](CLASSIC_ROLL_DEVELOPMENT.md#reproduce-the-response-pilots)
from `d0bfe824d1`. Supply the four control games (`home`), the
`minister` observer in the tested seat, and `shrine` in the
**opposite** seat. Use the ordinary draw. Run the four responses
from the tested seat on 1719, 1722 and 1724 only. All observations
must replay the unobserved control before scoring.

```bash
python3 -I "$p/copper_observers.py" "$bank" "$out/shrine" shrine 1713 1719 1722 1724
for variant in ward veer rideby spire; do
    python3 -I "$p/copper_priests.py" "$bank" "$out/$variant" 1719 1722 1724 --trial "$variant"
done
```

The combined game, transfer and route tables prepend the
`comparison` column and concatenate rows in that order. The tower
range table is `shrine/records.csv`.
