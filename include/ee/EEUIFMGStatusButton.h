// Rust-allocated main game command button (ee_game screens ui_make.rs); TEST ONLY layout view for EETestFixture.cpp.
#ifndef EE_EEUIFMGSTATUSBUTTON_H
#define EE_EEUIFMGSTATUSBUTTON_H
#include "lle/UIControl.h"
#include "rust/game/records.h"
#include "rust/game/screens.h"
class EEUIFMGStatusButton : public UIButton, public EeScreensStatusButtonFields, public EeScreensStatusButtonObjects {};
#endif
