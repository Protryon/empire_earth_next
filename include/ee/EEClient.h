// C:\EEX\Empire Earth\Communications\EEClient.h (RECONSTRUCTION; file name inferred). The game's lock-step client
// (RTTI EEClient > NESynchronousClient; vtable 0x43d054; ctor 0xb71e1; sizeof 0xfc: `new` 0xfc at 0x21ac). Layout from
// the ctor and 0xb8418; provisional names unless an assert names them.
// Requires lle/NESynchronousClient.h.
#ifndef EE_EECLIENT_H
#define EE_EECLIENT_H

#include "rust/game/records.h"
#include "rust/sim/records.h"
#include "lle/NESynchronousClient.h"

// The plain tail (mHasLeftGame .. mWasBooted) is the Rust record EeClientFields (ee_sim records.rs), the second base.
class EEClient : public NESynchronousClient, public EeClientFields {
public:
    // Creates the game client: no lobby slot yet, server migration allowed, fast selection reset, its lock created
    EEClient();
    // Destroys the client, stopping its threads and releasing the fast-selection lock
    // +0x00 0xb7278 (??_G 0xb725c)
    virtual ~EEClient();
    // A player's removal: the host's starts the server migration, ours cancels the game, another's is announced
    virtual void ExecuteRemovePlayer(unsigned char inPlayer, bool inWasBooted, bool inPlayerIsOOS, bool inGameIsExiting);   // +0x04 0xb7722
    // WON lobby/net 43: the engine's calls out to the game (the original's vtable 0x43d054 slots +0x24..+0x58; the
    // bodies were EEClient.cpp's), each one statement on the Rust session or the tail; it, the constructor, the
    // destructor and ExecuteRemovePlayer are EEServer.cpp's (the Rust function headers stay out of this header)
    static ptrdiff_t Host(void* inClient, EeNetClOp inOp, size_t a, size_t b, size_t c, size_t d);

    TSCriticalSection* mFastSelectionLock;  // +0xdc (named by the ctor's assert)
};

#endif
