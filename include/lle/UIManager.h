// C:\EEX\Low-Level Engine\User Interface\UIManager.h (RECONSTRUCTION). The UI root: the forms and the form stack,
// the visible forms, the queued form events, the shared control bitmaps, the music, and the rasterizer/sound/
// string-table handles. UIManager.cpp (0x10078c81..0x1007ba37, __FILE__ asserts) held the ctor and the out-of-line
// members; the inline members were emitted first by UIBackground.cpp (0x10059fdb..0x1005a269, declaration order).
// Vtable 0x10098b70 (13 slots, exported names). The original's sizeof was 0x12c (??_E stride, 0x1005a70d); its
// members are the Rust manager's now (see the class). Requires lle/UIForm.h (CreateForm).
#ifndef LLE_UIMANAGER_H
#define LLE_UIMANAGER_H

#include <stdint.h>

#include "lle/UIEvent.h"
#include "lle/UIForm.h"
#include "rust/ui/managerobj.h"
#include "rust/game/records.h"   // EeScreensUiManagerFields


// The UI database file names (exported globals; defined in Utilities, 0x1012ec10..)


// The class is whole in Rust (rust/crates/ee_ui/src/managerobj.rs, R6 ui round 17): its state (the event factories,
// the stack, the forms, the visible and copied forms, the queued events, the fonts, the music, the UI texture and the
// control bitmaps, the candidate window, the locks, the handles, the counts and flags) and every method but the
// database's are the Rust object mRust; UIManager.cpp holds the forwarders, the ctor and the dtor, the database's
// LoadDatabase, CreateBackgrounds and RemoveDatabase, the mouse buttons' statics and the host (the op switch,
// HostOp: a member, so that it has the friendship UIForm gives UIManager). Since LLE/UI round 10 it is the game's
// manager too (once EEUIManager, its one subclass: ee/EEUIManager.h), with no vtable: the game's members are its own.
class LLE_API UIManager : public EeScreensUiManagerFields {   // (the game's members: ee_screens ui_objects.rs)
public:
    // Creates the game's UI manager (EEUserInterface.cpp): the Rust manager (its locks, the UIControls texture and the
    // bitmaps cut from it, the shared mouse buttons, no music), then the game's event factories, UI database and forms
    // (ee_screens ui_manager.rs); inUnused is unused
    UIManager(GERasterizer* inRasterizer, unsigned long inNumberOfSurfaces, unsigned long inScreen, const UString& inUnused);
    // Destroys it: the scenario editor form, the game's members, then the Rust manager (the music, locks, texture,
    // bitmaps, forms, hot keys, IME window and database)
    ~UIManager();
    // Marks a rectangle dirty: on the top form directly, else on that form and every visible form above that overlaps it
    void AddDirtyRectangle(const GERectangle& inRectangle, UIForm* inForm) { this->CallRect(EeUiManagerCall::AddDirtyRectangle, (intptr_t)inForm, inRectangle); }
    // The game's (EEUserInterface.cpp, ee_screens ui_manager_calls.rs): its framed generic background for a background
    // table entry; its own controls from the UI database; the main game form as its class, other forms plain
    UIBackground* CreateUserDefinedBackground(const UIBackgroundTable& inTable);
    UIControl* CreateUserDefinedControl(UIControlsTable& inTable);
    UIForm* CreateForm(const UIDbDataForms& inData);
    GEBitmap* GetCheckDownOff() const { return reinterpret_cast<GEBitmap*>(this->Call(EeUiManagerCall::Bitmap, 12)); }
    GEBitmap* GetCheckOff() const { return reinterpret_cast<GEBitmap*>(this->Call(EeUiManagerCall::Bitmap, 11)); }
    UIForm* GetCurrentForm() const { return reinterpret_cast<UIForm*>(this->Call(EeUiManagerCall::CurrentForm)); }
    // Returns the form with the given ID (NULL: none)
    UIForm* GetFormByID(unsigned long inID) const
    {
        // an unknown ID gives NULL (the original returned the word one past the end of the form list)
        return reinterpret_cast<UIForm*>(this->Call(EeUiManagerCall::FormById, (intptr_t)inID));
    }
    GEBitmap* GetRadioDownOff() const { return reinterpret_cast<GEBitmap*>(this->Call(EeUiManagerCall::Bitmap, 18)); }
    GEBitmap* GetRadioOff() const { return reinterpret_cast<GEBitmap*>(this->Call(EeUiManagerCall::Bitmap, 17)); }
    GERasterizer* GetRasterizer() const { return reinterpret_cast<GERasterizer*>(this->Call(EeUiManagerCall::Rasterizer)); }
    unsigned long GetScreen() const { return (unsigned long)this->Call(EeUiManagerCall::Screen); }
    SESoundManager* GetSoundManager() const { return reinterpret_cast<SESoundManager*>(this->Call(EeUiManagerCall::SoundManager)); }
    UResourceFile* GetStringTable() const { return reinterpret_cast<UResourceFile*>(this->Call(EeUiManagerCall::StringTable)); }
    unsigned long GetUITextureBitDepth() const { return (unsigned long)this->Call(EeUiManagerCall::TextureBitDepth); }
    // Loads the UI database (fonts, forms, backgrounds, controls, control and form events, hot keys) from a directory
    void LoadDatabase(FSPath* inPath, const UString& inDirectory) { ee_ui_manager_load_database(this, inPath, &inDirectory); }
    void LockUIForCopyData() { this->Call(EeUiManagerCall::LockForCopy, 0); }
    // Closes the top form, re-shows the forms it covered, redraws its area and activates the form below; returns OK
    long Pop() { return (long)this->Call(EeUiManagerCall::Pop); }
    // Pops forms until the given one is on top, when it is on the stack; returns OK (each Pop does)
    long PopTo(UIForm* inForm) { return (long)this->Call(EeUiManagerCall::PopTo, (intptr_t)inForm); }
    // Opens a form on top of the stack (unless already stacked), deactivating the old top; returns OK
    long Push(UIForm* inForm) { return (long)this->Call(EeUiManagerCall::Push, (intptr_t)inForm); }
    // Marks every visible form and all its controls dirty
    void RedrawAll() { this->Call(EeUiManagerCall::RedrawAll); }
    void RegisterControlEventCallback(UIEvent* (*inCallback)(UIForm*, unsigned long)) { this->Call(EeUiManagerCall::RegisterControlCallback, (intptr_t)inCallback); }
    void RegisterFormEventCallback(UIEvent* (*inCallback)(UIManager*, unsigned long)) { this->Call(EeUiManagerCall::RegisterFormCallback, (intptr_t)inCallback); }
    // Swaps the left and right mouse buttons when the left-handed setting changes
    static void SetMouseLeftHanded(bool inLeftHanded) { ee_ui_manager_set_mouse_left_handed(inLeftHanded); }
    // Sets the music volume; stops the music at 0 and restarts the last track (or the intro) when raised from 0
    void SetMusicVolume(float inVolume) { this->CallPoint(EeUiManagerCall::SetMusicVolume, inVolume, 0.0f); }
    // Loads and starts a music track unless it is the current one (names compared lower-cased)
    void StartMusic(const UWideString& inFileName) { this->Call(EeUiManagerCall::StartMusic, (intptr_t)(const char*)inFileName); }
    void UnlockUIForCopyData() { this->Call(EeUiManagerCall::LockForCopy, 1); }
    // The game's (EEUserInterface.cpp, ee_screens ui_manager.rs): F9 screenshots outside text entry, then the keys
    // passed to the top form when the keyboard changed, a control holds it, or an update is forced; the mouse location
    // and buttons to the top form when the mouse changed, it is captured, or an update is forced
    long UpdateKeyboard();
    long UpdateMouse(const GE2DPoint& inMouseLocation);
    // The game's message boxes and scenario editor (ee/EEUIManager.h)
    void DisplayCancel(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm, void (*inCallback)(UIForm*),
                       UIForm* inCancel);
    void DisplayYesNoCancel(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm, void (*inYes)(UIForm*),
                            void (*inNo)(UIForm*));
    void DisplayMessage(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm, void (*inCallback)(UIForm*),
                        bool inFlag);
    void DisplayPasswordPrompt(const UWideString& inMessage, unsigned long inAlignment,
                               void (*inCallback)(const char*), bool inFlag);
    void DisplayQuestion(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm, void (*inYes)(UIForm*),
                         void (*inNo)(UIForm*));
    void StartScenarioEditor();
    // the record's forms as their classes (+0x12c GetFormByID(0xb) in the ctor; +0x130 CreateScenarioEditor's)
    class EEUIFScenarioEditor* GetScenarioEditorForm() const { return (class EEUIFScenarioEditor*)this->mScenarioEditorForm; }
    class EEUIFMainGame* GetMainGameForm() const { return (class EEUIFMainGame*)this->mMainGameForm; }
    // the Rust manager's calls out that are not Rust's (ee_ui lle_manager.rs: ee_ui_manager_host comes first)
    // the forwarders' one call into the Rust manager (with a rectangle, with two floats)
    intptr_t Call(EeUiManagerCall inCall, intptr_t inA = 0, intptr_t inB = 0, intptr_t inC = 0, float* ioF = NULL) const { return ee_ui_manager_call(this->mRust, inCall, inA, inB, inC, ioF); }
    intptr_t CallRect(EeUiManagerCall inCall, intptr_t inA, const GERectangle& inRectangle) const { return this->Call(inCall, inA, 0, 0, UIF4(inRectangle)); }
    intptr_t CallPoint(EeUiManagerCall inCall, float inX, float inY) const { return this->Call(inCall, 0, 0, 0, UIF4(inX, inY)); }

    URust<EeUiManager> mRust;                     // the state (managerobj.rs)
    // (the original's sMouseLeftHanded is Rust's: ee_ui lle_manager.rs, ee_ui_mouse_left_handed)
};

#endif
