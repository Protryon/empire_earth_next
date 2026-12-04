// C:\EEX\Low-Level Engine\User Interface\UIFontTable.h (RECONSTRUCTION). The UI database's font records and the
#ifndef LLE_UIFONTTABLE_H
#define LLE_UIFONTTABLE_H
#include "rust/ui/fonttableobj.h"
#include "rust/ui/lle_hosts.h"
#include "lle/UIObjHost.h"
class LLE_API UIFontTable {
public:
    static GEFont* FindOrCreateFont(const UString& inName, unsigned long inStyle, unsigned long inQuality, unsigned long inSize) { return reinterpret_cast<GEFont*>(ee_ui_font_tables(EeUiFontsCall::FindOrCreateFont, (intptr_t)&inName, inStyle, inQuality, inSize, ee_ui_font_table_host)); }
};
#endif
