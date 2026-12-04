// C:\EEX\Empire Earth\User Interface Thread\EEUIFMGStatusBox.h (RECONSTRUCTION; file name inferred).
// The main group's status box (sizeof 0xb0 from the `new` in EEUIFMGMainGroup's ctor 0x267ec8; ctor 0x26ada8; the dtor
// is ICF-folded into the empty 0xe123d; no vtable seen). Only what EEUIFMGMainGroup.cpp uses; (provisional names)
#ifndef EE_EEUIFMGSTATUSBOX_H
#define EE_EEUIFMGSTATUSBOX_H

#include "rust/game/records.h"
#include "rust/game/screens.h"   // EeScreensStatusBoxFields
#include <stdint.h>

#include "lle/GETextureManager.h"   // GETextureDescription (the call record's)

// The host's record of one status box call (ee_screens status_box.rs): the box, the unit (Fill, Refresh), the
// complex unit (UpdateQueuedCounts), the held text (the original's `theText`), LoadIcons' description and textures
struct EEUIFMGStatusBoxCall : public EeScreensStatusBoxCallObjects {   // the pointers: the Rust record (hud_fields.rs)
    UWideString mText;
    GETextureDescription mDescription;
    // the record of a call (a temporary's, for the full expression)
    EEUIFMGStatusBoxCall* Ptr() { return this; }
};
static_assert(offsetof(EEUIFMGStatusBoxCall, mText) == sizeof(EeScreensStatusBoxCallObjects), "hud_direct.rs BoxCallHead");


// the members are the Rust record EeScreensStatusBoxFields' (ee_screens main_form_fields.rs), the class's only base:
// the box's pointer is the record's (status_box.rs reads it through the call record)
class EEUIFMGStatusBox : public EeScreensStatusBoxFields {
public:
    EEUIFMGStatusBox(UIForm* inForm) { ee_screens_status_box_init(this, inForm); }   // (main_form_fields.rs)
    ~EEUIFMGStatusBox() {}                    // (ICF-folded into the empty 0xe123d)
    // 0x26c4fe: loads the three unit improvement textures and points the 50 attribute icons at their cells
    static void LoadIcons() { ee_screens_status_box_load_icons(EEUIFMGStatusBoxCall{{NULL, NULL, NULL}}.Ptr()); }
    // Releases the 50 attribute icon bitmaps
    // (status_box_calls.rs)
    static void UnloadIcons() { ee_screens_sb_unload_icons(); }
    // Reloads the three unit improvement textures (after a device loss); returns the first error
    // (status_box_calls.rs)
    static long ReloadIcons() { return (long)ee_screens_sb_reload_icons(); }              // 0x26dcd9 (ReloadTexture of the three textures)
};

#endif
