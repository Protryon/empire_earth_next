# Fifty economy and tactics trials that did not hold up

**None of these economy and tactics trials changed Classic.** One later
fix did: [a fleet now hunts a beaten opponent's last ships](#finishing-a-won-game).
On 30 December 2026 we played about 50 versions of the scripts against
the current ones.
The best lead was 0.54 to 0.55 after 100 minutes on the first new
maps. It was gone on the next maps and in 150-minute games. Read this
before trying one of these ideas again.

## How the games were scored

[`tools/classic_ai/arena.py`](../../tools/classic_ai/arena.py) plays
two versions against each other on Small Continental maps, Medium,
Standard Low or High resources. Each version takes both seats of each
map, and the two games are averaged. **The map is the unit**, and ±
is one standard error over maps.

A win scores 1 and a loss 0. A game that reaches the time limit scores
the share of value and stock (40%), army strength (40%) and age (20%).
So 0.5 is even. Most games reach the limit, and a lead there is not a
win. One map varies by about 0.08, so scores from two to four maps
say little.

[Every map's score](results/classic_econ_tactics.csv) names the version
and the commit it played against.

## The final test

150 minutes, seeds 61 to 80, against `5303cb261f`:

| Version | Score | Won / lost |
| --- | ---: | ---: |
| `hire`: keep recruiting while saving for an age | 0.482 ± 0.025 | 2 / 4 |
| `oftenonly`: planned attacks about 50% more often | 0.478 ± 0.018 | 5 / 8 |
| `often`: both | 0.441 ± 0.020 | 3 / 7 |

## Recruiting while saving for the next age

The full price of an age stays reserved for ten minutes or more, and
hiring mostly stops. `hire` lets a town short of workers train one
citizen at a time through the reserve from the Stone Age on:

```lua
-- P.can_afford, just before the reserve refuses the order
if held and citizen and n == 1 and view.era >= ERA.stone
    and P.wanted_citizens(view, memory) > U.workers(view, memory) then return true end
```

| Games | Maps | Score | Won / lost |
| --- | ---: | ---: | ---: |
| 100 minutes, seeds 1–10 (four of them used to pick it) | 10 | 0.531 ± 0.017 | 0 / 0 |
| 100 minutes, seeds 21–32 | 12 | 0.540 ± 0.021 | 1 / 1 |
| 100 minutes, seeds 45–60 | 16 | 0.508 ± 0.015 | 0 / 0 |
| 150 minutes, seeds 33–44 | 12 | 0.552 ± 0.045 | 4 / 4 |
| 150 minutes, seeds 61–80 | 20 | 0.482 ± 0.025 | 2 / 4 |

It has more citizens and income at minute 60, reaches Bronze 6 to 12
minutes later and has the weaker army around minute 60. Over the 32
long maps the score is 0.508 ± 0.023.

These versions of it did no better:

* Only below 85% of the wanted workers (`hire85`), below 110 workers
  (`hire110`) or outside Copper (`hirestone`): 0.502 to 0.508.
* Only at an idle Town Center (`hireidle`) 0.512, only in a town that is
  quiet or has 16 soldiers (`hiresafe`) 0.531. Plain `hire` scored 0.540 on
  the same maps.
* With at least 18 or 30 soldiers trained through the reserve
  (`hirefloor18`, `hirefloor30`): 0.541 and 0.538. The minimum of 18
  alone (`floor18`) scored 0.498.

**Leave the pause before Stone alone.** The town stays at 31 to 34
citizens from about minute 11 to 20, which looks like a mistake.
Hiring through it (`hirepre`) put Stone back from minute 21 to 35 and
scored 0.378 with three losses in 32 games.

## Other economy trials

100 minutes each. Versions with two to four maps were dropped early,
which is weak evidence.

| Version | Change | Maps | Score |
| --- | --- | ---: | ---: |
| `stores2` | Fill Town Centers beside full mines with citizens | 10 | 0.499 ± 0.009 |
| `scout8`, `scout11` | Buy the scout dog at 8 or 11 citizens, not 15 | 8 | 0.496 ± 0.021 |
| `fields` | More opening farm plots, laid faster | 4 | 0.498 ± 0.008 |
| `promote` | Promote settlements after Bronze too | 4 | 0.501 ± 0.014 |
| `fastage` | Order each age sooner | 4 | 0.479 ± 0.012 |
| `later` | Order Copper and Bronze with more workers | 2 | 0.451 ± 0.040 |
| `batch` | Request citizens while others are training | 2 | 0.355 ± 0.039 |

The two scout versions played identically. They did not raise income
at minute 30.

## Army size and choice

| Version | Change | Maps | Score |
| --- | --- | ---: | ---: |
| `army60` | Standing army limit of a third of the population cap | 4 | 0.506 ± 0.011 |
| `hold` | Wait in Bronze for 45 soldiers, at most 15 minutes | 4 | 0.505 ± 0.013 |
| `bank` | Spend what is left beyond the reserve on soldiers | 2 | 0.499 ± 0.001 |
| `hba` | These three together | 10 | 0.507 ± 0.008 |
| `pickm`, `pickmc` | Choose troops by a formula for what beats the enemy | 8 | 0.488, 0.490 |
| `tclose` | `hba`, another troop formula and `close` | 8, then 10 new | 0.536, then 0.507 |
| `tchire` | `tclose` and `hire` | 22 | 0.548 ± 0.013 |

`tchire` has the best 100-minute score, but on seeds 21 to 32 it was no
better than `hire` alone (0.545 and 0.540). We did not play it for 150
minutes. The troop formula named the winner of 92% of 134 equal-cost
pairings in the battle runner, and full games showed no gain from it.

## Attacks

| Version | Change | Maps | Score |
| --- | --- | ---: | ---: |
| `noraid` | No raids | 7 | 0.470 ± 0.018 |
| `raidbig` | Raids need 28 soldiers, not 16 | 7 | 0.486 ± 0.025 |
| `hurt` | Pull wounded soldiers out below 30% health | 4 | 0.452 ± 0.041 |
| `focus` | Focus fire | 2 | 0.479 ± 0.007 |
| `leg8` | March in shorter steps to stay together | 10 | 0.501 ± 0.020 |
| `stay` | Leave a lost town assault later | 4 | 0.504 ± 0.004 |
| `push`, `gate`, `tower16` | Assault towns with a smaller lead | 2 | 0.486, 0.438, 0.442 |
| `close`, `closeedge` | Send nearly everyone at a beaten opponent | 8 | 0.496, 0.499 |

The next five include `hire`, so compare them with `hire` on the same
maps:

| Version | Change | Score | `hire` |
| --- | --- | ---: | ---: |
| `relthird` | Planned attacks wait for a third of the force | 0.536 | 0.540 |
| `relhalf` | They wait for half of it | 0.543 | 0.540 |
| `nopatrol` | None from Copper to the Middle Ages | 0.482 | 0.540 |
| `often` | About 50% more often | 0.526 | 0.508 |
| `early` | The first one about 25% sooner | 0.515 | 0.508 |

[Small departures](CLASSIC_COLUMN_SIZE.md) look wasteful. In three
traced games, ten attacks left with 12 to 26 of the 26 to 76 soldiers
planned, and no enemy citizen died in the six minutes after any of
them. Yet without planned attacks Classic held 40% of the citizens at
minute 100, against 50% for `hire`. We have not traced why. They may
keep the enemy's soldiers away from our workers.

In the same games enemy soldiers made 88% of 583 soldier kills and
towers 7%.

## Still open

* **Clearing a beaten town faster.** See the next section.
* **The weaker army around minute 60** that comes with `hire`. A
  minimum army did not change it.

## Finishing a won game

In the saved games a side with five times the army strength and three
times the citizens never went on to lose. But the wins took a median of
21 more minutes, and 21 of the first 58 such 150-minute games were
still open at the end. Nine of these positions replayed with traces
show two causes.

* **The army keeps stopping.** The main assault was out 43% of the
  time. It spent the rest gathering 20 soldiers (18%), in the pause
  between assaults (11%), walking home (9%) or waiting for a raid (7%).
* **The last enemy can be afloat.** In 11 of 100
  dominated 150-minute games the opponent lived at least four minutes
  with no buildings and no workers on land, up to 32 minutes.

**In the game now (`hunt`).** `M.beaten` in `strategy.lua` holds when one
opponent is left, at least two ages behind an army of 50 or more, and
the soldiers we know of have a third of our strength at most. The fleet of the island
maps then works on every map, with four warships. In saved games a
two-age lead with 50 soldiers came up in all 39 dominated games, and
the leader had less than 1.5 times the strength in 5 of 70 cases.

| Version | Maps | Score | Won / lost |
| --- | ---: | ---: | ---: |
| `hunt` | 20 | 0.501 ± 0.003 | 5 / 4 |
| `mop`: `hunt`, and assaults without the pauses | 40 | 0.505 ± 0.004 | 6 / 6 |

`hunt` does not make Classic stronger. It ends games that otherwise
might not end: two replayed positions with only ships or boats left at
minute 150 were won at 135 and 127. They were picked as the worst
cases. `mop` led on its first 20 maps (0.511) and not on the next 20
(0.499), so it stayed out. A first trigger based on the soldiers in
sight fired in even games, because fog hides the rest.

Clearing a town is still slow. One column of 20 to 30 soldiers does the
work while 50 to 150 are in the field or at home. Several small parties
with separate targets are the next thing to try. One quick version sent
them out too early.

## Limits

Only Small Continental maps on Medium were played, always Classic
against Classic. Many versions shared maps, so their scores are not
independent, and with about 50 versions some lead by chance. That is
why each leader had to repeat it on new maps.

## Play your own version

```
git archive HEAD data/ai/classic_lua | tar -x -C /tmp/base
mkdir /tmp/mine && cp data/ai/classic_lua/purchasing.lua /tmp/mine/   # then edit the copy
python3 -I tools/classic_ai/arena.py run /tmp/base/data/ai/classic_lua /tmp/mine --seeds 101-112 --minutes 150
```

Give new maps to anything that leads, and play 150 minutes before
adopting it. Finished games are kept in `build/sim/arena` and reused
until the scripts, the data or `ee-sim` change.
