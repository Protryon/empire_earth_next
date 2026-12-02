// C:\EEX\Low-Level Engine\Utilities\UReferenceCounter.h (RECONSTRUCTION; UReferenceCounter.cpp 0x8104b..0x81d93).
// Split from lle/LowLevelEngine.h (which still includes it, same token order) so that an engine unit can see the
// class without the umbrella: File System.cpp is its first includer in link order. Requires LLE_API
// (lle/LowLevelEngineCore.h).
#ifndef LLE_UREFERENCECOUNTER_H
#define LLE_UREFERENCECOUNTER_H

#include <stdint.h>
#include "rust/base/util.h"   // ee_ref_kind, ee_ref_delete

// Every member is inline (UReferenceCounter.cpp, 0x1008104b.., is gone). Port (LLE/UI round 12): no vtable. The
// original's one slot, the virtual destructor, is the class's kind in the vtable's word (EeRefKind, ee_base util
// refcount.rs), and the last Dereference deletes the object by it: the C++ delete of its class, which each counted
// class's constructors register (URefKind<T>).
class LLE_API UReferenceCounter {
public:
    void Reference() { this->mReferenceCount++; }
    void Dereference() { if (--this->mReferenceCount == 0) ee_ref_delete(this); }
    unsigned long GetReferenceCount() const { return this->mReferenceCount; }
    explicit UReferenceCounter(uintptr_t inKind) : mRefKind(inKind), mReferenceCount(1) {}

    uintptr_t mRefKind;                       // +0x00 (the original's vtable): the class's EeRefKind
    unsigned long mReferenceCount;            // proven +0x04
};

// the kind word of class T: registers T's deletion for the kind (every constructor of a counted class)
template <class T> uintptr_t URefKind(EeRefKind inKind) { return ee_ref_kind(inKind, [](void* p) { delete static_cast<T*>(p); }); }

#endif
