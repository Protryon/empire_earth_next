// C:\EEX\Empire Earth\Communications\EEClient.h (RECONSTRUCTION; file name inferred). The game's lock-step client
// (RTTI EEClient > NESynchronousClient; vtable 0x43d054; ctor 0xb71e1; sizeof 0xfc: `new` 0xfc at 0x21ac). Layout from
// the ctor and 0xb8418; provisional names unless an assert names them.
// Requires lle/NESynchronousClient.h.
#ifndef EE_EECLIENT_H
#define EE_EECLIENT_H

#include "rust/game/gamecpp.h"
#include "rust/sim/netmsg.h"
#include "lle/NESynchronousClient.h"

extern unsigned long& gNetworkAdapter;   // 0x5308a0 (ee/EmpireEarth.h): the client's connect timeout

class EEClient : public NESynchronousClient {
public:
    // Creates the game client: no lobby slot yet, server migration allowed, fast selection reset, its lock created
    EEClient() : NESynchronousClient(EEClient::Host) { ee_gamecpp_client_init(this); }
    // Destroys the client, stopping its threads and releasing the fast-selection lock
    // +0x00 0xb7278 (??_G 0xb725c)
    virtual ~EEClient() { ee_gamecpp_client_drop(this); }
    // A player's removal: the host's starts the server migration, ours cancels the game, another's is announced
    // +0x04 0xb7722
    virtual void ExecuteRemovePlayer(unsigned char inPlayer, bool inWasBooted, bool inPlayerIsOOS, bool inGameIsExiting)
        { ee_gamecpp_session(this, false, EE_NETMSG_SESS_DO_REMOVE, inPlayer, inWasBooted, inPlayerIsOOS, inGameIsExiting, NULL, NULL); }

    // WON lobby/net 43: the engine's calls out to the game (the original's vtable 0x43d054 slots +0x24..+0x58; the
    // bodies were EEClient.cpp's) answered here, each by its Rust (gamecpp session_objs.rs, client.rs)
    static ptrdiff_t Host(void* inClient, EeNetClOp inOp, size_t a, size_t b, size_t c, size_t d)
    {
        EEClient* self = As<EEClient>(inClient);
        auto Session = [self](uint32_t inWhat, size_t inA) { return ee_gamecpp_session(self, false, inWhat, (int64_t)inA, 0, 0, 0, NULL, NULL); };
        switch (inOp) {
        case EeNetClOp::CreateXferFile: {   // the local file of an incoming transfer (NULL: a short name, an unknown extension, the file there)
            UWideString theName(reinterpret_cast<char*>(a));
            return (ptrdiff_t)ee_gamecpp_client_xfer_file(&theName, (unsigned long)b);
        }
        case EeNetClOp::IsPlaybackRecordingSession: return self->mIsMigrating;   // a server migration in progress
        case EeNetClOp::ConnectTimeout: return (ptrdiff_t)gNetworkAdapter;      // the global at 0x5308a0
        case EeNetClOp::ClientSlot: return self->mUISlotNumber;                 // 0xff until the server accepts it
        case EeNetClOp::IgnoreConnectionTimeout: return self->mIgnoreConnectionTimeout;   // set once booted
        // 0 could not connect (back to the game list), 1 connecting, 4 connecting with retries
        case EeNetClOp::SetConnectionState: Session(EE_NETMSG_SESS_DO_CONNECTION_STATE, (size_t)(long)(int32_t)a); return 0;
        case EeNetClOp::HandleMessage: Session(EE_NETMSG_SESS_DO_CLIENT_MESSAGE, a); return 0;
        case EeNetClOp::HandleUserInput: Session(EE_NETMSG_SESS_DO_LOCAL_INPUT, a); return 0;
        case EeNetClOp::HandleConnectionLost: Session(EE_NETMSG_SESS_DO_CONNECTION_LOST, 0); return 0;
        case EeNetClOp::HandleStartGame: Session(EE_NETMSG_SESS_DO_START_GAME, 0); return 0;
        case EeNetClOp::HandleStopGame: return 0;
        case EeNetClOp::HandleConnectionTimeoutWarning: ee_gamecpp_client_timeout_warning((unsigned long)a); return 0;
        default: return NESynchronousClient::Host(inClient, inOp, a, b, c, d);
        }
    }

    TSCriticalSection* mFastSelectionLock;  // +0xdc (named by the ctor's assert)
    bool mHasLeftGame;                      // +0xe0 (the ctor clears it; set once the local player has left)
    unsigned char mUISlotNumber;            // +0xe1 (= 0xff)
    unsigned char mFastSelection[16];       // +0xe2 the last selection id of each player (indexed by player id)
    unsigned char mUF2;                     // +0xf2
    unsigned char mFastSelectionID;         // +0xf3 the local player's
    bool mIsExecutingSelection;             // +0xf4 (some selection messages execute twice when set)
    bool mIsMigrating;                      // +0xf5 (= false)
    bool mAllowServerMigration;             // +0xf6 (= true)
    bool mIgnoreConnectionTimeout;          // +0xf7
    bool mIsServerLost;                     // +0xf8
    bool mHasLoaded;                        // +0xf9
    bool mServerLostAfterLoading;           // +0xfa
    bool mWasBooted;                        // +0xfb
};

// the client's plain tail (gamecpp session_objs.rs EeGamecppClientTail): mHasLeftGame .. mWasBooted
static_assert(offsetof(EEClient, mUISlotNumber) - offsetof(EEClient, mHasLeftGame) == 1
                  && offsetof(EEClient, mUF2) - offsetof(EEClient, mHasLeftGame) == 18
                  && offsetof(EEClient, mIsExecutingSelection) - offsetof(EEClient, mHasLeftGame) == 20
                  && offsetof(EEClient, mWasBooted) - offsetof(EEClient, mHasLeftGame) == 27,
              "gamecpp session_objs.rs EeGamecppClientTail");

#endif
