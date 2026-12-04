// TEST ONLY: minimal C++ host bridge for the in-process UI fixture (ee_game::fixture, ee_game::test_fixture)
// and EE-SIM drivers (ee_game::sim_driver). Does nothing unless EE_TEST_UI or EE-SIM invokes it.
#include <stdint.h>
#include <string>
#include <map>

#include "lle/LowLevelEngine.h"
#include "lle/UILBString.h"
#include "lle/UIEditBox.h"
#include "lle/UIComboBox.h"
#include "lle/UIBitmap.h"
#include "lle/FSChunk.h"
#include "ee/EEARust.h"
#include "ee/EEMessage.h"
#include "ee/EEUnit.h"
#include "ee/EEUIFScenarioEditor.h"
#include "ee/EEDatabaseTables.h"
#include "ee/EESaveLoad.h"
#include "ee/EESEARust.h"
#include "ee/EESEUnit.h"
#include "ee/EEUIFSETerrain.h"
#include "ee/EEUIFSEBrushGroup.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEPersistentTag.h"
#include "ee/EESELoadThread.h"
#include "ee/EECBUIListBox.h"
#include "ee/EmpireEarth.h"
#include "rust/game/fixture.h"
#include "rust/game/sim_driver.h"
#include "rust/game/screens.h"

static int64_t EEFixtureHostNoop(EeFixtureCall*) { return 0; }
static void EETestFixtureConfigure()
{
    ee_fixture_configure(EEFixtureHostNoop);
}
extern void (*gEETestFixtureConfigure)();
static const bool sEETestFixtureRegistered = (gEETestFixtureConfigure = EETestFixtureConfigure, true);

#if defined(_MSC_VER)
#pragma comment(linker, "/include:EETestCommsRefresh")
#pragma comment(linker, "/include:gEETestComms")
#endif

// ------------------------------------------------------------------------------------------------ EE-SIM's host

extern "C" int64_t ee_simcpp_sim(EeSimDriverSim inOp, uintptr_t p, const int64_t* a, const float* f, const char* s)
{
    typedef EeSimDriverSim O;
    switch (inOp) {
    case O::DmCxSize: return sizeof(EEComplexUnit);
    case O::DmUnitSize: return sizeof(EEUnit);
    default: break;
    }
    return 0;
}

extern std::map<const void*, unsigned long> gSeetAlignments;
static_assert(sizeof(GERectangle) == 16 && sizeof(GEColor) == 12 && sizeof(GETransformation) == 64, "plain layouts");

// ------------------------------------------------------------------------------------------------ the scripted editor's host

namespace {

struct EditAccess : UIEditBox {
    static void Enter(UIEditBox* inBox) { (inBox->*(&EditAccess::ProcessEnterKey))(); }
};

std::string sText;

}   // namespace

#define P64(x) ((int64_t)(intptr_t)(x))
#define ED ((EEUIFScenarioEditor*)p)
#define CTL ((UIControl*)p)
#define LBS static_cast<UILBString*>(CTL)
#define CMB static_cast<UIComboBox*>(CTL)
#define TTL static_cast<EESEUITerrainTypeLB*>(CTL)
#define TCL static_cast<EESEUITerrainColorLB*>(CTL)
#define RUST static_cast<EEARust*>((EEAction*)p)
#define MF ((FSMemoryFile*)p)
#define SU ((EESEUnit*)p)
#define CL static_cast<EECBUIListBox*>(CTL)

extern "C" int64_t ee_simcpp_sed(EeSimDriverSed inOp, uintptr_t p, const int64_t* a, const float* f, const char* s)
{
    typedef EeSimDriverSed O;
    switch (inOp) {
    case O::FormRust: return P64(ED->mRust);
    case O::SelectedUnit: return P64(ED->GetSelectedUnit((unsigned long)a[0]));
    case O::SelectedUnitId: return ED->GetSelectedUnit((unsigned long)a[0])->GetUnitID();
    case O::FormSetLoadText: ED->SetLoadText(UWideString(s));
        break;
    case O::ComboTextLabel: return P64(CMB->GetTextLabel());
    case O::ListGeText: return P64(LBS->GetGEText());
    case O::EditEnter: EditAccess::Enter(static_cast<UIEditBox*>(CTL));
        break;
    case O::BitmapGeBitmap: return P64(static_cast<UIBitmap*>(CTL)->GetBitmap());
    case O::TerrainTypeCount: return TTL->GetLineCount();
    case O::TerrainTypeSelection: return TTL->GetCurrentSelection(*(unsigned long*)a[0]);
    case O::TerrainTypeTexture: return P64(TTL->GetData((unsigned long)a[0]).mTexture);
    case O::TerrainTypeColorSet: return TTL->GetData((unsigned long)a[0]).mColorSet;
    case O::TerrainTypePick: TTL->ChangeSelectionIndex((unsigned long)a[0], true, false);
        break;
    case O::TerrainColorCount: return TCL->GetLineCount();
    case O::TerrainColorSelection: return TCL->GetCurrentSelection(*(unsigned long*)a[0]);
    case O::TerrainColorSetSize: return TCL->GetData((unsigned long)a[0]).size();
    case O::TerrainColorSetFirst: return P64(&TCL->GetData((unsigned long)a[0])[0]);
    case O::TerrainColorPick: TCL->ChangeSelectionIndex((unsigned long)a[0], true, false);
        break;
    case O::AlignmentHas: return gSeetAlignments.count((const void*)p);
    case O::AlignmentGet: return gSeetAlignments[(const void*)p];
    case O::BrushRect: return P64(&((EEUIFSEBrushGroup*)p)->mRectangle);
    case O::BrushHighlight: return ((EEUIFSEBrushGroup*)p)->mIsHighlightShown;
    case O::BrushCentered: return ((EEUIFSEBrushGroup*)p)->mIsCentered;
    case O::BrushSize: return ((EEUIFSEBrushGroup*)p)->mBrushSize;
    case O::LoadThreadPostDone: return ((EESELoadThread*)p)->mThread->Post(EE_SCREENS_SE_LOAD_THREAD_MESSAGE_QUEUE_DONE, NULL, NULL, true);
    case O::LoadThreadWaitDone: ((EESELoadThread*)p)->mMessageQueueDone->Wait(kTSWaitInfinite);
        break;
    case O::LoadThreadClearDone: ((EESELoadThread*)p)->mMessageQueueDone->Clear();
        break;
    case O::UnitBuildWall: return P64(&SU->mBuildWall);
    case O::UnitBuildGate: return P64(&SU->mBuildGate);
    case O::SeaNew:
        return P64(static_cast<EEAction*>(
            new EESEARust((uint32_t)a[0], (void*)p, (int32_t)a[1], (int32_t)a[2], (int32_t)a[3], (int32_t)a[4])));
    case O::PaintNew: return P64(static_cast<EEAction*>(new EESEAPaintRust((uint32_t)a[0], (int32_t)a[1], (int32_t)a[2])));
    case O::ClickNew: return P64(static_cast<EEAction*>(new EESEAMouseClick));
    case O::TsClickNew: return P64(static_cast<EEAction*>(new EESETSAMouseClick));
    case O::ClickExecute: RUST->Execute(f[0], f[1], false, 0, a[0] != 0, 0.0f, false);
        break;
    case O::LassoNew: return P64(static_cast<EEAction*>(new EESEALasso));
    case O::LassoSetSelect: RUST->mMessage = EENewSelectUnits(GERectangle(f[0], f[1], f[2], f[3]), (long)a[0], (unsigned char)a[1]);
        break;
    case O::QuickSaveNew: return P64(static_cast<EEAction*>(new EESEAQuickSaveLoad(UString(s))));
    case O::TerrainColorType: return EETerrainTable::Get((long)a[0])->mColorType;
    case O::MemNew: return P64(new FSMemoryFile((unsigned long)a[0], a[1] != 0, (unsigned long)a[2]));
    case O::MemFree: delete MF;
        break;
    case O::MemLoad: return MF->Load(*(FSFileSpec*)a[0]);
    case O::MemLength: return MF->GetLength(*(unsigned long*)a[0]);
    case O::ChunkNew: return P64(new FSChunk());
    case O::ChunkFree: delete (FSChunk*)p;
        break;
    case O::ChunkSavePersistent:
        return ((FSChunk*)p)->SavePersistentToChunk(kSaveGameMajorVersion, kSaveGameMinorVersion, (EEPersistent*)a[0]);
    case O::ChunkSaveToFile: return ((FSChunk*)p)->SaveChunkToFile(*(FSMemoryFile*)a[0]);
    case O::ChunkLoadFromFile: return ((FSChunk*)p)->LoadChunkFromFile(*(FSMemoryFile*)a[0]);
    case O::CivListTabbedTo: CL->TabbedTo();
        break;
    case O::CivListCopyData: return CL->CopyData();
    case O::ControlTabable: return CTL->GetTabable();
    case O::ListDataEquals: return LBS->GetData((unsigned long)a[0]) == s;
    case O::EditorCivilization: return P64(&ED->mC1A0);
    case O::WideNew: return P64(new UWideString());
    default: break;
    }
    return 0;
}

extern "C" const char* ee_simcpp_sed_text(EeSimDriverSed inOp, uintptr_t p, int64_t a, const char* s)
{
    typedef EeSimDriverSed O;
    switch (inOp) {
    case O::ListData: return (sText = (const char*)LBS->GetData((unsigned long)a)).c_str();
    case O::TerrainTypeName: return (sText = (const char*)TTL->GetData((unsigned long)a).mName).c_str();
    case O::SaveTextName: return (sText = (const char*)GetSaveTextName(UString(s), a != 0)).c_str();
    case O::EditorSaveName:
        return (sText = (const char*)GetSaveTextName(UString("EEQuickSave") + gScenarioExtension, true)).c_str();
    default: break;
    }
    return NULL;
}
