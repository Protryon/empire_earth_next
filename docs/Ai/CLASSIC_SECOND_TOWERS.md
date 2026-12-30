# Another tower at a worked metal mine

## What changes

Keep the [first tower](CLASSIC_OUTPOST_TOWERS.md) at a settled, active
gold or iron deposit. Once an ordinary tower request has no location,
look for a mine covered by exactly one tower. The regular search still
gets the first chance to serve another mine, an assigned crew, a gate,
the town or a granary. A request can run out of search budget. A later
attempt might have found a site.

Use the Standard land economy with a Prehistoric start. Require Copper
or later and stone on hand for two towers. Pay for one from the
existing request. Keep the safety, travel and placement checks. Choose
a worked patch at least ten tiles from town with a nearby drop. Require
one of the following before doubling up.

* At least two citizen deaths in the army's current count for that
  nine by nine tile region. The count uses the last hit and resets
  after the army's response threshold.
* At least sixteen tiles from home and a squared distance to the
  nearest known rival town no more than three quarters of the squared
  distance between the two towns. A known town may itself be an outpost.

Try eight positions around the mine, starting toward the likely approach.
Allow the two towers closer together than the usual spacing. Count
foundations with range toward coverage, so there is no need to wait
for a second tower to fire before choosing another site.

## Test specified before 55501–55524

Compare `c5aa7b9c91` with `925fb8e73b` from Prehistoric. Run one
reference mirror and change each seat separately on each new map.
Inspect the first changed command against the first paid order with
`covered=1`. Check whether the new towers get to fire. At the first
reinforced mine in each changed seat, compare crew assignments and
worker deaths within eight tiles against the same place and time in the
reference. Report ten, twenty and forty minutes where observed and the
full remaining common interval. Check losses at other mines, changes of
crew, deliveries and stone use as well.

Count wins and unfinished games at minutes 150, 210 and 300. Compare
through each pair's common sample, including seats with no intervention.
Average seat changes within each map, then show both means and medians,
sensitivity to the best and worst map and the number of maps going each
way. Check surviving workers and army, losses by job, military exchange
at unit cost and adjusted for production less stored wood, food and metal
deliveries and deliveries less the change in stock. Positive local results
still matter if a subsequent engagement costs the town the match.
