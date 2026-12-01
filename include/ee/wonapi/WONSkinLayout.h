// The skins' layouts (R6 WON round 37): ee_won's skinlay.rs lays out the composite controls' parts and sizes them,
// (their calls on the parts are gamehost.rs's: R6 WON GUI round 46)
#ifndef EE_WONAPI_WONSKINLAYOUT_H
#define EE_WONAPI_WONSKINLAYOUT_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "rust/won_gui/guihost.h"
#include "rust/won_gui/skinlay.h"
inline void WONSkinLayout(WONAPI::Component* c,EeWonSkinLayKind k,int a=0,intptr_t b=0,int cc=0,int* w=NULL,int* h=NULL)
{ ee_won_skin_layout(k,c,NULL,a,b,cc,w,h); }
#endif
