// EEGameUI.h
#ifndef EE_EEGAMEUI_H
#define EE_EEGAMEUI_H
class UIManager;
class UIForm;
class UWideString;
class UString;
class GERasterizer;
typedef UIManager EEUIManager;   // (the one class: lle/UIManager.h)
class EEUIFMGMainGroup;
class EEUnit;
class EEMiniMap;

struct EEGameUI {
    void (*mErrorDisplay)(UIManager* inManager, unsigned long inKind, const UWideString& inMessage,
                          unsigned long inAlignment, void* inData, void (*inFirst)(UIForm*),
                          void (*inSecond)(UIForm*), UIForm* inCloseForm, bool inFlag);
    void (*mShowCommands)(EEUIFMGMainGroup* inGroup, EEUnit* inUnit);
    void (*mLoadIcons)();
    void (*mUnloadIcons)();
    long (*mReloadIcons)();
    void (*mMiniMapLoadMedia)();
    void (*mMiniMapUnloadMedia)();
    void (*mMiniMapUpdate)(EEMiniMap* inMiniMap);
    EEUIManager* (*mNewManager)(GERasterizer* inRasterizer, unsigned long inNumberOfSurfaces, unsigned long inScreen,
                                const UString& inUnused);
};

extern EEGameUI gEEGameUI;
#endif
