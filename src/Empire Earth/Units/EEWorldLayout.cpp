// EEWorldLayout.cpp: remaining C++-allocated record bases and EEComplexUnit/GEPhysicalModel/UList offsets for Rust views.
#include <windows.h>

#include "lle/LowLevelEngine.h"
#include "lle/NEMessage.h"
#include "lle/NESynchronousServer.h"

#include "ee/EEUnit.h"
#include "ee/EEServer.h"
#include "rust/base/record_head.h"
#include "rust/sim/world.h"

template <class Derived, class Base> inline uint64_t EERecordBaseOffset() {
    Derived* o = reinterpret_cast<Derived*>(static_cast<uintptr_t>(0x10000));
    return reinterpret_cast<uintptr_t>(static_cast<Base*>(o)) - 0x10000;
}
#define EE_RECORD_BASE(Class, Record) EeRecordBase{ #Class, #Record, EERecordBaseOffset<Class, Record>() }

#if defined(__clang__)
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#endif

static_assert(sizeof(bool) == 1 && sizeof(GEColor) == 3 * sizeof(float) && sizeof(U2DPoint<long>) == 2 * sizeof(long), "plain views");
static_assert(sizeof(GETransformation) >= 16 * sizeof(float) && offsetof(GETransformation, mMatrix) == 0, "GETransformation");
static_assert(sizeof(std::vector<EEComplexUnit*>) == 3 * sizeof(void*) && sizeof(EEUnitVectorItem) == sizeof(void*), "containers");

static void Fail(const char* inWhat) { fprintf(stderr, "EE-WORLD-LAYOUT: %s\n", inWhat); abort(); }

extern "C" void ee_world_layout_fill(EeWorldLayout* outLayout)
{
    if (EERecordBaseOffset<EEUnit, RTSUnit>() != 0 || EERecordBaseOffset<EEComplexUnit, RTSUnit>() != 0)
        Fail("a first base is not at offset 0");
    const EeRecordBase theBases[] = {
        EE_RECORD_BASE(EEUnit, EeUnitsRtsUnitFields),
        EE_RECORD_BASE(EEUnit, EeUnitsUnitFields),
        EE_RECORD_BASE(EEComplexUnit, EeUnitsComplexUnitFields),
        EE_RECORD_BASE(EEUnitClass, EeUnitsUnitClassFields),
        EE_RECORD_BASE(EEUnitClass, EeUnitsUnitClassLinks),
        EE_RECORD_BASE(EEServer, EeServerFields),
    };
    if (!ee_world_record_bases_check(theBases, sizeof(theBases) / sizeof(theBases[0])))
        Fail("a record base is not where its Rust head puts it (EE-RECORD-BASES above)");
    std::vector<EEComplexUnit*> theProbe(2);
    void* const* theWords = reinterpret_cast<void* const*>(&theProbe);
    if (theWords[0] != static_cast<void*>(theProbe.data()) || theWords[1] != static_cast<void*>(theProbe.data() + 2))
        Fail("a std::vector's first two words are not its begin and end");
    const GEPhysicalModel* theModel = reinterpret_cast<const GEPhysicalModel*>(static_cast<uintptr_t>(0x10000));
    uint64_t theLocation = reinterpret_cast<uintptr_t>(&theModel->GetLocation()) - 0x10000;
    const size_t theModelAt = offsetof(EEComplexUnit, mPhysicalModel);

    EeWorldLayout theLayout = {};
    theLayout.size = sizeof(EeWorldLayout);
    theLayout.complex_location = theModelAt + theLocation;
    theLayout.complex_goal_queues = offsetof(EEComplexUnit, mGoalQueues);
    theLayout.complex_waypoints = offsetof(EEComplexUnit, mWaypoints);
    theLayout.complex_contacts_head = offsetof(EEComplexUnit, mContacts) + offsetof(UList<EEComplexUnit*>, mHead);
    theLayout.complex_contacts_count = offsetof(EEComplexUnit, mContacts) + offsetof(UList<EEComplexUnit*>, mCount);
    theLayout.contact_node_data = offsetof(UListNode<EEComplexUnit*>, mData);
    theLayout.contact_node_next = offsetof(UListNode<EEComplexUnit*>, mNext);
    theLayout.complex_scale = theModelAt + GEPhysicalModel::ScaleOffset();
    theLayout.complex_frame = theModelAt + GEPhysicalModel::FrameOffset();
    *outLayout = theLayout;
}
