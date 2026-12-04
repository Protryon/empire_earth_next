// UNIT-FLAGS: -O2 -MD -GR -GX -DEE_DINKUM_SXL233
// The lobby's minimal C++ bridge: gLobbyResources storage, GUI/alloc static-init registrations, and EE lobby glue
// (WONLobbyPrv, all 7 logic hosts, LobbyCtrlHost, LobbyDialogHost, and EELobbyGameHost are Rust-owned in ee_won_lobby).
#include <windows.h>
#include <string>
#include "lle/LowLevelEngine.h"
#include "lle/GETextureManager.h"
#include "lle/NEMessage.h"
#include "lle/NEProtocol.h"
#include "lle/NESynchronousCommunications.h"
#include "lle/NESynchronousServer.h"
#include "ee/EECommunications.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEPSaveGameHeader.h"
#include "ee/EEServer.h"
#include "ee/EEAction.h"
#include "ee/EEWonNet.h"
#include "ee/wonapi/WONLobbyCore.h"
#include "ee/wonapi/WONLobbyParser.h"
#include "rust/won_lobby/imgtext.h"
#include "rust/won_lobby/lobbyalloc.h"
#include "rust/won_lobby/lobbyprv.h"
#include "rust/won_lobby/lobbytext.h"
#include "rust/won_gui/gamewin.h"
#include "rust/won_gui/gfxrun.h"
#include "rust/won_gui/compobj.h"
#include "rust/won_gui/compcfg.h"
#include "platform/PlatString.h"
#include "platform/PlatWindow.h"
#include "rust/won_lobby/eeglue.h"
#include "rust/game/won_glue.h"
#include "rust/won_lobby/eesound.h"
using namespace WONAPI;

// The lobby's 469 resource slots (loaded by resource.rs's glue, R6 WON round 54).
LobbyResourceSlot gLobbyResources[EE_WON_LOBBYRES_COUNT];

namespace WONAPI {
// GUI static-init registrations (folded from WindowManager.cpp in R6 WON round 56)
static intptr_t WonPackShiftHost(EeWonImageHost op, intptr_t, intptr_t, intptr_t, intptr_t)
{ switch (op) { case EeWonImageHost::PackShift: return WindowManager::GetDefaultWindowManager() != NULL ? (intptr_t)GETextureManager::GetTexturePackLogicalShift() : 0; default: return 0; } }
static void WonGuiRef(void* p, int32_t hold) { if (hold) ((RefCount*)p)->AddRef(); else ((RefCount*)p)->Release(); }
[[maybe_unused]] static const bool sWonGuiInit = (
    ee_won_wm_set_image_host(WonPackShiftHost),
    ee_won_graphics_register(NULL, EE_WON_SCHEME_COLORS_AT),
    ee_won_comp_host_register(ee_won_comp_game_host),
    ee_won_gui_ref_register(WonGuiRef),
    true);

static intptr_t ImgTextBrowse(void* inText) { return PlatOpenURL(((std::string)GUIString((GUIStringData*)inText)).c_str()) != 0; }
static const EeWonLobbyAllocHosts kAllocHosts = {NULL, NULL, ImgTextBrowse};
[[maybe_unused]] static const bool sAllocHosts = (ee_won_lobby_alloc_hosts(&kAllocHosts), true);
static const bool sDlgAtRegistered = (ee_won_lobbytext_dialog_at(1, EE_WON_COMBO_PARTS_AT), true);

#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(Image, mRust) == 16, "widgets.rs IMAGE_RUST_AT");
static_assert(EE_WON_TEXT_ITEM_TEXT_AT + 8 == 48 && EE_WON_TEXT_ITEM_TEXT_AT + 16 == 56 && EE_WON_COMBO_PARTS_AT + 24 == 96,
              "widgets.rs ITEM_FONT_AT, ITEM_IMAGE_AT, COMBO_LIST_AT");
static_assert(offsetof(ChatCommandParser, mParser) == EE_WON_CHAT_PARSER_AT, "lobbytext.rs");
#pragma clang diagnostic pop

// ---- the EE lobby glue (ee_game won_glue.rs answers the rest first)
class EEALobbyAction : public EEAction {
public:
    EEALobbyAction(void (*inFunc)()) : mFunc(inFunc) { this->mClass = kEEActionLobbyCall; }
    void (*mFunc)();                        // +0x0c
};
static_assert(offsetof(EEALobbyAction, mFunc) == sizeof(EEAction), "screens actions_ffi.rs LobbyAction");
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(EEPSaveGameHeader, mGameOptions) == (sizeof(EeGameSaveHeaderFields) + 7) / 8 * 8, "won_glue.rs SAVE_HEADER_OPTIONS_AT");
#pragma clang diagnostic pop

static EEGameOptionsPlayer sEELobbyPlayer;
static EEGameOptionsPlayer sEELobbyHostMe;
static UWideString sEELocalAddress;
static ResourceConfigTablePtr sEELobbyResources;

static intptr_t GlueHost(EeWonEeGlueOp inOp, intptr_t a, intptr_t b, intptr_t, intptr_t, intptr_t, intptr_t)
{
    typedef EeWonEeGlueOp Op;
    switch (inOp) {
    case Op::SetProductName: ee_won_lobby_init_auth((const uint16_t*)L"EEAOC", 5, NULL); return 0;
    case Op::ScreenHold: return (intptr_t)LobbyGetContainer()->CreateRef();
    case Op::GlueLobbyShutdown: ee_won_lobby_shutdown(); return 0;
    case Op::HostMe: return (intptr_t)&sEELobbyHostMe;
    case Op::ServerNew: gCommunications = new EEServer(UWideString("TestGame"), gGamePreferences.mSettings.GetNetworkAdapter(), 0, 0, false, false); return 0;
    case Op::ProtocolLocalAddress: return (intptr_t)&reinterpret_cast<NEProtocol*>(a)->GetLocalAddress((unsigned long)b);
    case Op::GameAddressSet: sEELocalAddress = reinterpret_cast<LobbyGame*>(a)->MAddr(LobbyMF::GameAddress).GetHostString(true).c_str(); return 0;
    case Op::GameAddressRef: return (intptr_t)&sEELocalAddress;
    case Op::ResInit: sEELobbyResources = WONNewResourceTable(); return (intptr_t)sEELobbyResources->mTable;
    case Op::ResAddMusic: ee_won_cc_table_add_sound(sEELobbyResources.mPtr, "LobbyGlobal", "LobbyMusic", ee_won_eesound_music()); return 0;
    case Op::ResAddLoader: ee_won_lobby_add_loader(sEELobbyResources.mPtr, [](void* c) { ee_won_eeglue_call(EeWonEeGlueCall::GetComponents, (intptr_t)c, 0, 0); }); return 0;
    case Op::ResDone: sEELobbyResources = NULL; return 0;
    case Op::FindConnectDialog: return (intptr_t)ee_won_lobby_find_dialog_held(reinterpret_cast<void*>(a), EeWonLobbyDlgKind::Connect, "EELobbyConnectDialog", "EELobbyInit.cpp", 329);
    case Op::FindFileDialog: return (intptr_t)ee_won_lobby_find_dialog_held(reinterpret_cast<void*>(a), EeWonLobbyDlgKind::File, "EELobbyFileDialog", "EELobbyInit.cpp", 328);
    case Op::ActionNew: return (intptr_t) new EEALobbyAction(reinterpret_cast<void (*)()>(a));
    case Op::ActionDereference: reinterpret_cast<EEALobbyAction*>(a)->Dereference(); return 0;
    case Op::PlayerRecord: return (intptr_t)static_cast<EeAppOptionsPlayerFields*>(&sEELobbyPlayer);
    }
    return 0;
}
[[maybe_unused]] static const bool sGlueHostSet = (ee_app_won_glue_set_game_host(GlueHost), true);
}
