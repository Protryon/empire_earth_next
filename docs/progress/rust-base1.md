# rust-base1: the lower crates' process state

The lane takes the process-wide statics out of `ee_audio`, `ee_net`, `ee_net_tcp`, `ee_data` (hand-written files) and
`ee_base`, and the C-style code beside them. One section per crate: the census (each static, who writes it, which threads
touch it, its verdict), then what changed.

## ee_audio

15 mutable statics before, 1 after.

| Static | Written by | Threads | Verdict |
|---|---|---|---|
| `mixer/real.rs` `MIXER`, `OUTPUT_DEVICE` | start, settings, every sound | UI, physics, scavenger, device | owned: `OutputMixer` (the mixer, its device, its name) behind `Arc<dyn MixerPlugin>`, in its mixer's entry |
| `mixer/device.rs` `DEVICE` | open, close, the headless clock | UI, physics | owned: `Device`, held by the `OutputMixer`; its drop joins the thread |
| `sound/objects.rs` `SAMPLES` | load, play, scavenger | UI, physics, scavenger, device | owned: the mixer's own samples, under the lock its channels have |
| `sound/objects.rs` `NODES`, `POOL`, `POOL_LOCK` | play, scavenger, game records | UI, physics, scavenger | one `NodePool` in the engine, one lock |
| `sound/objects.rs` `SCORES`; `dmusic/seam.rs` `LOADERS`, `SEGMENTS`, `PERFS` | the conductor | UI, music, device | owned: a `Score` holds its segment, a running conductor its loader and performance, the music source the performance it renders |
| `sound/conductorobj.rs` `CONDUCTORS` | the start | UI, music, device | owned: a mixer's entry holds its conductor |
| `sound/mixerobj.rs` `MIXERS`; `sound/managerobj.rs` `MANAGERS` | start, shutdown | UI, physics, music | in the engine: `Mixers`, `Managers` |
| `sound/managerobj.rs` `ON` (`EE_SOUND_STATS`) | first use | scavenger, device | gone: read when a manager is made |
| `sound/engine.rs` `ENGINE` (new) | the above | UI, physics, music, scavenger; never the device's thread | stays: the game names mixers, conductors, managers and nodes by `Copy` handles, nodes in its records too, and none of its callers has a borrow of the engine |

The game would have to hand the engine down for `ENGINE` to go: about 60 calls in `ee_game`, 35 of them
`managerobj::current()`, in files of four lanes. The place for it is the session's shared state.

What changed beside the statics:

- **The device's thread takes no table lock.** It held the mixer's lock and then the global sample table's, looked the
  conductor up by a number, and wrote the statistics to the terminal from the audio callback. It now takes the mixer's
  channels, then its music source and the performance; the scavenger's pass writes the statistics.
- **The plug-in's function table** (32 `Option<fn>`s, their names, integer codes, out parameters) is the trait
  `MixerPlugin`: `Result<(), MixerRefusal>`, `ChannelState`, returned values. The entries nobody used (the processor's load,
  the DirectSound interface, the timer delay, mixing ahead, the window's messages) are gone.
- **Errors are types.** The mixer answers `MixerRefusal`, not a number of the original's. The numbers are made in the tests
  only (`sound/codes.rs`), where the recordings have them. The settings' volume calls answer nothing: nobody read it.
- **No poisoning.** `parking_lot` locks: a panic on one thread no longer stops the next one that plays a sound.
- **The lock order** is a manager's menu music, its state, then leaves (the sound path, a node, the mixer's channels). No
  lock of the engine is held across a call into a mixer, a conductor or a manager.
- **A free node cannot be freed twice**: a reference too many given back put the node into the pool twice, and two sounds
  then shared it.
- **States are types.** Whether the conductor runs, its reverb and its playing score; the music thread's state and the
  event that woke it; where a sound instance is (off, on a channel, paused) were numbers with values set aside for none.

- **Ids are types.** A loaded sound is a `SampleId`, a played one an `InstanceId`, a category a `CategoryId`; all three were
  `u32`, as the counts beside them, with `u32::MAX` for none. None is `None` now, a sample's mixer channel included. The
  civilization builder, the `ui_host` calls and the scenario's intro take them too.
- **A playing sound is a `Node`, never 0.** The game's records kept it as a number, 0 for none; they hold `Option<Node>`.
  The simulation, which does not know `ee_audio`, keeps a calamity's as `Option<SoundNode>`.
- **The civilization builder opens without sounds.** Without a sound manager, or when its button's sound was the first
  sample ever loaded (number 0), it gave up and left its lists empty (`the_builder_opens_without_its_sounds`).
- **No 0 or -1 for "none" in the rest of the crate.** A score is a `ScoreId`; the output's rate and a new manager's count
  of channels are `Option`s; a looping sound's length is `PlayTime::Endless`; a note without a MIDI value and a variation
  not drawn yet are `None`. The engine's numbers are only made in the replays, and in the two atomics of `preload_media`
  that hold a song's score and a sound's sample.
- **The first channel counts.** "Is this sound playing" said no for a sound on channel 0, as the original did, so an alarm
  playing there did not keep the next alarm from starting over it (`a_sound_on_the_first_channel_is_playing`).

The goldens (`golden_*.txt`, `mixer/golden.txt`) are unchanged. Events only the C++ had (the pool's own lock, the dead
plug-in entries) are printed by the replay itself and marked "gone" there. The test of the reentrant section went with
the section: the manager's state is a plain lock now, and a call from inside would already have panicked before.

Left: a load still finds, reads and decodes its file under the manager's lock, as the original did, so a play waits for
it.

### The locks of ee_audio

Read from the code, outside tests; "gone" says what the lane then did. "Game threads" are the UI, the simulation and
the loader; "device thread" is the audio callback's.

| Lock | Guards | Taken by | Verdict |
|---|---|---|---|
| `Engine.mixers`, `.managers`, `.nodes` (3) | the tables behind the handles | game threads, music | belongs; short, never held across a call |
| `Manager.state` | channels, samples, plays | game threads, the sample loader, the scavenger | belongs. Held while a sound file is read and decoded, so a play can wait for that. In 4 minutes of a random game none waited over 0.5 ms; only the scavenger did (5 times, at most 8.3 ms). The sample loader held it up to 18 ms, the UI once 156 ms (the main menu's start) |
| `Manager.menu_music` | the menu's music | the UI, and `CommSend`, which puts up the HUD when a game starts | belongs: two threads use it (seen in a live run; by the code it had looked like the UI's alone) |
| `Manager.path` | how a sound file is found | set by `set_data_paths`, read at loads | belongs: the path can change |
| `Manager.thread` | the scavenger's handle | who makes and who destroys the manager | gone: in the managers' table |
| `Pace::GameClock` | game time since the last pass | the simulation, headless only | gone: the same table |
| `SoundConductor.playback` | scores, loader, performance | UI, loader, music | belongs. Held while a score file loads (once, 10 ms, by the music thread). No wait over 0.5 ms |
| `SoundConductor.fields` | a copy of the volume, the state and so on | the same | belongs: the UI reads it without waiting for that load |
| `SoundConductor.folder` | the music folder | always under `playback`, but for a getter only a test uses | gone: the engine's own value, passed to each load |
| `Performance` | the playing music | the conductor's callers, the device thread | belongs: really shared |
| `Mixer.state` | channels, samples, limiter | game threads, the scavenger, the device thread | belongs: really shared |
| `Mixer.sources` | the music source | the conductor's callers, the device thread | belongs: replacing it waits until the device is out of it |
| `Mixer.stats` | output levels | the device thread, the scavenger | belongs; the device takes it every period even when nobody reads it |
| `OutputSettings.device` | the chosen device's name | settings, the mixer's start | belongs |
| `OutputMixer.device` | the open device | start and stop; the simulation when headless | belongs |
| the device thread's `shared` | hands the mix back if no stream opens | that thread, the audio callback | belongs; never contended while playing |
| `Instrument.collection` | an instrument's sounds, set once | the loader writes, the device thread reads | gone: `OnceLock` |
| `Segment.messages` | a score's events; the first play fills in some times | the conductor's callers and the device thread, both under `Performance` | gone: the times are filled in when the file is read, so the device thread writes nothing |
| the loader's `resolvers`, `styles`, `collections` (3) | its caches | only under `playback` | gone: `&mut self` |

The device callback is not held up by the game's locks. In a four minute game (periods of 10 ms, a machine with 12
processors and a load of about 17), 4 of some 25,000 callbacks took longer than half a period. The longest took 17.6 ms, of
which it ran 0.1 ms and waited 17.4 ms for a processor; no callback ran for more than 0.4 ms. Nothing in the program to
change.

## ee_net and ee_net_tcp

14 mutable statics before (outside tests), 1 after. `ee_net_tcp` has none.

| Static | Written by | Threads | Verdict |
|---|---|---|---|
| `ffi_protocol.rs` `PROTOCOL_TABLE`, `PROTOCOLS`; `tokio_host.rs` `TCP`, `NEXT_HOST`, `REGISTERED_HANDLE`, `CHOSEN_HOST_ACTIVE`, `FALLBACK_RUNTIME` | the engine's start, the lobby's launch, a session's start and end | UI, launch, the engine's threads | one `Protocol` with its plug-in, the host chosen for the next session and its runtime; `begin_session` answers the plug-in the session keeps |
| `tokio_host.rs` `CONNS`, `SERVERS` | connect, publish, accept, close | UI, the engine's threads | gone: a `Connection` and a published server are owned by the session's client or server |
| `ffi_comms.rs` `COMMS` | a session's start and end | UI, physics, the engine's threads | gone: `Arc<Comms>`, shared by the session and its server or client |
| `ffi_server.rs` `SERVERS`; `ffi_client.rs` `CLIENTS` (`server_handle.rs` and `client_handle.rs` now) | a session's start and end | the same | gone: a `ServerHandle` or `ClientHandle` shares the slot its object lives in; a freed one is empty for every copy |
| `protocol.rs` `PROTOCOL` (new) | the engine's start and shutdown | UI, launch, LLM calls | gone (24 December): the game's `WorldCell` owns the protocol (`WorldCell::network`), written once by the network's start; an LLM call gets the runtime from it |
| `relay_host.rs` `INSTALLED` | the lobby's launch, the session's start | launch, UI | gone: the launch gets the held clients (`HeldPeers`) from `install` and hands them to the session it makes |
| `relay_host.rs` and `tokio_host.rs` `LAST_ERROR` | a failed socket call | its own | gone: a `Host`'s calls answer their error |

`HTTP` and `FALLBACK_RUNTIME` in `llm.rs` and `REAL_EPOCH` in `native.rs` are `OnceLock`s.

What changed beside the statics:

- **No table lock across a wait.** A file transfer's send waited for room in the socket's buffer while it held the
  process's table of servers, so every other send and receive waited with it. The plug-in's own lock went too.
- **Statuses are `Result`s.** The plug-in answers `ProtocolError`, which carries the socket's error, the client's and
  server's calls `NetError`; the numbers of the original engine are only made where a screen or a record wants one.
- **No numbers for "none".** A server's socket is an `Option` where it was -1 and a flag. A client's `disconnect` closed socket -1 and always reported a
  failure, which every caller ignored; without a listener it now succeeds.
- **Out parameters and numbered states are gone from the calls out.** A message's number, a tick's input, a file's
  number come back as `Option` or `Result`; a client's connection has a `ConnectionState`; a sent message's number no
  longer shares its `u32` with the error of a failed send. The numbers stay only in the replays, and in `status_code` for
  the game's input calls, which pass them on.
- **A single player game opens no socket.** Its server took the LAN game's ports although nobody can join it; a server
  is now made with `Some(NetworkGame)` or, for a local game, `None`. A taken port cannot stop it any more.
- **Threads run closures.** A thread was started with a kind and a number, and looked its object up in a table; now it
  is given its body, which holds the object. The replays run the same bodies.
- **A failed `Connect` keeps the connection there was**, as the recorded original does.
- A closed port is free when `close` returns (`a_closed_port_is_free_at_once`).
- **The engine's file transfer is deleted.** Nothing could start it: a lobby's saved game or scenario goes through the
  lobby (uploaded to the host's pocket lobby or the Internet's, fetched by each joiner) before the engine's server
  exists. Its two callers were `gamecpp::server::xfer_game_file`, which sent only in a game that is not multiplayer,
  and the Load of the old lobby form, now the single player Random Map screen, whose other slots hold no human.
  - With it went everything only it used: the client's and the server's transfer threads and events, the message
    manager's transfer state, the messages `NEMXferMessage` (0x3b) and `NEMXferStatus` (0x3c), the options' transfer id
    (never saved or sent), the lobby form's progress column and its start check, and all stream sockets: `Host` has
    datagrams only.
  - **The game uses one port now, 33334.** 33335 is neither opened nor connected to.
  - The lobby's protocol is unchanged: a direct launch still names a `transferPort`, and the relay still has its transfer
    channel. The game reads neither. They can go with the next version of the protocol.
  - A 0x3b or 0x3c from another machine is dropped, as any type that names no message is.

The bytes of the messages left are unchanged. The goldens lost only what the transfer did, by script:

| Golden | Taken out |
|---|---|
| `golden_msgmgr.txt` | the 1,462 calls of the transfer, and 150 file operations inside others |
| `golden_server.txt` | the transfer thread, its two events and its calls; the events are numbered again (18) |
| `golden_client.txt` | the transfer's connection and reads; 100 wakes for its data became waits that timed out, so the times stay; its 35 status messages are inputs of the driver now, as they move the input throttle |
| `golden_lobby_form.txt` | 41 of 1,917 cases (38 progress updates, 3 starts a running transfer refused), the transfer column and lines |
| `golden_lobby2.txt` | 52 of 3,000 start checks, refused for a running transfer, and the column |
| `golden_ui_thread.txt` | the 41 posts of the progress |

### The locks of ee_net and ee_net_tcp

Read from the code, outside tests; "later" names what is worth a look.

| Lock | Guards | Taken by | Verdict |
|---|---|---|---|
| Server `sct_lock` | one tick at a time; holds the last ping's time and the ticks a second (`Ticking`) | send thread, main thread, whoever joins or leaves; the simulation when headless | belongs; comes before the World |
| Server `s2aw` | messages that wait for all answers | anyone, for one access | belongs; the tick looks once whether answers are awaited, so the lock around the whole tick is gone |
| Server `inputs_lock` + `inputs` (2) | orders for the next tick | main and send thread, saves | belongs; the outer one spans a tick that takes the orders out and puts some back, so that a save of the waiting orders misses none |
| Server `awaited` | the message whose answers are awaited | a tick writes it, the main thread reads it | belongs; it was four atomics |
| Server `checks`, `send_to_slot` (2) | checksum answers; player to slot | main and send thread, session code | belongs |
| Client `incoming_lock` + `incoming` (2) | received messages | receive and main thread | belongs; the outer one keeps the order during calls out |
| Client `outgoing` | orders that go with the next answer to a tick | UI and simulation append, the main thread takes them | belongs |
| Server `reconnects` | how many players are awaited after a change of host, and came | session code, send thread | belongs; it was two atomics |
| Client `connecting` | the request to join and its tries | whoever connects, the main thread | belongs; the tries were two atomics |
| Client `throttle` | how many orders went out this second | UI, simulation | belongs; it was two atomics |
| Client `connection` | the open connection | all of the client's | belongs |
| `MsgMgr` `s_lock` + `s` (2) | the last 50 sent messages | send and main thread | belongs |
| `Tune.tuning` | what the tuning remembers | the send thread | belongs: a tick takes it out and puts it back; it was a lock and eleven atomics |
| `ThreadSlot` | a thread that comes and goes | all | belongs |
| `handles::Slot` | the live server or client | all | belongs |
| `Protocol.session` | the plug-in | start, the lobby's launch | belongs |
| Relay `Shared`, `TokioHost.sockets`, `Watcher.socket` | sockets and their queues | tokio tasks, the client's and server's threads | belongs |
| Discovery `list`, ping `entries` | the LAN's games and pings | tokio tasks, UI | belongs |
| TCP `clients`, `cipher`, `random` (3) | addresses, keys | the server's threads, UI | belongs |

### What is left in ee_net and ee_net_tcp

Counted outside the tests, 2026-12-24 (two files' test modules are in the first two rows):

| | Count | Where most of them are |
|---|---|---|
| `unwrap`, `expect` | 40 | tests; outside them 9 (below) |
| `panic!`, `assert!`, `unreachable!` | 54 | tests; outside them 1 |
| Indexing | 103 | `plugin.rs` 30, `msgmgr.rs` 17, `server.rs` 16 |
| Process globals | 2 | `OnceLock`s: the LLM calls' HTTP client and `native.rs`'s first clock reading |
| Locks | 28 | the table above |
| Atomics (fields) | 17, before 56 | below; seven of them were one array until `Comms` got names |
| `as` between integers | 134 | `server.rs` 51, `tune.rs` 19, `client.rs` 15 |
| Numbered constants | 154 | `server.rs` 55, `client.rs` 48 |
| 0, -1 or 0xff for "none" | `NO_TICKS` for the send interval, `u32::MAX` in the stored number of the last tick's message | `server.rs`, `client.rs` |
| `unsafe` | 0 | |

The atomics that are left. Each is one number or flag that is read alone, so none needs a lock:

| Atomic | Threads |
|---|---|
| Server `game_state` | two: the main thread moves it on, the send thread and the game read it |
| Server `current_ct` | two: the send thread counts, the main thread and the game read it; a load sets it |
| Server `current_physics_tick` | two: the send thread counts, the game reads it for a save; a load sets it |
| Server `send_interval` | two: the main thread and the tuning set it, the send thread waits by it |
| Server `pts_per_ct` | two: a tick writes it, the test fixture reads it |
| Server `last_ct_message_id` | two: a tick writes it, the main thread and a save read it |
| Server `ping` | two: the game stops the pings while it loads, a tick reads it |
| Client `current_communications_tick` | two: the main thread counts, the receive thread and the game read it |
| Client `my_send_to_slot` | two: the main thread sets it, every thread that sends reads it |
| `Comms`: seven fields with a name and a type each (they were an array behind seven field numbers) | four: the clock of the game, the physics, the server and the client |
| Plug-in `adapter_index` | two: a connect sets it, the statistics after a game read it |

(`takes_from_all` in the server exists in tests only.) Gone since the count of 34: eight with the lag simulator, seven of
the server that a lock already covered or that only one thread used, the number of players that nothing set, the client's
two counts of tries and its last awaited tick, and three of the sockets. `published` is a plain flag now. The client's
physics tick, which `ee_net` never read, is a field of the game's session (`EeClientFields`).

A machine is a `NetSlot` (`ee_base::net_slot`), the host or a client by its number, and an `Option<NetSlot>` where there
may be none. It was a byte with 0xfe and 0xff, and stays one in the messages and in a player's saved record (`rts.slot`);
`NetSlot::from_wire` and `to_wire` stand at these edges.

The last tick received was a number with -2 before the connection and -1 for none yet. `Comms::next_tick` is the tick
that comes next, an `Option<u32>`; a save and the fixture's telemetry write the old number.

The server's and the tuning's fields were read and written by number, each as a `u32`. They are methods with their own
types, and how far the server's game is is a `GameState` (`Open`, `Closed`, `Loading`, `Running`, `Paused`; the numbers
stay in the fixture's telemetry and in `ee_sim`'s host trait).

The recorded sessions lost what is asked less often now: the sender of a player's input is asked once
(`golden_server.txt`, 255 repeated questions), the seat in a connection's answer is read once (`golden_client.txt`, 83, and the
physics tick's 54 calls and column), and the tuning asks no more for two numbers it never used (`golden_tune.txt`, 1,664).
In 17 of the server's calls the original's driver removed the player of "no machine" (255). The game never asks that,
and the call takes a machine now: the record has the unused number 199 there.

**Can a broken packet end the game?** Read for it, from the socket to the message: the cipher and the plug-in, both hosts
of sockets, the message manager, the server, the client, the message codec, the discovery's datagrams, the lobby's
events, files and seats, the room rules of a LAN host's own lobby, and the LLM's answers. No index, slice, division or
`unwrap` was found that a packet can reach with a bad value. The `unwrap`s left are on what the object itself made (its
events, its message manager), on starting a thread or a runtime, and in the cipher on a slice whose length is constant.
The fuzz targets `netmsg`, `packet_factory`, `commands`, the plug-in's datagrams and the discovery ([fuzzing.md](fuzzing.md))
try the same with broken bytes. Neither covers what an order that reads well but names wild values does when the
simulation carries it out: only the message bodies themselves were read for that, not the functions they call.

The LAN host's lobby (`ee_lobby_pocket`, `ee_lobby_rooms`) takes its locks with `expect("... poisoned")`. That stays: a
release build ends at any panic, so a poisoned lock is only ever seen by a test.

Found on the way: an order too large for a tick stopped every order after it, and a click on a unit card with more than
about 130 units selected, or a long text pasted into the chat, made one. All three are fixed.

Seen in two games (Linux, 24 December, the build of dc642496b3): 140 citizens and 10 clubmen, a box over all, the
citizens by Ctrl+click on an icon, control group 1, a right click with all 140, an order to six others, a right click with
all 140 again. In the first game none of the 140 was left in the old view after the first order. In the second, with a
nearer target, the old block was gone and they stood in the long rows of a formation, after both orders. No order was
refused. (No single view holds the formation, so nobody counted 140 at the target.)

**A client's answer to a tick holds what the server reads in one packet**, 512 bytes. What a client sends with certainty
(the lobby's options, player names, the start of loading) goes with the answer to the next tick, in its order: as much as
fits, the rest with the answer after it. An input that does not fit into any answer is left out, with a line in the game
log. (An earlier note here, that this queue stops at such a message, was wrong.)

Open, found while the large selections were fixed:

- **A part of a selection can go missing on a joining player's machine.** A selection of more than 63 units in a box, or
  more than 120 on the unit cards, goes out in several messages. A client sends about ten orders a second and sends a lost
  packet of orders only once. If a part is lost, the others make a smaller selection than the player sees; if it is the
  last one, the orders after it are not carried out, since they name a selection that never came. A box always had this
  gap. From reading, not seen in a game.
- **The selection sound can play once for each part.** It is queued for each message that adds units. Later, if easy.
- **A joining client repeats its request late.** It asks again only after ten seconds in which no packet came, then every
  five (`Client::main_thread`). A request lost on the LAN's datagrams costs a player those ten seconds; over the lobby's
  relay, which loses nothing, it does not matter.

Proposed order:

1. Done: the engine's own search for games on the LAN (below).
2. Done: in `ee_net_tcp` a datagram's key byte, kind and requests to join have names. No lock is held while a name is
   resolved (the search held one).
3. Done inside `ee_net`: `Option` for the slot the message manager and the tuning answer, and for a message's number,
   `Option<Duration>` for every wait. The seats in the calls between the two crates have a type, and `Comms` has the next
   tick (above). The events are fields with names in place of numbers.
4. Done: `pause_lock`, the client's `outgoing_lock` and `Tune.slots`. The step that only checked a thread's name is gone: a
   thread gets its name where it starts, so a wrong one cannot arise.
5. Done: the atomics that only one thread uses. The tuning's are one value, the next checksum's tick is the send
   thread's, and what was written and never read is gone (the restart's and the lowest reconnecting client's tick, the
   start time, the out-of-sync ticks). The rest is in the table above.

### Two features nobody could turn on are gone

- **The artificial lag and loss of the client** (`lagloss.rs`). Only tests turned it on; neither the game nor the C++ of
  af3cab7d63 did. Its test of a join with lost answers drops the packets itself now.
- **The vote on edicts.** In the C++ too, nothing proposed an edict and nothing set the number of players that the votes
  were compared with. Its five message numbers (0x41, 0x42, 0x43, 0x46, 0x47) stay reserved, and a packet with one is
  dropped like any other of no known type.
  - The reference files of `tools/sim_capture` have new `NMSW` lines: the sweep of the message capture has 45 records less
    (five types, nine patterns each), 1,599 for 1,644. Compared in two whole captures (seeds 2 and 3) of the last commit
    with the vote and one without it: all 110 kinds of record are there with the same count and digest but `NMSW`, and
    that one is the old sweep without the five types, byte for byte. The sweep draws the random bytes of the five types
    all the same, so what follows them is unchanged.

### The engine's search for games on the LAN is gone

The lobby's discovery replaced it. The original's search was only ever stopped, at each connect and at the end of each
client; nothing started it. Gone with it: the thread, three locks (`detected`, `search_lock`, `searcher`), the join of a
game that the search had found (join mode 1), the socket layer's broadcast and its receive over a stretch of time.

What a player can notice:

- **`hostgame` no longer refuses a name that another uses.** Every hosted game asked the LAN for games of its name before
  it opened, and only a game started with the command line's `hostgame` answered. Two such games may now have one name;
  players join by address. No screen shows this: such a game is not in the LAN list, whose rooms come from the lobby
  protocol, show their address and could always share a name. The message "game name already exists on subnet" still
  comes when the game's port is taken.
- A hosted game opens a second sooner, which is how long that question waited.

A search from an older version of the game gets no answer now. (The kinds 0x15 and 0x16 name no message of the engine, so
those datagrams are dropped like any other stranger's.)

The recorded sessions lost the calls that are gone: in `golden_client.txt` 82 calls (58 `detected`, 24 `search`) and the
40 stops within other calls, in `golden_server.txt` 31 calls, in `golden_game_actions.txt` the eight joins of mode 1 and
the flag "announce" of two server starts. Tests: `ee_net_tcp` 44 to 36 (eight of the search; the one of an unanswered query stays, for older
versions), `ee_net` 112 to 111 (the socket layer's timed receive).

## ee_data

10 mutable statics before, none after (`ee_data_startup`, the program that measures the loader, keeps its allocator's
counters; `media.rs` has two in a test).

| Static | Written by | Threads | Verdict |
|---|---|---|---|
| `ffi.rs` `GAME_RULES` | the load, a mod's rules, EE-SIM | loader, UI, physics | gone: the rules are in `SimulationData` |
| `rules.rs` `OVERRIDES` | EE-SIM's `--set` | start, loader | owned: an `Overrides` value in the `Content` that reads the documents |
| `tables.rs` `WEAPON_TO_HIT_FACTORS`, `AI_TARGETING`, `WORLD`, `CP_BEHAVIORS`, `TABLES` | the load | loader, UI, physics | gone: `SimulationData` has each table |
| `db_tables.rs` `ANIMALS`, `BUTTONS`, `MEDIA` | the load and the unload | loader, UI, render | gone: what the simulation reads is in `SimulationData`, the images and media the game holds in the game |

There were two copies of the tables: these statics, and the `SimulationData` a world reads. `SimulationData` is the only
one now. `ee_game::gamecpp::database` publishes it as an `Arc`: a reader takes the current snapshot and holds no lock
while it reads, the loader replaces what it changes, and a session's world keeps the reference it got. That module has
the one static left, in `ee_game`; it goes when the session hands its tables to the screens.

`content.rs` and `text.rs` no longer switch `needless_range_loop` off; their index loops are iterators.

The records nothing read are gone: the C++ mirror of the rules, the typed text rows, the buttons' texture cells.
`ffi.rs` is `civ_text.rs`, the reader of a `.civ` text.

## ee_base

37 statics with a lock or an atomic before (outside tests), 22 after.

Gone or changed:

| Static | Written by | Threads | Verdict |
|---|---|---|---|
| `input/system.rs`, six: both devices, their buffered events, the double press delay, the window flag | start, window events, settings | UI, physics | one `SYSTEM`: a device and its events change together under one lock |
| `time/mod.rs` `TIME` | start, shutdown | all | gone: `current_time()` reads the monotonic counter; a `TimePoll` is a value |
| `error/mod.rs` `FILTERS` | start, shutdown | all | `OnceLock`, read by the first message |
| `error/mod.rs` `NATIVE_ERROR` | file, socket and COM failures | all | gone: an error carries its own code |
| `ustring/startup.rs` `STARTUP_PATHS` (two locks) | start | all | one `OnceLock` |
| `plat_core/path.rs` `VOLUMES` | only tests | all | gone: every volume is the root |
| `plat_core/sim.rs` `SIM_SEED_SET`, `SIM_SEED` | EE-SIM's start | start, simulation | one `Option<u32>` |
| `plat_winit/window.rs` `HAS_DEFERRED_VISIBLE` | the event loop | UI, main | gone: the window's snapshot has the same field |
| `plat_winit/services.rs` `APP` | start | main | `OnceLock` |
| `plat_ui/font.rs` `REGISTRY` | start | UI, loader | `LazyLock`: the built-in faces, read at the first use |
| `ts/held.rs` `STATE` | first use | all | gone with the module: nothing read its counts of held locks |

Staying:

| Static | Written by | Threads | Why |
|---|---|---|---|
| `input/system.rs` `SYSTEM`; `input/bindings.rs` `ORIENTATION` | window events, settings | UI, physics | the process has one keyboard and one mouse, whose buttons the settings can swap, read all over the game |
| `plat_core/config.rs` `STORE` | settings | all | the one `config.yaml`: a second copy would write over the first |
| `plat_winit` `OWNER`, `INPUT`, `WINDOW`, `NEXT_ID`, `native.rs` `WINDOW`; `message.rs` `HANDLER` | the event loop | main, UI | a process has one event loop, on the main thread; the others reach it only through these |
| `fs/handle.rs` `FILES`, `IDLE` | file open and close | all | files are named by a number in the game's records |
| `ts/mod.rs` `SCHEDULER` | thread start and end | all | the register of the process's threads |
| `util/system.rs` `SHUTDOWN`, `IN_PROGRESS`; `error/mod.rs` `IN_VERIFY` | start, exit, a failed check | all | the process's exit and its abort report |
| `plat_core/sim.rs` `SIM_MODE`, `SIM_RUN`, `SIM_SEED`, `SIM_PORT_OFFSET`, `DEBUG_HANDLER`; `sim_clock.rs` `ACTIVE`, `CURRENT` | EE-SIM's and the harness's start | all | test switches; the clock is read by every thread, without a lock while no factor is set |
| `game_file.rs` `COUNTER` | a new temporary file | all | makes the names of one process differ |

The `OnceLock`s (`QUANT_TABLE`, `CATALOG`, `STANDALONE`, `ADDED`, `DRIVER_PATHS`, `ORIGIN`, the font and message
constants) are set once and stay.

Beside the statics:

- **Text searches answer `Option` and slices.** `ustring::find` and `find_backwards` gave the text's length for "not
  found", `tokenize` gave pairs of first and last positions; the comparisons gave C's signed integers. They are
  `Option<usize>`, the tokens themselves and `Ordering`. `plat_core/string.rs`, a second set of names over `utf8.rs`, is
  gone; the UCRT's golden rows run on `utf8.rs`.
- **Code nobody called is gone**: the UTF-16, UTF-32 and to-1252 conversions, FILETIME, the quantized vector's index,
  `retry_replace`, the volume map and others.
- **The `unsafe` left** (27 blocks and one `Send`) are calls of the operating system that neither `std` nor a crate in use
  offers, most of them on Windows only. Each has its SAFETY note.

- **The shared key bindings are gone.** 27 slots for the old toolkit's controls, which nothing filled since those went.
  The two mouse buttons and the live Shift key are left. The command panel still asked the empty Shift slot, so Shift
  with a command's hot key trained one unit, not five; it reads the keyboard now (`shift_is_seen_without_a_binding`).
- **A `Timer` sets an event, periodically.** Nothing used its callbacks, one-shot timers or elapsed time.
- **The floating-point precision switch is gone.** Only the x87 has one. `fp::round_to_nearest` stays. The goldens lost
  those calls: 497 in `ee_net`, 259 in `ee_audio`, 48 in the UI thread's loop.
- The encryptions of the CD key's codes went; only their own tests used them.
- **More that nothing called** (`rust-base1-unused`): matrix and rectangle functions of `math`, a second keyboard host for
  the hot keys, a file spec's memory form, the archive's extraction to the terminal with its text mode, and the window's
  size on its display. `golden_math.txt` and `golden_hotkey.txt` lost what recorded them. Their tests wrote the new
  records, and a script checked that each line holds nothing the old line did not.

Left:

- A few short functions that only the recorded sessions call, because a recording needs them to get to its next step:
  `MsgMgr::set_current_number`, `Tune::boot_the_slowest_client_cpu`, `SoundManagerId::get_and_reference`, and
  `GraphSeries::remove_point` and `Graph::remove_series`. The file system's (`ArchiveFile::create_walk` and
  `extract_all_to`, `FileSpec::set_length` and `delete_directory`) are used by the goldens `golden_archive.rs` and
  `golden_spec.rs`, which compile only on Windows.

## The UI thread's signals

- **The UI thread's queue holds named signals.** A message to it was a number and two integers; what did not fit (events,
  dialogs, answers, saved games, chat lines) waited in maps on the UI's record and the message carried the key. A
  `UiSignal` owns what it needs, so it drops with a UI that never handles it, and the maps are gone. Of the 34
  numbered arms of `ui_thread.rs`, those left are `handle_signal`'s, checked for completeness by the compiler.
- **Gone with the numbers**: the message box's form and callback words (the answer itself is posted), the window size
  and screen of "change the rasterizer", and "the host has gone", which nothing ever posted, in the original either.
- The golden replay of the original's switch still runs: its test turns each recorded message into the signal that
  replaced it and leaves out, with the reason, the calls that went.

## Units by handle in the HUD's hosts

- The icon bar, the improvement panel, the saved groups' faces and the editor's rotation take a `UnitHandle`; "no unit" is
  `None`, not 0, in their host traits, their replays and the `ui_host` functions behind them. A technology's node is a
  `TechNodeId`, a saved group a `GroupId`.
- The accessors of `gamecpp/records.rs` take any `UnitHandleKey` (a handle, an `Option` of one, the integers still in
  use), so their callers can change one at a time.

## The area effects' capture reads the World

- The capture asked the game through eleven one-line `ui_host` functions with integers for units; it takes the `&World`
  it already had and walks the players' units. The functions, their table and `commands/ae_direct.rs` are gone; the
  recorded bytes are the same.

## Units by handle in the portrait, the forms and the camera

- The portrait's host names units and technologies by their typed ids, and what is cancelled is
  `Cancellation::{Research, Improvement}`, not a number and a flag.
- The game calls of the screens (follow the lead unit, the same type on screen, the unit under the pointer) take and
  answer `UnitHandle` or `None`. "Mark the hidden units as moved" is one loop over the World's placed units in
  place of six functions called per unit from outside; its test plays it on a World.

## Whose civilization the builder edits

- One integer named three things: 1 the main menu's civilization, an odd number a scenario editor's form, any other a
  player. It is `CivSource::{Menu, Editor(FormKey), Player(PlayerHandle)}` now; the form keys no longer have to stay odd,
  and "read the players' files again" follows from the source instead of a flag beside it.
- The golden replays give the menu's civilization its name where the original passed the address of its global.

## The main group and the status buttons

- The command panel names units, players, classes and technologies by their handles, with `None` for a missing one. The
  numbers that stood for a tech node are gone from the crate, with the three functions that converted them.
- The panel asked for a button by its handle and then for the handle's position; it asks for the button's position. The
  research list is one call, not a count and a call for each entry.
- The group itself is still named by an integer (`main_group_key`).

## The build buttons did nothing

A click on a building's button played its sound and changed nothing, and the cursor over a unit never changed. A
panel's call carries a scope made for outputs, which keeps no `World`. The reads of the current player asked that scope
and found nobody. The unit tests did not see it: they put a fake world beside the scope.

The HUD's reads of the current player (`hud_views`) take the `World` itself now, so a scope cannot be passed.
`a_panels_call_finds_the_local_players_unit` publishes a real `World` and loads a unit through such a call.

## Forms, panels and the lobby's records by name

- A form is a `FormKey` and a command panel a `PanelKey`, or `None`. The selected group is read from the `&World` a
  button is given, as the current player is.
- A lobby slot and the lobby's options are read and written as one record (`scr_rec.rs`); 41 functions that each moved
  one field are gone.
- A game action is posted with one named call. Before, a screen asked for an action as a number, sent the number and
  released it.
- The civilization builder's dialog keeps the question itself, not a code for it.
- The original's lobby service, which Art of Conquest never had, is gone with the counters kept for it.
- "Is this machine the server", the sound manager, the conductor and the graphics object are a yes or no or an
  `Option`. The calls that pause or resume name the current session themselves.

## Every thread has its name from its start

- A crash report called every thread "(no name)": the names were set after the start, in the engine's own register, where
  the system and a panic never see them. A `MessageThread` is now made with its name, and the other threads start through
  `std::thread::Builder`. `set_name` and the steps that called it are gone.
- The threads: "game" (the UI), "simulation", "graphics", "loader", "music", "Mixer device", "SoundScavngr", the engine's
  "CommMain", "CommSend" and "CommRecv", and the shorter-lived loaders. Linux shows the first
  15 bytes.
- Nothing read the names but the message of a UI call on the wrong thread.
- The UI thread's whole run is inside a `catch_unwind` (`plat_winit`). The crash report is written by the panic hook, before
  any unwinding, and a release build aborts there.

## The player's crash report

- A Rust panic of the game, on any thread, leaves a text file in the data root (or beside the user's `config.yaml`):
  the build, the system, the panic, its thread and stack, and the game log's last samples. It is never sent, holds no
  chat, names or addresses, and the ten newest stay (`ee_game_platform::crash_report`, docs/DEVELOPING.md).
- Native faults (a bad access, a stack overflow, an illegal instruction, an abort) are left out by the owner's decision,
  2026-12-23: catching them takes new unsafe code, and the count must not rise. The version that caught them on Linux
  stays unmerged on the branch `rust-base1-crash`.

## Orders with a place outside the map

- The map is a diamond in a square grid. `kMessageHackANewUnit` (0x6b, the cheat window's unit) with a place off the
  diamond ended the process for submarines and sea animals, which are put at the water's height there. It is refused
  where the messages are read (`netmsg::named::claim`), with the one line that a refused order has in the game log.
- The host takes this message from its own machine alone (`netmsg::session::players_send`), and the cheat window tests the
  tile before it sends. So no game was seen to get there.
- The other orders with a place take one outside without harm. They look for the tile themselves, and a move ends at the
  edge of the map. `crates/ee_sim/tests/standalone_places.rs` plays all of them, for each kind of unit, on a map of the
  game's shape.
- The scripted editor's `place` puts a unit only where the map has a tile, and otherwise says so
  (`refused: the map has no tile at ...`).

## Numbers of the screens (ee_game, batch 32)

- A screen is a `ScreenId`. Its form's number in the database stands once, in `ScreenId::toolkit_form`, and is used
  only where a number is the contract: the live tests' files, EE-SIM's output, a mod's scripts, the control tables.
- A control or a change of a screen is an enum of that screen (`Control`, `Flag`, `Tab` and so on). `from_number` and
  `number` stand at the same edges.
- Strings are named by `ee_base::string_ids`. No screen keeps its own copy of a string's number.
- The original's recordings (the `golden_*.txt` files) speak in numbered operations. Their numbers are test code
  (`ui_host/screen_numbers.rs`).
- The game summary no longer carries the original's form beside the new screen. Its recording is compared with the
  screen itself (`iced_ui/post_game_recording_tests.rs`); the head of `golden_post_game.txt` says which lines were left
  out and why.
- The game's main form has one `Control` and one `Background` (`iced_ui/hud/controls.rs`): the panels, the HUD's model
  and the screen all take them. A mod's button is `Control::Mod(index)`. The number of a control the tables have and no
  code uses is kept in `Control::Unused`.
- What plays a computer's seat is a `ComputerEngine` (`ee_sim::ai::seat`): `Classic`, `Random` or `Listed(entry)`, in the
  options, the lobby, the menus and the editor. Its number is made where it is saved, sent or read by EE-SIM and the live tests.
- Left: `app/camera.rs`.

## Results, not status numbers (ee_game, batch 33)

- A campaign's progress is one list of completed scenarios (`CampaignProgress`), its functions return a `Result`, and
  the host of numbered operations behind them is gone.
- A map tile's load, save and dump work on the `World`'s tile; the trait with one implementation is gone.
- The preloader says whether it took a message, and the loads of the db tables, the media tables, the ambient sounds,
  the calamities and the tech tree return `Result`.
- An event of the interface returns nothing. Its number went back through every dispatcher, and nobody read it. The
  recorded cases of the original's screens still have their `result` lines; the replays skip them.
- The original's own box selection, right drag, frame and minimap drawing, which only their recordings ran, are gone.
- The scenario editor's first rows and tool bar buttons are `FirstRow` and `ToolbarAction`.
- The graphics quality is a `Quality` with its preset, and a detail level a `DetailLevel` (`menu/settings.rs`), for the form
  and the screen alike. EE-SIM's lobby choices name the lobby's `Control`; a `--lobby` number of no control is refused.
- [Batch 37](#player-statistics-and-worker-messages-batch-37) introduced `Statistic`. Batches 38, 40 and 41 carried
  the file and timing errors through `SaveIo`, physics and the civilization builder.

## Graphics and form controls (batch 35)

The rest of `rust-base1-left` joined in 163a8fee5b. Settings use `Quality` and `DetailLevel` through the form
and the screen. The loading screen, the save form and the name box each define their control numbers in one
place. EE-SIM validates the control in `--lobby` and reports an unknown number to the caller.

The settings tour and both editors passed on Linux. See the [batch checks](modernization-passes.md#batch-35).

## Player statistics and worker messages (batch 37)

A player's 31 series now have one type, [`Statistic`](../../crates/ee_sim/src/units/players/player_stats.rs).
The simulation, scenario conditions and match reports use the same names. The file and script interfaces
keep the original numbers. Series zero is a real variable. A unit or a resource with no corresponding
statistic maps to `None`. Tests check the reserved series and the stock order separately.

[`MessageThread<M>`](../../crates/ee_base/src/ts/thread.rs) owns the requests it queues. The loader and
physics worker each accept their own messages. Removing a request returns `None` when the queue is
empty. A producer may post between publication and startup. The worker keeps those requests in order,
including a barrier or a request to quit. Dispatch runs outside the queue lock so an event handler can
post a follow-up request.

## Save errors (batch 38)

[`SaveIo`](../../crates/ee_sim/src/units/saving/save_prim.rs) returns `fs::Result<()>` for a field and a
typed result for a byte count. The sections that use it propagate the file error directly. Older game
interfaces still convert a result to the numeric status at the boundary. A malformed record and a failed
file operation keep their distinct errors.

A read into an existing field can change only the first few bytes. It must leave the rest of that field
alone. Use `read_word` only when the whole value will be discarded on error. Tests cover a partial
level, a group member or destination in progress, the three reads of a rule header, and the map sections
that finish writing after the first error. The order and widths of the fields on disk are unchanged.

## Physics timing and save errors (batch 40)

[Physics](../../crates/ee_game/src/rts/physics.rs) distinguishes a signalled event from a timeout.
A start returns the timer or the thread it created. A timeout stops the old timer, tries to start a
new one and waits for a signal before running another tick. A zero millisecond system interval still
uses the platform minimum. It stays zero in the file.

The physics record and the multiplayer counters return file errors directly. Loading a running game
always tries to restart the timer. A failed read wins over that attempt, including when the timer
also fails. The test for a truncated record used to report success after a successful restart.
The ticker now also rejects a nonpositive or nonfinite duration and a zero tick rate. Timing fields
are checked together before publishing the rate. The order and widths on disk are unchanged.

## Civilization file and builder errors (batch 41)

The campaign, builder and player choice use the [same file loader](../../crates/ee_game/src/civilization/civ_load.rs).
It tries the game directory before the user's. Each attempt keeps the legacy handling of partially
read upgrades. If both attempts fail the original error survives. Test recordings keep the numbers
from the original file operations.

[Builder events](../../crates/ee_game/src/civilization/civ_builder.rs) distinguish a missing file,
an unavailable selection, a reserved name, missing text and a pause failure. A failed load leaves the
current edit, upgrades and points alone. A failed save title update leaves the next accepted name in
save mode. A builder that finds the game already paused leaves that pause in place on close.

## Workspace lints (batch 42)

Sixteen of the 21 crates use the workspace rule that forbids unsafe code. It covers their tests,
examples and binaries as well as their libraries. The platform and Lua bindings retain their own
policies. The game denies unsafe code with local exceptions for the legacy symbols. The data library
still forbids unsafe code. A separate startup benchmark in that package measures allocations.

Clippy found the same 1,454 redundant casts on Linux and the Windows target. The cleanup preserves
the integer conversions that change width or signedness. At the end of this pass no Rust source file
in the workspace suppresses `unnecessary_cast` or `useless_conversion`. Removing stale argument-count
exceptions and passing typed data reduced the lines mentioning `too_many_arguments` from 182 to 144.
This count includes scopes covering multiple functions.

- The physics model passes the speed inputs together. It still reads the waypoint count after choosing a mode.
- The map loader takes one file version and one tile coordinate. A generator returns the start position
  or `None` when the caller must use the origin.
- The renderer reads the player and yaw from the frame. A message builds its camera move before dispatch.
  A test pins the turn angle to the same floating-point bits.

## Redirecting the game logs (batches 78 and 79)

There are two owners on Windows. `ee_base` installs the process handle for the game log.
`ee_game_platform` redirects descriptor 2 in the C runtime while EE-SIM plays each game in
a batch. Changing one does not redirect the other.

In the first case the file lends its handle to `SetStdHandle`. On error the file closes.
On success the process keeps the handle until it exits. A Windows test rejects an exclusive
handle and checks that the file is free again. A child process also checks the bytes written
to a log with a non-ASCII name, without redirecting the test runner.

EE-SIM keeps the saved descriptor for the end of the batch game. Paths on Windows go
through the wide file API. The fixture and driver now choose standard output or standard
error by name. The child test checks both redirection and restoration. The platform changes
passed Clippy on Linux and for Windows and macOS. The rejection test requires Windows.
