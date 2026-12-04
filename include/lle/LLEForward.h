#ifndef LLE_LLEFORWARD_H
#define LLE_LLEFORWARD_H
#include <stdint.h>
#include "rust/base/math.h"
#include "rust/render/geval.h"
class ESChecksum; class FSFile; class FSFileSpec; class FSPath;
class GE2DPoint; class GE3DLine; class GE3DPlane; class GE3DPoint; class GEBitmap; class GEBoundingBox; class GEColor;
class GEFont; class GEModel; class GEModelManager; class GEOrientation; class GEPhysicalModel; class GEQuaternion;
class GERasterizer; class GERectangle; class GERhombus; class GEScreen; class GESurface; struct GESurfaceDescription;
class GETerrainMesh; class GEText; class GETexture; struct GETextureDescription; class GETextureManager; class GETextureSet;
class GETransformation; class GEVector; class GEViewport; class GEWindow;
class NEMessage; class SESoundManager; class TSCriticalSection; class TSEvent; class TSReadWriteLock; class TSThread;
template <class T> class U2DPoint;
class UIBackgroundTable; class UIButton; class UIComboBox; class UIControl; class UIControlsTable; class UIEditBox;
class UIEntity; class UIEntityGroup; class UIEvent; class UIForm; class UIFormManager; class UILayoutUtility;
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
#define LLE_GERUST_MIRROR(C, R) \
    inline const R* GERust(const C& in) { return reinterpret_cast<const R*>(&in); } \
    inline R* GERust(C& in) { return reinterpret_cast<R*>(&in); } \
    inline const C& GECpp(const R& in) { return reinterpret_cast<const C&>(in); }
LLE_GERUST_MIRROR(GE2DPoint, EeGe2DPoint) LLE_GERUST_MIRROR(GE3DPoint, EeGe3DPoint) LLE_GERUST_MIRROR(GEVector, EeGeVector)
LLE_GERUST_MIRROR(GE3DLine, EeGe3DLine) LLE_GERUST_MIRROR(GE3DPlane, EeGe3DPlane) LLE_GERUST_MIRROR(GETransformation, EeGeTransformation)
LLE_GERUST_MIRROR(GEOrientation, EeGeOrientation) LLE_GERUST_MIRROR(GEQuaternion, EeGeQuaternion)
LLE_GERUST_MIRROR(GEBoundingBox, EeGeBoundingBox) LLE_GERUST_MIRROR(GERectangle, EeGeRectangle) LLE_GERUST_MIRROR(GEViewport, EeGeViewport)
#undef LLE_GERUST_MIRROR
#endif
