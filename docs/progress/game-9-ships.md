# Game nine ships

## Renaissance galleon sound

The player selected a Renaissance galleon at game time 6,499,059 ms and
mentioned a sound mismatch at 6,529,064 ms. The log records orders and chat,
so the specific sound the player heard is uncertain.

The model has sails and oars. Its movement animation used the paddleboat
loop from the Copper and Bronze galleys. It now uses the Imperial galleon's
sail-and-oar loop. The captain voices, cannon shot and other ships are unchanged.

Run `python3 -I tools/eedata/eedata.py check` to validate the table links.
To check by ear, select a stationary Renaissance galleon, send it through
open water and then order it to fire. The new loop should play while sailing.
