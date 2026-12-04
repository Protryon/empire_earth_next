// EEARust.h
#ifndef EE_EEARUST_H
#define EE_EEARUST_H
#include <stdint.h>
#include <vector>
#include "ee/EEAction.h"
#include "lle/TMPoll.h"
#include "rust/game/records.h"
#include "rust/game/screens.h"

class EEARust : public EEAction, public EeScreensGaFields {
public:
    explicit EEARust(uint32_t inKind) : EEAction(false, URefKind<EEARust>(EeRefKind::ActionRust)), EeScreensGaFields(), mPoll(10, 0, false)
    {
        ee_screens_ga_init(this, inKind);
    }
    ~EEARust() { ee_screens_ga_free(this); }
    void Execute(float x, float y, bool m, unsigned long mod, bool r, float f, bool fm) { ee_screens_ga_click_execute(this, x, y, m, (uint32_t)mod, r, f, fm); }

    GE2DPoint mPoint;
    GERectangle mEdges;
    TMPoll mPoll;
    UWideString mText, mPlayerName, mGameName;
    UString mFileName, mDescription, mName;
    UWideString mDetectedName;
    std::vector<unsigned long> mPlayers;
};

class EEAAddChatMessage : public EEARust {
public:
    EEAAddChatMessage(const UWideString& inText, bool inFromLocalPlayer) : EEARust(EE_SCREENS_GA_CHAT) { this->mText = inText; this->mFromLocalPlayer = inFromLocalPlayer; }
};
class EEAJoinOrHostAGame : public EEARust {
public:
    EEAJoinOrHostAGame(long inMode, const UWideString& inPlayerName, const UWideString& inGameName) : EEARust(EE_SCREENS_GA_JOIN) { this->mJoinMode = (int32_t)inMode; this->mPlayerName = inPlayerName; this->mGameName = inGameName; }
};
class EEAMouseClick : public EEARust { public: EEAMouseClick(uint32_t inKind = EE_SCREENS_GA_MOUSE_CLICK) : EEARust(inKind) {} };
class EEAResetAllPlayerInfo : public EEARust { public: EEAResetAllPlayerInfo(std::vector<unsigned long> inPlayers) : EEARust(EE_SCREENS_GA_RESET_PLAYERS) { this->mPlayers = inPlayers; } };
class EESEAQuickSaveLoad : public EEARust { public: EESEAQuickSaveLoad(const UString& inName) : EEARust(EE_SCREENS_GA_EDITOR_QUICK) { this->mName = inName; } };
class EESEAMouseClick : public EEAMouseClick { public: EESEAMouseClick(uint32_t inKind = EE_SCREENS_GA_EDITOR_CLICK) : EEAMouseClick(inKind) {} };
class EESETSAMouseClick : public EESEAMouseClick { public: EESETSAMouseClick() : EESEAMouseClick(EE_SCREENS_GA_TRIGGER_CLICK) {} };
class EESEALasso : public EEARust { public: EESEALasso(uint32_t inKind = EE_SCREENS_GA_EDITOR_LASSO) : EEARust(inKind) {} };
class EESEAPaint : public EEARust { public: EESEAPaint() : EEARust(EE_SCREENS_GA_EDITOR_PAINT) {} };
class EESEAPaintRust : public EESEAPaint { public: EESEAPaintRust(uint32_t inKind, int32_t inA = 0, int32_t inB = 0) { this->mPaint = ee_screens_sea_paint_new(inKind, inA, inB); } };
class EESEARust : public EEARust {
public:
    EESEARust(uint32_t inKind, void* inObject = 0, int32_t inA = 0, int32_t inB = 0, int32_t inC = 0, int32_t inD = 0) : EEARust(EE_SCREENS_GA_EDITOR_WHOLE)
    {
        this->mAction = ee_screens_sew_new(static_cast<EEAction*>(this), inKind, inObject, inA, inB, inC, inD);
        ee_screens_sew_begin(this->mAction);
    }
};

extern GETransformation gMiniMapTransformation;
#endif
