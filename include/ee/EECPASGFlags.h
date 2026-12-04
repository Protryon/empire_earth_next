// EECPASGFlags.h
#ifndef EE_EECPASGFLAGS_H
#define EE_EECPASGFLAGS_H
#include <string.h>

struct EECPASGFlags {
    EECPASGFlags() {}
    EECPASGFlags(const EECPASGFlags& inOther) { memcpy(this->mFlags, inOther.mFlags, sizeof(this->mFlags)); }
    EECPASGFlags& operator=(const EECPASGFlags& inOther) = default;
    long mPlayerID = 0;                     // +0x00
    bool mFlags[17] = {};                   // +0x04
};
#endif
