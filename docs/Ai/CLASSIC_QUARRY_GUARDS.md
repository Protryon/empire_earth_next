# Which mines need another tower?

**Keep the first tower over a worked metal claim.** Protecting quarries
also looks useful. The placement trial moved protection away from metal
too often to settle whether it should share the same priority. A policy
for funding additional defenses needs to protect metal income and leave
enough stone for the next age.

## Repeating the Game 7 ideas

The [paired seats](results/classic_pace_quarry_tests.csv) compare each
variant with the [worked metal placement](CLASSIC_OUTPOST_TOWERS.md)
against the same opponent on the same map. Use the 54501–54508 opening
tests first. Repeat the two quarry crew variants on 54509–54516. Stop at
minute 120 or the earlier end. Keep the alternation between seats, the
Prehistoric start and the paid upgrades of the opening trial. These runs
predate the later Fortress prerequisite correction. The map sets overlap
across variants. A change in which game ends first can change the common
endpoint and even the reference totals.

Each cell gives the **mean / median** of the changes for the tested
seat. Metal is deposited gold and iron. Used is total deposits less
stocks at the common endpoint, differenced against the same starting
stocks. Exchange values losses at unit cost. Adjusted exchange accounts
for production and stored wood. A positive exchange favors the tested
seat. Counts in the second column are seats with a different order.

| Variant | Changed | Metal | Workers | Army | Used | Exchange | Adjusted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Earlier claim | 8/8 | −1,021 / −615 | −17 / −16 | −2 / −15 | −163 / −54 | −2,379 / −3,535 | −2,669 / −2,999 |
| Quarry crew | 16/16 | −1,247 / −1,156 | −23 / −17 | −4 / +7.5 | −3,272 / −4,630 | −1,777 / −1,988 | −2,906 / −3,276 |
| Both | 16/16 | +429 / +63 | −6 / 0 | +1 / +7.5 | +1,163 / +3,060 | −1,557 / −1,068 | −1,198 / −79 |
| Include quarries | 7/8 | −1,219 / −450 | +2 / −1.5 | +12 / +9.5 | +960 / +337 | +2,146 / +1,010 | +3,087 / +2,107 |
| Quarries after metal | 6/8 | −1,053 / −305 | −3 / −1.5 | +4 / +3.5 | +1,081 / +408 | −1,164 / −525 | −933 / −421 |

* **Earlier claim** (`early`) waited for two towers. In Stone it
  allowed the third and fourth to protect an active ore site within 30
  tiles, even before workers and a drop were present. There were 32
  accepted outpost foundations against 25 and 201 recorded hits against
  65. Metal worker deaths still went from 78 to 130. A busy tower alone
  does not establish control.
* **Quarry crew** (`quarry`) tried to keep a full crew when stocks
  could not fund two towers. It used unassigned workers and wood jobs
  above eight. The first eight gained a median 540 metal and 13.5
  soldiers. On the next eight **all eight** had less metal and fewer
  workers. The median metal shortfall was 2,194. Investigate which jobs
  held the best income before assigning a fixed crew.
* **Both** (`early+quarry`) gained a median 1,621 metal and 4,213
  used on the first eight. The next eight lost 1,363 and 4,755. Six
  of those eight lost metal. On all 16, accepted placements rose from
  53 to 68, towers scoring a hit rose from 16 to 25, and total hits
  fell from 281 to 228. Of 68 with ten minutes to observe, 65 had a
  crew at the order or a subsequent assignment. Metal worker deaths fell
  from 208 to 183. The comparison ended with two wins instead of three
  and every other game still open.
* **Include quarries** (`quarry-post`) let a staffed quarry compete
  equally for an outpost. Towers with hits doubled from 6 to 12. Quarry
  deaths went from 29 to 23 and metal worker deaths from 78 to 106.
* **Quarries after metal** (`last`) repeated the first eight openings
  with metal first in the list of tower sites. Quarry deaths fell from
  29 to 14. Stone income gained only 48 on average and 123 at the
  median. Average gold fell by 776 and iron by 277. Across all jobs
  there were 120 extra citizen deaths, with a median increase of one
  per game. Keep the option for a quarry in danger. A shared queue
  can displace an order protecting another part of town.

Three narrower trials rarely acted. A second guard for a pressured or
forward site with at least two towers' worth of stone (`second`) changed
one seat. Waiving the drop requirement for two incoming miners
(`miners`) changed three. An additional request for an uncovered mine
when the regular requests did not protect it (`outside`) changed one.
Their common medians were zero. Use a scenario with a known exposed
mine before drawing conclusions about a second tower.

### Inspecting the next playtest

The [supply reader](../../tools/classic_ai/supply.py) now includes
`stone_ms`, `stone_omitted` and `stone_open` with the gold and iron
fields. The same `--mines` output shows each deposit's location, assigned
workers and reason for being closed. The playtest log gives at most eight
sites per resource. A missing or truncated report leaves total openings
unknown. The logging change leaves job targets and purchases alone.

On 55101 seat 1 and 55113 seat 2 the reader recovered 417 quarry
reports with 1,645 individual site observations. Through both games
all 21,409 simulation samples and all 34,844 recorded AI commands
matched the runs before the extra reporting.
