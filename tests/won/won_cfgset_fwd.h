#include "rust/won_gui/dialogobj.h"
#include "rust/won_gui/msbtnobj.h"
#include "rust/won_gui/multiobj.h"
#include "rust/won_gui/wonbtnobj.h"
// The inline forwards the cfgset.rs move left without a caller in the game (R6 WONLobby round 27), as they were in
// WONLobbyGUI.h, WONLobbyTextAreaConfig.h, WONGUIShell.h and WONLobbySplitterConfig.h at c9969d833, copied verbatim into
// subclasses of the game's classes, for tests/won/won_cfgset_test.cpp (which opens the classes' private call helpers).
struct OrigDialog : Dialog {
    void SetAllowDrag(bool v) { this->DCall(EeWonDlgCall::SetField,(intptr_t)EeWonDlgField::AllowDrag,v); }
    void SetKeepInRoot(bool v) { this->DCall(EeWonDlgCall::SetField,(intptr_t)EeWonDlgField::KeepInRoot,v); }
    void SetDontEndOnEscape() { this->DCall(EeWonDlgCall::SetDontEndOnEscape); }
};
template<> struct OrigOf<Dialog> { typedef OrigDialog type; };
