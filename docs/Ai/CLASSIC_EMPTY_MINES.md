# Cover an empty mine before asking for its crew

A worked outpost can request a tower. A different problem occurs when a
distant mine fails the guard check. With a full crew already on that
resource elsewhere, Classic cannot send workers to open the site, so
waiting for a settlement and a crew before ordering cover can leave a
known deposit idle indefinitely.

## Default behavior

* In the [land job survey](../../data/ai/classic_lua/resource.lua),
  report a vacant iron or gold patch only when lack of cover is the
  remaining obstacle. The approach and local danger checks still apply.
  The deposit supplies no open jobs while it is unguarded.
* The [existing dispatch rule](../../data/ai/classic_lua/dispatch.lua)
  applies beyond 40 tiles from town, when at least one full crew is
  already assigned to that mineral. A working tower in range or two
  healthy soldiers on station can open the site.
* From Bronze in Standard land play with a Prehistoric start,
  [purchasing](../../data/ai/classic_lua/purchasing.lua) prefers the
  scarcer metal below 1,500 in store, breaking ties by distance. Try
  one tower on an otherwise idle building pass. Require room for
  two at the normal price, no pending or unfinished guard tower,
  no alarm at home and a builder who can approach the site.
* Face away from town to leave room for the drop. Skip a site with
  a nearby tower, a paused objective or newly assigned miners.
  Do not retain an order for a failed attempt. When the tower can
  defend the mine the normal staffing and settlement orders apply.

The limit of 1,500 is a policy choice. It avoids distant construction
for a metal already in abundance. It still allows a town with a shortage
of one metal to protect other deposits when the first one is inaccessible.

## Registered comparison on 55901–55924

An exploratory pilot of `3703f1c821` on eight seats selected for
vacancies changed five games. Six of eight orders were followed by
reports of at least three assigned miners on the patch. The pilot
used the original tower IDs and could miss losses after an upgrade.

Test `dcbaf5c0b1` against `f9a9fc2764` on new maps with tower
replacement and completion events in both versions. Record a mirror
and both changes of seat from Prehistoric to minute 300. Check the
first command difference against the first order and foundation
number. Use the first such deposit in each seat as the primary
local comparison. Follow each side at the same site and time until
the common cutoff. At 5, 10, 20, 40 and 80 minutes use only pairs
with a complete window.

Measure reports with at least three workers, settlement orders, the
builder's survival, deaths within eight tiles, hits, enemy crews,
metal delivered to the town and the effect on other tower spending.
Keep reported assignments distinct from delivered loads. Separate a
short follow-up or a lost foundation from failure to staff a finished
site. Also check for repeat orders and how well guard coverage survives
an age change.

Use the last common sample per seat to compare workers, army,
deliveries, resources used, citizen deaths, raw military exchange and
exchange adjusted for income after allowing for stock growth. Average
both seat changes per map. Report means, medians and changes when each
extreme is left out. Include unchanged seats. Count finishes at 150,
210 and 300 minutes.

## What happened

Keep this as a way to open territory when the town can afford it.
[All 12 first differences](results/classic_pace_empty_gates.csv)
were the intended tower order. The other 36 seats never changed.
Eleven of the 12 were already wins for the earlier policy and one was
undecided. [Every seat](results/classic_pace_empty_games.csv) kept its
final result. At 300 minutes the new policy had 17 wins, 17 losses
and 14 open games. [Earlier finishes](results/classic_pace_empty_outcomes.csv)
moved one map down at 150 and one up at 210. This test gives us no
reason to count on the rule to save a losing town.

### Local results

[Twenty-one orders](results/classic_pace_empty_access.csv) went to
20 patches. Seventeen towers finished by the common sample. The other
four had under three minutes of observation each. Median completion
time for those that finished was 2.9 minutes. Six towers landed
164 hits, including 77 after an upgrade. One fell, at mine 105 on
55911. Its replacement lost the original builder but finished.
Only one of the 21 builders died after the order within the window.
The [complete order history](results/classic_pace_empty_orders.csv)
shows 207 first towers on worked outposts in each version, second
towers 35 to 36 and regular placements 705 to 704. The rule increased
overall spending on towers.

Sixteen distinct patches had a subsequent report of three assigned
workers or more. Thirteen orders had a subsequent settlement order
at that patch. The replacement on 55911 shares credit with the first
order for one site. On 55922 a gold mine stayed empty despite the
completed tower. Enemies were reported on 26 of the next 27 surveys.

For each seat, follow only the **first** new tower site. Use the
[same map, player, coordinates and time](results/classic_pace_empty_reports.csv)
in the prior game. The 300 row means through the last common sample,
which can be less than a minute after the order. The shorter windows
require all the minutes shown. No pair had 80 minutes of follow-up.

| Minutes after order | Sites | Own credited metal, before → after | Enemy credited metal, before → after | Nearby citizen deaths, before → after |
| --- | ---: | ---: | ---: | ---: |
| 5 | 8 | 94 → 90 | 76 → 0 | 0 → 0 |
| 10 | 6 | 114 → 763 | 76 → 0 | 0 → 0 |
| 20 | 4 | 0 → 2,375 | 535 → 0 | 0 → 1 |
| 40 | 2 | 0 → 4,204 | 2,207 → 0 | 0 → 2 |
| Through common sample | 12 | 594 → 8,199 | 3,670 → 0 | 0 → 20 |

[Delivery matching](results/classic_pace_empty_deliveries.csv) uses
[worker orders and deposits](../../tools/classic_ai/mine_deliveries.py).
The log lacks a source patch on deposits. Excluding the first load
after each assignment to reduce the effect of earlier cargo, own
metal rose from 383 to 7,191 and enemy metal fell from 2,881 to zero.
Seven sites yielded deliveries. Reports of at least three assigned
workers rose from 52 to 319 in 432 samples. Enemy reports with at
least three fell from 96 to zero.

The opponent's drop is concentrated on **55908 seat two**. Here the AI
delivered 2,741 metal on a patch that previously yielded 3,594 to
the enemy. Twelve citizens died nearby, including 11 miners. Another
seven miners died by the first mine on 55912. Across entire towns
[miner deaths](results/classic_pace_empty_losses.csv) rose by 12
while total land citizen deaths fell by 60. That overall drop comes
mainly from 55908. It would be a mistake to assume a new tower makes
the route safe for the next crew.

### Town results

Average both [seat changes](results/classic_pace_empty_effects.csv)
on each map. The last two columns omit the map with the largest
and smallest change respectively for each measure.

| Change per map | Mean | Median | Without best | Without worst |
| --- | ---: | ---: | ---: | ---: |
| Gold and iron delivered | +235.7 | 0 | +151.9 | +246.8 |
| Net resources used | +988.9 | +23.8 | +633.3 | +1,031.9 |
| Workers | +2.1 | 0 | +1.2 | +2.2 |
| Army | −1.0 | 0 | −1.4 | −0.1 |
| Military exchange | −201.7 | 0 | −214.3 | −123.4 |
| Income-adjusted exchange after stock growth | +252.4 | 0 | −0.1 | +309.4 |

See the [full comparison](results/classic_pace_empty_summary.csv),
[original pilot](results/classic_pace_empty_pilot.csv) and
[pilot staffing](results/classic_pace_empty_pilot_access.csv).
The measured trade is more metal and spending with weaker raw
military exchange. Net resources used includes construction.
The income-adjusted improvement depends on the strongest map.
The comparison predates the separate
[surplus wood limit](CLASSIC_SURPLUS_WOOD.md).
