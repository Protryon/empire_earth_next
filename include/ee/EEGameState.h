// EEGameState.h
#ifndef EE_EEGAMESTATE_H
#define EE_EEGAMESTATE_H
#include "ee/EEGameOptions.h"
#include "rust/game/records.h"
#include "rust/sim/records.h"

class EEGameState : public EeGameStateFields {
public:
    EEGameState();                          // 0x14013d (members, then Init)
    ~EEGameState();                         // 0x1401da (Clear, then the members; ??_G 0x140ccf)

    EEGameOptions mGameOptions;             // +0x008
    ESChecksum mChecksum;                   // +0x420
    FSFileSpec mFileSpec;                   // +0x438
};

extern EEGameState gGameState;
#endif
