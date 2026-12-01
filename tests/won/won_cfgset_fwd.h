#include "rust/won_gui/dialogobj.h"
#include "rust/won_gui/msbtnobj.h"
#include "rust/won_gui/multiobj.h"
#include "rust/won_gui/wonbtnobj.h"
// The inline forwards the cfgset.rs move left without a caller in the game (R6 WONLobby round 27), as they were in
// WONLobbyGUI.h, WONLobbyTextAreaConfig.h, WONGUIShell.h and WONLobbySplitterConfig.h at c9969d833, copied verbatim into
// subclasses of the game's classes, for tests/won/won_cfgset_test.cpp (which opens the classes' private call helpers).
struct OrigMSButtonBase : MSButtonBase {
    void SetTransparent(bool t) { this->MCall(EeWonMsBtnCall::SetTransparent,t); } //2fe8a0
    void SetAdjustHeightToFitText(bool a) { this->MCall(EeWonMsBtnCall::SetAdjustHeightToFitText,a); } //2fe9f0
    void SetTextColor(int c) { this->MSet(EeWonMsBtnField::TextColor,c); }
    void SetVertAlign(VertAlign v) { this->MSet(EeWonMsBtnField::VAlign,v); }
    void SetHorzAlign(HorzAlign h) { this->MCall(EeWonMsBtnCall::SetHorzAlign,(intptr_t)h); }
    void SetFocusStyle(FocusStyle s) { this->MSet(EeWonMsBtnField::FocusStyle,s); }
    void IncrementHorzTextPad(int l,int r) { this->MCall(EeWonMsBtnCall::IncrementHorzTextPad,l,r); }
    void IncrementVertTextPad(int t,int b) { this->MCall(EeWonMsBtnCall::IncrementVertTextPad,t,b); }
};
template<> struct OrigOf<MSButtonBase> { typedef OrigMSButtonBase type; };
struct OrigDialog : Dialog {
    void SetAllowDrag(bool v) { this->DCall(EeWonDlgCall::SetField,(intptr_t)EeWonDlgField::AllowDrag,v); }
    void SetKeepInRoot(bool v) { this->DCall(EeWonDlgCall::SetField,(intptr_t)EeWonDlgField::KeepInRoot,v); }
    void SetDontEndOnEscape() { this->DCall(EeWonDlgCall::SetDontEndOnEscape); }
};
template<> struct OrigOf<Dialog> { typedef OrigDialog type; };
struct OrigWONButton : WONButton {
    void SetTextColor(int c) { this->WCall(EeWonWbCall::SetTextColor,c); }
    void SetDefaultTextColor(int v) { this->WSet(EeWonWbField::DefaultTextColor,v); }
    void SetVertAlign(VertAlign a) { this->WSet(EeWonWbField::VAlign,(unsigned char)a); } // stores the low byte
    void SetHorzAlign(HorzAlign a) { this->WCall(EeWonWbCall::SetHorzAlign,(intptr_t)a); }
    void SetAdjustHeightToFitText(bool a) { this->WCall(EeWonWbCall::SetAdjustHeightToFitText,a); }
    void SetWrapText(bool w) { this->WCall(EeWonWbCall::SetWrapText,w); }
    void SetDrawGrayText(bool v) { this->WSet(EeWonWbField::DrawGrayText,v); }
    void SetTextPadding(int l,int t,int r,int b) { this->WSet(EeWonWbField::LeftTextPad,l); this->WSet(EeWonWbField::TopTextPad,t); this->WSet(EeWonWbField::RightTextPad,r); this->WSet(EeWonWbField::BottomTextPad,b); }
    void SetFocusPadding(int l,int t,int r,int b) { this->WSet(EeWonWbField::LeftFocusPad,l); this->WSet(EeWonWbField::TopFocusPad,t); this->WSet(EeWonWbField::RightFocusPad,r); this->WSet(EeWonWbField::BottomFocusPad,b); }
    void SetScaleImage(bool v) { this->WSet(EeWonWbField::ScaleImage,v); }
    void SetFocusStyle(unsigned char v) { this->WSet(EeWonWbField::FocusStyle,v); }
    void SetTransparent(bool t) { this->WCall(EeWonWbCall::SetTransparent,t); }
    // (the game header lost it: uncalled there since R6 WON GUI round 41)
    void SetButtonState(int s,Image* i,int c,Font* f,bool checked=false) { ee_won_wonbtn_set_state(this->mWb,s,i,c,f,checked); }
};
template<> struct OrigOf<WONButton> { typedef OrigWONButton type; };
