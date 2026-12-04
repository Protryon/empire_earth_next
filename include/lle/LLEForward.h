// The Low-Level Engine's classes by name: one list for every header that only names them (LLE and UI floor lane,
#ifndef LLE_LLEFORWARD_H
#define LLE_LLEFORWARD_H
class ESChecksum;
class FSFile;
class FSFileSpec;
class FSPath;
class GE2DPoint;
class GE3DLine;
class GE3DPlane;
class GE3DPoint;
class GEBitmap;
class GEBoundingBox;
class GEColor;
class GEFont;
class GELine;
class GEModel;
class GEModelManager;
class GEOrientation;
class GEPhysicalModel;
class GEQuaternion;
class GERasterizer;
class GERectangle;
class GERhombus;
class GEScreen;
class GESurface;
struct GESurfaceDescription;
class GETerrainMesh;
class GEText;
class GETexture;
struct GETextureDescription;
class GETextureManager;
class GETextureSet;
class GETransformation;
class GEVector;
class GEViewport;
class GEWindow;
class ISEntity;
class NEMessage;
class SESoundManager;
class TSCriticalSection;
class TSEvent;
class TSReadWriteLock;
class TSThread;
template <class T> class U2DPoint;
class UIBackground;
class UIBackgroundTable;
class UIButton;
class UIComboBox;
class UIControl;
class UIControlsTable;
class UIEditBox;
class UIEntity;
class UIEntityGroup;
class UIEvent;
class UIForm;
class UIFormManager;
class UIHotKey;
class UILayoutUtility;
class UIManager;
class UIRadioButton;
class UIScrollBar;
class UITextLabel;
class UResourceFile;
class UString;
template <class T> struct URust {
    URust(T* inObject = nullptr) : mObject(inObject) {}
    URust(const URust&) = delete;
    URust& operator=(const URust&) = delete;
    URust& operator=(T* inObject) { this->mObject = inObject; return *this; }
    operator T*() const { return this->mObject; }
    T* operator->() const { return this->mObject; }
    T* mObject;
};
struct URustView {
    URustView() = delete;
    ~URustView() = delete;
};
#endif
