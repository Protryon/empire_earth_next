// C:\EEX\Low-Level Engine\Input System\ISMouse.h (RECONSTRUCTION). Whole in Rust (ee_base input devices.rs).
#ifndef LLE_ISMOUSE_H
#define LLE_ISMOUSE_H
#include "lle/LLEForward.h"
#include "rust/base/lle_enums.h"
#include "lle/ISEntity.h"

class LLE_API ISMouse : URustView {
public:
    void Refresh() { ee_input_mouse_refresh_now(Rust()); }
    void Resume() { ee_input_mouse_resume_window(Rust()); }
    void Suspend() { ee_input_mouse_suspend_window(Rust()); }
    const EeInputMouse* Rust() const { return reinterpret_cast<const EeInputMouse*>(this); }
};

#endif
