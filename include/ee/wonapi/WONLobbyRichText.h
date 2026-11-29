#ifndef EE_WONAPI_WONLOBBYRICHTEXT_H
#define EE_WONAPI_WONLOBBYRICHTEXT_H
#include "ee/wonapi/WONLobbyTextAreaConfig.h"
namespace WONAPI {
// 0x34a1c0: format text into a text area: <n> line breaks, <cN>/<fN> colour and font changes, <sN>/<lN> inserted
// strings and segments (1-based; "<<" a literal '<'): guitext.rs's parse and run
inline void LobbyAppendFormattedText(TextArea* area,const GUIString& format,
    const GUIString*const* strings,int numStrings,const int* colors,int numColors,
    Font*const* fonts,int numFonts,TextSegmentBase*const* segments,int numSegments,
    bool lineBreak)
{
    EeWonFormatArgs args = { (const void*const*)strings,numStrings,colors,numColors,(void*const*)fonts,numFonts,(void*const*)segments,numSegments };
    ee_won_gui_text_append_formatted(area,ee_won_gui_text_game_sink(),format.mData->mText,format.length(),&args,lineBreak,area->mTextColor,area->mFont.get());
}
}
#endif
