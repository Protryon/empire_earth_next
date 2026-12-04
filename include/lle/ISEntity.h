// C:\EEX\Low-Level Engine\Input System\ISEntity.h (RECONSTRUCTION). Whole in Rust (ee_base input devices.rs).
#ifndef LLE_ISENTITY_H
#define LLE_ISENTITY_H
#include "lle/LLEForward.h"
#include "rust/base/input.h"
class ISEntity : URustView {
public:
    long GetValue() const { return ee_input_entity_value(Rust()); }
    const char* GetName() const { return ee_input_entity_name(Rust()); }
    const EeInputEntity* Rust() const { return reinterpret_cast<const EeInputEntity*>(this); }
};
#endif
