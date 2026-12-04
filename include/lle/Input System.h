// Input System (ISKeyboard, ISMouse): whole in Rust (ee_base input).
#ifndef LLE_INPUTSYSTEM_H
#define LLE_INPUTSYSTEM_H
#include "lle/LLEForward.h"
#include "platform/PlatKeys.h"
#include "lle/ISEntity.h"
#include "rust/base/lle_enums.h"
class LLE_API ISKeyboard : URustView {
public:
    void Refresh() { ee_input_keyboard_refresh_now(Rust()); }
    void Resume() { ee_input_keyboard_resume_now(Rust()); }
    void Suspend() { ee_input_keyboard_suspend(Rust()); }
    const EeInputKeyboard* Rust() const { return reinterpret_cast<const EeInputKeyboard*>(this); }
};
class LLE_API ISMouse : URustView {
public:
    void Refresh() { ee_input_mouse_refresh_now(Rust()); }
    void Resume() { ee_input_mouse_resume_window(Rust()); }
    void Suspend() { ee_input_mouse_suspend_window(Rust()); }
    const EeInputMouse* Rust() const { return reinterpret_cast<const EeInputMouse*>(this); }
};
extern LLE_API ISKeyboard* gISKeyboard;
extern LLE_API ISMouse* gISMouse;
#endif
