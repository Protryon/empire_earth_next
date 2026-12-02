// C:\EEX\Empire Earth\...\EEAction.h (RECONSTRUCTION; file path inferred). The base of every game action posted
// to the UI thread (EEUserInterface::PostAction): RTTI EEAction > UReferenceCounter, vtable 0x438a90 (slot 0 the
// scalar deleting destructor, shared 0x1e1b69 by every action that adds no destructible member; slots 4/8 pure).
// slot 0 is the inline virtual destructor (0x1e1b69 stores ??_7EEAction then the imported
// ??_7UReferenceCounter: a user-declared empty inline dtor); the pilot's `Virtual0` was that slot.
#ifndef EE_EEACTION_H
#define EE_EEACTION_H

#include "lle/LowLevelEngine.h"

class EEAction : public UReferenceCounter {
public:
    // inline; out-of-line copy 0x1a6695 (count, then +8, then the vptr: an init-list member)
    EEAction(bool inFlag, uintptr_t inKind = URefKind<EEAction>(EeRefKind::Action)) : UReferenceCounter(inKind), mIsUndoable(inFlag), mClass(kEEActionRust) {}
    // inline: EEUIEHKPlayerEvent::ProcessEvent (0x1e952b) builds an EEAPlayerEvent with this
    // expanded (and byte [+8], 0 before the vptr store)
    EEAction() : UReferenceCounter(URefKind<EEAction>(EeRefKind::Action)), mIsUndoable(false), mClass(kEEActionRust) {}
    ~EEAction() {}                      // +0x00 (??_G 0x1e1b69)
    // +0x04 (the run) and +0x08 (the undo, empty in every action): port: no slots; the queue's Rust runs an action by
    // its class (ee_game screens actions_ffi.rs): an EEARust's record, the lobby's function, the sim editor's step
    enum : unsigned char { kEEActionRust = 0, kEEActionLobbyCall = 1, kEEActionSimStep = 2 };
    bool mIsUndoable;                   // +0x08
    unsigned char mClass;               // (port: the class, in the padding after mIsUndoable; actions_ffi.rs ActionHead)
};

#endif
