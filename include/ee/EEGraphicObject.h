#ifndef EE_EEGRAPHICOBJECT_H
#define EE_EEGRAPHICOBJECT_H
#include <vector>
#include "ee/EEMedia.h"
#include "rust/data/records.h"
#include "rust/data/tables.h"
#include "rust/game/preload_media.h"
#include "rust/game/records.h"
#include "rust/render/gfx.h"
struct EeGfxGraphicTags;
class EESoundObject;
class EETagPointList;
class EEWheel;
class GEModel;
class GETexture;
class UString;
struct EETurretPart { GE3DPoint mPosition; GETransformation mTransformation; GEModel* mModel; };
struct EEOrbital { GEModel* mModel; float mSpeed, mAngle; };
class EEGraphicObject : public EEMedia, public EeDataGraphicObjectFields, public EeDataMediaUse {
public:
    EEGraphicObject() : EEMedia(EE_MEDIA_KIND_GRAPHIC), EeDataMediaUse() { ee_data_graphic_object_default(this); }
    ~EEGraphicObject() { ee_preload_graphic_free(static_cast<EEMedia*>(this)); }
    std::vector<EETurretPart*> mTurretParts;
    std::vector<EEOrbital*> mOrbitals;
    std::vector<EEWheel*> mWheels;
    EETagPointList* mTagPoints[14] = {};
    EeGfxGraphicTags* mTags = NULL;
    GE3DPoint mDefaultPoint, mTopPoint, mBar;
    UString *mFileName = NULL, *mTextureName = NULL, *mShadowModelName = NULL, *mShadowTextureName = NULL;
    UString *mModelNames[14] = {}, *mTextureNames[14] = {};
    GETexture* mTextures[14] = {};
    GEModel* mModels[14] = {};
    GEModel* mModel = NULL;
    GETexture* mTexture = NULL;
    GEModel* mShadowModel = NULL;
    GETexture* mShadowTexture = NULL;
    EESoundObject *mSounds1[14] = {}, *mSounds2[14] = {};
};
#endif
