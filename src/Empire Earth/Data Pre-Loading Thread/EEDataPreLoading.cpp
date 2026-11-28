// The Data Pre-Loading Thread's units as one unit (game core lane, round 19): each original unit a section under its own comment, in
// link order, with one include list.
#include <windows.h>

#include "lle/LowLevelEngine.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "lle/NESynchronousClient.h"
#include "ee/EmpireEarth.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEGameState.h"
#include "ee/EEUserInterface.h"
#include "ee/EEUIManager.h"
#include "ee/EECommunications.h"
#include "ee/EEDataPreLoading.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEGraphicEffect.h"
#include "EEDatabase.h"
#include "ee/EEMusicObject.h"
#include "ee/EEDbRecords.h"
#include "lle/SESoundManager.h"
#include "ee/EEGameSound.h"
#include "ee/EERules.h"
#include "ee/EEPhysics.h"

// ==== EEDataPreLoading.cpp ========================================================================================
// C:\EEX\Empire Earth\Data Pre-Loading Thread\EEDataPreLoading.cpp (__FILE__ 0x4bc5cc). The data pre-loading thread:
// 0xd3ff4..0xd47a1 (ctor, ??_G, dtor, the members in definition order, then vector::push_back's COMDAT; the table
// loader 0xd47a1 that follows is the Database unit EEAIUnitTargetingTable.cpp). Unit flags: the exe's module set.
// The bodies are Rust (ee_game preload.rs, world lane round 1).
// The thread's bodies are Rust (ee_game preload.rs, world lane round 1: the loop, the messages, the queue and its two
// flags, the media loads, the game's load); each C++ call they make is a case of ee_preloadcpp below.

// Tells the user interface that loading the game failed once the error box is closed
void EEDataPreLoading::LoadGameErrorDone(UIForm* inForm)
{
    gUserInterface->PostLoadGameFailed(false);
}

#define P64(x) ((int64_t)(intptr_t)(x))
#define DP ((EEDataPreLoading*)p)
#define PL ((EEPlayer*)p)

// The pre-loader's calls (ee_game preload.rs EePreloadCpp): p the pre-loader or the object named, a the integers, f the
// floats
extern "C" int64_t ee_preloadcpp(EePreloadCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EePreloadCpp O;
    switch (inOp) {
    case O::Receive: return DP->mThread->Receive(*(unsigned long*)a[0], *(void**)a[1], *(void**)a[2]);
    case O::ThreadCreatedSet: DP->mThreadCreated->Set();
        break;
    case O::ThreadDoneSet: DP->mThreadDone->Set();
        break;
    case O::QueueDoneSet: DP->mMessageQueueDone->Set();
        break;
    case O::QueueDoneWait: DP->mMessageQueueDone->Wait(kTSWaitInfinite);
        break;
    case O::QueueDoneClear: DP->mMessageQueueDone->Clear();
        break;
    case O::ThreadPost: return DP->mThread->Post((unsigned long)a[0], NULL, NULL, true);
    case O::ThreadPriority: return DP->mThread->GetPriority();
    case O::SetThreadPriority: DP->mThread->SetPriority((long)a[0]);
        break;
    case O::Class: return P64(gUnitClassTable[a[0]]);
    case O::SetUnitClassMedia: PL->SetUnitClassMedia((long)a[0], 0x7f);
        break;
    case O::LoadUnitClassButtons: PL->LoadUnitClassButtons((long)a[0]);
        break;
    case O::UnloadUnitClassMedia: PL->UnloadUnitClassMedia((long)a[0]);
        break;
    case O::UnloadUnitClassButtons: PL->UnloadUnitClassButtons((long)a[0]);
        break;
    // the game's load
    case O::NewOptions: return P64(new EEGameOptions(gWorld.mLobbyOptions));
    case O::DeleteOptions: delete (EEGameOptions*)p;
        break;
    case O::NewError: return P64(new UWideString());
    case O::DeleteError: delete (UWideString*)p;
        break;
    case O::GameStateCreate: return gGameState.Create(*(EEGameOptions*)a[0], *(UWideString*)a[1]);
    case O::GameStateReset: gGameState.Reset();
        break;
    case O::ReleaseScene: gGraphics->PostReleaseScene();
        break;
    case O::WorldWriteLock: gWorld.mLock->WriteLock();
        break;
    case O::WorldWriteUnlock: gWorld.mLock->WriteUnlock();
        break;
    case O::WorldClear: gWorld.Clear();
        break;
    case O::StartGame: gWorld.StartGame(&gGameState, false);
        break;
    case O::IsMultiplayer: return gCommunications->GetIsMultiplayerSession();
    case O::IsClient: return gCommunications->IsClient();
    case O::ProcessLocalInput: gCommunications->ProcessLocalUserInput((NEMessage*)p, kSlotNone);
        break;
    case O::DisplayError: gUIManager->DisplayMessage(*(UWideString*)p, true, NULL, EEDataPreLoading::LoadGameErrorDone, true);
        break;
    case O::CreateEvent: return TSScheduler::CreateEvent(*(a[0] == 0 ? &DP->mThreadCreated : a[0] == 1 ? &DP->mThreadDone : &DP->mMessageQueueDone)) == keseOK;
    case O::DestroyEvent: TSScheduler::DestroyEvent(*(a[0] == 0 ? &DP->mThreadCreated : a[0] == 1 ? &DP->mThreadDone : &DP->mMessageQueueDone));
        break;
    case O::CreateThread: return TSScheduler::CreateThread(DP->mThread, EEDataPreLoading::Main, (void*)DP) == keseOK;
    case O::DestroyThread: TSScheduler::DestroyThread(DP->mThread);
        break;
    case O::SetThreadPriorityOk: return DP->mThread->SetPriority((long)a[0]) == keseOK;
    case O::ThreadCreatedWait: DP->mThreadCreated->Wait(kTSWaitInfinite);
        break;
    case O::SetThreadName: DP->mThread->SetName(gDataPreLoadingThreadName);
        break;
    case O::Verify: ESVERIFY_AT(a[0] != 0, (long)a[1]);
        break;
    }
    return 0;
}
#undef P64
#undef DP
#undef PL

// ==== EEGraphicEffect.cpp =========================================================================================
// C:\EEX\Empire Earth\Data Pre-Loading Thread\EEGraphicEffect.cpp (name from RTTI EEGraphicEffect; no __FILE__).
// 0xd6bed..0xd72c1: the effect table of db\dbgfxeffects.dat (EEGraphicEffect : UReferenceCounter, EEMedia). The
// three statics' init chains (sEffects 0x4e8420, the 0x48 per-kind media vectors 0x4e7f98, the id set 0x4e7f88;
// guard byte 0x4e8418) open the unit. Unit flags: the exe's module set.
// The tables (sEffects 0x4e8420, the 0x48 per-kind media vectors 0x4e7f98, the id set 0x4e7f88: the unit's three
// init chains) and the loads are ee_gfx geffect_table.rs'
extern std::vector<EEMedia*> gMediaTable;   // 0x4e8448 (EEGraphicObject.cpp)

// Reads the graphic effect table from the file (the record and its copy are ee_data tables.rs'; rows whose id is not
// above 0 stay NULL) and links each effect's three follow-on effects by index; returns the last read result
long EEGraphicEffect::LoadTable(FSFile* inFile)
{
    return ee_preload_load_effects(inFile);   // (preload_media.rs)
}

// Writes to the file every graphic effect that was used without being preloaded (the recorded ids, each read as a
// table index as the original did; ee_game preload_media.rs)
void EEGraphicEffect::DumpIDs(FSFileSpec& inFile)
{
    ee_preload_dump_effect_ids(&inFile);
}

EEGraphicEffect* EEGraphicEffect::Get(unsigned long inIndex)
{
    return static_cast<EEGraphicEffect*>(ee_gfx_geffect_get(inIndex));
}

unsigned long EEGraphicEffect::GetCount()
{
    return ee_gfx_geffect_count();
}

unsigned long EEGraphicEffect::IndexOf(const EEGraphicEffect* inEffect)
{
    return ee_gfx_geffect_index_of(inEffect);
}

// Returns the effect's graphic, or a random graphic of its kind when it has none of its own (preload_media.rs)
EEMedia* EEGraphicEffect::GetMedia()
{
    return static_cast<EEMedia*>(ee_preload_effect_media(this));
}

// Files every loaded graphic object under its kind (kinds below 0x48) for kind-only effects
void EEGraphicEffect::SortMediaByKind()
{
    ee_gfx_geffect_sort_media(reinterpret_cast<void* const*>(gMediaTable.data()), gMediaTable.size());
}

// The graphics' loads (their EEMedia virtuals) for geffect_table.rs (an effect's EEGraphicObject is its first base,
// EEMedia, at the same address)
static const EeGfxGeffectHost kGeffectHost = {
    [](void* inMedia) { static_cast<EEMedia*>(inMedia)->LoadMedia(); },
    [](void* inMedia) { static_cast<EEMedia*>(inMedia)->UnloadMedia(); },
};

// Loads the effect's graphic (or every graphic of its kind) and its linked effects; on demand, records it as
// not preloaded
void EEGraphicEffect::Load(bool inIsOnDemand)
{
    ee_gfx_geffect_load(this, inIsOnDemand, &kGeffectHost);
}

// Unloads the effect's graphic (or every graphic of its kind) and its linked effects
void EEGraphicEffect::Unload()
{
    ee_gfx_geffect_unload(this, &kGeffectHost);
}

// Returns the number of entries in the media table
unsigned long EEMedia::GetCount()
{
    return gMediaTable.size();
}

// Loads the effect as preloaded media; always returns 0
long EEGraphicEffect::LoadMedia()
{
    this->Load(false);
    return 0;
}

// Unloads the effect's media; always returns 0
long EEGraphicEffect::UnloadMedia()
{
    this->Unload();
    return 0;
}

// ==== EEGraphicObject.cpp =========================================================================================
// C:\EEX\Empire Earth\Data Pre-Loading Thread\EEGraphicObject.cpp (name from RTTI EEGraphicObject; no __FILE__).
// 0xd72c1..0xd9b2b: the graphics of the database (EEGraphicObject : EEMedia). The media table's init chain
// (gMediaTable, 0x4e8448) and EEDatabase.h's lock chain (0x4e8430) first, then the class (ctor, ??_G, dtor, the
// orbital/turret part scan, LoadTable, the table cleanup and dump statics, the record loader, the tag-point and model
// lookups, the texture helper, the colour setter), then the deferred COMDATs (vector/map members, EEOrbital's ??_G,
// EETurretPart's ctor). EEGraphicEffect.cpp ends at 0xd72c1, EEMusicObject.cpp starts at 0xd9b2b. Unit flags: the
// exe's module set.
std::vector<EEMedia*> gMediaTable;          // 0x4e8448 (EEMedia::Get/GetCount read it)

#include "lle/GEModel.h"
#include "lle/GEModelManager.h"
#include "lle/GETextureManager.h"
#include "ee/EEMediaUse.h"
#include "ee/EEWheel.h"
#include "ee/EESoundObject.h"

// The wheels of a unit model, as the graphic object makes them from its model's parts (were EEWheel.cpp's, which
// keeps their Update: the graphic object named no unit code for them; PORT_LEARNINGS "Cycle cuts")
const UString kWheelName("wheel");

// Creates a wheel for a model part, its radius half the part's bounding-box height, unturned
EEWheel::EEWheel(GEModel* inModel)
{
    this->mModel = inModel;
    this->mRadius = inModel->GetBoundingBox(0).GetHeight() * 0.5f;
    this->mAngle = 0.0f;
}

// Creates a copy of a wheel (model part, radius and angle)
EEWheel::EEWheel(const EEWheel& inWheel)
{
    this->mModel = inWheel.mModel;
    this->mRadius = inWheel.mRadius;
    this->mAngle = inWheel.mAngle;
}

// Returns whether a model part is a wheel (its name starts with "wheel", any case)
bool EEIsWheelModel(GEModel* inModel)
{
    return inModel->GetName().EqualsIgnoreCase(kWheelName, kWheelName.GetLength());
}

extern unsigned long& gTexturePixelDepth;
extern unsigned long& gTextureMipLevelsToDrop;
extern bool& gTrilinearFilter;

// Writes to the file each graphic object that is still loaded, with its file name and use count (preload_media.rs)
void EEDumpGraphicObjectTable(FSFileSpec& inFile)
{
    ee_preload_dump_graphic_objects(&inFile);
}

// The calls ee_gfx gobj_media.rs makes back into the C++: the sounds' loads (the EEMedia virtuals) and the part
// lists (C++ objects other code reads)
static const EeGfxGobjHost kGobjHost = {
    [](void* inSound) { static_cast<EESoundObject*>(inSound)->LoadMedia(); },
    [](void* inSound) { static_cast<EESoundObject*>(inSound)->UnloadMedia(); },
    [](void* inObject, const EeGe3DPoint* inPosition, const EeGeTransformation* inAt, void* inModel) {
        static_cast<EEGraphicObject*>(inObject)->mTurretParts.push_back(new EETurretPart(
            *reinterpret_cast<const GE3DPoint*>(inPosition), *reinterpret_cast<const GETransformation*>(inAt),
            static_cast<GEModel*>(inModel)));
    },
    [](void* inObject, void* inModel) {
        static_cast<EEGraphicObject*>(inObject)->mOrbitals.push_back(new EEOrbital(static_cast<GEModel*>(inModel)));
    },
    [](void* inObject, void* inModel) -> bool {
        if (!EEIsWheelModel(static_cast<GEModel*>(inModel)))
            return false;
        static_cast<EEGraphicObject*>(inObject)->mWheels.push_back(new EEWheel(static_cast<GEModel*>(inModel)));
        return true;
    },
    ee_preload_graphic_clear_parts,   // (preload_media.rs)
};
static_assert(sizeof(GEModelManager) == sizeof(void*) && sizeof(GETextureManager) == sizeof(void*),
              "the managers are their Rust objects (gobj_media.rs reads them in place)");

// Loads the object's models, textures, sounds and parts on its first use (a later use waits for the first load);
// 9 when a model failed. The load is ee_gfx gobj_media.rs' (0xd85ed: the shared-frame maps, the models, the
// textures and their stages, the tag points, the sounds, the part scan) under the database lock
long EEGraphicObject::LoadMedia()
{
    EeGfxGobjLoad theLoad = {gModelManager, gTextureManager, gTexturePixelDepth, gTextureMipLevelsToDrop,
                             gTrilinearFilter, &kGobjHost};
    return EEMediaAcquire(this, sDatabaseLock.mLock, [&]() -> long { return ee_gfx_gobj_load(this, &theLoad); });
}

// Counts one use down; on the last use (under the database lock, once any load is done) releases the models,
// textures, tag points, sounds and parts (ee_gfx gobj_media.rs, 0xd907e). Returns 0
long EEGraphicObject::UnloadMedia()
{
    EEMediaRelease(this, sDatabaseLock.mLock, [&] { ee_gfx_gobj_unload(this, &kGobjHost); });
    return 0;
}

// The tag points' geometry and the scale (ee_gfx tags.rs), over the Rust layouts
static_assert(sizeof(EETagPoint) == sizeof(EeGfxTagPoint) && sizeof(EETagPointList) == sizeof(EeGfxTagList), "tags.rs");
static_assert(sizeof(GETransformation) == sizeof(EeGeTransformation) && sizeof(GE3DPoint) == sizeof(EeGe3DPoint), "GE");

void EETagPoint::GetPoint(unsigned long inFrame, const GETransformation& inTransformation, GE3DPoint& outPoint)
{
    ee_gfx_tag_point(reinterpret_cast<const EeGfxTagPoint*>(this), inFrame, GERust(inTransformation), NULL, GERust(outPoint));
}

void EETagPoint::GetPoint(unsigned long inFrame, const GETransformation& inTransformation, const GETransformation& inPart,
                          GE3DPoint& outPoint)
{
    ee_gfx_tag_point(reinterpret_cast<const EeGfxTagPoint*>(this), inFrame, GERust(inTransformation), GERust(inPart),
                     GERust(outPoint));
}

// ==== EEMusicObject.cpp ===========================================================================================
// C:\EEX\Empire Earth\Data Pre-Loading Thread\EEMusicObject.cpp (name from RTTI EEMusicObject; no __FILE__).
// 0xd9b2b..0xda3be: the songs of the database. The statics' init chains first (the per-epoch song lists 0x4e8568,
// the per-epoch shuffled lists 0x4e8470, the random generator 0x4e8460, EEDatabase.h's lock 0x4e8458), then the
// "New Music.txt" reader, the class (ctor, ??_G, dtor, LoadTable, ClearAll, GetRandom, LoadScore, UnloadScore) and the
// EEMedia thunks. The statics are plain globals here (the original's are class statics with guarded destructors).
// Unit flags: the exe's module set.
URandomIntegers gMusicRandom;

// Creates an unloaded song from its record (name + ".sgt", reverb, epochs; the space epoch copies nano's flag: the
// record and its copy are ee_data tables.rs')
EEMusicObject::EEMusicObject(const unsigned char* inRecord) : EeDataMediaUse()
{
    UString theName;
    EEDbCopyName(theName, ee_data_music_from_record(inRecord, this));
    this->mFileName = (const char*)theName;
    this->mFileName += ".sgt";
    this->mScoreID = -1;
}

// This unit's database lock (the songs' uses: preload_media.rs)
TSCriticalSection* EEMusicDatabaseLock()
{
    return sDatabaseLock.mLock;
}

// Releases every song and empties all epoch song lists and shuffled lists
void EEMusicObject::ClearAll()
{
    ee_data_songs_clear([](void* inSong) { static_cast<EEMusicObject*>(inSong)->Dereference(); });
}

// Returns the next song of the epoch's shuffled order, reshuffling when it runs out; NULL if the epoch has none
EEMusicObject* EEMusicObject::GetRandom(long inEpoch)
{
    return static_cast<EEMusicObject*>(ee_data_songs_random(inEpoch,
        [](void*, long inMinimum, long inMaximum) { return gMusicRandom.Generate(inMinimum, inMaximum); }, NULL));
}

// (0x4da37a: vector<EEMusicObject*>::push_back, ICF-shared)

// ==== EESoundObject.cpp ===========================================================================================
// C:\EEX\Empire Earth\Data Pre-Loading Thread\EESoundObject.cpp (name from RTTI EESoundObject; no __FILE__).
// 0xda56d..0xda984: the sounds of the database. The sound table's init chain (gSoundObjects, 0x4e8678) and
// EEDatabase.h's lock chain (0x4e8670) first, then the class (ctor, ??_G, dtor, LoadTable, UnloadTable, Dump,
// LoadMedia, the two Play overloads, UnloadMedia). EERandomMapTable.cpp ends at 0xda56d, EEStartingResources.cpp
// starts at 0xda984. Unit flags: the exe's module set.
std::vector<EESoundObject*> gSoundObjects;

// A text into the Rust side's sink
static void EEPreloadMediaText(int64_t inSink, const char* inText)
{
    ee_preload_media_text_push((EePreloadMediaText*)inSink, (const uint8_t*)inText, strlen(inText));
}

extern std::vector<EEMedia*> gMediaTable;   // (EEGraphicObject.cpp)
extern URandomIntegers gMusicRandom;        // (EEMusicObject.cpp)
TSCriticalSection* EEMusicDatabaseLock();   // (EEMusicObject.cpp: that unit's sDatabaseLock)

// The graphic object's name slots in its table's order (preload_media.rs GraphicName)
static UString** EEGraphicObjectName(EEGraphicObject* inObject, int64_t inSlot)
{
    return inSlot == 0 ? &inObject->mFileName : inSlot == 1 ? &inObject->mTextureName : inSlot == 30 ? &inObject->mShadowModelName : inSlot == 31 ? &inObject->mShadowTextureName : (inSlot & 1) == 0 ? &inObject->mTextureNames[(inSlot - 2) / 2] : &inObject->mModelNames[(inSlot - 2) / 2];
}

#define GO(x) static_cast<EEGraphicObject*>((EEMedia*)(x))
#define GFX(x) ((EEGraphicEffect*)(x))
#define SO(x) ((EESoundObject*)(x))
#define SPEC(x) ((FSFileSpec*)(x))
#define MO(x) ((EEMusicObject*)(x))

// The media objects' calls (ee_game preload_media.rs EePreloadMediaCpp): p the object named, a the integers, f the
// floats
extern "C" int64_t ee_preload_mediacpp(EePreloadMediaCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EePreloadMediaCpp O;
    switch (inOp) {
    case O::FilePrint: fprintf(*SPEC(p), "%s", (const char*)a[0]);
        break;
    case O::MediaTableLen: return (int64_t)gMediaTable.size();
    case O::MediaTableAt: return (int64_t)(intptr_t)gMediaTable[(size_t)a[0]];
    case O::MediaTableDelete: delete gMediaTable[(size_t)a[0]];
        break;
    case O::MediaTableClear: gMediaTable.resize(0);
        break;
    case O::GraphicMediaCount: return GO(p)->mMediaCount;
    case O::GraphicFileName: EEPreloadMediaText(a[0], (const char*)*GO(p)->mFileName);
        break;
    case O::TurretCount: return (int64_t)((EEGraphicObject*)p)->mTurretParts.size();
    case O::TurretModel: return (int64_t)(intptr_t)((EEGraphicObject*)p)->mTurretParts[(size_t)a[0]]->mModel;
    case O::EffectSetLinked: *(a[0] == 0 ? &GFX(p)->mLinkedEffect1 : a[0] == 1 ? &GFX(p)->mLinkedEffect2 : &GFX(p)->mLinkedEffect3) = GFX(a[1]);
        break;
    case O::EffectId: return GFX(p)->mID;
    case O::EffectDereference: GFX(p)->Dereference();
        break;
    case O::EffectGraphic: return (int64_t)(intptr_t)static_cast<EEMedia*>(GFX(p)->mGraphicObject);
    case O::PhysicsRandom: return gPhysics->GetRandom((long)a[0], (long)a[1]);
    case O::SoundCount: return (int64_t)gSoundObjects.size();
    case O::SoundAt: return (int64_t)(intptr_t)gSoundObjects[(size_t)a[0]];
    case O::SoundDelete: delete gSoundObjects[(size_t)a[0]];
        break;
    case O::SoundsClear: gSoundObjects.resize(0, NULL);
        break;
    case O::SoundName: EEPreloadMediaText(a[0], (const char*)SO(p)->mName);
        break;
    case O::SoundLoad: return (int64_t)(SO(p)->mSampleID = gSoundManager->Load(SO(p)->mName, SO(p)->mCategory, SO(p)->mMaxInstances));
    case O::SoundPlay: return (int64_t)gSoundManager->Play(SO(p)->mSampleID, f[0], f[1], f[2], false, NULL);
    case O::SoundRegisterOneShot: gSoundManager->RegisterOneShotSound(SO(p)->mSampleID, (unsigned long)a[0]);
        break;
    case O::SoundUnload: gSoundManager->Unload(SO(p)->mSampleID);
        break;
    case O::SpecNew: return (int64_t)(intptr_t)new FSFileSpec;
    case O::SpecDelete: delete SPEC(p);
        break;
    case O::SpecSetStartupVolume: SPEC(p)->SetVolume(gStartupVolume);
        break;
    case O::SpecSetMusicDirectory: SPEC(p)->SetDirectory(gStartupDirectory + "Data\Music\\");   // (sic: "\M" is an M)
        break;
    case O::SpecGetFirstFile: return SPEC(p)->GetFirstFile((const char*)a[0], *SPEC(a[1]));
    case O::SpecOpenRead: return SPEC(p)->FOpen("r");
    case O::SpecClose: return SPEC(p)->Close();
    case O::ScanName: return fscanf((FILE*)*SPEC(p), "%255s\n", (char*)a[0]);
    case O::ScanFloat: return fscanf((FILE*)*SPEC(p), "%f\n", (float*)a[0]);
    case O::EpochCount: return (int64_t)EEGetRules().mEpochs.size();
    case O::EpochMusicLen: return (int64_t)EEGetRules().mEpochs[(size_t)a[0]].mMusic.size();
    case O::EpochMusicAt: return EEGetRules().mEpochs[(size_t)a[0]].mMusic[(size_t)a[1]];
    case O::SongReference: ((EEMusicObject*)p)->Reference();
        break;
    case O::SongDereference: ((EEMusicObject*)p)->Dereference();
        break;
    // the tables' loads and the media uses
    case O::FileOpenRead: return ((FSFile*)p)->Open(kFileAccessRead);
    case O::FileClose: return ((FSFile*)p)->Close();
    case O::NameNew: return (int64_t)(intptr_t)new UString;
    case O::NameDelete: delete (UString*)p;
        break;
    case O::NameLoad: return ((UString*)p)->Load(*(FSFile*)a[0]);
    case O::SoundsResize: gSoundObjects.resize((size_t)a[0], NULL);
        break;
    case O::SoundNew: return (int64_t)(intptr_t)new EESoundObject;
    case O::SoundFields: return (int64_t)(intptr_t)static_cast<EeDataSoundFields*>(SO(p));
    case O::SoundNameLoad: return SO(p)->mName.Load(*(FSFile*)a[0]);
    case O::SoundSet: gSoundObjects[(size_t)a[0]] = SO(a[1]);
        break;
    case O::SoundUse: return (int64_t)(intptr_t)static_cast<EeDataMediaUse*>(SO(p));
    case O::SoundSetSample: SO(p)->mSampleID = (unsigned long)a[0];
        break;
    case O::SoundLock: return (int64_t)(intptr_t)sDatabaseLock.mLock;
    case O::MusicLock: return (int64_t)(intptr_t)EEMusicDatabaseLock();
    case O::LockEnter: ((TSCriticalSection*)p)->Enter();
        break;
    case O::LockLeave: ((TSCriticalSection*)p)->Leave();
        break;
    case O::MediaTableResize: gMediaTable.resize((size_t)a[0], NULL);
        break;
    case O::MediaTableSet: gMediaTable[(size_t)a[0]] = (EEMedia*)a[1];
        break;
    case O::GraphicNew: return (int64_t)(intptr_t)static_cast<EEMedia*>(new EEGraphicObject);
    case O::GraphicFields: return (int64_t)(intptr_t)static_cast<EeDataGraphicObjectFields*>(GO(p));
    case O::GraphicName: *EEGraphicObjectName(GO(p), a[0]) = new UString((const char*)*(UString*)a[1]);
        break;
    case O::GraphicSetSound: (a[0] ? GO(p)->mSounds2 : GO(p)->mSounds1)[a[1]] = SO(a[2]);
        break;
    case O::GraphicNoFrames: (a[0] ? GO(p)->mSound2Frames : GO(p)->mSound1Frames)[a[1]] = -1;
        break;
    case O::EffectNew: return (int64_t)(intptr_t)new EEGraphicEffect(*(const EeDataGraphicEffectFields*)a[0], static_cast<EEGraphicObject*>(EEMedia::Get((unsigned long)a[1])));
    case O::MusicNew: return (int64_t)(intptr_t)new EEMusicObject((const unsigned char*)a[0]);
    case O::MusicSeed: gMusicRandom.SetSeed(TMGetTime());
        break;
    case O::RulesMusicFromFlags: EEGetRules().SetMusicFromFlags((long)a[0], (bool*)a[1], 14);
        break;
    case O::MusicUse: return (int64_t)(intptr_t)static_cast<EeDataMediaUse*>(MO(p));
    case O::MusicLoadScore: return gConductor->GetConductor().LoadScore(MO(p)->mFileName, *(long*)a[0]);
    case O::MusicSetScore: MO(p)->mScoreID = (long)a[0];
        break;
    case O::MusicUnloadScore: return gConductor->GetConductor().UnloadScore(MO(p)->mScoreID);
    case O::GraphicNameDelete: delete *EEGraphicObjectName(GO(p), a[0]);
        break;
    case O::MediaForceUnload: return a[0] ? (SO(p)->mMediaCount = 1, SO(p)->UnloadMedia()) : (GO(p)->mMediaCount = 1, GO(p)->UnloadMedia());
    case O::PartsCount: return a[0] == 0 ? GO(p)->mOrbitals.size() : a[0] == 1 ? GO(p)->mTurretParts.size() : GO(p)->mWheels.size();
    case O::PartDelete: a[0] == 0 ? delete GO(p)->mOrbitals[a[1]] : a[0] == 1 ? delete GO(p)->mTurretParts[a[1]] : delete GO(p)->mWheels[a[1]];
        break;
    case O::PartsClear: a[0] == 0 ? GO(p)->mOrbitals.clear() : a[0] == 1 ? GO(p)->mTurretParts.clear() : GO(p)->mWheels.clear();
        break;
    }
    return 0;
}
