// EEUnitSetManager.h
#ifndef EE_EEUNITSETMANAGER_H
#define EE_EEUNITSETMANAGER_H
#include <stdint.h>

#include "rust/sim/app.h"

class EEUnitSet {
public:
    bool Contains(unsigned long inUnitType) const { return ee_unit_set_contains(this->Rust(), (uint32_t)inUnitType); }
    const char* GetName() const { return ee_unit_set_name(this->Rust()); }   // the record's name (provisional name)

private:
    const EeUnitSet* Rust() const { return reinterpret_cast<const EeUnitSet*>(this); }
    EEUnitSet();
    ~EEUnitSet();
};

class EEUnitSetManager {
public:
    template <class F> long Load(F* inFile)
    {
        ee_unit_sets_clear();
        long theResult = EEDbReadRecords(inFile, ee_unit_sets_record_size(), [](unsigned long) { return true; },
            [](unsigned long, const unsigned char* inRecord) { ee_unit_sets_load(inRecord); });
        ee_unit_sets_link();
        return theResult;
    }
    EEUnitSetManager() {}
    ~EEUnitSetManager() { ee_unit_sets_clear(); }
    EEUnitSet* GetSet(unsigned long inSet) const { return reinterpret_cast<EEUnitSet*>(const_cast<EeUnitSet*>(ee_unit_sets_get((size_t)inSet))); }
    unsigned long GetSize() const { return (unsigned long)ee_unit_sets_count(); }
    bool Contains(long inUnitType, unsigned long inSet) const { return ee_unit_sets_contains((size_t)inSet, (uint32_t)inUnitType); }
};

extern EEUnitSetManager gUnitSetManager;
#endif
