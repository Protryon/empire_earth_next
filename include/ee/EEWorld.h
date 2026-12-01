// C:\EEX\Empire Earth\Empire Earth\EEWorld.h (RECONSTRUCTION; file name inferred). The game world (RTTI EEWorld >
// RTSWorld; vtables 0x441fec / 0x4421bc; ctor 0x137ba3, dtor 0x137e48). The original's pair (only EEWorld was ever
// created; RTSWorld.cpp, __FILE__ 0x4c1304: ctor 0x147dfd, dtor 0x147eb6, slots 0x147e9a..0x148202) is one class
// with no virtuals (scenario/RTS lane round 3): RTSWorld's bodies are Rust (ee_game rts world.rs: the construction,
// the teardown, the population split, Clear, Reset, the checksum, the lookups, the placement queue, the player
// slots), EEWorld's mostly too (ee_game gamecpp world.rs). sizeof 0xba8 (the ctor's last store is +0xba4; another
// global starts at 0x5318e8). The global instance is `gWorld` (0x530d40; named by the calamity asserts,
// "::gWorld.GetContagionManager()"), so its members show up in code as absolute addresses (0x530db4 = mPlayers,
// 0x530dfc = mMap, 0x5318c4 = mCurrentPlayer).
// Layout (no gaps) from the ctor/dtor (member ctors and dtors in order), the setters
// 0x13a219..0x13c201 (each deletes the old object through its vtable) and EEPWorldHelper (0x14c1e2 copies the saved
// fields; its keys name them: "EEWorldHelper-TheTimeOfDay" etc.). Names are provisional unless an assert or a key names
// them; the element types of the two maps and the three deques are not decoded (inferred, POD by their dtors).
// Requires lle/LowLevelEngine.h (GETransformation, GE3DLine, TSReadWriteLock), <vector>.
#ifndef EE_EEWORLD_H
#define EE_EEWORLD_H
#include <vector>
#include "ee/RTSDummyHeader.h"
#include "rust/sim/records.h"

class ESChecksum;
class EEUnit;
typedef EEUnit RTSUnit;   // ee/RTSUnit.h
class TSReadWriteLock;

class EEGhostUnit;
class EEComplexUnit;

#include <deque>
#include <map>
#include <vector>
#include "ee/EEDbList.h"               // gGameVariants
#include "ee/EECameraControl.h"        // held by value (+0x9d0)
#include "ee/EEGameOptions.h"          // held by value (+0x110, +0x51c)
#include "ee/EEVoting.h"               // held by value (+0xb5c)

class EEContagionManager;
class EEEffectManager;
class EEEnvironmentManager;
class EEGameState;
class EEInfluenceTable;
class EEMap;
class EEPlayer;
class EEScenarioManager;
class EEUnit;
class FSPersistent;
class TSCriticalSection;

class EEGameVariant;
extern EEDbList<EEGameVariant, EeDataList::GameVariants> gGameVariants;   // 0x4e7f78 (declared in ee/EEGameVariant.h)

// The plain members are two Rust records (ee_sim records.rs), the bases: C++ reads them by name, Rust typed (the world
// layout's rts_world_fields and world_fields offsets):
// - EeRtsWorldFields: RTSWorld's (mPlayers .. mPlayerPopulationLimit, the camera's mTransformation and mLine);
// - EeWorldFields: EEWorld's (mGhostUnitsLock .. mUsingCarbon but the voting, then the six GE values ..
//   mWindDirection).
class EEWorld : public EeRtsWorldFields, public EeWorldFields {
public:
    EEWorld();
    ~EEWorld();                             // (??_G 0x137e2c; dtor 0x137e48)
    // RTSWorld +0x04 0x147eee (the per-player limit mPlayerPopulationLimit)
    void UpdatePlayerPopulationLimit(bool inRecount);
    // 0x138551 (RTSWorld's 0x147f71 deletes the players and the map)
    void Clear();
    void GetChecksum(ESChecksum& ioChecksum);   // 0x1394e7 (RTSWorld's 0x147faf: "RTSWorld", mNumPlayers)
    // 0x13bba0 (RTSWorld's 0x1480d1)
    void Reset();
    void ResortUnit(RTSUnit* inUnit);       // 0x13c105 (re-sorts the unit's complex unit in its column list; EEUnit::MoveTo)
    void SetCameraTransformation(const GETransformation& inTransformation);  // 0x13c1d5 (RTSWorld's 0x14810b: mTransformation, mLine)
    // 0x13c260 (RTSWorld's 0x1481ee, then UpdatePlayerPopulationLimit(true))
    void SetNumPlayers(unsigned long inNumPlayers);
    // 0x13c21e (RTSWorld's 0x148202: mPopulationLimit = inLimit)
    void SetPopulationLimit(unsigned long inLimit);
    // 0x13c445
    void PlaceQueuedUnits();
    void GameSpeedChanged();                // 0x13cdb9
    // RTSWorld's non-virtual members (provisional names unless stated)
    unsigned long GetNumPlayers() const { return this->mNumPlayers; }  // (the diplomacy form reads it through a temporary, EEUIEDSOpen 0x1d4165)
    EEPlayer* GetPlayer(unsigned long inIndex) const { return this->mPlayers[inIndex]; }  // (likewise)
    // 0x148072 (no arguments; EESELoadThread Handle403 under the write lock; provisional name)
    void FlushQueuedPlacements();
    // 0x1480ad: references the unit, push_back into the placement queue
    void AddUnitEntry(RTSUnit* inUnit, RTSUnit* inInsertAfter);
    // 0x1481c9: deletes the old player unless it is the same
    void SetPlayer(long inIndex, EEPlayer* inPlayer);
    // inline (its refused copy, COMDAT 0x11428f `mov eax, [ecx+0xbc]`, closes EEROTerrain.cpp: the coloured
    // rectangles' erase; provisional name)
    EEMap* GetMap() { return this->mMap; }
    // inline: EEPWorldHelper's world ctor copies it through the FPU (fld/fstp)
    float GetGameSpeed() const { return this->mGameSpeed; }
    float GetCameraPitch() const { return this->mCameraPitch; }  // inline (with GetCameraYaw) (provisional name)
    // RTSWorld +0x04 the placement queue (std::vector<RTSWorldUnitEntry>, 8-byte unit/insert-after pairs): Rust's
    // (ee_game rts world.rs QUEUED)
    RTSDummyUnit mUnits;                    // RTSWorld +0x14 (provisional name)
    // RTSWorld +0x1c mTransformation, +0x5c mLine (the camera): the record's (EeRtsWorldFields)

    // 0x139528: mCalamityHelper's +0xc (out of line)
    EEContagionManager* GetContagionManager();
    // 0x139589: a test of map tile (inX, inY) (the teleport calamity refuses a location where it holds)
    // (provisional name)
    bool IsTileBlocked(unsigned long inX, unsigned long inY);
    // 0x138fe5 / 0x1396f3: inUnit leaves / joins a world list (EEComplexUnit::SetGatheredResource's mShadowScale)
    // (provisional name)
    void ReleaseResourceUser(EEUnit* inUnit);
    void AddResourceUser(EEUnit* inUnit);
    // 0x1395cf: inPoint (a screen location) as a GE3DPoint for the camera transformation (EEACalamity; provisional
    // name)
    void ScreenToWorld(const GE2DPoint& inPoint, GE3DPoint& outPoint);
    EEUnit* GetUnit(unsigned long inUnitID);    // 0x14804f (RTSWorld's): by id (its top byte is the player); 0 if none
    // 0x139670: the player whose +0x464 is inSlot, 0 if none
    EEPlayer* GetPlayerBySlot(unsigned char inSlot);
    // inline: the chat log evaluates it before the entry it is compared with (0x1d3608)
    EEPlayer* GetCurrentPlayer() { return this->mPlayers[this->mCurrentPlayer]; }
    // 0x1391f2 (EEMResign: (0, player id); bool: the callee's `cmp byte`; provisional name)
    void RemovePlayerFromGame(bool inHasWon, unsigned long inPlayerID);   // out of line: the test profile's harness hook
    // 0x1384dd (EEMSetDiplomaticStance; provisional name)
    void SetDiplomaticStance(unsigned long inPlayerID, long inOther, long inStance);
    // 0x13a7e8 (pauses a single-player game; 2: already paused; provisional name)
    long PauseGame();
    // 0x13bc4a (EEServer::ExecuteRemovePlayer: a player left; provisional name)
    void RemoveDisconnectedPlayer(unsigned long inPlayer);
    // inline: EEMGameSpeed::Execute (0xbefb9) stores the speed and calls slot +0x2c through the vtable (provisional
    // name)
    void SetGameSpeed(float inSpeed) { this->mGameSpeed = inSpeed; this->GameSpeedChanged(); }
    // inline: EEPWorldHelper's world ctor copies it through the FPU (fld/fstp)
    float GetTimeOfDay() const { return this->mTimeOfDay; }
    // inline: its COMDAT 0x1cedbe follows its first user EETechTreeEpoch::GetCost (the vector's operator[]
    // expanded) (provisional name)
    EEGameVariant* GetGameVariant() { return gGameVariants[this->mGameOptions.mVariant]; }
    // 0x13c964 (returns 0)
    long UnpauseGame();
    // 0x139749 (EEDataPreLoading::LoadGame; provisional name)
    void StartGame(EEGameState* inState, bool inLocked);
    // 0x13b8e8 (EEUnit::SetHitPoints: a dead unit of a +0x312 class) (provisional name)
    void ActivateUnit(EEComplexUnit* inUnit);
    // 0x13b965 (EEUnit::Remove) (provisional name)
    void DeactivateUnit(EEComplexUnit* inUnit);
    // 0x139532 (EEUGBuildRepair::FindNextWork: below 1, a gather goal) (provisional name)
    unsigned long GetResourceUsers(EEUnit* inUnit);
    void SetScenarioManager(EEScenarioManager* inManager);       // 0x13a237 (+0xb24; 0x1a594e: a new 0x23c-byte one)
    void SetEnvironmentManager(EEEnvironmentManager* inManager); // 0x13c1e3 (+0xb28; 0x1a596d: a new 0x5c-byte one)
    void CreateInfluenceTable(EEMap* inMap);    // 0x13a255: SetInfluenceTable(new EEInfluenceTable(inMap, mNumPlayers))
    // EEWorld.cpp's other members (provisional names)
    void ApplyShareBonus();                 // 0x138304 (the +0xb20 population bonus of the players)
    void SetMap(EEMap* inMap);              // 0x13a1fb (deletes the old map through its vtable)
    void CreateMiniMap(EEGameState* inState);
    void RecordStatistics();                // 0x13a845 (the end-of-game scores into mStatistics)
    void RemoveShareBonus();

    // +0x0d8 the statistics history (the end-of-game records): Rust's (ee_game gamecpp stats_history.rs)
    EEGameOptions& GetGameOptions() { return this->mGameOptions; }
    // inline (the lobby reaches gGameOptions 0x53125c through it: GetPlayer(i - k) folds into `lea [eax + base -
    // k*0x38]` only with this from an accessor) (provisional name)
    EEGameOptions& GetLobbyOptions() { return this->mLobbyOptions; }  // (MGOE OpenOptionsScreen's inline budget)
    EEGameOptions mGameOptions;             // +0x110 (0x530e50; provisional name; 0x1397d7 copies 0x52f680 into it)
    EEGameOptions mLobbyOptions;            // +0x51c (0x53125c: what include/ee/EEGameOptions.h calls gGameOptions)
    // +0x928 .. +0x9a3 (mU928, mU934, mU940, mMoonDirection, mSunDirection, mWindDirection): the record's (EeWorldFields)
    // +0x9a4 the resource users (a std::map by unit handle: ReleaseResourceUser/GetResourceUsers/AddResourceUser):
    // Rust's (ee_game gamecpp world.rs RESOURCE_USERS)
    // +0x9b0 the teams ("TheTeams", std::vector<EETeam>): Rust's (ee_sim app teams_ffi.rs)
    // +0x9c0 the ghost units (std::vector<EEGhostUnit*>): Rust's (ee_sim app ghosts.rs; GetGhostUnit)
    EECameraControl mCameraControl;         // +0x9d0 (0x531710; wheel zoom, hot-key selection)
    // +0xad0 .. +0xb17 (mActiveUnits, mUpdateUnits, mActivateQueue, mDeactivateQueue): the active unit lists are one
    // Rust object (ee_sim app active.rs; rust/sim/app.h ee_app_active_*): the stepped units' ids in their order, the
    // queues, the stepped set; the units' references stay C++ (EEWorld.cpp's EEActiveRefs)
    EEEffectManager* GetEffectManager() { return this->mEffectManager; }  // inline (callers load it before the arguments)
    EEScenarioManager* GetScenarioManager() const { return this->mScenarioManager; }
    EEVoting mVoting;                       // +0xb5c (provisional name)
};

extern EEWorld gWorld;

#endif
