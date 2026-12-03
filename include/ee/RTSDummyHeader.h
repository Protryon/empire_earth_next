// C:\EEX\RTS Engine\RTS Engine\RTSDummyHeader.h (RECONSTRUCTION; file name inferred).
// A list head (the original: RTTI RTSDummyHeader<RTSUnit>, vtable 0x4421f8; RTSDummyUnit, vtable 0x4421f0; sizeof 8).
// All inline: RTSWorld's ctor 0x147dfd stores +4 = 0 and then RTSDummyUnit's vptr (the base vptr store is dead),
// its dtor 0x147eb6 re-stores the base vptr; both classes share the ??_G 0x148274 (emitted after RTSWorld's dtor,
// its first user). Member name is provisional.
#ifndef EE_RTSDUMMYHEADER_H
#define EE_RTSDUMMYHEADER_H


class EEUnit;
typedef EEUnit RTSUnit;   // ee/RTSUnit.h

// RTSDummyHeader<RTSUnit> and RTSDummyUnit folded into one struct with no vtable (scenario/RTS round 4: only the
// world's head was ever made, and nothing deleted it through the base; the head is found by its address)
struct RTSDummyUnit {
    RTSUnit* mFirst = NULL;                 // the original's +0x04 (provisional name)
};

// The tile unit chains link their dummy head through RTSUnit pointers although an RTSDummyUnit is no RTSUnit. The
// original tested a link with dynamic_cast<RTSDummyUnit*>(link): a cast between unrelated hierarchies that VC6's
// runtime resolved by finding the target type in the object's own base list. The port asked the object's own type
// (typeid) until units round 19 took the units' vtable away: the one RTSDummyUnit is the world's head
// (RTSWorld::mUnits), so the test is its address (RTSUnit.cpp). Null for a null link, as dynamic_cast.
bool RTSIsDummyHead(const void* inLink);
template <class T>
inline RTSDummyUnit* RTSDummyHead(T* inLink)
{
    return inLink != NULL && RTSIsDummyHead(inLink) ? reinterpret_cast<RTSDummyUnit*>(inLink) : NULL;
}


#endif
