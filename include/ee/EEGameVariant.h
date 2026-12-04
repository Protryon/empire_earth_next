// EEGameVariant.h
#ifndef EE_EEGAMEVARIANT_H
#define EE_EEGAMEVARIANT_H
#include "ee/EEDbList.h"
#include "rust/data/records.h"

class EEGameVariant : public EeDataGameVariantFields {};
extern EEDbList<EEGameVariant, EeDataList::GameVariants> gGameVariants;
#endif
