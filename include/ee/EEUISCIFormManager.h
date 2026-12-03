// EEUISCIFormManager (RECONSTRUCTION): the scenario info form's (0x13) manager. Rust-made whole since LLE/UI round 13
// (ee_game screens form_managers.rs EeScreensSciForm: the kind word, this record, the media strings; sci_calls.rs);
// this view of it is left only for User Interface Thread/EEUserInterface.cpp's two uses (the intro's media copy, the
// record's offset), to go with them.
#ifndef EE_EEUISCIFORMMANAGER_H
#define EE_EEUISCIFORMMANAGER_H
#include "rust/game/records.h"
#include "rust/game/screens.h"

#include "lle/UIFormManager.h"
#include "ee/EESMMediaStrings.h"

class EEUISCIFormManager : public UIFormManager, public EeScreensSciFormFields {
public:
    static EEUISCIFormManager* Get() { return reinterpret_cast<EEUISCIFormManager*>(ee_screens_sci_get()); }
    EESMMediaStrings mMediaStrings;         // EeScreensSciForm::mMediaStrings
};

#endif
