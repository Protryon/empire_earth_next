// EEAIUnitTargetingTable.h
#ifndef EE_EEAIUNITTARGETINGTABLE_H
#define EE_EEAIUNITTARGETINGTABLE_H
#include "ee/EEDbRecords.h"

class EEAIUnitTargetingTable {
public:
    template <class F> static long Load(F* inFile)
    {
        return EEDbReadRecords(inFile, ee_data_ai_targeting_record_size(),
                               [](unsigned long inCount) { return ee_data_ai_targeting_begin(inCount); },
                               [](unsigned long inIndex, const unsigned char* inRecord) {
                                   ee_data_ai_targeting_load(inIndex, inRecord);
                               });
    }
    static void Unload() { ee_data_ai_targeting_unload(); }
};
#endif
