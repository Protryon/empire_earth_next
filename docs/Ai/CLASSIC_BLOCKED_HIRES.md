# Getting new citizens out of a blocked town

## Check on unselected maps

Run Classic against itself from Prehistoric on fresh seeds
59301–59324. Freeze `973d991d80` against `d07deaa3c7` with the
ordinary permissions in both seats. Play one unchanged mirror
and change each seat separately. Use the same PGO simulator,
start files and 300 minute cap as the [range queue test](CLASSIC_RANGE_QUEUES.md).

* At the earlier of minute 105 and each pair's common end, count
  workers receiving at least twenty accepted gather or garrison
  orders before their first delivery. Include those never delivering.
  Report the number of such workers, assignments to them before
  delivery, their worst individual count and how many never deliver.
  Include every seat, even when the rule never fires.
* Find the first rally or exit order. Check the previous commands,
  compare credited resources for the worker already present, then
  check all workers to catch a transfer of the problem. Track the
  number of metal miners and the total metal actually deposited.
* At the common end, compare resources used, army, both measures
  of military exchange, civilian deaths and outcomes at 150, 210
  and 300 minutes. Show map means and medians, with both seats
  counted together. Large late swings merit inspection even when
  they trace to a single order.

Repeated orders are a screen. Short jobs, recalls, worker deaths
and garrison entries can all interrupt a productive trip. The
specific failure here requires the extra position and terrain checks.
