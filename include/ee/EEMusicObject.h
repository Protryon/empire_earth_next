#ifndef EE_EEMUSICOBJECT_H
#define EE_EEMUSICOBJECT_H
#include "rust/data/records.h"
#include "ee/EEMedia.h"
class EEMusicObject : public UReferenceCounter, public EEMedia, public EeDataMusicFields, public EeDataMediaUse {
public:
    ~EEMusicObject() {}
    UWideString mFileName;
    long mScoreID;
};
#endif
