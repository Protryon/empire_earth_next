// EEUnitHandle.h
#ifndef EE_EEUNITHANDLE_H
#define EE_EEUNITHANDLE_H
#include <stdint.h>
#include <stddef.h>

class EEUnit;
typedef EEUnit RTSUnit;   // ee/RTSUnit.h
class EEComplexUnit;

RTSUnit* RTSResolveUnitID(uint32_t inUnitID);  // NULL for none (0xffffffff) or a freed unit

uint32_t EEUnitHandleID(const RTSUnit* inUnit);
inline uint32_t EEUnitHandleID(const EEComplexUnit* inUnit) { return EEUnitHandleID(reinterpret_cast<const RTSUnit*>(inUnit)); }
template <class T> T* EEUnitHandleResolved(uint32_t inUnitID) { return reinterpret_cast<T*>(RTSResolveUnitID(inUnitID)); }
template <class T> void EEUnitHandleResolve(uint32_t inUnitID, T*& outUnit) { outUnit = EEUnitHandleResolved<T>(inUnitID); }

template <class T>
class EEUnitHandle {
public:
    enum { kNone = 0xffffffff };
    EEUnitHandle() : mUnitID(kNone) {}
    EEUnitHandle(T* inUnit) : mUnitID(inUnit != NULL ? EEUnitHandleID(inUnit) : (uint32_t)kNone) {}
    EEUnitHandle& operator=(T* inUnit) { return *this = EEUnitHandle(inUnit); }
    T* Get() const { return EEUnitHandleResolved<T>(this->mUnitID); }
    operator T*() const { return this->Get(); }
    T* operator->() const { return this->Get(); }

    static EEUnitHandle FromSavedID(uint32_t inUnitID) { return EEUnitHandle(inUnitID, 0); }

private:
    EEUnitHandle(uint32_t inUnitID, int) : mUnitID(inUnitID) {}   // FromSavedID's
    uint32_t mUnitID;
};
#endif
