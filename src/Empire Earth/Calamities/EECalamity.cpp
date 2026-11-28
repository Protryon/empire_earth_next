// C:\EEX\Empire Earth\Calamities\EECalamity.cpp (file name inferred: no __FILE__; the class's save keys, ctors, members
// and the vector load/save templates it instantiates first). One active calamity: 0xacb75..0xadcd9 (init chains of
// the 21 save keys 0xacb75..0xad0f4). Unit flags: the exe's module set.
// Data (.rdata, in order): -10000.0f 0x43c690 (not referenced by the unit's code), the vtable 0x43c698 (COL
// 0x43c694). (.data): the key strings 0x4b90d8.., type descriptors, the dump formats 0x4b9324..; (.bss): the keys
// 0x4e5f58..0x4e5fa0 and their guard bytes.
#include <windows.h>
#include <stdint.h>
#include <stdio.h>

#include "lle/LowLevelEngine.h"

#include "ee/EEEffectManager.h"
#include "ee/EECalamity.h"
#include "rust/game/gamecpp.h"
#include "ee/EECalamityClass.h"

const UString EECalamity::mEffectGenerationStringID("EffectGenerationStringID");

// (the 21 keys' init chains 0x4acb75..0x4ad0f4: registrar, ctor, atexit registrar, guarded dtor each)


// out of line from ee/EECalamity.h (its Rust function headers stay out of it)
EECalamity::EECalamity() : mEffectGeneration(6), mTilePlaceHolder1(0, 0) { ee_gamecpp_calamity_construct(this, NULL, NULL, false); }
EECalamity::EECalamity(EECalamityClass* inClass, EEUnit* inCasterUnit) : mEffectGeneration(6), mTilePlaceHolder1(0, 0) { ee_gamecpp_calamity_construct(this, inClass, inCasterUnit, true); }
long EECalamity::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_calamity_io(this, &inFile, true); }
long EECalamity::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_calamity_io(this, &outFile, false); }
EECalamity::~EECalamity() { ee_gamecpp_calamity_destruct(this); }
void EECalamity::DumpOutOfSynch(FILE* inFile) { ee_gamecpp_calamity_dump(this, inFile); }
long EECalamity::GetOutOfSynchChecksum() { return ee_gamecpp_calamity_checksum(this); }
void EECalamity::PlaySound() { ee_gamecpp_calamity_play_sound(this); }
void EECalamity::Reset() { ee_gamecpp_calamity_reset(this); }

// out of line from ee/EECalamityClass.h (its Rust function headers stay out of it)
EECalamityClass::~EECalamityClass() { ee_gamecpp_calamity_class_media_list(this, EE_CALAMITY_MEDIA_DESTROY, NULL, false); }
bool EECalamityClass::Start(EECalamity* inCalamity) { return ee_gamecpp_calamity_class_run(this, inCalamity, EE_CALAMITY_RUN_START, 0.0f) != 0; }
void EECalamityClass::Stop(EECalamity* inCalamity) { ee_gamecpp_calamity_class_run(this, inCalamity, EE_CALAMITY_RUN_STOP, 0.0f); }
long EECalamityClass::GetDefaultTarget(GE3DPoint&, unsigned long, unsigned long, bool) { return ee_gamecpp_calamity_class_default_target(this); }
void EECalamityClass::Initialize(EECalamityData* inData) { ee_gamecpp_calamity_class_initialize(this, reinterpret_cast<const EeCalamityData*>(inData)); }
void EECalamityClass::Reset(EECalamity* inCalamity) { ee_gamecpp_calamity_class_reset(this, inCalamity); }
void EECalamityClass::LoadMedia(EEPlayer* inPlayer, bool inIsOnDemand) { ee_gamecpp_calamity_class_media_list(this, EE_CALAMITY_MEDIA_LOAD, inPlayer, inIsOnDemand); }
void EECalamityClass::PlaySound(EECalamity* inCalamity) { ee_gamecpp_calamity_class_play_sound(this, inCalamity); }
void EECalamityClass::Place(EEUnit* inUnit, unsigned long inX, unsigned long inY) { ee_gamecpp_calamity_class_place(this, inUnit, inX, inY); }
void EECalamityClass::UnloadMedia(EEPlayer* inPlayer) { ee_gamecpp_calamity_class_media_list(this, EE_CALAMITY_MEDIA_UNLOAD, inPlayer, false); }
long EECalamityClass::Update(EECalamity* inCalamity, float inElapsedTime) { return ee_gamecpp_calamity_class_run(this, inCalamity, EE_CALAMITY_RUN_UPDATE, inElapsedTime); }
long EECalamityClass::CanCastAt(EEComplexUnit* inUnit, GE3DPoint& inLocation, unsigned long inX, unsigned long inY, bool inCheck, EEUnit* inTargetUnit) { return ee_gamecpp_calamity_class_can_cast(this, inUnit, (const float(*)[3])&inLocation.mX, inX, inY, inCheck, inTargetUnit); }
void EECalamityClass::UpdateSound(EECalamity* inCalamity, EESoundObject* inSound, float inVolume, float inFalloff, bool inPrimary) { ee_gamecpp_calamity_class_update_sound(inCalamity, inSound, inVolume, inFalloff, inPrimary); }
void EECalamityClass::GetRandomLocation(const GE3DPoint& inCenter, GE3DPoint& outLocation) { ee_gamecpp_calamity_class_random_location(this, (const float(*)[3])&inCenter.mX, (float(*)[3])&outLocation.mX); }

