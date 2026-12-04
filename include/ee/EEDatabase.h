// EEDatabase.h
#ifndef EE_EEDATABASE_H
#define EE_EEDATABASE_H
#include "rust/data/tables.h"
class EEDbObject;   // ee/EEDbObject.h: the record's bytes

class EEDatabase {
public:
    void Clear() { ee_data_objects_clear(); }
    template <class F> long Load(F* inFile)
    {
        ee_data_objects_clear();
        return EEDbReadRecords(inFile, ee_data_object_record_size(),
            [](unsigned long inCount) { ee_data_objects_begin(inCount); return true; },
            [](unsigned long inIndex, const unsigned char* inRecord) { ee_data_objects_load(inIndex, inRecord); }, true);
    }
    EEDbObject* GetEntry(unsigned long inIndex) { return reinterpret_cast<EEDbObject*>(ee_data_objects_get(inIndex)); }
    unsigned long GetCount() { return (unsigned long)ee_data_objects_count(); }
};

extern EEDatabase gDatabaseObjects;
#endif
