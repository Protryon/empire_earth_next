// The game screens' one event class (NEW; docs/RUST_PLAN.md "R6 game screens", step 2). A form that moved to Rust
// whole (rust/crates/ee_game/src/screens: menus.rs) has no event classes of its own: each of its control and form events is an
// EEScreenEvent carrying the event's code (EE_SCREENS_*, rust/ee_screens.h), and ProcessEvent hands it to the Rust
// dispatcher, which calls back the toolkit and the game (ee_screenscpp_*, UI Events/EEScreens.cpp).
// Requires lle/UIEvent.h.
#ifndef EE_EESCREENEVENT_H
#define EE_EESCREENEVENT_H
#include "rust/game/screens.h"
#include "lle/UIEvent.h"

// An event of the game's C++ carries two arguments (UI lane round 16, ee_screens cpp_events.rs EE_SCREENS_EV_*: the
// original's EEUIECancel (the form to open), EEUIELoadUnit, EEUIEMGHotKeyStatusButton (the button, pressed),
// EEUIEProcessTimerExpired and EEUIEndCinematicModeEvent). Since LLE/UI round 11 the class EEScreenEvent is the
// UIEvent kind Screen (args: the code, a, b; ee_ui eventobj.rs).

// The event of a code: a new EEScreenEvent; NULL for 0
inline UIEvent* EECreateScreenEvent(unsigned long inEvent) { return inEvent == 0 ? NULL : new UIEvent(EeUiEventKind::Screen, inEvent); }

// A form's middle-button grab scroll (0 the main game form's, 1 the scenario editor's; ee_screens camera.rs): its event
// made with the form, its record (not grabbing, no saved mouse move event) fresh; released with the form
inline UIEvent* EECreateGrabScroll(unsigned long inForm)
{
    ee_screens_camera_grab_reset(inForm);
    return EECreateScreenEvent(inForm ? EE_SCREENS_CAM_GRAB_EDITOR : EE_SCREENS_CAM_GRAB_MAIN);
}

#endif
