// EEUnitHandle.h
#ifndef EE_EEUNITHANDLE_H
#define EE_EEUNITHANDLE_H
#include <stdint.h>
class EEUnit; typedef EEUnit RTSUnit;
RTSUnit* RTSResolveUnitID(uint32_t inUnitID);
template <class T> void EEUnitHandleResolve(uint32_t inUnitID, T*& outUnit) { outUnit = reinterpret_cast<T*>(RTSResolveUnitID(inUnitID)); }

template <class T>
class EEUnitHandle {
public:
    EEUnitHandle() : mUnitID(0xffffffff) {}
private:
    uint32_t mUnitID;
};
#endif
