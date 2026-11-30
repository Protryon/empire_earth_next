// The Map folder's units as one unit (game core lane, round 19): each original unit a section under its own comment, in
// link order, with one include list.
#include <windows.h>
#include "rust/game/gamecpp.h"
#include <stdio.h>
#include <math.h>
#include <vector>
#include <utility>
#include <string.h>
#include <list>
#include <typeinfo>
#include <algorithm>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"
#include "lle/GETextureSet.h"
#include "lle/GEViewport.h"
#include "lle/GESurface.h"
#include "lle/GETexture.h"
#include "lle/Graphics Engine.h"
#include "ee/EEPlayer.h"
#include "ee/EEUnit.h"
#include "ee/EEWorld.h"
#include "ee/EEMap.h"
#include "ee/EEMiniMap.h"
#include "ee/EEDoppelganger.h"
#include "ee/EEDoppelgangerManager.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEColorTable.h"
#include "ee/EEGameUI.h"
#include "ee/EEGraphics.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EETerrainColorTable.h"
#include "ee/EEAppCapture.h"
#include "rust/game/gamecpp.h"
#include "rust/render/gfx.h"
#include "rust/sim/combat.h"
#include "rust/sim/units.h"
#include "rust/render/dx7.h"
#include "rust/game/rts.h"

// ==== EEMap.cpp ===================================================================================================
// C:\EEX\Empire Earth\Map\EEMap.cpp (file name inferred: no __FILE__, no asserts). The game map (RTTI EEMap > RTSMap,
// FSPersistent; vtables 0x441cbc / 0x441c9c; RTSMap folded in: its unit is the last section): 0x11b844..0x11e36e (the two ctors, ??_G, the dtor and the members in
// definition order, then the inline COMDATs first used here: EEPlayer::IsAlliedWith 0x11c10d, vector<GEColor>::
// push_back, the region tables, the FSPersistent thunks, the database tables' inline statics, EETile's ctor).
// Unit flags: the exe's module set.
extern long gDefaultTerrain;                // 0x4e86d0 (EETerrainTable.cpp)
extern long gFirstCliffTerrain;             // 0x4e86e8 (EETerrainTable.cpp)
extern bool gSightUpdatesEnabled;           // 0x4c76ec (EEUserInterface.cpp; provisional name)

// unit-local constants (.rdata next to EEMap's vtables)
const float kMapTileSize = 0.40824828f;     // 0x441ce8 (RTSMap's ctor argument; provisional name)

// Creates an empty map on the default terrain (the engine's members first: rts map.rs)
EEMap::EEMap()
    : FSPersistent(kPersistentMap), mRandom(1)
{
    ee_rts_map_construct(this, kMapTileSize);
    ee_gamecpp_mx_construct_empty(this);
}

// Creates a map of the given size and player count, filled with the given terrain
EEMap::EEMap(long inWidth, long inHeight, unsigned long inPlayerCount, long inTerrain)
    : FSPersistent(kPersistentMap), mRandom(1)
{
    ee_rts_map_construct(this, kMapTileSize);
    ee_gamecpp_mx_construct(this, inWidth, inHeight, inPlayerCount, inTerrain);
}

// Drops a unit placed on the map onto the ground at its current position (camera objects excluded)
void EEMap::PlaceUnitOnGround(EEUnit* inUnit)
{
    ee_gamecpp_map_place_on_ground(static_cast<EEComplexUnit*>(inUnit));
}

// The C++ parts of the map's Load and Save (ee/EEMap.h): gamecpp map_more.rs over EECore9OpB2's round 11
// cases
int32_t EEMapSaveOperation(void* inContext, int32_t inOp, uint32_t inIndex, EeUnitsPlayerSaveIo* io)
{
    return ee_gamecpp_mx_save_op(inContext, inOp, inIndex, io);
}

// Returns whether the other player is this player or neither of the two is at war with the other
// (out of line after its first user here)
bool EEPlayer::IsAlliedWith(EEPlayer* inPlayer)
{
    return inPlayer == this || this->mEnemies[inPlayer->mPlayerID] == 0 && inPlayer->mEnemies[this->mPlayerID] == 0;
}

// ------------------------------------------------------------------------- round 9, lane B: the map's bodies' C++

// (its constants are checked against the headers by gamecpp cpp_consts_tests.rs)
static_assert(sizeof(GE3DLine) == sizeof(EeGe3DLine) && sizeof(GE2DPoint) == sizeof(EeGe2DPoint), "gamecpp map.rs: the values by address");

#define P64(x) ((int64_t)(intptr_t)(x))
#define MPPT(i) (*(GE3DPoint*)a[i])
#define M ((EEMap*)p)
#define MM ((EEMiniMap*)p)

// round 11, lane A: gamecpp map_more.rs' constants and the save's context

static_assert(kAppMapUpdateCliffs == 1 && kAppMapRemoveFlatCliffs == 2 && kAppMapPaintTerrain == 3 && kAppMapPaintTerrainRect == 4 &&
                  kAppMapUpdateWater == 6 && kAppMapCreateMap == 7 && kAppMapSetCliffTexture == 8 && kSightMapAdd == 8 && kSightMapRemove == 9,
              "gamecpp map_more.rs");
static_assert(offsetof(EEMapSaveContext, mDefault) == 2 * sizeof(void*) + 2 * sizeof(unsigned long) && sizeof(EEMapSaveContext) == 4 * sizeof(void*) + 2 * sizeof(unsigned long),
              "gamecpp map_more.rs EeGamecppMxSaveContext");

// The C++ calls and members of the map's bodies in Rust (gamecpp map.rs; EeGameCpp's lane B section, after
// EEEffectHost.cpp's EECore9OpB): one statement each
int64_t EECore9OpB5(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);
int64_t EECore9OpB2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the map's records, members and mesh
    case O::MpUnitRegionsFree: ee_combat_regions_free(M->mUnitRegions);
        break;
    case O::MpEffectRegionsFree: ee_gfx_effect_regions_free(M->mEffectRegions);
        break;
    case O::MpSetUnitRegions: M->mUnitRegions = (EeCombatUnitRegions*)a[0];
        break;
    case O::MpSetEffectRegions: M->mEffectRegions = (EeGfxEffectRegions*)a[0];
        break;
    case O::MpDeleteTiles: delete[] M->mTileArray;
        break;
    case O::MpSetTiles: M->mTileArray = (EETile*)a[0];
        break;
    case O::MpNewTiles: M->mTileArray = new EETile[a[0]];
        break;
    case O::MpSetWords: M->mVisibilityWords = (uint32_t*)a[0];
        break;
    case O::MpSightEnabled: return gSightUpdatesEnabled == true;
    case O::MpTileVecNew: return P64(new std::vector<EETileCoordinate>);
    case O::MpTileVecDelete: delete (std::vector<EETileCoordinate>*)p;
        break;
    case O::MpSeedRandom: M->mRandom.SetSeed(TMGetTime());
        break;
    case O::MpGlobalWaterSet: return M->mTerrainMesh.GetGlobalWaterSetID();
    case O::MpTextureSetId: return M->mTerrainMesh.GetTextureSetID((long)a[0], (long)a[1]);
    case O::MpValidTile: return M->mTerrainMesh.GetIsValidTile((long)a[0], (long)a[1]);
    case O::MpSetTextureSet: M->mTerrainMesh.SetTextureSet((long)a[0], (long)a[1], (unsigned long)a[2]);
        break;
    case O::MpMeshRust: return P64(M->mTerrainMesh.GetRust());
    case O::MpClosestTileToPoint: M->mTerrainMesh.GetClosestTile(MPPT(0), *(long*)a[1], *(long*)a[2]);
        break;
    case O::MpClosestTileToLine: M->mTerrainMesh.GetClosestTile(*(GE3DLine*)a[0], *(long*)a[1], *(long*)a[2]);
        break;
    // the tiles
    case O::MpTileLoad: ((EETile*)p)->Load((unsigned long)a[0], (unsigned long)a[1], *(FSFile*)a[2], (unsigned long)a[3]);
        break;
    case O::MpTileSave: return ((EETile*)p)->Save(*(FSFile*)a[0], (unsigned long)a[1]);
    case O::MpTileSetTerrainType: M->GetTile((unsigned long)a[0], (unsigned long)a[1])->SetTerrainType((long)a[2], EETileLocation((long)a[0], (long)a[1]), M);
        break;
    case O::MpFileReadUlong: return ((FSFile*)p)->Read(*(unsigned long*)a[0]);
    case O::MpDumpTitle: fprintf((FILE*)p, "OUT OF SYNCH DUMP: ************************************************* MAP "
                                           "*********************************\n\n");
        break;
    case O::MpDumpTileTitle: fprintf((FILE*)p, "Tile X(%ld), Y(%ld)\n", (long)a[0], (long)a[1]);
        break;
    case O::MpDumpNewLine: fprintf((FILE*)p, "\n");
        break;
    // the terrain tables
    case O::MpDefaultTerrain: return gDefaultTerrain;
    case O::MpTerrainCount: return (int64_t)EETerrainTable::sTable.size();
    case O::MpTerrainGet: return P64(EETerrainTable::Get((long)a[0]));
    case O::MpTerrainExists: return EETerrainTable::Get((long)a[0]) != NULL;
    case O::MpTerrainTextureSet: return EETerrainTable::Get((long)a[0])->mTextureSetID;
    case O::MpTerrainLoad: EETerrainTable::Get((long)a[0])->Load(M->mTerrainMesh);
        break;
    case O::MpTerrainUnload: EETerrainTable::Get((long)a[0])->Unload(M->mTerrainMesh);
        break;
    case O::MpTerrainTextureSetOf: return ((EETerrainTable*)p)->mTextureSetID;
    case O::MpTerrainAttach: ee_gamecpp_db_terrain_attach(((EETerrainTable*)p), (GETextureSet*)a[0]);
        break;
    case O::MpTerrainSetTextureSet: ((EETerrainTable*)p)->mTextureSetID = (unsigned long)a[0];
        break;
    case O::MpNewTextureSet: return P64(new GETextureSet(((EETerrainTable*)p)->mColumns, ((EETerrainTable*)p)->mRows, ((EETerrainTable*)p)->mTextureTileCoverage));
    case O::MpRegisterTextureSet: return M->mTerrainMesh.RegisterTextureSet((GETextureSet*)a[0], *(unsigned long*)a[1]);
    case O::MpTypeCount: return EETerrainTypeTable::GetCount();
    case O::MpTypeGet: return P64(EETerrainTypeTable::Get((unsigned long)a[0]));
    case O::MpTypeColorSet: return EETerrainTypeTable::Get((long)a[0])->mColorSetID;
    case O::MpColorSetNew: return P64(new std::vector<unsigned long>);
    case O::MpColorSetDelete: delete (std::vector<unsigned long>*)p;
        break;
    case O::MpColorSetClear: ((std::vector<unsigned long>*)p)->clear();
        break;
    case O::MpColorSetPush: ((std::vector<unsigned long>*)p)->push_back((unsigned long)a[0]);
        break;
    case O::MpRegisterColorSet: return M->mTerrainMesh.RegisterColorSet(*(std::vector<unsigned long>*)a[0], *(unsigned long*)a[1]);
    case O::MpColorCount: return EETerrainColorTable::GetCount();
    case O::MpColorExists: return EETerrainColorTable::Get((unsigned long)a[0]) != NULL;
    case O::MpColorsNew: return P64(new std::vector<GEColor>);
    case O::MpColorsDelete: delete (std::vector<GEColor>*)p;
        break;
    case O::MpColorsPush: ((std::vector<GEColor>*)p)->push_back(EETerrainColorTable::Get((unsigned long)a[0])->mColor);
        break;
    case O::MpSetWaterState: M->mTerrainMesh.SetGlobalWaterState((unsigned long)a[0], (unsigned long)a[1], (unsigned long)a[2], f[0]);
        break;
    case O::MpSetColorTable: M->mTerrainMesh.SetColorTable(*(std::vector<GEColor>*)a[0]);
        break;
    case O::MpCliffFirst: return EETerrainTable::sCliffTable[a[0]]->mFirstTerrain;
    case O::MpCliffLast: return EETerrainTable::sCliffTable[a[0]]->mLastTerrain;
    // the units, the players, the mini map
    case O::MpPlaceOnGround: ((EEComplexUnit*)p)->PlaceOnGround(MPPT(0));
        break;
    case O::MpPlAlliedWith: return ((EEPlayer*)p)->IsAlliedWith((EEPlayer*)a[0]);
    case O::MpAddSharedSight: ((EEPlayer*)p)->AddSharedSightAt(EETileLocation((long)a[0], (long)a[1]));
        break;
    case O::MpRemoveSharedSight: ((EEPlayer*)p)->RemoveSharedSightAt(EETileLocation((long)a[0], (long)a[1]));
        break;
    case O::MpAddOwnSight: ((EEPlayer*)p)->AddOwnSightAt(EETileLocation((long)a[0], (long)a[1]));
        break;
    case O::MpRemoveOwnSight: ((EEPlayer*)p)->RemoveOwnSightAt(EETileLocation((long)a[0], (long)a[1]));
        break;
    case O::MpTileVecClear: ((std::vector<EETileCoordinate>*)p)->clear();
        break;
    case O::MpTileVecData: return P64(((std::vector<EETileCoordinate>*)p)->empty() ? NULL : &(*(std::vector<EETileCoordinate>*)p)[0].mX);
    case O::MpTileVecSize: return (int64_t)((std::vector<EETileCoordinate>*)p)->size();
    // the screen line
    case O::MpOrthographic: return gOrthographicView;
    case O::MpDenormalizePerspective: gViewport.DenormalizePerspectivePoint(MPPT(0), f[0], MPPT(1));
        break;
    case O::MpDenormalizeOrthographic: gViewport.DenormalizeOrthographicPoint(MPPT(0), MPPT(1));
        break;
    case O::MpLineDefine: ((GE3DLine*)a[0])->Define(MPPT(1), MPPT(2));
        break;
    case O::MpLineSolveForZ: return ((GE3DLine*)a[0])->SolveForZ(f[0], *(float*)a[1], MPPT(2));
    // round 11, lane A (gamecpp map_more.rs)
    case O::MxScopeEnter: return EEAppMapScopeEnter();
    case O::MxScopeLeave: EEAppMapScopeLeave(M, a[0] != 0, (unsigned int)a[1], (const long*)a[2], (const long*)a[3]);
        break;
    case O::MxCliffCount: return EETerrainTable::GetNumCliffTerrains();
    case O::MxCliffExists: return EETerrainTable::sCliffTable[(unsigned long)a[0]] != NULL;
    case O::MxFirstCliff: return gFirstCliffTerrain;
    case O::MxCaptureSight: EEAppCaptureSight((unsigned int)a[0], (EEPlayer*)p, f[0], f[1], f[2], a[1] != 0);
        break;
    case O::MxTileOnLine: return P64(M->GetTileOnLine(*(const GE3DLine*)a[0], *(long*)a[1], *(long*)a[2], a[3] != 0));
    case O::MxLocationOnLine: return P64(M->GetLocationOnLine(*(const GE3DLine*)a[0], *(GE3DPoint*)a[1], a[2] != 0));
    case O::MxSetRtsTile: M->mTiles[a[0]] = (EEMapTile*)a[1];
        break;
    case O::MxMeshLoad: return M->mTerrainMesh.Load((unsigned long)a[0], (unsigned long)a[1], *(FSFile*)a[2]);
    case O::MxMeshSave: return M->mTerrainMesh.Save(*(FSFile*)a[0]);
    case O::MxSpaceTile: return M->mTerrainMesh.GetIsSpaceTile((long)a[0], (long)a[1]);
    case O::MxTerrainLoadInto: ((EETerrainTable*)p)->Load(((EEMap*)a[0])->mTerrainMesh);
        break;
    case O::MxPrimitive: return ee_units_save_primitive((FSFile*)p, (int32_t)a[0], (EeUnitsPlayerSaveIo*)a[1]);
    case O::MmTail: return P64(&MM->mL12174);
    case O::MmRust: return P64(MM->mRust);
    case O::MmSetRust: MM->mRust = (EeAppMiniMap*)a[0];
        break;
    case O::MmTransforms: return P64(&MM->mMapToPixel);
    case O::MmCorners: return P64(&MM->mCorner0);
    case O::MmSetPixels: MM->mPixels = (unsigned short*)a[0];
        break;
    case O::MmSetPixelsPerRow: MM->mPixelsPerRow = (long)a[0];
        break;
    case O::MmUnitLock: (long)ee_dx7sf_lock(MM->mUnitSurface->mDX7);
        break;
    case O::MmUnitUnlock: (long)ee_dx7sf_unlock(MM->mUnitSurface->mDX7);
        break;
    case O::MmUnitMemory: return P64(MM->mUnitSurface->GetMemoryAddress());
    case O::MmUnitBytesPerRow: return MM->mUnitSurface->GetBytesPerRow();
    case O::MmUnitCopyToWorld: (long)ee_dx7sf_copy_to(MM->mUnitSurface->mDX7, MM->mWorldTexture->GetSurface(), reinterpret_cast<const float*>((GERectangle*)a[0]), reinterpret_cast<const float*>((GERectangle*)a[0]), false);
        break;
    case O::MmUnitClear: MM->mUnitSurface->Clear(*(GEColor*)a[0], 1.0f);
        break;
    case O::MmTerrainEnter: MM->mTerrainCriticalSection->Enter();
        break;
    case O::MmTerrainLeave: MM->mTerrainCriticalSection->Leave();
        break;
    case O::MmTerrainLock: (long)ee_dx7sf_lock(MM->mTerrainTexture->GetSurface()->mDX7);
        break;
    case O::MmTerrainUnlock: (long)ee_dx7sf_unlock(MM->mTerrainTexture->GetSurface()->mDX7);
        break;
    case O::MmTerrainMemory: return P64(MM->mTerrainTexture->GetSurface()->GetMemoryAddress());
    case O::MmTerrainBytesPerRow: return MM->mTerrainTexture->GetSurface()->GetBytesPerRow();
    case O::MmUiUpdate: gEEGameUI.mMiniMapUpdate(MM);   // EEUIMiniMap::Update (ee/EEGameUI.h)
        break;
    case O::MmDoppUnit: return P64(((EEDoppelganger*)p)->mUnit);
    case O::MmDoppPlayer: return P64(((EEDoppelganger*)p)->GetPlayer());
    case O::MmDoppPlayerField: return P64(((EEDoppelganger*)p)->mPlayer);
    case O::MmDoppIsComplex: return ((EEDoppelganger*)p)->IsComplex();
    case O::MmDoppOnTile: return ((EEDoppelganger*)p)->GetTile() == (EETile*)a[0];
    case O::MmPackDark: return GEPackColor(kPixelFormatA4R4G4B4, EEColorTable::GetDarkColor((unsigned long)a[0]), 1.0f);
    case O::MmPackColor2: return GEPackColor(kPixelFormatA4R4G4B4, EEColorTable::GetColor2((unsigned long)a[0]), 1.0f);
    case O::MmPackShade: return GEPackColor(kPixelFormatA4R4G4B4, ((EEPlayer*)p)->mShadeColor, 1.0f);
    case O::MmPackPlayerColor: return GEPackColor(kPixelFormatA4R4G4B4, ((EEPlayer*)p)->mColor, 1.0f);
    case O::MmTileDoppCount: return ((EETile*)p)->GetNumDoppelgangers();
    case O::MmTileDopp: return P64(((EETile*)p)->mDoppelgangers[a[0]]);
    case O::MmTerrainColor: *(GEColor*)a[1] = EETerrainTable::Get((long)a[0])->mColor;
        break;
    case O::TlLoadImage: return P64(gDoppelgangerManager.Load((unsigned long)a[0], (unsigned long)a[1], *(FSFile*)a[2]));
    case O::TlImageSetTile: ((EEDoppelganger*)p)->mTile = (EETile*)a[0];
        break;
    case O::TlImageValid: return ((EEDoppelganger*)p)->GetIsValid();
    case O::TlImageTileNull: return ((EEDoppelganger*)p)->GetTile() == NULL;
    case O::TlImageSave: return ((EEDoppelganger*)p)->Save(0, 0, *(FSFile*)a[0]);
    case O::TlEraseImage: ((EETile*)p)->mDoppelgangers.erase(((EETile*)p)->mDoppelgangers.begin() + a[0]);
        break;
    case O::TlDumpImage: fprintf((FILE*)p, "Doppelganger %ld has unit id of %ld\n", (unsigned long)a[0], (unsigned long)a[1]);
        break;
    case O::TlWriteUlong: return ((FSFile*)p)->Write((unsigned long)a[0]);
    case O::TlSetIsSpace: ((EEMap*)p)->mTerrainMesh.SetIsSpace((unsigned long)a[0], (unsigned long)a[1], a[2] != 0);
        break;
    case O::TlValidPoint: return ((EEMap*)p)->mTerrainMesh.GetIsValidPoint((unsigned long)a[0], (unsigned long)a[1]);
    default: return EECore9OpB5(inOp, p, a, f);
    }
    return 0;
}
#undef P64
#undef MPPT
#undef M
#undef MM


// out of line from ee/EEMap.h (its Rust function headers stay out of it)
long EEMap::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_gamecpp_mx_load(this, &inFile, inMajorVersion, inMinorVersion); }
long EEMap::Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_gamecpp_mx_save(this, &outFile, inMajorVersion, inMinorVersion); }
// the game's teardown, then the engine's (rts map.rs: the tile table, the lock)
EEMap::~EEMap() { ee_gamecpp_map_destroy(this); ee_rts_map_destruct(this); }
bool EEMap::GetTileLocation(long inX, long inY, GE3DPoint& outLocation) { return ee_gamecpp_map_tile_location(this, inX, inY, reinterpret_cast<EeGe3DPoint*>(&outLocation)); }
EETile* EEMap::GetTileAt(const GE2DPoint& inPoint, long& outX, long& outY) { return (EETile*)ee_gamecpp_map_tile_at(this, reinterpret_cast<const EeGe2DPoint*>(&inPoint), &outX, &outY); }
EETile* EEMap::GetLocationAt(const GE2DPoint& inPoint, GE3DPoint& outLocation, bool inHitWaterSurface) { return (EETile*)ee_gamecpp_mx_location_at(this, reinterpret_cast<const EeGe2DPoint*>(&inPoint), reinterpret_cast<EeGe3DPoint*>(&outLocation), inHitWaterSurface); }
EETile* EEMap::PickScreenTile(const GE2DPoint& inPoint, long& outX, long& outY, bool inHitWaterSurface) { return (EETile*)ee_gamecpp_mx_pick_tile(this, reinterpret_cast<const EeGe2DPoint*>(&inPoint), &outX, &outY, inHitWaterSurface); }
void EEMap::GetScreenLine(const GE2DPoint& inPoint, GE3DLine& outLine) { ee_gamecpp_map_screen_line(reinterpret_cast<const EeGe2DPoint*>(&inPoint), reinterpret_cast<EeGe3DLine*>(&outLine)); }
float EEMap::GetTerrainPitch(const GETransformation& inLocation) { return ee_gamecpp_map_terrain_pitch(this, reinterpret_cast<const EeGeTransformation*>(&inLocation)); }
float EEMap::GetTerrainRoll(const GETransformation& inLocation) { return ee_gamecpp_map_terrain_roll(this, reinterpret_cast<const EeGeTransformation*>(&inLocation)); }


void EEMap::RemoveSight(EEPlayer* inPlayer, float inX, float inY, float inRadius, bool inShared) { ee_gamecpp_mx_sight(this, inPlayer, inX, inY, inRadius, inShared, false); }
void EEMap::AddSight(EEPlayer* inPlayer, float inX, float inY, float inRadius, bool inShared) { ee_gamecpp_mx_sight(this, inPlayer, inX, inY, inRadius, inShared, true); }
void EEMap::DumpOutOfSynch(FILE* inFile) { ee_gamecpp_map_dump(this, inFile); }
// ==== EEMiniMap.cpp ===============================================================================================
// C:\EEX\Empire Earth\Map\EEMiniMap.cpp (file name inferred: no __FILE__, no asserts). The game's mini map (RTTI
// EEMiniMap > RTSMiniMap, vtable 0x441d44): the class's surfaces, textures, transformations and view trapezoid. The
// cells (their sight counts, building and unit dots, the unit layer's pixels), the terrain pixels' colours and the
// redraw's walk are ee_app minimap.rs (RUST_PLAN R6 "app and world"), over the host below.
#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

extern GEViewport gViewport;                // 0x5308f0 (Empire Earth.cpp)
extern bool& gOrthographicView;              // 0x5308e2 (orthographic camera; EEGraphics)

// the terrain light gMiniMapLight (0x9297d0; EEMiniMap's ctor points it at (0, 1.5, 1), normalized): gamecpp minimap.rs

// SetMap's transformations, Refresh's view trapezoid and ProjectToGround are ee_gfx minimap.rs (RUST_PLAN R4.4; its
// constants, .rdata 0x441d38..0x441d60, are there); the GE value classes pass as their #[repr(C)] mirrors. The
// terrain colours' ambient term (gMiniMapAmbient) is ee_app minimap.rs'.
static_assert(sizeof(GE2DPoint) == sizeof(EeGe2DPoint) && sizeof(GETransformation) == sizeof(EeGeTransformation) &&
              sizeof(GEViewport) == sizeof(EeGeViewport), "GE mirrors");
static_assert(sizeof(EEMiniMapDot) == 2 * sizeof(long) && sizeof(EEMiniMapUnitDot) == 4 * sizeof(long),
              "the dots' records (ee_app minimap.rs' EeAppMiniMapDot, EeAppMiniMapUnitDot: c_long, LP64 too)");

// Creates the mini map for a screen and player, attaching the map if one is given
EEMiniMap::EEMiniMap(GEScreen* inScreen, EEMap* inMap, EEPlayer* inPlayer)
    : RTSMiniMap(inPlayer, inScreen)
{
    ee_gamecpp_minimap_construct(this, inMap);
}

// ------------------------------------------------------------------------- round 9, lane B: the mini map's bodies' C++ (their
// cases: EEMap.cpp's EECore9OpB2)

// the Rust's constants and the members it reads in place (gamecpp minimap.rs)
// (its constants are checked against the headers by gamecpp cpp_consts_tests.rs)
static_assert(offsetof(EEMiniMap, mL12178) == offsetof(EEMiniMap, mL12174) + sizeof(void*) &&
                  offsetof(EEMiniMap, mL1217C) == offsetof(EEMiniMap, mL12178) + sizeof(long) &&
                  offsetof(EEMiniMap, mL12180) == offsetof(EEMiniMap, mL1217C) + sizeof(long) &&
                  offsetof(EEMiniMap, mB12184) == offsetof(EEMiniMap, mL12180) + sizeof(long) &&
                  offsetof(EEMiniMap, mB12185) == offsetof(EEMiniMap, mB12184) + 1,
              "gamecpp minimap.rs MiniMapTail");
static_assert(offsetof(EEMiniMap, mPixelToMap) == offsetof(EEMiniMap, mMapToPixel) + sizeof(GETransformation) &&
                  offsetof(EEMiniMap, mMapToCell) == offsetof(EEMiniMap, mPixelToMap) + sizeof(GETransformation) &&
                  offsetof(EEMiniMap, mCellToMap) == offsetof(EEMiniMap, mMapToCell) + sizeof(GETransformation) &&
                  offsetof(EEMiniMap, mCorner1) == offsetof(EEMiniMap, mCorner0) + sizeof(GE2DPoint) &&
                  offsetof(EEMiniMap, mCorner2) == offsetof(EEMiniMap, mCorner1) + sizeof(GE2DPoint) &&
                  offsetof(EEMiniMap, mCorner3) == offsetof(EEMiniMap, mCorner2) + sizeof(GE2DPoint),
              "gamecpp minimap.rs: the transformations and corners in order");

// out of line from ee/EEMiniMap.h (its Rust function headers stay out of it)
void EEMiniMap::RefreshView() { if (this->mL12174) ee_gamecpp_minimap_refresh(this); }
void EEMiniMap::RedrawAll() { ee_gamecpp_minimap_redraw_all(this); }
void EEMiniMap::RedrawRect(long inLeft, long inRight, long inBottom, long inTop) { ee_gamecpp_minimap_redraw_rect(this, inLeft, inRight, inBottom, inTop); }


// ==== EETile.cpp ==================================================================================================
// C:\EEX\Empire Earth\Map\EETile.cpp (file name inferred: no __FILE__, no asserts). A map tile's game side (RTTI
// EETile > RTSTile, vtable 0x441d0c; the tile-unit list nodes EETUnitList > RTSTUnitList): 0x121191..0x121c78 (the
// node pool's `$E` chain, the class in definition order, then the template COMDATs of the pool and the node classes'
// deleting destructors; RTSMap.cpp's key chains open the next unit). Unit flags: the exe's module set.
// chain at 0x521191 (wrapper)
//   object 0x9297e0  ctor UMemoryPool<EETUnitList>::UMemoryPool 0x121734  dtor (unguarded: a plain global) 0x1211b1
// The tile-unit list nodes (provisional name).
UMemoryPool<EETUnitList> gTileUnitListPool;

// Takes a unit list node from the pool for a unit (holding a reference to it) ahead of inNext; returns the node
RTSTileUnitNode* EETile::AddUnit(EEUnit* inUnit, RTSTileUnitNode* inNext)
{
    EETUnitList* theNode = gTileUnitListPool.New();
    inUnit->Reference();
    theNode->mUnit = inUnit;
    theNode->mNext = inNext;
    return theNode;
}

// Reports the tile unit list pool's usage statistics, then frees the pool
void EETile::ReleaseUnitListPool()
{
    gTileUnitListPool.DumpStats(false);
    gTileUnitListPool.Release();
}

// Releases a unit list node's unit reference and returns the node to the pool
void EETile::FreeUnitNode(RTSTileUnitNode* inNode)
{
    inNode->mUnit->Dereference();
    inNode->mUnit = NULL;
    inNode->mNext = NULL;
    gTileUnitListPool.Delete((EETUnitList*)inNode);
}

// Sizes the tile unit list pool (chunk size and chunk limit)
void EETile::SetUnitListPoolSize(unsigned long inChunkSize, unsigned long inMaxChunks)
{
    gTileUnitListPool.SetSize(inChunkSize, inMaxChunks, 1);
}

// ------------------------------------------------------------------------- round 9, lane B: the tile's bodies' C++

// (their cases: EEMap.cpp's EECore9OpB2)
// (its constants are checked against the headers by gamecpp cpp_consts_tests.rs)

// out of line from ee/EEMap.h (its Rust function headers stay out of it)
long EETile::GetChecksum(unsigned long inPlayerCount) const { return ee_gamecpp_tile_checksum(this, inPlayerCount); }
long EETile::Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile, unsigned long inPlayerCount) { return ee_gamecpp_tile_load(this, inMajorVersion, inMinorVersion, &inFile, inPlayerCount); }
void EETile::Dump(FILE* inFile, unsigned long inPlayerCount) const { ee_gamecpp_tile_dump(this, inFile, inPlayerCount); }
long EETile::Save(FSFile& outFile, unsigned long inPlayerCount) { return ee_gamecpp_tile_save(this, &outFile, inPlayerCount); }
void EETile::SetTerrainType(long inTerrainType, const EETileLocation& inLocation, EEMap* inMap) { ee_gamecpp_tile_set_terrain_type(this, inTerrainType, inLocation.mX, inLocation.mY, inMap); }


// ==== RTSMap.cpp ==================================================================================================
// C:\EEX\RTS Engine\Map\RTSMap.cpp (__FILE__ 0x4befc8). The engine-side map, folded into EEMap (scenario/RTS lane
// round 3): 0x121c78..0x1240b3 (the three "RTSMap-..." key chains, the ctor, ??_G, the dtor and the members in
// definition order, then the template COMDATs of vector<RTSMapVertexColors> and RTSTile::SetVisibility's out-of-line
// copy). The construction, teardown, Create and ApplyVertexColors are ee_game rts map.rs'.

// chain at 0x521c78 (wrapper)
//   object 0x929840  ctor __imp_??0UString@@QAE@PBD@Z  dtor __imp_??1UString@@UAE@XZ (guard 0x929838 bit 1)

// chain at 0x521cbb (wrapper)
//   object 0x929828  (guard 0x929838 bit 2)

// chain at 0x521cfe (wrapper)
//   object 0x929818  (guard 0x929838 bit 4)

// The terrain edits (Raise, its spreads and smoothing, the tiles' upkeep, GetNumRaisedCorners, IsTileFlat) are ee_ge
// map_raise.rs' over the mesh's Rust object; the map's tiles and water are asked here
namespace {
struct EEMapRaiseOps {
    static bool HasTile(void* inMap, unsigned long inX, unsigned long inY)
    {
        return static_cast<EEMap*>(inMap)->GetTile(inX, inY) != NULL;
    }
    // the tile's height, then each of its units back on the ground (UpdateTiles 0x1225fa)
    static void SettleTile(void* inMap, unsigned long inX, unsigned long inY, float inHeight)
    {
        EEMap* theMap = static_cast<EEMap*>(inMap);
        EEMapTile* theTile = theMap->GetTile(inX, inY);
        theTile->mHeight = inHeight;
        for (RTSTileUnitNode* theNode = theTile->mUnits; theNode != NULL; theNode = theNode->mNext)
            theMap->PlaceUnitOnGround(theNode->mUnit);
    }
    // RTSMap's pure slot +0x14 (a vertex height changed: 0x122761, 0x123389): gamecpp map_more.rs
    static void UpdateWater(void* inMap, long inX, long inY) { ee_gamecpp_mx_update_water(inMap, inX, inY); }
    static void* Tile(void* inMap, unsigned long inX, unsigned long inY) { return static_cast<EEMap*>(inMap)->GetTile(inX, inY); }
    static EeGeMapHost Of(EEMap* inMap) { return {inMap, inMap->mTerrainMesh.GetRust(), HasTile, SettleTile, UpdateWater, Tile}; }
    // the host of a call's arguments (the temporary lives to the end of the call)
    static const EeGeMapHost* Ptr(const EeGeMapHost& inHost) { return &inHost; }
};
}

// Counts the tile's corners at least 0.4 above its lowest corner (0 off the map)
long EEMap::GetNumRaisedCorners(unsigned long inX, unsigned long inY)
{
    return ee_ge_map_raised_corners(EEMapRaiseOps::Ptr(EEMapRaiseOps::Of(this)), inX, inY);
}

// Turns every explored but unseen tile back to unexplored for each player but player 0, then unregisters
// those players from the doppelganger manager (done before a scenario is saved)
void EEMap::PrepareSave()
{
    EESightScope theCapture(kSightPrepareSave, NULL);   // TSGT (TEST ONLY)
    ee_units_tile_sight_map((uint64_t)(uintptr_t)&::gWorld, (uint64_t)(uintptr_t)this, 2, 0);   // ee_units tile_sight.rs
    for (unsigned long i = 1; i < this->mU19561C; i++)
        ee_units_dm_body(EE_UNITS_DM_DO_UNREGISTER_PLAYER, ::gWorld.mPlayers[i], 0, 0, 0);
}

// Returns the tile closest to a point and stores its coordinates
EEMapTile* EEMap::GetClosestTile(GE3DPoint* inPoint, long* ioX, long* ioY)
{
    this->mTerrainMesh.GetClosestTile(*inPoint, *ioX, *ioY);
    return this->GetTile(*ioX, *ioY);
}

// Returns whether a tile's corner heights differ by at most 0.7 times the map's scale value (false off the map)
bool EEMap::IsTileFlat(unsigned long inX, unsigned long inY)
{
    return ee_ge_map_tile_flat(EEMapRaiseOps::Ptr(EEMapRaiseOps::Of(this)), this->mF1955F4, inX, inY);
}

// Returns whether the tiles a radius's diagonal away left, right, below and above a tile are all on the map
bool EEMap::IsAreaOnMap(unsigned long inX, unsigned long inY, unsigned long inRadius)
{
    return ee_ge_map_area_on_map(EEMapRaiseOps::Ptr(EEMapRaiseOps::Of(this)), inX, inY, inRadius);
}

// Returns the tile where a line meets the terrain, or the water surface if asked and it comes first, and stores its
// coordinates; NULL if nothing is hit (ee_ge map_raise.rs)
EEMapTile* EEMap::GetTileOnLine(const GE3DLine& inLine, long& outX, long& outY, bool inHitWaterSurface)
{
    return static_cast<EEMapTile*>(ee_ge_map_tile_on_line(EEMapRaiseOps::Ptr(EEMapRaiseOps::Of(this)), reinterpret_cast<const EeGe3DLine*>(&inLine), &outX,
                                                          &outY, inHitWaterSurface));
}

// Returns the tile where a line meets the terrain, or the water surface if asked and it comes first, and stores the
// hit point; NULL if nothing is hit (ee_ge map_raise.rs)
EEMapTile* EEMap::GetLocationOnLine(const GE3DLine& inLine, GE3DPoint& outLocation, bool inHitWaterSurface)
{
    return static_cast<EEMapTile*>(ee_ge_map_location_on_line(EEMapRaiseOps::Ptr(EEMapRaiseOps::Of(this)), reinterpret_cast<const EeGe3DLine*>(&inLine),
                                                              reinterpret_cast<EeGe3DPoint*>(&outLocation),
                                                              inHitWaterSurface));
}

// Raises or smooths the terrain of a rectangle, spreads its edges, recomputes normals and shorelines and
// returns the changed rectangle through the in/out bounds
void EEMap::Raise(long* ioLeft, long* ioRight, long* ioTop, long* ioBottom, float inHeight, float inSlope,
                  float inEdgeHeight, float inEdgeSlope, bool inRaise)
{
    ee_ge_map_raise_bounds(EEMapRaiseOps::Ptr(EEMapRaiseOps::Of(this)), this, ioLeft, ioRight, ioTop, ioBottom, inHeight,
                           inSlope, inEdgeHeight, inEdgeSlope, inRaise);
}

// Fogs every tile the player has seen or explored: it becomes explored but not in sight
void EEMap::FogSeen(EEPlayer* inPlayer)
{
    EESightScope theCapture(kSightFogSeen, inPlayer);   // TSGT (TEST ONLY)
    ee_units_tile_sight_map((uint64_t)(uintptr_t)&::gWorld, (uint64_t)(uintptr_t)this, 0, (uint64_t)(uintptr_t)inPlayer);
}

// Marks every unexplored tile as explored for the player (reveals the map)
void EEMap::ExploreUnseen(EEPlayer* inPlayer)
{
    EESightScope theCapture(kSightExploreUnseen, inPlayer);   // TSGT (TEST ONLY)
    ee_units_tile_sight_map((uint64_t)(uintptr_t)&::gWorld, (uint64_t)(uintptr_t)this, 1, (uint64_t)(uintptr_t)inPlayer);
}

// Rebuilds the outline runs of continent areas: every rectangle edge not covered by another area of the same
// continent, split on space maps into the runs on the continent (ee_ge map_raise.rs area_outlines)
void EEMap::BuildAreaOutlines(std::vector<U2DRectangle<long> >& inAreas, std::vector<unsigned short>& inContinents)
{
    struct Ops {
        static unsigned short Continent(void*, long inX, long inY)
        {
            EETileCoordinate theTile;
            theTile.mX = inX;
            theTile.mY = inY;
            return gContinentManager.GetContinent(theTile, kAIPathNonSpace);
        }
        static void Run(void* inMap, const long* inRun)
        {
            static_cast<EEMap*>(inMap)->mU1955DC.push_back(
                RTSMapTileRun(U2DPoint<long>(inRun[0], inRun[1]), U2DPoint<long>(inRun[2], inRun[3])));
        }
    };
    static_assert(sizeof(U2DRectangle<long>) == sizeof(EeGeAreaRect), "an area is its four longs");
    this->ClearU1955DC();
    ee_ge_map_area_outlines(this, reinterpret_cast<const EeGeAreaRect*>(inAreas.data()), inContinents.data(),
                            inAreas.size(), this->mTerrainMesh.GetIsSpaceMap(), Ops::Continent, Ops::Run);
}

// 0x52988c: the map's tile size (written by the ctor, read by EETile::Virtual14; was RTSVisibleMap.cpp's .bss)
float gMapTileSize;

// The shims rts map.rs calls (MapCpp; LLE round 8): the engine half's members
extern "C" {
EeUnitsRtsMapFields* ee_rtsmapcpp_fields(EEMap* inMap) { return inMap; }
void** ee_rtsmapcpp_lock_slot(EEMap* inMap) { return reinterpret_cast<void**>(&inMap->mCriticalSectionForColoredRectangles); }
long* ee_rtsmapcpp_l1955ec_slot(EEMap* inMap) { return &inMap->mL1955EC; }
void ee_rtsmapcpp_set_tile_size(float inSize) { gMapTileSize = inSize; }
EEMapTile*** ee_rtsmapcpp_tiles_slot(EEMap* inMap) { return &inMap->mTiles; }
EEMapTile** ee_rtsmapcpp_tiles_new(long inCount) { return new EEMapTile*[inCount]; }
void ee_rtsmapcpp_delete_tiles(EEMap* inMap) { delete[] inMap->mTiles; }
void ee_rtsmapcpp_create_flat_mesh(EEMap* inMap, long inWidth, long inHeight) { inMap->mTerrainMesh.CreateFlatMesh(inWidth, inHeight); }
size_t ee_rtsmapcpp_colors_size(EEMap* inMap) { return inMap->mVertexColors.size(); }
const RTSMapVertexColors* ee_rtsmapcpp_colors_at(EEMap* inMap, size_t inIndex) { return &inMap->mVertexColors[inIndex]; }
void ee_rtsmapcpp_colors_clear(EEMap* inMap) { inMap->mVertexColors.clear(); }
bool ee_rtsmapcpp_mesh_valid_point(EEMap* inMap, long inX, long inY) { return inMap->mTerrainMesh.GetIsValidPoint(inX, inY); }
void ee_rtsmapcpp_mesh_set_color(EEMap* inMap, long inX, long inY, unsigned char inIndex) { inMap->mTerrainMesh.SetColorFromColorTableIndex(inX, inY, inIndex); }
}

// RTSTile.cpp's (0x1245bb..0x1248f6, after RTSMiniMap.cpp; its bodies are ee_game rts tile.rs'): the node's free
// (a virtual: EETile returns it to its pool) and the unit list's members, out of line from ee/EEMap.h
extern "C" void ee_rtstcpp_free_node(RTSTile* inTile, RTSTileUnitNode* inNode) { inTile->FreeUnitNode(inNode); }
void RTSTile::RemoveAllUnits() { ee_rts_tile_remove_all_units(this); }
void RTSTile::RemoveUnit(EEUnit* inUnit) { ee_rts_tile_remove_unit(this, inUnit); }
bool RTSTile::HasUnit(EEUnit* inUnit) { return ee_rts_tile_has_unit(this, inUnit); }
