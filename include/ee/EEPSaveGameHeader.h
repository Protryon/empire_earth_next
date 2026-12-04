// EEPSaveGameHeader.h
#ifndef EE_EEPSAVEGAMEHEADER_H
#define EE_EEPSAVEGAMEHEADER_H
#include "ee/EEGameOptions.h"
#include "rust/sim/records.h"   // EESMMediaStrings
#include "rust/game/records.h"
class EEPSaveGameHeader : public EeGameSaveHeaderFields {
public:
    EEPSaveGameHeader() = delete;
    ~EEPSaveGameHeader() = delete;
    EEPSaveGameHeader(const EEPSaveGameHeader&) = delete;

    EEGameOptions mGameOptions;             // +0x2c
    EESMMediaStrings mMediaStrings;         // +0x438
};
#endif
