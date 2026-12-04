// C:\EEX\Low-Level Engine\User Interface\UIControlsTable.h (RECONSTRUCTION). Whole in Rust (ee_ui tableobj.rs).
#ifndef LLE_UICONTROLSTABLE_H
#define LLE_UICONTROLSTABLE_H

#include "rust/ui/controls_table.h"
#include "lle/UIShims.h"
#include "lle/UIObjHost.h"
#include "rust/ui/ids.h"
#include "rust/ui/tableobj.h"
#include "rust/ui/lle_hosts.h"

class LLE_API UIControlsTable {
public:
    static long AddControlLike(UIManager* inManager, long inTemplateID, long inID, long inFormIndex,
                               unsigned long inGroup, float inLeft, float inRight, float inTop, float inBottom,
                               long inStringTableBegin, long inStringTableEnd, unsigned long inHelpStringID)
    {
        return (long)ee_ui_controls_tables(EeUiTablesCall::AddControlLike, (intptr_t)inManager, (intptr_t)&(const EeUiTableLike&)EeUiTableLike{inTemplateID, inID, inFormIndex, inGroup, inLeft, inRight, inTop, inBottom, inStringTableBegin, inStringTableEnd, inHelpStringID}, NULL, NULL);
    }
    static long MoveControlsHorizontally(long inFormID, long inFirstIndex, long inLastIndex, float inLeftDelta, float inRightDelta)
    {
        return (long)ee_ui_controls_tables(EeUiTablesCall::MoveControlsHorizontally, inFormID, (intptr_t)((uint64_t)(uint32_t)inFirstIndex | (uint64_t)(uint32_t)inLastIndex << 32), NULL, UIF4(inLeftDelta, inRightDelta));
    }
    GEFont* GetFont() const { return static_cast<GEFont*>(this->D().font); }
    long GetID() const { return this->F().id; }
    long GetFormID() const { return this->F().form_id; }
    long GetFormIndex() const { return this->F().form_index; }
    long GetBorderThickness() const { return this->F().border_thickness; }
    bool GetStartChecked() const { return this->F().start_checked; }
    void SetupFont(UIManager* inManager, const GERectangle& inRectangle, bool inScaleToWindow) { ee_ui_controls_table_call(this->mRust, EeUiTableCall::SetupFont, (intptr_t)inManager, inScaleToWindow, const_cast<float*>(&inRectangle.mBottom)); }
    void SetupGEText(GEText* inText) const { ee_ui_table_setup_text(const_cast<UIControlsTable*>(this), inText); }
    const EeUiControlsTableData& D() const { return *ee_ui_controls_table_data(this->mRust); }
    const EeUiControlsTableFields& F() const { return this->D().fields; }

    URust<EeUiControlsTable> mRust;
};

#endif
