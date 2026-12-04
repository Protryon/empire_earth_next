// EEPlayer.h: EEPlayer view for HARNESS_HOOKS (SetGameResult).
#ifndef EE_EEPLAYER_H
#define EE_EEPLAYER_H
#include "rust/sim/records.h"
class EEPlayer : public EeUnitsPlayerKind, public EeUnitsRtsPlayerFields, public EeUnitsPlayerSaved, public EeUnitsPlayerFields,
                 public EeUnitsPlayerObjects, public EeUnitsPlayerNames {
public:
    EEPlayer() = delete;
    ~EEPlayer() = delete;
    void SetGameResult(long inState);
};
#endif
