# Cover an empty mine before asking for its crew

A worked outpost can request a tower. A different problem occurs when a
distant mine fails the guard check. With a full crew already on that
resource elsewhere, Classic cannot send workers to open the site, so
waiting for a settlement and a crew before ordering cover can leave a
known deposit idle indefinitely.

## Proposed behavior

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

The limit of 1,500 is a trial setting. It avoids distant construction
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
