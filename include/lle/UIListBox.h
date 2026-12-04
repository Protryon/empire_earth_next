#ifndef LLE_UILISTBOX_H
#define LLE_UILISTBOX_H
#include <stddef.h>
#include <type_traits>
#include <vector>
#include "rust/ui/listobj.h"
#include "rust/ui/lle_hosts.h"
#include "rust/ui/records.h"
#include "lle/UIControl.h"
inline const char* UILineText(const UWideString* l) { return *l; }
inline const char* UILineText(const void*) { return NULL; }
inline void* UILineFromText(const UWideString*, const char* t) { return new UWideString(t); }
inline void* UILineFromText(const void*, const char*) { return NULL; }
template <class T> struct UILineOps {
    static void* Make() { return new T; }
    static void* Clone(const void* l) { return new T(*static_cast<const T*>(l)); }
    static void Free(void* l) { delete static_cast<T*>(l); }
    static void Assign(void* a, const void* b) { *static_cast<T*>(a) = *static_cast<const T*>(b); }
    static const char* Text(const void* l) { return UILineText(static_cast<const T*>(l)); }
    static void* FromText(const char* t) { return UILineFromText(static_cast<const T*>(NULL), t); }
    static constexpr EeUiLineOps kOps = {Make, Clone, Free, Assign, Text, FromText, std::is_same<T, UWideString>::value};
};
template <class T> class UILines {
public:
    UILines(EeUiList* l, uint32_t w) : mList(l), mWhich(w) {}
    size_t size() const { return ee_ui_list_lines(this->mList, this->mWhich); }
    T& operator[](size_t i) const { return *static_cast<T*>(ee_ui_list_line(this->mList, this->mWhich, i)); }
    EeUiList* mList;
    uint32_t mWhich;
};
template <class T> class UIListBox : public UIControl {
public:
    typedef EeUiListCall UIListBoxCall;
    intptr_t Call(UIListBoxCall c, intptr_t a = 0, intptr_t b = 0, float* f = NULL) const { return ee_ui_list_call(this->mRust, c, a, b, f); }
    UIListBox(unsigned long id, const std::vector<T>& d, unsigned long lh, bool as, const GERectangle& r, UIForm* fm, unsigned long idx, unsigned long b, EeUiListKind k = EeUiListKind::Plain)
        : UIControl(kControlTypeListBox, id, r, fm, idx, b),
          mRust(ee_ui_list_new(this, ee_ui_list_host, &UILineOps<T>::kOps, d.data(), d.size(), sizeof(T), lh, as, b)),
          mData(mRust, 0), mCopyLineArray(mRust, 1)
        { this->mControlKind = ee_ui_list_control_kind(k); this->Call(UIListBoxCall::CheckScrollBar); ee_ui_list_set_kind(this->mRust, k); }
    void AppendLine(const T& l) { ee_ui_list_append(this->mRust, &l); }
    void ChangeSelectionIndex(unsigned long i, bool f, bool s) { ee_ui_list_virtual(this->mRust, EeUiListSlot::ChangeSelectionIndex, i, (f ? 1 : 0) | (s ? 2 : 0), 0, NULL); }
    long BaseCopyData() { return (long)this->Call(UIListBoxCall::CopyData); }
    void DeleteAllEntries() { ee_ui_list_delete_all(this->mRust); }
    long GetCurrentSelection(unsigned long& s) const { return ee_ui_list_current_selection(this->mRust, &s); }
    GERhombus* GetSelectedBackground() const { return reinterpret_cast<GERhombus*>(this->Call(UIListBoxCall::SelectedBackground)); }
    unsigned long GetLineCount() const { return this->mData.size(); }
    unsigned long GetNumberLinesDisplayed() const { return (unsigned long)this->Call(UIListBoxCall::NumberLinesDisplayed); }
    const T& GetData(unsigned long i) const { return this->mData[i]; }
    bool GetHasSelection() const { return this->Call(UIListBoxCall::HasSelection) != 0; }
    void SetFocusedRectColor(const GEColor& c) { this->Call(UIListBoxCall::SetFocusedRectColor, 0, 0, UIF4(c)); }
    long DrawScrollBarText() { return (long)this->Call(UIListBoxCall::DrawScrollBarText); }
    const GERectangle& GetCopyTextRectangle() const { return *reinterpret_cast<const GERectangle*>(this->Call(UIListBoxCall::CopyTextRectangle)); }
    unsigned long GetDrawCount() const { return (unsigned long)this->Call(UIListBoxCall::DrawCount); }
    unsigned long GetLineHeight() const { return (unsigned long)this->Call(UIListBoxCall::LineHeight); }
    unsigned long GetSelectionIndex() const { return (unsigned long)this->Call(UIListBoxCall::SelectionIndex); }
    bool GetAutoSelect() const { return this->Call(UIListBoxCall::AutoSelect) != 0; }
    bool GetCopiedHasSelection() const { return this->Call(UIListBoxCall::CopiedHasSelection) != 0; }
    void SetCopiedHasSelection(bool v) { this->Call(UIListBoxCall::SetCopiedHasSelection, v); }
    EeUiList* mRust;
    UILines<T> mData;
    UILines<T> mCopyLineArray;
};
#endif
