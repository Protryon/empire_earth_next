// WONCfgTable.inl's setters the game makes in Rust (ee_won_gui cfggame.rs, R6 WON GUI round 48), for the drivers'
// worlds
    case EE_CFG_KEY(RECT,0): EE_C(RectangleComponent)->SetSolidColor(i[0]); break;
    case EE_CFG_KEY(RECT,1): EE_C(RectangleComponent)->SetOutlineColor(i[0]); break;
    case EE_CFG_KEY(IMAGECOMP,1): EE_C(ImageComponent)->mTile=i[0]!=0; break;
    case EE_CFG_KEY(IMAGECOMP,2): EE_C(ImageComponent)->mStretch=i[0]!=0; break;
    case EE_CFG_KEY(BROWSER,0): EE_C(BrowserComponent)->SetTransparent(true); break;
    case EE_CFG_KEY(BROWSER,1): EE_C(BrowserComponent)->SetScroller(static_cast<Scroller*>(c[0])); break;
    case EE_CFG_KEY(BROWSER,2): EE_C(BrowserComponent)->SetFontSize((HTMLFontSize)i[0]); break;
    case EE_CFG_KEY(DIALOG,4): EE_C(Dialog)->SetDefaultButton(static_cast<Button*>(c[0])); break;
    case EE_CFG_KEY(LISTAREA,3): EE_C(ListArea)->mTextColor=i[0]; break;
    case EE_CFG_KEY(INPUT,8): EE_C(InputBox)->mTextColor=i[0]; break;
    case EE_CFG_KEY(INPUT,9): EE_C(InputBox)->mDisabledTextColor=i[0]; break;
    case EE_CFG_KEY(INPUT,13): EE_C(InputBox)->mUseDisabledColors=i[0]!=0; break;
    case EE_CFG_KEY(TEXTAREA,4): EE_C(TextArea)->mTextColor=i[0]; break;
    case EE_CFG_KEY(WLISTCTRL,1): static_cast<MultiListArea*>(EE_C(ScrollbarScroller)->GetScrollArea())->SetNumColumns(i[0]); break;
    case EE_CFG_KEY(WLISTCTRL,2): static_cast<MultiListArea*>(EE_C(ScrollbarScroller)->GetScrollArea())->SetDynamicSizeColumn(i[0]); break;
    case EE_CFG_KEY(WLISTCTRL,3): static_cast<ListArea*>(static_cast<MultiListArea*>(EE_C(ScrollbarScroller)->GetScrollArea()))->SetListFlags((unsigned long)i[1],i[0]!=0); break;
    case EE_CFG_KEY(COMPONENT,2): a.mConfig->mComponent.get()->mControlId=i[0]; break;
    case EE_CFG_KEY(COMPONENT,9): a.mConfig->mComponent->SetTranslucentColor(i[0],a.ni>1?i[1]:4); break;
    case EE_CFG_KEY(COMPONENT,11): a.mConfig->mComponent->SetDesiredSize(i[0],i[1]); break;
    case EE_CFG_KEY(COMPONENT,12): a.mConfig->mComponent.get()->SetDesiredWidth(i[0]); break;
    case EE_CFG_KEY(COMPONENT,13): a.mConfig->mComponent.get()->SetDesiredHeight(i[0]); break;
    case EE_CFG_KEY(COMPONENT,14): a.mConfig->mComponent->SetPosSize(i[0],i[1],i[2],i[3]); break;
    case EE_CFG_KEY(COMPONENT,15): a.mConfig->mComponent->SetEnabled(i[0]!=0); break;
    case EE_CFG_KEY(COMPONENT,16): a.mConfig->mComponent->SetVisible(i[0]!=0); break;
    case EE_CFG_KEY(COMPONENT,19): a.mConfig->mComponent->SetComponentFlags(i[1],i[0]!=0); break;
