// New (port; UI cluster round 3): the generic C++ shells of the game's control classes whose logic is Rust
// (ee_game screens shells.rs). One shell per toolkit base (a button, a radio button, a check box, a combo box, a
// string list box, an edit box, a slider): its virtuals ask the Rust kind (EE_SCREENS_SK_*) when the kind overrides
// them (its mask, EE_SCREENS_SV_* bits), else run the base's; the kind calls the base's back through BaseCall. The
// kind's own state and methods are Rust (EEUIShell::Op); the game's C++ it needs is ee_screenscpp_shell
// (EEUIShell.cpp). KindName is the class the kind replaces (the editor and civilization gates print it).
// Requires lle/GEColor.h, lle/GERhombus.h (the toolkit headers' own).
#ifndef EE_EEUISHELL_H
#define EE_EEUISHELL_H

#include <utility>
#include <vector>
#include "lle/UIRadioButton.h"
#include "lle/UICheckBox.h"
#include "lle/UILBString.h"
#include "lle/UIEditBox.h"
#include "lle/UIComboBox.h"
#include "ee/EEUIRustControl.h"

// the scenario editor's diplomacy button state (EESEDiplomacyShow, ee/EESERBUnitTypes.h: its bitmaps and help text),
// which the shells' op EE_SCREENS_SH_SE_DIPLOMACY sets; EESERBUnitTypes.cpp sets the pointer at static
// initialization, so the shells' unit names no editor unit (tools/cpp_deps.py; PORT_LEARNINGS "Cycle cuts, round 3")
inline void (*gEEUIShellDiplomacyShow)(UIButton* inButton, unsigned long inState, bool inHelp) = nullptr;

class EEUIShell {
public:
    // the shell of inControl (inForm), NULL for another control (form)
    static EEUIShell* Of(UIControl* inControl) { return dynamic_cast<EEUIShell*>(inControl); }
    static EEUIShell* Of(UIForm* inForm);   // (by the form's kind: below)
    // the kind's op on inControl (0 for a control that is not a shell: Rust finds the shell by the control's address,
    // the one each shell registered at its Make)
    static int64_t Op(UIControl* inControl, uint32_t inOp, int64_t inA = 0, int64_t inB = 0, float* ioF = NULL)
    {
        return ee_screens_shell_op_at(inControl, inOp, inA, inB, ioF);
    }
    static int64_t Op(UIForm* inForm, uint32_t inOp, int64_t inA = 0, int64_t inB = 0, float* ioF = NULL)
    {
        return ee_screens_shell_op_at(inForm, inOp, inA, inB, ioF);
    }
    // the toolkit base a shell is over (mBase): EEUIShellAs casts a control shell to its class by it. No vtable of its
    // own (LLE/UI round 9): BaseCall (the base class's virtual for the kind), SelfCall (the shell's own virtual: a
    // kind's override runs) and Text (the control's text: inWhich 0 its own GEText, 1 its label's) are each concrete
    // shell's plain members, reached through EEUIShellAs (a form shell's through static_cast<EEUIShellForm*>)
    enum Base : uint32_t { kButton, kRadio, kCheck, kCombo, kList, kEdit, kSlider, kControl, kForm };
    ~EEUIShell() { ee_screens_shell_free(std::exchange(this->mState, nullptr)); }
    // the kind's destructor body now (a most derived class whose kind still needs its own members)
    void Free() { ee_screens_shell_free(std::exchange(this->mState, nullptr)); }
    // the kind made, its override mask read and its constructor body run (ee_screens_shell_make)
    void Make(uint32_t inKind, Base inBase, void* inControl, const std::vector<int64_t>& inArgs)
    {
        this->mBase = inBase;
        ee_screens_shell_make(&this->mState, &this->mOver, inKind, inControl, inArgs.data(), (uint32_t)inArgs.size());
    }
    bool Over(uint32_t inVirtual) const { return ((this->mOver >> inVirtual) & 1) != 0; }
    int64_t Virt(uint32_t inVirtual, int64_t inA = 0, int64_t inB = 0, float* ioF = NULL) const
    {
        return ee_screens_shell_virtual(this->mState, inVirtual, inA, inB, ioF);
    }
    // a point's or a rectangle's floats for Virt (x, y; left, top, right, bottom), and a rectangle from them
    struct F4 { float f[4]; };
    static F4 PointF(const GE2DPoint& inPoint) { return {{inPoint.GetX(), inPoint.GetY(), 0.0f, 0.0f}}; }
    static F4 RectF(const GERectangle& inR) { return {{inR.GetLeft(), inR.GetTop(), inR.GetRight(), inR.GetBottom()}}; }
    static GERectangle Rect(const float* inF) { return inF ? GERectangle(inF[0], inF[1], inF[2], inF[3]) : GERectangle(); }

    EeScreensShell* mState = NULL;
    uint64_t mOver = 0;
    Base mBase = kControl;
};

// The shell over the toolkit control B (D the most derived shell, whose constructor makes the kind): every override
// is the kind's when its mask has it, else B's. BaseCall is B's virtual for the kind; a shell's own virtuals beyond
// these are D's, D::Extra their base (inSelf false) and vtable (inSelf true) calls. Each override below fills the
// toolkit base's vtable slot (UIControl's, UIButton's, UIForm's...); the shells add none (no `virtual` here).
#define EE_SHELL_IS(V) this->Over(EE_SCREENS_SV_##V)
#define EE_SHELL_TO(V, ...) this->Virt(EE_SCREENS_SV_##V, ##__VA_ARGS__)
template <class B, class D> class EEUIShellOf : public B, public EEUIShell {
public:
    using B::B;
    long CopyData() { return EE_SHELL_IS(COPY_DATA) ? (long)EE_SHELL_TO(COPY_DATA) : B::CopyData(); }
    long DrawPolygons() { return EE_SHELL_IS(DRAW_POLYGONS) ? (long)EE_SHELL_TO(DRAW_POLYGONS) : B::DrawPolygons(); }
    long DrawTextA() { return EE_SHELL_IS(DRAW_TEXT) ? (long)EE_SHELL_TO(DRAW_TEXT) : B::DrawTextA(); }
    long MouseLButtonDown() { return EE_SHELL_IS(MOUSE_L_DOWN) ? (long)EE_SHELL_TO(MOUSE_L_DOWN) : B::MouseLButtonDown(); }
    long MouseLButtonUp() { return EE_SHELL_IS(MOUSE_L_UP) ? (long)EE_SHELL_TO(MOUSE_L_UP) : B::MouseLButtonUp(); }
    long MouseLButtonDoublePressed() { return EE_SHELL_IS(MOUSE_L_DOUBLE) ? (long)EE_SHELL_TO(MOUSE_L_DOUBLE) : B::MouseLButtonDoublePressed(); }
    long MouseRButtonDown() { return EE_SHELL_IS(MOUSE_R_DOWN) ? (long)EE_SHELL_TO(MOUSE_R_DOWN) : B::MouseRButtonDown(); }
    long MouseRButtonUp() { return EE_SHELL_IS(MOUSE_R_UP) ? (long)EE_SHELL_TO(MOUSE_R_UP) : B::MouseRButtonUp(); }
    long UpdateKeyboard() { return EE_SHELL_IS(UPDATE_KEYBOARD) ? (long)EE_SHELL_TO(UPDATE_KEYBOARD) : B::UpdateKeyboard(); }
    void TabbedTo() { EE_SHELL_IS(TABBED_TO) ? (void)EE_SHELL_TO(TABBED_TO) : B::TabbedTo(); }
    void TabbedFrom() { EE_SHELL_IS(TABBED_FROM) ? (void)EE_SHELL_TO(TABBED_FROM) : B::TabbedFrom(); }
    long MouseMove(const GE2DPoint& inLocation)
    {
        return EE_SHELL_IS(MOUSE_MOVE) ? (long)EE_SHELL_TO(MOUSE_MOVE, 0, 0, PointF(inLocation).f) : B::MouseMove(inLocation);
    }
    void SetDirty(bool inDirty) { EE_SHELL_IS(SET_DIRTY) ? (void)EE_SHELL_TO(SET_DIRTY, inDirty) : B::SetDirty(inDirty); }
    bool GetTabable() const { return EE_SHELL_IS(GET_TABABLE) ? EE_SHELL_TO(GET_TABABLE) != 0 : B::GetTabable(); }
    bool GetHelpString(UWideString& outString) const
    {
        return EE_SHELL_IS(HELP_STRING) ? EE_SHELL_TO(HELP_STRING, (int64_t)&outString) != 0 : B::GetHelpString(outString);
    }
    int64_t BaseCall(uint32_t inVirtual, int64_t inA, int64_t inB, float* ioF)
    {
        switch (inVirtual) {
        case EE_SCREENS_SV_COPY_DATA: return B::CopyData();
        case EE_SCREENS_SV_DRAW_POLYGONS: return B::DrawPolygons();
        case EE_SCREENS_SV_DRAW_TEXT: return B::DrawTextA();
        case EE_SCREENS_SV_MOUSE_L_DOWN: return B::MouseLButtonDown();
        case EE_SCREENS_SV_MOUSE_L_UP: return B::MouseLButtonUp();
        case EE_SCREENS_SV_MOUSE_L_DOUBLE: return B::MouseLButtonDoublePressed();
        case EE_SCREENS_SV_MOUSE_R_DOWN: return B::MouseRButtonDown();
        case EE_SCREENS_SV_MOUSE_R_UP: return B::MouseRButtonUp();
        case EE_SCREENS_SV_UPDATE_KEYBOARD: return B::UpdateKeyboard();
        case EE_SCREENS_SV_TABBED_TO: B::TabbedTo(); return 0;
        case EE_SCREENS_SV_TABBED_FROM: B::TabbedFrom(); return 0;
        case EE_SCREENS_SV_MOUSE_MOVE: return B::MouseMove(GE2DPoint(ioF[0], ioF[1]));
        case EE_SCREENS_SV_SET_DIRTY: B::SetDirty(inA != 0); return 0;
        case EE_SCREENS_SV_GET_TABABLE: return B::GetTabable();
        case EE_SCREENS_SV_HELP_STRING: return B::GetHelpString(*reinterpret_cast<UWideString*>(inA));
        default: return static_cast<D*>(this)->Extra(inVirtual, inA, inB, false);
        }
    }
    int64_t SelfCall(uint32_t inVirtual)
    {
        return inVirtual == EE_SCREENS_SV_UPDATE_KEYBOARD ? this->UpdateKeyboard()
                                                          : static_cast<D*>(this)->Extra(inVirtual, 0, 0, true);
    }
    int64_t Extra(uint32_t, int64_t, int64_t, bool) { return 0; }
    GEText* Text(int64_t) { return NULL; }
};

// a button's own three (UIButton, UICheckBox, UIRadioButton)
template <class B, class D> class EEUIShellButtonOf : public EEUIShellOf<B, D> {
public:
    using EEUIShellOf<B, D>::EEUIShellOf;
    void ButtonDown() { EE_SHELL_IS(BUTTON_DOWN) ? (void)EE_SHELL_TO(BUTTON_DOWN) : B::ButtonDown(); }
    void ButtonUp() { EE_SHELL_IS(BUTTON_UP) ? (void)EE_SHELL_TO(BUTTON_UP) : B::ButtonUp(); }
    void MouseOver() { EE_SHELL_IS(MOUSE_OVER) ? (void)EE_SHELL_TO(MOUSE_OVER) : B::MouseOver(); }
    int64_t Extra(uint32_t inVirtual, int64_t inA, int64_t inB, bool inSelf)
    {
        switch (inVirtual) {
        case EE_SCREENS_SV_BUTTON_DOWN: inSelf ? this->ButtonDown() : B::ButtonDown(); return 0;
        case EE_SCREENS_SV_BUTTON_UP: inSelf ? this->ButtonUp() : B::ButtonUp(); return 0;
        case EE_SCREENS_SV_MOUSE_OVER: inSelf ? (void)0 : B::MouseOver(); return 0;
        default: return 0;
        }
    }
};

class EEUIShellButton : public EEUIShellButtonOf<UIButton, EEUIShellButton> {
public:
    EEUIShellButton(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inId, GEBitmap* inNormal,
                    GEBitmap* inFocused, GEBitmap* inPressed, const GERectangle& inRectangle, UIForm* inForm,
                    unsigned long inIndex, unsigned long inBorderThickness)
        : EEUIShellButtonOf(inId, inNormal, inFocused, inPressed, inRectangle, inForm, inIndex, inBorderThickness)
    {
        this->Make(inKind, kButton, static_cast<UIButton*>(this), inArgs);
    }
    GEText* Text(int64_t) { return this->GetGEText(); }
};

class EEUIShellRadio : public EEUIShellButtonOf<UIRadioButton, EEUIShellRadio> {
public:
    EEUIShellRadio(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inId, const UWideString& inText,
                   GEFont* inFont, const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex,
                   unsigned long inBorderThickness, bool inIsPushButton, bool inIsChecked, bool inScaleBitmap)
        : EEUIShellButtonOf(inId, inText, inFont, inRectangle, inForm, inIndex, inBorderThickness, inIsPushButton,
                            inIsChecked, inScaleBitmap)
    {
        this->Make(inKind, kRadio, static_cast<UIRadioButton*>(this), inArgs);
    }
    GEText* Text(int64_t inWhich) { return inWhich ? this->GetTextLabel()->GetGEText() : this->GetGEText(); }
    void Check() { EE_SHELL_IS(CHECK) ? (void)EE_SHELL_TO(CHECK) : UIRadioButton::Check(); }
    void UnCheck() { EE_SHELL_IS(UNCHECK) ? (void)EE_SHELL_TO(UNCHECK) : UIRadioButton::UnCheck(); }
    int64_t Extra(uint32_t inVirtual, int64_t inA, int64_t inB, bool inSelf)
    {
        return inVirtual == EE_SCREENS_SV_CHECK && !inSelf     ? (UIRadioButton::Check(), 0)
               : inVirtual == EE_SCREENS_SV_UNCHECK && !inSelf ? (UIRadioButton::UnCheck(), 0)
                                                                : EEUIShellButtonOf::Extra(inVirtual, inA, inB, inSelf);
    }
};

class EEUIShellCheck : public EEUIShellButtonOf<UICheckBox, EEUIShellCheck> {
public:
    EEUIShellCheck(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inId, const UWideString& inText,
                   GEFont* inFont, const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex,
                   unsigned long inBorderThickness, bool inScaleBitmap)
        : EEUIShellButtonOf(inId, inText, inFont, inRectangle, inForm, inIndex, inBorderThickness, inScaleBitmap)
    {
        this->Make(inKind, kCheck, static_cast<UICheckBox*>(this), inArgs);
    }
    GEText* Text(int64_t inWhich) { return inWhich ? this->GetTextLabel()->GetGEText() : this->GetGEText(); }
};

class EEUIShellCombo : public EEUIShellOf<UIComboBox, EEUIShellCombo> {
public:
    EEUIShellCombo(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inId, unsigned long inTextBoxType,
                   const std::vector<UWideString>& inData, GEFont* inFont, const GERectangle& inRectangle,
                   unsigned long inMaxListBoxHeight, UIForm* inForm, unsigned long inIndex, unsigned long inMaxChars,
                   unsigned long inBorderThickness)
        : EEUIShellOf(inId, inTextBoxType, inData, inFont, inRectangle, inMaxListBoxHeight, inForm, inIndex, inMaxChars,
                      inBorderThickness)
    {
        this->Make(inKind, kCombo, static_cast<UIComboBox*>(this), inArgs);
    }
    unsigned long Selection() const { return this->GetSelectionIndex(); }
    void ChangeSelection() { EE_SHELL_IS(CHANGE_SELECTION) ? (void)EE_SHELL_TO(CHANGE_SELECTION) : UIComboBox::ChangeSelection(); }
    GEText* Text(int64_t) { return this->GetGEText(); }
    int64_t Extra(uint32_t inVirtual, int64_t, int64_t, bool inSelf)
    {
        return inVirtual == EE_SCREENS_SV_CHANGE_SELECTION && !inSelf ? (UIComboBox::ChangeSelection(), 0) : 0;
    }
};

class EEUIShellList : public EEUIShellOf<UILBString, EEUIShellList> {
public:
    EEUIShellList(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inId,
                  const std::vector<UWideString>& inData, GEFont* inFont, bool inAutoSelect,
                  const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness)
        : EEUIShellOf(inId, inData, inFont, inAutoSelect, inRectangle, inForm, inIndex, inBorderThickness,
                      EeUiListKind::ShellList)
    {
        this->Make(inKind, kList, static_cast<UILBString*>(this), inArgs);
    }
    // EEUIFMGErrorLog's (the main form's error strings)
    void SetLine(unsigned long inIndex, const UWideString& inLine) { (this->mData[inIndex] = inLine), this->SetDirty(true); }
    // (ButtonUp and ChangeSelectionIndex: the kind's when its mask has them, EeUiListKind::ShellList; the base's
    // bodies below for its BaseCall)
    GEText* Text(int64_t) { return this->GetGEText(); }
    int64_t Extra(uint32_t inVirtual, int64_t inA, int64_t inB, bool inSelf)
    {
        switch (inSelf ? 0 : inVirtual) {
        case EE_SCREENS_SV_BUTTON_UP: this->FireTriggerEvent(kControlTriggerButtonUp); return 0;
        case EE_SCREENS_SV_CHANGE_SELECTION_INDEX: return this->Call(UIListBoxCall::ChangeSelectionIndex, inA, inB);
        default: return 0;
        }
    }
    static bool EnterKey() { return UIControl::Key(EeUiKey::Enter)->GetValue() != 0; }
};

class EEUIShellEdit : public EEUIShellOf<UIEditBox, EEUIShellEdit> {
public:
    EEUIShellEdit(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inId, GEFont* inFont,
                  unsigned long inMaxChars, bool inNumbersOnly, const GERectangle& inRectangle, UIForm* inForm,
                  unsigned long inIndex, unsigned long inBorderThickness, bool inMultiLine, bool inPasswordBox)
        : EEUIShellOf(inId, inFont, inMaxChars, inNumbersOnly, inRectangle, inForm, inIndex, inBorderThickness,
                      inMultiLine, inPasswordBox)
    {
        this->Make(inKind, kEdit, static_cast<UIEditBox*>(this), inArgs);
    }
    void ProcessEnterKey() { EE_SHELL_IS(PROCESS_ENTER) ? (void)EE_SHELL_TO(PROCESS_ENTER) : UIEditBox::ProcessEnterKey(); }
    GEText* Text(int64_t) { return this->GetGEText(); }
    int64_t Extra(uint32_t inVirtual, int64_t, int64_t, bool inSelf)
    {
        return inVirtual == EE_SCREENS_SV_PROCESS_ENTER && !inSelf ? (UIEditBox::ProcessEnterKey(), 0) : 0;
    }
};

class EEUIShellSlider : public EEUIShellOf<UISlider, EEUIShellSlider> {
public:
    EEUIShellSlider(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inId,
                    const GERectangle& inRectangle, unsigned long inSliderStyle, UIForm* inForm, unsigned long inIndex,
                    unsigned long inBorderThickness)
        : EEUIShellOf(inId, inRectangle, inSliderStyle, inForm, inIndex, inBorderThickness)
    {
        this->Make(inKind, kSlider, static_cast<UISlider*>(this), inArgs);
    }
    void ChangeRange(unsigned long inValue) { EE_SHELL_IS(CHANGE_RANGE) ? (void)EE_SHELL_TO(CHANGE_RANGE, inValue) : UISlider::ChangeRange(inValue); }
    int64_t Extra(uint32_t inVirtual, int64_t inA, int64_t, bool inSelf)
    {
        return inVirtual == EE_SCREENS_SV_CHANGE_RANGE && !inSelf ? (UISlider::ChangeRange((unsigned long)inA), 0) : 0;
    }
};

// a plain control (UIControl, its pure virtuals EEUIRustControl's: nothing, 0): the paint areas, the icon bar. Its
// slots hold the C++ objects a kind's host cases need (the icon bar's bitmaps and sounds); EEUIRustControl's class
// ops are Rust's (the icon bar's: icon_bar_ops.rs over EEUIShell.cpp's shims). The slots (mSlots) are the Rust
// record EeScreensShellSlots (hud_fields.rs)
class EEUIShellControl : public EEUIShellOf<EEUIRustControl, EEUIShellControl>, public EeScreensShellSlots {
public:
    EEUIShellControl(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inId,
                     const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness)
        : EEUIShellOf(inId, inRectangle, inForm, inIndex, inBorderThickness), EeScreensShellSlots()
    {
        this->Make(inKind, kControl, static_cast<EEUIRustControl*>(this), inArgs);
    }
    ~EEUIShellControl() { this->Free(); }   // the kind's release still reaches the slots and RustOp
    const GE2DPoint& MouseLocation() const { return this->GetMouseLocation(); }
    void Capture() { this->CaptureMouse(); }
};

// a form (UIForm): its virtuals the kind's when it overrides them; a kind reaches the form's base calls and its own
// virtuals through EE_SCREENS_SH_FORM_BASE + v and EE_SCREENS_SH_FORM_SELF (the host's object is the UIForm*)
class EEUIShellForm : public UIForm, public EEUIShell {
public:
    EEUIShellForm(uint32_t inKind, const std::vector<int64_t>& inArgs, UIManager* inManager, const UIDbDataForms& inData,
                  bool inUseGDIForText)
        : UIForm(inManager, inData, inUseGDIForText)
    {
        this->Make(inKind, kForm, static_cast<UIForm*>(this), inArgs);
        ee_ui_form_set_kind(this->mRust, EeUiFormKind::Shell);
    }
    EEUIShellForm(uint32_t inKind, const std::vector<int64_t>& inArgs, unsigned long inControlCount,
                  unsigned long inControlGroupCount, UIManager* inManager, unsigned long inFormID, bool inUseGDIForText)
        : UIForm(inControlCount, inControlGroupCount, inManager, inFormID, inUseGDIForText)
    {
        this->Make(inKind, kForm, static_cast<UIForm*>(this), inArgs);
        ee_ui_form_set_kind(this->mRust, EeUiFormKind::Shell);
    }
    void Activate() { EE_SHELL_IS(ACTIVATE) ? (void)EE_SHELL_TO(ACTIVATE) : (void)this->FormBase(EeUiFormSlot::Activate); }
    void Deactivate() { EE_SHELL_IS(DEACTIVATE) ? (void)EE_SHELL_TO(DEACTIVATE) : (void)this->FormBase(EeUiFormSlot::Deactivate); }
    void SetHelpTextPopupLocation() { EE_SHELL_IS(HELP_POPUP) ? (void)EE_SHELL_TO(HELP_POPUP) : (void)this->FormBase(EeUiFormSlot::SetHelpTextPopupLocation); }
    long UpdateKeyboard() { return EE_SHELL_IS(UPDATE_KEYBOARD) ? (long)EE_SHELL_TO(UPDATE_KEYBOARD) : (long)this->FormBase(EeUiFormSlot::UpdateKeyboard); }
    long UpdateMouse() { return EE_SHELL_IS(UPDATE_MOUSE) ? (long)EE_SHELL_TO(UPDATE_MOUSE) : (long)this->FormBase(EeUiFormSlot::UpdateMouse); }
    void RelayoutForm(const GERectangle& inR) { EE_SHELL_IS(RELAYOUT) ? (void)EE_SHELL_TO(RELAYOUT, 0, 0, RectF(inR).f) : (void)this->FormBase(EeUiFormSlot::RelayoutForm, 0, 0, UIF4(inR)); }
    long UpdateTranslatedKey(const char* inKey, short inRepeat)
    {
        return EE_SHELL_IS(TRANSLATED_KEY) ? (long)EE_SHELL_TO(TRANSLATED_KEY, (int64_t)inKey, inRepeat)
                                           : (long)this->FormBase(EeUiFormSlot::UpdateTranslatedKey, (intptr_t)inKey, inRepeat);
    }
    int64_t BaseCall(uint32_t inVirtual, int64_t inA, int64_t inB, float* ioF)
    {
        switch (inVirtual) {
        case EE_SCREENS_SV_ACTIVATE: (void)this->FormBase(EeUiFormSlot::Activate); return 0;
        case EE_SCREENS_SV_DEACTIVATE: (void)this->FormBase(EeUiFormSlot::Deactivate); return 0;
        case EE_SCREENS_SV_HELP_POPUP: (void)this->FormBase(EeUiFormSlot::SetHelpTextPopupLocation); return 0;
        case EE_SCREENS_SV_UPDATE_KEYBOARD: return (long)this->FormBase(EeUiFormSlot::UpdateKeyboard);
        case EE_SCREENS_SV_UPDATE_MOUSE: return (long)this->FormBase(EeUiFormSlot::UpdateMouse);
        case EE_SCREENS_SV_RELAYOUT: (void)this->FormBase(EeUiFormSlot::RelayoutForm, 0, 0, UIF4(Rect(ioF))); return 0;
        case EE_SCREENS_SV_TRANSLATED_KEY: return this->FormBase(EeUiFormSlot::UpdateTranslatedKey, (intptr_t)inA, (short)inB);
        case EE_SCREENS_SV_DRAW_BACKGROUND: return (long)this->FormBase(EeUiFormSlot::DrawBackground, 0, 0, UIF4(Rect(ioF)));
        case EE_SCREENS_SV_CLOSE: (void)this->FormBase(EeUiFormSlot::Close); return 0;
        case EE_SCREENS_SV_COPY_DATA: return (long)this->FormBase(EeUiFormSlot::CopyData);
        case EE_SCREENS_SV_DRAW_POLYGONS: return (long)this->FormBase(EeUiFormSlot::DrawPolygons);
        case EE_SCREENS_SV_DRAW_TEXT: return (long)this->FormBase(EeUiFormSlot::DrawText);
        case EE_SCREENS_SV_OPEN: (void)this->FormBase(EeUiFormSlot::Open); return 0;
        case EE_SCREENS_SV_SET_RECTANGLE: (void)this->FormBase(EeUiFormSlot::SetRectangle, 0, 0, UIF4(Rect(ioF))); return 0;
        default: return 0;
        }
    }
    // the form's own virtual inVirtual through its vtable (a kind's override runs)
    int64_t SelfCall(uint32_t inVirtual)
    {
        switch (inVirtual) {
        case EE_SCREENS_SV_ACTIVATE: this->Activate(); return 0;
        case EE_SCREENS_SV_DEACTIVATE: this->Deactivate(); return 0;
        case EE_SCREENS_SV_UPDATE_KEYBOARD: return this->UpdateKeyboard();
        case EE_SCREENS_SV_UPDATE_MOUSE: return this->UpdateMouse();
        case EE_SCREENS_SV_CLOSE: this->Close(); return 0;
        case EE_SCREENS_SV_COPY_DATA: return this->CopyData();
        case EE_SCREENS_SV_DRAW_POLYGONS: return this->DrawPolygons();
        case EE_SCREENS_SV_OPEN: this->Open(); return 0;
        default: return 0;
        }
    }
    long DrawBackground(const GERectangle& inR)
    {
        return EE_SHELL_IS(DRAW_BACKGROUND) ? (long)EE_SHELL_TO(DRAW_BACKGROUND, 0, 0, RectF(inR).f) : (long)this->FormBase(EeUiFormSlot::DrawBackground, 0, 0, UIF4(inR));
    }
    void Close() { EE_SHELL_IS(CLOSE) ? (void)EE_SHELL_TO(CLOSE) : (void)this->FormBase(EeUiFormSlot::Close); }
    long CopyData() { return EE_SHELL_IS(COPY_DATA) ? (long)EE_SHELL_TO(COPY_DATA) : (long)this->FormBase(EeUiFormSlot::CopyData); }
    long DrawPolygons() { return EE_SHELL_IS(DRAW_POLYGONS) ? (long)EE_SHELL_TO(DRAW_POLYGONS) : (long)this->FormBase(EeUiFormSlot::DrawPolygons); }
    long DrawTextA() { return EE_SHELL_IS(DRAW_TEXT) ? (long)EE_SHELL_TO(DRAW_TEXT) : (long)this->FormBase(EeUiFormSlot::DrawText); }
    void Open() { EE_SHELL_IS(OPEN) ? (void)EE_SHELL_TO(OPEN) : (void)this->FormBase(EeUiFormSlot::Open); }
    void SetRectangle(const GERectangle& inR)
    {
        EE_SHELL_IS(SET_RECTANGLE) ? (void)EE_SHELL_TO(SET_RECTANGLE, 0, 0, RectF(inR).f) : (void)this->FormBase(EeUiFormSlot::SetRectangle, 0, 0, UIF4(inR));
    }
};


inline EEUIShell* EEUIShell::Of(UIForm* inForm)
{
    return inForm != NULL && inForm->GetKind() == EeUiFormKind::Shell ? static_cast<EEUIShellForm*>(inForm) : NULL;
}

// the file combo box (EEUIFileComboBox, shells_files.rs): "none", then inPath's files matching inPattern without their
// extensions; CreateEntries refills it, SelectFile selects the line of a name (else "none": kErrorNotFound)
UIComboBox* EEUIShellNewFileCombo(FSPath* inPath, const UString& inPattern, unsigned long inId, GEFont* inFont,
                                  const GE2DPoint& inLocation, unsigned long inWidth, UIForm* inForm, unsigned long inIndex);
inline void EEUIFileComboEntries(UIControl* inList) { EEUIShell::Op(inList, EE_SCREENS_SKOP_FILE_ENTRIES); }
inline long EEUIFileComboSelect(UIControl* inList, const UWideString& inName)
{
    return (long)EEUIShell::Op(inList, EE_SCREENS_SKOP_FILE_SELECT, (int64_t)&inName);
}

// f(the control shell inControl as its class), by its base (EEUIShell::mBase); 0 for a form shell
template <class F> int64_t EEUIShellAs(UIControl* inControl, F&& f)
{
    switch (EEUIShell::Of(inControl)->mBase) {
    case EEUIShell::kButton: return (int64_t)f(static_cast<EEUIShellButton*>(inControl));
    case EEUIShell::kRadio: return (int64_t)f(static_cast<EEUIShellRadio*>(inControl));
    case EEUIShell::kCheck: return (int64_t)f(static_cast<EEUIShellCheck*>(inControl));
    case EEUIShell::kCombo: return (int64_t)f(static_cast<EEUIShellCombo*>(inControl));
    case EEUIShell::kList: return (int64_t)f(static_cast<EEUIShellList*>(inControl));
    case EEUIShell::kEdit: return (int64_t)f(static_cast<EEUIShellEdit*>(inControl));
    case EEUIShell::kSlider: return (int64_t)f(static_cast<EEUIShellSlider*>(inControl));
    case EEUIShell::kControl: return (int64_t)f(static_cast<EEUIShellControl*>(inControl));
    default: return 0;
    }
}

#endif
