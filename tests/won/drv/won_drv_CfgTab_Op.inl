// WONCfgTable.inl's ops the game answers in Rust (ee_won_gui cfggame.rs, R6 WON GUI round 48), for the drivers'
// worlds: the frame-free ones
    case O::SkinSet: WONSkinSet((EeWonSkinSlot)x,(int)y,(Component*)z); return 0;
    case O::RadioFlag: ((WONButton*)x)->SetButtonFlags(8,true); return 0;
    case O::ShellSetSkin: WONShell::Op((Component*)x,EeWonShellOp::SetSkin,0); return 0;
    case O::IsScrollArea: return WONCompCast<ScrollArea>((Component*)x)!=NULL;
    case O::NewScrollRect: EE_C(Scrollbar)->SetScrollRect(new Button); return 0;
    case O::RightTextPad: return EE_C(WONButton)->GetRightTextPad();
    case O::SetHorzTextPad: EE_C(WONButton)->SetHorzTextPad((int)x,(int)y); return 0;
// the frame config's component and members
    case O::CompLeft: return a.mConfig->mComponent.get()->Left();
    case O::CompTop: return a.mConfig->mComponent.get()->Top();
    case O::CompWidth: return a.mConfig->mComponent.get()->Width();
    case O::CompHeight: return a.mConfig->mComponent.get()->Height();
    case O::CompSetPos: a.mConfig->mComponent.get()->SetPos((int)x,(int)y); return 0;
    case O::CompSetSize: a.mConfig->mComponent.get()->SetSize((int)x,(int)y); return 0;
    case O::RequestFocus: a.mConfig->mComponent->RequestFocus(); return 0;
    case O::EnableLayout: EE_CFG(ContainerConfig)->mContainer->EnableLayoutInstructions((int)x,y!=0); return 0;
    case O::LayoutInstruction: return EE_CFG(ContainerConfig)->mLayoutInstruction;
    case O::LayoutParam: return EE_CFG(ContainerConfig)->mLayoutParams[x];
    case O::LayoutRef: return (intptr_t)EE_CFG(ContainerConfig)->mLayoutRef;
    case O::SetLayoutParam: EE_CFG(ContainerConfig)->mLayoutParams[x]=(int)y; return 0;
    case O::SetLayoutInstruction: EE_CFG(ContainerConfig)->mLayoutInstruction=(int)x; return 0;
    case O::SetHasWidth: a.mConfig->mHasSetWidth=x!=0; return 0;
    case O::SetHasHeight: a.mConfig->mHasSetHeight=x!=0; return 0;
    case O::CompSizeAtLeast: a.mConfig->mComponent->SetSizeAtLeast((int)x,(int)y); return 0;
