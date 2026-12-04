// EECivilizationBuilder.h
#ifndef EE_EECIVILIZATIONBUILDER_H
#define EE_EECIVILIZATIONBUILDER_H
#include "ee/EECivUpgrade.h"
#include "rust/game/screens.h"   // the builder (civ_whole.rs)

class UString;

long CivBuilderSaveCivilization(const UString& inName, bool inOverwrite);  // 0x28015d (the edited civilization as inName)
inline void CivBuilderEditCurrentCivilization() { ee_screens_cb_edit_current(); }   // 0x280bb1 (the current player's civilization edited)
#endif
