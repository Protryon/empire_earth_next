// C:\EEX\Empire Earth\Units\EEUnitClassUpgrade.cpp (file name inferred: no __FILE__; the class name). A player's copy
// of a unit class's stats (EEPlayer::mUnitClassUpgrades): 0x23b61a..0x23c332 (after EEUnitClassImprovement.cpp's range, at its end here; EEUnitGoal.cpp
// follows). Unit flags: the exe's module set. Two independent lock chains open it (EEDatabase.h's 0x56445c, then
// this unit's 0x564458: unguarded EEDatabaseLock instances), then the ctor, ??_G, dtor, Virtual04 (with
// GetImprovement's COMDAT), the dump line, the media selectors, the improvement forwarders, Init, Load,
// LoadButtons/LoadMedia (media load), Save, the media setters, SetMaxVelocity (speed), SetRange (range), UnloadButtons/UnloadMedia
// (media unload).
#include <windows.h>

#include "lle/LowLevelEngine.h"
#include "lle/UResourceFile.h"

#include "ee/EEUnit.h"
#include "ee/EEMedia.h"
#include "ee/EESoundObject.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEButtonObject.h"
#include "ee/EEAEManager.h"
#include "EEDatabase.h"
#include "ee/EmpireEarth.h"
#include "ee/EEStringIDs.h"
#include "ee/EEPlayer.h"            // EESavePrimitive
#include <string>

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
    case EE_UNITS_UPGRADE_OP_BUTTON_ACQUIRE: static_cast<EEButtonObject*>(inObject)->Acquire();
        return 0;
    case EE_UNITS_UPGRADE_OP_BUTTON_RELEASE: static_cast<EEButtonObject*>(inObject)->Release();
        return 0;
    case EE_UNITS_UPGRADE_OP_TEMPLATE_LOAD: gAEManager.LoadTemplateMedia((unsigned long)(uintptr_t)inObject);
        return 0;
    case EE_UNITS_UPGRADE_OP_TEMPLATE_UNLOAD: gAEManager.UnloadTemplateMedia((unsigned long)(uintptr_t)inObject);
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

// ---- EEUnitClassImprovement.cpp (file name inferred; until units round 15): a unit class's improvement levels
// (EEUnitClassUpgrade::mImprovement), 0x23a5bf..0x23b61a, just before this file's range. Improvement kinds
// (ee/EEImprovementIDs.h): 0 area effect, 1 attack, 2..7 the armours, 8 flight time or power, 9 hit points, 10
// leadership, 11 range, 12 repair, 14 speed, 15 transport. The arithmetic is Rust (ee_units improve.rs, improvement.rs);
// here the names, the shims and the records' host.
// (R5b.4, round 28: the class's and the upgrade's fields are read and written in place, ee_units improve.rs over the
// records; the step factors are the class's improvement table's, read there)

// Returns whether an improvement applies to a unit class: its upgrade flag, or a base stat above 0 (range above 1)
bool EEUnitClassImprovement::CanUpgrade(EEUnitClass* inUnitClass, long inImprovement) { return ee_units_improve_can_upgrade_class(inUnitClass, (int32_t)inImprovement); }

// Raises another record's improvements by this record's levels above 1, one level at a time, moving its upgrade's stats
void EEUnitClassImprovement::CopyLevelsTo(EEUnitClassUpgrade* inUpgrade, EEUnitClassImprovement* inTarget)
{
    ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_COPY_LEVELS, this->mLevels, &this->mTotalCost,
                         EEImprovementContext{inTarget, inUpgrade->mUnitClass, inUpgrade, NULL}, &EEImprovementHost, 0, 0);
}

// Builds the upgrade button's " + n" help text: the stat gain of the improvement's step to level inLevel + 1
void EEUnitClassImprovement::GetGainText(EEUnitClassUpgrade* inUpgrade, long inLevel, long inImprovement,
                                      UWideString& outText)
{
    outText = (" + " + std::to_string(ee_units_improve_gain_records(inUpgrade->mUnitClass, inUpgrade->mUnitClass->mImprovements, inUpgrade,
                                                                    this->mLevels, (int32_t)inLevel, (int32_t)inImprovement))).c_str();
}

// Returns an improvement's display name (flight time or power by the class; empty for unknown kinds)
void EEUnitClassImprovement::GetName(EEUnitClass* inUnitClass, long inImprovement, UWideString& outName)
{
    static const long kNames[16] = {IDS_AREA_EFFECT, IDS_IMPROVEMENT_ATTACK, IDS_ARROW, IDS_GUN, IDS_LASER,
                                    IDS_MISSILE, IDS_PIERCE, IDS_SHOCK, 0, IDS_IMPROVEMENT_HIT_POINTS,
                                    IDS_LEADERSHIP, IDS_IMPROVEMENT_RANGE, IDS_IMPROVEMENT_REPAIR, 0,
                                    IDS_IMPROVEMENT_SPEED, IDS_TRANSPORT};
    if (inImprovement == kImprovementFlightTimeOrPower)
        gResource->GetString(inUnitClass->mFlightTime > 0 ? IDS_IMPROVEMENT_FLIGHT_TIME : IDS_IMPROVEMENT_POWER, outName);
    else if ((unsigned long)inImprovement < 16 && kNames[inImprovement] != 0)
        gResource->GetString(kNames[inImprovement], outName);
    else
        outName = "";
}

// Raises (inDelta > 0) or lowers an improvement's level and points spent and moves the upgrade's stat as many steps
// (range also moves line of sight, hit points stay at least 1); does nothing without the class's improvement table
void EEUnitClassImprovement::ChangeLevel(EEUnitClass* inUnitClass, EEUnitClassUpgrade* inUpgrade, long inImprovement,
                                      long inDelta)
{
    ee_units_improve_change_level_records(inUnitClass, inUnitClass->mImprovements, inUpgrade, inUpgrade->mUnitClass,
                                          inUpgrade->mUnitClass->mProjectileClass, this->mLevels, &this->mTotalCost,
                                          (int32_t)inImprovement, (int32_t)inDelta);
}

// Reapplies every raised improvement to the upgrade's freshly reset stats (levels end unchanged; the points spent
// are recounted)
void EEUnitClassImprovement::Reapply(EEUnitClass* inUnitClass, EEUnitClassUpgrade* inUpgrade)
{
    ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_REAPPLY, this->mLevels, &this->mTotalCost,
                         EEImprovementContext{this, inUnitClass, inUpgrade, NULL}, &EEImprovementHost, 0, 0);
}

static_assert(sizeof(EEUnitClassImprovement::mLevels) == 0x40, "saved levels: 16 4-byte words on every target");

// Reads the levels (and points spent, recounted) from a saved game and applies them to the upgrade's stats; saves
// up to minor version 0xd8 drop leadership to level 1; returns the read error. The original's five version branches
// read: up to 0x17 the levels; up to 0x6a the levels and 16 old words (the second read's status); up to 0xa0 the
// levels; then the levels and the points spent (cleared)
long EEUnitClassImprovement::Load(EEUnitClass* inUnitClass, EEUnitClassUpgrade* inUpgrade,
                                  unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile)
{
    return ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_LOAD, this->mLevels, &this->mTotalCost,
                                EEImprovementContext{this, inUnitClass, inUpgrade, &inFile}, &EEImprovementHost,
                                (uint32_t)inMajorVersion, (uint32_t)inMinorVersion);
}

// Writes the levels and the points spent to the saved game; returns the first write error
long EEUnitClassImprovement::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile)
{
    return ee_units_improvement(EE_UNITS_IMPROVEMENT_DO_SAVE, this->mLevels, &this->mTotalCost,
                                EEImprovementContext{this, NULL, NULL, &outFile}, &EEImprovementHost, 0, 0);
}

// The C++ the record's Rust bodies call (ee_units improvement.rs): ChangeLevel on the context's record, the upgrade's
// name, the file's primitives (ee/EEPlayer.h EESavePrimitive)
int32_t EEImprovementHost(void* inContext, int32_t inOp, uint32_t inIndex, EeUnitsPlayerSaveIo* io)
{
    EEImprovementContext& c = *static_cast<EEImprovementContext*>(inContext);
    switch (inOp) {
    case EE_UNITS_IMPROVEMENT_CHANGE_LEVEL: c.mImprovement->ChangeLevel(c.mClass, c.mUpgrade, (long)inIndex, (long)io->i);
        return 0;
    case EE_UNITS_IMPROVEMENT_NAME_LOAD: return c.mUpgrade->mName.Load(*c.mFile);
    case EE_UNITS_IMPROVEMENT_NAME_SAVE: return c.mUpgrade->mName.Save(*c.mFile);
    }
    return EESavePrimitive(*c.mFile, inOp, io);
}
