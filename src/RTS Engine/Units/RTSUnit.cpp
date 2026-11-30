// C:\EEX\RTS Engine\Units\RTSUnit.cpp (__FILE__ 0x4ccf20). The engine-side unit (RTTI RTSUnit > UReferenceCounter,
// vtable 0x449b10). LLE round 8: the lists' bodies are Rust (rust/crates/ee_game/src/rts/units.rs: Reset, Initialize,
// Invalidate, FreeNode, the owner's list, the tile chain and its checks, UpdateTile, Clear); the members forward, and
// the shims below are the C++ calls those bodies make (one statement each). The bodies' history: git history before
// LLE round 8.

#include <windows.h>

#include "lle/LowLevelEngine.h"
#include "lle/GETerrainMesh.h"

#include "ee/RTSUnit.h"
#include "ee/EEMap.h"
#include "ee/EEWorld.h"
#include "ee/RTSDummyHeader.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "rust/game/rts.h"
#include "rust/sim/units.h"

// New (R5a.4): the unit registry behind EEUnitHandle (ee/EEUnitHandle.h) is Rust (ee_units): a lock-free radix
// tree over the id's bits, so any thread may resolve a handle while another thread inserts a unit or runs its
// last Dereference. Looked up only, never iterated.
RTSUnit* RTSResolveUnitID(uint32_t inUnitID) { return static_cast<RTSUnit*>(ee_rts_unit_resolve(inUnitID)); }


// A handle of a unit without an id resolves to nothing: reported once (such a holder must keep its pointer). The
// typed halves are ee/EEUnitHandle.h's casts.
uint32_t EEUnitHandleID(const RTSUnit* inUnit) { return ee_rts_unit_handle_id(inUnit); }


// Destroys the unit and its tile node (asserts it was invalidated)
RTSUnit::~RTSUnit()
{
    this->mObjectKind.mValue = 0;   // New (port): an RTSUnit again (ee/EEUnitKind.h)
    ESVERIFY_AT(this->mIsValid == false, 62);
    ee_units_store_remove_object((uint64_t)(uintptr_t)this);   // New (R5b.4, round 26): the store reads this object's records; none outlives it
    delete this->mTileNode;
}

// Whether a tile chain's link is the world's dummy head (ee/RTSDummyHeader.h)
bool RTSIsDummyHead(const void* inLink) { return inLink == static_cast<const void*>(&gWorld.mUnits); }

// The shims units.rs calls (UnitsCpp: the unit's side)
extern "C" {
RTSDummyUnit* ee_rtsucpp_dummy_head(RTSUnit* inLink) { return RTSDummyHead(inLink); }
RTSUnit** ee_rtsucpp_head_first_slot(RTSDummyUnit* inHead) { return &inHead->mFirst; }
RTSUnitLink* ee_rtsucpp_link_new() { return new RTSUnitLink; }
void ee_rtsucpp_link_delete(RTSUnitLink* inLink) { delete inLink; }
void ee_rtsucpp_store_linked(RTSUnit* inUnit) { ee_units_store_linked((uint64_t)(uintptr_t)inUnit); }
void ee_rtsucpp_store_remove(RTSUnit* inUnit) { ee_units_store_remove_object((uint64_t)(uintptr_t)inUnit); }
void ee_rtsucpp_unregister(RTSUnit* inUnit) { ee_rts_unit_registry(inUnit, inUnit, false); }
void ee_rtsucpp_register(RTSUnit* inUnit) { ee_rts_unit_registry(inUnit, inUnit, true); }
RTSTile* ee_rtsucpp_map_tile(EEMap* inMap, long inX, long inY) { return inMap->GetTile(inX, inY); }
}

// out of line from ee/RTSUnit.h (its Rust function headers stay out of it)
// the slots by kind (ee_sim units unit_calls.rs; RTSUnit's own bodies are the Rust calls the hosts make)
void RTSUnit::Invalidate() { ee_units_unit_call(EE_UNITS_VC_INVALIDATE, this, 0, 0, 0, 0); }
void RTSUnit::CopyFrom(RTSUnit* inUnit) { ee_units_unit_call(EE_UNITS_VC_COPY_FROM, this, (int64_t)(uintptr_t)inUnit, 0, 0, 0); }
void RTSUnit::SightOnHere() { ee_units_unit_call(EE_UNITS_VC_SIGHT_ON_HERE, this, 0, 0, 0, 0); }
void RTSUnit::SightOffHere() { ee_units_unit_call(EE_UNITS_VC_SIGHT_OFF_HERE, this, 0, 0, 0, 0); }
void RTSUnit::Describe(UWideString& ioString) { ee_units_unit_call(EE_UNITS_VC_DESCRIBE, this, (int64_t)(uintptr_t)&ioString, 0, 0, 0); }
void RTSUnit::DescribeLong(UWideString& ioString) { ee_units_unit_call(EE_UNITS_VC_DESCRIBE_LONG, this, (int64_t)(uintptr_t)&ioString, 0, 0, 0); }
void RTSUnit::Clear() { ee_units_unit_call(EE_UNITS_VC_CLEAR, this, 0, 0, 0, 0); }
long RTSUnit::RepairPointers(unsigned long inMajorVersion, unsigned long inMinorVersion) { return (long)ee_units_unit_call(EE_UNITS_VC_REPAIR_POINTERS, this, inMajorVersion, inMinorVersion, 0, 0); }
void RTSUnit::FreeNode() { ee_units_unit_call(EE_UNITS_VC_FREE_NODE, this, 0, 0, 0, 0); }
void RTSUnit::LastDereference() { ee_units_unit_call(EE_UNITS_VC_LAST_DEREFERENCE, this, 0, 0, 0, 0); }
RTSUnit::RTSUnit() { ee_rts_unit_construct(this); }
void RTSUnit::Initialize(long inLinked) { ee_rts_unit_initialize(this, inLinked); }
void RTSUnit::Reset() { ee_rts_unit_reset(this); }
