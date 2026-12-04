// EERecordBase.h
#ifndef EE_EERECORDBASE_H
#define EE_EERECORDBASE_H
#include <stdint.h>
#include "rust/base/record_head.h"

template <class Derived, class Base> inline uint64_t EERecordBaseOffset()
{
    Derived* theObject = reinterpret_cast<Derived*>(static_cast<uintptr_t>(0x10000));
    return reinterpret_cast<uintptr_t>(static_cast<Base*>(theObject)) - 0x10000;
}

#define EE_RECORD_BASE(Class, Record) EeRecordBase{ #Class, #Record, EERecordBaseOffset<Class, Record>() }
#endif
