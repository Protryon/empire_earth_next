#ifndef EE_WONAPI_WONLOBBYTEXTAREACONFIG_H
#define EE_WONAPI_WONLOBBYTEXTAREACONFIG_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "rust/won_gui/textobj.h"
#include "rust/won_gui/guitext.h" // the segments' and the format's statements
namespace WONAPI {
// The text area (R6 WON round 21): its layout, lines, selection, links and paint are the Rust TextArea
// (rust/crates/ee_won_gui/src/textobj.rs). R6 WON GUI round 50: Rust-made with its scroll area's and its own members
// (compmade.rs new_text_area, 0x007117c0) and no view: the C++ asks it ee_won_text_area_op.
// A segment: data the Rust TextArea holds a reference to and reads in place (gamewin.rs text_host_op): a plain one
// Rust-made (compmade.rs, R6 WON GUI round 49), the chat's ChatLink (LobbyNetCtrlHost.cpp) the C++ one, the
// original's TextSegmentBase, TextSegment and TextLink folded into it (round 50). The line breaks, alignments and
// wrapped pieces are the Rust area's own.
enum TextFlags {
    TextFlag_WordWrap=0x01,TextFlag_AllowSelection=0x02,TextFlag_ScrollOnBottom=0x04,
    TextFlag_ShowPartialLines=0x08,TextFlag_ScrollFullLine=0x10,TextFlag_DelayWordWrap=0x20
};
}
#endif
