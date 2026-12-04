// C:\EEX\Empire Earth\User Interface Thread\EEUICWonNetRoomsBox.h (RECONSTRUCTION; file name inferred). The WON room
#ifndef EE_EEUICWONNETROOMSBOX_H
#define EE_EEUICWONNETROOMSBOX_H
#include "lle/GEFont.h"
#include "lle/GEText.h"
#include "lle/GERectangle.h"
#include "lle/UIListBox.h"
#include "rust/won_lobby/wonfront.h"
#include "rust/won_lobby/records.h"
#include "lle/LLEForward.h"
struct EEUICWNRBLine : EeWonFrontRoomsFields {
    UWideString mName;                      // +0x00 (joining passes it to EEWonNet::JoinRoom)
    UWideString mDescription;               // +0x14 (the action's mText)
};
class EEUICWonNetRoomsBox : public UIListBox<EEUICWNRBLine> {
public:
    EEUICWonNetRoomsBox(unsigned long inId, GEFont* inFont, const GE2DPoint& inLocation, unsigned long inWidth,
                        unsigned long inHeight, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness)
        : UIListBox<EEUICWNRBLine>(inId, std::vector<EEUICWNRBLine>(), inFont->GetHeight(), false,
                                   GERectangle(inLocation, (float)inWidth, (float)inHeight), inForm, inIndex, inBorderThickness,
                                   EeUiListKind::WonRooms)
    {
        ee_won_front_call(EeWonFrontCall::RoomsConstruct, this, (intptr_t)inFont);
    }
    long FrontScrollBarText() { return this->DrawScrollBarText(); }
    const GERectangle& FrontCopyRect() const { return this->GetCopyTextRectangle(); }
    unsigned long FrontDrawCount() const { return this->GetDrawCount(); }
    unsigned long FrontLineHeight() const { return this->GetLineHeight(); }
    const EEUICWNRBLine& FrontCopyLine(unsigned long inIndex) const { return this->mCopyLineArray[inIndex]; }
    GEText* mCopiedText;                    // +0x134
    GEText* mText;                          // +0x138
};
#endif
