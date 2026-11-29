// WONCfgTable.inl's frame-free ops the game answers in Rust (ee_won_gui cfggame.rs, R6 WON GUI round 48), for the
// drivers' worlds
    case O::SkinSet: WONSkinSet((EeWonSkinSlot)x,(int)y,(Component*)z); return 0;
    case O::RadioFlag: ((WONButton*)x)->SetButtonFlags(8,true); return 0;
    case O::ShellSetSkin: WONShell::Op((Component*)x,EeWonShellOp::SetSkin,0); return 0;
    case O::IsScrollArea: return WONCompCast<ScrollArea>((Component*)x)!=NULL;
