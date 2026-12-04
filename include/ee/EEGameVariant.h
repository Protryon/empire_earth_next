// EEGameVariant.h
#ifndef EE_EEGAMEVARIANT_H
#define EE_EEGAMEVARIANT_H
#include "ee/EEDbList.h"
#include "rust/data/records.h"
#include "rust/sim/app.h"   // the unit sets

class EEGameVariant;
extern EEDbList<EEGameVariant, EeDataList::GameVariants> gGameVariants;   // Rust's list (ee/EEDbList.h)

class EEGameVariant : public EeDataGameVariantFields {
public:
    static EEGameVariant* GetGameVariant(long inIndex) { return gGameVariants[inIndex]; }
    template <class F> static long Load(F* inFile) { return EEDbLoadList(inFile, EeDataList::GameVariants); }
    static void Unload() { ee_data_list_clear(EeDataList::GameVariants); }

};
#endif
