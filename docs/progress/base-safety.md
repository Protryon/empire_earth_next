# Unsafe code, errors and panics in the base crates

Lane `safety1`, December 21, 2026, from `5ddfb5eebf`. It covers `ee_base`, `ee_game_platform`, `ee_data`, `ee_net`, `ee_net_tcp` and `ee_models`.

## Unsafe audit

`python -I tools/port/unsafe_census.py`, at the base and after:

| Crate | Blocks before | Blocks after | All unsafe before | All unsafe after |
| --- | ---: | ---: | ---: | ---: |
| ee_base | 38 | 27 | 40 | 28 |
| ee_game_platform | 19 | 19 | 21 | 21 |
| ee_lua (accepted, not reviewed) | 5 | 5 | 13 | 13 |
| Workspace | 62 | 51 | 83 | 71 |

No block moved to another crate: the 11 are gone. `ee_data`'s five unsafe items are the counting allocator of the `ee_data_startup` tool. The libraries of `ee_data`, `ee_net`, `ee_net_tcp` and `ee_models` forbid unsafe code.

### Removed from ee_base

| Was | Blocks | Now |
| --- | ---: | --- |
| `game_file.rs` `MappedFile`: `mmap`, `MapViewOfFile`, the slice, the unmap (and an `unsafe impl Send`) | 4 | The open archive is read into memory. The mapping was unsound: another program can write or shorten the file under the `&[u8]`. |
| `message.rs` `getuid` | 1 | `rustix::process::getuid` |
| `thread.rs` `gettid`, `setpriority` (Linux) | 2 | `rustix::thread::gettid`, `rustix::process::setpriority_process` |
| `message.rs` `CoUninitialize` | 1 | Deleted: no caller, and no start it was paired with |
| `message.rs` machine id: the volume serial, `gethostuuid` | 2 | Deleted: only its own test called it |
| `message.rs` `CreateMutexA` | 1 | Deleted: Windows uses `ee_game_platform::claim_instance`, where the test now is |

`rustix` 1.1.6 was already in `Cargo.lock` through `gethostname`. It is now also a direct dependency of `ee_base` on Linux and macOS.

### Kept in ee_base

All were found sound. "Platform call" means that neither std nor a locked crate offers the call with the same behaviour.

| Place | Blocks | Verdict |
| --- | ---: | --- |
| `error/mod.rs` breakpoint instruction | 1 | `std::arch::breakpoint` is still unstable in Rust 1.99.1. Replace it when it is stable. |
| `net_info.rs` `getnameinfo` (POSIX, Windows) | 2 | Platform call. The note now covers the lengths and the unused service. |
| `message.rs` `GetUserDefaultLangID`, `MessageBoxA`, `OutputDebugStringA` | 3 | Platform calls |
| `message.rs` `SetStdHandle` | 1 | Block now holds the one Windows call. The POSIX half uses `rustix::stdio::dup2_stderr`. |
| `time.rs` `timeBeginPeriod`, `timeEndPeriod`, `GetLocalTime` | 3 | Left as they are: the test harness depends on these exact calls. |
| `time.rs` `localtime_r` | 1 | Platform call |
| `game_file.rs` `FindFirstFileA`, `FindNextFileA`, `FindClose` (and an `unsafe impl Send`) | 3 | `std::fs::read_dir` gives neither short names nor the ANSI pattern rules. The handle has one owner. |
| `udp.rs` `WSAIoctl` | 1 | `socket2` has no `SIO_UDP_CONNRESET` |
| `native.rs` the lent `MSG`, `PostMessageW` | 2 | winit's message hook gives a raw pointer |
| `window.rs` Dock icon (macOS) | 1 | `objc2-app-kit` marks the setter unsafe |
| `thread.rs` thread priority (macOS, Windows), COM start and end | 5 | Platform calls. The COM pair stays on one thread. |
| `fp.rs` `_controlfp`, `fegetround`, `fesetround` | 4 | See below |

The census counts one more in tests: `config_tests.rs` compares our integer reader with C's `strtoll`.

`fp::set_rounding(mode)` was a safe function that could set a mode under which Rust's arithmetic is undefined. Every caller passed 0. The public function is now `fp::round_to_nearest()`. The unit test still sets the other modes through the private function.

### December 24: from 25 blocks to 16

| Was | Blocks | Now |
| --- | ---: | --- |
| `game_file.rs` `FindFirstFileA`, `FindNextFileA`, `FindClose` | 3 | Deleted. The search that Linux and macOS use reads the directory on Windows too, so all sort alike. It also mends a fault found by reading: the Windows calls gave a name in the code page of the machine, and everything else takes a path for UTF-8, so a save, scenario or campaign with a letter outside ASCII was not listed, or was listed and could not be opened. |
| `net_info.rs` `getnameinfo` | 2 | Deleted. It ran when a name did not resolve and was a dotted address, which resolves unless spaces stand around it, and it then refused an address without a name. Now the address is read first. |
| `fp.rs` `_controlfp(0, 0)`, `fegetround` | 2 | Deleted. `round_to_nearest` sets the mode without asking for it first. |
| `error/mod.rs` breakpoint instruction | 1 | Deleted. `abort` follows it and stops in a debugger as well. On Linux and macOS the trap ended the process before the report of an abort (EE-SIM's stack) was written. |
| `thread.rs` `SetThreadPriority` for another thread (Windows) | 1 | Deleted: a thread gives itself its priority (base-globals.md) |
| `config_tests.rs` `strtoll`, a test | 1 | The numbers that it gave stand in the test |

What is left, all of it calls that neither std nor a crate in the lock file offers: `MessageBoxA`, `OutputDebugStringA`,
`GetUserDefaultLangID`, `SetStdHandle`; `timeBeginPeriod`, `timeEndPeriod`, `GetLocalTime`, `localtime_r`; the priority of the
calling thread on Windows and macOS; `WSAIoctl`; `_controlfp`, `fesetround`; the Dock icon; and `CoInitialize`, `CoUninitialize`
around each thread. That pair may be needless, since the libraries for sound and file dialogs start COM themselves. It takes
a run on Windows without it to know.

### Kept in ee_game_platform

| Place | Blocks | Verdict |
| --- | ---: | --- |
| `fault.rs` install, POSIX handler and install, sanitizer lookup | 4 | Sound for memory. The handlers build a symbol table, which allocates: a fault inside the allocator can hang the report. Test and simulation runs only. |
| `locale.rs` `setlocale` | 1 | Sound while no other thread changes the locale. It runs once at startup. |
| `splash.rs` the splash window | 1 | One long block of window calls on one thread. Splitting it would raise the count without narrowing what must be trusted. |
| `stdio.rs` the C runtime's descriptor 2 and streams | 7 | On Windows the C runtime owns descriptor 2 apart from std's handle, so std cannot replace these. |
| `windows.rs` COM pair, `CreateMutexA`, `GetModuleHandleW`, `LoadLibraryW` | 5 | Platform calls. The `LoadLibraryW` note now stands at its block; only the test profile has it. |
| `windows.rs` `Sleep(1)` | 1 | Left as it is: the harness finds it by its return address. |

The window procedure and the Windows fault handler are `unsafe extern` functions. Both now state their contract.

## Real bugs found

Each has a test. "Reproduced" means that the failure was seen without the fix.

| Input | Fault | Fix | Reproduced |
| --- | --- | --- | --- |
| Network: the 255th sender | It got number 0xfe, the server's own slot, so its messages counted as the server's | Joins stop at 254 clients | yes |
| Network: a failed file transfer read | The last read's byte count was added again | A failed read counts nothing | yes |
| glTF: thousands of nested mesh nodes | Stack overflow | At most 64 levels (the game's models have 2) | yes |
| glTF: an accessor without a view, or a vertex table with a large number | Memory for up to 4 billion elements | At most 2^28 elements; the table is bounded by the vertex count | no |
| Save or archive: string length 0xffffffff | Slice past the buffer, a panic | An error | no |
| Save or archive: a large length, table or unpacked size | Up to 4 GB allocated before a byte was read | Read in 64 KB pieces; an unpacked size over 518 times the data is refused | no |
| db text: a civbuilder attribute of level 0 or below | Panic while compiling dbcivilization | A table error with its line | yes |
| db text: the column `parents[4294967295]` | Every element before it was built | A table error | no |
| db text: a row count whose records do not fit in memory | The process ended | "bad allocation", as for the row list | no test |
| JPEG: a header that claims 65500 x 65500 pixels | Many GB allocated | At most 2^30 samples, the PNG reader's limit | no |

The PNG reader, the YAML reader (at most 64 levels), the CSV reader, `config.yaml`, the LAN discovery messages and the binary table codecs were read and needed no change.

## Errors

These replace numbers, texts and `()`: `SocketError` and `ProtocolError` (network plug-in), `SeatError`, `LlmError`, `GltfError`, `DclError`, `CompressionError`, `JpegError`, `LanguageError`, `yaml::WriteError`, and in `ee_data` `InputError`, `QuotingError` and `Failure`. Each implements `std::error::Error` by hand. Numbers stay where a file, the wire or a golden holds them, converted at that edge. The texts that users and tools see are unchanged, except that a language folder that cannot be listed now names the folder.

One result did change: a packed member with an impossible size gives the compression error. It gave "failed", or a file padded with zeros.

## What remains

- The network client's `pr_*` calls and its host trait still return the engine's `i32` status. The recorded goldens hold those numbers.
- `fs/effect_file.rs` returns `i32` to about 50 files of `ee_render`, outside this lane.
- One host can take all 254 client places, and a hostile relay peer can grow its inbox without a limit.
- `EE_model`'s `lod0Ranges` can still ask for a table of up to 3.2 GB.
- `net/recplay.rs` trusts a recording's sizes. The game does not use playback.
- Decoding of the game's own messages is in `ee_sim/src/netmsg`, outside this lane. The font reader (`plat_ui`) was not reviewed.

## Checks

- `python -I tools/rust_build.py gate` does not pass, for two reasons that the base commit has too:
  - With `CARGO_INCREMENTAL=0` it stops at `resolved_backtrace_includes_readable_symbol_without_map` (`ee_game_platform`). The test also fails with that crate's base sources. Debug builds without incremental compilation use 16 codegen units, and the test's private function then has no symbol. It passes with `CARGO_PROFILE_DEV_CODEGEN_UNITS=256`.
  - With that setting, 10,543 tests pass, none fail and 8 are ignored, and the standalone replay runs. Clippy then stops at `ee_render/src/gfx/effect_farm_tests.rs:407` (`field_reassign_with_default`), a file this lane did not change.
- The rest of the gate, run on its own: clippy with `-D warnings --keep-going` finds only that error, and `cargo fmt --all -- --check` is clean.
- `python -I tools/port/unsafe_census.py --ratchet 5ddfb5eebf`: `unsafe ratchet: PASS`.
- `python -I tools/eedata/eedata.py cppgate`: `PASS`; the 39 tables' content dumps are identical.
- `python -I tools/eedata/eedata.py check`: `FAIL`, for `dbworld.csv` alone: the population cap raised in `2259d7aa25` differs from retail. This lane changed nothing in `data` or `tools`.
- Linux and macOS (`x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`): `cargo clippy --all-targets` is clean for `ee_base` and `ee_game_platform`, and `cargo check --all-targets` for `ee_data`, `ee_net_tcp` and `ee_models`. Nothing was run there. `ee_net` is unchecked: its `ring` dependency needs a C compiler for the target.
- Not run: the game builds, the oracle, the captures and `gates.sh`.
