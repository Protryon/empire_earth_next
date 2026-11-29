// The Database's original units as one unit (game core lane, round 19): each original unit a section under its own
// comment, in link order, with one include list.
#include <windows.h>
#include "rust/game/gamecpp.h"
#include <vector>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <utility>

#include "ee/EEAnimal.h"
#include "ee/EEMedia.h"
#include "lle/LowLevelEngine.h"
#include "lle/GEColor.h"
#include "lle/GESurface.h"
#include "ee/EETerrainColorTable.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EmpireEarth.h"

// ==== EEAnimal.cpp ================================================================================================
// C:\EEX\Empire Earth\Database\EEAnimal.cpp (name from RTTI EEAnimal; no __FILE__). 0xd490f..0xd5405: the class
// static table's init chain, ctor, ??_G, dtor, ClearSounds, Load (db\dbAnimals.dat), Unload, GetUnitClass, Find, the
// vector<EEMedia*> push_back and _Xlen COMDATs, EEMedia::Get. EEAIUnitTargetingTable.cpp ends at 0xd490f,
// EEButtonObject.cpp's chains start at 0xd5405. Unit flags: the exe's module set.
// port (game core lane, round 10): the load, the unload and the sounds' release are Rust (ee_game gamecpp
// db_media.rs); their C++ calls and members are EECore10OpB4's cases.
extern std::vector<EEUnitClass*> gUnitClassTable;   // ee/EEUnit.h
// 0x4e8448: the media table (its init chain is EEGraphicObject.cpp's, guarded: probably a class static of EEMedia;
// provisional name and form)
extern std::vector<EEMedia*> gMediaTable;

std::vector<EEAnimal*> EEAnimal::sTable;

// Returns the unit class of the animal type's unit
EEUnitClass* EEAnimal::GetUnitClass()
{
    return gUnitClassTable[this->mUnitType];
}

// Returns the animal type of a unit type (searching from the end of the table), or NULL
EEAnimal* EEAnimal::Find(long inUnitType)
{
    EEAnimal* theResult = NULL;
    for (long i = EEAnimal::sTable.size() - 1; i >= 0; i--) {
        if (EEAnimal::sTable[i] != NULL && EEAnimal::sTable[i]->mUnitType == inUnitType) {
            theResult = EEAnimal::sTable[i];
            break;
        }
    }
    return theResult;
}

// Returns the media table entry at an index, or NULL when out of range
EEMedia* EEMedia::Get(unsigned long inIndex)
{
    if (inIndex < gMediaTable.size())
        return gMediaTable[inIndex];
    return NULL;
}

// ------------------------------------------------------------------------- round 10, lane B: the animals' C++

#define P64(x) ((int64_t)(intptr_t)(x))
#define ANIMAL ((EEAnimal*)p)


// out of line from ee/EEAnimal.h (its Rust function headers stay out of it)
EEAnimal::~EEAnimal() { ee_gamecpp_db_animal_free(this, true); }
long EEAnimal::Load(FSFileSpec* inFile) { return ee_gamecpp_db_animal_load(inFile); }
void EEAnimal::Unload() { ee_gamecpp_db_animal_unload(); }
#undef P64
#undef ANIMAL

// ==== EETerrainColorTable.cpp =====================================================================================
// C:\EEX\Empire Earth\Database\EETerrainColorTable.cpp (__FILE__ 0x4bcd50). The terrain colour palette:
// 0xdae63..0xdb169 (the class static table's init chain first; EEStartingResources ends at 0xdae63, the next unit's
// chain starts at 0xdb169). Unit flags: the exe's module set. Data: the vtable 0x43f7d8, the scale 0x43f7dc.
// port (game core lane, round 10): the load and the unload are Rust (ee_game gamecpp db_media.rs); their C++ calls
// are EECore10OpB9's cases (the asserts keep this file's name and the original's lines).
std::vector<EETerrainColorTable*> EETerrainColorTable::sTable;

// ------------------------------------------------------------------------- round 10, lane B: the colours' C++

static_assert(kSurfaceSystemMemory == 4 && kPixelFormatA8R8G8B8 == 0 && kImageFilePNG == 4 &&
              sizeof(GESurfaceDescription) == 9 * sizeof(unsigned long) &&
              offsetof(GESurfaceDescription, mIs3DRenderable) == 8 * sizeof(unsigned long), "gamecpp db_media.rs");

#define P64(x) ((int64_t)(intptr_t)(x))
#define SURF ((GESurface*)p)


// out of line from ee/EETerrainColorTable.h (its Rust function headers stay out of it)
long EETerrainColorTable::Load() { return ee_gamecpp_db_colors_load(); }
void EETerrainColorTable::Unload() { ee_gamecpp_db_colors_unload(); }
#undef P64
#undef SURF

// ==== EETerrainTable.cpp ==========================================================================================
// C:\EEX\Empire Earth\Database\EETerrainTable.cpp (name from RTTI EETerrainTable; no __FILE__). 0xdb169..0xdbcc8:
// the two class static tables' init chains, the header lock's chain (Database\EEDatabase.h), the ctor, Load
// (db\dbterrain.dat), Unload, DumpAllLoadedMedia, the mesh functions 0xdb5c8..0xdba99, EECliffTerrainTable (ctor,
// Load, Unload), Get, the ??_Gs and the dtor. EETerrainColorTable.cpp ends at 0xdb169, EETerrainTypeTable.cpp's
// chain starts at 0xdbcc8. Unit flags: the exe's module set.
// port (game core lane, round 10): the tables' bodies are Rust (ee_game gamecpp db_media.rs: the loads, the textures'
// use count, the previews); the functions below forward, their C++ calls and members are EECore10OpB2's cases.
std::vector<EETerrainTable*> EETerrainTable::sTable;
std::vector<EECliffTerrainTable*> EETerrainTable::sCliffTable;

#include "rust/game/gamecpp.h"

// 0x4e86d0: the first loaded terrain's +0x50 (-1 until one with a name loads); 0x4e86e8: the first cliff index
// (provisional names)
extern unsigned long& gTexturePixelDepth;
// 0x5308b0: the terrain textures' mip levels to drop (LoadTexture; provisional name)
extern unsigned long& gTerrainMIPLevelsToDrop;
extern bool& gTrilinearFilter;               // 0x5308da (mip filtering on)
extern GETextureManager* gTextureManager;  // 0x531918 (ee/EmpireEarth.h)

long gDefaultTerrain;
long gFirstCliffTerrain;





// Returns the terrain at an index, or NULL when out of range or unused (negative id)
EETerrainTable* EETerrainTable::Get(long inIndex)
{
    if ((unsigned long)inIndex < EETerrainTable::sTable.size() && EETerrainTable::sTable[inIndex]->mID >= 0)
        return EETerrainTable::sTable[inIndex];
    return NULL;
}

// ------------------------------------------------------------------------- round 10, lane B: the terrain tables' C++

static_assert(kStageOpModulate == 2 && kAddressingClamp == 0 && kMipFilterNone == 0 && kMipFilterPoint == 1 &&
              kMipFilterLinear == 2, "gamecpp db_media.rs");

#define P64(x) ((int64_t)(intptr_t)(x))
#define TT ((EETerrainTable*)p)
#define CLIFF ((EECliffTerrainTable*)p)
#undef P64
#undef TT
#undef CLIFF

// ==== EETerrainTypeTable.cpp ======================================================================================
// C:\EEX\Empire Earth\Database\EETerrainTypeTable.cpp (name from RTTI EETerrainTypeTable; no __FILE__). 0xdbcc8..
// 0xdc682: the damage lookup 0xdbe44 and the damage table's readers. The table's load, the terrain types' list and the
// damage tables are header-only over ee_data and ee_combat since the game's leaves round 2 (ee/EEDatabaseTables.h).
// the lookup's classes (included after the table's init chain, as EETerrainTable.cpp does)
#include "ee/EEUnit.h"
#include "ee/EEPlayer.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EERulesWorld.h"
#include "ee/EECombatFormulas.h"
#include "rust/sim/combat.h"

// Returns the damage factor of an attack kind against a unit class (its family row), 0 when it cannot be attacked or a
// player is missing; the base table unless exactly one player (player 0 aside) is human, then a twin by difficulty
float EEToHitTable::GetAttackFactor(long inKind, EEUnitClass* inClass, unsigned long inPlayer, unsigned long inTargetPlayer)
{
    EeCombatAttackFactorIn theIn = {};
    theIn.attackable = inClass->CanBeAttacked();
    if (theIn.attackable) {
        EEPlayer* thePlayer = gWorld.mPlayers[inPlayer];
        EEPlayer* theTarget = gWorld.mPlayers[inTargetPlayer];
        theIn.players_present = thePlayer != NULL && theTarget != NULL;
        if (theIn.players_present) {
            // the scale by difficulty (gameoptions.yaml difficulties: dbworld difficulty_damage_scale F / F2 on easy
            // and hard, none on medium) when exactly one side is "human" (IsHuman, not player 0; provisional name)
            theIn.attacker_human = thePlayer->IsHuman() && inPlayer != 0;
            theIn.target_human = theTarget->IsHuman() && inTargetPlayer != 0;
            theIn.factor = EEDamageFactor(inClass->mFamily, inKind);
            const EERuleList<EEDifficultyRule>& theList = EEGetRules().mGameOptions.mDifficulties;
            unsigned long theDifficulty = gWorld.mGameOptions.mDifficulty;
            theIn.has_rule = theDifficulty < theList.size();
            if (theIn.has_rule) {
                theIn.scale_human_target = EERuleFloat(theList[theDifficulty].mScaleHumanTarget);
                theIn.scale_human_attacker = EERuleFloat(theList[theDifficulty].mScaleHumanAttacker);
            }
        }
    }
    return ee_combat_attack_factor_captured(&theIn);
}

// gDamageTable[inRow][inColumn] (ee_combat's checked accessor: 0 off the table)
float EEDamageFactor(long inRow, long inColumn)
{
    return ee_combat_damage_factor((int32_t)inRow, (int32_t)inColumn);
}
// out of line from ee/EEDatabaseTables.h (its Rust function headers stay out of it)
long EETerrainTable::Load(FSFileSpec* inFile) { return ee_gamecpp_db_terrain_load(inFile); }
void EETerrainTable::Unload() { ee_gamecpp_db_terrain_unload(); }
void EETerrainTable::Load(GETerrainMesh& ioMesh) { ee_gamecpp_db_terrain_mesh(this, &ioMesh, true); }
void EETerrainTable::Unload(GETerrainMesh& ioMesh) { ee_gamecpp_db_terrain_mesh(this, &ioMesh, false); }
long EECliffTerrainTable::Load(FSFileSpec* inFile) { return ee_gamecpp_db_cliff_load(inFile); }
long EECliffTerrainTable::Unload() { return ee_gamecpp_db_cliff_unload(); }
