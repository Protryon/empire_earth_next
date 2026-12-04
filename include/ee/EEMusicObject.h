// EEMusicObject.h
#ifndef EE_EEMUSICOBJECT_H
#define EE_EEMUSICOBJECT_H
#include "rust/data/records.h"
#include "rust/game/preload_media.h"
#include "ee/EEMedia.h"

class EEMusicObject : public UReferenceCounter, public EEMedia, public EeDataMusicFields, public EeDataMediaUse {
public:
    EEMusicObject(const unsigned char* inRecord);   // a dbmusic record
    ~EEMusicObject() {  }
    static void ClearAll();

    UWideString mFileName;                  // +0x0c (passed to the conductor's LoadScore)
    long mScoreID;                          // +0x20 (-1 when unloaded)

};
#endif
