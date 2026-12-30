# Wait near a tower after the forest crew is full

[The surplus wood rule](CLASSIC_SURPLUS_WOOD.md) reduced woodcutting
deaths but left more citizens idle. Some remained outside defended
territory after a job ended. An idle death can also be a worker killed
on the way to a new job. Track the worker and the orders separately.

## Policy under test

On a survey when the fallback wood assignment is paused and the
10,000 wood rule is active, [the economy](../../data/ai/classic_lua/econ.lua)
can ask [dispatch](../../data/ai/classic_lua/dispatch.lua) for one move.
Every regular job has priority. Leave busy workers and citizens inside
16 tiles of home alone. Leave a worker under an armed tower alone too.
Try an existing tower with at least half health within 16 tiles and
closer to town. Check danger, reachability and the normal road rules
before moving the worker to the home side. Keep no reservation on the
citizen. [Focused checks](../../tools/classic_ai/idle_cover_tests.lua)
exercise those restrictions and a refused move.

## Test registered before 56201–56224

An exploratory pilot of `28174ae808` selected eight games with deaths
outside town and a surviving army. All eight changed. Net land citizen
deaths fell 321, with six seats improving. Military exchange was
+3,025 at the median and −3,308 on average, most affected by a loss
on 55710 and an unfinished game on 55724. This selection favors a
new rule even if changing the random sequence is all it does.

Compare `ed349f239e` against `a1458c579b` with the same tower history
and distant mine rule. Play both seats and an earlier-policy mirror
from Prehistoric to minute 300. Check the first different command
against the first reported cover move. Count repeats, later work
orders, deposits and deaths. Compare deaths in both towns at the
same times after the first move, including deaths of nearby workers,
death while moving and death at home. Keep assignments distinct
from actual deliveries.

Average both seat changes per map through the last common sample.
Include unchanged seats. Report workers still idle, army, metal,
net resources spent, land citizen losses and both measures of military
exchange. Show mean, median and the effect of omitting each extreme.
Check finishes at 150, 210 and 300 minutes. A move to wait should
preserve workers without keeping an increasing share out of work.
