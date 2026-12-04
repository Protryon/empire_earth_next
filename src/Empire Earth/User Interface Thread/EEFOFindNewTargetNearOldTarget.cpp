// C:\EEX\Empire Earth\User Interface Thread\EEFOFindNewTargetNearOldTarget.cpp (file name inferred: no __FILE__).
// The game's unit utilities: 0x23dd54..0x2544e9 (EEDSUIEvents.cpp follows). The range opens with a `$E` chain
// (481..483) and the out-of-line predicates its sorts expand; 0x241c2d builds an EEFOFindNewTargetNearOldTarget on
// the stack and 0x241e21 is that class's Virtual04/Virtual08; the rest are cdecl unit utilities (the original file is
// probably "EEUnitUtilities.cpp": EEUU* names, the assert "EEUUGetIsUnitClassTargetable"; the EEFO* classes are its
// local screens). 0x24f0e9..0x24f8f9 are its last functions (the EEHitPointUpgrader functor, the placement tests) and
// 0x24f932..0x2544e9 the template COMDATs its functions instantiate (rbegin/rend for 0x247bef, push_back<GE2DPoint>
// for 0x2481eb, stable_sort for 0x248709, the sorts of 0x241e49/0x246254/0x2481eb; the user templates 0x24fcd1/
// 0x2503d7 (EEUUSearchTiles), 0x250806, 0x250b99, 0x250d71 (an inline EEGetUnitsInArea), 0x25000c).
// 0x24e68f's two function-local static UWideStrings put their atexit dtors at 0x24e7c4/0x24e7cf (not a `$E` chain).
#include <windows.h>
#include <stdio.h>
#include <string.h>
#include <math.h>
#include <typeinfo>
#include <vector>
#include <map>
#include <deque>
#include <algorithm>
#include <functional>
#include <mutex>

#include "lle/LowLevelEngine.h"
#include "lle/GEViewport.h"
#include "lle/GEModel.h"
#include "lle/GETerrainMesh.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousCommunications.h"
#include "lle/U2DSparseArray.h"
#include "lle/UResourceFile.h"
#include "lle/USingleton.h"
#include "lle/GERhombus.h"
#include "lle/UIControl.h"

#include "ee/EmpireEarth.h"
#include "ee/EEPlayer.h"
#include "ee/EECombatGoals.h"
#include "ee/EEMap.h"
#include "ee/EEWorld.h"
#include "ee/EEInfluenceTable.h"
#include "ee/EEPhysics.h"
#include "ee/EECPTrace.h"
#include "ee/EEGraphicObject.h"
#include "ee/EEAIArea.h"
#include "ee/EEAIPathArea.h"
#include "ee/EEAIContinentManager.h"
#include "ee/EEUGRust.h"
#include "ee/EECalamityManager.h"
#include "ee/EECalamityClass.h"
#include "ee/EEUnitClassKinds.h"
#include "ee/EEDebugTrace.h"
#include "ee/EEGameVariant.h"
#include "ee/EEGhostUnit.h"
#include "ee/EECivilizationManager.h"
#include "ee/EEUnitSetManager.h"
#include "ee/EEDoppelgangerManager.h"
#include "ee/EEGraphicEffect.h"
#include "ee/EEMessage.h"
#include "ee/EECommunications.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEUnitUtilities.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EEMapDimensions.h"
#include "ee/EECivPowersManager.h"
#include "ee/EEAIRandom.h"
#include "ee/EEUserInterface.h"
#include "ee/EEStringIDs.h"
#include "rust/game/civilization.h"
#include "rust/game/gamecpp.h"
#include "rust/game/physics.h"
#include "rust/game/preload_media.h"
#include "rust/game/rts.h"
#include "rust/game/screens.h"
#include "rust/sim/tech.h"
#include "rust/sim/units.h"
#include "rust/game/tech_tree.h"
#include "rust/base/util.h"

extern EEToHitTable gToHitTable;           // 0x5318e8 (as EECPAttackSubGroupUnit.cpp declares it)

// (the unit's named float constants, .rdata 0x449b54..0x449bc0: the Rust bodies' (ee_units uu_world.rs, uu_body.rs))
// (0x23dd54/0x23dd6e/0x23dd82, the dynamic initializers of the sound falloff factors gF564520/gF56451C/gF564518: ee_units
// uu_world.rs sound_parameters computes them)

// the unit utilities' handles (ee_units uu.rs): an object's address (a unit's as its EEUnit*)
static uint64_t UUHandle(const void* inObject) { return (uint64_t)(uintptr_t)inObject; }
static EEUnit* UUUnit(uint64_t inUnit) { return (EEUnit*)(uintptr_t)inUnit; }
static EETile* UUTile(uint64_t inTile) { return (EETile*)(uintptr_t)inTile; }
// a float's bits and back (uu_body.rs passes floats as their bits)
template <class T> static T* UbObj(uint64_t inHandle) { return reinterpret_cast<T*>(static_cast<uintptr_t>(inHandle)); }
// a tile list from Rust: its long pairs are U2DPoint<long>s (uu_host.rs long_pairs)
static const U2DPoint<long>* UUPoints(const long (*inTiles)[2]) { return reinterpret_cast<const U2DPoint<long>*>(inTiles); }



// (the TU's own sort-and-unique keys, highest unit id first: ee_units uu.rs sort_unique_by_id_descending)

// (0x63ddc1, EEUUTileNearerToUnit, the firing ring's sort order: ee_sim combat cg_world.rs)
// (0x63de0f, EEUUPointNearerToUnit, EEFindOpenSpot's sort order: ee_units uu_spots.rs find_open_spot)

// (0x63deae, EEUUTileNearerToPoint, EEGetSortedRingTiles' sort order: ee_units uu.rs sorted_ring_tiles)

// Shows the wall ghosts for a wall line of a technology and player
void EEPreviewWall(std::vector<EETileCoordinate>& inTiles, long inTechnology, long inPlayer)
{
    ee_units_ub_body(EE_UNITS_UB_DO_PREVIEW_WALL, UUHandle(&inTiles), 0, inTechnology, inPlayer, 0);   // uu_body.rs
}

// (0x63efa1, EEGetSeabedUnder: ee_units uu_world.rs seabed_under)

// Returns the foundation model a player uses for a building class of its size
EEModel* EEGetPlayerClassGraphic(EEPlayer* inPlayer, EEUnitClass* inClass)
{
    return (EEModel*)(uintptr_t)ee_units_ub_body(EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC, UUHandle(inPlayer), UUHandle(inClass), 0, 0, 0);
}

// (EEFOFindNewTargetNearOldTarget's screen: inline in its header)

// (0x642489, EEGetUnitAngle, and the escape point's sort by it, EEUUAngleLess: ee_units uu_world.rs unit_angle)

// (The target search of 0x243d43, EEUUTargetSearch with its filter 0x24ffca and scoring 0x25000c, and the tile
// searches 0x24fcd1 / 0x2503d7, EEUUSearchTiles: ee_combat's search_target, search.rs; its constructor 0x643e0a is
// Search::new there. The world it asks is below.)

// (out of line: its callers declare it themselves)
bool EEGetBallisticPitch(EEComplexUnit* inUnit, EEUnitClassUpgrade* inStats, const GE3DPoint* inFrom, const GE3DPoint* inTo,
                float* outAngle)
{
    return ee_units_lf_ballistic_pitch(UUHandle(inUnit), UUHandle(inStats), (const float(*)[3])inFrom, (const float(*)[3])inTo, outAngle) != 0;   // uu_fill.rs
}

// (out of line: its callers declare it themselves)
void EEUpgradeHitPoints(EEUnitClassUpgrade* inUpgrade, long inType, float inFactor, EEPlayer* inPlayer)
{
    ee_units_ub_body(EE_UNITS_UB_DO_UPGRADE_HIT_POINTS, UUHandle(inUpgrade), UUHandle(inPlayer), inType, (int64_t)UFloatBits(inFactor), 0);
}

// (the target searches EESearchTarget, EESearchTargetAlongList, EEGetPursuerOf, EEFindNewTarget: ee_sim units uu_search.rs, host_fwd.rs)

// (0x250806, EEUUGetUnitsInArea, the units of an area's unit regions that a screen passes: ee_combat's units_in_area,
// called from EEFindNewTarget's body)

// Computes a sound's volume, pan and pitch as heard from the camera (silent off tiles the player sees)
// Volume, pan and pitch of a sound of inVolume at inLocation, as heard from the camera (outPitch 1; volume 0 off a
// tile the current player sees)
// (the camera's view and the arithmetic: ee_units uu_ffi.rs ee_units_uu_compute_sound, uu_world.rs sound_view and
// sound_parameters; inFalloff is unused, as in the original)
void EEComputeSoundParameters(float inVolume, const GE3DPoint& inLocation, float& outVolume, float& outPan,
                              float& outPitch, float)
{
    ee_units_uu_compute_sound(inVolume, (const float(*)[3])&inLocation.mX, &outVolume, &outPan, &outPitch);
}

// the view's reads (EE_UNITS_UU_SOUND_*): each the original forwarder's statement
static float UUSeenTile(EETile* inTile) { return inTile != NULL && inTile->IsSeenBy(::gWorld.GetCurrentPlayer()) ? 1.0f : 0.0f; }
extern "C" float ee_units_uu_host_sound_view(int32_t inWhich, const float (*inLocation)[3], float (*outValues)[4])
{
    switch (inWhich) {
    case EE_UNITS_UU_SOUND_SEEN: return UUSeenTile(::gWorld.mMap->GetTile(UMFloor((*inLocation)[0]), UMFloor((*inLocation)[1])));
    case EE_UNITS_UU_SOUND_CAMERA_POINT: ee_gamecpp_camera_point(&(*(const GE3DPoint*)*inLocation), &(*(GE3DPoint*)*outValues), &((*outValues)[3])); return 0.0f;
    case EE_UNITS_UU_SOUND_CAMERA: ::gWorld.mTransformation.GetPosition(*(GE3DPoint*)*outValues); return 0.0f;
    case EE_UNITS_UU_SOUND_Y_CLIP: return gViewport.GetYClippingPlane();
    case EE_UNITS_UU_SOUND_ZOOM: return ::gWorld.mCameraControl.GetZoom();
    }
    return 0.0f;
}

// (0x6450f1, EEClearUnderBuilding: ee_units uu_world.rs clear_under_building)

// (the EETileCoordinate twin of 0x64697b is gone: one tile type)

// Tells whether a unit can heal a target (wounded enough, not an enemy, in its heal set)
// (new: the decision is ee_combat's can_heal over a record of pure reads; the unit set is looked up only for a set
// in the manager's range, which the original indexed unchecked)
bool EECanHeal(EEUnit* inUnit, EEComplexUnit* inTarget) { return ee_units_lf_can_heal(UUHandle(inUnit), UUHandle(inTarget)) != 0; }  // uu_fill.rs

// (0x647125, EEGetEnemiesAround: ee_units uu_world.rs enemies_around)

// (0x647316, EECanReach: ee_combat's can_reach, called by leaves.rs in_contact_range)

// (the U2DPoint<long> twin of 0x648ecc is gone: one tile type)


// (the U2DPoint<long> twin of 0x64b556 is gone: one tile type)

// Tells whether a wall blocks a tile line (diagonal steps between two pieces count); reports the last free tile
// Whether a wall blocks the line from (inX1, inY1) to (inX2, inY2) (diagonal steps between two pieces count);
// outX/outY the last free tile
// The line of fire's statements (ee_sim units uu_line.rs: the walk is ee_combat's line_blocked, the shot's start
// ee_combat's weapon_height over the weapon tag point's data gathered here, CBWP and CBLB records there)
extern "C" int64_t ee_units_lf_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, float (*ioF)[4])
{
    switch (inOp) {
    case EE_UNITS_LF_MODEL: return UUHandle(UUUnit(inA)->GetModel());
    case EE_UNITS_LF_TAG_LIST: return UUHandle(UbObj<EEModel>(inA)->mTagPoints[UbObj<EEComplexUnit>(inB)->mAnimation]);
    case EE_UNITS_LF_FRAME: return (int64_t)UbObj<EEComplexUnit>(inA)->mPhysicalModel.GetFrame();
    case EE_UNITS_LF_SCALE: (*ioF)[0] = UbObj<EEComplexUnit>(inA)->mPhysicalModel.GetScale(); return 0;
    case EE_UNITS_LF_NUM_PARTS: return (int64_t)UbObj<EEModel>(inA)->GetNumParts();
    case EE_UNITS_LF_FIND_TURRET: return ee_preload_find_turret_part(UbObj<EEModel>(inA), UbObj<EETagPointList>(inB)->GetTagPoint((unsigned long)inC)->mModel, &(*UbObj<unsigned long>(inD)));
    case EE_UNITS_LF_LIST_POINT_AT: return UUHandle(*(UbObj<EETagPointList>(inA)->mPoints.begin() + inC));
    case EE_UNITS_LF_LIST_SIZE: return (int64_t)UbObj<EETagPointList>(inA)->mPoints.size();
    case EE_UNITS_LF_LIST_TAG_POINT: return UUHandle(UbObj<EETagPointList>(inA)->GetTagPoint((unsigned long)inC));
    case EE_UNITS_LF_BOX_TOP: *UbObj<GE3DPoint>(inD) = UbObj<EEModel>(inA)->mModels[UbObj<EEComplexUnit>(inB)->mAnimation]->GetBoundingBox((unsigned long)inC).GetTopRightBack(); return 0;
    case EE_UNITS_LF_POINT_LOCAL: *UbObj<GE3DPoint>(inD) = UbObj<EETagPoint>(inA)->mModel->GetTagPoint(UbObj<EETagPoint>(inA)->mIndex, (unsigned long)inC); return 0;
    case EE_UNITS_LF_POINT_MODEL: return UUHandle(UbObj<EETagPoint>(inA)->mModel);
    case EE_UNITS_LF_INTERNAL_TRANSFORM: memcpy(UbObj<float>(inD), UbObj<GEModel>(inA)->GetInternalTransform((unsigned long)inC).mMatrix, 16 * sizeof(float)); return 0;
    case EE_UNITS_LF_PARENT: return UUHandle(UbObj<GEModel>(inA)->GetParentModel());
    // uu_fill.rs's
    case EE_UNITS_LF_SET_COUNT: return (int64_t)gUnitSetManager.GetSize();
    case EE_UNITS_LF_SET_CONTAINS: return gUnitSetManager.Contains(UbObj<EEComplexUnit>(inA)->mUnitClass->mUnitType, (unsigned long)inC);
    case EE_UNITS_LF_SOUND_FRAME0: return (int64_t)UUUnit(inA)->GetModel()->mSound1Frames[0];
    case EE_UNITS_LF_TAG_POINT_COUNT: return (int64_t)UbObj<EETagPointList>(inA)->GetNumTagPoints();
    }
    return 0;
}

// Converts a unit to another player: a converted priest may hand over a civ power or upgrade, the class
// follows the new owner, the new unit keeps hit points, actions and groups
// inUnit converted to player inPlayer (the priests, the scenario effect): a converted priest or prophet may hand over
// a civilization power (or a random upgrade) the new owner lacks; the class follows the new owner's powers; the new
// unit takes over its hit point share, actions and groups; inArg3 counts it in the statistics
EEComplexUnit* EEConvertUnit(EEComplexUnit* inUnit, long inPlayer, bool inIsConversion)
{
    return static_cast<EEComplexUnit*>(UUUnit(ee_units_ub_body(EE_UNITS_UB_DO_CONVERT_UNIT, UUHandle(inUnit), 0, inPlayer, inIsConversion, 0)));
}

// ---- 0x24f0e9..0x24f932: the rest of this TU's own functions (the unit map's "EEHitPointUpgrader.cpp" slice; the
// template COMDATs that follow, 0x24f932..0x2544e9, are instantiated by this file's functions, so the TU goes on) ----

// (EEHitPointUpgrader, the functor that rescaled the hit points of every unit of a type by a ratio (vtable 0x449bd8):
// Rust's walk, ee_sim units uu_body.rs upgrade_hit_points and hit_point_apply; units round 11)

// Tells whether a unit type can be placed at a location (the editor's own test in free camera mode)
bool EECanPlace(EEPlayer* inPlayer, long inType, GE3DPoint* inLocation, long inX, long inY, bool inSkipPlayerChecks, long inIgnoreOwner)
{
    return ee_units_uu_can_place_at(gFreeCamera, UUHandle(inPlayer), inType, (const float(*)[3])&inLocation->mX, inX, inY, inSkipPlayerChecks,
                                    inIgnoreOwner);   // uu_adapt.rs
}

// (0x64f6f7, EEIsEditorSpacingClear: ee_units uu_world.rs editor_spacing_clear)

// ---- the unit utilities' world (ee_units uu.rs over uu_host.rs): units, classes, players, tiles, maps and continents
// cross as their objects' addresses (a unit as its EEUnit*), the vectors as the C++ objects ----


// (the surrounding tiles: uu_host.rs over ucn_noted.rs and uc_rest.rs, into a list of these)
extern "C" void* ee_units_uu_host_tiles_new() { return new std::vector<U2DPoint<long> >; }
extern "C" void ee_units_uu_host_tiles_delete(void* inTiles) { delete static_cast<std::vector<U2DPoint<long> >*>(inTiles); }
extern "C" void* ee_units_uu_host_units_new() { return new std::vector<EEUnit*>; }
extern "C" void ee_units_uu_host_units_delete(void* inUnits) { delete static_cast<std::vector<EEUnit*>*>(inUnits); }
// a player's questions (uu_host.rs PLAYER_*; the unit set's in the player's place)
extern "C" void ee_units_uu_host_set_transformation(uint64_t inComplex, const float* inMatrix)
{
    ee_units_cu_set_transformation(static_cast<EEComplexUnit*>(UUUnit(inComplex)), &static_cast<const GETransformation&>(GETransformation((const float(*)[4])inMatrix)), true);
}

// a tile list's questions: all in one area of the kind (inWhich 0), any shore tile
extern "C" uint8_t ee_units_uu_host_tiles_test(int32_t inWhich, const long (*inTiles)[2], uint32_t inCount, int32_t inKind)
{
    return inWhich == 0 ? gContinentManager.InSameArea(std::vector<U2DPoint<long> >(UUPoints(inTiles), UUPoints(inTiles) + inCount), inKind) : gContinentManager.HasShoreTile(std::vector<U2DPoint<long> >(UUPoints(inTiles), UUPoints(inTiles) + inCount));
}

// the spot searches' questions (ee_units uu_spots.rs): where a unit dropped onto inUnit stands (0), whether a piece is
// left out (1), the path area at (inX, inY) (2), a gate's two ends (3)
extern "C" int32_t ee_units_uu_host_spot(int32_t inWhich, uint64_t inUnit, int32_t inX, int32_t inY, float* outPoint)
{
    // (the drop point, the path area and the gate's ends: ee_sim units uu_world_ops.rs over these statements)
    switch (inWhich) {
    case 6: return UUUnit(inUnit)->GetModel()->mModel != NULL;
    case 7: *(GE3DPoint*)outPoint = UUUnit(inUnit)->GetModel()->mTopPoint; return 0;
    case 8: outPoint[0] = UUUnit(inUnit)->mComplexUnit->mPhysicalModel.GetScale(); return 0;
    case 12: return ((EEAIPathArea*)(uintptr_t)inUnit)->GetID();
    case 13030: *(GE3DPoint*)outPoint = UUUnit(inUnit)->GetModel()->mModels[UUUnit(inUnit)->mComplexUnit->GetAnimation()]->GetBoundingBox(UUUnit(inUnit)->mComplexUnit->mPhysicalModel.GetFrame()).GetTopRightBack(); return 0;   // a wall's model box top at its frame (EEIsTileTopAbove's wall rise)
    }
    return 0;
}

// the vectors of tiles and units
// ---- the round-2 world (ee_units uu_world.rs over uu_host.rs): the questions and writes of the moved bodies ----

// (EEPlanWall's new piece, UUMakeWallPiece: ee_sim units uu_world_ops.rs make_wall_piece over the cases 43-56 below)

extern "C" uint64_t ee_units_uu_host_world(int32_t inWhich, uint64_t inA, uint64_t inB, uint64_t inC, int32_t inX, int32_t inY, float inF)
{
    switch (inWhich) {
    // (the build target, the idle restart, a tile's unit, the ambient clearing, the step aside, the editor's
    // transport and the wall piece: ee_sim units uu_world_ops.rs over the cases from 20)
    case 14: {   // the deposit (inA the container, inB the unit, inC near, inX the amount, inY the carried load, inF the bonus)
        EEComplexUnit* theCarrier = static_cast<EEComplexUnit*>(UUUnit(inB));
        ee_units_uu_note_event((int32_t)inX, (int32_t)((long)inC), (int32_t)3);   // TEST ONLY (UUTL)
        ee_units_player_add_resource(static_cast<EEComplexUnit*>(UUUnit(inA))->mPlayer, theCarrier->mResourceType, inX);
        // TEST ONLY (docs/AI_RESEARCH.md §8.51, EE_AI_TRACE with EE_AI_EXP deposits): each deposit of a computer player,
        // to time a gatherer's loads (trace only: nothing here changes the game)
        if (ee_ai_trace_on()) {
            EEPlayer* theComputer = static_cast<EEComplexUnit*>(UUUnit(inA))->mPlayer;
            if (theComputer != NULL && theComputer->mKind != EeUnitsPlayerKindTag::Computer)
                theComputer = NULL;
            if (theComputer != NULL && ee_ai_experiment(theComputer->mPlayerID, "deposits")) {
                char theText[640];
                snprintf(theText, sizeof(theText), "unit=%lu cls=%ld res=%lu carried=%ld amount=%ld bonus=%.3f store=%lu t=%lu",
                    (unsigned long)theCarrier->GetUnitID(), (long)theCarrier->mUnitClass->mUnitType, theCarrier->mResourceType, (long)inY,
                    (long)inX, (double)inF, (unsigned long)static_cast<EEComplexUnit*>(UUUnit(inA))->GetUnitID(), (unsigned long)gPhysics->mGameTime);
                ee_ai_trace_out(theComputer, "deposit", theText);   // ee_ai trace_line.rs
            }
        }
        return 0;
    }
    case 25: UUTile(inA)->mUnits = UUTile(inA)->AddUnit(UUUnit(inB), UUTile(inA)->mUnits); return 0;
    case 35: return (uint64_t)(int64_t)gUIManager->GetScenarioEditorForm()->GetUnitUnderMouse();
    case 59: return UUHandle(gContinentManager.GetPathAreaAt(U2DPoint<long>(inX, inY)));
    }
    return 0;
}

// (a tile vector's reads: uu_host.rs tiles_of, in place)
extern "C" void ee_units_uu_host_tiles_set(void* outTiles, const long (*inTiles)[2], uint32_t inCount)
{
    static_cast<std::vector<U2DPoint<long> >*>(outTiles)->assign(UUPoints(inTiles), UUPoints(inTiles) + inCount);
}
extern "C" uint32_t ee_units_uu_host_units_len(const void* inUnits) { return (uint32_t)((const std::vector<EEUnit*>*)inUnits)->size(); }
// (a handle is its unit's address: the vector's pointers are the handles' words)
static_assert(sizeof(EEUnit*) == sizeof(uint64_t), "a unit handle is its pointer");
extern "C" void ee_units_uu_host_units_get(const void* inUnits, uint64_t* outUnits)
{
    std::transform(((const std::vector<EEUnit*>*)inUnits)->begin(), ((const std::vector<EEUnit*>*)inUnits)->end(), outUnits, UUHandle);
}
extern "C" void ee_units_uu_host_units_set(void* outUnits, const uint64_t* inUnits, uint32_t inCount)
{
    ((std::vector<EEUnit*>*)outUnits)->assign(reinterpret_cast<EEUnit* const*>(inUnits), reinterpret_cast<EEUnit* const*>(inUnits) + inCount);
}

// ---- the C++ of the unit utilities' Rust bodies (ee_units uu_body.rs; EE_UNITS_UB_*): one statement of the
// original bodies each, in their order; inA, inB objects (a unit as its EEUnit*), inC, inD, inE values, ioF floats

static_assert(sizeof(GE3DPoint) == 3 * sizeof(float), "a GE3DPoint is three floats");
static_assert(sizeof(GEVector) == 3 * sizeof(float), "a GEVector is three floats");

// the bodies' scratch: EEConvertUnit's strings, upgrade list and cost; EEFn24E68F's attribute, strings and string id;
// the unit and tile lists; EEPreviewWall's corners; the helicopter priest's direction; EEUpdateUnitTile's waypoint
// point; EEFindTargetNear's area; EEUpgradeHitPoints' functor
struct EEUbStrings {
    UWideString mFormat;
    UWideString mMessage;
    UWideString mName;
};
static EEUbStrings sUbStrings;
static std::vector<EECivUpgrade> sUbUpgrades;
static unsigned long sUbCost;
static unsigned long sUbAttribute[2];
static long sUbStringID;
static UWideString sUbCategoryString;
static UWideString sUbAttributeString;
static std::vector<EEUnit*> sUbUnits;
static std::vector<U2DPoint<long> > sUbTiles;
static std::vector<long> sUbCorners;
static U2DRectangle<long> sUbArea;

extern "C" int64_t ee_units_ub_host(int32_t inOp, uint64_t inA, uint64_t inB, int64_t inC, int64_t inD, int64_t inE, float (*ioF)[4])
{
    switch (inOp) {
    // EEConvertUnit's
    case EE_UNITS_UB_STRINGS_RESET: sUbStrings = EEUbStrings(); return 0;
    case EE_UNITS_UB_POWER_NAME: gResource->GetString((long)(unsigned long)inC + IDS_CIV_POWER_BASE, sUbStrings.mName); return 0;
    case EE_UNITS_UB_UPGRADES_COPY: sUbUpgrades.assign(UUUnit(inA)->GetPlayer()->mCivilization.mPurchasedUpgrades.mItems, UUUnit(inA)->GetPlayer()->mCivilization.mPurchasedUpgrades.mItems + UUUnit(inA)->GetPlayer()->mCivilization.mPurchasedUpgrades.mCount); return 0;
    case EE_UNITS_UB_UPGRADES_SHUFFLE: EEAIRandomShuffle(sUbUpgrades.begin(), sUbUpgrades.end()); return 0;
    case EE_UNITS_UB_UPGRADES_COUNT: return (int64_t)sUbUpgrades.size();
    case EE_UNITS_UB_HAS_UPGRADE: return EEHasCivilizationUpgrade(&UbObj<EEPlayer>(inA)->mCivilization, (EECivUpgrade)inC);
    case EE_UNITS_UB_UPGRADE_AT: return (int64_t)sUbUpgrades[(size_t)inC];
    case EE_UNITS_UB_UPGRADE_NAME: return EEFn24E68F((EECivUpgrade)inC, sUbStrings.mName);
    case EE_UNITS_UB_AVAILABLE_POINTS: return UbObj<EEPlayer>(inA)->mCivilization.GetAvailablePoints();
    case EE_UNITS_UB_CAN_AFFORD: return ee_gamecpp_civ_can_afford(&UbObj<EEPlayer>(inA)->mCivilization, (EECivUpgrade)inC, &sUbCost);
    case EE_UNITS_UB_SET_POINTS_AND_MAX: UbObj<EEPlayer>(inA)->mCivilization.SetPointsAndMax(UbObj<EEPlayer>(inA)->mCivilization.GetMaxPoints() + sUbCost); return 0;
    case EE_UNITS_UB_BUY: ee_gamecpp_civ_buy(&UbObj<EEPlayer>(inA)->mCivilization, (EECivUpgrade)inC, UbObj<EEPlayer>(inA)->GetPlayerID(), true); return 0;
    case EE_UNITS_UB_SET_POINTS: UbObj<EEPlayer>(inA)->mCivilization.SetPoints((long)inC); return 0;
    case EE_UNITS_UB_ADAPTATION_FORMAT: gResource->GetString(IDS_ACQUIRED_THROUGH_ADAPTATION, sUbStrings.mFormat); return 0;
    case EE_UNITS_UB_ADAPTATION_MESSAGE: sprintf(sUbStrings.mMessage, sUbStrings.mFormat, (const char*)sUbStrings.mName); return 0;
    case EE_UNITS_UB_ADAPTATION_CHAT: gUserInterface->AddChatLogEntry(UUUnit(inA)->GetPlayer()->mColor, UUUnit(inA)->GetPlayer()->mName, sUbStrings.mMessage, gWorldTable.GetLongValue(kWorldChatLogDisplayTime) * 2, 0); return 0;
    case EE_UNITS_UB_SET_CLASS_MEDIA: UbObj<EEPlayer>(inA)->SetUnitClassMedia(UUUnit(inB)->GetUnitClass()->mUnitType, 0x7f); return 0;
    case EE_UNITS_UB_UNLOAD_CLASS_MEDIA: UbObj<EEPlayer>(inA)->UnloadUnitClassMedia(UUUnit(inB)->GetUnitClass()->mUnitType); return 0;
    // EEMakeUnitCopy's, EEReplaceUnit's, EEMakeBuilding's
    case EE_UNITS_UB_REPLANT_FARMS: gCommunications->ProcessLocalUserInput(EENewMRecord(kMessageReplantFarms, {UUUnit(inA)->mUnitID}), kSlotNone); return 0;
    // EEReplaceQueuedTechnology's
    case EE_UNITS_UB_UNITS_OF_TYPE: return ee_units_uu_player_units_of_type((long)inC, UbObj<EEPlayer>(inA)->GetPlayerID(), &sUbUnits);
    case EE_UNITS_UB_LIST_UNIT: return UUHandle(sUbUnits[(size_t)inC]);
    // EEWorkFarm's, EERetargetAttack's, EEFindNewTargetNearOld's
    case EE_UNITS_UB_NO_TARGET_TRACE: EEDebugTrace(">>> SHAWN %d could not find a target.\n", UbObj<EEComplexUnit>(inA)->GetUnitClass()->GetName()); return 0;
    // EEUpdateUnitTile's
    case EE_UNITS_UB_SET_LOCATION: UbObj<EEComplexUnit>(inA)->mPhysicalModel.SetLocation(*UbObj<GETransformation>(inB)); return 0;
    // EEGetWaitingGatherer's
    case EE_UNITS_UB_UNIT_TILES: ee_units_uu_unit_tiles(1, inA, &sUbTiles); return 0;
    case EE_UNITS_UB_UNITS_ON_TILES: ee_units_uu_units_on(0, &sUbTiles, &sUbUnits); return 0;
    case EE_UNITS_UB_LIST_SIZE: return (int64_t)sUbUnits.size();
    case EE_UNITS_UB_LISTS_CLEAR: return (sUbUnits.clear(), sUbTiles.clear(), 0);
    // EEFindTargetNear's, EEFindNearbyTarget's, EECanBallisticHit's, EECanPriestConvert's
    case EE_UNITS_UB_AREA_TOP: sUbArea.mTop = (long)inC; return 0;
    case EE_UNITS_UB_AREA_BOTTOM: sUbArea.mBottom = (long)inC; return 0;
    case EE_UNITS_UB_AREA_LEFT: sUbArea.mLeft = (long)inC; return 0;
    case EE_UNITS_UB_AREA_RIGHT: sUbArea.mRight = (long)inC; return 0;
    case EE_UNITS_UB_SUM_OTHERS_INFLUENCE: return ::gWorld.mInfluenceTable->SumOthersValueOnTiles((unsigned long)inC, sUbArea);
    case EE_UNITS_UB_SEARCH_TARGET: return UUHandle(EESearchTarget(UbObj<EEComplexUnit>(inA), &sUbArea, (long)inC, (long)inD, UBitsFloat(inE)));
    case EE_UNITS_UB_FIND_DROP_LOCATION: return UUHandle(EECombatFindDropLocation(UbObj<EEComplexUnit>(inA), UUUnit(inB), *UbObj<GE3DPoint>((uint64_t)inC)));
    // EEPreviewWall's
    case EE_UNITS_UB_BUILD_WALL_GHOSTS: EEBuildWallGhosts(*UbObj<std::vector<EETileCoordinate> >(inA), sUbCorners, (long)inC, UbObj<EEPlayer>(inB), 0.0f); return 0;
    case EE_UNITS_UB_CORNERS_CLEAR: sUbCorners.clear(); return 0;
    // EEHasCivilizationUpgrade's, EEFn24E68F's
    case EE_UNITS_UB_SPLIT_ATTRIBUTE: ee_screens_civm_split((EECivUpgrade)inC, &sUbAttribute[0], &sUbAttribute[1]); return 0;
    case EE_UNITS_UB_LOOKUP_LEVEL: gCivilizationManager.LookupLevel((EECivUpgrade)inC, &(*ioF)[0], &(*ioF)[1]); return 0;
    case EE_UNITS_UB_CATEGORY_NAME_ID: return ee_screens_civm_category_name_id((uint32_t)(sUbAttribute[0]), &sUbStringID);
    case EE_UNITS_UB_CATEGORY_STRING: return gResource->GetString(sUbStringID, sUbCategoryString);
    case EE_UNITS_UB_LEVEL_NAME_ID: sUbStringID = (long)ee_tech_civ_level_name_id((uint32_t)(sUbAttribute[1])); return 0;
    case EE_UNITS_UB_ATTRIBUTE_STRING: return gResource->GetString(sUbStringID, sUbAttributeString);
    case EE_UNITS_UB_IS_POWER_LEVEL: return ee_tech_civ_is_power_level((uint32_t)(sUbAttribute[1]));
    case EE_UNITS_UB_LEVEL_TEXT:
        sprintf(*UbObj<UWideString>(inA), "%s: %s %ld%%", (const char*)sUbCategoryString, (const char*)sUbAttributeString, (long)inC);
        return 0;
    case EE_UNITS_UB_POWER_TEXT: sprintf(*UbObj<UWideString>(inA), "%s", (const char*)sUbAttributeString); return 0;
    }
    return 0;
}
