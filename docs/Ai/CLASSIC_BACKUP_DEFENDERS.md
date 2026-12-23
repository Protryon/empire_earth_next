# Backup defenders when the army cannot train its first choice

[Earlier trials](CLASSIC_ALTERNATIVE_TROOPS.md) found a Barracks
that could afford Phalanxes while the player saved gold. Buying a
different defender also turned one timeout into a defeat. We
revisited the choice with the newer Classic and fresh positions
where the player had very few soldiers.

## What an alternative costs

Every 15 game seconds from Copper, [the trial](../../tools/classic_ai/pilots/recovery/spareblade.patch)
checks ordinary land games with job-based hiring, room for troops,
at least 12 workers, fewer than 12 soldiers and an enemy threat
stronger than the standing army. It skips busy script steps and
requires zero paid military training.

If the army has ordinary land requests, check each one for an
available producer, a usable technology and the normal spending
limits. If no request qualifies, try the latest available classes
of each military kind. Ask for **one** affordable land soldier at
the lowest total price, leaving enough food for one citizen.
A tie goes to the first class in name order. Production can still
decline the request. This uses the existing budget, including
its rules for releasing the reserve if a mine closes.

The [observer](../../tools/classic_ai/pilots/recovery/forcewatch.patch)
recorded the available classes. The [reader](../../tools/classic_ai/pilots/recovery/force_supply.py)
compares simulation samples to the saved control and checks for an
accepted order of the same class within two seconds after a request.
Those receipts establish that someone paid for that class. They
do not establish that a soldier reached the front. The exposed
count uses half-minute samples from Copper with an enemy threat
and no land soldiers.

## Short comparisons

We started from Prehistoric and replayed from the verified checkpoint
at minute 45 or 60. Each result uses the earlier common cutoff of its
pair. Deaths count land citizens killed by the other player. Exchange
is enemy military losses less our own in unit replacement costs.

| Saved positions | Citizen deaths | Workers | Soldiers | Soldiers lost | Deposits | Enemy deposits | Exchange |
|---|---:|---:|---:|---:|---:|---:|---:|
| [First three, minute 45](results/classic_pressure_thinteam.csv) | −220 | +60 | +50 | +163 | +38,568 | +10,679 | −11,195 |
| [Four more, minute 60](results/classic_pressure_bladealt.csv) | 0 | 0 | +1 | 0 | 0 | 0 | 0 |
| [Next four, minute 60](results/classic_pressure_seenback.csv) | +77 | +32 | +16 | +6 | +12,908 | −3,596 | −510 |

On 1061 two Simple Bowmen and three Phalanxes were followed by
128 fewer citizen deaths and a Bronze advance. On 1071 three
Horsemen were followed by 94 fewer deaths. On 1058 the first order
was a single Simple Bowman. Classic deposited 19,604 more but lost
114 extra soldiers. The benefit to citizens was concentrated in two
towns. See the [four original observations](results/classic_pressure_thinoptions.csv),
[matched opportunities](results/classic_pressure_thinwatch.csv) and
[accepted orders](results/classic_pressure_thinorders.csv).

The [second set](results/classic_pressure_bladewatch.csv) had very little
opportunity. Only one [Javelin order](results/classic_pressure_bladeorders.csv)
went through, near minute 148. In the [third set](results/classic_pressure_seenwatch.csv),
1096 and 1104 both tried Simple Bowmen. The [three orders on 1096](results/classic_pressure_seenorders.csv)
went with 36 fewer deaths and two more epochs. Four on 1104 went
with 112 more deaths and no Bronze advance.

### Two variations

* When the next advance had a full reserve and every requested
  defender required scarce gold, [spend only spare iron](../../tools/classic_ai/pilots/recovery/ironspare.patch)
  from Bronze onward. On 1058 all 31 orders for Phalanxes went
  through. Samples with a threat and no troops fell from 20 to
  four. The town still lost 19 extra citizens and finished with
  17 fewer workers.
* [Allow a standing guard](../../tools/classic_ai/pilots/recovery/sparesix.patch)
  if there are fewer than six troops, even without a stronger
  threat. The [four replays](results/classic_pressure_sixteam.csv)
  included two towns from the first group and one from the second.
  Citizen combat deaths fell by 78, all on 1071 after the other
  changes canceled out. Deposits rose 30,606 and exchange fell
  8,955. [Available choices](results/classic_pressure_sixwatch.csv)
  and [receipts](results/classic_pressure_sixorders.csv) show that all
  ten extra requests were followed by purchases. On 1083 four
  Javelin orders went through without a single sampled threat
  while the army was empty.

## What would a replacement cost in production time?

We also ranked the choices in the observer by the production time
to recover a purchase. For each ingredient, divide the price by
income for that resource. Use the longest of those times. A positive
price with zero income has no finite replacement time. Break ties
by total price, then by class name. These are choices at the
observer's budget check, before the trial's worker and food limits.

Across the 12 observed towns there were 141 checks with an idle
alternative and a threat stronger than the small army. At 118 of
them the town had more than one alternative. Ranking by income
changed just **one** of the 141 choices. On 1071 it favored Bronze
Spear Cavalry over a Javelin. This comparison only ranks individual
replacements. The time to recover a whole army could still be useful
for deciding how many units to commit.

## Sixteen new openings

Both sides used Classic from `53d0f81f6d` in the controls. The
challenger used the one-unit rule in alternating pairs of seats.
We used random civilizations and the same opponent per pair.
All starts were Prehistoric with Low resources. The cutoff was
minute 150 or the last common sample. Every control passed its
minute-60 save and reload check.

| [Results](results/classic_pressure_shadealt.csv) | Control | Backup |
|---|---:|---:|
| Wins / defeats / timeouts | 2 / 0 / 14 | 2 / 0 / 14 |
| Reached Bronze / Dark / Middle | 16 / 15 / 9 | 16 / 15 / 10 |
| Threat and zero troops, observations | 142 | 141 |
| Citizens killed in combat | 641 | 661 |
| Workers | 1,965 | 1,962 |
| Soldiers | 605 | 524 |
| Soldiers lost | 3,039 | 3,068 |
| Opposing soldiers | 823 | 667 |
| Deposits | 1,715,714 | 1,713,683 |
| Opponent deposits | 1,677,559 | 1,676,482 |
| Military exchange | +995 | −590 |

Eight games changed. All [32 requests](results/classic_pressure_shadeorders.csv)
had a matching accepted order within two seconds. The first
difference in each game followed a request, with the earliest
in minute 82. Seed 1118 reached Middle after four orders and lost
four fewer citizens. On 1107 a pair of Composite Bows was followed
by 27 extra citizen deaths. The opponent also finished with fewer
soldiers in six of the eight changed games. See the
[spending records](results/classic_pressure_shadealt_spend.csv).

**Keep the rule experimental.** It bought units reliably. It did
little for the gaps in home defense across the new towns, and
neither the civilian losses nor military exchange improved.
A better test would check where the new soldiers went, how long
it took to reach danger and whether they could stop the attacking
unit class before funding additional replacements.

## Reproduction

Use the [militia controls](CLASSIC_MILITIA_COUNTS.md#reproduction),
[minute-45](CLASSIC_ARMY_PRICES.md#reproduction) and
[minute-60](CLASSIC_TOWER_ASSAULTS.md#reproduction) replay
functions, and the [tower crew](CLASSIC_TOWER_CREWS.md#reproduction)
setup for `canopy`, `field_score` and `sea_score`. Build
the overlays from this revision. The scripts ending in `watch`
must match the unchanged player's simulation samples.

```bash
set -eo pipefail
export EE_AI_EXP=deposits,spending
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
group_base 87e1cd9885
four=('1058 1 149' '1061 1 149' '1064 1 149' '1071 1 149')
branch45 "$work/steel" thinarms campwatch "${four[@]}"
branch45 "$work/steel" thinteam spareguard "${four[0]}" "${four[1]}" "${four[3]}"
branch45 "$work/steel" thinteam ironspare "${four[0]}"
branch45 "$work/steel" thinteam sparesix "${four[0]}" "${four[2]}" "${four[3]}"
group_base 258c8fd9c8
branch60 "$work/blades" blunts 'bladealtwatch bladealt' '1075 2 149' '1078 2 149' '1081 1 149' '1083 2 149'
branch60 "$work/blades" blunts bladesix '1083 2 149'
group_base e3ad66656c
branch60 "$work/canopy" seenarmy 'seensparewatch seenspare' '1093 1 149' '1095 2 149' '1096 1 149' '1104 1 147'
field_score bladealt blunts bladealt 1075 1078 1081 1083
field_score seenback seenarmy seenspare 1093 1095 1096 1104
trials=()
for n in 1058 1061 1071; do trials+=(--trial spareguard "$work/thinteam/spareguard/$n"); done
trials+=(--trial ironspare "$work/thinteam/ironspare/1058")
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${trials[@]}" >"$work/thinteam.csv"
trials=()
for n in 1058 1064 1071; do trials+=(--trial sparesix "$work/thinteam/sparesix/$n"); done
trials+=(--trial bladesix "$work/blunts/bladesix/1083")
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${trials[@]}" >"$work/sixteam.csv"
args=()
for n in 1058 1061 1064 1071; do args+=(--group "$work/thinarms/campwatch/$n"); done
python3 -I "$p/force_supply.py" "${args[@]}" >"$work/thinoptions.csv"
audit() {
    local label=$1
    shift
    python3 -I "$p/force_supply.py" "$@" --orders "$work/${label}orders.csv" >"$work/${label}watch.csv"
}
args=()
for n in 1058 1061 1071; do
    args+=(--group "$work/thinarms/campwatch/$n" "$work/thinteam/spareguard/$n")
    if [[ $n == 1058 ]]; then args+=("$work/thinteam/ironspare/1058"); fi
done
audit thin "${args[@]}"
args=()
for n in 1075 1078 1081 1083; do args+=(--group "$work/blunts/"{bladealtwatch,bladealt}/"$n"); done
audit blade "${args[@]}"
args=()
for n in 1058 1064 1071; do args+=(--group "$work/thinarms/campwatch/$n" "$work/thinteam/sparesix/$n"); done
audit six "${args[@]}" --group "$work/blunts/"{bladealtwatch,bladesix}/1083
args=()
for n in 1093 1095 1096 1104; do args+=(--group "$work/seenarmy/"{seensparewatch,seenspare}/"$n"); done
audit seen "${args[@]}"
group_base 53d0f81f6d
shade=$work/shade
for n in {1105..1120}; do
    seat=$((1+(n%4)/2))
    play_pressure "$shade" selfplan "$n" "$seat" 9000 3600000
    play_pressure "$shade" shadealt "$n" "$seat" 9000
done
sea_score shadealt shadealt "$shade/selfplan" "$shade/shadealt" army "" {1105..1120}
python3 -I "$p/force_supply.py" --games "$work/shadealt.csv" "$shade/selfplan" "$shade/shadealt" >"$work/shadeorders.csv"
for name in thin{options,team,watch,orders} blade{alt,watch,orders} six{team,watch,orders} \
        seen{back,watch,orders} shadealt{,_spend} shadeorders; do
    cmp "$work/$name.csv" "docs/Ai/results/classic_pressure_$name.csv"
done
python3 -I "$p/force_supply_tests.py"
```
