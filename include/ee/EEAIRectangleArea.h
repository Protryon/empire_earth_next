// C:\EEX\Empire Earth\...\EEAIRectangleArea.h (RECONSTRUCTION; file path inferred). An AI map area
// (RTTI EEAIRectangleArea > EEAIArea @0; vtable 0x43a540, 12 slots). Only the base is declared: EECPILocation::Update 0x80a57 reads the
// EEAIArea serial of what EEAIContinentManager's lookup returns. Requires ee/EEAIArea.h, lle/U2DRectangle.h.
#ifndef EE_EEAIRECTANGLEAREA_H
#define EE_EEAIRECTANGLEAREA_H
#include "ee/EEAIArea.h"
#include "rust/sim/records.h"

// Port: the members are the Rust record EeAStarRectRecord (ee_sim::astar area_kinds.rs), the private base: +0x68 the
// rectangle, +0x78 the scenario area, +0x7c/+0x80/+0x84 the tiles by continent category (EECPCombatManager 0x47306c
// walks the rectangle when its count is positive, unless +0x88 is the continent asked for), +0x88 the continent,
// +0x8a its mRectangleAreas index (0x1f3a0)
class EEAIRectangleArea : public EEAIArea, private EeAStarRectRecord {
public:
    // a Rust object (ee_sim::astar objects.rs): made and freed there, never by a C++ constructor
    // +0x20 0x2c939 (EEAIArea's random point; when its tile is off the map, a random one of the tiles on the map):
    // ee_cp_area_random_point dispatches to it (ee_sim::cp town_game.rs; EEAIRectangleArea.cpp went in player/tech
    // round 7)
    EeAStarRectRecord* Record() { return this; }
    const EeAStarRectRecord* Record() const { return this; }

private:
    EEAIRectangleArea();
    ~EEAIRectangleArea();
};

#endif
