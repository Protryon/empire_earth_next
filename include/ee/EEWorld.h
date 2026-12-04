// EEWorld.h: gWorld layout (Rust-constructed in ee_game::gamecpp::global_objects).
#ifndef EE_EEWORLD_H
#define EE_EEWORLD_H
#include "rust/sim/records.h"
#include "rust/game/records.h"
#include "ee/EEGameOptions.h"

class EEUnit;
typedef EEUnit RTSUnit;
struct RTSDummyUnit { RTSUnit* mFirst; };
class EECameraControl : public EeAppCameraFields { public: EECameraControl() = delete; };
class EEVoting : public EeAppVoting { public: EEVoting() = delete; };

class EEWorld : public EeRtsWorldFields, public EeWorldFields {
public:
    EEWorld() = delete;
    ~EEWorld() = delete;
    RTSDummyUnit mUnits;
    EEGameOptions mGameOptions;
    EEGameOptions mLobbyOptions;
    EECameraControl mCameraControl;
    EEVoting mVoting;
};

extern EEWorld gWorld;
#endif
