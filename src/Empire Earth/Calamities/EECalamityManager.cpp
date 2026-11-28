// C:\EEX\Empire Earth\Calamities\EECalamityManager.cpp (__FILE__ 0x4b9850). The calamity classes and the active
// calamities: 0xadf97..0xaebb7. Unit flags: the exe's module set.
// The unit closes with its template COMDATs: vector<EECalamity*>::push_back (0xaea04), USingleton's ??_G (0xaea30),
// DeleteVectorContents<EECalamity> (0xaea54), GetCalamityClass<EEGlobalCalamityClass> (0xaea85),
// <EELocationCalamityClass> (0xaeaec), DeleteVectorContents<EECalamityClass> (0xaeb53). The three bases' units
// (EEGlobalCalamityClass.cpp, EELocationCalamityClass.cpp 0xb6f21, EEUnitCalamityClass.cpp 0xb70cc) are folded into
// EECalamityClass and the creations below (calamities lane, round 4).
#include <windows.h>
#include <stdio.h>

#include "lle/LowLevelEngine.h"

#include "ee/EEEffectManager.h"
#include "ee/EECalamity.h"
#include "rust/game/gamecpp.h"
#include "ee/EECalamityManager.h"



// Creates a unit of the class at the transformation for the player (-1: the calamity's player); NULL if the class
// does not exist
// cdecl; the hurricane and volcano calamities call it (provisional name). It sits after the unit's template COMDATs
// in the original.
EEUnit* EECreateCalamityUnit(EECalamity* inCalamity, long inUnitClass, GETransformation& inTransformation,
                             long inPlayerNumber)
{
    return (EEUnit*)ee_gamecpp_calamity_create_unit(inCalamity, inUnitClass, &inTransformation, inPlayerNumber);
}

// out of line from ee/EECalamityManager.h (its Rust function headers stay out of it)
void EECalamityManager::DumpOutOfSynch(FILE* inFile) { ee_gamecpp_calamity_dump_all(this, inFile); }
long EECalamityManager::GetOutOfSynchChecksum() { return ee_gamecpp_calamity_checksum_all(this); }
void EECalamityManager::DestroyCalamities() { ee_gamecpp_calamity_destroy_all(this); }
bool EECalamityManager::CreateGlobalCalamity(unsigned long inClassEnum, unsigned long inCasterUnitID, unsigned long inPlayerNumber) { return ee_gamecpp_calamity_create(this, 0, inClassEnum, inCasterUnitID, 0, 0, 0, inPlayerNumber); }
bool EECalamityManager::CreateLocationCalamity(unsigned long inClassEnum, unsigned long inCasterUnitID, long inX, long inY, unsigned long inPlayerNumber) { return ee_gamecpp_calamity_create(this, 1, inClassEnum, inCasterUnitID, 0, inX, inY, inPlayerNumber); }
bool EECalamityManager::CreateUnitCalamity(unsigned long inClassEnum, unsigned long inCasterUnitID, unsigned long inTargetUnitID, unsigned long inPlayerNumber) { return ee_gamecpp_calamity_create(this, 2, inClassEnum, inCasterUnitID, inTargetUnitID, 0, 0, inPlayerNumber); }
EECalamityClass* EECalamityManager::GetCalamityClass(const EECalamityEnum& inClassEnum) const { return (EECalamityClass*)ee_gamecpp_calamity_class_of(const_cast<EECalamityManager*>(this), inClassEnum); }
EECalamityClass* EECalamityManager::GetCalamityClass(unsigned long inClassEnum) const { return (EECalamityClass*)ee_gamecpp_calamity_class_of(const_cast<EECalamityManager*>(this), inClassEnum); }
bool EECalamityManager::GetCalamityClassIndex(EECalamityClass* inClass, long& outIndex) { return ee_gamecpp_calamity_index(this, inClass, true, &outIndex); }
bool EECalamityManager::GetCalamityType(EECalamityEnum inClassEnum, long& outType) { return ee_gamecpp_calamity_type(this, inClassEnum, &outType); }
bool EECalamityManager::IsCalamityActive(long inClassEnum) { return ee_gamecpp_calamity_is_active(this, inClassEnum); }
void EECalamityManager::LoadMedia(EEPlayer* inPlayer, const EECalamityEnum& inClassEnum) { ee_gamecpp_calamity_class_media(this, inPlayer, inClassEnum, true); }
void EECalamityManager::Restore(unsigned long inMajorVersion, unsigned long inMinorVersion, std::vector<EECalamity*>& inCalamities) { ee_gamecpp_calamity_restore(this, inMajorVersion, inMinorVersion, &inCalamities); }
void EECalamityManager::UnloadMedia(EEPlayer* inPlayer, const EECalamityEnum& inClassEnum) { ee_gamecpp_calamity_class_media(this, inPlayer, inClassEnum, false); }

