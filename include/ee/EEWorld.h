// EEWorld.h: gWorld (plain fields in Rust records EeRtsWorldFields and EeWorldFields).
#ifndef EE_EEWORLD_H
#define EE_EEWORLD_H
#include "rust/sim/records.h"
#include "ee/EECameraControl.h"
#include "ee/EEGameOptions.h"

class EEUnit;
typedef EEUnit RTSUnit;
struct RTSDummyUnit { RTSUnit* mFirst = NULL; };
class EEVoting : public EeAppVoting { public: EEVoting() : EeAppVoting{} {} };

class EEWorld : public EeRtsWorldFields, public EeWorldFields {
public:
    EEWorld();
    ~EEWorld();
    EEPlayer* GetPlayer(unsigned long inIndex) const { return this->mPlayers[inIndex]; }
    RTSDummyUnit mUnits;
    EEGameOptions mGameOptions;
    EEGameOptions mLobbyOptions;
    EECameraControl mCameraControl;
    EEVoting mVoting;
};

extern EEWorld gWorld;
#endif
