// Written by won_leaf34_gen.py (retired in R6 WON GUI round 44: the units it read, GuiHost.cpp and Button.cpp's
// leaf hosts, were folded or moved to Rust) from the tree of R6 WON round 34, frozen since: the new BrowserComponent and ListAreaToolTip (their
// declarations in WONLobbyGUI.h) and their hosts' cases, the lobby's formatting functions over the Rust GetStr, and
// the measures and paints of ImageButton, TextListItem, MenuItem, Background and ComponentListItem with their hosts,
// as they are, over
// won_leaf34_world.h. A frozen golden of round 34's hosts (the game's are Rust since).
namespace LfNew {
using namespace Lf;
typedef EeWonBrowserOp Bo;
typedef EeWonTipOp To;
typedef EeWonLeafOp Lo;
static intptr_t MutBrowser(void*, EeWonBrowserOp, intptr_t, intptr_t);
static intptr_t MutTip(void*, EeWonTipOp, intptr_t, intptr_t);
static intptr_t MutImgBtn(void*, EeWonLeafOp, intptr_t, intptr_t);
static intptr_t MutTextItem(void*, EeWonLeafOp, intptr_t, intptr_t);
static intptr_t MutMenu(void*, EeWonLeafOp, intptr_t, intptr_t);
static intptr_t MutBg(void*, EeWonLeafOp, intptr_t, intptr_t);
static intptr_t MutCompItem(void*, EeWonLeafOp, intptr_t, intptr_t);
static GUIString gEmptyGUIString;
class BrowserComponent : public Container {
public:
    BrowserComponent();
    virtual ~BrowserComponent();
    virtual void AddedToParent() { this->BCall(EeWonBrowserCall::AddedToParent); }
    void SetTransparent(bool t) { this->BCall(EeWonBrowserCall::SetTransparent,t); }
    void SetScroller(Scroller* s) { this->BCall(EeWonBrowserCall::SetScroller,(intptr_t)s); }
    void SetFontSize(HTMLFontSize size) { this->BCall(EeWonBrowserCall::SetFontSize,size); }
    void Reset() { this->BCall(EeWonBrowserCall::Reset); } // empties the view
    void Refresh() { this->BCall(EeWonBrowserCall::Refresh); } // shows the current location again
    void Stop() {}
    void Back() {}
    void Forward() {}
    bool StopButtonEnabled() { return false; }
    bool BackButtonEnabled() { return false; }
    bool ForwardButtonEnabled() { return false; }
    bool FindStr(const GUIString&,bool=true,bool=false) { return false; }
    // a file's text; a web address as text
    void Go(const GUIString& l,bool=false,bool=false,int=-1) { this->BCall(EeWonBrowserCall::Go,(intptr_t)l.mData->mText,l.length()); }
    // the readable ones of two page files, with a blank line between (the MOTD's and the terms of use's pages)
    void ShowFiles(const std::string& inFirst,const std::string& inSecond,bool inSkipFirstCharIfText)
    { this->BCall(EeWonBrowserCall::ShowFiles,(intptr_t)inFirst.data(),(intptr_t)inFirst.size(),(intptr_t)inSecond.data(),(intptr_t)inSecond.size(),inSkipFirstCharIfText); }
    TextArea* GetHTMLView() { return this->mHTMLView.get(); }
    const GUIString& GetCurStatus() { return gEmptyGUIString; } // (never set)
    SmartPtr<TextArea> mHTMLView;
    SmartPtr<Scroller> mScroller;
    EeWonBrowser* mRust;
private:
    intptr_t BCall(EeWonBrowserCall c,intptr_t a=0,intptr_t b=0,intptr_t cc=0,intptr_t d=0,intptr_t e=0)
    { return ee_won_browser_call(this->mRust,c,a,b,cc,d,e); }
};
class ListAreaToolTip : public Component {
public:
    ListAreaToolTip(ListArea* area) : mListArea(area) {} // no item
    virtual void Paint(Graphics& g) { this->TCall(EeWonTipCall::Paint,(intptr_t)&g); } // 0x2fb8d0, vtable +0x18
    void DoTip(ListItem* i) { this->TCall(EeWonTipCall::DoTip,(intptr_t)i); } //2fb9b0
    void EndTip() { this->TCall(EeWonTipCall::EndTip); } //2fbab0
    ListArea* mListArea; //30 borrowed
    SmartPtr<ListItem> mItem; // at +0x34
private:
    void TCall(EeWonTipCall c,intptr_t a=0) { ee_won_tip_call(this,MutTip,c,a); }
};
static intptr_t HostBrowser(void* inMe, EeWonBrowserOp op, intptr_t a, intptr_t b)
{
    BrowserComponent* t = (BrowserComponent*)inMe;
    Scroller* s = (Scroller*)a;
    switch (op) {
    case Bo::NewView: t->mHTMLView = new TextArea; return 0;
    case Bo::ViewNoScrollOnBottom: t->mHTMLView->SetTextFlags(TextFlag_ScrollOnBottom, false); return 0;
    case Bo::ScrollerAssign: t->mScroller = s; return 0;
    case Bo::ScrollerHasView: return s->GetScrollArea() == t->mHTMLView.get() ? 1 : 0;
    case Bo::ScrollerSetView: s->SetScrollArea(t->mHTMLView.get()); return 0;
    case Bo::SameSize: t->Fn2F6140(s, 3, t, 0, 0, 0, 0, 0); return 0; // CLI_SameSize = 3
    case Bo::AddChild: t->AddChild(s); return 0;
    case Bo::HasScroller: return t->mScroller.get() != NULL ? 1 : 0;
    case Bo::NewScrollContainer:
        return (intptr_t)static_cast<Scroller*>(static_cast<ScrollbarScroller*>(WONShellNew(EeWonShellKind::MsScrollContainer, (intptr_t)static_cast<ScrollArea*>(t->mHTMLView.get()))));
    case Bo::Ref: s->AddRef(); return 0;
    case Bo::Unref: s->Release(); return 0;
    case Bo::ScrollbarsConditional: static_cast<ScrollbarScroller*>(s)->SetScrollbarConditions(ScrollbarCondition_Conditional, ScrollbarCondition_Conditional); return 0;
    case Bo::BaseAddedToParent: t->Container::AddedToParent(); return 0;
    case Bo::ViewNoBackground: t->mHTMLView->SetBackground(Background(-1, -1)); return 0;
    case Bo::ViewGrabBg: t->mHTMLView->SetComponentFlags(ComponentFlag_GrabBG, a != 0); return 0;
    case Bo::ViewClear: t->mHTMLView->Clear(); return 0;
    case Bo::ViewAddText: t->mHTMLView->AddFormatedText(GUIString(std::wstring((const wchar_t*)a, (size_t)b)), false); return 0;
    case Bo::ViewTop: t->mHTMLView->SetOffsets(0, 0); return 0;
    case Bo::Invalidate: t->Invalidate(); return 0;
    }
    return 0;
}

BrowserComponent::BrowserComponent() { this->mRust = ee_won_browser_new(this, MutBrowser, sizeof(wchar_t)); }
BrowserComponent::~BrowserComponent() { ee_won_browser_free(this->mRust); }

static void OpenWith(Window* inWindow, PopupParams inParams) { inWindow->OpenPopup(inParams); }

static intptr_t HostTip(void* inMe, EeWonTipOp op, intptr_t a, intptr_t b)
{
    ListAreaToolTip* t = (ListAreaToolTip*)inMe;
    Graphics* g = (Graphics*)a;
    switch (op) {
    case To::BasePaint: t->Component::Paint(*g); return 0;
    case To::ItemIs: return t->mItem.get() == (ListItem*)a ? 1 : 0;
    case To::HasItem: return t->mItem.get() != NULL ? 1 : 0;
    case To::HasParent: return t->mParent != NULL ? 1 : 0;
    case To::SetItem: t->mItem = (ListItem*)a; return 0;
    case To::ItemTop: return t->mItem->mTop;
    case To::ItemWidth: return t->mItem->mWidth;
    case To::ItemHeight: return t->mItem->mHeight;
    case To::HasOwnScheme: return t->GetOwnColorScheme() != NULL ? 1 : 0;
    case To::ListScheme: return (intptr_t)t->mListArea->GetColorScheme();
    case To::ListLeftPad: return t->mListArea->GetLeftPad();
    case To::ListRightPad: return t->mListArea->GetRightPad();
    case To::ListTopPad: return t->mListArea->GetTopPad();
    case To::ListVertOffset: return t->mListArea->GetVertOffset();
    case To::ListWidth: return t->mListArea->Width();
    case To::Width: return t->Width();
    case To::Height: return t->Height();
    case To::ScrollPaint: t->mListArea->ScrollPaint(*g); return 0;
    case To::ListLocalToRoot: t->mListArea->LocalToRoot(((int*)a)[0], ((int*)a)[1]); return 0;
    case To::SetSize: t->SetSize((int)a, (int)b); return 0;
    case To::OpenPopup: OpenWith(t->mListArea->GetRoot(), PopupParams(t, EE_WON_TIP_POPUP_FLAGS, t->mListArea, (int)a, (int)b)); return 0;
    case To::ClosePopup: t->mListArea->GetRoot()->ClosePopup(t); return 0;
    }
    return 0;
}

GUIString WONLocalize(const GUIString& f, const GUIString* a, const GUIString* b, const GUIString* c, int n)
{ return (GUIStringData*)ee_won_gui_localize(&f, a, b, c, n); }
GUIString LobbyFormatString(const GUIString& f, const GUIString& a) { return (GUIStringData*)ee_won_gui_localize(&f, &a, NULL, NULL, 1); }
GUIString LobbyFormatString2(const GUIString& f, const GUIString& a, const GUIString& b) { return (GUIStringData*)ee_won_gui_localize(&f, &a, &b, NULL, 2); }
GUIString LobbyFormatString3(const GUIString& f, const GUIString& a, const GUIString& b, const GUIString& c)
{ return (GUIStringData*)ee_won_gui_localize(&f, &a, &b, &c, 3); }
#include "won_leaf34_paint_classes.h"
static intptr_t HostImgBtn(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b)
{
    ImageButton* t = (ImageButton*)inMe;
    PaintGraphics* g = (PaintGraphics*)a;
    switch (op) {
    case Lo::BtnHasImage: return t->mImages[a].get() != NULL ? 1 : 0;
    case Lo::BtnImageWidth: return t->mImages[a]->GetWidth();
    case Lo::BtnImageHeight: return t->mImages[a]->GetHeight();
    case Lo::BtnBasePaint: t->Component::Paint(*g); return 0;
    case Lo::BtnDisabled: return t->IsDisabled() ? 1 : 0;
    case Lo::BtnChecked: return t->IsChecked() ? 1 : 0;
    case Lo::BtnPressed: return t->IsPressed() ? 1 : 0;
    case Lo::BtnMouseOver: return t->IsMouseOver() ? 1 : 0;
    case Lo::BtnStretch: return t->mStretch ? 1 : 0;
    case Lo::BtnWidth: return t->Width();
    case Lo::BtnHeight: return t->Height();
    case Lo::BtnImageFit: t->mImages[a]->SetSize(t->Width(), t->Height()); return 0;
    case Lo::BtnDrawImage: g->DrawImage(t->mImages[b].get(), 0, 0); return 0;
    default: return 0;
    }
}

void ImageButton::GetDesiredSize(int& outWidth,int& outHeight)
{
    ee_won_leaf_call(this, MutImgBtn, EeWonLeafCall::ImageButtonSize, (intptr_t)&outWidth, (intptr_t)&outHeight);
}

void ImageButton::Paint(PaintGraphics& g) { ee_won_leaf_call(this, MutImgBtn, EeWonLeafCall::ImageButtonPaint, (intptr_t)&g, 0); }

static intptr_t HostTextItem(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b)
{
    TextListItem* t = (TextListItem*)inMe;
    PaintList* l = (PaintList*)a;
    switch (op) {
    case Lo::ItemHasFont: return t->mFont.get() != NULL ? 1 : 0;
    case Lo::ItemTakeListFont: t->mFont = l->mFont; return 0;
    case Lo::ItemColor: return (intptr_t)t->mColor;
    case Lo::ItemTakeListColor: t->mColor = l->GetTextColor(); return 0;
    case Lo::ItemHasImage: return t->mImage.get() != NULL ? 1 : 0;
    case Lo::ItemImageWidth: return t->mImage->GetWidth();
    case Lo::ItemImageHeight: return t->mImage->GetHeight();
    case Lo::ItemTextWidth: return t->mFont->GetStringWidth(t->mText);
    case Lo::ItemFontHeight: return t->mFont->GetHeight();
    case Lo::ItemWidthAt: return (intptr_t)&t->mWidth;
    case Lo::ItemHeightAt: return (intptr_t)&t->mHeight;
    case Lo::ItemSelected: return t->mSelected ? 1 : 0;
    case Lo::ItemListFlag: return l->ListFlagSet((int)b) ? 1 : 0;
    case Lo::ItemListSel: *(EeWonSelColor*)b = WONDrawSelOf(l->GetSelColor()); return 0;
    case Lo::ItemListPaintWidth: return l->GetPaintWidth();
    case Lo::ItemDraw: WONDrawOne(*(PaintGraphics*)a, *(const EeWonDrawOp*)b, WONDrawSlots(t->mFont.get(), &t->mText, t->mImage.get()), WONDrawNoCall()); return 0;
    default: return 0;
    }
}

void TextListItem::CalcDimensions(PaintList* inList) { ee_won_leaf_call(this, MutTextItem, EeWonLeafCall::TextItemMeasure, (intptr_t)inList, 0); }

void TextListItem::Paint(PaintGraphics& inGraphics,PaintList* inList)
{
    ee_won_leaf_call(this, MutTextItem, EeWonLeafCall::TextItemPaint, (intptr_t)&inGraphics, (intptr_t)inList);
}

static intptr_t HostMenu(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b)
{
    MenuItem* t = (MenuItem*)static_cast<TextListItem*>(inMe);
    switch (op) {
    case EeWonLeafOp::MenuDisabled: return t->mDisabled ? 1 : 0;
    case EeWonLeafOp::MenuHasSubMenu: return t->mSubMenu.get() != NULL ? 1 : 0;
    case EeWonLeafOp::MenuListSel: *(EeWonSelColor*)b = WONDrawSelOf(((PaintList*)a)->mSelColor); return 0;
    case EeWonLeafOp::MenuListViewWidth: return ((PaintList*)a)->GetViewWidth();
    default: return MutTextItem(inMe, op, a, b);
    }
}

void MenuItem::CalcDimensions(PaintList* area) { ee_won_leaf_call(static_cast<TextListItem*>(this), MutMenu, EeWonLeafCall::MenuItemMeasure, (intptr_t)area, 0); }

void MenuItem::Paint(PaintGraphics& g,PaintList* area)
{
    ee_won_leaf_call(static_cast<TextListItem*>(this), MutMenu, EeWonLeafCall::MenuItemPaint, (intptr_t)&g, (intptr_t)area);
}

static intptr_t HostBg(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b)
{
	Background* t = (Background*)inMe;
	PaintGraphics* g = (PaintGraphics*)a;
	switch (op) {
	case EeWonLeafOp::BgHasImage: return t->mImage.get() != NULL ? 1 : 0;
	case EeWonLeafOp::BgStretch: return t->mStretchImage ? 1 : 0;
	case EeWonLeafOp::BgUseOffsets: return t->mUseOffsets ? 1 : 0;
	case EeWonLeafOp::BgHasComponent: return t->mComponent.get() != NULL ? 1 : 0;
	case EeWonLeafOp::BgImageWidth: return t->mImage->GetWidth();
	case EeWonLeafOp::BgImageHeight: return t->mImage->GetHeight();
	case EeWonLeafOp::BgColor: return t->mColor;
	case EeWonLeafOp::BgBorderColor: return t->mBorderColor;
	case EeWonLeafOp::BgDraw: WONDrawOne(*g, *(const EeWonDrawOp*)b, WONDrawSlots(NULL, NULL, t->mImage.get()), WONDrawNoCall()); return 0;
	case EeWonLeafOp::BgCompSetSize: t->mComponent->SetSize((int)a, (int)b); return 0;
	case EeWonLeafOp::BgCompInvalidate: t->mComponent->Invalidate(); return 0;
	case EeWonLeafOp::BgCompPaint: t->mComponent->Paint(*g); return 0;
	default: return 0;
	}
}

void Background::Paint(PaintGraphics &g, int xpos, int ypos, int width, int height, int xoff, int yoff)
{
	ee_won_leaf_background(this, MutBg, (intptr_t)&g, xpos, ypos, width, height, xoff, yoff);
}

static intptr_t HostCompItem(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b)
{
    ComponentListItem* t = (ComponentListItem*)static_cast<ListItem*>(inMe);
    switch (op) {
    case Lo::CompItemHasComponent: return t->mComponent.get() != NULL ? 1 : 0;
    case Lo::CompItemWidth: return t->mComponent->Width();
    case Lo::CompItemHeight: return t->mComponent->Height();
    case Lo::ItemWidthAt: return (intptr_t)&t->mWidth;
    case Lo::ItemHeightAt: return (intptr_t)&t->mHeight;
    case Lo::CompItemSetParent: t->mComponent->mParent = (Container*)a; return 0;
    case Lo::CompItemAdded: t->mComponent->AddedToParent(); return 0;
    case Lo::CompItemBaseSetPos: t->PaintItem::SetPos((int)a, (int)b); return 0;
    case Lo::CompItemSetPos: t->mComponent->SetPos((int)a, (int)b); return 0;
    case Lo::CompItemSizable: return t->mIsSizable ? 1 : 0;
    case Lo::CompItemListPaintWidth: return ((PaintList*)a)->GetPaintWidth();
    case Lo::CompItemSetSize: t->mComponent->SetSize((int)a, (int)b); return 0;
    case Lo::CompItemMarkInvalid: t->mComponent->MarkInvalid(); return 0;
    case Lo::CompItemPaint: t->mComponent->Paint(*(PaintGraphics*)a); return 0;
    default: return 0;
    }
}

void ComponentListItem::CalcDimensions(PaintList*) { ee_won_leaf_call(static_cast<ListItem*>(this), MutCompItem, EeWonLeafCall::ComponentItemMeasure, 0, 0); }

void ComponentListItem::SetViewport(PaintList*,Container* viewport)
{
    ee_won_leaf_call(static_cast<ListItem*>(this), MutCompItem, EeWonLeafCall::ComponentItemViewport, 0, (intptr_t)viewport);
}

void ComponentListItem::SetPos(int x,int y) { ee_won_leaf_call(static_cast<ListItem*>(this), MutCompItem, EeWonLeafCall::ComponentItemSetPos, x, y); }

void ComponentListItem::Paint(PaintGraphics& g,PaintList* area) { ee_won_leaf_call(static_cast<ListItem*>(this), MutCompItem, EeWonLeafCall::ComponentItemPaint, (intptr_t)&g, (intptr_t)area); }

} // namespace LfNew
