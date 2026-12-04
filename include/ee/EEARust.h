#ifndef EE_EEARUST_H
#define EE_EEARUST_H
#include <stdint.h>
#include <vector>
#include "lle/LowLevelEngine.h"
#include "rust/base/records.h"
#include "rust/base/time.h"
#include "rust/game/records.h"
#include "rust/game/screens.h"
struct TMPoll {
    TMPoll(unsigned long d, unsigned long u, bool s) { ee_time_poll_init(&mState, (uint32_t)d, (uint32_t)u, s); }
    bool GetIsRunning() const { return ee_time_poll_is_running(&mState); }
    void Start() { ee_time_poll_start(&mState); }
    void Stop() { ee_time_poll_stop(&mState); }
    unsigned long Poll() { return ee_time_poll_poll(&mState); }
    EeTimePoll mState;
};
class EEAction : public UReferenceCounter {
public:
    EEAction(bool inFlag = false, uintptr_t inKind = URefKind<EEAction>(EeRefKind::Action)) : UReferenceCounter(inKind), mIsUndoable(inFlag), mClass(kEEActionRust) {}
    enum : unsigned char { kEEActionRust = 0, kEEActionLobbyCall = 1, kEEActionSimStep = 2 };
    bool mIsUndoable;
    unsigned char mClass;
};
class EEARust : public EEAction, public EeScreensGaFields {
public:
    explicit EEARust(uint32_t inKind) : EEAction(false, URefKind<EEARust>(EeRefKind::ActionRust)), EeScreensGaFields(), mPoll(10, 0, false) { ee_screens_ga_init(this, inKind); }
    ~EEARust() { ee_screens_ga_free(this); }
    GE2DPoint mPoint;
    GERectangle mEdges;
    TMPoll mPoll;
    UWideString mText, mPlayerName, mGameName;
    UString mFileName, mDescription, mName;
    UWideString mDetectedName;
    std::vector<unsigned long> mPlayers;
};
struct EEAResetAllPlayerInfo : EEARust { EEAResetAllPlayerInfo(std::vector<unsigned long> p) : EEARust(EE_SCREENS_GA_RESET_PLAYERS) { mPlayers = p; } };
extern GETransformation gMiniMapTransformation;
#endif
