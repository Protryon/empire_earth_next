// C:\EEX\Empire Earth\Empire Earth\EEEnvironmentManager.cpp (name from RTTI EEEnvironmentManager; no __FILE__).
// 0x12ed4e..0x12f4b2: the weather manager (ctor, ??_G, dtor, the storm test, CreateDefault, the update, Load,
// RepairPointers, Save, the effect switch, the storm list, the wind). EEEMStorm.cpp ends at 0x12ed4e, EEGameOptions.cpp
// starts at 0x12f4b2. Unit flags: the exe's module set (provisional names).
#include <windows.h>
#include <vector>

#include "lle/LowLevelEngine.h"
#include "lle/GEColor.h"
#include "lle/FSRestorable.h"
#include "lle/FSPersistent.h"

#include "ee/EEMedia.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEEnvironmentManager.h"
#include "rust/game/gamecpp.h"

// Creates the weather manager, disabled, with no storms, calm wind and at most three storms at a time (the wind's
// limits: ee_game gamecpp weather.rs)
EEEnvironmentManager::EEEnvironmentManager()
    : FSPersistent(kPersistentEnvironment), mState(0)
{
    ee_gamecpp_env_init(this);
}

// (round 10, lane D: the environment manager's cases are EEGameLog.cpp's EECore11OpB, round 11 lane B)

// out of line from ee/EEEnvironmentManager.h (its Rust function headers stay out of it)
long EEEnvironmentManager::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_env_load(this, &inFile); }
long EEEnvironmentManager::RepairPointers(unsigned long inFirst, unsigned long inSecond) { return ee_gamecpp_env_repair(this); }
long EEEnvironmentManager::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_env_save(this, &outFile); }
EEEnvironmentManager::~EEEnvironmentManager() { ee_gamecpp_env_delete_storms(this); }
void EEEnvironmentManager::Tick(unsigned long inTime) { if (this->mNextStep <= inTime && this->mIsEnabled == true) ee_gamecpp_env_step(this, inTime); }

