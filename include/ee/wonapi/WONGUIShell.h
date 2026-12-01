// WONGUI's generic widget shells (R6 WONLobby round 20): one C++ shell per base class (WONShellComp, WONShellButton,
// WONShellMsButton, WONShellInput), one Rust kind per deleted concrete class (rust/crates/ee_won_gui/src/shell.rs,
// shell_ms.rs: MSButton, MSCheckbox, MSArrowButton, MS3DFrame, ...). The kind is the widget's most derived layer
// (R6 WON GUI round 45: shell.rs shell_layer answers the calls its mask overrides, its base calls the layers below). A
// deleted class's own methods are WONShell::Op(control, op); WONShellNew makes a kind's widget. The host is GuiShell.cpp.
#ifndef EE_WONAPI_WONGUISHELL_H
#define EE_WONAPI_WONGUISHELL_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONComponentFlags.h"
#include "rust/won_gui/shell.h"
#include "rust/won_gui/shell_won.h"
#include "rust/won_gui/skinobj.h"

namespace WONAPI {
extern "C" intptr_t ee_won_guicpp_shell_call(void*,EeWonShellHostOp,intptr_t,intptr_t,intptr_t,intptr_t);
// a shell kind's widget is Rust-made with its Rust shell (no C++ shell object since R6 WON GUI rounds 51-52): these
// are the C++ callers' look-ups
struct WONShell {
    // the Rust shell of c, NULL for a widget that is not one (its kind test: the registry's, R6 WON GUI round 46)
    static EeWonShell* Of(Component* c) { return c ? (EeWonShell*)ee_won_comp_kind_obj(c, EeWonGuiKind::Shell) : NULL; }
    // the kind's own method op on c (0 for a widget that is not a shell)
    static intptr_t Op(Component* c, EeWonShellOp op, intptr_t a = 0, intptr_t b = 0)
    {
        EeWonShell* s = Of(c);
        return s ? ee_won_shell_op(s, op, a, b) : 0;
    }
    static bool IsKind(Component* c, EeWonShellKind k) { EeWonShell* s = Of(c); return s && ee_won_shell_kind(s) == k; }
    // whether c is a shell of the WON skin class name or of one derived from it (shell.rs skin_part_fits)
    static bool IsSkinPart(Component* c, const char* name) { return ee_won_shell_skin_part(Of(c), name); }
};
// a new widget of kind k (its constructor's arguments a, b, c)
Component* WONShellNew(EeWonShellKind k, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0);
// a new widget of a kind, for the resource table's allocators (the skins' configs' CompFactory statics)
template<EeWonShellKind K, intptr_t A = 0, intptr_t B = 0, intptr_t C = 0> Component* NewShellOf() { return WONShellNew(K, A, B, C); }
// SafeGetComponent of a deleted class: the named component must be a shell of kind k
inline void SafeGetShell(ComponentConfig* cfg, SmartPtr<Component>& out, EeWonShellKind k, const char* name, const char* file, int line)
{
    Component* c = ComponentConfigGet(cfg, name);
    if (!WONShell::IsKind(c, k)) { ComponentConfigMissing(name, file, line); c = NULL; }
    out = c;
}

// (the shells over MSButtonBase and Dialog and WONButton, the kinds WonButton and WonHeaderButton, are Rust-made since R6
// WON round 52: compmade.rs; the WONButton's state is its Rust WONButton, wonbtnobj.rs, found by the component)
// a frame value as the WON skin's kinds take it (shell_won.rs EeWonFrameIn: the image borrowed)
inline EeWonFrameIn WONFrameArg(const WONFrame& f)
{
    EeWonFrameIn r;
    r.left = f.mLeft; r.top = f.mTop; r.right = f.mRight; r.bottom = f.mBottom;
    r.image = (intptr_t)f.mImage.get();
    return r;
}
// the WON skin's kind's own method with a frame value
inline intptr_t WONShellFrameOp(Component* c, EeWonShellOp op, const WONFrame& f)
{
    EeWonFrameIn a = WONFrameArg(f);
    return WONShell::Op(c, op, (intptr_t)&a);
}
// SafeConfigGetComponent of a WON skin class by its name: the component must be a shell of its kind (or a derived
// one: a scroll thumb is a simple button, a list control a scroll container)
inline Component* SafeConfigGetSkinPart(Component* c, const char* name)
{
    if (!WONShell::IsSkinPart(c, name)) throw ConfigObjectException(std::string("Invalid ") + name);
    return c;
}
// the game's skin (the original's gSkin; made by the first WONSkin group's PreParse)
inline EeWonSkin* WONSkinGlobal() { return ee_won_skin_global(); }
// a template slot of the game's skin (skinobj.rs EeWonSkinSlot; i the index into its array) = c
inline void WONSkinSet(EeWonSkinSlot s, int i, Component* c) { ee_won_skin_set(WONSkinGlobal(), s, i, c); }
// MSMessageBox::Msg (R6 WONLobby round 22: the box is the kind MsMessageBox, shell_msgbox.rs): a modal message box over
// the parent window; the id (1-3) of the button pressed
int MSMessageBoxMsg(Window* inParent, const GUIString& inTitle, const GUIString& inMessage, const GUIString& inButton1,
                    const GUIString& inButton2, const GUIString& inButton3);
}
#endif
