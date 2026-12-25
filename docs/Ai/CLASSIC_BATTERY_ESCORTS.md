# Why an army left with twelve siege weapons and no escort

Classic planned a force of 39. The first available Catapult could
satisfy the preference check on successive picks, although a unit
can fill only one slot. That produced a list with **26 Catapult
requests, seven Barbarians and six Prophets**. The army had five
places to train Barbarians but could not pay for one at the first
check. A minute later it had three Catapults and still no escort.
At 322 seconds it reached the threshold of twelve troops and
cancelled its 27 outstanding requests. All twelve troops were guns.

That is group 44 on 1844, seat one, zero extra draws, in the
[distant support test](CLASSIC_ESCORT_REACH.md). The Catapults
upgraded to Trebuchets on the march. [Ten died to towers and two
to horsemen](results/classic_reach_original_guns.csv). The original
withdrawal helped the first gun. The next army lost twelve guns for
a different reason.

## Follow the requests through departure

The [479 class observations](results/classic_battery_slots.csv)
record current members, unfilled slots, free soldiers and outstanding
orders by class. The affordability check covers one unit. Other groups
can request the same class. A soldier available at planning time may
have a different assignment by the time production catches up.
The four extra traces preserved 42,176 simulation checks and 283,512
events after removing just the new observations.

| Map and seat | Extra draws | Group | First request of interest | Released | Actual composition |
| --- | ---: | ---: | --- | ---: | --- |
| 1844 P1, distant | 0 | 44 | 26 Catapults | 322 s | 12 Catapults |
| 1844 P1 | 10 | 27 | 37 Catapults | 600 s | 10 Catapults |
| 1843 P2 | 1 | 29 | 49 Catapults | 330 s | 5 Catapults and 7 Vikings |
| 1843 P1 | 5 | 56 | 13 guns across two classes | 186 s | 3 guns, 3 Knights and 6 Royal Cuirassiers |

Group 27 had 44 free Horsemen at its first check and five a minute
later. It waited for the deadline. At departure 25 Cataphracts
were free. Group 44 had no such reserve. On both maps the AI had
enough population space to produce more troops.

## What changed when we intervened?

Each row reports paired games from Prehistoric. Distant means the
reference already used `wideStep`. Otherwise the reference is
`livegun`. Count changes in orders over pairs run. Towers destroyed
and our guns lost are absolute totals. The other columns are changes
at the last shared sample. Use the same land citizen losses, replacement
values and delivery measure as in the [escort comparison](CLASSIC_ESCORT_COVER.md).
The same fights appear in multiple tests.

| Orders | Changed | Towers | Guns lost | Our citizens lost | Their citizens lost | Army | Exchange | Lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Take spare fighters](results/classic_battery_free.csv) | 2/3 | 24 → 15 | 20 → 16 | +9 | −241 | +38 | −3,860 | −26,592 |
| [Add affordable requests](results/classic_battery_supplement.csv) | 2/3 | 24 → 15 | 20 → 16 | +9 | −241 | +38 | −3,860 | −26,592 |
| [Add affordable requests, distant](results/classic_battery_supplement_distant.csv) | 1/1 | 8 → 12 | 13 → 3 | −1 | +51 | +9 | +5,230 | +8,436 |
| [Recruit on departure](results/classic_battery_late.csv) | 1/1 | 16 → 13 | 11 → 8 | 0 | −38 | −15 | +665 | −3,732 |
| [Buy when reserves are thin](results/classic_battery_sponsor.csv) | 1/4 | 20 → 20 | 16 → 16 | 0 | 0 | −11 | −390 | −207 |
| [Wait before buying](results/classic_battery_wait.csv) | 1/3 | 24 → 18 | 20 → 22 | +2 | −163 | −21 | +565 | −16,372 |
| [Wait before buying, distant](results/classic_battery_wait_distant.csv) | 1/1 | 8 → 7 | 13 → 10 | −1 | −28 | +5 | +1,670 | −1,842 |
| [Let guns work alone](results/classic_battery_alone.csv) | 2/3 | 24 → 18 | 20 → 23 | −5 | −108 | −29 | −335 | −10,535 |
| [Let guns work alone, distant](results/classic_battery_alone_distant.csv) | 1/1 | 8 → 13 | 13 → 5 | 0 | +50 | −1 | +2,760 | +5,613 |
| [Count each spare once](results/classic_battery_distinct.csv) | 2/3 | 24 → 22 | 20 → 11 | +7 | −169 | −45 | −5,365 | −15,073 |
| [Count each spare once, distant](results/classic_battery_distinct_distant.csv) | 1/1 | 8 → 10 | 13 → 5 | −1 | −33 | −5 | −570 | −2,000 |

The most useful observation came from the difference between two
ways of buying escorts. In group 44 we substituted eight affordable
Pilum requests when the plan was created. Six guns and six escorts
made the first attack on a gate. The army reached twelve members
in 194 seconds. Only [one gun from this group](results/classic_battery_supplement_distant_guns.csv)
died. Waiting a minute before making the substitution bought only
three Pilum. [Nine guns in the group died](results/classic_battery_wait_distant_guns.csv).
The price check had changed by the time the shortage became visible.

* **Spare soldiers.** Replace surplus gun requests with up to twelve
  available fighters. Leave six free at home. Both variants on the
  three ordinary starts took the same available fighters. On 1844
  with ten extra draws, taking twelve Horsemen at planning time lost
  ten tower kills. Instead waiting until the attack was entirely
  guns and ready to leave made the first engagement ten guns and
  twelve escorts. This saved [three guns across the side](results/classic_battery_late_guns.csv)
  and still cost three tower kills.
* **Gun orders without escorts.** Let at least two guns outranging a
  visible tower bombard it even without the usual three escorts. Keep
  the minimum party size of four and the check for a defending army.
  This saved [eight of group 44's guns](results/classic_battery_alone_distant_guns.csv)
  against its control. On group 27's map all
  [ten of its guns died](results/classic_battery_alone_guns.csv).
* **Count the physical units.** Repeat the [earlier selection change](CLASSIC_SIEGE_ORDERS.md)
  that consumes the preference for each available gun once, then
  uses weighted choices and a limit on siege picks. The three large
  requests fell from 26, 37 and 49 guns to 11, 10 and 9 counter picks
  for guns. Across the three changed games the army lost 17 fewer
  guns. At the same time it finished with 50 fewer troops and killed
  202 fewer enemy citizens. The change can also consume extra random
  draws. The later losses cannot be attributed to the exact mix
  alone.

The immediate priority is getting the right mix to the attack while
keeping enough fighters for home and for subsequent raids. Group 44
is one example where the early purchase helped. Its result is not
an estimate of how often Classic should buy escorts.

## Does the purchase still happen with close cover?

The [sponsored purchase](results/classic_battery_standoff.csv)
on top of the close withdrawal policy changed **zero of 16 games**,
one start per map. Both sides finished with 65 towers taken and 14
guns lost across the games. The [gun records](results/classic_battery_standoff_guns.csv)
can still help explain losses. This sample tells us nothing about
effectiveness once the rule fires. It puts a limit on how often the
one successful example is likely to matter.

## Repeat the observations

Start with the development arms in [escort reach](CLASSIC_ESCORT_REACH.md#reproduce-the-comparisons).
Keep every seat, map and roll separate. All new overlays are patches in
`tools/classic_ai/pilots/recovery/escort_trials` unless otherwise
specified. Apply them from the AI directory.

* Copy `livegun` to `traceFill` and `wideStep` to `gunFill`. Add
  the original `army.lua` with `traceFill.patch` in each. The
  [slot checks](results/classic_battery_slots.csv) require the
  observer to preserve the reference game's checks and events.
* Add `joinGuns` to the original army script for the free fighters
  trial. Add `supportGun` on top for affordable orders, then
  `trainGuns` to restrict the new orders to the scarce escort case.
  Use that last script in the `paidLine` copy of `standoff`.
  `lastCall` and `quickWing` each start from the original army
  script. The distinct unit trial uses `../roll-gunmix.patch`
  instead. For the solo gun test use `massBattery` on the starting
  siege script.
* Copy the same army files onto `wideStep` for `supportGunWide`,
  `wingWide` and `countWide`. For `massWide` apply `massBattery`
  to the `wideStep` siege script. Use the corresponding game table's
  `policy` column to identify each arm.

With `root` and `out` as in the reach comparison, extract group
identifiers for the observer. For example, score the final purchase
trial against the close cover reference as follows.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
awk -F, 'BEGIN{print "seed,seat,offset,group,policy"}
    NR>1 {s=$1","$2","$3","$8","$4; if(!seen[s]++) print s}' \
    docs/Ai/results/classic_battery_slots.csv >"$out/requests.csv"
python3 -IB "$p"/copper_slots.py "$root"/rng_buy{1,2} "$out/requests.csv" "$out/slots.csv"
awk -F, 'BEGIN{print "seed,seat,offset"} NR%2==0 {print $1","$2","$4}' \
    docs/Ai/results/classic_battery_standoff.csv >"$out/cases.csv"
python3 -IB "$p"/copper_counterfire.py "$root"/rng_buy{1,2} "$out"/{cases,paid}.csv \
    --baseline standoff --trial paidLine --modules army.lua
python3 -IB "$p"/copper_gun_positions.py "$out/paid.csv" "$root"/rng_buy{1,2} "$out/guns.csv"
```
