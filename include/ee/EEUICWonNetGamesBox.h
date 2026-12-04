// C:\EEX\Empire Earth\User Interface Thread\EEUICWonNetGamesBox.h (RECONSTRUCTION; file name inferred). The WON game
#ifndef EE_EEUICWONNETGAMESBOX_H
#define EE_EEUICWONNETGAMESBOX_H
#include "lle/GEFont.h"
#include "lle/GEText.h"
#include "lle/GERectangle.h"
#include "lle/UIListBox.h"
#include "rust/won_lobby/wonfront.h"
#include "rust/won_lobby/records.h"
struct EEUICWNGBLine : EeWonFrontGamesFields {
    UWideString mName;                      // +0x00
};
class EEUICWonNetGamesBox : public UIListBox<EEUICWNGBLine> {
public:
    EEUICWonNetGamesBox(unsigned long inId, GEFont* inFont, const GE2DPoint& inLocation, unsigned long inWidth,
                        unsigned long inHeight, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness)
        : UIListBox<EEUICWNGBLine>(inId, std::vector<EEUICWNGBLine>(), inFont->GetHeight(), false,
                                   GERectangle(inLocation, (float)inWidth, (float)inHeight), inForm, inIndex, inBorderThickness,
                                   EeUiListKind::WonGames)
    {
        ee_won_front_call(EeWonFrontCall::GamesConstruct, this, (intptr_t)inFont);
    }
    UWideString GetGameName(unsigned long inIndex)
    {
        return inIndex < this->mData.size() ? this->mData[inIndex].mName : UWideString("");
    }
    bool GetHasPassword(unsigned long inIndex)
    {
        return inIndex < this->mData.size() ? this->mData[inIndex].mHasPassword : false;
    }
    bool GetIsInProgress(unsigned long inIndex)
    {
        return inIndex < this->mData.size() ? this->mData[inIndex].mIsInProgress : false;
    }
    long FrontScrollBarText() { return this->DrawScrollBarText(); }
    const GERectangle& FrontCopyRect() const { return this->GetCopyTextRectangle(); }
    unsigned long FrontDrawCount() const { return this->GetDrawCount(); }
    unsigned long FrontLineHeight() const { return this->GetLineHeight(); }
    const EEUICWNGBLine& FrontCopyLine(unsigned long inIndex) const { return this->mCopyLineArray[inIndex]; }
    UWideString mPasswordLabel;             // +0x134
    UWideString mPrivateLabel;              // +0x148
    UWideString mInProgressLabel;           // +0x15c
    float mPasswordWidth;                   // +0x170 (ctor: mU134's width in mCopiedText + 4)
    float mPrivateWidth;                    // +0x174 (likewise mPrivateLabel)
    float mInProgressWidth;                 // +0x178 (likewise mInProgressLabel)
    GEText* mCopiedText;                    // +0x17c (ctor: new GEText(argument 2, the font))
    GEText* mText;                          // +0x180 (likewise)
};
#endif
