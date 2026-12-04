// C:\EEX\Empire Earth\User Interface Thread\EEUICWonNetStatBox.h (RECONSTRUCTION; file name inferred). The WON
#ifndef EE_EEUICWONNETSTATBOX_H
#define EE_EEUICWONNETSTATBOX_H
#include "lle/GEFont.h"
#include "lle/GEText.h"
#include "lle/GERectangle.h"
#include "lle/UIListBox.h"
#include "rust/won_lobby/wonfront.h"
#include "rust/won_lobby/records.h"
struct EEUICWNSBStat : EeWonFrontStatFields {
    UWideString mText;                      // +0x00
};
class EEUICWonNetStatBox : public UIListBox<EEUICWNSBStat> {
public:
    EEUICWonNetStatBox(unsigned long inID, GEFont* inFont, const GE2DPoint& inLocation, unsigned long inWidth,
                       unsigned long inHeight, UIForm* inForm, unsigned long inIndex, unsigned long inBorder)
        : UIListBox<EEUICWNSBStat>(inID, mStats, inFont->GetHeight(), false,
                                   GERectangle(inLocation, (float)inWidth, (float)inHeight), inForm, inIndex, inBorder,
                                   EeUiListKind::WonStat)
    {
        ee_won_front_call(EeWonFrontCall::StatConstruct, this, (intptr_t)inFont);
    }
    void Refresh() { ee_won_front_call(EeWonFrontCall::StatRefresh, this, 0); }
    long FrontScrollBarText() { return this->DrawScrollBarText(); }
    const GERectangle& FrontCopyRect() const { return this->GetCopyTextRectangle(); }
    unsigned long FrontCopyCount() const { return (unsigned long)this->mCopyLineArray.size(); }
    const EEUICWNSBStat& FrontCopyLine(unsigned long inIndex) const { return this->mCopyLineArray[inIndex]; }
    void FrontClearCopiedSelection() { this->SetCopiedHasSelection(false); }
    GEText* mText;                          // +0x134 (ctor: new GEText(argument 2, the font); dtor ??_G)
    std::vector<EEUICWNSBStat> mStats;      // +0x138 (dtor 0x25f7de, the list box's own vector type)
    unsigned long mRowHeight;               // +0x148 (ctor: argument 2's +0x2c)
};
#endif
