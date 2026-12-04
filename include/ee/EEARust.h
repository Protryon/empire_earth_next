// EEARust.h
#ifndef EE_EEARUST_H
#define EE_EEARUST_H
#include <stdint.h>
#include <vector>
#include "ee/EEAction.h"
#include "lle/TMPoll.h"
#include "rust/game/records.h"
#include "rust/game/screens.h"

class EEMessage;

class EEARust : public EEAction, public EeScreensGaFields {
public:
    explicit EEARust(uint32_t inKind) : EEAction(false, URefKind<EEARust>(EeRefKind::ActionRust)), EeScreensGaFields(), mPoll(10, 0, false)
    {
        ee_screens_ga_init(this, inKind);
    }
    ~EEARust() { ee_screens_ga_free(this); }
    void Execute(float inX, float inY, bool inMove, unsigned long inModifiers, bool inIsRotating, float inFacing,
                         bool inForceMove)
    {
        ee_screens_ga_click_execute(this, inX, inY, inMove, (uint32_t)inModifiers, inIsRotating, inFacing, inForceMove);
    }
    void SelectInRectangle(const GERectangle& inRectangle, long inArg2)
    {
        ee_screens_ga_select_in_rectangle(this, &inRectangle);
    }
    void SetMessage(EEMessage* inMessage) { this->mMessage = inMessage; }
    void SetLocation(long inX, long inY) { ee_screens_ga_set_location(this, (int32_t)inX, (int32_t)inY); }

    GE2DPoint mPoint;                       // the mini map's click (the file-static transformation maps it)
    GERectangle mEdges;                     // the edge scroll's inner rectangle (outside it the camera scrolls)
    TMPoll mPoll;                           // the edge scroll's (10 ms, not started)
    UWideString mText;                      // the chat line; the migration's dropped host
    UWideString mPlayerName;                // the join's
    UWideString mGameName;                  // the join's game name or address; the migration's new host
    UString mFileName;                      // the saved game's; the quick save's; the join's detected address
    UString mDescription;                   // the saved game's; the join's detected service
    UString mName;                          // the quick save's name; the migration's new host's address
    UWideString mDetectedName;              // the join's detected game name
    std::vector<unsigned long> mPlayers;    // the civilization reset's players (indices into gWorld.mPlayers)
};

class EEAAddChatMessage : public EEARust {
public:
    EEAAddChatMessage(const UWideString& inText, bool inFromLocalPlayer) : EEARust(EE_SCREENS_GA_CHAT)
    {
        this->mText = inText;
        this->mFromLocalPlayer = inFromLocalPlayer;
    }
};
class EEABootClientFromCanceledGame : public EEARust {
public:
    EEABootClientFromCanceledGame(long inStringID = 0, bool inNoPop = false) : EEARust(EE_SCREENS_GA_BOOT)
    {
        this->mStringID = (int32_t)inStringID;
        this->mNoPop = inNoPop;
    }
};
class EEACenterCamera : public EEARust {
public:
    EEACenterCamera() : EEARust(EE_SCREENS_GA_CENTER_CAMERA) {}
};
class EEAJoinOrHostAGame : public EEARust {
public:
    EEAJoinOrHostAGame(long inMode, const UWideString& inPlayerName, const UWideString& inGameName) : EEARust(EE_SCREENS_GA_JOIN)
    {
        this->mJoinMode = (int32_t)inMode;
        this->mPlayerName = inPlayerName;
        this->mGameName = inGameName;
    }
};
class EEALasso : public EEARust {
public:
    EEALasso(uint32_t inKind = EE_SCREENS_GA_LASSO) : EEARust(inKind) {}
};
class EEAMouseClick : public EEARust {
public:
    EEAMouseClick(uint32_t inKind = EE_SCREENS_GA_MOUSE_CLICK) : EEARust(inKind) {}
};
class EEAResetAllPlayerInfo : public EEARust {
public:
    EEAResetAllPlayerInfo(std::vector<unsigned long> inPlayers) : EEARust(EE_SCREENS_GA_RESET_PLAYERS) { this->mPlayers = inPlayers; }
};
class EEASaveGame : public EEARust {
public:
    EEASaveGame(const UString& inFileName, bool inFlag, UString inDescription) : EEARust(EE_SCREENS_GA_SAVE_GAME)
    {
        this->mFileName = inFileName;
        this->mFlag = inFlag;
        this->mDescription = inDescription;
    }
};
class EEAScroll : public EEARust {
public:
    EEAScroll() : EEARust(EE_SCREENS_GA_SCROLL) {}
};
class EESEAQuickSaveLoad : public EEARust {
public:
    EESEAQuickSaveLoad(const UString& inName) : EEARust(EE_SCREENS_GA_EDITOR_QUICK) { this->mName = inName; }
};

class EESEAMouseClick : public EEAMouseClick {
public:
    EESEAMouseClick(uint32_t inKind = EE_SCREENS_GA_EDITOR_CLICK) : EEAMouseClick(inKind) {}
};
class EESETSAMouseClick : public EESEAMouseClick {
public:
    EESETSAMouseClick() : EESEAMouseClick(EE_SCREENS_GA_TRIGGER_CLICK) {}
};
class EESEALasso : public EEALasso {
public:
    EESEALasso(uint32_t inKind = EE_SCREENS_GA_EDITOR_LASSO) : EEALasso(inKind) {}
};
class EESEAChangeLoadText : public EEARust {
public:
    EESEAChangeLoadText() : EEARust(EE_SCREENS_GA_LOAD_TEXT) {}
    void Post(const UWideString& inText);
};
class EESEAPaint : public EEARust {
public:
    EESEAPaint() : EEARust(EE_SCREENS_GA_EDITOR_PAINT) {}
};
class EESEAPaintRust : public EESEAPaint {
public:
    EESEAPaintRust(uint32_t inKind, int32_t inA = 0, int32_t inB = 0) { this->mPaint = ee_screens_sea_paint_new(inKind, inA, inB); }
};
class EESEARust : public EEARust {
public:
    EESEARust(uint32_t inKind, void* inObject = 0, int32_t inA = 0, int32_t inB = 0, int32_t inC = 0, int32_t inD = 0)
        : EEARust(EE_SCREENS_GA_EDITOR_WHOLE)
    {
        this->mAction = ee_screens_sew_new(static_cast<EEAction*>(this), inKind, inObject, inA, inB, inC, inD);
        ee_screens_sew_begin(this->mAction);
    }
};

extern GETransformation gMiniMapTransformation;
bool EEIsValidName(const UWideString& inName);
#endif
