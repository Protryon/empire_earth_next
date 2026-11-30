// C:\EEX\Empire Earth\Civilization Builder\EECBUIListBox.h (RECONSTRUCTION; file name inferred; provisional member
// names). The civilization builder's list box (RTTI EECBUIListBox > UILBString > UIListBox<UWideString> > UIControl >
// UIEntity). EECBUIListBox.cpp 0x27cfdb..0x27efca. Its logic is Rust's (ee_screens civ_list.rs: the lines'
// tokens, order, categories, selection, formatting and drawing); the class keeps the toolkit's base and its members.
// Its overrides (AppendStringArray, ChangeSelectionIndex, CopyData, DeleteLine, DrawTextA, GetTabable, TabbedTo) are
// its kind's, EeUiListKind::CivBuilder (ee_game screens list_kinds.rs; LLE/UI round 9). Requires lle/UILBString.h.
#ifndef EE_EECBUILISTBOX_H
#define EE_EECBUILISTBOX_H
#include <stdint.h>

#include "ee/EECivUpgrade.h"
#include "rust/game/screens.h"
#include "lle/UILBString.h"


class EECBUIListBox : public UILBString {
public:
    // 0x27d187 (UIControlsTable's user-defined control factory passes itself first)
    EECBUIListBox(UIControlsTable& inTable, unsigned long inId, std::vector<UWideString>& inData, GEFont* inFont,
                  const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex,
                  unsigned long inBorderThickness, bool inIsTabable)
        : UILBString(inId, inData, inFont, true, inRectangle, inForm, inIndex, inBorderThickness,
                     EeUiListKind::CivBuilder)
    {
        ee_screens_cbb_construct((uintptr_t)&inTable, (uintptr_t)static_cast<UIControl*>(this), inIsTabable);
    }
    ~EECBUIListBox() { ee_screens_cbb_destroy((uintptr_t)static_cast<UIControl*>(this)); }

    // the civilization's own upgrades at their refunds (the predefined civilizations' form's statistics)
    void SetCivilizationUpgrades(std::vector<EECivUpgrade>& inUpgrades)
    {
        ee_screens_cbl_set_civilization_upgrades(this, inUpgrades.data(), inUpgrades.size());
    }
    // line 0 selected without an event (the base's)
    void ResetSelection() { this->Call(UIListBoxCall::ChangeSelectionIndex, 0, 0); }

    // (the base's members the builder host's shims call are public: UIListBox.h; the list's own members, the
    // header colours and flags, are Rust's: ee_screens civ_list_state.rs)
};

#endif
