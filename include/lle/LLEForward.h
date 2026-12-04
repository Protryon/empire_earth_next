#ifndef LLE_LLEFORWARD_H
#define LLE_LLEFORWARD_H
#include <stdint.h>
#include "rust/base/math.h"
#include "rust/render/geval.h"
class ESChecksum; class FSFile; class FSFileSpec; class FSPath;
class GE2DPoint; class GE3DLine; class GE3DPoint; class GEBitmap; class GEColor;
class GEFont; class GEModel; class GEModelManager; class GEPhysicalModel; class GEQuaternion;
class GERasterizer; class GERectangle; class GERhombus; class GEScreen; class GESurface;
class GETerrainMesh; class GEText; class GETexture; class GETextureManager; class GETextureSet;
class GETransformation; class GEVector; class GEViewport; class GEWindow;
class NEMessage; class SESoundManager; class TSCriticalSection; class TSEvent; class TSReadWriteLock; class TSThread;
template <class T> class U2DPoint;
class UIButton; class UIComboBox; class UIControl; class UIControlsTable; class UIEditBox;
class UIEntity; class UIEntityGroup; class UIEvent; class UIForm; class UIFormManager;
class UIManager; class UIRadioButton; class UIScrollBar; class UITextLabel; class UResourceFile; class UString;
template <class T> struct URust {
    URust(T* o = nullptr) : mObject(o) {}
    URust(const URust&) = delete;
    URust& operator=(const URust&) = delete;
    URust& operator=(T* o) { this->mObject = o; return *this; }
    operator T*() const { return this->mObject; }
    T* operator->() const { return this->mObject; }
    T* mObject;
};
struct URustView { URustView() = delete; ~URustView() = delete; };
#endif
