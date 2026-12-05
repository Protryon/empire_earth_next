//! Pure-Rust integration tests for `ee_won_gui` config class hierarchy & resource configs.
#![forbid(unsafe_code)]

use ee_won_gui::cfgkind::{class, EeWonCfgKind};

#[test]
fn cfg_kind_hierarchy_is_acyclic_and_rooted_at_component() {
    let all = [
        EeWonCfgKind::Component,
        EeWonCfgKind::Container,
        EeWonCfgKind::Dialog,
        EeWonCfgKind::Button,
        EeWonCfgKind::ImageButton,
        EeWonCfgKind::Label,
        EeWonCfgKind::InputBox,
        EeWonCfgKind::ScrollArea,
        EeWonCfgKind::ListArea,
        EeWonCfgKind::MultiListArea,
        EeWonCfgKind::TreeArea,
        EeWonCfgKind::TextArea,
        EeWonCfgKind::MultiListHeader,
        EeWonCfgKind::Scroller,
        EeWonCfgKind::ScrollbarScroller,
        EeWonCfgKind::Scrollbar,
        EeWonCfgKind::TabCtrl,
        EeWonCfgKind::ComboBox,
        EeWonCfgKind::Splitter,
        EeWonCfgKind::Browser,
        EeWonCfgKind::Rectangle,
        EeWonCfgKind::Rectangle3D,
        EeWonCfgKind::ImageComponent,
        EeWonCfgKind::ScreenContainer,
        EeWonCfgKind::MsButton,
        EeWonCfgKind::MsArrowButton,
        EeWonCfgKind::MsTabButton,
        EeWonCfgKind::Ms3DFrame,
        EeWonCfgKind::MsComboBox,
        EeWonCfgKind::MsScrollbar,
        EeWonCfgKind::MsEtchedFrameGroup,
        EeWonCfgKind::MsTabCtrl,
        EeWonCfgKind::MsScrollContainer,
        EeWonCfgKind::MsHeaderControl,
    ];
    for kind in all {
        let mut cur = Some(kind);
        let mut depth = 0usize;
        while let Some(k) = cur {
            let info = class(k);
            if k == EeWonCfgKind::Component {
                assert!(info.base.is_none());
                break;
            }
            cur = info.base;
            depth += 1;
            assert!(depth < 16, "cycle in cfgkind hierarchy from {kind:?}");
        }
        assert!(cur == Some(EeWonCfgKind::Component), "{kind:?} did not root at Component");
    }
}
