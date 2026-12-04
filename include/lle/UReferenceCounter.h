// C:\EEX\Low-Level Engine\Utilities\UReferenceCounter.h (RECONSTRUCTION; UReferenceCounter.cpp 0x8104b..0x81d93).
#ifndef LLE_UREFERENCECOUNTER_H
#define LLE_UREFERENCECOUNTER_H
#include <stdint.h>
#include "rust/base/util.h"   // ee_ref_kind, ee_ref_delete
class LLE_API UReferenceCounter {
public:
    void Reference() { this->mReferenceCount++; }
    void Dereference() { if (--this->mReferenceCount == 0) ee_ref_delete(this); }
    explicit UReferenceCounter(uintptr_t inKind) : mRefKind(inKind), mReferenceCount(1) {}
    uintptr_t mRefKind;                       // +0x00 (the original's vtable): the class's EeRefKind
    unsigned long mReferenceCount;            // proven +0x04
};
template <class T> uintptr_t URefKind(EeRefKind inKind) { return ee_ref_kind(inKind, [](void* p) { delete static_cast<T*>(p); }); }
#endif
