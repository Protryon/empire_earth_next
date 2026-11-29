// WONCompCfg.inl's cases the game answers in Rust (ee_won_gui cfggame.rs, R6 WON GUI round 48), for the drivers'
// worlds: the references, the component's edges, size, desired size and grab flag, its parts (the original config
// classes' typed members' reads) and frame border, and the object's cast
    case O::CfgAddRef: co->AddRef(); return 0;
    case O::CfgRelease: co->Release(); return 0;
    case O::ImageAddRef: ((Image*)c)->AddRef(); return 0;
    case O::ImageRelease: ((Image*)c)->Release(); return 0;
    case O::FontAddRef: ((Font*)c)->AddRef(); return 0;
    case O::FontRelease: ((Font*)c)->Release(); return 0;
    case O::SoundAddRef: ((Sound*)c)->AddRef(); return 0;
    case O::SoundRelease: ((Sound*)c)->Release(); return 0;
    case O::CompAddRef: ((Component*)c)->AddRef(); return 0;
    case O::CompRelease: ((Component*)c)->Release(); return 0;
    case O::CompLeft: return CcCfg(c)->mComponent->Left();
    case O::CompRight: return CcCfg(c)->mComponent->Right();
    case O::CompTop: return CcCfg(c)->mComponent->Top();
    case O::CompBottom: return CcCfg(c)->mComponent->Bottom();
    case O::CompWidth: return CcCfg(c)->mComponent->Width();
    case O::CompHeight: return CcCfg(c)->mComponent->Height();
    case O::CompDesired: CcCfg(c)->mComponent->GetDesiredSize(((int*)a)[0], ((int*)a)[1]); return 0;
    case O::CompSetSize: CcCfg(c)->mComponent->SetSize((int)a, (int)b); return 0;
    case O::CompWantGrab: CcCfg(c)->mComponent->SetWantGrabBG(true); return 0;
    case O::CompFrameBorder: return WONShell::Op((Component*)c, EeWonShellOp::GetFrameBorder, a);
    case O::AsObject: return (intptr_t)static_cast<ConfigObject*>((ComponentConfig*)c);
    case O::CompPart: {
        typedef EeWonCfgPart P;
        Component* p = (Component*)c;
        Component* r;
        switch ((EeWonCfgPart)a) {
        case P::ComboList: r = static_cast<ComboBox*>(p)->mListArea.get(); break;
        case P::ComboEdit: r = static_cast<ComboBox*>(p)->mEdit.get(); break;
        case P::Thumb: r = static_cast<Scrollbar*>(p)->GetThumb(); break;
        case P::UpArrow: r = static_cast<Scrollbar*>(p)->GetUpArrow(); break;
        case P::DownArrow: r = static_cast<Scrollbar*>(p)->GetDownArrow(); break;
        case P::ScrollRect: r = static_cast<Scrollbar*>(p)->GetScrollRect(); break;
        case P::TabLayout: r = static_cast<TabCtrl*>(p)->mContainerLayout; break;
        case P::HtmlView: r = static_cast<BrowserComponent*>(p)->GetHTMLView(); break;
        case P::HorzBar: r = static_cast<ScrollbarScroller*>(p)->GetScrollbar(false); break;
        case P::VertBar: r = static_cast<ScrollbarScroller*>(p)->GetScrollbar(true); break;
        case P::Header: r = (Component*)WONShell::Op(p, EeWonShellOp::GetHeader); break;
        case P::ScrollAreaOf: r = static_cast<ScrollbarScroller*>(p)->GetScrollArea(); break;
        default: r = (Component*)WONShell::Op(p, EeWonShellOp::GetLabel); break; // EtchedLabel
        }
        return (intptr_t)r;
    }
