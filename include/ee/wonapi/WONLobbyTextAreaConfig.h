#ifndef EE_WONAPI_WONLOBBYTEXTAREACONFIG_H
#define EE_WONAPI_WONLOBBYTEXTAREACONFIG_H
#include "ee/wonapi/WONLobbyGUI.h"
#include "rust/won_gui/textobj.h"
#include "rust/won_gui/guitext.h" // the segments' and the format's statements
namespace WONAPI {
// The text area (R6 WON round 21): its layout, lines, selection, links and paint are the Rust TextArea
// (rust/crates/ee_won_gui/src/textobj.rs); this is the type the lobby holds and the segments it makes.
class TextArea;
// A segment: data the Rust TextArea holds a reference to and reads in place (gamewin.rs text_host_op): a plain one
// Rust-made (compmade.rs, R6 WON GUI round 49), the chat's ChatLink (LobbyNetCtrlHost.cpp) the C++ one, the
// original's TextSegmentBase, TextSegment and TextLink folded into it (round 50). The line breaks, alignments and
// wrapped pieces are the Rust area's own.
enum TextFlags {
    TextFlag_WordWrap=0x01,TextFlag_AllowSelection=0x02,TextFlag_ScrollOnBottom=0x04,
    TextFlag_ShowPartialLines=0x08,TextFlag_ScrollFullLine=0x10,TextFlag_DelayWordWrap=0x20
};
// TextArea: a ScrollArea whose virtuals go to the Rust TextArea (ee_won_text_call); the C++ keeps what the lobby
// and the configs read and set (the fonts, the colours, the selection colours) and the C++ segments' making.
// TextArea's mTextColor and mLinkColor are the record EeWonTextAreaRec (records.rs)
class TextArea : public ScrollArea, public EeWonTextAreaRec {
public:
    // 0x007117c0: empty, word wrap and selection on, the TextArea/TextAreaLink fonts (the Rust area: the flags, limits,
    // indent and alignment; the statements guictor.rs's)
    TextArea() : EeWonTextAreaRec{} { ee_won_gui_construct(reinterpret_cast<void**>(&this->mRust), ee_won_text_new(this, ee_won_gui_text_game), this, ee_won_gui_text_game, EeWonGuiCtor::TextArea, 0); }
    ~TextArea() { ee_won_text_free(this->mRust); } // the Rust area gives its segments back
    void CheckSel(int x,int y,bool newStart) { this->Call(EeWonTextCall::CheckSel,x,y,newStart); }
    void Reset(bool justDisplay=false) { this->Call(EeWonTextCall::Reset,justDisplay); }
    // 0x00713c60, 0x00713c80, 0x00713da0: a text segment in the area's (or the given) colour and font
    void AddSegment(const GUIString& t,bool lb=false) { this->AddSegment(t,this->mTextColor,lb); }
    void AddSegment(const GUIString& t,int c,bool lb=false) { ee_won_gui_add_segment(this, ee_won_gui_text_game, &t, c, this->mFont.get(), lb); }
    void AddSegment(const GUIString& t,int c,Font* f,bool lb=false) { ee_won_gui_add_segment(this, ee_won_gui_text_game, &t, c, f, lb); }
    void LineBreak(int height=0) { this->Call(EeWonTextCall::LineBreak,height); }
    void Clear() { this->Reset(); }
    void SetFont(Font* font) { this->mFont=font; }
    void SetLinkFont(Font* font) { this->mLinkFont=font; }
    int GetNumLines() { return (int)this->Call(EeWonTextCall::GetNumLines); }
    // 0x00713ec0 (SDK spelling): one line-broken segment per CR, LF or CRLF line; the last breaks only with lb
    void AddFormatedText(const GUIString& t,bool lb=false) { ee_won_gui_add_formatted(this,ee_won_gui_text_game,&t,t.mData->mText,t.length(),sizeof(wchar_t),lb); }
    void SetTextFlags(int flags,bool on) { this->Call(EeWonTextCall::SetTextFlags,flags,on); }
    bool TextFlagSet(int theFlag) { return (this->Call(EeWonTextCall::TextFlags)&theFlag)!=0; }
    SmartPtr<Font> mFont,mLinkFont; // retained
    SelectionColor mSelColor;
    // (the link parameter, never read, and the text a copy gathers are gone: gamewin.rs, R6 WON GUI round 40)
    EeWonText* mRust;
private:
    intptr_t Call(EeWonTextCall c,intptr_t a=0,intptr_t b=0,intptr_t cc=0) { return ee_won_text_call(this->mRust,c,a,b,cc); }
};
// where the Rust area reads a segment's members in place (records.rs, R6 WON GUI round 46)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
EE_WON_AT(TextArea, mFont, EE_WON_TEXT_AREA_FONT_AT) EE_WON_AT(TextArea, mLinkFont, EE_WON_TEXT_AREA_FONT_AT + EE_WON_P)
EE_WON_AT(TextArea, mSelColor, EE_WON_TEXT_AREA_FONT_AT + 2 * EE_WON_P)
#pragma clang diagnostic pop
}
#endif
