// C:\EEX\Empire Earth\Units\EEUnitClassUpgrade.cpp (file name inferred: no __FILE__; the class name). A player's copy
// of a unit class's stats (EEPlayer::mUnitClassUpgrades): 0x23b61a..0x23c332 (after EEUnitClassImprovement.cpp; EEUnitGoal.cpp
// follows). Unit flags: the exe's module set. Two independent lock chains open it (EEDatabase.h's 0x56445c, then
// this unit's 0x564458: unguarded EEDatabaseLock instances), then the ctor, ??_G, dtor, Virtual04 (with
// GetImprovement's COMDAT), the dump line, the media selectors, the improvement forwarders, Init, Load,
// LoadButtons/LoadMedia (media load), Save, the media setters, SetMaxVelocity (speed), SetRange (range), UnloadButtons/UnloadMedia
// (media unload).
#include <windows.h>

#include "lle/LowLevelEngine.h"

#include "ee/EEUnit.h"
#include "ee/EEMedia.h"
#include "ee/EESoundObject.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEButtonObject.h"
#include "ee/EEAEManager.h"
#include "EEDatabase.h"
#include "rust/game/screens.h"
#include "rust/sim/units.h"
#include "rust/game/gamecpp.h"

#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

// Second unguarded lock chain at 0x23b664; independent technology-media readers use 0x564458.
static EEDatabaseLock sUnitClassUpgradeLock;

// (the sounds' round robins 0x564460, 0x564464 are Rust's: upgrade_media.rs)

// Creates a player's copy of a unit class's stats, unnamed, with no media or buttons loaded
EEUnitClassUpgrade::EEUnitClassUpgrade(EEUnitClass* inUnitClass)
{
    this->mUnitClass = inUnitClass;
    this->mName = "";
    this->mMediaCount = 0;
    this->mButtonLoadCount = 0;
    this->mIsLoadingMedia = false;
    this->mIsLoadingButtons = false;
    this->mTerrainMask = 0;
    this->Init();
}

// port (the groups lane, round 1): the media bodies are Rust (ee_units upgrade_media.rs) over the eight media members
// (mButton .. mSelectionSounds[1], contiguous), the busy flags and the record's counts; each C++ call is one case of
// ee_units_upgrade_host
static_assert(offsetof(EEUnitClassUpgrade, mIsLoadingButtons) == offsetof(EEUnitClassUpgrade, mIsLoadingMedia) + 1,
              "the busy flags are adjacent");

// The C++ the media bodies call (ee_units upgrade_media.rs; EE_UNITS_UPGRADE_OP_*)
extern "C" long ee_units_upgrade_host(int32_t inOp, void* inUpgrade, void* inObject, void* inPlayer)
{
    EEUnitClassUpgrade* theUpgrade = static_cast<EEUnitClassUpgrade*>(inUpgrade);
    switch (inOp) {
    case EE_UNITS_UPGRADE_OP_SOUND_LOAD: return static_cast<EESoundObject*>(inObject)->LoadMedia();
    case EE_UNITS_UPGRADE_OP_SOUND_UNLOAD: static_cast<EESoundObject*>(inObject)->UnloadMedia();
        return 0;
    case EE_UNITS_UPGRADE_OP_MODEL_LOAD: static_cast<EEModel*>(inObject)->LoadMedia();
        return 0;
    case EE_UNITS_UPGRADE_OP_MODEL_UNLOAD: static_cast<EEModel*>(inObject)->UnloadMedia();
        return 0;
    case EE_UNITS_UPGRADE_OP_BUTTON_ACQUIRE: ee_gamecpp_db_button_acquire(static_cast<EEButtonObject*>(inObject));
        return 0;
    case EE_UNITS_UPGRADE_OP_BUTTON_RELEASE: ee_gamecpp_db_button_release(static_cast<EEButtonObject*>(inObject));
        return 0;
    case EE_UNITS_UPGRADE_OP_TEMPLATE_LOAD: ee_screens_aem_template_media((uintptr_t)&gAEManager, (unsigned long)(uintptr_t)inObject, true);
        return 0;
    case EE_UNITS_UPGRADE_OP_TEMPLATE_UNLOAD: ee_screens_aem_template_media((uintptr_t)&gAEManager, (unsigned long)(uintptr_t)inObject, false);
        return 0;
    case EE_UNITS_UPGRADE_OP_CLASS_LOAD_MEDIA: theUpgrade->mUnitClass->LoadMedia(static_cast<EEPlayer*>(inPlayer));
        return 0;
    case EE_UNITS_UPGRADE_OP_CLASS_UNLOAD_MEDIA: theUpgrade->mUnitClass->UnloadMedia(static_cast<EEPlayer*>(inPlayer));
        return 0;
    case EE_UNITS_UPGRADE_OP_CLASS_LOAD_BUTTONS: theUpgrade->mUnitClass->LoadButtons(static_cast<EEPlayer*>(inPlayer));
        return 0;
    case EE_UNITS_UPGRADE_OP_CLASS_UNLOAD_BUTTONS: theUpgrade->mUnitClass->UnloadButtons(static_cast<EEPlayer*>(inPlayer));
        return 0;
    case EE_UNITS_UPGRADE_OP_DATABASE_ENTER: sDatabaseLock.mLock->Enter();
        return 0;
    case EE_UNITS_UPGRADE_OP_DATABASE_LEAVE: sDatabaseLock.mLock->Leave();
        return 0;
    case EE_UNITS_UPGRADE_OP_UPGRADE_ENTER: sUnitClassUpgradeLock.mLock->Enter();
        return 0;
    case EE_UNITS_UPGRADE_OP_UPGRADE_LEAVE: sUnitClassUpgradeLock.mLock->Leave();
        return 0;
    case EE_UNITS_UPGRADE_OP_SLEEP: PlatSleep(1);
        return 0;
    }
    return 0;
}

// Writes the class name and media count to the dump file when the copy's media is still loaded
void EEUnitClassUpgrade::DumpMediaCount(FSFileSpec& inFile)
{
    if (this->mMediaCount > 0)
        fprintf(inFile, "\t%s has a media count of %ld\n", (const char*)this->mUnitClass->mName, this->mMediaCount);
}

// Sets the top speed and scales acceleration and turn rates (turret too) by its ratio to the class's; updates the
// inverses
void EEUnitClassUpgrade::SetMaxVelocity(float inValue) { ee_units_upgrade_set_max_velocity(this, this->mUnitClass, inValue); }  // New (R5b.4, round 28): ee_units stats.rs

// Sets the range and the projectile's launch speed to reach it at 45 degrees (a bomb: its top speed; a Roman
// Legionnaire aims for its heal range; no projectile: 0)
void EEUnitClassUpgrade::SetRange(float inValue) { ee_units_upgrade_set_range(this, this->mUnitClass, this->mUnitClass->mProjectileClass, inValue); }  // New (R5b.4, round 28): ee_units improve.rs

// out of line from ee/EEUnitClassImprovement.h (its Rust function headers stay out of it)
EEUnitClassImprovement::EEUnitClassImprovement() { ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_RESET, this->mLevels, &this->mTotalCost, NULL, &EEImprovementHost, 0, 0); }
long EEUnitClassImprovement::GetCost(long inImprovement) { return ee_units_improve_cost((int32_t)inImprovement); }

// out of line from ee/EEUnit.h (its Rust function headers stay out of it)
EEUnitClassUpgrade::~EEUnitClassUpgrade() { this->Media(EE_UNITS_UPGRADE_MEDIA_DESTROY, 0, NULL, NULL); }

uint64_t EEUnitClassUpgrade::Media(int32_t inOp, long inArg, EEPlayer* inPlayer, void* inValue)
{
    EeUnitsUpgradeMedia theMedia = {reinterpret_cast<void**>(&this->mButton), const_cast<bool*>(&this->mIsLoadingMedia),
                                    static_cast<EeUnitsUnitClassUpgradeFields*>(this), this, inPlayer};
    return ee_units_upgrade_media(&theMedia, inOp, inArg, inValue);
}

void EEUnitClassUpgrade::Init() { ee_units_uc_rest(EE_UNITS_UC_DO_R_UPGRADE_INIT, NULL, NULL, (uint64_t)(uintptr_t)this, 0, 0, NULL); }
EESoundObject* EEUnitClassUpgrade::GetSelectionSound(long inIndex) { return reinterpret_cast<EESoundObject*>(this->Media(EE_UNITS_UPGRADE_MEDIA_SELECTION_SOUND, inIndex, NULL, NULL)); }
EESoundObject* EEUnitClassUpgrade::GetAcknowledgeSound(long inIndex) { return reinterpret_cast<EESoundObject*>(this->Media(EE_UNITS_UPGRADE_MEDIA_ACKNOWLEDGE_SOUND, inIndex, NULL, NULL)); }
void EEUnitClassUpgrade::LoadButtons(EEPlayer* inPlayer) { this->Media(EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS, 0, inPlayer, NULL); }
void EEUnitClassUpgrade::LoadMedia(EEPlayer* inPlayer, long inMediaFlags) { this->Media(EE_UNITS_UPGRADE_MEDIA_LOAD, inMediaFlags, inPlayer, NULL); }
void EEUnitClassUpgrade::UnloadButtons(EEPlayer* inPlayer) { this->Media(EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS, 0, inPlayer, NULL); }
long EEUnitClassUpgrade::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_UPGRADE_LOAD, this->mImprovement.mLevels, &this->mImprovement.mTotalCost, EEImprovementContext{&this->mImprovement, this->mUnitClass, this, &inFile}, &EEImprovementHost, (uint32_t)inMajorVersion, (uint32_t)inMinorVersion); }
void EEUnitClassUpgrade::UnloadMedia(EEPlayer* inPlayer) { this->Media(EE_UNITS_UPGRADE_MEDIA_UNLOAD, 0, inPlayer, NULL); }
long EEUnitClassUpgrade::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_UPGRADE_SAVE, this->mImprovement.mLevels, &this->mImprovement.mTotalCost, EEImprovementContext{&this->mImprovement, this->mUnitClass, this, &outFile}, &EEImprovementHost, 0, 0); }
void EEUnitClassUpgrade::SetAcknowledgeSound(EESoundObject* inSound, long inIndex) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_ACKNOWLEDGE + inIndex, NULL, inSound); }
void EEUnitClassUpgrade::SetCreationSound(EESoundObject* inSound) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_CREATION, NULL, inSound); }
void EEUnitClassUpgrade::SetDeathSound(EESoundObject* inSound) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_DEATH, NULL, inSound); }
void EEUnitClassUpgrade::SetModel(EEModel* inModel) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_MODEL, NULL, inModel); }
void EEUnitClassUpgrade::SetButton(EEButtonObject* inButton) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_BUTTON, NULL, inButton); }
void EEUnitClassUpgrade::SetSelectionSound(EESoundObject* inSound, long inIndex) { this->Media(EE_UNITS_UPGRADE_MEDIA_SET, EE_UNITS_MEDIA_SELECTION + inIndex, NULL, inSound); }

