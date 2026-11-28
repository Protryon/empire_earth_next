// C:\EEX\Empire Earth\Calamities\EEContagionManager.cpp (file name inferred: no __FILE__; the class name). The world's
// contagion helpers: 0xb662f..0xb6bd1 (the three save keys' init chains first, then EEContagionFunctor::CanInfect);
// with the six contagion functors as one (ee/EEContagionFunctor.h; their units EE*Functor.cpp are gone).
// Unit flags: the exe's module set. The manager and its helpers are Rust's (ee/EEContagionManager.h); here are the
// functors and the world under the Rust (ee_contagion_world).
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include <vector>

#include "lle/LowLevelEngine.h"
#include "lle/USingleton.h"

#include "ee/EEEffectManager.h"
#include "ee/EECalamity.h"
#include "ee/EEVectorIO.h"
#include "ee/EECalamityClass.h"
#include "ee/EECalamityManager.h"
#include "ee/EECalamityUpdate.h"
#include "ee/EEContagionFunctor.h"
#include "ee/EEContagionManager.h"
#include "ee/EEUnit.h"
#include "ee/EEMedia.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEPhysics.h"
#include "ee/EEAreaUtilities.h"
#include "ee/RTSWorld.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEPlayer.h"
#include "rust/game/gamecpp.h"

// the effect generations' save key (FSLoadVector's; was EECalamity.cpp's EECalamity::mEffectGenerationStringID, the
// one of the original's 21 keys 0xacb75..0xad0f4 ever read)
static const UString sEffectGenerationStringID("EffectGenerationStringID");


// Destroys the functor, releasing the fire's burning effect
EEContagionFunctor::~EEContagionFunctor()
{
    if (this->mKind == EE_CALAMITY_FUNCTOR_FIRE)
        this->mEffect->Dereference();
}

// (CanInfect, the update's periods, Infect, Cure and Apply are gamecpp calamity_objects.rs', called by path)

// Reads the helpers and their calamity indexes from a saved game (the last helper id from 0.273 on: ee/
// EESaveGameFiles.h EESaveHasContagionCounter); the first read error (contagion_store.rs EeContagionManager::load)
long EEContagionManager::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile)
{
    return ee_contagion_manager_load(this->mRust, (uint64_t)(uintptr_t)&inFile, inMajorVersion, inMinorVersion,
                                     EESaveHasContagionCounter(inMajorVersion, inMinorVersion));
}

// Writes each helper with its calamity's index; 9 if a calamity is not active, else the first write error
long EEContagionManager::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile)
{
    return ee_contagion_manager_save(this->mRust, (uint64_t)(uintptr_t)&outFile,
                                     EESaveHasContagionCounter(inMajorVersion, inMinorVersion));
}

// (the calamities' addresses as the Rust's 64-bit handles: every target is 64-bit)
static_assert(sizeof(EECalamity*) == sizeof(uint64_t), "the calamities' handles");


// ------------------------------------------------------------------------- round 9, lane B: the hosts' compound cases' C++

int64_t EEPWorldOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

static_assert(kContagionNew == 4, "gamecpp calamity_hosts.rs");
static_assert(sizeof(EETileArea) == 4 * sizeof(long), "gamecpp calamity_hosts.rs: the area by address");

#define P64(x) ((int64_t)(intptr_t)(x))


// ------------------------------------------------------------------------- round 11, lane C: the calamities' C++

#define CAL ((EECalamity*)p)
#define FNC ((EEContagionFunctor*)p)
#define FSF (*(FSFile*)a[0])

// The C++ calls and members of the contagion world's and the calamity record's compound cases in Rust (gamecpp
// calamity_hosts.rs; EeGameCpp's lane B section, after EETile.cpp's EECore9OpB4): one statement each
int64_t EECore9OpB5(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::CgUnitReference: ((EEUnit*)p)->Reference();
        break;
    case O::CgUnitDereference: ((EEUnit*)p)->Dereference();
        break;
    case O::CgClassFlags: return ((EECalamity*)p)->mClass->mClassFlags;
    case O::CgUnitsNew: return P64(new std::vector<EEComplexUnit*>);
    case O::CgUnitsDelete: delete (std::vector<EEComplexUnit*>*)p;
        break;
    case O::CgUnitsCount: return (int64_t)((std::vector<EEComplexUnit*>*)p)->size();
    case O::CgUnitsAt: return P64((*(std::vector<EEComplexUnit*>*)p)[a[0]]);
    case O::CgUnitsInArea: EEGetUnitsInRectangle(*(const EETileArea*)a[0], *(std::vector<EEComplexUnit*>*)p, EEAnyUnit(), true);
        break;
    case O::CgCalamityIndex: return ee_gamecpp_calamity_index(EECalamityManager::GetInstance(), (EECalamity*)p, false, (long*)a[0]);
    case O::CgWriteClassId: return ((FSFile*)a[0])->Write((unsigned long)((EECalamity*)p)->mClass->mID);
    case O::CgFileReadLong: return ((FSFile*)p)->Read(*(long*)a[0]);
    case O::CgFileWriteLong: return ((FSFile*)p)->Write((long)a[0]);
    case O::CgSetClass: ((EECalamity*)p)->mClass = EECalamityManager::GetInstance()->GetCalamityClass((long)a[0]);
        break;
    case O::CgTileAddr: return P64(a[0] != 0 ? &((EECalamity*)p)->mTilePlaceHolder1.mY : &((EECalamity*)p)->mTilePlaceHolder1.mX);
    // (EECore11OpC5) the C++ calls and members of the calamity record's I/O and of the contagion world (gamecpp calamity_io.rs; p the
    // calamity or the functor; EEMessage.cpp's EECore11OpC4 default): one statement each
    // the calamity record's parts (a0 the file)
    case O::C11CalRectLoad: return CAL->mRectangle.Load(FSF);
    case O::C11CalRectSave: return CAL->mRectangle.Save(FSF);
    case O::C11CalTargetLoad: return CAL->mTargetLocation.Load(FSF);
    case O::C11CalTargetSave: return CAL->mTargetLocation.Save(FSF);
    case O::C11CalShakeLoad: return CAL->mShakeLocation.Load(FSF);
    case O::C11CalShakeSave: return CAL->mShakeLocation.Save(FSF);
    case O::C11CalGenerationLoad: return FSLoadVector(FSF, CAL->mEffectGeneration, sEffectGenerationStringID);
    case O::C11CalGenerationSave: return FSSaveVector(FSF, CAL->mEffectGeneration, sEffectGenerationStringID);
    case O::C11CalTargetId: return CAL->mTargetUnit != NULL ? CAL->mTargetUnit->GetUnitID() : -1;
    case O::C11CalCasterId: return CAL->mCasterUnit != NULL ? CAL->mCasterUnit->GetUnitID() : -1;
    case O::C11CalHandleRead: return FSF.Read(CAL->mEffectHandle.mValue);
    case O::C11CalHandleWrite: return FSF.Write(CAL->mEffectHandle.mValue);
    // the contagion world (a0, a1 the unit and the calamity unless noted)
    case O::C11CgChecksum: return CAL->GetOutOfSynchChecksum();
    case O::C11CgFunctor: return P64(CAL->mClass->GetContagionFunctor());
    case O::C11CgDump: CAL->DumpOutOfSynch((FILE*)a[0]);
        break;
    case O::C11CgText: fputs((const char*)a[0], (FILE*)p);
        break;
    case O::C11CgUnknown: ESVERIFY_AT(false, 1);
        break;
    // a class's run (gamecpp calamity_io.rs class_run): its host made and deleted around it (were EETechTree.cpp's); p the
    // class, a0 the calamity, a1 and a2 the sounds
    case O::C11CalHostNew: return (int64_t)(intptr_t)(new EECalamityUpdateHost{(EECalamityClass*)p, (EECalamity*)a[0], {(EESoundObject*)a[1], (EESoundObject*)a[2]}, {}, NULL, {}, {}});
    case O::C11CalHostDelete: delete (EECalamityUpdateHost*)p;
        break;
    default: return EEPWorldOp(inOp, p, a, f);
    }
    return 0;
}

// the float answers: a random draw, two complex units' squared distance (p, a0)
double EECore11OpC5F(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::C11CgRandom: return gPhysics->mRandom.Generate();
    case O::C11CgDistance: return ((EEComplexUnit*)p)->mPhysicalModel.GetLocation().DistanceSquaredTo(((EEComplexUnit*)a[0])->mPhysicalModel.GetLocation());
    default: ESVERIFY_AT(inOp == EeGameCpp::CxEffectHeight, 1);   // the end of the chain
    }
    return 0.0;
}

// out of line from ee/EEContagionFunctor.h (its Rust function headers stay out of it)
EEContagionFunctor::EEContagionFunctor(EECalamityClass* inClass, uint32_t inKind) { ee_gamecpp_functor_construct(this, inClass, inKind); }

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
