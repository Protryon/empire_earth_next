// The game's actions whole in Rust (ee_screens game_actions.rs; port addition, no original address): one EEAction
// over a Rust record (EeScreensGaFields, its second base: the members keep the original names) whose kind picks the
// original class's behaviour, run over one host (Actions/EEARust.cpp). The original classes (Actions/EEA*.cpp and
// every class of Scenario Editor Actions: the editor's click, lasso, load text, paints and whole actions, whose kinds
// run ee_screens editor_actions.rs and editor_whole.rs over their hosts in Scenario Editor Actions/EESEARust.cpp) are
// the one-line constructors below; their users keep the names, the members and the calls. The C++ objects (the
// strings, the poll, the mini map's point, the scroll's edges) stay members here, read by the host.
#ifndef EE_EEARUST_H
#define EE_EEARUST_H

#include <stdint.h>
#include <vector>
#include "ee/EEAction.h"
#include "lle/TMPoll.h"
#include "rust/game/records.h"
#include "rust/game/screens.h"

class EEMessage;

// the kinds are Rust's EE_SCREENS_GA_* (ee_game screens game_actions.rs)
class EEARust : public EEAction, public EeScreensGaFields {
public:
    explicit EEARust(uint32_t inKind) : EEAction(false, URefKind<EEARust>(EeRefKind::ActionRust)), EeScreensGaFields(), mPoll(10, 0, false)
    {
        ee_screens_ga_init(this, inKind);
    }
    ~EEARust() { ee_screens_ga_free(this); }
    // (the run: the queue's Rust, by the record after the action's base: actions_ffi.rs RustAction)
    // the mouse click's order for a right click at a world point (the editor's: a deselection at the mouse)
    void Execute(float inX, float inY, bool inMove, unsigned long inModifiers, bool inIsRotating, float inFacing,
                         bool inForceMove)
    {
        ee_screens_ga_click_execute(this, inX, inY, inMove, (uint32_t)inModifiers, inIsRotating, inFacing, inForceMove);
    }
    // the lasso's: the editor's deselect the selected units inside the rectangle and post the action (inArg2 unused)
    void SelectInRectangle(const GERectangle& inRectangle, long inArg2)
    {
        ee_screens_ga_select_in_rectangle(this, &inRectangle);
    }
    void SetMessage(EEMessage* inMessage) { this->mMessage = inMessage; }
    // the camera's targets (both post the action)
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

// the original classes, as their constructors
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
    // inMode 0: host, 1: join a detected game, 2/3: connect to the address inGameName, 4: host for WON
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
// the scenario editor's quick save/load: its current tab resumed after
class EESEAQuickSaveLoad : public EEARust {
public:
    EESEAQuickSaveLoad(const UString& inName) : EEARust(EE_SCREENS_GA_EDITOR_QUICK) { this->mName = inName; }
};

// The scenario editor's (Scenario Editor Actions). The click and lasso apply their message to the editor's
// selection and refresh the unit tab (the trigger tab's then their object screen); the click's Execute toggles a
// selected unit under the mouse off or clears the selection on empty ground (not while rotating), the lasso's
// SelectInRectangle deselects the selected units inside the rectangle; both post themselves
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
class EESETSALasso : public EESEALasso {
public:
    EESETSALasso() : EESEALasso(EE_SCREENS_GA_TRIGGER_LASSO) {}
};
// the load thread's text (mText) shown in the editor form; Post sets it and posts the action (EESELoadThread)
class EESEAChangeLoadText : public EEARust {
public:
    EESEAChangeLoadText() : EEARust(EE_SCREENS_GA_LOAD_TEXT) {}
    void Post(const UWideString& inText);
};
// The paints (EE_SCREENS_SEA_PAINT_TERRAIN: a the EETerrainTable index, b the texture (the table entry's mL68); EE_SCREENS_SEA_PAINT_ELEVATION:
// a the level (a char); EE_SCREENS_SEA_PAINT_BULLDOZER): Virtual4 paints each queued area, SetArea queues one when the paint
// changes anything there (the terrain's: any tile on the map; the elevation's: any point off the level's height; the
// bulldozer's: always) and says whether it did (ee_screens editor_actions.rs; the record mPaint)
class EESEAPaint : public EEARust {
public:
    EESEAPaint() : EEARust(EE_SCREENS_GA_EDITOR_PAINT) {}
};
class EESEAPaintRust : public EESEAPaint {
public:
    EESEAPaintRust(uint32_t inKind, int32_t inA = 0, int32_t inB = 0) { this->mPaint = ee_screens_sea_paint_new(inKind, inA, inB); }
};
// the editor's whole actions (ee/EESEARust.h's kSEA* kinds; ee_screens editor_whole.rs, the record mAction): the save,
// test, exit and quick save, the tech lists' move, the rotation, the trigger area's rectangle, the blank and random
// maps, the wall, gate and unit placements, the move and the deletion; the kinds that posted themselves when made
// post when made
class EESEARust : public EEARust {
public:
    EESEARust(uint32_t inKind, void* inObject = 0, int32_t inA = 0, int32_t inB = 0, int32_t inC = 0, int32_t inD = 0)
        : EEARust(EE_SCREENS_GA_EDITOR_WHOLE)
    {
        this->mAction = ee_screens_sew_new(static_cast<EEAction*>(this), inKind, inObject, inA, inB, inC, inD);
        ee_screens_sew_begin(this->mAction);
    }
};

// the mini map's pixel-to-map transformation (EEUIMiniMap sets it)
extern GETransformation gMiniMapTransformation;
// a player name is non-empty and free of control, quote, backslash and @ characters (ee_screens single_player.rs)
bool EEIsValidName(const UWideString& inName);

#endif
