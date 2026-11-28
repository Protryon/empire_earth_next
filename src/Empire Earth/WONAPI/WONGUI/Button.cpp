// The buttons' hosts (R6 WON GUI round 37: Button.cpp with ImageButton.cpp, MSButtonBase.cpp and WONButton.cpp).
// Button (R6 WON round 30): the Rust Button's calls out (rust/crates/ee_won_gui/src/btnobj.rs, EeWonGuiOp's button ops and
// the component ops it shares with the container), its constructor and destructor, the static functions' forwarders,
// the two virtuals subclasses override (HandleActivate, SetTextHook) and the click sound. The original's Button.cpp
// (the flags, the press and release, the keys, the repeat, the radio group, the default buttons) is the Rust object;
// each op here is a run of its C++ statements with no decision between them.
// UNIT-FLAGS: -O2 -MD -GR -GX -DEE_DINKUM_SXL233
#include <windows.h>
#include <string>
#include <vector>
#include <list>
#include <map>
#include "lle/LowLevelEngine.h"
#include "ee/EEWonNet.h"
#include "ee/wonapi/WONLobbyResource.h"
#include "rust/won_gui/soundobj.h" // the lobby's sounds
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONComponentFlags.h"
#include "rust/won_gui/btnobj.h"
#include "rust/won_gui/guihost.h"
#include "ee/wonapi/WONLobbyImageButton.h"
#include "rust/won_gui/leafpaint.h"
#include "rust/won_gui/itemobj.h"
#include "rust/won_gui/guidraw.h"
#include "rust/won_gui/msbtnobj.h"
#include "ee/wonapi/WONGUIDraw.h"
#include "ee/wonapi/WONGUIShell.h"
#include "rust/won_gui/wonbtnobj.h"
#include "rust/won_gui/comboobj.h"
#include <set>
#include "rust/won_gui/dialogobj.h"
#include "rust/won_gui/guictl.h"
#include "rust/won_gui/tabobj.h"
#include "ee/wonapi/WONSkinLayout.h"
#include <string.h>
#include "rust/won_gui/layoutobj.h"
#include "rust/won_gui/guiwin.h"
#include "ee/wonapi/WONLobbyBackground.h"
#include <deque>
#include "rust/won_gui/ctobj.h"
#include "rust/won_gui/rootobj.h"
#include "rust/won_gui/compmem.h"
#include "rust/won_gui/compobj.h"
#include "rust/won_gui/guilayout.h"
#include "rust/won_gui/gamewin.h"
using namespace WONAPI;

typedef EeWonGuiOp Op;

// t is NULL for the static functions' ops (those on a)
extern "C" intptr_t ee_won_guicpp_btn_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    (void)c; (void)d;
    Button* t = static_cast<Button*>((Component*)inComp);
    switch (op) {
    // (Component's own virtuals, the references, the siblings, the flags, the repaints, the focus, the timer and
    // BtnOf are gamewin.rs common_op's in the game: R6 WON GUI round 38)
    case Op::BtnHandleActivate: return t->HandleActivate() ? 1 : 0;
    case Op::BtnSetTextHook: t->SetTextHook(*(const GUIString*)a); return 0;
    case Op::BtnHasClickSound: return t->mClickSound.get() != NULL ? 1 : 0;
    case Op::BtnPlayClick: ee_won_sound_call((EeWonSound*)t->mClickSound.get(), EeWonSoundCall::Play, 0); return 0;
    default: return 0;
    }
}

namespace WONAPI {
// Creates a button that takes focus (the Rust button: no flags, not pressed)
Button::Button() : mBtn(ee_won_btn_make(static_cast<Component*>(this),ee_won_guicpp_btn_call)) {}
// Destroys the button (the Rust button; the click sound is a member)
Button::~Button() { ee_won_btn_free(this->mBtn); }

// Lets an activation fire its event (always true here)
bool Button::HandleActivate() { return true; }

void Button::SetTextHook(const GUIString&) {}
// Copies another button's flags and click sound
void Button::CopyAttributes(Button* from)
{
    this->BCall(EeWonBtnCall::CopyAttributes,(intptr_t)from->mBtn);
    this->mClickSound=from->mClickSound;
}
// Sets the sound played when the button is pressed
void Button::SetClickSound(Sound* sound) { this->mClickSound=sound; }
}

// ---- ImageButton.cpp until R6 WON GUI round 37
using namespace WONAPI;
// Creates an image button that takes focus but not tab focus, with stretching off
ImageButton::ImageButton() : mStretch(false) { ee_won_btn_image_init(this->mBtn,static_cast<Component*>(this)); }
// Destroys the image button (members only)
ImageButton::~ImageButton() {}
typedef EeWonLeafOp Lo;
// the button's calls for leafpaint.rs (R6 WON round 34: GetDesiredSize and Paint are Rust's), one statement each
extern "C" intptr_t ee_won_guicpp_imgbtn_call(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b)
{
    ImageButton* t = (ImageButton*)inMe;
    switch (op) {
    // (the images, their sizes and draw and the stretch flag are leafpaint.rs's, read in place: R6 WON GUI round 39)
    case Lo::BtnBasePaint: t->Component::Paint(*(Graphics*)a); return 0;
    default: return 0;
    }
}
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(sizeof(SmartPtr<Image>) == sizeof(void*) && offsetof(ImageButton, mStretch) == offsetof(ImageButton, mImages) + 5 * sizeof(void*),
              "leafpaint.rs reads ImageButton's images and stretch flag");
[[maybe_unused]] static const bool sImgBtnAt = (ee_won_leaf_imgbtn_register(offsetof(ImageButton, mImages)), true);
#pragma clang diagnostic pop
// Returns the largest width and height among the button's five state images
void ImageButton::GetDesiredSize(int& outWidth,int& outHeight)
{
    ee_won_leaf_call(this, ee_won_guicpp_imgbtn_call, EeWonLeafCall::ImageButtonSize, (intptr_t)&outWidth, (intptr_t)&outHeight);
}
// Draws the image for the current state (disabled, checked, down, over), falling back to the normal image,
// resizing it to the button first when stretching
void ImageButton::Paint(Graphics& g) { ee_won_leaf_call(this, ee_won_guicpp_imgbtn_call, EeWonLeafCall::ImageButtonPaint, (intptr_t)&g, 0); }

// ---- MSButtonBase.cpp until R6 WON GUI round 37
// MSButtonBase (R6 WON round 35): the Rust MSButtonBase (rust/crates/ee_won_gui/src/msbtnobj.rs) holds the colours,
// alignments, focus style, pads and flags and runs every method; this is its host (its calls out: the base
// Component, the wrapped text, the button's state, the Graphics) and the constructor and destructor.

// the Rust's check box colour is StandardColor_Text (msbtnobj.rs SYS_TEXT)
static_assert(StandardColor_Text==14,"msbtnobj.rs SYS_TEXT");

extern "C" intptr_t ee_won_guicpp_msbtn_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    (void)d;
    MSButtonBase* t = (MSButtonBase*)inComp;
    switch (op) {
    // (the wrapped text's methods are wrapobj.rs's in the game: R6 WON GUI round 40)
    case Op::SkinBoxPainter: // the check box's or radio button's default painter function (never replaced), 13 x 13
        WONMsPaint(*(Graphics*)a,WONMsPaintOf((EeWonMsBox)b == EeWonMsBox::Checkbox ? EeWonMsPaintKind::Check : EeWonMsPaintKind::Radio,13,13,(t->IsPressed()?EE_WON_MSPAINT_PRESSED:0)|(t->IsChecked()?EE_WON_MSPAINT_CHECKED:0)));
        return 0;
    case Op::Draw: WONDrawOne(*(Graphics*)a, *(const EeWonDrawOp*)b, WONDrawSlots(NULL, NULL, NULL, t->mText.get()), WONDrawNoCall()); return 0;
    default: return 0; // (the size and the button's state: gamewin.rs common_op's)
    }
}

// Creates a button base with unwrapped centred text in the MSButton font and 2-pixel padding (the Rust button holds
// the colours, alignments, focus style and pads)
MSButtonBase::MSButtonBase() {
    this->mMsb=ee_won_msbtn_new(this,ee_won_guicpp_msbtn_call);
    this->mText=WrappedText::New();
    this->mText->SetWrap(false);
    this->mText->SetFont(this->GetNamedFont("MSButton"));
}
// Destroys the button base: the Rust button goes
MSButtonBase::~MSButtonBase() { ee_won_msbtn_free(this->mMsb); }

// ---- WONButton.cpp until R6 WON GUI round 37
// Skinned button (R6 WON round 35): the Rust WONButton (rust/crates/ee_won_gui/src/wonbtnobj.rs) holds the states, the
// wrapped text per font, the pads, colours, flags and alignments and runs every method; this is its host (its calls
// out: the base Button, the wrapped texts, the images, the fonts, the button's state, the Graphics). Since R6
// WONLobby round 24 the button is the shell kind WonButton (WONGUIShell.h, shell_won.rs).

static WrappedText* Txt(intptr_t a) { return (WrappedText*)a; }
static Image* Img(intptr_t a) { return (Image*)a; }

extern "C" intptr_t ee_won_guicpp_wonbtn_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    WONButton* t = (WONButton*)inComp;
    switch (op) {
    case Op::WbBaseCopy: t->Button::CopyAttributes((Button*)a); return 0;
    // (a wrapped text's methods and New are wrapobj.rs game_wrap_op's: R6 WON GUI rounds 40-41)
    // (WbImage, WbFont and the texts' references are gamewin.rs wonbtn_op's in the game: R6 WON GUI round 38)
    case Op::Draw: WONDrawOne(*(Graphics*)a, *(const EeWonDrawOp*)b, WONDrawSlots(NULL, NULL, Img(c), Txt(d)), WONDrawNoCall()); return 0;
    default: return 0; // (the size and the button's state: gamewin.rs common_op's)
    }
}

// ---- ComboBox.cpp until R6 WON GUI round 39
// The containers' controls' hosts (R6 WON GUI round 37: ComboBox.cpp with DialogBehavior.cpp, TabCtrl.cpp,
// SkinnedContainers.cpp and ChildLayouts.cpp).
// ComboBox (R6 WON round 28): the Rust ComboBox's calls out (rust/crates/ee_won_gui/src/comboobj.rs, EeWonGuiOp's combo
// ops; the container's fall back to Container.cpp's), its constructor, destructor and list box setter. The original's
// ComboBox.cpp (the list box's size and popup, the selection, the keys, the events, no-typing, enabling) is the Rust
// object; each op here is a run of its C++ statements with no decision between them.

typedef EeWonGuiOp Op;

static Component* Comp(intptr_t a) { return (Component*)a; }
static TextListItem* Item(intptr_t a) { return (TextListItem*)a; }

// the ops on a child component (`a`) that the combo box's, the dialog's, the tab controls' and the layouts'
// hosts share, and their own base's; any other the container's (none for a layout, `t` NULL)
static intptr_t CtlOp(Container* t, Op op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    switch (op) {
    // (a child's place, size, visibility, control id and references are gamewin.rs common_op's in the game)
    case Op::ChildSetEnabled: Comp(a)->SetEnabled(b != 0); return 0;
    case Op::ButtonSetFlags: static_cast<Button*>(Comp(a))->SetButtonFlags((int)b, c != 0); return 0;
    case Op::ButtonSetCheck: static_cast<Button*>(Comp(a))->SetCheck(b != 0, false); return 0;
    case Op::DlgClick: static_cast<Button*>(Comp(a))->Fn2F3440(); return 0;
    case Op::ComponentHandleEvent: t->Component::HandleComponentEvent((ComponentEvent*)a); return 0;
    default: return t != NULL ? ContainerHostCall(t, op, a, b, c, d) : 0;
    }
}

extern "C" intptr_t ee_won_guicpp_combo_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    ComboBox* t = static_cast<ComboBox*>((Component*)inComp);
    switch (op) {
    // (the list area's methods and an item's width are comboobj.rs game_list_op's in the game: R6 WON GUI round 38;
    // the parts, the input box's calls, the item's text, the undo text and the popup its game_combo_op's: round 41)
    case Op::ComboInsertString: return (intptr_t)t->mListArea->InsertString(*(const GUIString*)a, (int)b);
    case Op::ComboDeliverSel: t->DeliverEvent(ComboSelChangedEvent(t, Item(a), b != 0), false); return 0;
    default: return CtlOp(t, op, a, b, c, d);
    }
}

namespace WONAPI {
// Creates a combo box that takes focus and passes input to its children (the Rust combo box: the list hidden, a
// 200 x 150 list box)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
[[maybe_unused]] static const bool sComboAt = (ee_won_combo_parts_register(offsetof(ComboBox, mEdit), offsetof(ComboBox, mButton),
                                                                        offsetof(ComboBox, mListBox), offsetof(ComboBox, mListArea)), true);
#pragma clang diagnostic pop
ComboBox::ComboBox() : mCombo(ee_won_combo_make(static_cast<Component*>(this),ee_won_guicpp_combo_call,this->mCt)) {}
// Destroys the combo box, first detaching it from its list box's listeners (the Rust combo box)
ComboBox::~ComboBox() { ee_won_combo_free(this->mCombo); }
// Sets the popup list box and attaches the list area to it if it is not already its scroll area
void ComboBox::SetListBox(Scroller* inListBox)
{
    this->BCall(EeWonComboCall::SetListBox,(intptr_t)static_cast<Component*>(inListBox));
}
}

// ---- DialogBehavior.cpp until R6 WON GUI round 37
// Dialog (R6 WON round 26): the Rust Dialog's calls out (rust/crates/ee_won_gui/src/dialogobj.rs, EeWonGuiOp's dialog
// ops; the container's fall back to Container.cpp's), its constructor, destructor and default button. The original's
// DialogBehavior.cpp (dragging, focus, Escape and Enter, the default button) is the Rust object.

extern "C" intptr_t ee_won_guicpp_btn_call(void*, EeWonGuiOp, intptr_t, intptr_t, intptr_t, intptr_t); // Button.cpp
extern "C" intptr_t ee_won_guicpp_dlg_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    Dialog* t = static_cast<Dialog*>((Component*)inComp);
    switch (op) {
    // (Button::SetDialogDefaultButton and UnSetDialogDefaultButton, 0x2f31c0 and 0x2f3230: the Rust button's statics)
    case Op::DlgDefaultButton: ee_won_btn_static(ee_won_guicpp_btn_call, a ? EeWonBtnStatic::SetDialogDefault : EeWonBtnStatic::UnSetDialogDefault, b); return 0;
    // (the original's BringToTop compared the child's parent with `this` before reading itself; the Rust asks only
    // with a next sibling, so a parent exists, and the guard keeps a NULL parent unread: round 30's hazard)
    case Op::DlgBringToTop: if (t->mParent != NULL) t->mParent->BringToTop(t); return 0;
    case Op::DlgInvalidateRect: t->InvalidateRect(*(WONRectangle*)a); return 0;
    case Op::DlgEndDialog: t->GetRoot()->EndDialog((int)a, (Component*)b); return 0;
    case Op::DlgIsModal: return t->GetRoot()->mManager->GetModalComponent() == t ? 1 : 0;
    case Op::DlgIsDefault: return ((Button*)(Component*)a)->IsDefaultButton() ? 1 : 0;
    default: return CtlOp(t, op, a, b, c, d);
    }
}

namespace WONAPI {
// Creates a focusable, draggable dialog that grabs its background, stays inside the root window and ignores Escape
// (the Rust dialog: no drag, drag allowed and kept in the root, the Escape result -1, no default button)
Dialog::Dialog() : mDlg(ee_won_dlg_make(static_cast<Component*>(this),ee_won_guicpp_dlg_call,this->mCt)) {}
// Destroys the dialog: the Rust dialog gives the default button back (the implicit destructor in the original)
Dialog::~Dialog() { ee_won_dlg_free(this->mDlg); }
// Sets the button that Enter activates (held by reference)
void Dialog::SetDefaultButton(Button* button) { this->DCall(EeWonDlgCall::SetDefaultButton,(intptr_t)static_cast<Component*>(button)); }
}

// ---- TabCtrl.cpp until R6 WON GUI round 37
// TabBar and TabCtrl (R6 WON round 27): the Rust objects' calls out (rust/crates/ee_won_gui/src/tabobj.rs, EeWonGuiOp's
// tab ops; the container's fall back to Container.cpp's), the constructors and destructors. The original's
// TabCtrl.cpp (the tabs' places and selection, the bar's scroll and arrows, the page area, focus and keys) is the
// Rust objects; each op here is a run of its C++ statements with no decision between them.

extern "C" intptr_t ee_won_guicpp_tab_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    Container* t = static_cast<Container*>((Component*)inComp);
    switch (op) {
    case Op::TabTextIs: return static_cast<Button*>(Comp(a))->GetText() == *(const GUIString*)b ? 1 : 0;
    case Op::TabAddLayoutPoint: t->AddLayoutPoint(static_cast<LayoutPoint*>(Comp(a))); return 0;
    case Op::TabNewContainer: return (intptr_t)static_cast<Component*>(new Container);
    case Op::TabNewBar: return (intptr_t)static_cast<Component*>(new TabBar((EeWonTabCtrl*)a));
    case Op::TabBarOf: return (intptr_t)static_cast<TabBar*>(Comp(a))->mBar;
    case Op::TabNewPoint: return (intptr_t)static_cast<Component*>((static_cast<TabCtrl*>(t)->mContainerLayout = new LayoutPoint, static_cast<TabCtrl*>(t)->mContainerLayout.get()));
    default: return CtlOp(t, op, a, b, c, d);
    }
}

namespace WONAPI {
// Creates a tab bar for its tab control (the Rust bar: no tab, none selected, a 4-pixel overlap)
TabBar::TabBar(EeWonTabCtrl* inCtrl) : mBar(ee_won_tabbar_new(static_cast<Component*>(this),ee_won_guicpp_tab_call,this->mCt,inCtrl)) {}
// Destroys the tab bar: the Rust bar gives the buttons back
TabBar::~TabBar() { ee_won_tabbar_free(this->mBar); }
// Creates a tab control with 5-pixel padding and no tabs: the Rust control makes its tab bars and their containers
// (the TabNew* ops), holds them, sets them up and adds them with the page area's layout point (tabobj.rs make_parts)
TabCtrl::TabCtrl() { ee_won_tab_make(static_cast<Component*>(this),ee_won_guicpp_tab_call,this->mCt,&this->mTab); }
// Destroys the tab control: the Rust control gives the arrows back (its members go after)
TabCtrl::~TabCtrl() { ee_won_tab_free(this->mTab); }
}

// ---- SkinnedContainers.cpp until R6 WON GUI round 37
// The host of the skins' layouts (R6 WON round 37: rust/crates/ee_won_gui/src/skinlay.rs lays out MSComboBox,
// MSScrollContainer, MSListCtrl, WONComboBox, WONScrollContainer and WONListCtrl and sizes WONComboBox,
// MSEtchedFrameGroup and WONSimpleButton). R6 WONLobby round 23: the WON skin's widgets are shell kinds
// (shell_won.rs) that answer their own fields, header and images; this answers the combo boxes' and scroll
// containers' parts and the calls on other components.
// ---- the skins' layouts' host (skinlay.rs EeWonSkinLay): the receiver's parts and fields by the layout's kind, and the
// calls each layout makes
namespace WONAPI {
typedef EeWonSkinLay SL;
typedef EeWonSkinLayKind SK;
typedef EeWonSkinPart SP;
typedef EeWonSkinField SF;
template <class C> static intptr_t SkinScrollPart(C* t, intptr_t which)
{
    switch ((SP)which) {
    case SP::ScrollArea: return (intptr_t)static_cast<Component*>(t->GetScrollArea());
    case SP::VertBar: return (intptr_t)static_cast<Component*>(t->GetScrollbar(true));
    case SP::HorzBar: return (intptr_t)static_cast<Component*>(t->GetScrollbar(false));
    default: return 0;
    }
}
// the parts the kinds do not hold (a combo box's, a scroll container's: their base classes'); fields are the kinds'
static intptr_t SkinPart(Component* c, SK k, intptr_t which)
{
    switch (k) {
    // (a combo box's are comboobj.rs's in place: R6 WON GUI round 41)
    case SK::MsScroll: case SK::MsList: case SK::WonScroll: case SK::WonList: case SK::WonListTextHeader: case SK::WonListHeader:
        return SkinScrollPart(static_cast<ScrollbarScroller*>(c), which);
    default: return 0;
    }
}
}

extern "C" intptr_t ee_won_guicpp_skin_call(void* inMe, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    Component* m = (Component*)inMe;
    Component* x = (Component*)b; // (the bounds and visibility the layouts read are compmem.rs's block)
    if (op != EeWonGuiOp::SkinLay) return 0;
    switch ((SL)a) {
    case SL::Part: return SkinPart(m, (SK)b, c);
    case SL::SetPosSize: x->SetPosSize(((const int*)c)[0], ((const int*)c)[1], ((const int*)c)[2], ((const int*)c)[3]); return 0;
    case SL::DesiredSize: x->GetDesiredSize(((int*)c)[0], ((int*)c)[1]); return 0;
    case SL::SetLeftPad: static_cast<InputBox*>(x)->SetLeftPad((int)c); return 0;
    case SL::ListCount: return static_cast<ListArea*>(x)->GetNumItems();
    case SL::ListTotalWidth: return static_cast<ListArea*>(x)->GetTotalWidth();
    case SL::SetColumnWidth: static_cast<MultiListArea*>(static_cast<ScrollbarScroller*>(m)->GetScrollArea())->SetColumnWidth((int)b, (int)c, false); return 0;
    default: return 0;
    }
}

// ---- ChildLayouts.cpp until R6 WON GUI round 37
// The child layouts (R6 WON round 31): the Rust layout manager's and instructions' calls out
// (rust/crates/ee_won_gui/src/layoutobj.rs, EeWonGuiOp's layout ops), the instruction shell's Make and destructor, and
// CenterLayout::Center (R6 WON GUI round 35: the manager is the Rust container's, the instruction classes one shell). The original's
// ChildLayouts.cpp, ChildLayoutsAdvanced.cpp's Execute bodies and DoCalc, and CenterLayoutExecute.cpp are the Rust
// objects.

// every op a layout object makes is on a component or an instruction it is given (never on its own shell)
// (SetSizeAtLeast and the instructions' references are gamewin.rs common_op's in the game: R6 WON GUI round 38)
extern "C" intptr_t ee_won_guicpp_layout_call(void*, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t)
{
    return CtlOp(NULL, op, a, b, c, 0);
}

namespace WONAPI {
// Destroys an instruction: its Rust instruction (the list borrows its components)
ChildLayoutInstructionBase::~ChildLayoutInstructionBase() { ee_won_layout_free(this->mLay); }
// the record's numbers are layoutobj.rs's (R6 WON round 33)
void ChildLayoutInstructionBase::Make(EeWonLayoutKind k, Component* r0, Component* r1, int i0, int i1, int i2, bool h,
                                      bool v)
{
    this->mLay = ee_won_layout_new_basic(this, ee_won_guicpp_layout_call, k, r0, r1, i0, i1, i2, h, v);
}
void ChildLayoutInstructionBase::Make(const EeWonLayoutInit& init)
{
    this->mLay = ee_won_layout_new(this, ee_won_guicpp_layout_call, &init);
}

// Centres a child in its parent once, horizontally and/or vertically (the original's temporary centre layout is the
// Rust's)
void CenterLayout::Center(Component* parent, Component* child, bool horz, bool vert)
{
    ee_won_layout_center(ee_won_guicpp_layout_call, (intptr_t)parent, (intptr_t)child, horz, vert);
}
}

// ---- TextListItem.cpp until R6 WON GUI round 39
// The list items' and backgrounds' leaf hosts (R6 WON GUI round 37: TextListItem.cpp with MenuBehavior.cpp,
// ComponentListItemAdapters.cpp, ListControlAdapters.cpp and Background.cpp). Text list items: size, sort order and
// painting (file name inferred). R6 WON round 34: the measure and the paint are Rust's
// (rust/crates/ee_won_gui/src/leafpaint.rs); this is their host, one statement per op (the menu items' host passes
// the others here).
typedef EeWonLeafOp Lo;
// ListItem's record EeWonListItemRec (records.rs), read and set in place in the game
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(offsetof(ListItem, mSelected) == EE_WON_LIST_ITEM_AT, "records.rs's EeWonListItemRec");
// where leafpaint.rs reads the text items', menu items', component items', backgrounds' and lists' members in the game
// (R6 WON GUI round 40)
static const EeWonLeafAt kTextItemAt = {offsetof(TextListItem, mText),
    offsetof(TextListItem, mFont), offsetof(TextListItem, mImage), offsetof(MenuItem, mSubMenu),
    offsetof(ListArea, mFont), offsetof(ListArea, mSelColor),
    offsetof(ListArea, mPane), offsetof(Font, mRust), offsetof(ComponentListItem, mComponent),
    offsetof(Background, mImage), offsetof(Background, mComponent)};
// the items' records (records.rs), read and set in place in the game
static_assert(offsetof(TextListItem, mColor) == EE_WON_TEXT_LIST_ITEM_AT, "records.rs's EeWonTextListItemRec");
static_assert(offsetof(MenuItem, mMenuId) == EE_WON_MENU_ITEM_AT, "records.rs's EeWonMenuItemRec");
static_assert(offsetof(ComponentListItem, mIsSizable) == EE_WON_COMP_LIST_ITEM_AT, "records.rs's EeWonCompListItemRec");
static_assert(offsetof(ListArea, mTextColor) == EE_WON_LIST_AREA_AT, "records.rs's EeWonListAreaRec");
// Background's record EeWonBackgroundRec (records.rs), read in place in the game
static_assert(offsetof(Background, mColor) == EE_WON_BACKGROUND_AT, "records.rs's EeWonBackgroundRec");
#pragma clang diagnostic pop
[[maybe_unused]] static const bool sTextItemAt = (ee_won_leaf_members_register(&kTextItemAt), true);
extern "C" intptr_t ee_won_guicpp_compitem_call(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b);
extern "C" intptr_t ee_won_guicpp_textitem_call(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b)
{
    TextListItem* t = (TextListItem*)inMe;
    switch (op) {
    // (the item's, the menu item's and the list's reads are leafpaint.rs text_item_op's in the game: R6 WON GUI round 40)
    case Lo::ItemDraw: WONDrawOne(*(Graphics*)a, *(const EeWonDrawOp*)b, WONDrawSlots(t->mFont.get(), &t->mText, t->mImage.get()), WONDrawNoCall()); return 0;
    default: return 0;
    }
}
// (TextListItem's, MenuItem's and ComponentListItem's measures, paints, compares and forwards are itemobj.rs's by
// the item's kind: R6 WON GUI round 43)

// ---- MenuBehavior.cpp until R6 WON GUI round 37
// Menu item measure and drawing (file name inferred; the popup menu's input is the Rust PopupMenu, menuobj.rs)
// The submenu delay, the swallowed first release, the keyboard mode's end, an item's size and the submenu's place
// are ee_won's guiwin module (rust/crates/ee_won_gui/src/guiwin.rs); the keys and the submenus' open, close and
// selection rules are its guimenu module (guimenu.rs); this unit keeps the menus and submenus; the item's paint is guidraw's menu_item.

namespace WONAPI {

// ---- the menu item's constructor and the popup menu's AddItem overloads (MenuItemLifetime.cpp and MenuAddItem.cpp
// until R6 WON GUI round 36)
// Creates an enabled menu item with the given text and menu id 0 (its listener, never set, went: R6 WON GUI round 43)
MenuItem::MenuItem(const GUIString& text) :TextListItem(text),EeWonMenuItemRec{0,false} { this->mKind=EeWonListItemKind::Menu; }
// Adds a text item with a menu id (0x006fd440; 0x006fd460 added a listener, always NULL)
MenuItem* PopupMenu::AddItem(const GUIString& text,int id) { return this->AddItem(text,static_cast<NativeImage*>(NULL),id); }
// Adds a menu item with text, icon and menu id, resizes the menu to fit and returns the item
MenuItem* PopupMenu::AddItem(const GUIString& text,NativeImage* icon,int id)
{
    SmartPtr<MenuItem> item=new MenuItem(text);
    item->mMenuId=id;
    item->mImage=icon;
    this->InsertItem(item.get());
    this->SetSizeEqualToTotal(-1,-1);
    return item.get();
}
}

// ---- ComponentListItemAdapters.cpp until R6 WON GUI round 37
// ComponentListItem: a list item that hosts a component (file name inferred); its size, viewport and place are
// Rust's (rust/crates/ee_won_gui/src/leafpaint.rs, R6 WON round 34) over this unit's host
// the item's reads and calls for leafpaint.rs (R6 WON round 34: its size, viewport and place are Rust's)
extern "C" intptr_t ee_won_guicpp_compitem_call(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b)
{
    ComponentListItem* t = (ComponentListItem*)static_cast<ListItem*>(inMe);
    switch (op) {
    // (the members and the component's non-virtual calls are leafpaint.rs member_op's in the game: R6 WON GUI round 40)
    case Lo::CompItemAdded: t->mComponent->AddedToParent(); return 0;
    case Lo::CompItemPaint: t->mComponent->Paint(*(Graphics*)a); return 0;
    default: return 0;
    }
}
// the item hosts itemobj.rs's paths for the game's items send their draws and component virtuals to
[[maybe_unused]] static const bool sItemHosts = (ee_won_item_hosts_register(ee_won_guicpp_textitem_call, ee_won_guicpp_compitem_call), true);
namespace WONAPI {
// Destroys the list item, releasing its component (emitted at 0x006fdaa0)
ComponentListItem::~ComponentListItem() {}
}

// ---- ListControlAdapters.cpp until R6 WON GUI round 37
// List box text colour and number sort (file name inferred)
namespace WONAPI {
// Returns the list box's text colour
int ListArea::GetTextColor() { return this->mTextColor; }
// Compares two text items by the numbers their texts start with
int ListArea::NumberSortFunc(ListArea*,const ListItem* left,const ListItem* right)
{
    return ((TextListItem*)left)->mText.ToInt(0)-((TextListItem*)right)->mText.ToInt(0);
}
}

// ---- Background.cpp until R6 WON GUI round 37
// Component backgrounds: fill colour, border colour, tiled or stretched image, or a painted component

// The constructors over WONLobbyBackground.h's defaults (Init, 0x335cb0, is its member initialisers since R6 WON GUI
// round 36): the standard colour 13, a background that tiles an image, a fill and border colour, one drawn by a
// component (the out-of-line bodies keep the SmartPtr members' types incomplete in the header)
Background::Background() : EeWonBackgroundRec{(int)0x8000000d, -1, true, false, false} {}
Background::Background(Image* theImage) : EeWonBackgroundRec{-1, -1, true, false, false}, mImage(theImage) {}
Background::Background(int theColor, int theBorderColor) : EeWonBackgroundRec{theColor, theBorderColor, true, false, false} {}
Background::Background(Component* theComponent) : EeWonBackgroundRec{-1, -1, true, false, false}, mComponent(theComponent) {}

// the background's reads and calls for leafpaint.rs (R6 WON round 34: the paint is Rust's), one statement each
extern "C" intptr_t ee_won_guicpp_background_call(void* inMe, EeWonLeafOp op, intptr_t a, intptr_t b)
{
	Background* t = (Background*)inMe;
	Graphics* g = (Graphics*)a;
	switch (op) {
	// (the members and the component's SetSize and Invalidate are leafpaint.rs member_op's in the game: R6 WON GUI round 40;
	// the image's draw, round 43)
	case EeWonLeafOp::BgCompPaint: t->mComponent->Paint(*g); return 0;
	default: return 0;
	}
}
// the widgets' backgrounds painted from Rust (leafpaint.rs game_background_paint: R6 WON GUI round 43)
[[maybe_unused]] static const bool sBgHost = (ee_won_leaf_background_host_register(ee_won_guicpp_background_call), true);

// Paints a rectangle: stretched image alone, or fill, border, tiled image (scrolled by the offsets) and component
void Background::Paint(Graphics &g, int xpos, int ypos, int width, int height, int xoff, int yoff)
{
	ee_won_leaf_background(this, ee_won_guicpp_background_call, (intptr_t)&g, xpos, ypos, width, height, xoff, yoff);
}

// ---- ListAreaToolTip.cpp until R6 WON GUI round 37
// ListAreaToolTip (R6 WON round 34): the tooltip a list box opens over an item it cuts off is the Rust tip's
// (rust/crates/ee_won_gui/src/tipobj.rs: the paint, DoTip and EndTip); this is its host, each op one of the original's
// statements (the class keeps the list and the item).
typedef EeWonTipOp To;
static_assert(StandardColor_ToolTipBack == EE_WON_TIP_COLOR_BACK && StandardColor_ToolTipText == EE_WON_TIP_COLOR_TEXT, "tipobj.rs colours");

extern "C" intptr_t ee_won_guicpp_tip_call(void* inMe, EeWonTipOp op, intptr_t a, intptr_t b)
{
    ListAreaToolTip* t = (ListAreaToolTip*)inMe;
    Graphics* g = (Graphics*)a;
    switch (op) {
    case To::BasePaint: t->Component::Paint(*g); return 0;
    // (the item, the members, the sizes, SetSize and LocalToRoot are tipobj.rs's in the game: R6 WON GUI round 39)
    // (the schemes and the list's pads and offset too: R6 WON GUI round 40; the list's ScrollPaint and the popup:
    // round 41)
    default: return 0;
    }
}
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
static_assert(sizeof(SmartPtr<ListItem>) == sizeof(void*) && offsetof(ListAreaToolTip, mItem) == offsetof(ListAreaToolTip, mListArea) + sizeof(void*),
              "tipobj.rs reads the tip's list and item");
[[maybe_unused]] static const bool sTipAt = (ee_won_tip_register(offsetof(ListAreaToolTip, mListArea)), true);
#pragma clang diagnostic pop

// ---- Container.cpp until R6 WON GUI round 43
// Container (R6 WON round 26): the Rust Container's calls out (rust/crates/ee_won_gui/src/ctobj.rs, EeWonGuiOp's
// container ops), its constructor and destructor. The original's Container.cpp, ContainerChildLifecycle.cpp,
// ContainerInteraction.cpp, ContainerLifetime.cpp, ContainerOrdering.cpp, ContainerSetup.cpp, ContainerTimerCursor.cpp
// and MouseAt are the Rust object; each op here is a run of their C++ statements with no decision between them.

typedef EeWonCtVirt V;


// a component's virtual (Component's own for the container, CtBase, and a child's Invalidate, RequestTimer and
// RequestFocus are gamewin.rs common_op's in the game: R6 WON GUI round 38)
static intptr_t CtVirtCall(Component* c, V v, intptr_t a, intptr_t b)
{
    switch (v) {
    case V::NeedsPaint: return c->NeedsPaint() ? 1 : 0;
    case V::PrePaint: c->PrePaint(*(Graphics*)a); return 0;
    case V::Paint: c->Paint(*(Graphics*)a); return 0;
    case V::EnableControlsById: c->EnableControlsById(*(const ControlIdSet*)a, b != 0); return 0;
    case V::NotifyRootVisibility: c->NotifyRootVisibility(a != 0); return 0;
    case V::HitTest: return c->HitTest((int)a, (int)b) ? 1 : 0;
    case V::MouseEnter: c->MouseEnter((int)a, (int)b); return 0;
    case V::MouseExit: c->MouseExit(); return 0;
    case V::MouseMove: c->MouseMove((int)a, (int)b); return 0;
    case V::MouseDrag: c->MouseDrag((int)a, (int)b); return 0;
    case V::MouseWheel: return c->MouseWheel((int)a) ? 1 : 0;
    case V::MouseHover: c->MouseHover((unsigned long)a); return 0;
    case V::HandleBroadcastEvent: c->HandleBroadcastEvent((ComponentEvent*)a); return 0;
    case V::AddedToParent: c->AddedToParent(); return 0;
    case V::MarkInvalid: c->MarkInvalid(); return 0;
    case V::ClearGrabBG: c->ClearGrabBG(); return 0;
    case V::TabFocus: return c->TabFocus(a != 0, b != 0) ? 1 : 0;
    case V::KeyDown: return c->KeyDown((int)a) ? 1 : 0;
    case V::KeyChar: return c->KeyChar((int)a) ? 1 : 0;
    case V::KeyUp: return c->KeyUp((int)a) ? 1 : 0;
    case V::CanClose: return c->CanClose() ? 1 : 0;
    case V::GotFocus: c->GotFocus(); return 0;
    case V::LostFocus: c->LostFocus(); return 0;
    case V::TimerEvent: return c->TimerEvent((int)a) ? 1 : 0;
    case V::SetCursor: c->SetCursor((Cursor*)a); return 0;
    case V::RemoveChild: static_cast<Container*>(c)->RemoveChild(Comp(a)); return 0; // (a container: the tab bar's)
    default: return 0;
    }
}

// a container's own virtuals (the subclasses' overrides)
static intptr_t CtOwnCall(Container* t, V v, intptr_t a, intptr_t b)
{
    switch (v) {
    case V::FindChildAt: return (intptr_t)t->FindChildAt((int)a, (int)b);
    case V::SetCursor: t->SetCursor((Cursor*)a); return 0;
    case V::TabFocus: return t->TabFocus(a != 0, b != 0) ? 1 : 0;
    case V::RemoveChild: t->RemoveChild(Comp(a)); return 0;
    case V::MouseMove: t->MouseMove((int)a, (int)b); return 0;
    case V::SetFocusChild: t->SetFocusChild(Comp(a)); return 0;
    case V::AddTimerChild: t->AddTimerChild(Comp(a)); return 0;
    case V::ChildInvalidated: return t->ChildInvalidated(Comp(a)) ? 1 : 0;
    case V::SizeChanged: t->Virtual08(); return 0;
    default: return 0;
    }
}

namespace WONAPI {
// every container op, for the Rust Container (Component's and the container's own calls are gamewin.rs
// common_op's in the game: R6 WON GUI round 37)
intptr_t ContainerHostCall(Container* t, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    switch (op) {
    case Op::CtChild: return CtVirtCall(Comp(a), (V)b, c, d);
    case Op::CtChildMouseDown: Comp(a)->MouseDown((int)b, (int)c, (int)d); return 0;
    case Op::CtChildMouseUp: Comp(a)->MouseUp((int)b, (int)c, (int)d); return 0;
    case Op::CtParentCall:
        if ((V)a == V::SetCursor) { t->mParent->SetCursor((Cursor*)b); return 0; }
        return CtOwnCall(t->mParent, (V)a, (intptr_t)static_cast<Component*>(t), 0);
    case Op::CtVirt: return CtOwnCall(t, (V)a, b, c);
    case Op::CtDetach: Comp(a)->mParent->RemoveChild(Comp(a)); return 0;
    // (a viewport whose area was never set: no area, not visible; the forwarder would read its object through NULL)
    case Op::VpAreaRectVisible:
        return a != 0 && static_cast<ScrollArea*>(Comp(a))->IsRectVisible(*(WONRectangle*)b) ? 1 : 0;
    default: return 0;
    }
}
}

extern "C" intptr_t ee_won_guicpp_ct_call(void* inComp, EeWonGuiOp op, intptr_t a, intptr_t b, intptr_t c, intptr_t d)
{
    return ContainerHostCall(static_cast<Container*>((Component*)inComp), op, a, b, c, d);
}

// the layout objects' host (ChildLayouts.cpp)
extern "C" intptr_t ee_won_guicpp_layout_call(void*, EeWonGuiOp, intptr_t, intptr_t, intptr_t, intptr_t);
namespace WONAPI {
bool Container::mMouseWheelGoesToFocusChildDef=false;
// Creates an empty, focusable container (the Rust container: no child, no mouse or focus child, no cursor, no modal
// state) with an empty child layout
Container::Container()
{ this->mCt=ee_won_ct_make(static_cast<Component*>(this),ee_won_guicpp_ct_call,ee_won_guicpp_layout_call,Container::mMouseWheelGoesToFocusChildDef); }
static_assert(ComponentFlag_WantFocus == EE_WON_COMP_FLAG_WANT_FOCUS, "compobj.rs flags");
// Destroys the container: the Rust container detaches the children, then releases the cursor, the child layout, the
// timer children and the children
Container::~Container() { ee_won_ct_free(this->mCt); this->mCt = NULL; }
}

// ---- RootContainer.cpp until R6 WON GUI round 39
// RootContainer (R6 WON round 29): the Rust RootContainer (rust/crates/ee_won_gui/src/rootobj.rs: the invalid
// rectangle, the queued backgrounds, the cursor's component, the window drag), its constructor and destructor. Its
// own calls out are gamewin.rs root_op's (R6 WON GUI rounds 38-40); the container's are Container.cpp's.

// Creates the top-level container of a window: arrow cursor, window dragging allowed, tab focus kept inside (the Rust
// root: no invalid rectangle, no cursor component, no drag, no background)
RootContainer::RootContainer(Window *theWindow)
{
	this->mRootObj = ee_won_root_new(static_cast<Component*>(this), ee_won_guicpp_ct_call, this->mCt);
	this->mWindow = theWindow;
	this->SetDefaultCursor(Cursor::GetStandardCursor(StandardCursor_Arrow));
	this->SetComponentFlags(0x8 | 0x40000,true);
	this->SetIsolateTabFocus(true);
}

// Destroys the root: the Rust root gives the queued backgrounds' images back (the implicit destructor in the original)
RootContainer::~RootContainer() { ee_won_root_free(this->mRootObj); }

// ---- ComponentLifetime.cpp until R6 WON GUI round 39
// Component (R6 WON round 38): its methods are Rust (rust/crates/ee_won_gui/src/compobj.rs); this unit keeps the
// constructor, the extra data and the destructors, the fonts (the root window's) and the host: each op a run of
// the original's statements on a component, its parent, window, event, listener or background grabber.
namespace WONAPI {
static_assert(ComponentFlag_Invisible == EE_WON_COMP_FLAG_INVISIBLE && ComponentFlag_HasFocus == EE_WON_COMP_FLAG_HAS_FOCUS &&
              ComponentFlag_Disabled == EE_WON_COMP_FLAG_DISABLED && ComponentFlag_GrabBG == EE_WON_COMP_FLAG_GRAB_BG &&
              ComponentFlag_Translucent == EE_WON_COMP_FLAG_TRANSLUCENT && ComponentFlag_NoInput == EE_WON_COMP_FLAG_NO_INPUT &&
              ComponentFlag_WantTabFocus == EE_WON_COMP_FLAG_WANT_TAB_FOCUS, "compobj.rs flags");
static_assert(sizeof(WONRectangle) == sizeof(EeWonRect), "compobj.rs rectangles");
// (the extra component state, ComponentExtra, is compobj.rs's EeWonCompExtraData: R6 WON GUI round 36)
// Creates a component with no parent, no flags, no control id and no extra data
Component::Component()
{
    this->mParent=NULL;
    this->mComponentBits=0;
    this->mInvalidState=0;
    this->mControlId=0;
    this->mTimerFlags=0;
    this->mFocusId=0;
    this->mExtraStuff=NULL;
}
// Destroys the component, deleting its extra state (emitted at 0x006f4a70)
Component::~Component() { ee_won_comp_extra_free(this->mExtraStuff); }
SmartPtr<Font> Component::GetFont(const FontDescriptor& descriptor) { return this->GetRoot()->GetFont(descriptor); }
Font* Component::GetDefaultFont() { return this->GetRoot()->mManager->GetDefaultFont(); }
Font* Component::GetNamedFont(const std::string& name) { return this->GetRoot()->GetWindowManager()->GetNamedFont(name); }
Font* Component::GetDefaultFontMod(int style,int size) { return this->GetRoot()->GetWindowManager()->GetDefaultFontMod(style,size); }

// the Rust component's calls out (compobj.rs EeWonComp), each a run of the original's statements
extern "C" intptr_t ee_won_guicpp_comp_call(void*, EeWonGuiOp op, intptr_t k, intptr_t b, intptr_t c, intptr_t d)
{
    // Component's members as compmem.rs's block (EeWonCompMembers), at EE_WON_COMP_MEMBERS_AT (here: a friend)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
#define EE_COMP_AT(m, f) (offsetof(Component, m) == EE_WON_COMP_MEMBERS_AT + offsetof(EeWonCompMembers, f))
    static_assert(EE_COMP_AT(mParent, parent) && EE_COMP_AT(mBounds, bounds) && EE_COMP_AT(mComponentBits, bits) &&
              EE_COMP_AT(mControlId, control_id) && EE_COMP_AT(mFocusId, focus_id) &&
              EE_COMP_AT(mInvalidState, invalid) && EE_COMP_AT(mTimerFlags, timer) && EE_COMP_AT(mExtraStuff, extra) && EE_COMP_AT(mCt, ct) &&
              offsetof(Cursor, mRust) == EE_WON_CURSOR_RUST_AT, "compmem.rs's block, a cursor's Rust cursor (gamewin.rs)");
#undef EE_COMP_AT
#pragma clang diagnostic pop
    typedef EeWonComp K;
    Component* t = (Component*)b;
    Container* p = static_cast<Container*>(t);
    Window* w = (Window*)b;
    BackgroundGrabber* g = (BackgroundGrabber*)b;
    if (op != EeWonGuiOp::Comp)
        return 0;
    switch ((K)k) {
    // (AllocExtra, Extra and SetExtra are a driver world's: the game's extra data is compobj.rs's own)
    case K::GNew: return (intptr_t)new BackgroundGrabber;
    case K::GDelete: delete g; return 0;
    case K::VPositionChanged: t->PositionChanged(); return 0;
    case K::VSizeChanged: t->Virtual08(); return 0;
    case K::VDesiredSize: t->GetDesiredSize(((int*)c)[0], ((int*)c)[1]); return 0;
    case K::VHandleEvent: t->HandleComponentEvent((ComponentEvent*)c); return 0;
    case K::VHandleBroadcast: t->HandleBroadcastEvent((ComponentEvent*)c); return 0;
    case K::VInvalidateRect: t->InvalidateRect(*(WONRectangle*)c); return 0;
    case K::VInvalidate: t->Invalidate(); return 0;
    case K::VMarkInvalid: t->MarkInvalid(); return 0;
    case K::VGotFocus: t->GotFocus(); return 0;
    case K::VLostFocus: t->LostFocus(); return 0;
    case K::VNotifyRootVisibility: t->NotifyRootVisibility(c != 0); return 0;
    case K::VSetEnabled: t->SetEnabled(c != 0); return 0;
    case K::VEnabledChanged: t->EnabledChanged(c != 0); return 0;
    case K::VSetCursor: t->SetCursor((Cursor*)c); return 0;
    case K::PSetFocusChild: p->SetFocusChild((Component*)c); return 0;
    case K::PAddTimerChild: p->AddTimerChild((Component*)c); return 0;
    case K::PChildStateChanged: p->ChildStateChanged((Component*)c); return 0;
    case K::PChildInvalidated: p->ChildInvalidated((Component*)c); return 0;
    case K::AsRoot: return (intptr_t)dynamic_cast<RootContainer*>(t);
    case K::RootWin: return (intptr_t)((RootContainer*)b)->mWindow;
    case K::RootAddBG: ((RootContainer*)b)->AddBG((BackgroundGrabber*)c); return 0;
    case K::WOpenTip: {
        const intptr_t* a = (const intptr_t*)c;
        PopupParams params((Component*)a[0], PopupFlag_StandardTip, (Component*)a[1], (int)a[2], (int)a[3]);
        w->OpenPopup(params);
        return 0;
    }
    case K::WClosePopup: w->ClosePopup((Component*)c); return 0;
    case K::WScheme: return (intptr_t)w->GetWindowManager()->mColorScheme.get();
    case K::WFontMod: {
        FontDescriptor descriptor = ((Font*)c)->mDescriptor;
        descriptor.mStyle = ((const int*)d)[0];
        if (((const int*)d)[1] != 0) descriptor.mSize = ((const int*)d)[1];
        return (intptr_t)w->GetFont(descriptor).get();
    }
    case K::EvNew: return (intptr_t)new ComponentEvent(t, (int)c);
    case K::GSizeChanged: g->SizeChanged((Component*)c); return 0;
    case K::GPrePaint: g->PrePaint((Component*)c, *(Graphics*)d); return 0;
    case K::GPaint: g->Paint((Component*)c, *(Graphics*)d); return 0;
    case K::GClear: g->Clear(); return 0;
    case K::GInvalidate: g->Invalidate((Component*)c); return 0;
    case K::GNeedDrawBG: return g->NeedDrawBG();
    case K::GTranslucent: g->SetTranslucentColor((int)c, (int)d); return 0;
    case K::IdIn: return ((const ControlIdSet*)b)->find((long)c) != ((const ControlIdSet*)b)->end();
    case K::VSetVisible: t->SetVisible(c != 0); return 0;
    case K::VMouseChild: return (intptr_t)t->GetMouseChild();
    case K::VMouseWheel: t->MouseWheel((int)c); return 0;
    default: return 0;
    }
}
// the one component host every Rust object calls a component through (compobj.rs comp()); an event's record
// (EeWonCompEventRec: its members, compobj.rs's in the game since R6 WON GUI round 39)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
[[maybe_unused]] static const bool sCompHost = (ee_won_comp_host_register(ee_won_guicpp_comp_call),
                                                ee_won_comp_event_register(offsetof(ComponentEvent, mEv)), true);
#pragma clang diagnostic pop
// the Rust objects' references to the game's RefCount objects (gamewin.rs rf: every host's Hold and Release)
static void RefOf(void* p, int32_t hold) { if (hold) ((RefCount*)p)->AddRef(); else ((RefCount*)p)->Release(); }
[[maybe_unused]] static const bool sRefHost = (ee_won_gui_ref_register(RefOf), true);
}
