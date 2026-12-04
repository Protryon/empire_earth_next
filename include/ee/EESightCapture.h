// EESightCapture.h
#ifndef EE_EESIGHTCAPTURE_H
#define EE_EESIGHTCAPTURE_H
class EEPlayer;
class EETile;

#include "rust/game/sight_capture.h"   // ee_app_sight_* (ee_game sight_capture.rs)

enum {
    kSightTileAdd = 1,          // EETile::AddSight(player)
    kSightTileRemove,           // EETile::RemoveSight(player)
    kSightTileSet,              // EETile::SetVisibility(value, player)
    kSightPlayerAddShared,      // EEPlayer::AddSharedSight(tile, x, y)
    kSightPlayerRemoveShared,   // EEPlayer::RemoveSharedSight(tile)
    kSightPlayerAddOwn,         // EEPlayer::AddOwnSight(tile, x, y)
    kSightPlayerRemoveOwn,      // EEPlayer::RemoveOwnSight(tile)
    kSightMapAdd,               // EEMap::AddSight(player, x, y, radius, shared)
    kSightMapRemove,            // EEMap::RemoveSight(player, x, y, radius, shared)
    kSightCircleAdd,            // EEAddSightCircle(x, y, radius, player)
    kSightCircleRemove,         // EERemoveSightCircle(x, y, radius, player)
    kSightRingAdd,              // EEAddSightRingStep(old x, old y, new x, new y, radius, player)
    kSightRingRemove,           // EERemoveSightRingStep(old x, old y, new x, new y, radius, player)
    kSightCircleMove,           // EEMoveSightCircle(old x, old y, new x, new y, radius, player)
    kSightFogSeen,              // RTSMap::FogSeen(player): the whole map
    kSightExploreUnseen,        // RTSMap::ExploreUnseen(player): the whole map
    kSightPrepareSave,          // EEMap::PrepareSave(): the whole map
    kSightRevealMap,            // EEWorld's reveal of the map at a game's start: the whole map
    kSightSnapshot,             // EE-SIM's tick hook every game minute: the whole map (no call)
};

class EESightScope {
public:
    EESightScope(unsigned int inKind, EEPlayer* inPlayer, const EETile* inTile, long inX = -1, long inY = -1,
                 unsigned long inValue = 0)
        { ee_app_sight_open_tile(inKind, inPlayer, inTile, inX, inY, inValue); }
    EESightScope(unsigned int inKind, EEPlayer* inPlayer, float inX0, float inY0, float inX1, float inY1,
                 float inRadius, unsigned long inValue = 0)
        { ee_app_sight_open_circle(inKind, inPlayer, inX0, inY0, inX1, inY1, inRadius, inValue); }
    EESightScope(unsigned int inKind, EEPlayer* inPlayer) { ee_app_sight_open_whole(inKind, inPlayer); }
    ~EESightScope() { ee_app_sight_close(); }
    EESightScope(const EESightScope&) = delete;
};
#endif
