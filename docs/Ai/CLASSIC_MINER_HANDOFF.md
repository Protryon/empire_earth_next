# Should a miner stay until the next job is ready?

Keep both proposed changes off. They prevented hundreds of stop
orders and helped the first workers affected. The extra metal
did not last and the towns struggled to replace lost food.
Neither change removed the need to defend the fishing boats.

## Test the handoff before changing the labor target

Use the 12 starts from [covered mines](CLASSIC_GUARDED_METAL.md)
with their first logged mine rule, before the balance check
during home alarms. Keep the original seat and opponent. Start
in Prehistoric. End by minute 135. Each alternative keeps a
surplus miner gathering unless a real vacancy takes that worker
in this review. It uses the order path for [spare
woodcutters](CLASSIC_CUTTER_ORDER.md). No miner gets an extra
job and the desired resource split stays unchanged.

* **Miners first** puts surplus miners among the workers considered
  before the idle list. Test `da8b799051` and `a8ab545453`.
* **Idle first** keeps the usual woodcutters at the front, then
  considers idle workers, then surplus miners. Test `b81d156c72`
  and `786e0fd076`.

Count a stop following a gathering order at a known metal site,
up to the common cutoff. The count includes other crews. The
first rule cut these stops from 432 to 29 and the second from
458 to 43. The references differ because the final common
cutoff depends on both games. For a direct check, match the
worker IDs whose stops disappeared on the first changed review.
All 25 had been gathering. Compare the same workers for five
minutes. A worker can later receive another order.

| Deliveries by the same 25 workers | Reference | Miners first | Idle first |
| --- | ---: | ---: | ---: |
| Gold and iron | 57 | 323 | 494 |
| Food | 210 | 195 | 90 |
| Wood | 180 | 150 | 210 |
| All resources including stone | 504 | 687 | 794 |
| Workers who died | 2 | 1 | 1 |

## What changed elsewhere

Measure from the last shared sample before the first decision
to the specified cutoff. Count credits by resource and distinguish
fish from other food by the depositing unit's class. Read enemy
kills of fishing boats from the log. Use the ordinary exclusion
for worker garrison transfers. Values are totals of differences
from each rule's own matched reference. Both 20-minute rows have
11 pairs. The other rows have 12.

| Rule and interval | Metal | Fish | Land food | Boats sunk | All receipts | Raw exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Miners first, five minutes | +622 | −20 | −133 | +10 | +358 | −2,595 |
| Idle first, five minutes | +786 | −80 | −29 | +10 | +577 | −745 |
| Miners first, 20 minutes | −805 | −2,260 | −1,077 | +17 | −2,409 | −6,910 |
| Idle first, 20 minutes | −358 | −2,025 | −264 | +27 | −3,034 | −3,630 |
| Miners first, common ends | −8,048 | +814 | −9,374 | −16 | −19,316 | −20,740 |
| Idle first, common ends | −2,948 | −3,864 | −19,973 | +33 | −29,951 | −25,650 |

The first proposal gained a median 87 metal despite its aggregate
loss. Six gained total receipts and six lost them. Raw military
exchange declined in nine of 12 with a median change of −1,745.
The second lost a median 223 metal and 1,389 in total receipts.
Raw exchange declined in ten with a median change of −1,400.
Income-adjusted exchange declined in eight of 12 in both trials.

At 20 minutes, 60912 and 61107 accounted for 23 of the 27 extra
boats sunk with idle workers first. At the common ends, 60908
alone lost 13,045 food. The crew records contain both the current
target and the workers present, including fishing boats in the food
list. The target itself changes as docks, boats, available jobs and
spending change. A drop in farm work after an attack cannot by
itself identify an error in the earlier miner assignment.

[First changes](results/classic_pace_labor_proof.csv) ·
[Matched workers](results/classic_pace_labor_workers.csv) ·
[Stop counts](results/classic_pace_labor_stops.csv) ·
[Later orders](results/classic_pace_labor_choices.csv) ·
[Jobs each minute](results/classic_pace_labor_demand.csv) ·
[Matched towns](results/classic_pace_labor_towns.csv) ·
[Distributions](results/classic_pace_labor_measures.csv)

## Repeat with the war raft funded

Use 60908, 60912, 61007, 61016, 61104 and 61107. Compare
`7758defdae` with only the idle-first proposal added in
`66adfb6200`. Retain each historical opponent. These six
were chosen for diagnosis, including two heavy fishing losses
and starts with different food results. All have the same
[raft policy](CLASSIC_WAR_RAFT.md) in both arms. Five had a
war raft before Copper. Two used the special payment. All six
matched on early ship payments under that rule and on arrival
at Copper before the first labor decision changed.

At five minutes the seven workers who kept their jobs on the
first affected review delivered 167 total resources instead of
136. One died in each arm. At 20 minutes the six towns together
gained 560 metal and 2,045 land food but lost 860 fish. There were
41 fishing losses against 15. At the common ends the median
changes were −525 metal, −930 fish and −6,874 land food. All
six lost fish and five had more fishing deaths. Raw exchange
improved by 8,630 in total, split three each way. The income-adjusted
change averaged +952, with a median of −2,336. The military
result is worth preserving as a separate observation.

Paying for the first hull did not solve this. On 60912 the same
raft appeared at minute 50.5, Copper arrived at 52.8 and the first
labor difference came at minute 53. The following 20 minutes saw
10 fishing deaths before and 21 after. The next check is where
the ship went after launch.

[Checks](results/classic_pace_labor_coast_proof.csv) ·
[Stone orders](results/classic_pace_labor_coast_payments.csv) ·
[Workers](results/classic_pace_labor_coast_workers.csv) ·
[Stops](results/classic_pace_labor_coast_stops.csv) ·
[Orders](results/classic_pace_labor_coast_choices.csv) ·
[Staffing](results/classic_pace_labor_coast_demand.csv) ·
[Both economies](results/classic_pace_labor_coast_towns.csv) ·
[Distributions](results/classic_pace_labor_coast_measures.csv)
