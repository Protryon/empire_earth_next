// EEAction.h
#ifndef EE_EEACTION_H
#define EE_EEACTION_H
#include "lle/LowLevelEngine.h"

class EEAction : public UReferenceCounter {
public:
    EEAction(bool inFlag, uintptr_t inKind = URefKind<EEAction>(EeRefKind::Action)) : UReferenceCounter(inKind), mIsUndoable(inFlag), mClass(kEEActionRust) {}
    EEAction() : UReferenceCounter(URefKind<EEAction>(EeRefKind::Action)), mIsUndoable(false), mClass(kEEActionRust) {}
    ~EEAction() {}                      // +0x00 (??_G 0x1e1b69)
    enum : unsigned char { kEEActionRust = 0, kEEActionLobbyCall = 1, kEEActionSimStep = 2 };
    bool mIsUndoable;                   // +0x08
    unsigned char mClass;               // (port: the class, in the padding after mIsUndoable; actions_ffi.rs ActionHead)
};
#endif
