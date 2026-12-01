// C:\EEX\Empire Earth\Calamities\EECalamityManager.h (RECONSTRUCTION; file name inferred). The calamity classes
// Layout proven: EECalamityManager sizeof 0x24 = its new-site size, ctor 0xadf97 exact in EECalamityManager.cpp. Member
// names are provisional.
// by enum (one per dbcalamity.dat record) and the active calamities. EECalamityManager.cpp is 0xadf97..0xaebb7
// (__FILE__ 0x4b9850); vtable 0x43c714, RTTI EECalamityManager > USingleton<EECalamityManager>; sizeof 0x24 (the
// GetInstance COMDAT's new). Method names are provisional (by behaviour) except where an assert names a local.
// Requires lle/LowLevelEngine.h, lle/USingleton.h, <stdio.h> (FILE).
#ifndef EE_EECALAMITYMANAGER_H
#define EE_EECALAMITYMANAGER_H
#include "lle/USingleton.h"

class EECalamity;
class EECalamityClass;
class EEPlayer;
class FSFileSpec;

// A calamity class's enum (EECalamityEnum; dbcalamity.dat +0x84, EECalamityClass::mClassEnum): Rust's enums (ee_sim game_ids.rs), emitted back as plain C++ enums with their evidence comments.
#include "rust/sim/game_ids.h"
#include "rust/game/records.h"
#include "rust/sim/records.h"

// Game core round 25: the two lists are the record EeCalamityManagerFields (Rust-owned arrays, first so the record is
// at the manager's address; the Rust grows and frees them: gamecpp calamity_objects.rs)
class EECalamityManager : public EeCalamityManagerFields, public USingleton<EECalamityManager> {
public:
    EECalamityManager() : EeCalamityManagerFields() {  }
    // (no vtable, LLE/UI round 9: the original's three slots, the destructor 0xadfe9, DumpOutOfSynch 0xae6df and
    // GetOutOfSynchChecksum 0xae7eb, had no override; the last two are Rust's, ee_gamecpp_calamity_dump_all and
    // ee_gamecpp_calamity_checksum_all, called directly)

    // 0xae526/0xae5ac/0xae66b: a new calamity of class inClassEnum (false if the class or a unit is missing)
    bool CreateGlobalCalamity(unsigned long inClassEnum, unsigned long inCasterUnitID, unsigned long inPlayerNumber);
    bool CreateLocationCalamity(unsigned long inClassEnum, unsigned long inCasterUnitID, long inX, long inY, unsigned long inPlayerNumber);
    bool CreateUnitCalamity(unsigned long inClassEnum, unsigned long inCasterUnitID, unsigned long inTargetUnitID, unsigned long inPlayerNumber);
    // 0xae71d: 0 past the end
    EECalamityClass* GetCalamityClass(const EECalamityEnum& inClassEnum) const;
    // 0xae774: 0 past the end
    EECalamityClass* GetCalamityClass(unsigned long inClassEnum) const;
    unsigned long GetCalamityClassCount() const { return (unsigned long)this->mCalamityClasses.mCount; }  // inline (out-of-line COMDAT 0x138e4b, 33 callers; EESETSETGameCalamity::Virtual14; provisional name)
    bool GetCalamityClassIndex(EECalamityClass* inClass, long& outIndex);
    // 0xae7c5 (the class's Virtual14)
    bool GetCalamityType(EECalamityEnum inClassEnum, long& outType);
    bool IsCalamityActive(long inClassEnum);
    // 0xae834 (the class's Virtual28)
    void LoadMedia(EEPlayer* inPlayer, const EECalamityEnum& inClassEnum);
    // 0xae966 (the class's Virtual34)
    void UnloadMedia(EEPlayer* inPlayer, const EECalamityEnum& inClassEnum);

    // the class of inClassEnum (false if there is none; the original's dynamic_cast to the volcano's base)
    bool GetCalamityClass(unsigned long inClassEnum, EECalamityClass*& outClass)
    {
        outClass = this->GetCalamityClass(inClassEnum);
        return outClass != NULL;
    }
    // +0x04 mCalamities, +0x14 mCalamityClasses (by enum) in the original: the record's
};

#endif
