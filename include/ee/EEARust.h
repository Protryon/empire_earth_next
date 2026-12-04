#ifndef EE_EEARUST_H
#define EE_EEARUST_H
#include <stdint.h>
#include <vector>
#include "lle/LowLevelEngine.h"
#include "rust/base/records.h"
#include "rust/base/time.h"
#include "rust/game/records.h"
#include "rust/game/screens.h"
class EEMessage;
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
    void Execute(float x, float y, bool mv, unsigned long mod, bool rot, float fac, bool fm) { ee_screens_ga_click_execute(this, x, y, mv, (uint32_t)mod, rot, fac, fm); }
    void SetMessage(EEMessage* m) { this->mMessage = m; }
    GE2DPoint mPoint;
    GERectangle mEdges;
    TMPoll mPoll;
    UWideString mText, mPlayerName, mGameName;
    UString mFileName, mDescription, mName;
    UWideString mDetectedName;
    std::vector<unsigned long> mPlayers;
};
struct EEAAddChatMessage : EEARust { EEAAddChatMessage(const UWideString& t, bool l) : EEARust(EE_SCREENS_GA_CHAT) { mText = t; mFromLocalPlayer = l; } };
struct EEAJoinOrHostAGame : EEARust { EEAJoinOrHostAGame(long m, const UWideString& p, const UWideString& g) : EEARust(EE_SCREENS_GA_JOIN) { mJoinMode = (int32_t)m; mPlayerName = p; mGameName = g; } };
struct EEAMouseClick : EEARust { EEAMouseClick(uint32_t k = EE_SCREENS_GA_MOUSE_CLICK) : EEARust(k) {} };
struct EEAResetAllPlayerInfo : EEARust { EEAResetAllPlayerInfo(std::vector<unsigned long> p) : EEARust(EE_SCREENS_GA_RESET_PLAYERS) { mPlayers = p; } };
struct EESEAQuickSaveLoad : EEARust { EESEAQuickSaveLoad(const UString& n) : EEARust(EE_SCREENS_GA_EDITOR_QUICK) { mName = n; } };
struct EESEAMouseClick : EEAMouseClick { EESEAMouseClick(uint32_t k = EE_SCREENS_GA_EDITOR_CLICK) : EEAMouseClick(k) {} };
struct EESETSAMouseClick : EESEAMouseClick { EESETSAMouseClick() : EESEAMouseClick(EE_SCREENS_GA_TRIGGER_CLICK) {} };
struct EESEALasso : EEARust { EESEALasso(uint32_t k = EE_SCREENS_GA_EDITOR_LASSO) : EEARust(k) {} };
struct EESEAChangeLoadText : EEARust { EESEAChangeLoadText() : EEARust(EE_SCREENS_GA_LOAD_TEXT) {} void Post(const UWideString& inText); };
struct EESEAPaint : EEARust { EESEAPaint() : EEARust(EE_SCREENS_GA_EDITOR_PAINT) {} };
struct EESEAPaintRust : EESEAPaint { EESEAPaintRust(uint32_t k, int32_t a = 0, int32_t b = 0) { mPaint = ee_screens_sea_paint_new(k, a, b); } };
struct EESEARust : EEARust {
    EESEARust(uint32_t k, void* o = 0, int32_t a = 0, int32_t b = 0, int32_t c = 0, int32_t d = 0) : EEARust(EE_SCREENS_GA_EDITOR_WHOLE)
        { mAction = ee_screens_sew_new(static_cast<EEAction*>(this), k, o, a, b, c, d); ee_screens_sew_begin(mAction); }
};
extern GETransformation gMiniMapTransformation;
bool EEIsValidName(const UWideString& inName);
#endif
