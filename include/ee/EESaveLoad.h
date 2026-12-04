// EESaveLoad.h
#ifndef EE_EESAVELOAD_H
#define EE_EESAVELOAD_H
#include "rust/game/gamecpp.h"

inline UWideString gLoadSaveErrorMessage;

const long keeslSaveGameInvalid = 0x1bf1;
const long keeCouldntOpenFile = 0x1bf0;     // ESVERIFY text 0x4bfa44 (EEGameState::Create)

inline long SaveGame(const UString& inFileName, unsigned long inTime, bool inFlag, UString inDescription)
{
    return ee_gamecpp_ps_save_game(&inFileName, inTime, inFlag, &inDescription);   // gamecpp persist_save.rs
}
inline UString GetSaveTextName(const UString& inName, bool inFlag)
{
    return UString(ee_gamecpp_save_text_name((const char*)inName, inName.GetLength(), inFlag));   // persist_text.rs
}
#endif
