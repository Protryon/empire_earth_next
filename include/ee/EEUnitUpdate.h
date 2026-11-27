// New (port; docs/RUST_PLAN.md R5b.4 leaf 6, the twelfth and thirteenth rounds): a unit class's Update as a Rust
// sequence (rust/crates/ee_sim/src/units/update.rs): which of the unit's per-tick leaves run, in which order, decided over
// the unit store, each leaf a call of this host (EEUnitUpdate.cpp). inKind: ee_units' EE_UNITS_UPDATE_*.
#ifndef EE_EEUNITUPDATE_H
#define EE_EEUNITUPDATE_H

#include <stdint.h>
#include "rust/sim/units.h"              // upd_entry.rs

class EEUnitClass;
class EEComplexUnit;

inline void EEUnitClassUpdate(int inKind, EEUnitClass* inClass, EEComplexUnit* inUnit) { ee_units_class_update(inKind, (uint64_t)(uintptr_t)inClass, (uint64_t)(uintptr_t)inUnit); }
// a class's ActionChanged as a Rust decision (rust/crates/ee_sim/src/units/actions.rs; inKind: EE_UNITS_ACTION_*), its
// USST notes (kind 13) around the sequence
inline void EEUnitClassActionChanged(int inKind, EEUnitClass* inClass, EEComplexUnit* inUnit) { ee_units_class_action_changed(inKind, (uint64_t)(uintptr_t)inClass, (uint64_t)(uintptr_t)inUnit); }


#endif
