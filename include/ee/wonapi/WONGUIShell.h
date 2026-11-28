// WONGUI's generic widget shells (R6 WONLobby round 20): one C++ shell per base class (WONShellComp, WONShellButton,
// WONShellMsButton, WONShellInput), one Rust kind per deleted concrete class (rust/crates/ee_won_gui/src/shell.rs,
// shell_ms.rs: MSButton, MSCheckbox, MSArrowButton, MS3DFrame, ...). The kind is the widget's most derived layer
// (R6 WON GUI round 45: shell.rs shell_layer answers the calls its mask overrides, its base calls the layers below). A
// deleted class's own methods are WONShell::Op(control, op); WONShellNew makes a kind's widget. The host is GuiShell.cpp.
#ifndef EE_WONAPI_WONGUISHELL_H
#define EE_WONAPI_WONGUISHELL_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "rust/won_gui/wonbtnobj.h"
#include "ee/wonapi/WONComponentFlags.h"
#include "rust/won_gui/shell.h"
#include "rust/won_gui/shell_won.h"
#include "rust/won_gui/skinobj.h"

namespace WONAPI {
extern "C" intptr_t ee_won_guicpp_shell_call(void*,EeWonShellHostOp,intptr_t,intptr_t,intptr_t,intptr_t);
class WONShell {
public:
    // the shell of c, NULL for a widget that is not one
    static WONShell* Of(Component* c) { return c ? dynamic_cast<WONShell*>(c) : NULL; }
    // the kind's own method op on c (0 for a widget that is not a shell)
    static intptr_t Op(Component* c, EeWonShellOp op, intptr_t a = 0, intptr_t b = 0)
    {
        WONShell* s = Of(c);
        return s ? ee_won_shell_op(s->mShell, op, a, b) : 0;
    }
    static bool IsKind(Component* c, EeWonShellKind k) { WONShell* s = Of(c); return s && ee_won_shell_kind(s->mShell) == k; }
    // whether c is a shell of the WON skin class name or of one derived from it (shell.rs skin_part_fits)
    static bool IsSkinPart(Component* c, const char* name) { WONShell* s = Of(c); return ee_won_shell_skin_part(s ? s->mShell : NULL, name); }
    const char* KindName() const { return ee_won_shell_name(this->mShell); }
    virtual ~WONShell() { ee_won_shell_free(this->mShell); }
    Component* mComp;
protected:
    void Make(Component* c, EeWonShellKind k, intptr_t a, intptr_t b, intptr_t d)
    {
        this->mComp = c;
        this->mShell = ee_won_shell_new(k, c, this, ee_won_guicpp_shell_call);
        ee_won_shell_init(this->mShell, a, b, d);
    }
    EeWonShell* mShell = NULL;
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

// one shell class over base B, made with the base's arguments BA (of a, b, c): its constructor takes the kind and up
// to three constructor arguments (the kind's overrides are its layer, shell.rs shell_layer: R6 WON GUI round 45)
#define WON_SHELL_CLASS(Name,B,BA) class Name : public B, public WONShell { public:     Name(EeWonShellKind k, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0) : B BA { this->Make(this, k, a, b, c); } };
WON_SHELL_CLASS(WONShellComp,Component,())
WON_SHELL_CLASS(WONShellButton,Button,())
WON_SHELL_CLASS(WONShellMsButton,MSButtonBase,())
WON_SHELL_CLASS(WONShellInput,InputBox,())
WON_SHELL_CLASS(WONShellContainer,Container,())
WON_SHELL_CLASS(WONShellCombo,ComboBox,())
WON_SHELL_CLASS(WONShellBar,Scrollbar,(a != 0))
WON_SHELL_CLASS(WONShellScroller,ScrollbarScroller,())
WON_SHELL_CLASS(WONShellHeader,MultiListHeader,((MultiListArea*)a))
WON_SHELL_CLASS(WONShellTab,TabCtrl,())
WON_SHELL_CLASS(WONShellDialog,Dialog,())
// WONButton (R6 WONLobby round 24): the shell kind WonButton over Button (shell_won.rs) and the shell of the
// WONHeaderButton kind. Its own state is the Rust WONButton of round 35 (wonbtnobj.rs: the ten states, the wrapped
// text per font, the pads, colours, flags, alignments and every method), which its five virtuals run when the kind
// does not override them (a kind's base call runs them too); the setters are the configs' and skins' calls on it.
extern "C" intptr_t ee_won_guicpp_wonbtn_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d);
class WONButton : public Button, public WONShell {
public:
    // the Rust button (8/4 text pads, centred text, scaled images, grey disabled text, a focus rectangle) wanting
    // focus, then the kind
    explicit WONButton(EeWonShellKind k = EeWonShellKind::WonButton) : mWb(ee_won_wonbtn_new(this, ee_won_guicpp_wonbtn_call))
    {
        this->SetButtonFlags(1, true);
        this->SetComponentFlags(ComponentFlag_WantFocus, true);
        this->Make(this, k, 0, 0, 0);
    }
    virtual ~WONButton() { ee_won_wonbtn_free(this->mWb); }
    void Virtual08() { this->WCall(EeWonWbCall::SizeChanged); }
    void GetDesiredSize(int& w, int& h) { this->WCall(EeWonWbCall::DesiredSize, (intptr_t)&w, (intptr_t)&h); }
    void Paint(Graphics& g) { this->WCall(EeWonWbCall::Paint, (intptr_t)&g); }
    virtual void SetTextHook(const GUIString& t) { this->WCall(EeWonWbCall::SetTextHook, (intptr_t)&t); }
    virtual const GUIString& GetText() // empty while the button has no font
    { const GUIString* s = (const GUIString*)this->WCall(EeWonWbCall::GetText); return s ? *s : gEmptyGUIString; }
    int GetRightTextPad() { return (int)this->WCall(EeWonWbCall::Get,(intptr_t)EeWonWbField::RightTextPad); }
    void SetHorzTextPad(int l,int r) { this->WSet(EeWonWbField::LeftTextPad,l); this->WSet(EeWonWbField::RightTextPad,r); }
    void SetFont(Font* f) { this->WCall(EeWonWbCall::SetFont,(intptr_t)f); }
    EeWonWonButton* mWb; // owned
    // the Rust button's three overrides, under the kind's layer (made in the constructor's body)
    EE_WON_COMP_HOOKS(WONButton, EE_WCH_Virtual08 EE_WCH_GetDesiredSize EE_WCH_Paint)
private:
    intptr_t WCall(EeWonWbCall c,intptr_t a=0,intptr_t b=0,intptr_t d=0,intptr_t e=0) { return ee_won_wonbtn_call(this->mWb,c,a,b,d,e); }
    void WSet(EeWonWbField f,int v) { this->WCall(EeWonWbCall::Set,(intptr_t)f,v); }
};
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
