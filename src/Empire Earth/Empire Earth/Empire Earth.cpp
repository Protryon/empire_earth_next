// Empire Earth.cpp: global object construction in original link order, C++ new/delete shims, and remaining host ops.
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <utility>
#include <vector>

#include "rust/sim/units.h"
#include "rust/sim/app.h"
#include "rust/sim/world.h"
#include "rust/game/gamecpp.h"
#include "rust/game/rts.h"
#include "rust/game/tech_tree.h"
#include "rust/render/ge.h"
#include "rust/render/dx7.h"

#include "lle/LowLevelEngine.h"
#include "lle/GEViewport.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousServer.h"
#include "lle/UResourceFile.h"
#include "lle/FSArchive.h"
#include "lle/FSPath.h"
#include "lle/FSChunk.h"
#include "lle/GETextureManager.h"
#include "lle/GETextureSet.h"
#include "lle/GEScreen.h"
#include "lle/GERasterizer.h"
#include "lle/GEModelManager.h"
#include "lle/Graphics Engine.h"
#include "lle/UIFontTable.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "lle/UITextLabel.h"

#include "ee/EmpireEarth.h"
#include "ee/EEGlobalStorage.h"
#include "ee/EEAmbientSoundManager.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEUnit.h"
#include "ee/EEGhostUnit.h"
#include "ee/EEComplexDoppelganger.h"
#include "ee/EEDoppelgangerManager.h"
#include "ee/EECommunications.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEServer.h"
#include "ee/EEClient.h"
#include "ee/EEARust.h"
#include "ee/EESEARust.h"
#include "ee/EEUserInterface.h"
#include "ee/EEUIManager.h"
#include "ee/EEScreenEvent.h"
#include "ee/EEPlayer.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEPathManager.h"
#include "ee/EEEnvironmentManager.h"
#include "ee/EEGameState.h"
#include "ee/EECampaignFormManager.h"
#include "ee/EEScenarioManager.h"
#include "ee/EEMiniMap.h"
#include "ee/EEUIMiniMap.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EESELoadThread.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEUIShell.h"
#include "ee/EEAEManager.h"
#include "ee/EEStringIDs.h"
#include "ee/EEWorldLayout.h"
#include "ee/EEMessage.h"
#include "ee/EEMouse.h"
#include "ee/EEEvent.h"
#include "ee/EEDatabase.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EEAIUnitTargetingTable.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EECivilizationManager.h"
#include "ee/EECivPowersManager.h"
#include "EEDataTextSpecs.h"

// Layout and constant invariants verified against Rust mirrors.
struct EEAmbientManagerMirror { EeAppAmbientFields mFields; EeAppAmbientCounts mCounts; uint32_t mRandom[4]; void* mSounds[3]; };
static_assert(offsetof(EEAmbientSoundManager, mAnalyzer) == (sizeof(EeAppAmbientFields) + alignof(EeAppAmbientCounts) - 1) / alignof(EeAppAmbientCounts) * alignof(EeAppAmbientCounts) && offsetof(EEAmbientSoundManager, mIsPaused) == offsetof(EeAppAmbientFields, mIsPaused), "ambient_io.rs");
static_assert(offsetof(EEAmbientSoundManager, mRandom) == offsetof(EEAmbientManagerMirror, mRandom) && sizeof(URandom) == 16 && offsetof(EEAmbientSoundManager, mSounds) == offsetof(EEAmbientManagerMirror, mSounds), "ambient_io.rs");
static_assert(kUnitCategoryResource == 1 && kTechEpochPrehistoric == 0, "cheats.rs");
static_assert(sizeof(GE3DPoint) == sizeof(EeGe3DPoint) && sizeof(GETransformation) == sizeof(EeGeTransformation) && sizeof(GE3DLine) == sizeof(EeGe3DLine) && sizeof(GEQuaternion) == sizeof(EeGeQuaternion) && sizeof(EECameraKey) == sizeof(EeAppCameraKey) && offsetof(EECameraKey, mChanged) == offsetof(EeAppCameraKey, mChanged), "GE mirrors");
static_assert(kActionAttackEnemyUnit == 2001 && kActionCalamityPreCast == 2030 && kActionSpecialLocation == 2032 && kActionIdle == 5000 && kActionOpen == 15000 && kMovementAir == 1 && kMovementSea == 4 && kUnitTypeCapitol == 0x29 && kUnitCategoryGate == 0x19 && kGoalCastCalamity == 11 && kTechConscriptionSpell == 1920 && kEffect2DLightning == 0x8 && kEffect3DDisease == 0x23 && kEffect3DTracerBeam == 0x40 && kCalamityStartSound == 2, "calamity.rs");
static_assert(sizeof(EEWorldTableEntry) == kEEDTSize_EEWorldTableEntry && sizeof(EeTechTreeRecord) == kEEDTSize_EETechTreeRecord && sizeof(EEUnitClassRecord) == kEEDTSize_EEUnitClassRecord, "EEDT record layouts");
static_assert(IDS_ARIAL == 1 && IDS_TIMES_NEW_ROMAN == 2 && IDS_COURIER_NEW == 3 && IDS_TAHOMA == 4 && IDS_CIVILIZATIONS == 29783 && IDS_EMPIRE_EARTH_ART_OF_CONQUEST_REQUIRES_SOUND == 5865 && IDS_ERROR_CANT_RUN_16EA == 5866 && kSoundHotKeyAlarm == 0x3c2 && kPixelFormatZPrefer16 == 12, "startup.rs");
static_assert(sizeof(GEVideoMode) == 5 * sizeof(unsigned long) && sizeof(GE2DPoint) == 2 * sizeof(float) && sizeof(GERectangle) == sizeof(EeGeRectangle), "startup.rs");
static_assert(offsetof(EEARust, mPoint) == sizeof(EEAction) + sizeof(EeScreensGaFields), "game_actions_cpp_host.rs");

extern long gDefaultTerrain;
extern HINSTANCE gInstance;
extern UString gU530B88, gCampaignExtension, gPhysicsThreadName, gGraphicsThreadName, gMousePointerThreadName, gScenarioEditorThreadName;
extern EEEvent gEvent;
extern EEToHitTable gToHitTable;
extern EEAIUnitTargetingTable gAIUnitTargetingTable;
extern EETerrainTypeTable gTerrainTypeTable;

// Global objects constructed in original link order (0x53e967..0x53f27c).
UWideString gGameVersion("2002.8.17.v1.00");
EEGameSettings EEGamePreferences::sDefaultSettings;
EE_CONSTRUCT_GLOBAL(UWideString, gU530BC8, );
EE_CONSTRUCT_GLOBAL(UString, gSavedGameExtension, (".ees"));
EE_CONSTRUCT_GLOBAL(UString, gScenarioExtension, (".scn"));
EE_CONSTRUCT_GLOBAL(UString, gU530B88, (".ssa"));
EE_CONSTRUCT_GLOBAL(UString, gCampaignExtension, (".ssa"));
EE_CONSTRUCT_GLOBAL(GEViewport, gViewport, );
EE_CONSTRUCT_GLOBAL(EEGamePreferences, gGamePreferences, );
EE_CONSTRUCT_GLOBAL(EEWorld, gWorld, );
EE_CONSTRUCT_GLOBAL(EEEvent, gEvent, );
EE_CONSTRUCT_GLOBAL(EEDatabase, gDatabaseObjects, );
EE_CONSTRUCT_GLOBAL(EEToHitTable, gToHitTable, );
EE_CONSTRUCT_GLOBAL(EEAIUnitTargetingTable, gAIUnitTargetingTable, );
EE_CONSTRUCT_GLOBAL(EEPathManager, gPathManager, );
EE_CONSTRUCT_GLOBAL(EEAIContinentManager, gContinentManager, );
EE_CONSTRUCT_GLOBAL(EEWorldTable, gWorldTable, );
EE_CONSTRUCT_GLOBAL(EETerrainTypeTable, gTerrainTypeTable, );
EE_CONSTRUCT_GLOBAL(EEGameState, gGameState, );
EE_CONSTRUCT_GLOBAL(EEUnitSetManager, gUnitSetManager, );
EE_CONSTRUCT_GLOBAL(EEAEManager, gAEManager, );
EE_CONSTRUCT_GLOBAL(EEAmbientSoundManager, gAmbientSoundManager, );
EE_CONSTRUCT_GLOBAL(EECivilizationManager, gCivilizationManager, );
EE_CONSTRUCT_GLOBAL(EEDoppelgangerManager, gDoppelgangerManager, );
EE_CONSTRUCT_GLOBAL(EECivPowersManager, gCivPowersManager, );
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignAOCRoman, ("AOCRoman"));
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignAOCPacific, ("AOCPacific"));
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignAOCAsian, ("AOCAsian"));
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignEEDemo, ("EEDemo"));
EE_CONSTRUCT_GLOBAL(UWideString, gCampaignEELearning, ("EELearningCampaign"));
EE_CONSTRUCT_GLOBAL(UWideString, gU52A280, ("een1ve1s_"));
EE_CONSTRUCT_GLOBAL(UString, gPhysicsThreadName, ("Physics"));
EE_CONSTRUCT_GLOBAL(UString, gGraphicsThreadName, ("Graphics"));
EE_CONSTRUCT_GLOBAL(UString, gDataPreLoadingThreadName, ("DataPreLd"));
EE_CONSTRUCT_GLOBAL(UString, gMousePointerThreadName, ("MousePtr"));
EE_CONSTRUCT_GLOBAL(UString, gScenarioEditorThreadName, ("ScenEdit"));
EE_CONSTRUCT_GLOBAL_AS(std::vector<EEUnitClass*>, gUnitClassTable, gUnitClassTable, (EEUnitClassCount()));
UMemoryPool<EEComplexUnit> EEComplexUnit::sMemoryPool;
GETransformation gMiniMapTransformation;

// App/World/Map/Unit constructors & destructors.
EEAmbientSoundManager::EEAmbientSoundManager() : mRandom(1) { ee_app_ambient_default(this); }
EEAmbientSoundManager::~EEAmbientSoundManager() { ee_app_ambient_stop_sounds(this, &this->mAnalyzer, this, ee_gamecpp_ambient_host, false); ee_gamecpp_ambient_clear(this); }
EECameraControl::EECameraControl() { ee_gamecpp_camera_new(this, this); }
EEEnvironmentManager::EEEnvironmentManager() { ee_gamecpp_env_init(this); }
EEEnvironmentManager::~EEEnvironmentManager() { ee_gamecpp_env_delete_storms(this); }
EEGameOptionsPlayer::EEGameOptionsPlayer() { ee_app_options_player_default(this); this->mName = gEmptyString; }
EEGameOptions::EEGameOptions() { ee_gamecpp_options_init(this); }
EEGameOptions::EEGameOptions(const EEGameOptions& inOther) { ee_gamecpp_options_copy(this, &inOther); }
EEGameOptions::~EEGameOptions() { TSScheduler::DestroyReadWriteLock(this->mLock); }
EEGameOptions& EEGameOptions::operator=(const EEGameOptions& inOther) { ee_gamecpp_options_assign(this, &inOther); return *this; }
EEGameSettings::EEGameSettings() { ee_app_settings_default(this); this->mRasterizerName = "Direct3D"; }
EEGameState::EEGameState() : mChecksum(true) { ee_gamecpp_state_init(this); }
EEGameState::~EEGameState() { ee_gamecpp_state_destroy(this); }
EEWorld::EEWorld() { ee_rts_world_construct(this); ee_gamecpp_world_init(this); }
EEWorld::~EEWorld() { ee_gamecpp_world_destroy(this); ee_rts_world_destruct(this); }
void EEWorld::CreateMiniMap(EEGameState* inState)
{
    delete gMiniMap;
    gMiniMap = new EEMiniMap((static_cast<GERasterizer*>(ee_ge_rast_active()))->GetScreen(gScreenIndex), 0, static_cast<EEPlayer*>(ee_gamecpp_state_player(inState->mLocalPlayer)));
    ee_gamecpp_minimap_set_map(gMiniMap, this->mMap);
    gEEGameUI.mMiniMapUpdate(gMiniMap);
}
EECampaign::EECampaign() { this->mDirectory = (const char*)(gStartupDirectory + "data\\"); this->mRequiredCiv = ""; this->mBackgroundImage = ""; }
EEMap::EEMap() { ee_rts_map_construct(this, 0.40824828f); this->mTerrainMesh = new GETerrainMesh; ee_gamecpp_mx_construct_empty(this); }
EEMap::EEMap(long inWidth, long inHeight, unsigned long inPlayerCount, long inTerrain) { ee_rts_map_construct(this, 0.40824828f); this->mTerrainMesh = new GETerrainMesh; ee_gamecpp_mx_construct(this, inWidth, inHeight, inPlayerCount, inTerrain); }
EEMap::~EEMap() { ee_gamecpp_map_destroy(this); ee_rts_map_destruct(this); delete this->mTerrainMesh; }
EEMiniMap::EEMiniMap(GEScreen* inScreen, EEMap* inMap, EEPlayer* inPlayer) { ee_rts_minimap_construct(this, inPlayer, inScreen); ee_gamecpp_minimap_construct(this, inMap); }

// Kept out of line for tools/build.py HARNESS_HOOKS.
bool EEPointUnitOrTile(const GE2DPoint& inPoint, EETile*& outTile, GE3DPoint& outPoint, bool inFlag)
{
    return ee_gamecpp_point_unit_or_tile(&inPoint, (void**)&outTile, &outPoint, inFlag);
}

long EEOpenSaveGameFile(const UString& inName, const UString& inDirectory, FSFileSpec*& outFile) { return gDataPath->FindFile(inDirectory + inName, outFile); }
void EEPreviewWall(std::vector<EETileCoordinate>& inTiles, long inTechnology, long inPlayer) { ee_units_ub_body(EE_UNITS_UB_DO_PREVIEW_WALL, (uint64_t)(uintptr_t)&inTiles, 0, inTechnology, inPlayer, 0); }
void EESEAChangeLoadText::Post(const UWideString& inText) { this->mText = inText; gUserInterface->PostAction(this); }
bool EEIsValidName(const UWideString& inName) { return ee_screens_valid_name(inName, inName.GetLength()); }
RTSUnit* RTSResolveUnitID(uint32_t inUnitID) { return static_cast<RTSUnit*>(ee_rts_unit_resolve(inUnitID)); }

// Unit classes, units, and pools.
EEUnitClass::EEUnitClass(long inIsComplex, EEUnitClassRecord* inRecord, EEPhysicsModel* inPhysicsModel) : UReferenceCounter(URefKind<EEUnitClass>(EeRefKind::UnitClass)) { ee_units_uc_class(EE_UNITS_UC_DO_CONSTRUCT, this, inRecord, inIsComplex, inPhysicsModel); }
EEUnitClass::~EEUnitClass() { ee_units_uc_call(EE_UNITS_UC_DO_DESTROY, this, NULL, 0, 0, 0, NULL, NULL); }
uint64_t EEUnitClassUpgrade::Media(int32_t inOp, long inArg, EEPlayer* inPlayer, void* inValue) { EeUnitsUpgradeMedia m = {reinterpret_cast<void**>(&this->mButton), const_cast<bool*>(&this->mIsLoadingMedia), static_cast<EeUnitsUnitClassUpgradeFields*>(this), this, inPlayer}; return ee_units_upgrade_media(&m, inOp, inArg, inValue); }
void EEUnitStoreMoved(const void* inModel)
{
    EEComplexUnit* u = reinterpret_cast<EEComplexUnit*>(const_cast<char*>(static_cast<const char*>(inModel)) - offsetof(EEComplexUnit, mPhysicalModel));
    if (u->mInUnitStore) { const GETransformation& loc = u->mPhysicalModel.GetLocation(); ee_units_store_set_location((uint32_t)u->mUnitID, (uintptr_t)u, UFloatBits(loc.GetX()), UFloatBits(loc.GetY()), UFloatBits(loc.GetZ())); }
}
EEUnitVectorItem::EEUnitVectorItem(EEComplexUnit* inUnit) { this->mGoals = ee_units_gq_new((uint64_t)(uintptr_t)inUnit); }
EEUnitVectorItem::EEUnitVectorItem(const EEUnitVectorItem& inItem) { this->mGoals = ee_units_gq_copy(inItem.mGoals); }
EEUnitVectorItem::~EEUnitVectorItem() { ee_units_gq_free(this->mGoals); }
EEUnitVectorItem& EEUnitVectorItem::operator=(const EEUnitVectorItem& inItem) { ee_units_gq_assign(this->mGoals, inItem.mGoals); return *this; }
EEComplexUnit::EEComplexUnit() : mWaypoints(ee_units_waypoints_new()) { this->mAreaEffects = EeAreaEffectList(); this->mAffectingAreaEffects = EeAreaEffectList(); ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT_COMPLEX, static_cast<EEUnit*>(this), NULL, 0, 0); }
EEComplexUnit::~EEComplexUnit() { ee_units_unit_call(EE_UNITS_VC_FREE_NODE, this, 0, 0, 0, 0); ee_screens_ael_clear(&this->mAffectingAreaEffects); ee_screens_ael_clear(&this->mAreaEffects); ee_units_cu_arrays_free(this); ee_units_waypoints_free(this->mWaypoints); }
EEUnit::EEUnit() { ee_rts_unit_construct(this); ee_units_eu_more(EE_UNITS_EUM_DO_CONSTRUCT, this, NULL, 0, 0); }
EEUnit::~EEUnit() { ee_units_eu_more(EE_UNITS_EUM_DO_DESTROY, this, NULL, 0, 0); this->mObjectKind.mValue = 0; ESVERIFY_AT(this->mIsValid == false, 62); ee_units_store_remove_object((uint64_t)(uintptr_t)this); delete this->mTileNode; }
void EEUnit::LastDereference() { ee_units_unit_call(EE_UNITS_VC_LAST_DEREFERENCE, this, 0, 0, 0, 0); }

// Remaining C++ EeGameCpp dispatchers (world/state/startup -> EECore9OpA -> EECore9OpB2 -> EERoUnitsOp -> EECore10OpD).
int64_t EECore9OpA(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EERoUnitsOp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

static FSFileSpec& EEStartupDirectorySpec()
{
    static FSFileSpec theDirectory;
    theDirectory.SetDirectory(gStartupDirectory);
    return theDirectory;
}

#define P64(x) ((int64_t)(intptr_t)(x))
#define SCREEN_ID gGamePreferences.mSettings.GetScreenID()
extern "C" int64_t ee_gamecpp(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::WDeleteEnvironment: delete ((EEWorld*)p)->mEnvironmentManager; break;
    case O::WDeleteScenario: delete ((EEWorld*)p)->mScenarioManager; break;
    case O::GhostDelete: delete (EEGhostUnit*)p; break;
    case O::WCreateMiniMap: ((EEWorld*)p)->CreateMiniMap((EEGameState*)a[0]); break;
    case O::WorldLayoutRegister: EEWorldLayoutRegister(); break;
    case O::PlHotKeyRemove: gUIManager->GetMainGameForm()->RemoveHotKey(kKeyD, kKeyControl, kKeyNone, kKeyNone, 0); break;
    case O::PlHotKeyAdd: gUIManager->GetMainGameForm()->AddHotKey(kKeyD, kKeyControl, kKeyNone, kKeyNone, EECreateScreenEvent(ee_screens_hot_key_unit_selection((int32_t)a[0], false, false, false)), NULL, NULL, NULL, 0, false); break;
    case O::PlHerdsPush: ((std::vector<EEHerd*>*)p)->push_back((EEHerd*)a[0]); break;
    case O::UiEditorClearSelection: gUIManager->GetScenarioEditorForm()->ClearSelection(); break;
    case O::MemFileNew: return P64(new FSMemoryFile((unsigned long)a[0], a[1] != 0, (long)a[2]));
    case O::MemFileDelete: delete (FSMemoryFile*)p; break;
    case O::StDeleteMap: delete (EEMap*)p; break;
    case O::StDeleteScenario: delete (EEScenarioManager*)p; break;
    case O::StDeleteEnvironment: delete (EEEnvironmentManager*)p; break;
    case O::StNewMap: return P64(new EEMap((long)a[0], (long)a[1], (unsigned long)a[2], gDefaultTerrain));
    case O::StNewEmptyMap: return P64(new EEMap);
    case O::PwUnitCreate: return P64(EEUnit::Create());
    case O::StNewScenarioManager: return P64(new EEScenarioManager);
    case O::StNewEnvironmentManager: return P64(new EEEnvironmentManager);
    case O::FileSpecNew: return P64(new FSFileSpec);
    case O::CampaignNew: return P64(new EECampaign);
    case O::CampaignDelete: delete (EECampaign*)p; break;
    case O::NewChatAction: return P64(static_cast<EEAction*>(new EEAAddChatMessage(((EEMRecord*)p)->mString, a[0] != 0)));
    case O::GeInitialize: return GEInitialize(EEStartupDirectorySpec(), gInstance);
    case O::NewTextureManager: gTextureManager = new GETextureManager(gDataPath); break;
    case O::NewModelManager: gModelManager = new GEModelManager(gDataPath); break;
    case O::CreateGameWindow: return gRasterizer->GetScreen(SCREEN_ID)->CreateAWindow(GE2DPoint(f[0], f[1]), (unsigned long)a[0], (unsigned long)a[1], UString("Empire Earth Expansion"), UString("Empire Earth: The Art of Conquest"), gGameWindow, (long)a[2], NULL);
    case O::DeleteGameWindow: delete std::exchange(gGameWindow, nullptr); break;
    case O::DeleteTextureManager: delete std::exchange(gTextureManager, nullptr); break;
    case O::DeleteModelManager: delete std::exchange(gModelManager, nullptr); break;
    case O::FontCreate: return P64(UIFontTable::FindOrCreateFont(*(UString*)p, (unsigned long)a[0], 2, (unsigned long)a[1]));
    case O::PersistRegister: FSPersistentList::RegisterPersistent((void*)p); break;
    case O::NewFsPath: return P64(new FSPath);
    case O::NewGraphics: gGraphics = new EEGraphics(gRasterizer, SCREEN_ID, gMouse, gUIManager, 0); break;
    case O::GfxDelete: delete std::exchange(gGraphics, nullptr); break;
    case O::CommDelete: EEDeleteCommunications(gCommunications); break;
    case O::CommDeleteDetached: EEDeleteCommunications(std::exchange(gCommunications, nullptr)); break;
    case O::DoppelgangerSetPool: gDoppelgangerManager.mPool.SetSize((unsigned long)a[0], (unsigned long)a[1], 1); break;
    case O::DoppelgangerSetComplexPool: gDoppelgangerManager.mComplexPool.SetSize((unsigned long)a[0], (unsigned long)a[1], 1); break;
    case O::NodePoolDumpStats: UList<EEComplexUnit*>::sNodePool.DumpStats(false); break;
    case O::MouseLoad: return gMouse->Load(gRasterizer->GetScreen(SCREEN_ID));
    case O::MouseRelease: gMouse->Release(); break;
    case O::NewUIManager: gUIManager = gEEGameUI.mNewManager(gRasterizer, gGamePreferences.mSettings.GetScreenMode() + 1, SCREEN_ID, "db\\"); break;
    case O::DeleteUIManager: delete std::exchange(gUIManager, nullptr); break;
    case O::EntryNeInitialize: return NEInitialize(*(FSFileSpec*)p);
    case O::EntryRegisterNeMessages: NEMessage::RegisterKnownMessages(); break;
    case O::EntryRegisterEeMessages: NEMessage::RegisterBuilder(0x41, 0xfd, [](unsigned char* inMemory) { return (NEMessage*)ee_gamecpp_msg_build(inMemory); }); break;
    default: return EECore9OpA(inOp, p, a, f);
    }
    return 0;
}

int64_t EECore9OpB2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::MpDeleteTiles: delete[] ((EEMap*)p)->mTileArray; break;
    case O::MpNewTiles: ((EEMap*)p)->mTileArray = new EETile[a[0]]; break;
    case O::MpTileVecNew: return P64(new std::vector<EETileCoordinate>);
    case O::MpTileVecDelete: delete (std::vector<EETileCoordinate>*)p; break;
    case O::MpTileVecClear: ((std::vector<EETileCoordinate>*)p)->clear(); break;
    case O::MpNewTextureSet: return P64(new GETextureSet(((EETerrainTable*)p)->mColumns, ((EETerrainTable*)p)->mRows, ((EETerrainTable*)p)->mTextureTileCoverage));
    case O::TlEraseImage: ((EETile*)p)->mDoppelgangers.erase(((EETile*)p)->mDoppelgangers.begin() + a[0]); break;
    case O::EntryNewClient: gCommunications = new EEClient; break;
    case O::EntryDeleteCommunicationsKeep: EEDeleteCommunications(gCommunications); break;
    case O::EntryProcessOnMainMenu: ((UIEvent*)p)->ProcessEvent(gUIManager->GetFormByID(kFormMainMenu), NULL); break;
    case O::EntryNewJoinOrHost: return P64(static_cast<EEAction*>(new EEAJoinOrHostAGame((long)a[0], UWideString((const char*)a[1]), UWideString((const char*)a[2]))));
    case O::EntryNewServer: gCommunications = new EEServer(UWideString("EEName"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, true, true); break;
    default: return EERoUnitsOp(inOp, p, a, f);
    }
    return 0;
}
#undef P64
#undef SCREEN_ID

int64_t EECore10OpD(EeGameCpp inOp, uintptr_t, const int64_t*, const float*) { ESVERIFY_AT(inOp == EeGameCpp::UnGetComplex, 1); return 0; }

// Remaining extern "C" C++ allocation / container shims.
extern "C" int64_t ee_campaign_vec_op(uint32_t inOp, uintptr_t p, const char* inText)
{
    if (inOp == 0) return (int64_t)(intptr_t)new std::vector<UWideString>;
    if (inOp == 1) { delete (std::vector<UWideString>*)p; return 0; }
    if (inOp == 2) { ((std::vector<UWideString>*)p)->clear(); return 0; }
    ((std::vector<UWideString>*)p)->push_back(UWideString(inText));
    return 0;
}
extern "C" void ee_screenscpp_civm_civs_clear(uintptr_t inList) { ((std::vector<EECivilizationEntry>*)inList)->clear(); }
extern "C" void ee_screenscpp_civm_civs_push(uintptr_t inList, uintptr_t inEntry) { ((std::vector<EECivilizationEntry>*)inList)->push_back(*(const EECivilizationEntry*)inEntry); }
extern "C" void* ee_units_uu_host_tiles_new() { return new std::vector<U2DPoint<long> >; }
extern "C" void ee_units_uu_host_tiles_delete(void* inTiles) { delete static_cast<std::vector<U2DPoint<long> >*>(inTiles); }
extern "C" void* ee_units_uu_host_units_new() { return new std::vector<EEUnit*>; }
extern "C" void ee_units_uu_host_units_delete(void* inUnits) { delete static_cast<std::vector<EEUnit*>*>(inUnits); }
extern "C" void ee_units_uu_host_tiles_set(void* outTiles, const long (*inTiles)[2], uint32_t inCount) { static_cast<std::vector<U2DPoint<long> >*>(outTiles)->assign(reinterpret_cast<const U2DPoint<long>*>(inTiles), reinterpret_cast<const U2DPoint<long>*>(inTiles) + inCount); }
extern "C" void ee_units_uu_host_units_set(void* outUnits, const uint64_t* inUnits, uint32_t inCount) { static_cast<std::vector<EEUnit*>*>(outUnits)->assign(reinterpret_cast<EEUnit* const*>(inUnits), reinterpret_cast<EEUnit* const*>(inUnits) + inCount); }
extern "C" void ee_scenariocpp_strings_push_text(void* p, const char* s) { static_cast<std::vector<UWideString>*>(p)->push_back(UWideString(s)); }
extern "C" void ee_units_uc_cpp_research_resize(void* inClass, size_t inSize) { static_cast<EEUnitClass*>(inClass)->mResearchTechnologies.resize(inSize); }
extern "C" void ee_units_uc_cpp_table_assign(size_t inSize) { gUnitClassTable.assign(inSize, NULL); }
extern "C" uint64_t ee_units_uc_cpp_new_class(long inIsComplex, void* inRecord, void* inPM) { return (uint64_t)(uintptr_t)new EEUnitClass(inIsComplex, static_cast<EEUnitClassRecord*>(inRecord), static_cast<EEPhysicsModel*>(inPM)); }
extern "C" uint64_t ee_units_unit_create(void* inClass, long inX, long inY, void* inPlayer)
{
    EEUnit* u = new EEUnit;
    ee_units_eu_more(EE_UNITS_EUM_DO_INIT_AT, u, inClass, (int64_t)(uint32_t)inX | (int64_t)((uint64_t)(uint32_t)inY << 32), (int64_t)(uintptr_t)inPlayer);
    return (uint64_t)(uintptr_t)u;
}
extern "C" uint64_t ee_units_ghost_new(uint64_t inClass, uint64_t inPlayer, bool inNoMedia) { return (uint64_t)(uintptr_t)new EEGhostUnit(reinterpret_cast<EEUnitClass*>((uintptr_t)inClass)->GetUnitType(), reinterpret_cast<EEPlayer*>((uintptr_t)inPlayer), inNoMedia); }
extern "C" int32_t ee_units_cgq_intersects(void* inContext, uint64_t inCandidate, const float (*inLine)[6], int32_t inSegment, uint32_t inLOD, float inScale) { return (*(EEComplexUnit**)inContext)->mPhysicalModel.Intersects(&((EEComplexUnit*)(uintptr_t)inCandidate)->mPhysicalModel, inSegment ? GE3DLine(GE3DPoint((*inLine)[0], (*inLine)[1], (*inLine)[2]), GEVector((*inLine)[3], (*inLine)[4], (*inLine)[5])) : GE3DLine(), inSegment != 0, inLOD, 1.0f, 1.0f, inScale); }
extern "C" void ee_units_cu_leaked_push(uintptr_t inUnit);
extern "C" int64_t ee_units_cu_cpp_pool(int32_t inOp, void* inUnit, uint64_t inA, int64_t inB, int64_t inC)
{
    EEComplexUnit* u = static_cast<EEComplexUnit*>(inUnit);
    switch (inOp) {
    case EE_UNITS_CU_T_POOL_NEW: return (int64_t)(uintptr_t)(inB != 0 ? new EEComplexUnit : EEComplexUnit::sMemoryPool.New());
    case EE_UNITS_CU_T_NODE_POOL_SET_SIZE: UList<EEComplexUnit*>::sNodePool.SetSize((unsigned long)inB, (unsigned long)inC, 3); return 0;
    case EE_UNITS_CU_T_POOL_SET_SIZE: return EEComplexUnit::sMemoryPool.SetSize((unsigned long)inB, (unsigned long)inC, 1);
    case EE_UNITS_CU_T_POOL_DUMP_STATS: EEComplexUnit::sMemoryPool.DumpStats(false); return 0;
    case EE_UNITS_CU_T_POOL_RELEASE: EEComplexUnit::sMemoryPool.Release(); return 0;
    case EE_UNITS_CU_S_LEAKED_GET: { std::vector<EEComplexUnit*> v; EEComplexUnit::sMemoryPool.GetUsed(v); for (EEComplexUnit* p : v) ee_units_cu_leaked_push((uintptr_t)p); return 0; }
    case EE_UNITS_CU_S_POOL_DELETE: EEComplexUnit::sMemoryPool.Delete(u); return 0;
    case EE_UNITS_CU_CONTACT_ADD_HEAD: u->mContacts.AddHead(reinterpret_cast<EEComplexUnit*>((uintptr_t)inA)); return 0;
    case EE_UNITS_CU_CONTACTS_CLEAR: u->mContacts.Clear(); return 0;
    case EE_UNITS_CU_CONTACTS_REMOVE: u->mContacts.Remove(reinterpret_cast<UListNode<EEComplexUnit*>*>((uintptr_t)inA)); return 0;
    case EE_UNITS_CU_RESET_GOAL_QUEUES: u->mGoalQueues.clear(); return 0;
    case EE_UNITS_CU_RESIZE_GOAL_QUEUES: u->mGoalQueues.resize((size_t)inB, EEUnitVectorItem(u)); return 0;
    }
    return 0;
}
extern "C" void ee_units_eu_cpp_delete(void* inUnit) { delete static_cast<EEUnit*>(inUnit); }
extern "C" int64_t ee_units_dm_cpp(int32_t inOp, uint64_t inA, int64_t inB, int64_t)
{
    switch (inOp) {
    case EE_UNITS_DM_NEW: return (uint64_t)(uintptr_t)(inB != 0 ? static_cast<EEDoppelganger*>(gDoppelgangerManager.mComplexPool.New()) : gDoppelgangerManager.mPool.New());
    case EE_UNITS_DM_COMPLEX_POOL_DELETE: gDoppelgangerManager.mComplexPool.Delete(reinterpret_cast<EEComplexDoppelganger*>((uintptr_t)inA)); return 0;
    case EE_UNITS_DM_POOL_DELETE: gDoppelgangerManager.mPool.Delete(reinterpret_cast<EEDoppelganger*>((uintptr_t)inA)); return 0;
    case EE_UNITS_DM_TILE_ADD: reinterpret_cast<EEMapTile*>((uintptr_t)inA)->AddDoppelganger(reinterpret_cast<EEDoppelganger*>((uintptr_t)inB)); return 0;
    case EE_UNITS_DM_DG_POOL_DUMP: gDoppelgangerManager.mPool.DumpStats(false); return 0;
    case EE_UNITS_DM_DG_POOL_RELEASE: gDoppelgangerManager.mPool.Release(); return 0;
    case EE_UNITS_DM_DG_COMPLEX_POOL_DUMP: gDoppelgangerManager.mComplexPool.DumpStats(false); return 0;
    case EE_UNITS_DM_DG_COMPLEX_POOL_RELEASE: gDoppelgangerManager.mComplexPool.Release(); return 0;
    }
    return 0;
}

// Screens / editor / game action C++ shims.
extern "C" void* ee_screenscpp_see_wrap(EeScreensSeeEvent* inEvent) { return static_cast<UIEvent*>(EESEENew(inEvent)); }
extern "C" void* ee_screenscpp_sea_new(uint32_t inKind, void* inObject, const int32_t* inArgs) { return static_cast<EEAction*>(new EESEARust(inKind, inObject, inArgs[0], inArgs[1], inArgs[2], inArgs[3])); }
extern "C" void* ee_screenscpp_ga_new(uint32_t inKind) { return static_cast<EEAction*>(new EEARust(inKind)); }
extern "C" uintptr_t ee_screenscpp_cbh_reset_players_from(const unsigned long* inPlayers, size_t inCount) { return (uintptr_t) new EEAResetAllPlayerInfo(std::vector<unsigned long>(inPlayers, inPlayers + inCount)); }
static unsigned long sSeaxSel;
extern "C" intptr_t ee_screenscpp_seax_cpp(uint32_t inOp, void* p, void*, float*, int32_t* i, float*)
{
    switch (inOp) {
    case EE_SCREENS_SEAX_RADIO_CHECKED: return static_cast<UIRadioButton*>(gUIManager->GetScenarioEditorForm()->GetControlById(i[0]))->GetIsChecked() == true;
    case EE_SCREENS_SEAX_SCREEN_EVENT_NEW: return (intptr_t)EECreateScreenEvent((uint32_t)i[0]);
    case EE_SCREENS_SEAX_MAP_NEW: return (intptr_t)new EEMap(i[0], i[1], (unsigned long)i[2], i[3]);
    case EE_SCREENS_SEAX_PAINT_NEW: return (intptr_t)static_cast<EEAction*>(new EESEAPaintRust(EE_SCREENS_SEA_PAINT_TERRAIN, i[0], EETerrainTable::Get(i[0])->mColorType));
    case EE_SCREENS_SEAX_MINIMAP_UPDATE: EEUIMiniMap::Update(gMiniMap); return 0;
    case EE_SCREENS_SEAX_OPTIONS_NEW: return (intptr_t)new EEGameOptions;
    case EE_SCREENS_SEAX_OPTIONS_DELETE: delete static_cast<EEGameOptions*>(p); return 0;
    case EE_SCREENS_SEAX_ELEVATION_SELECTION: static_cast<UIComboBox*>(gUIManager->GetScenarioEditorForm()->GetControlById(EE_SCREENS_SE_MAP_ELEVATION_FILE))->GetCurrentSelection(sSeaxSel); return 0;
    case EE_SCREENS_SEAX_SELECTION_GET: return (intptr_t)sSeaxSel;
    case EE_SCREENS_SEAX_SPEC_FILE: static_cast<FSFileSpec*>(p)->SetFile(UString(static_cast<UIComboBox*>(gUIManager->GetScenarioEditorForm()->GetControlById(EE_SCREENS_SE_MAP_ELEVATION_FILE))->GetListBox()->GetData(sSeaxSel) + (i[0] != 0 ? ".txt" : ".dat"))); return 0;
    case EE_SCREENS_SEAX_EDIT_INT: return static_cast<UIEditBox*>(gUIManager->GetScenarioEditorForm()->GetControlById(i[0]))->GetTextAsInt(0);
    }
    return 0;
}

static UWideString sGaMsg, sGaFmt;
static UString sGaAddr;
extern "C" int64_t ee_screenscpp_ga_cpp(uint32_t inOp, EeScreensGaFields* r, void* p, int64_t* i, float*)
{
    EEARust* a = static_cast<EEARust*>(r);
    UITextLabel* chat = static_cast<UITextLabel*>(p);
    EEUIFScenarioEditor* form = gUIManager->GetScenarioEditorForm();
    NESynchronousClient* sync = static_cast<NESynchronousClient*>(gCommunications);
    EEServer* srv = static_cast<EEServer*>(gCommunications);
    switch (inOp) {
    case EE_SCREENS_GA_OP_SELECT_UNITS: return (intptr_t)static_cast<EEMessage*>(EENewSelectUnits(*static_cast<const GERectangle*>(p), i[1], (unsigned char)i[0]));
    case EE_SCREENS_GAH_N_CHAT_APPEND: chat->AppendText(a->mText); return 0;
    case EE_SCREENS_GAH_N_CHAT_BAR: return (intptr_t)chat->GetScrollBar();
    case EE_SCREENS_GAH_N_CHAT_MAX: return chat->GetScrollBar()->GetSlider()->GetMaxRange();
    case EE_SCREENS_GAH_N_CHAT_CURRENT: return chat->GetScrollBar()->GetSlider()->GetCurrentRangeValue();
    case EE_SCREENS_GAH_N_CHAT_START_LINE: chat->SetStartingDisplayLine(i[1]); return 0;
    case EE_SCREENS_GAH_N_STRING: gResource->GetString(i[1], sGaMsg); return 0;
    case EE_SCREENS_GAH_N_SHOW: gUIManager->DisplayMessage(sGaMsg, true, NULL, i[2] ? (void (*)(UIForm*))ee_screens_join_restart_client : NULL, true); return 0;
    case EE_SCREENS_GAH_N_PAUSE: EEServerCast(gCommunications)->PauseGame(); return 0;
    case EE_SCREENS_GAH_N_UNPAUSE: EEServerCast(gCommunications)->UnpauseGame(); return 0;
    case EE_SCREENS_GAH_N_CLIENT_START: static_cast<EEClient*>(gCommunications)->StartThreads(); return 0;
    case EE_SCREENS_GAH_N_NEW_SERVER: gCommunications = new EEServer(a->mGameName, gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, i[1] != 0); return 0;
    case EE_SCREENS_GAH_N_SERVER_START: srv->StartThreads(); return 0;
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_PUBLISHED: return srv->GetGameWasPublished();
    case EE_SCREENS_GAH_N_FORMAT: gResource->GetString(i[1], sGaFmt); return 0;
    case EE_SCREENS_GAH_N_PRINT_TEXT: sprintf(sGaMsg, sGaFmt, (const char*)a->mText); return 0;
    case EE_SCREENS_GAH_N_PRINT_GAME: sprintf(sGaMsg, sGaFmt, (const char*)a->mGameName); return 0;
    case EE_SCREENS_GAH_N_CHAT_LOG: gUserInterface->AddChatLogEntry(sGaMsg, 0); return 0;
    case EE_SCREENS_GAH_N_ADDRESS_GAME: sGaAddr = a->mGameName; return 0;
    case EE_SCREENS_GAH_N_ADDRESS_NAME: sGaAddr = a->mName; return 0;
    case EE_SCREENS_GAH_N_SEARCH_OFF: gCommunications->SearchForGame(false); return 0;
    case EE_SCREENS_GAH_N_CONNECT: return sync->Connect(sGaAddr, UString("EEService"), UWideString(""));
    case EE_SCREENS_GAH_N_NEW_REQUEST: return (intptr_t)EENewNEMRecord(kNetMessageClientConnectionRequest, {i[1] != 0, gBinaryChecksum}, {gGameVersion, a->mPlayerName});
    case EE_SCREENS_GAH_N_SEND_START: sync->SendStartConnectMessage(static_cast<NEMessage*>(p)); return 0;
    case EE_SCREENS_GAH_N_EVENT: return (intptr_t)EECreateScreenEvent(i[1]);
    case EE_SCREENS_GAH_N_OPEN_EVENT: gUIManager->GetFormByID(kFormLobby)->SetFormOpenEvent(static_cast<UIEvent*>(p)); return 0;
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_DETECTED_COUNT: return sync->GetDetectedGameCount();
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_DETECTED: return sync->GetDetectedGame(i[1], a->mFileName, a->mDescription, a->mDetectedName);
    case EE_SCREENS_GA_OP_NET << 8 | EE_SCREENS_GA_N_CONNECT_DETECTED: return sync->Connect(a->mFileName, a->mDescription, a->mDetectedName);
    case EE_SCREENS_GAH_N_NEW_MIGRATED: gCommunications = new EEServer(UWideString("Migrated Server"), gGamePreferences.mSettings.GetNetworkAdapter(), (unsigned long)i[1], (unsigned long)i[2], false, false); return 0;
    case EE_SCREENS_GAH_N_SEND_TO_SERVER: srv->SetSendToSlotForPlayer(gWorld.mCurrentPlayer, kSlotServer); return 0;
    case EE_SCREENS_GAH_N_WAIT_START: srv->StartWaitingForReconnects(i[1]); return 0;
    case EE_SCREENS_GAH_N_MY_SLOT_NONE: sync->SetMySendToSlot(kSlotNone); return 0;
    case EE_SCREENS_GAH_N_NEW_RECONNECT: return (intptr_t)static_cast<NEMessage*>(EENewNEMRecord(kNetMessageClientReconnectionRequest, {gCommunications->GetNumberOfCTsProcessedInPhysics(), gWorld.mCurrentPlayer}));
    case EE_SCREENS_GAH_E_SHOW_UNIT: form->UnitCall(EE_SCREENS_SEUN_SHOW_UNIT, 0, static_cast<EEUnit*>(p)); return 0;
    case EE_SCREENS_GAH_E_HELP: form->UpdateHelpString(); return 0;
    case EE_SCREENS_GAH_E_POST406: form->GetLoadThread()->Post406(reinterpret_cast<void*>(a->mPlayers[i[1]]), reinterpret_cast<void*>(gWorld.mPlayers[a->mPlayers[i[1]]]->GetTechTree()->mStartEpoch)); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_RESET_POST403: form->GetLoadThread()->Post403(reinterpret_cast<void*>(a->mPlayers[i[1]]), false); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_RESET_POST407: form->GetLoadThread()->Post407(reinterpret_cast<void*>(a->mPlayers[i[1]]), reinterpret_cast<void*>(gWorld.mPlayers[a->mPlayers[i[1]]]->GetTechTree()->mStartEpoch)); return 0;
    case EE_SCREENS_GAH_E_PAUSE: static_cast<NESynchronousServer*>(gCommunications)->PauseGame(); return 0;
    case EE_SCREENS_GAH_E_UNPAUSE: static_cast<NESynchronousServer*>(gCommunications)->UnpauseGame(); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_RESUME_GROUP: form->ResumeCurrentGroup(); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_OBJECT_SELECTION: form->TriggerSubOp(EE_SCREENS_SE_TRIGGER_SCREEN_OBJECT, EE_SCREENS_SEOB_UPDATE_SELECTION); return 0;
    case EE_SCREENS_GA_OP_EDITOR << 8 | EE_SCREENS_GA_E_LOAD_TEXT: form->SetLoadText(a->mText); return 0;
    }
    return 0;
}
