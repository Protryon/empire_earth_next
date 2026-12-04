// EEUnitKind.h
#ifndef EE_EEUNITKIND_H
#define EE_EEUNITKIND_H
#include <stddef.h>
#include <stdint.h>

#include "rust/sim/records.h"   // the EE_GOAL_KIND_*, EE_CLASS_KIND_*, EE_OBJECT_KIND_* bits, EE_UNITS_BODY_*

extern "C" {
extern const uint64_t EE_UNIT_CLASS_KINDS[256];   // the unit classes of each EEUnitClass::mCategory (below 256)
extern const uint32_t EE_UNIT_OBJECT_KINDS[256];  // the unit object classes of each RTSUnit::mObjectKind
}

template <class C> inline uint64_t EEUnitClassKinds(const C* inClass) { return (unsigned long)inClass->mCategory < 256 ? EE_UNIT_CLASS_KINDS[inClass->mCategory] : 0; }

template <uint64_t B, class C> inline bool EEUnitClassIsKind(const C* inClass) { return (EEUnitClassKinds(inClass) & B) != 0; }

template <uint64_t B, class C> inline C* EEUnitClassOfKind(C* inClass) { return inClass != NULL && EEUnitClassIsKind<B>(inClass) ? inClass : NULL; }

class EEUnit;
class EEComplexUnit;

template <class T> struct EEUnitObjectKindBit;
template <> struct EEUnitObjectKindBit<EEUnit> { static const uint32_t kBit = EE_OBJECT_KIND_UNIT; };
template <> struct EEUnitObjectKindBit<EEComplexUnit> { static const uint32_t kBit = EE_OBJECT_KIND_COMPLEX_UNIT; };

template <class T, class U> inline bool EEUnitIs(const U* inUnit) { return (EE_UNIT_OBJECT_KINDS[inUnit->mObjectKind.mValue] & EEUnitObjectKindBit<T>::kBit) != 0; }

template <class T, class U> inline T* EEUnitCast(U* inUnit) { return inUnit != NULL && EEUnitIs<T>(inUnit) ? static_cast<T*>(inUnit) : NULL; }
template <class T, class U> inline const T* EEUnitCast(const U* inUnit) { return inUnit != NULL && EEUnitIs<T>(inUnit) ? static_cast<const T*>(inUnit) : NULL; }
#endif
