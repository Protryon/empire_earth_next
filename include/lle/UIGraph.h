// C:\EEX\Low-Level Engine\User Interface\UIGraph.h (RECONSTRUCTION). A control that draws a UGraph: a grid, grid
// value labels, a title and axis labels, zoomed by a scale, and each enabled series as line segments (control type
// 13). The original's three classes, UIGraph (abstract), UILineGraph and the post-game summary's EEUIPGSLineGraph
// (31 stored graphs, its own value formats), are this one class (R6 game screens B, round 3): the kind says which.
//
// Whole in Rust (rust/crates/ee_ui/src/graphobj.rs): every member (the texts, rectangles, zoom, flags, the shown
// graph, its copy and the summary's stored graphs) and every method are the Rust object mRust; UIGraph.cpp holds
// the forwarders and the host. The screens' Rust reaches the summary's graphs through ee_ui's direct path.
// Requires lle/UIControl.h.
#ifndef LLE_UIGRAPH_H
#define LLE_UIGRAPH_H

#include "rust/ui/graphobj.h"
#include "rust/ui/lle_hosts.h"


class LLE_API UIGraph : public UIControl {
public:
    UIGraph(unsigned long inId, const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness, EeUiGraphKind inKind = EeUiGraphKind::Line, EeUiGraphFormatFn inFormat = NULL) : UIControl(kControlTypeGraph, inId, inRectangle, inForm, inIndex, inBorderThickness) { this->mControlKind = EeUiControlKind::Graph; this->mRust = ee_ui_graph_new(this, ee_ui_graph_host, inKind, inFormat); }
    virtual ~UIGraph() { ee_ui_graph_free(this->mRust); }
    virtual long CopyData() { return (long)this->Call(EeUiGraphCall::CopyData); }
    virtual long DrawPolygons() { return (long)this->Call(EeUiGraphCall::DrawPolygons); }
    virtual long DrawTextA() { return (long)this->Call(EeUiGraphCall::DrawText); }
    void SetFont(GEFont* inFont) { this->Call(EeUiGraphCall::SetFont, (intptr_t)inFont); }
    void SetFontColor(const GEColor& inColor) { this->Call(EeUiGraphCall::SetFontColor, 0, 0, 0, UIF4(inColor)); }
    // the summary's: a series of the inCount (time, value) pairs in a colour, added to stored graph inGraph
    void AddGraphSeries(const long* inPoints, unsigned long inCount, unsigned long inGraph, const GEColor& inColor) { this->Call(EeUiGraphCall::AddGraphSeries, inGraph, (intptr_t)inPoints, inCount, UIF4(inColor)); }
    long UpdateMouse(const GE2DPoint& inLocation) { return kErrorOK; }
    virtual long UpdateKeyboard() { return kErrorOK; }
    virtual long MouseLButtonDown() { return kErrorOK; }
    virtual long MouseLButtonUp() { return kErrorOK; }
    virtual long MouseMove(const GE2DPoint& inLocation) { return kErrorOK; }
    virtual long MouseRButtonDown() { return kErrorOK; }
    virtual long MouseRButtonUp() { return kErrorOK; }
    virtual void TabbedTo() { this->Call(EeUiGraphCall::TabbedTo); }
    virtual void TabbedFrom() { this->Call(EeUiGraphCall::TabbedFrom); }

    intptr_t Call(EeUiGraphCall c, intptr_t a = 0, intptr_t b = 0, intptr_t cc = 0, float* f = NULL) const { return ee_ui_graph_call(this->mRust, c, a, b, cc, f); }
    EeUiGraph* mRust;                       // the state (graphobj.rs)
};

#endif
