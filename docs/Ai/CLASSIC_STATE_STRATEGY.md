# What still depends on a clock in Classic?

Start at [town readiness](CLASSIC_TOWN_READINESS.md), release
`8597944240`. Standard Prehistoric land starts with the Spearman plan
already choose every advance from the town, price, income and rivals.
A failed search for a prerequisite can try again. That leaves other
strategic decisions on schedules, including orders for an army.

## Rule for this work

A town with the same troops, jobs, danger, commitments, map knowledge,
income and opponents should make the same readiness decision whether
it is minute 20 or minute 80. Check both times in tests. Include cases
where improving or losing a specific piece of that state must reverse
the decision. The strategy layer decides where and when to commit.
[Purchasing](../../data/ai/classic_lua/purchasing.lua) prices competing
orders once. The army and worker routines execute them.

Keep observation and work intervals for expensive scans. Preserve the
age of an observation, measured delivery rate, training completion,
a running fight and time without progress. A lost route needs a way
out. Review a timeout that sends a weak group into battle or resumes
an unsafe mission solely because it expired. A retry should require
a valid objective and resources. An unchanged town must never
accumulate new identical orders on each check.

## Inventory before the experiments

| Decision | Current dependency | State to use |
| --- | --- | --- |
| [Regular attacks](../../data/ai/classic_lua/strategy.lua) | Initial delay and random frequency, both scaled by difficulty. The next date affects worker eligibility too. | Home defense, current formation, field strength, existing pool and target. Check whether an order actually formed a group. |
| [Land raids and pushes](../../data/ai/classic_lua/strategy.lua) | First departure at 20 or 30 minutes. Return waits of one or three minutes. A returned escort affects the reserve for ten minutes. | Replacements, healthy troops at home, safe target and a change at an objective after withdrawal. |
| [Assembling a column](../../data/ai/classic_lua/army.lua) | Release after three minutes with twelve troops. Drop missing requests at ten. Rally and battery waits. | Actual distinct units, known defenses, paid artillery, ability to finish recruiting and whether the group can leave home. |
| [Resource expansion](../../data/ai/classic_lua/resource.lua) | An interval opens the next inactive center, on top of explicit food and ore requests. | Known accessible deposits, protective cover and the resource the town can use. |
| [Home scout](../../data/ai/classic_lua/spears.lua) | Open iron search at 2½ minutes, switch at eight, stop at fifteen. Extra food search after a three-minute stall. | Forage crews, a known mine, unmet jobs, hunting alternatives and a safe walk. |
| [Priority selection](../../data/ai/classic_lua/purchasing.lua) | Periodic lottery with a limited number of managers and a minute after damage. Timed holds on granary wood and upgrades. | Make urgent jobs eligible on their merits, separate opportunity costs from work limits and release reservations on changed needs. |
| [Reinforcement](../../data/ai/classic_lua/army.lua) | Random allied aid, a last-stand check linked to initial attack delay and periodic fleet strength checks. | Allied request, spare troops, condition of home, losses and observed opposing fleet. |
| [Landings](../../data/ai/classic_lua/sea.lua) and [ferries](../../data/ai/classic_lua/ferry.lua) | Start date, retry gaps and island expansion timer. | Viable transport, destination, route, escort, need for a colony and surplus crew. |
| Other starting ages and modes | Personality schedule for advancement. | Validate separately with their actual openings, particularly land starts in later ages, island games, nomads, planets and Deathmatch. Preserve explicit scenario settings. |

## Baseline observations

[Changed seats on 54501–54524](results/classic_pace_clocks.csv)
use the tested Income rule at `11ba718e26`. Each game supplies one
Classic player. These are diagnostics for selecting experiments.
Evaluate a new rule against a control built from the current release.

* Median arrival was 19.69 minutes for Stone and 47.05 for Copper.
  Median first ordinary land formation order was 54.55. The
  `army.release` record counts cancelled unfilled slots. It misses
  groups that filled normally. Check `army.task` for a departure.
* 34 raid and 456 push reports were waiting on the initial clock
  after Stone. Another 882 raid and 171 push reports waited after
  those dates. While waiting, 735 raid and 157 push reports had
  sufficient land numbers at the last sample and zero reported
  threat. This uses ten in Stone for a small raid, sixteen for a
  normal raid and 25 for a push. The log repeats long waits.
  These figures include troops that may be away, wounded or already
  committed. They cannot count missed attacks.
* Of 323 worker scouting orders, 248 came before 2½ minutes, the
  remaining 75 before minute eight. The late food branch issued none.
* Of 15,767 reports for each metal in Copper and later, 721 iron
  reports and 852 gold reports had an inactive site. None also had
  an unfilled target with no visible open site. The target itself
  depends on active capacity and the log describes at most eight
  sites per resource. Measure actual deliveries and staffing too.

## First comparisons

Use eight alternating seats on 54501–54508 for 120 minutes,
balanced Low and High. Repeat close changes on 54509–54516. Keep
the other seat fixed at the gun upgrade control used in the original
study. Change one policy at a time against `8597944240`. Check the
first different command, released groups and paid purchases. Compare
state at a shared point and count a weak force sent into towers even
if it happened to win later. Test promising policies on fresh maps
with the [normal protocol](CLASSIC_ROLL_PROTOCOL.md). Separate the
value of removing a scheduling dependency from any claim of an
improved win rate.
