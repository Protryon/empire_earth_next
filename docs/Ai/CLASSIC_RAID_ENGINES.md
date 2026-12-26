# Where the siege went when raiders turned back

On 2774, 38 troops left home without siege. Another group departed
just over ten seconds later with two catapults and seven other troops.
The raid turned back when it reached a guard tower. The tower was
the only source of strength in the retreat calculation.

**The large raids rarely had a choice of weapons.** Out of 73 raids
of at least 30 members, six took one gun and none took two. No such
party left a free ranged engine in the reserve. By the time the
raiders selected troops, the regular army could already have claimed
the guns. That suggests making the decision while the army is still
assembling. The [earlier muster check](CLASSIC_RAID_MUSTER.md)
also found very few spare guns.

## When a tower ends the raid

The [sorties](results/classic_raid_engines_trips.csv) are all the
land raids from Bronze onward on the tested seat. The 16 Low games
produced 162 raids on 13 maps. The High opening from game five
produced another ten. Counts below are per departure. A returning
soldier may leave again with another party.

| Observation | Low | High |
|---|---:|---:|
| Departures | 162 | 10 |
| Brought at least one ranged siege weapon | 17 | 3 |
| Left a free gun in the pool | 5 | 1 |
| Ordered a retreat on local strength | 141 | 9 |
| At least one armed guard tower in that calculation | 117 | 7 |
| Only buildings contributed enemy strength in those tower retreats | 52 | 4 |
| Still had a gun in those tower retreats | 8 | 2 |
| Had killed a citizen before those tower retreats | 73 | 3 |

For each retreat, [the controller](../../data/ai/lib/groups.lua)
adds current hit points times attack for visible armed enemy soldiers
and buildings within ten tiles of the group's center. It retreats
when this exceeds 1.5 times the group's own strength. Active siege
orders can take precedence. In all 124 retreats with towers, removing
the building contribution would put the score at or below the
threshold. Other buildings can count too. This calculation does not
establish whether staying to fight would have helped.

Across all 172 raids, 2,830 of 4,597 roster entries registered a hit.
Upgrades keep the same participant. Of the 152 parties that took
no siege, 34 had a separate siege attack depart within three minutes.
The nearest such army had fewer than 15 members in 26 cases. There
were only 23 distinct nearby army departures and 18 of the 34 raids
left **after** the nearest army. The two forces could have different
destinations. The measured opportunity to combine them is smaller
than the count of nearby departures.

## Did a raid open a metal patch?

The [contact table](results/classic_raid_engines_visits.csv)
attributes each hit by a raider to the nearest reported metal patch
within six tiles. At equal distance the lower patch ID wins. The
fixed patch locations come from both seats' logs after the game.
Only the attacker's own reports describe what it considered open.
A hit may be on a soldier or building. Proximity alone does not
show that the group intended to raid a mine.

Of 172 raids, 111 scored a hit near metal. There were 214 distinct
raid and patch combinations. Take the first contact at a patch as
the start of a ten-minute observation. Later contacts inside that
interval do not start a new one. Requiring a full five minutes before
and ten after leaves 125 observations. Across 82, the opponent had
delivered metal from the patch in the previous five minutes and
we had delivered none.

* In 23 of those 82 observations the opponent made no linked delivery
  during minutes five to ten. In 12 it made none in the entire ten
  minutes. Other fights, interrupted orders and mine exhaustion can
  also stop deliveries.
* Our reports showed an opening in nine cases. Those same nine had
  at least one new order to the mine. The orders can precede the
  next periodic report.
* In six cases the new assignments delivered metal, totaling 1,015.
  Five had at least one worker pay twice. In the three without a
  delivery the first order came more than seven minutes after the
  initial contact. A fixed ten-minute window gives late arrivals
  little time to pay.

The [delivery check](../../tools/classic_ai/pilots/recovery/copper_miner_return.py)
requires a matching resource and the worker's latest accepted gather
order. Unknown origins stay unassigned. Count the first five minutes
in `own_5` and `foe_5`, the following five in `own_10` and `foe_10`.
`new_own` includes only deposits linked to orders since contact.
The evidence supports distinguishing denial from occupation. It
gives little reason to send more workers to a patch the army has
yet to secure.

## Reproduce the observations

Use the [farm study checkout and simulator](CLASSIC_FARM_CAPACITY.md)
at `c0169caea9` with the executable beginning `ad6d5443232b`.
These games predate the [raid breach change](CLASSIC_BREACH_RAID.md).
Use `report` for the checkout with these tools, `out` for a fresh
absolute directory and `sim` for the executable. Both seats play
Classic from Prehistoric. The tested seat uses the same safe field
count and zero-draw marker in each game.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
a="$out/arms"
mkdir -p "$a/rngsafePlots00" "$a/rngraidBalance00/lib"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$a/rngsafePlots00/main.lua" 0
patch -s -F0 -o "$a/rngsafePlots00/econ.lua" data/ai/classic_lua/econ.lua <"$p/escort_trials/safePlots.patch"
cp "$a/rngsafePlots00/"*.lua "$a/rngraidBalance00/"
patch -s -F0 -o "$a/rngraidBalance00/army.lua" data/ai/classic_lua/army.lua <"$p/raid_army.patch"
patch -s -F0 -o "$a/rngraidBalance00/lib/groups.lua" data/ai/lib/groups.lua <"$p/raid_groups.patch"
for bank in low high; do
    seeds=({2760..2775})
    flags=(--random-civ)
    if [[ $bank == high ]]; then
        seeds=(336257649)
        flags=(--resources high --opponent-civ "Kingdom of Israel" --local-player-limits)
    fi
    roots=("$out/${bank}1" "$out/${bank}2")
    mkdir -p "${roots[@]}"
    echo seed,seat,policy,offset >"$out/$bank.csv"
    for seed in "${seeds[@]}"; do
        seat=$((1 + seed % 2))
        echo "$seed,$seat,safePlots,0" >>"$out/$bank.csv"
        for tag in rngsafePlots00 rngraidBalance00; do
            python3 -IB tools/classic_ai/local_duel.py "${roots[seat-1]}/$tag/$seed" \
                --exe "$sim" --seed "$seed" --seconds 9000 "${flags[@]}" \
                --candidate-seat "$seat" --candidate "$a/$tag"
        done
    done
    python3 -IB "$p/raid_metal_supply.py" "${roots[@]}" "$out/$bank.csv" --observer raidBalance \
        --trips "$out/$bank-trips.csv" --visits "$out/$bank-visits.csv"
done
```

The published tables concatenate Low then High. The
[observer check](../../tools/classic_ai/pilots/recovery/raid_engines.py)
requires identical simulation checks and every original log line
after removing just the two new observations. All 17 pairs passed.
Use the full duration of each game. An earlier paired cutoff used
for tower experiments omitted one late raid and shortened some
follow-up windows. These tables supersede those preliminary counts.
