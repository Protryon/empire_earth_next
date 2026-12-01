// C:\EEX\Empire Earth\Communications\EEClient.h (RECONSTRUCTION; file name inferred). The game's lock-step client
// (RTTI EEClient > NESynchronousClient; vtable 0x43d054; ctor 0xb71e1; sizeof 0xfc: `new` 0xfc at 0x21ac). Layout from
// the ctor and 0xb8418; provisional names unless an assert names them.
// Requires lle/NESynchronousClient.h.
#ifndef EE_EECLIENT_H
#define EE_EECLIENT_H

#include "rust/game/records.h"
#include "rust/sim/records.h"
#include "rust/game/gamecpp.h"
#include "lle/NESynchronousClient.h"

// The plain tail (mHasLeftGame .. mWasBooted) is the Rust record EeClientFields (ee_sim records.rs), the second base.
class EEClient : public NESynchronousClient, public EeClientFields {
public:
    // Creates the game client: no lobby slot yet, server migration allowed, fast selection reset, its lock created
    // (gamecpp session_objs.rs)
    EEClient() : NESynchronousClient(ee_gamecpp_client_game_host) { ee_gamecpp_client_init(this); }
    // Destroys the client, stopping its threads and releasing the fast-selection lock
    // 0xb7278 (??_G 0xb725c; port: not virtual: gCommunications is deleted by its kind, ee/EECommunications.h)
    ~EEClient() { ee_gamecpp_client_drop(this); }
    // (ExecuteRemovePlayer +0x04 0xb7722 and the engine's calls out to the game, the original's slots +0x24..+0x58:
    // gamecpp session_objs.rs remove_player and ee_gamecpp_client_game_host)

    TSCriticalSection* mFastSelectionLock;  // +0xdc (named by the ctor's assert)
};
// the lock where gamecpp session_objs.rs ClientObject reads it: after the record (no vtable)
static_assert(sizeof(NESynchronousClient) == 3 * sizeof(void*)
                  && offsetof(EEClient, mFastSelectionLock) == (3 * sizeof(void*) + sizeof(EeClientFields) + 7) / 8 * 8,
              "gamecpp session_objs.rs ClientObject");

#endif
