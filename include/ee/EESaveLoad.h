// C:\EEX\Empire Earth\Persistent\EESaveLoad.h (RECONSTRUCTION; file name inferred). The free functions
// of EESaveLoad.cpp (0x14c6b1..0x14e839) that other units call, and its global error message. Names are provisional
// (by behaviour). Requires lle/UString.h, lle/UWideString.h.
#ifndef EE_EESAVELOAD_H
#define EE_EESAVELOAD_H

#include "rust/game/gamecpp.h"

// the last save/load error message (0x531c70; EESaveLoad's functions pass it as their error out-parameter, and the
// game and the scenario editor read it; gamecpp persist_save.rs writes it)
inline UWideString gLoadSaveErrorMessage;

// the resource string ids of the save/load errors (names from the ESVERIFY text 0x4c1b94)
const long keeslSaveGameInvalid = 0x1bf1;
const long keeCouldntOpenFile = 0x1bf0;     // ESVERIFY text 0x4bfa44 (EEGameState::Create)

// 0x14d066: saves the game to inFileName (an FSFileSpec built from it), inTime = TMGetTime(), inDescription by value;
// returns 0 on success (EEASaveGame::Virtual4, EEMLoadOrSaveGame 0xc10f1; provisional name)
inline long SaveGame(const UString& inFileName, unsigned long inTime, bool inFlag, UString inDescription)
{
    return ee_gamecpp_ps_save_game(&inFileName, inTime, inFlag, &inDescription);   // gamecpp persist_save.rs
}
// 0x14c741: the save file name for inName (EEAQuickSaveLoad::Virtual4) (provisional name; types inferred)
inline UString GetSaveTextName(const UString& inName, bool inFlag)
{
    return UString(ee_gamecpp_save_text_name((const char*)inName, inName.GetLength(), inFlag));   // persist_text.rs
}
// (TrimAutoSaves 0x14cbc7, WriteSaveGame 0x14ce06 and GetDateText 0x14ced5: gamecpp persist_save.rs's and persist_text.rs's)
// loads a saved game (or scenario) by name from a directory (EESaveLoad.cpp; EEMessage.cpp and EECommandLine.cpp
// declare it too)
inline long EELoadSavedGameFile(const UString& inFileName, bool inFlag1, bool inFlag2, UString inDirectory, bool inArg)
{
    return ee_gamecpp_ps_load_from_directory(&inFileName, inFlag1, inFlag2, &inDirectory, inArg);
}

#endif
