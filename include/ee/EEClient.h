// EEClient.h
#ifndef EE_EECLIENT_H
#define EE_EECLIENT_H
#include "rust/game/records.h"
#include "rust/sim/records.h"
#include "rust/game/gamecpp.h"
#include "lle/NESynchronousClient.h"

class EEClient : public NESynchronousClient, public EeClientFields {
public:
    EEClient() : NESynchronousClient(ee_gamecpp_client_game_host) { ee_gamecpp_client_init(this); }
    ~EEClient() { ee_gamecpp_client_drop(this); }

    TSCriticalSection* mFastSelectionLock;  // +0xdc (named by the ctor's assert)
};
static_assert(sizeof(NESynchronousClient) == 3 * sizeof(void*)
                  && offsetof(EEClient, mFastSelectionLock) == (3 * sizeof(void*) + sizeof(EeClientFields) + 7) / 8 * 8,
              "gamecpp session_objs.rs ClientObject");
#endif
