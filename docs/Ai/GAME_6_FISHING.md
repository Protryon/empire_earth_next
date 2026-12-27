# Game 6 fishing boat recovery

The playtest on Continental seed `472394349` had nine human fishing boats. Between 34m30s and 35m, the food worker count fell from 28 to 27 and idle workers went from zero to one. The player selected boat `16777299` at 36m57s and sent it to school `78` near (59, 128) at 37m01s. At 37m30s food workers were back to 28 and nobody was idle. These are player totals. The log does not identify the blocker or the exact cause of that boat's stop.

## Reproduced failure

The [game 5 collision fixes](CLASSIC_GAME_5.md#human-orders-and-movement) preserve the current fishing job through two collision callbacks. A different path can still end short of the waiting area, resource or dock. The gather goal then becomes inactive. On the next unit tick the generic worker logic starts Idle and retires that job. Exhausting a path request budget or falling through the failed-detour movement script can also send a worker to Idle.

Human fishing boats now pause for three simulation seconds on these failures. The current gather goal keeps its original place in the queue. The boat stops, discards the unusable route and waits on that goal's saved timer. When the timer expires, an empty boat searches for fish and a loaded boat looks for storage. A new route gets a fresh attempt budget only after the pause.

A queued follow-up takes priority. Replacing the order or pressing Stop removes the waiting job. The retry does not scan idle boats or create work for manual movement, manual exploration, land workers or computer players.

## Regression

The [unit AI tests](../../crates/ee_sim/src/units/orders/ai.rs) deliver clipped and empty routes to the gather handler and check the next unit decisions. No new action is issued before 3,000 ms. The boat then restarts work with its cargo and order intact. Separate checks cover a failed scripted detour, a queued move, a change of owner control and removal of the order.

```sh
cargo test --locked -p ee_sim --lib fishing
```
