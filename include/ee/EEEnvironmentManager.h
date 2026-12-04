// EEEnvironmentManager.h
#ifndef EE_EEENVIRONMENTMANAGER_H
#define EE_EEENVIRONMENTMANAGER_H
#include "rust/game/records.h"
#include "rust/sim/records.h"
#include "lle/LLEForward.h"
#include "lle/GEColor.h"

class EEEnvironmentManager : public EeEnvironmentFields {
public:
    EEEnvironmentManager();                 // 0x12ed4e (tag 0xc)
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile);
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile);
    ~EEEnvironmentManager();

};
#endif
