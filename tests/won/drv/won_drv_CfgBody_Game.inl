// WONCfgBody.inl's ops the game answers in Rust (ee_won_gui cfggame.rs, R6 WON GUI round 48), for the drivers' worlds
    case O::BtnWidth: return CFG_BTN->Width();
    case O::BtnHeight: return CFG_BTN->Height();
    case O::BtnDesired: CFG_BTN->GetDesiredSize(((int*)x)[0], ((int*)x)[1]); return 0;
    case O::BtnSetSize: CFG_BTN->SetSize((int)x, (int)y); return 0;
    case O::OwnScheme: return (intptr_t)((Component*)x)->GetOwnColorScheme();
    case O::FontHeight: return CFG_FONT->mFont->GetHeight();
    case O::ImgWidth: return static_cast<ImageConfig*>(k)->mImage->GetWidth();
    case O::ImgHeight: return static_cast<ImageConfig*>(k)->mImage->GetHeight();
    case O::CfgParent: return (intptr_t)static_cast<ComponentConfig*>(((ComponentConfig*)x)->mParent);
    case O::CfgComponent: return (intptr_t)((ComponentConfig*)x)->mComponent.get();
