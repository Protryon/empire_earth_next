// EEWorld.h: gWorld (plain fields in Rust records EeRtsWorldFields and EeWorldFields).
#ifndef EE_EEWORLD_H
#define EE_EEWORLD_H
#include <vector>
#include "rust/sim/records.h"

class ESChecksum;
class EEUnit;
typedef EEUnit RTSUnit;

struct RTSDummyUnit {
    RTSUnit* mFirst = NULL;
};
bool RTSIsDummyHead(const void* inLink);
template <class T> inline RTSDummyUnit* RTSDummyHead(T* inLink)
{
    return inLink != NULL && RTSIsDummyHead(inLink) ? reinterpret_cast<RTSDummyUnit*>(inLink) : NULL;
}

#include "ee/EEDbList.h"
#include "ee/EECameraControl.h"
#include "ee/EEGameOptions.h"

class EEVoting : public EeAppVoting {
public:
    EEVoting() : EeAppVoting{} {}
};

class EEEffectManager;
class EEGameState;
class EEGhostUnit;
class EEMap;
class EEPlayer;
class EEGameVariant;
extern EEDbList<EEGameVariant, EeDataList::GameVariants> gGameVariants;

class EEWorld : public EeRtsWorldFields, public EeWorldFields {
public:
    EEWorld();
    ~EEWorld();
    void GetChecksum(ESChecksum& ioChecksum);
    void GameSpeedChanged();
    EEPlayer* GetPlayer(unsigned long inIndex) const { return this->mPlayers[inIndex]; }
    EEMap* GetMap() { return this->mMap; }
    EEUnit* GetUnit(unsigned long inUnitID);
    EEPlayer* GetCurrentPlayer() { return this->mPlayers[this->mCurrentPlayer]; }
    float GetTimeOfDay() const { return this->mTimeOfDay; }
    EEGameVariant* GetGameVariant() { return gGameVariants[this->mGameOptions.mVariant]; }
    void CreateInfluenceTable(EEMap* inMap);
    void SetMap(EEMap* inMap);
    void CreateMiniMap(EEGameState* inState);
    EEEffectManager* GetEffectManager() { return this->mEffectManager; }

    RTSDummyUnit mUnits;                    // RTSWorld +0x14
    EEGameOptions mGameOptions;             // +0x110
    EEGameOptions mLobbyOptions;            // +0x51c
    EECameraControl mCameraControl;         // +0x9d0
    EEVoting mVoting;                       // +0xb5c
};

extern EEWorld gWorld;

#endif
