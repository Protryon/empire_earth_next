// C:\EEX\Low-Level Engine\User Interface\UIBackgroundTable.h (RECONSTRUCTION). Whole in Rust (ee_ui bgtableobj.rs).
#ifndef LLE_UIBACKGROUNDTABLE_H
#define LLE_UIBACKGROUNDTABLE_H

#include "rust/ui/records.h"
#include "rust/ui/bgtableobj.h"
#include "rust/ui/ids.h"
#include "lle/UILayoutUtility.h"

class LLE_API UIBackgroundTable : public EeUiBgTableFields {
public:
    UString mTextureFile;
};

#endif
